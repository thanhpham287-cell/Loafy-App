use std::fs::{self, File};
use std::io;
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use chrono::Utc;
use zip::write::FileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

use crate::error::{CoreError, Result};
use crate::workspace::Workspace;

static BACKUP_TMP_COUNTER: AtomicU64 = AtomicU64::new(1);

/// Metadata for an existing `.zip` backup in `<workspace>/Backups/`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BackupInfo {
    pub file_name: String,
    pub path: PathBuf,
    pub size_bytes: u64,
    pub modified_ms: i64,
}

/// Summary returned after restoring a backup archive.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct RestoreReport {
    pub files_restored: usize,
    pub dirs_created: usize,
    pub bytes_written: u64,
}

/// Top-level workspace folders included in backups (omits `Backups/` and `Cache/`).
const BACKUP_FOLDERS: [&str; 5] = ["AppData", "Notes", "Library", "Tasks", "Trash"];

/// Creates a Deflate-compressed `.zip` backup of `workspace_root` (`AppData`, `Notes`, `Library`, `Tasks`, `Trash`).
///
/// When `destination_zip` is `None`, writes to `<workspace_root>/Backups/CorgiBackup_<UTC>.zip`.
/// Writes atomically via a temporary file in the destination directory before renaming.
pub fn create_backup(workspace_root: &Path, destination_zip: Option<&Path>) -> Result<PathBuf> {
    let backups_dir = workspace_root.join("Backups");
    let dest = match destination_zip {
        Some(path) => path.to_path_buf(),
        None => {
            fs::create_dir_all(&backups_dir)?;
            let stamp = Utc::now().format("%Y-%m-%dT%H-%M-%S-%3fZ");
            backups_dir.join(format!("CorgiBackup_{stamp}.zip"))
        }
    };

    let parent = dest.parent().ok_or_else(|| CoreError::InvalidPath {
        path: dest.clone(),
        reason: "backup destination has no parent directory".to_string(),
    })?;
    fs::create_dir_all(parent)?;

    let seq = BACKUP_TMP_COUNTER.fetch_add(1, Ordering::Relaxed);
    let tmp_path = parent.join(format!(".tmp.backup.{}.{}.zip", std::process::id(), seq));

    let write_res = (|| -> Result<()> {
        let file = File::create(&tmp_path)?;
        let mut zip = ZipWriter::new(file);
        let options = FileOptions::default()
            .compression_method(CompressionMethod::Deflated)
            .unix_permissions(0o644);
        let dir_options = FileOptions::default()
            .compression_method(CompressionMethod::Stored)
            .unix_permissions(0o755);

        for folder in BACKUP_FOLDERS {
            let folder_path = workspace_root.join(folder);
            if folder_path.is_dir() {
                add_dir_recursive(&mut zip, workspace_root, &folder_path, options, dir_options)?;
            }
        }

        zip.finish()?;
        Ok(())
    })();

    if let Err(err) = write_res {
        let _ = fs::remove_file(&tmp_path);
        return Err(err);
    }

    if let Err(err) = fs::rename(&tmp_path, &dest) {
        let _ = fs::remove_file(&tmp_path);
        return Err(CoreError::Io(err));
    }

    Ok(dest)
}

