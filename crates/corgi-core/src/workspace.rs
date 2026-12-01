use std::fs::{self, File};
use std::io::Write;
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use serde::de::DeserializeOwned;
use serde::Serialize;

use crate::error::{CoreError, Result};
use crate::models::{
    default_workspace_root, new_id, normalize_nfc, now_ms, slugify, GradeSemester, LibraryFile,
    NoteIndexItem, PomodoroStats, Settings, StickyNote, Subject, Task, TaskAttachment,
    TimetableSlot, STANDARD_LIBRARY_SUBFOLDERS,
};

#[derive(Debug, serde::Serialize, serde::Deserialize)]
struct WorkspacePointer {
    workspace_path: String,
}

/// Returns the OS-standard application config file used to persist the user's
/// chosen workspace root directory across restarts (`KT01`).
pub fn active_workspace_config_path() -> PathBuf {
    #[cfg(target_os = "macos")]
    {
        if let Ok(home) = std::env::var("HOME") {
            return PathBuf::from(home)
                .join("Library")
                .join("Application Support")
                .join("CorgiStudy")
                .join("workspace.json");
        }
    }
    #[cfg(target_os = "windows")]
    {
        if let Ok(appdata) = std::env::var("APPDATA") {
            return PathBuf::from(appdata).join("CorgiStudy").join("workspace.json");
        }
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    {
        if let Ok(xdg) = std::env::var("XDG_CONFIG_HOME") {
            if !xdg.trim().is_empty() {
                return PathBuf::from(xdg).join("corgistudy").join("workspace.json");
            }
        }
        if let Ok(home) = std::env::var("HOME") {
            return PathBuf::from(home)
                .join(".config")
                .join("corgistudy")
                .join("workspace.json");
        }
    }
    default_workspace_root()
        .join("AppData")
        .join("workspace-pointer.json")
}

/// Loads a saved workspace root pointer from `config_path`, returning `None` if
/// absent, unreadable, or empty.
pub fn load_workspace_root_from(config_path: &Path) -> Option<PathBuf> {
    let raw = fs::read_to_string(config_path).ok()?;
    let ptr: WorkspacePointer = serde_json::from_str(&raw).ok()?;
    let trimmed = ptr.workspace_path.trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(PathBuf::from(trimmed))
    }
}

/// Atomically persists the active workspace root pointer into `config_path`.
pub fn save_workspace_root_to(config_path: &Path, root: &Path) -> Result<()> {
    let ptr = WorkspacePointer {
        workspace_path: root.to_string_lossy().to_string(),
    };
    atomic_write_json(config_path, &ptr)
}

/// Loads the saved workspace root pointer from [`active_workspace_config_path`].
pub fn load_saved_workspace_root() -> Option<PathBuf> {
    load_workspace_root_from(&active_workspace_config_path())
}

/// Persists the chosen workspace root pointer to [`active_workspace_config_path`].
pub fn save_workspace_root_pointer(root: &Path) -> Result<()> {
    save_workspace_root_to(&active_workspace_config_path(), root)
}

/// Resolves the initial workspace root on startup: saved pointer if present,
/// otherwise [`default_workspace_root`].
pub fn resolve_initial_workspace_root() -> PathBuf {
    load_saved_workspace_root().unwrap_or_else(default_workspace_root)
}

static TMP_COUNTER: AtomicU64 = AtomicU64::new(1);

/// Per-collection monotonic revision counters for zero-clone UI caching.
///
/// Views compare their cached revision against `workspace.revisions.<field>`
/// and only recompute derived state when the counter advances.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct WorkspaceRevisions {
    pub subjects: u64,
    pub tasks: u64,
    pub notes: u64,
    pub sticky_notes: u64,
    pub files: u64,
    pub grades: u64,
    pub timetable: u64,
    pub pomodoro: u64,
    pub settings: u64,
}

impl WorkspaceRevisions {
    /// Combined revision sum across all collections.
    pub fn total(&self) -> u64 {
        self.subjects
            + self.tasks
            + self.notes
            + self.sticky_notes
            + self.files
            + self.grades
            + self.timetable
            + self.pomodoro
            + self.settings
    }
}

