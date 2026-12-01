//! Temporary UI buffers, filters, and revision-cached state for the 7 study views.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc, Mutex,
};
use std::time::Instant;

use chrono::{Local, NaiveDate};
use corgi_core::BackupInfo;
use egui::Color32;

/// Preset palette colors for subjects and timetable slots.
pub const SUBJECT_COLOR_PRESETS: &[(&str, &str)] = &[
    ("Matcha", "#4A7C59"),
    ("Hổ phách", "#F5A623"),
    ("Đất nung", "#C85A44"),
    ("Đại dương", "#4A7694"),
    ("Oải hương", "#8B6BB7"),
    ("Hồng trà", "#C95B7A"),
    ("Ngọc lam", "#3A8E88"),
    ("Đá xám", "#64748B"),
];

/// Preset icon identifiers stored in `Subject.icon`.
pub const SUBJECT_ICON_PRESETS: &[(&str, &str)] = &[
    ("folder", "Thư mục"),
    ("book", "Sách / Giáo trình"),
    ("code", "Lập trình"),
    ("math", "Toán / Logic"),
    ("lab", "Thí nghiệm"),
    ("globe", "Ngoại ngữ / Xã hội"),
];

/// Maps `Subject.icon` string to a `corgi_ui::icons` glyph.
pub fn subject_icon_glyph(icon_key: &str) -> &'static str {
    match icon_key {
        "book" => corgi_ui::icons::FILE_TEXT,
        "code" => corgi_ui::icons::TERMINAL,
        "math" => corgi_ui::icons::NETWORK,
        "lab" => corgi_ui::icons::KEY,
        "globe" => corgi_ui::icons::EXTERNAL_LINK,
        _ => corgi_ui::icons::FOLDER,
    }
}

/// Parses a `#RRGGBB` or `RRGGBB` hex string into [`Color32`], returning `fallback` on failure.
pub fn parse_hex_color(hex: &str, fallback: Color32) -> Color32 {
    let clean = hex.trim().trim_start_matches('#');
    if clean.len() == 6 && clean.is_ascii() {
        if let (Ok(r), Ok(g), Ok(b)) = (
            u8::from_str_radix(&clean[0..2], 16),
            u8::from_str_radix(&clean[2..4], 16),
            u8::from_str_radix(&clean[4..6], 16),
        ) {
            return Color32::from_rgb(r, g, b);
        }
    }
    fallback
}

/// Formats byte count into human-readable `B` / `KB` / `MB` / `GB`.
pub fn format_bytes(bytes: u64) -> String {
    const KB: f64 = 1024.0;
    const MB: f64 = 1024.0 * 1024.0;
    const GB: f64 = 1024.0 * 1024.0 * 1024.0;

    let b = bytes as f64;
    if b >= GB {
        format!("{:.2} GB", b / GB)
    } else if b >= MB {
        format!("{:.2} MB", b / MB)
    } else if b >= KB {
        format!("{:.1} KB", b / KB)
    } else {
        format!("{bytes} B")
    }
}

/// Formats a UTC millisecond timestamp as `DD/MM/YYYY HH:MM` in local time.
pub fn format_timestamp_vi(ts_ms: i64) -> String {
    if ts_ms <= 0 {
        return "—".to_string();
    }
    chrono::DateTime::from_timestamp_millis(ts_ms)
        .map(|dt| dt.with_timezone(&Local).format("%d/%m/%Y %H:%M").to_string())
        .unwrap_or_else(|| "—".to_string())
}

/// Expands leading `~/` or `~\` to `$HOME` / `%USERPROFILE%` across macOS, Linux, and Windows.
pub fn expand_tilde(input: &str) -> PathBuf {
    let trimmed = input.trim();
    let home_opt = std::env::var("HOME").or_else(|_| std::env::var("USERPROFILE"));
    if let Some(rest) = trimmed
        .strip_prefix("~/")
        .or_else(|| trimmed.strip_prefix("~\\"))
    {
        if let Ok(home) = home_opt {
            return PathBuf::from(home).join(rest);
        }
    } else if trimmed == "~" {
        if let Ok(home) = home_opt {
            return PathBuf::from(home);
        }
    }
    PathBuf::from(trimmed)
}

/// Platform-native file manager display label (`Finder` / `Explorer` / `Thư mục`).
pub const fn file_manager_label() -> &'static str {
    #[cfg(target_os = "macos")]
    {
        "Finder"
    }
    #[cfg(target_os = "windows")]
    {
        "Explorer"
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    {
        "Thư mục"
    }
}