fn add_dir_recursive(
    zip: &mut ZipWriter<File>,
    workspace_root: &Path,
    dir: &Path,
    file_opts: FileOptions,
    dir_opts: FileOptions,
) -> Result<()> {
    let rel_dir = dir
        .strip_prefix(workspace_root)
        .map_err(|_| CoreError::InvalidPath {
            path: dir.to_path_buf(),
            reason: "failed to strip workspace root prefix".to_string(),
        })?;
    let dir_name = to_zip_forward_slashes(rel_dir);
    if !dir_name.is_empty() {
        zip.add_directory(format!("{dir_name}/"), dir_opts)?;
    }

    let mut entries: Vec<_> = fs::read_dir(dir)?.collect::<std::result::Result<Vec<_>, _>>()?;
    entries.sort_by_key(|e| e.file_name());

    for entry in entries {
        let path = entry.path();
        let name = entry.file_name();
        let name_str = name.to_string_lossy();
        if name_str == ".DS_Store" || name_str.starts_with(".tmp.") {
            continue;
        }
        if path.is_dir() {
            add_dir_recursive(zip, workspace_root, &path, file_opts, dir_opts)?;
        } else if path.is_file() {
            let rel_file =
                path.strip_prefix(workspace_root)
                    .map_err(|_| CoreError::InvalidPath {
                        path: path.clone(),
                        reason: "failed to strip workspace root prefix".to_string(),
                    })?;
            let zip_name = to_zip_forward_slashes(rel_file);
            zip.start_file(zip_name, file_opts)?;
            let mut f = File::open(&path)?;
            io::copy(&mut f, zip)?;
        }
    }

    Ok(())
}

fn to_zip_forward_slashes(path: &Path) -> String {
    path.components()
        .filter_map(|c| match c {
            Component::Normal(s) => Some(s.to_string_lossy().into_owned()),
            _ => None,
        })
        .collect::<Vec<_>>()
        .join("/")
}

/// Restores a `.zip` backup archive into `target_root` transactionally (`KT02`).
///
/// Replace semantics:
/// - Replaces the 5 workspace data folders (`AppData`, `Notes`, `Library`, `Tasks`, `Trash`)
///   so stale files not present in the archive do not linger after restore.
/// - Preserves `Backups/` and `Cache/`.
/// - Extracts and validates the entire archive in a temporary staging directory first,
///   then swaps atomically with a rollback directory so a corrupt archive or mid-restore
///   I/O failure leaves the previous workspace intact.
pub fn restore_backup(zip_path: &Path, target_root: &Path) -> Result<RestoreReport> {
    fs::create_dir_all(target_root)?;
    let file = File::open(zip_path)?;
    let mut archive = ZipArchive::new(file)?;

    let seq = BACKUP_TMP_COUNTER.fetch_add(1, Ordering::Relaxed);
    let pid = std::process::id();
    let staging_dir = target_root.join(format!(".tmp.restore.{pid}.{seq}"));
    let rollback_dir = target_root.join(format!(".tmp.rollback.{pid}.{seq}"));

    if staging_dir.exists() {
        let _ = fs::remove_dir_all(&staging_dir);
    }
    fs::create_dir_all(&staging_dir)?;

    let extract_res = (|| -> Result<RestoreReport> {
        let mut report = RestoreReport::default();

        for i in 0..archive.len() {
            let mut entry = archive.by_index(i)?;
            let enclosed = match entry.enclosed_name() {
                Some(p) => p.to_path_buf(),
                None => {
                    return Err(CoreError::InvalidPath {
                        path: PathBuf::from(entry.name()),
                        reason: "unsafe path in zip archive".to_string(),
                    });
                }
            };

            let normalized = normalize_legacy_double_prefix(&enclosed);
            if normalized.as_os_str().is_empty() {
                continue;
            }
            if normalized
                .file_name()
                .and_then(|s| s.to_str())
                .is_some_and(|n| n == ".DS_Store")
            {
                continue;
            }

            let out_path = staging_dir.join(&normalized);
            if entry.is_dir() {
                if !out_path.exists() {
                    fs::create_dir_all(&out_path)?;
                    report.dirs_created += 1;
                }
            } else {
                if let Some(parent) = out_path.parent() {
                    if !parent.exists() {
                        fs::create_dir_all(parent)?;
                        report.dirs_created += 1;
                    }
                }
                let mut out_file = File::create(&out_path)?;
                let written = io::copy(&mut entry, &mut out_file)?;
                report.files_restored += 1;
                report.bytes_written = report.bytes_written.saturating_add(written);
            }
        }

        // Validate staged workspace JSON & directory layout before touching live data.
        Workspace::load(&staging_dir)?;
        Ok(report)
    })();

    let report = match extract_res {
        Ok(rep) => rep,
        Err(err) => {
            let _ = fs::remove_dir_all(&staging_dir);
            return Err(err);
        }
    };

    if rollback_dir.exists() {
        let _ = fs::remove_dir_all(&rollback_dir);
    }
    if let Err(err) = fs::create_dir_all(&rollback_dir) {
        let _ = fs::remove_dir_all(&staging_dir);
        return Err(CoreError::Io(err));
    }

    let mut moved_to_rollback: Vec<&'static str> = Vec::new();
    let mut placed_from_staging: Vec<&'static str> = Vec::new();

    let swap_res = (|| -> Result<()> {
        for &folder in &BACKUP_FOLDERS {
            let live = target_root.join(folder);
            if live.exists() {
                fs::rename(&live, rollback_dir.join(folder))?;
                moved_to_rollback.push(folder);
            }
        }

        for &folder in &BACKUP_FOLDERS {
            let staged = staging_dir.join(folder);
            if staged.exists() {
                fs::rename(&staged, target_root.join(folder))?;
                placed_from_staging.push(folder);
            } else {
                fs::create_dir_all(target_root.join(folder))?;
                placed_from_staging.push(folder);
            }
        }

        Workspace::load(target_root)?;
        Ok(())
    })();

    if let Err(err) = swap_res {
        // Roll back to previous folders so live workspace remains usable.
        for &folder in &placed_from_staging {
            let live = target_root.join(folder);
            if live.exists() {
                let _ = fs::remove_dir_all(&live);
            }
        }
        for &folder in &moved_to_rollback {
            let rb = rollback_dir.join(folder);
            if rb.exists() {
                let _ = fs::rename(&rb, target_root.join(folder));
            }
        }
        let _ = fs::remove_dir_all(&staging_dir);
        let _ = fs::remove_dir_all(&rollback_dir);
        return Err(err);
    }

    let _ = fs::remove_dir_all(&staging_dir);
    let _ = fs::remove_dir_all(&rollback_dir);
    Ok(report)
}