/// Atomically writes `bytes` to `target` using a temporary file in the same
/// parent directory followed by `rename`.
pub fn atomic_write_bytes(target: &Path, bytes: &[u8]) -> Result<()> {
    let parent = target.parent().ok_or_else(|| CoreError::InvalidPath {
        path: target.to_path_buf(),
        reason: "target path has no parent directory".to_string(),
    })?;
    fs::create_dir_all(parent)?;

    let file_name = target
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("data");
    let seq = TMP_COUNTER.fetch_add(1, Ordering::Relaxed);
    let tmp_path = parent.join(format!(".tmp.{}.{}.{}", file_name, std::process::id(), seq));

    let write_result = (|| -> std::io::Result<()> {
        let mut file = File::create(&tmp_path)?;
        file.write_all(bytes)?;
        file.sync_all()?;
        Ok(())
    })();

    if let Err(err) = write_result {
        let _ = fs::remove_file(&tmp_path);
        return Err(CoreError::Io(err));
    }

    if let Err(err) = fs::rename(&tmp_path, target) {
        let _ = fs::remove_file(&tmp_path);
        return Err(CoreError::Io(err));
    }

    Ok(())
}

/// Atomically serializes `value` as pretty JSON and writes it to `target`.
pub fn atomic_write_json<T: Serialize + ?Sized>(target: &Path, value: &T) -> Result<()> {
    let bytes = serde_json::to_vec_pretty(value)?;
    atomic_write_bytes(target, &bytes)
}

fn load_json_or_default<T: DeserializeOwned + Default>(path: &Path) -> Result<T> {
    if !path.exists() {
        return Ok(T::default());
    }
    let raw = fs::read_to_string(path)?;
    if raw.trim().is_empty() {
        return Ok(T::default());
    }
    Ok(serde_json::from_str(&raw)?)
}

/// Validates that a relative path inside the workspace contains no `..` or root prefixes.
pub fn sanitize_relative_path(rel: &str) -> Result<PathBuf> {
    let path = Path::new(rel);
    if path.is_absolute() {
        return Err(CoreError::InvalidPath {
            path: path.to_path_buf(),
            reason: "expected relative path inside workspace".to_string(),
        });
    }
    let mut clean = PathBuf::new();
    for comp in path.components() {
        match comp {
            Component::Normal(seg) => clean.push(seg),
            Component::CurDir => {}
            Component::ParentDir | Component::RootDir | Component::Prefix(_) => {
                return Err(CoreError::InvalidPath {
                    path: path.to_path_buf(),
                    reason: "path traversal is not allowed".to_string(),
                });
            }
        }
    }
    Ok(clean)
}

/// Central workspace state backed by a single directory (default `~/CorgiStudy`).
#[derive(Debug, Clone)]
pub struct Workspace {
    pub root: PathBuf,
    pub subjects: Vec<Subject>,
    pub tasks: Vec<Task>,
    pub notes_index: Vec<NoteIndexItem>,
    pub sticky_notes: Vec<StickyNote>,
    pub files: Vec<LibraryFile>,
    pub grades: Vec<GradeSemester>,
    pub timetable: Vec<TimetableSlot>,
    pub pomodoro: PomodoroStats,
    pub settings: Settings,
    pub revisions: WorkspaceRevisions,
}

impl Workspace {
    /// Creates standard workspace directories if they do not exist yet.
    pub fn ensure_layout(root: &Path) -> Result<()> {
        for rel in [
            "AppData",
            "Notes/Daily",
            "Notes/Subject_Notes",
            "Library",
            "Trash",
            "Backups",
            "Cache/audio",
        ] {
            fs::create_dir_all(root.join(rel))?;
        }
        Ok(())
    }