/// Opens a file or folder with the OS default handler (`open` / `explorer` / `xdg-open`).
pub fn open_path_in_os(path: &Path) -> std::io::Result<()> {
    #[cfg(target_os = "macos")]
    {
        Command::new("open").arg(path).spawn().map(|_| ())
    }
    #[cfg(target_os = "windows")]
    {
        Command::new("explorer").arg(path).spawn().map(|_| ())
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    {
        Command::new("xdg-open").arg(path).spawn().map(|_| ())
    }
}

/// Verifies a local file exists before launching it with the OS default application.
pub fn open_local_file_checked(path: &Path) -> Result<(), String> {
    if !path.exists() {
        return Err(format!(
            "Không tìm thấy tệp tại \"{}\". Tệp gốc có thể đã bị di chuyển hoặc xóa.",
            path.display()
        ));
    }
    if !path.is_file() {
        return Err(format!(
            "Đường dẫn \"{}\" không phải là tệp hợp lệ.",
            path.display()
        ));
    }
    open_path_in_os(path).map_err(|e| format!("Không thể mở tệp: {e}"))
}

/// Opens a native OS file picker dialog allowing multi-file selection.
/// Returns an empty `Vec` if the user cancels or the dialog cannot be opened.
pub fn pick_files_native(prompt: &str) -> Vec<PathBuf> {
    rfd::FileDialog::new()
        .set_title(prompt)
        .pick_files()
        .unwrap_or_default()
}

/// Non-blocking wrapper around [`pick_files_native`] so the UI never freezes (`L12`).
#[derive(Debug, Clone)]
pub struct PendingFilePicker {
    done: Arc<AtomicBool>,
    result: Arc<Mutex<Option<Vec<PathBuf>>>>,
}

impl PendingFilePicker {
    /// Launches the OS file picker and wakes `ctx` when finished.
    pub fn spawn(ctx: &egui::Context, prompt: impl Into<String>) -> Self {
        let prompt_str = prompt.into();

        #[cfg(target_os = "macos")]
        {
            // AppKit NSOpenPanel must run on the main thread and opens instantaneously (~50ms).
            let picked = pick_files_native(&prompt_str);
            ctx.request_repaint();
            Self {
                done: Arc::new(AtomicBool::new(true)),
                result: Arc::new(Mutex::new(Some(picked))),
            }
        }

        #[cfg(not(target_os = "macos"))]
        {
            let done = Arc::new(AtomicBool::new(false));
            let result = Arc::new(Mutex::new(None));
            let done_bg = Arc::clone(&done);
            let result_bg = Arc::clone(&result);
            let ctx_bg = ctx.clone();

            std::thread::spawn(move || {
                let picked = pick_files_native(&prompt_str);
                if let Ok(mut guard) = result_bg.lock() {
                    *guard = Some(picked);
                }
                done_bg.store(true, Ordering::Release);
                ctx_bg.request_repaint();
            });

            Self { done, result }
        }
    }

    /// Returns `Some(paths)` once the background picker completes (`Vec` is empty if cancelled).
    pub fn try_take(&self) -> Option<Vec<PathBuf>> {
        if !self.done.load(Ordering::Acquire) {
            return None;
        }
        self.result.lock().ok().and_then(|mut g| g.take())
    }
}

/// Reveals a file (or opens its parent directory) in the OS file manager.
pub fn reveal_path_in_file_manager(path: &Path) -> std::io::Result<()> {
    #[cfg(target_os = "macos")]
    {
        Command::new("open").arg("-R").arg(path).spawn().map(|_| ())
    }
    #[cfg(target_os = "windows")]
    {
        Command::new("explorer")
            .arg(format!("/select,{}", path.display()))
            .spawn()
            .map(|_| ())
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    {
        let dir = if path.is_dir() {
            path
        } else {
            path.parent().unwrap_or(path)
        };
        Command::new("xdg-open").arg(dir).spawn().map(|_| ())
    }
}

// ── 1. Daily & Subject Notes State ───────────────────────────────────────────

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum NotesSubTab {
    #[default]
    Daily,
    SubjectNotes,
}

#[derive(Debug, Clone)]
pub struct NotesViewState {
    pub tab: NotesSubTab,
    pub selected_date: NaiveDate,
    pub visible_month: NaiveDate,
    pub cached_notes_rev: u64,
    pub marked_dates: Vec<NaiveDate>,
    pub search_query: String,
    pub new_subject_note_title: String,
    pub open_note_id: Option<String>,
    pub editor_buffer: String,
    pub blocks: Vec<crate::views::note_editor::NoteBlock>,
    pub blocks_synced_note_id: Option<String>,
    pub focused_block: usize,
    pub request_focus_block: Option<(usize, usize)>,
    pub table_picker_open: bool,
    pub dirty: bool,
    pub last_edit_at: Option<Instant>,
    pub last_save_error: Option<String>,
    pub sidebar_collapsed: bool,
    pub last_selected_excerpt: String,
    pub last_cursor_range: Option<(usize, usize)>,
}

impl Default for NotesViewState {
    fn default() -> Self {
        let today = Local::now().date_naive();
        Self {
            tab: NotesSubTab::Daily,
            selected_date: today,
            visible_month: today,
            cached_notes_rev: 0,
            marked_dates: Vec::new(),
            search_query: String::new(),
            new_subject_note_title: String::new(),
            open_note_id: None,
            editor_buffer: String::new(),
            blocks: Vec::new(),
            blocks_synced_note_id: None,
            focused_block: 0,
            request_focus_block: None,
            table_picker_open: false,
            dirty: false,
            last_edit_at: None,
            last_save_error: None,
            sidebar_collapsed: false,
            last_selected_excerpt: String::new(),
            last_cursor_range: None,
        }
    }
}

impl NotesViewState {
    /// Releases the in-memory markdown string buffer when switching/closing notes.
    pub fn unload_buffer(&mut self) {
        self.open_note_id = None;
        self.dirty = false;
        self.last_edit_at = None;
        self.last_save_error = None;
        self.editor_buffer.clear();
        self.editor_buffer.shrink_to_fit();
        self.blocks.clear();
        self.blocks.shrink_to_fit();
        self.blocks_synced_note_id = None;
        self.focused_block = 0;
        self.request_focus_block = None;
        self.table_picker_open = false;
        self.last_selected_excerpt.clear();
        self.last_selected_excerpt.shrink_to_fit();
        self.last_cursor_range = None;
    }
}

// ── 2. Subjects State ────────────────────────────────────────────────────────

#[derive(Debug, Clone)]
pub struct SubjectsViewState {
    pub create_modal_open: bool,
    pub new_name: String,
    pub new_semester: String,
    pub new_color: String,
    pub new_icon: String,
    pub search_query: String,
    pub semester_filter: Option<String>,
    pub editing_id: Option<String>,
    pub edit_name: String,
    pub edit_semester: String,
    pub edit_color: String,
    pub edit_icon: String,
    pub delete_confirm_id: Option<String>,
}

impl Default for SubjectsViewState {
    fn default() -> Self {
        Self {
            create_modal_open: false,
            new_name: String::new(),
            new_semester: String::new(),
            new_color: "#4A7C59".to_string(),
            new_icon: "folder".to_string(),
            search_query: String::new(),
            semester_filter: None,
            editing_id: None,
            edit_name: String::new(),
            edit_semester: String::new(),
            edit_color: "#4A7C59".to_string(),
            edit_icon: "folder".to_string(),
            delete_confirm_id: None,
        }
    }
}

// ── 3. Files Manager State ───────────────────────────────────────────────────

#[derive(Debug, Clone, Default)]
pub struct FilesViewState {
    pub manual_path_input: String,
    pub search_query: String,
    pub status_filter: Option<String>,
    pub editing_note_file_id: Option<String>,
    pub edit_note_buf: String,
    pub file_picker: Option<PendingFilePicker>,
}

// ── 4. School Portal Links State ─────────────────────────────────────────────

#[derive(Debug, Clone, Default)]
pub struct SchoolPortalViewState {
    pub draft_title: String,
    pub draft_url: String,
    pub url_error: Option<String>,
    pub editing_id: Option<String>,
}

// ── 5. Exam Prep State (BA06) ────────────────────────────────────────────────

#[derive(Debug, Clone, Default)]
pub struct ExamPrepViewState {
    pub search_query: String,
    pub attach_error: Option<String>,
    pub editing_note_file_id: Option<String>,
    pub note_draft: String,
    pub file_picker: Option<PendingFilePicker>,
}

// ── 6. Settings & Backup State ───────────────────────────────────────────────

#[derive(Debug, Clone, Default)]
pub struct SettingsViewState {
    pub initialized_root: Option<PathBuf>,
    pub workspace_path_input: String,
    pub manual_restore_zip_input: String,
    pub backups_loaded: bool,
    pub backups: Vec<BackupInfo>,
    pub pending_restore_zip: Option<PathBuf>,
}

impl SettingsViewState {
    /// Releases transient backup listing memory when leaving the Settings tab.
    pub fn release_transient(&mut self) {
        self.backups.clear();
        self.backups.shrink_to_fit();
        self.backups_loaded = false;
    }
}

// ── Root StudyViewsState ─────────────────────────────────────────────────────

#[derive(Debug, Clone, Default)]
pub struct StudyViewsState {
    pub notes: NotesViewState,
    pub subjects: SubjectsViewState,
    pub files: FilesViewState,
    pub school: SchoolPortalViewState,
    pub exam_prep: ExamPrepViewState,
    pub settings: SettingsViewState,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_hex_color_handles_valid_invalid_and_multibyte_utf8_safely() {
        let fb = Color32::from_rgb(10, 20, 30);
        assert_eq!(parse_hex_color("#4A7C59", fb), Color32::from_rgb(0x4A, 0x7C, 0x59));
        assert_eq!(parse_hex_color("F5A623", fb), Color32::from_rgb(0xF5, 0xA6, 0x23));
        assert_eq!(parse_hex_color("", fb), fb);
        assert_eq!(parse_hex_color("#12345", fb), fb);
        // 6 UTF-8 bytes ("ăâê" = 3 two-byte chars) must not panic on byte slicing.
        assert_eq!(parse_hex_color("ăâê", fb), fb);
        assert_eq!(parse_hex_color("#ăâê", fb), fb);
    }
}