/// Handles legacy Electron backups that accidentally duplicated the top-level folder
/// (e.g., `AppData/AppData/tasks.json` -> `AppData/tasks.json`).
fn normalize_legacy_double_prefix(path: &Path) -> PathBuf {
    let parts: Vec<_> = path.components().collect();
    if parts.len() >= 2 && parts[0] == parts[1] {
        if let Component::Normal(first) = parts[0] {
            let s = first.to_string_lossy();
            if BACKUP_FOLDERS.contains(&s.as_ref()) {
                let mut out = PathBuf::new();
                out.push(first);
                for comp in &parts[2..] {
                    out.push(comp.as_os_str());
                }
                return out;
            }
        }
    }
    path.to_path_buf()
}

/// Lists `.zip` backups inside `<workspace_root>/Backups/` sorted newest-first.
pub fn list_backups(workspace_root: &Path) -> Result<Vec<BackupInfo>> {
    let dir = workspace_root.join("Backups");
    if !dir.exists() {
        return Ok(Vec::new());
    }
    let mut items = Vec::new();
    for entry in fs::read_dir(&dir)? {
        let entry = entry?;
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        if path.extension().and_then(|e| e.to_str()) != Some("zip") {
            continue;
        }
        let meta = entry.metadata()?;
        let modified_ms = meta
            .modified()
            .ok()
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .map(|d| d.as_millis() as i64)
            .unwrap_or(0);
        items.push(BackupInfo {
            file_name: entry.file_name().to_string_lossy().into_owned(),
            path,
            size_bytes: meta.len(),
            modified_ms,
        });
    }
    items.sort_by(|a, b| {
        b.modified_ms
            .cmp(&a.modified_ms)
            .then_with(|| b.file_name.cmp(&a.file_name))
    });
    Ok(items)
}