    /// Loads an existing workspace from `root` or initializes an empty one.
    pub fn load(root: impl Into<PathBuf>) -> Result<Self> {
        let root = root.into();
        Self::ensure_layout(&root)?;

        let app_data = root.join("AppData");
        let subjects: Vec<Subject> = load_json_or_default(&app_data.join("subjects.json"))?;
        let tasks: Vec<Task> = load_json_or_default(&app_data.join("tasks.json"))?;
        let notes_index: Vec<NoteIndexItem> =
            load_json_or_default(&app_data.join("notes-index.json"))?;
        let sticky_notes: Vec<StickyNote> =
            load_json_or_default(&app_data.join("sticky-notes.json"))?;
        let files: Vec<LibraryFile> = load_json_or_default(&app_data.join("files.json"))?;
        let grades: Vec<GradeSemester> = load_json_or_default(&app_data.join("grades.json"))?;
        let timetable: Vec<TimetableSlot> =
            load_json_or_default(&app_data.join("timetable.json"))?;
        let pomodoro: PomodoroStats = load_json_or_default(&app_data.join("pomodoro.json"))?;
        let settings: Settings = load_json_or_default(&app_data.join("settings.json"))?;

        Ok(Self {
            root,
            subjects,
            tasks,
            notes_index,
            sticky_notes,
            files,
            grades,
            timetable,
            pomodoro,
            settings,
            revisions: WorkspaceRevisions {
                subjects: 1,
                tasks: 1,
                notes: 1,
                sticky_notes: 1,
                files: 1,
                grades: 1,
                timetable: 1,
                pomodoro: 1,
                settings: 1,
            },
        })
    }

    /// Returns `<root>/AppData`.
    pub fn app_data_dir(&self) -> PathBuf {
        self.root.join("AppData")
    }

    /// Returns `<root>/Library`.
    pub fn library_dir(&self) -> PathBuf {
        self.root.join("Library")
    }

    /// Returns `<root>/Notes`.
    pub fn notes_dir(&self) -> PathBuf {
        self.root.join("Notes")
    }

    /// Returns `<root>/Trash`.
    pub fn trash_dir(&self) -> PathBuf {
        self.root.join("Trash")
    }

    /// Returns `<root>/Backups`.
    pub fn backups_dir(&self) -> PathBuf {
        self.root.join("Backups")
    }

    /// Returns `<root>/Cache/audio`.
    pub fn audio_cache_dir(&self) -> PathBuf {
        self.root.join("Cache").join("audio")
    }

    /// Saves all JSON collections atomically into `AppData/`.
    pub fn save_all(&self) -> Result<()> {
        self.save_subjects()?;
        self.save_tasks()?;
        self.save_notes_index()?;
        self.save_files()?;
        self.save_grades()?;
        self.save_settings()?;

        let sticky_path = self.app_data_dir().join("sticky-notes.json");
        if !self.sticky_notes.is_empty() || sticky_path.exists() {
            atomic_write_json(&sticky_path, &self.sticky_notes)?;
        }
        let timetable_path = self.app_data_dir().join("timetable.json");
        if !self.timetable.is_empty() || timetable_path.exists() {
            atomic_write_json(&timetable_path, &self.timetable)?;
        }
        let pomodoro_path = self.app_data_dir().join("pomodoro.json");
        if self.pomodoro.total_sessions > 0
            || !self.pomodoro.sessions.is_empty()
            || pomodoro_path.exists()
        {
            atomic_write_json(&pomodoro_path, &self.pomodoro)?;
        }
        Ok(())
    }

    pub fn save_subjects(&self) -> Result<()> {
        atomic_write_json(&self.app_data_dir().join("subjects.json"), &self.subjects)
    }

    pub fn save_tasks(&self) -> Result<()> {
        atomic_write_json(&self.app_data_dir().join("tasks.json"), &self.tasks)
    }

    pub fn save_notes_index(&self) -> Result<()> {
        atomic_write_json(
            &self.app_data_dir().join("notes-index.json"),
            &self.notes_index,
        )
    }

    pub fn save_sticky_notes(&self) -> Result<()> {
        atomic_write_json(
            &self.app_data_dir().join("sticky-notes.json"),
            &self.sticky_notes,
        )
    }

    pub fn save_files(&self) -> Result<()> {
        atomic_write_json(&self.app_data_dir().join("files.json"), &self.files)
    }

    pub fn save_grades(&self) -> Result<()> {
        atomic_write_json(&self.app_data_dir().join("grades.json"), &self.grades)
    }

    pub fn save_timetable(&self) -> Result<()> {
        atomic_write_json(&self.app_data_dir().join("timetable.json"), &self.timetable)
    }

    pub fn save_pomodoro(&self) -> Result<()> {
        atomic_write_json(&self.app_data_dir().join("pomodoro.json"), &self.pomodoro)
    }

    pub fn save_settings(&self) -> Result<()> {
        atomic_write_json(&self.app_data_dir().join("settings.json"), &self.settings)
    }

    /// Creates a new subject, generates a unique slug, creates `Library/<slug>/`
    /// with all 7 standard subfolders, appends to `subjects`, and saves `subjects.json`.
    pub fn create_subject(
        &mut self,
        name: impl Into<String>,
        color: impl Into<String>,
        semester: Option<String>,
    ) -> Result<Subject> {
        let name = name.into();
        let base_slug = slugify(&name);
        let mut slug = base_slug.clone();
        let mut suffix = 2usize;
        while self.subjects.iter().any(|s| s.slug == slug) {
            slug = format!("{base_slug}-{suffix}");
            suffix += 1;
        }

        let ts = now_ms();
        let subject = Subject {
            id: new_id(),
            name,
            relative_path: format!("Library/{slug}"),
            slug: slug.clone(),
            color: color.into(),
            icon: "folder".to_string(),
            subject_type: "subject".to_string(),
            semester,
            created_at: ts,
            updated_at: ts,
            extra: Default::default(),
        };

        let subject_dir = self.library_dir().join(&slug);
        for sub in STANDARD_LIBRARY_SUBFOLDERS {
            fs::create_dir_all(subject_dir.join(sub))?;
        }

        self.subjects.push(subject.clone());
        self.revisions.subjects = self.revisions.subjects.wrapping_add(1);
        self.save_subjects()?;
        Ok(subject)
    }

    /// Resolves a workspace-relative path (validating against traversal) or returns an existing
    /// absolute path directly (used for linked external files in `files.json`).
    pub fn resolve_stored_path(&self, stored: &str) -> Result<PathBuf> {
        let p = Path::new(stored);
        if p.is_absolute() {
            Ok(p.to_path_buf())
        } else {
            Ok(self.root.join(sanitize_relative_path(stored)?))
        }
    }

    /// Lazy-loads the markdown body for a `NoteIndexItem`.
    pub fn load_note_content(&self, item: &NoteIndexItem) -> Result<String> {
        let rel = sanitize_relative_path(&item.relative_path)?;
        let full = self.root.join(rel);
        if !full.exists() {
            return Ok(String::new());
        }
        Ok(fs::read_to_string(full)?)
    }

    /// Atomically saves markdown content for an existing note and updates `updatedAt`.
    pub fn save_note_content(&mut self, note_id: &str, markdown: &str) -> Result<()> {
        let idx = self
            .notes_index
            .iter()
            .position(|n| n.id == note_id)
            .ok_or_else(|| CoreError::NotFound {
                kind: "NoteIndexItem",
                id: note_id.to_string(),
            })?;

        let rel = sanitize_relative_path(&self.notes_index[idx].relative_path)?;
        atomic_write_bytes(&self.root.join(rel), markdown.as_bytes())?;

        self.notes_index[idx].updated_at = now_ms();
        self.revisions.notes = self.revisions.notes.wrapping_add(1);
        self.save_notes_index()?;
        Ok(())
    }

    /// Opens an existing daily note for `date_iso` (`YYYY-MM-DD`) or creates it lazily.
    pub fn get_or_create_daily_note(&mut self, date_iso: &str) -> Result<(NoteIndexItem, String)> {
        if let Some(existing) = self
            .notes_index
            .iter()
            .find(|n| n.date.as_deref() == Some(date_iso))
            .cloned()
        {
            let body = self.load_note_content(&existing)?;
            return Ok((existing, body));
        }

        let display_date = format_iso_date_dd_mm_yyyy(date_iso);
        let title = format!("Daily Note - {display_date}");
        let rel = format!("Notes/Daily/{date_iso}.md");
        let full = self.root.join(sanitize_relative_path(&rel)?);
        let body = if full.exists() {
            fs::read_to_string(&full)?
        } else {
            let initial = format!("# Daily Note: {display_date}\n\n- ");
            atomic_write_bytes(&full, initial.as_bytes())?;
            initial
        };

        let item = NoteIndexItem {
            id: new_id(),
            title,
            date: Some(date_iso.to_string()),
            subject_id: None,
            relative_path: rel,
            tags: Vec::new(),
            updated_at: now_ms(),
            extra: Default::default(),
        };
        self.notes_index.push(item.clone());
        self.revisions.notes = self.revisions.notes.wrapping_add(1);
        self.save_notes_index()?;
        Ok((item, body))
    }

    /// Creates a new subject markdown note under `Notes/Subject_Notes/`.
    pub fn create_subject_note(
        &mut self,
        subject_id: Option<&str>,
        title: impl Into<String>,
        initial_content: &str,
    ) -> Result<NoteIndexItem> {
        let title = title.into();
        let slug = subject_id
            .and_then(|sid| self.subjects.iter().find(|s| s.id == sid))
            .map(|s| s.slug.clone())
            .unwrap_or_else(|| slugify(&title));

        let ts = now_ms();
        let rel = format!("Notes/Subject_Notes/{slug}_{ts}.md");
        let full = self.root.join(sanitize_relative_path(&rel)?);
        let content = if initial_content.is_empty() {
            format!("# {title}\n\n")
        } else {
            initial_content.to_string()
        };
        atomic_write_bytes(&full, content.as_bytes())?;

        let item = NoteIndexItem {
            id: new_id(),
            title,
            date: None,
            subject_id: subject_id.map(ToOwned::to_owned),
            relative_path: rel,
            tags: Vec::new(),
            updated_at: ts,
            extra: Default::default(),
        };
        self.notes_index.push(item.clone());
        self.revisions.notes = self.revisions.notes.wrapping_add(1);
        self.save_notes_index()?;
        Ok(item)
    }

    /// Moves a note's markdown file into `Trash/` and removes its entry from `notes_index`.
    pub fn move_note_to_trash(&mut self, note_id: &str) -> Result<Option<PathBuf>> {
        let idx = self
            .notes_index
            .iter()
            .position(|n| n.id == note_id)
            .ok_or_else(|| CoreError::NotFound {
                kind: "NoteIndexItem",
                id: note_id.to_string(),
            })?;
        let removed = self.notes_index.remove(idx);
        self.revisions.notes = self.revisions.notes.wrapping_add(1);
        self.save_notes_index()?;

        let rel = sanitize_relative_path(&removed.relative_path)?;
        let src = self.root.join(rel);
        move_to_trash_if_inside(&src, &self.root, &self.trash_dir())
    }

    /// Validates that `source_path` points to an existing readable regular file
    /// and returns `(normalized_nfc_name, absolute_path_string)`.
    pub fn validate_existing_file_path(source_path: &Path) -> Result<(String, String)> {
        if !source_path.exists() {
            return Err(CoreError::InvalidPath {
                path: source_path.to_path_buf(),
                reason: "tệp không tồn tại tại đường dẫn này".to_string(),
            });
        }
        if !source_path.is_file() {
            return Err(CoreError::InvalidPath {
                path: source_path.to_path_buf(),
                reason: "đường dẫn không phải là tệp hợp lệ".to_string(),
            });
        }
        let _meta = fs::metadata(source_path)?;
        let raw_file_name = source_path
            .file_name()
            .and_then(|s| s.to_str())
            .filter(|s| !s.trim().is_empty())
            .ok_or_else(|| CoreError::InvalidPath {
                path: source_path.to_path_buf(),
                reason: "tên tệp không hợp lệ".to_string(),
            })?;
        let file_name = normalize_nfc(raw_file_name);
        let abs = if source_path.is_absolute() {
            source_path.to_path_buf()
        } else {
            std::env::current_dir()?.join(source_path)
        };
        Ok((file_name, abs.to_string_lossy().to_string()))
    }

    fn safe_task_dir_component(task_id: &str) -> String {
        let cleaned: String = task_id
            .chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                    c
                } else {
                    '_'
                }
            })
            .collect();
        if cleaned.is_empty() {
            "task".to_string()
        } else {
            cleaned
        }
    }

    /// Directory inside `<workspace>/Tasks/attachments/<task_id>/` storing copied task attachments (`L03`).
    pub fn task_attachments_dir(&self, task_id: &str) -> PathBuf {
        self.root
            .join("Tasks")
            .join("attachments")
            .join(Self::safe_task_dir_component(task_id))
    }

    /// Resolves a stored `TaskAttachment.file_path` (either workspace-relative copy or legacy absolute path).
    pub fn resolve_task_attachment_path(&self, stored_path: &str) -> PathBuf {
        let p = Path::new(stored_path);
        if p.is_relative() {
            self.root.join(p)
        } else {
            p.to_path_buf()
        }
    }

    /// Creates a path-only [`TaskAttachment`] pointing directly to `source_path` without copying files.
    pub fn make_path_only_task_attachment(source_path: &Path) -> Result<TaskAttachment> {
        let (name, abs_str) = Self::validate_existing_file_path(source_path)?;
        Ok(TaskAttachment {
            id: new_id(),
            name,
            file_path: abs_str,
            note: String::new(),
            created_at: now_ms(),
        })
    }

    /// Attaches a path-only file reference to an existing `Task` (legacy / direct API).
    pub fn attach_file_path_to_task(
        &mut self,
        task_id: &str,
        source_path: &Path,
    ) -> Result<TaskAttachment> {
        let (name, file_path) = Self::validate_existing_file_path(source_path)?;
        let ts = now_ms();
        let attachment = TaskAttachment {
            id: new_id(),
            name,
            file_path,
            note: String::new(),
            created_at: ts,
        };

        let idx = self
            .tasks
            .iter()
            .position(|t| t.id == task_id)
            .ok_or_else(|| CoreError::NotFound {
                kind: "Task",
                id: task_id.to_string(),
            })?;

        self.tasks[idx].attachments.push(attachment.clone());
        let prev_updated = self.tasks[idx].updated_at;
        self.tasks[idx].updated_at = Some(ts);

        if let Err(err) = self.save_tasks() {
            self.tasks[idx].attachments.pop();
            self.tasks[idx].updated_at = prev_updated;
            return Err(err);
        }

        self.revisions.tasks = self.revisions.tasks.wrapping_add(1);
        Ok(attachment)
    }

    /// Removes a path-only attachment link from a `Task` (never deletes the original file on disk).
    pub fn remove_task_attachment(&mut self, task_id: &str, attachment_id: &str) -> Result<()> {
        let idx = self
            .tasks
            .iter()
            .position(|t| t.id == task_id)
            .ok_or_else(|| CoreError::NotFound {
                kind: "Task",
                id: task_id.to_string(),
            })?;

        let before = self.tasks[idx].attachments.len();
        self.tasks[idx].attachments.retain(|a| a.id != attachment_id);
        if self.tasks[idx].attachments.len() == before {
            return Err(CoreError::NotFound {
                kind: "TaskAttachment",
                id: attachment_id.to_string(),
            });
        }
        self.tasks[idx].updated_at = Some(now_ms());
        self.revisions.tasks = self.revisions.tasks.wrapping_add(1);
        self.save_tasks()
    }

    /// Links an external file path into `files.json` (path-only; never copies physical files).
    pub fn import_file(
        &mut self,
        source_path: &Path,
        subject_id: Option<&str>,
        subfolder: &str,
    ) -> Result<LibraryFile> {
        self.import_file_with_tags(source_path, subject_id, subfolder, Vec::new())
    }

    /// Links an external file path into `files.json` with optional tags (path-only; never copies files).
    pub fn import_file_with_tags(
        &mut self,
        source_path: &Path,
        subject_id: Option<&str>,
        _subfolder: &str,
        tags: Vec<String>,
    ) -> Result<LibraryFile> {
        let (file_name, abs_str) = Self::validate_existing_file_path(source_path)?;
        let ts = now_ms();

        let entry = LibraryFile {
            id: new_id(),
            name: file_name,
            subject_id: subject_id.map(ToOwned::to_owned),
            relative_path: abs_str.clone(),
            original_path: Some(abs_str),
            tags,
            status: "chua-xem".to_string(),
            note: String::new(),
            created_at: ts,
            updated_at: ts,
            extra: Default::default(),
        };

        self.files.push(entry.clone());
        if let Err(err) = self.save_files() {
            self.files.pop();
            return Err(err);
        }
        self.revisions.files = self.revisions.files.wrapping_add(1);
        Ok(entry)
    }

    /// Removes a `LibraryFile` link from `files.json` without touching or deleting the physical file.
    pub fn move_file_to_trash(&mut self, file_id: &str) -> Result<Option<PathBuf>> {
        let idx = self
            .files
            .iter()
            .position(|f| f.id == file_id)
            .ok_or_else(|| CoreError::NotFound {
                kind: "LibraryFile",
                id: file_id.to_string(),
            })?;
        self.files.remove(idx);
        self.revisions.files = self.revisions.files.wrapping_add(1);
        self.save_files()?;
        Ok(None)
    }

    /// Clears all cached files inside `<root>/Cache/audio/` and returns total bytes removed.
    pub fn clear_audio_cache(&self) -> Result<u64> {
        let dir = self.audio_cache_dir();
        if !dir.exists() {
            fs::create_dir_all(&dir)?;
            return Ok(0);
        }
        let mut freed = 0u64;
        for entry in fs::read_dir(&dir)? {
            let entry = entry?;
            let path = entry.path();
            if path.is_dir() {
                freed = freed.saturating_add(dir_size_bytes(&path)?);
                fs::remove_dir_all(&path)?;
            } else {
                freed = freed.saturating_add(entry.metadata()?.len());
                fs::remove_file(&path)?;
            }
        }
        Ok(freed)
    }
}

fn dir_size_bytes(dir: &Path) -> Result<u64> {
    let mut total = 0u64;
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();
        if path.is_dir() {
            total = total.saturating_add(dir_size_bytes(&path)?);
        } else {
            total = total.saturating_add(entry.metadata()?.len());
        }
    }
    Ok(total)
}

fn move_to_trash_if_inside(src: &Path, root: &Path, trash_dir: &Path) -> Result<Option<PathBuf>> {
    if !src.exists() {
        return Ok(None);
    }
    let canon_root = fs::canonicalize(root).unwrap_or_else(|_| root.to_path_buf());
    let canon_src = fs::canonicalize(src).unwrap_or_else(|_| src.to_path_buf());
    if !canon_src.starts_with(&canon_root) {
        return Ok(None);
    }

    fs::create_dir_all(trash_dir)?;
    let name = src
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("trashed_item");
    let dest = unique_destination_path(trash_dir, &format!("{}_{}", now_ms(), name));
    match fs::rename(src, &dest) {
        Ok(()) => Ok(Some(dest)),
        Err(_) => {
            fs::copy(src, &dest)?;
            fs::remove_file(src)?;
            Ok(Some(dest))
        }
    }
}

fn unique_destination_path(dir: &Path, file_name: &str) -> PathBuf {
    let candidate = dir.join(file_name);
    if !candidate.exists() {
        return candidate;
    }
    let path = Path::new(file_name);
    let stem = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or(file_name);
    let ext = path.extension().and_then(|s| s.to_str());

    let mut idx = 1usize;
    loop {
        let numbered = match ext {
            Some(e) => format!("{stem} ({idx}).{e}"),
            None => format!("{stem} ({idx})"),
        };
        let next = dir.join(numbered);
        if !next.exists() {
            return next;
        }
        idx += 1;
    }
}

fn format_iso_date_dd_mm_yyyy(date_iso: &str) -> String {
    let parts: Vec<&str> = date_iso.split('-').collect();
    if parts.len() == 3 {
        format!("{}/{}/{}", parts[2], parts[1], parts[0])
    } else {
        date_iso.to_string()
    }
}
