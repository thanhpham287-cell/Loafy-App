use std::path::PathBuf;
use std::time::{Duration, Instant};

use chrono::{Local, NaiveDate};
use corgi_core::{
    new_id, now_ms, partition_task_indices, resolve_initial_workspace_root,
    ColorScheme as CoreColorScheme, EisenhowerIndexBuckets, EisenhowerQuadrant, PomodoroSession,
    PomodoroSessionKind, RecentOpenedFile, Task, TaskAttachment, TaskFilter,
    ThemeMode as CoreThemeMode, Workspace,
};
use corgi_ui::{
    icons, ColorScheme as UiColorScheme, ThemeMode as UiThemeMode, ToastManager,
};

use crate::views::study_state::{PendingFilePicker, StudyViewsState};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppTab {
    Dashboard,
    Eisenhower,
    Pomodoro,
    DailyNotes,
    Subjects,
    Files,
    ExamPrep,
    SchoolPortal,
    Settings,
}

impl AppTab {
    pub const fn label(self) -> &'static str {
        match self {
            AppTab::Dashboard => "Tổng quan",
            AppTab::Eisenhower => "Việc ưu tiên",
            AppTab::Pomodoro => "Tập trung",
            AppTab::DailyNotes => "Ghi chú",
            AppTab::Subjects => "Môn học",
            AppTab::Files => "Tài liệu",
            AppTab::ExamPrep => "Ôn thi",
            AppTab::SchoolPortal => "Trang trường",
            AppTab::Settings => "Cài đặt",
        }
    }

    pub const fn icon(self) -> &'static str {
        match self {
            AppTab::Dashboard => icons::HOME,
            AppTab::Eisenhower => icons::CHECK_CIRCLE,
            AppTab::Pomodoro => icons::PLAY,
            AppTab::DailyNotes => icons::EDIT,
            AppTab::Subjects => icons::FOLDER_OPEN,
            AppTab::Files => icons::FILE,
            AppTab::ExamPrep => icons::FILE_TEXT,
            AppTab::SchoolPortal => icons::EXTERNAL_LINK,
            AppTab::Settings => icons::SETTINGS,
        }
    }
}

/// Maximum custom focus timer duration in minutes (`BA08`).
pub const MAX_CUSTOM_FOCUS_MINUTES: u32 = 180;

#[derive(Debug, Clone)]
pub struct PomodoroState {
    pub mode: PomodoroSessionKind,
    pub total_secs: u32,
    pub remaining_secs: u32,
    pub running: bool,
    pub last_tick: Option<Instant>,
    pub started_at_ms: Option<i64>,
    pub linked_task_id: Option<String>,
    pub completed_work_cycles: u32,
    pub completion_modal_open: bool,
    pub completed_task_id: Option<String>,
    pub duration_input: String,
    pub duration_error: Option<String>,
}

impl PomodoroState {
    pub fn from_settings(settings: &corgi_core::Settings) -> Self {
        let work_mins = settings.pomodoro_work_minutes.clamp(1, MAX_CUSTOM_FOCUS_MINUTES);
        let work_secs = work_mins * 60;
        Self {
            mode: PomodoroSessionKind::Work,
            total_secs: work_secs,
            remaining_secs: work_secs,
            running: false,
            last_tick: None,
            started_at_ms: None,
            linked_task_id: None,
            completed_work_cycles: 0,
            completion_modal_open: false,
            completed_task_id: None,
            duration_input: work_mins.to_string(),
            duration_error: None,
        }
    }

    /// Parses user-entered focus minutes (`1..=180`), returning clear Vietnamese guidance on error (`BA08`).
    pub fn parse_custom_focus_minutes(input: &str) -> Result<u32, String> {
        let trimmed = input.trim();
        if trimmed.is_empty() {
            return Err("Hãy nhập số phút nguyên dương (1–180).".to_string());
        }
        if trimmed.starts_with('-') {
            return Err("Số phút phải là số nguyên dương lớn hơn 0.".to_string());
        }
        if trimmed.contains('.') || trimmed.contains(',') {
            return Err("Chỉ nhập số nguyên dương (không dùng số thập phân).".to_string());
        }
        let Ok(val) = trimmed.parse::<u32>() else {
            return Err("Chỉ nhập chữ số nguyên dương (1–180 phút).".to_string());
        };
        if val == 0 {
            return Err("Thời lượng phải từ 1 phút trở lên.".to_string());
        }
        if val > MAX_CUSTOM_FOCUS_MINUTES {
            return Err(format!(
                "Thời lượng tối đa là {MAX_CUSTOM_FOCUS_MINUTES} phút."
            ));
        }
        Ok(val)
    }

    /// Updates the current timer mode immediately when idle (`BA08`, `QA-11`).
    pub fn apply_current_mode_minutes(&mut self, minutes: u32) {
        let mins = minutes.clamp(1, MAX_CUSTOM_FOCUS_MINUTES);
        self.duration_input = mins.to_string();
        self.duration_error = None;
        if !self.running {
            let secs = mins * 60;
            self.total_secs = secs;
            self.remaining_secs = secs;
            self.started_at_ms = None;
        }
    }

    pub fn duration_for_mode(settings: &corgi_core::Settings, mode: PomodoroSessionKind) -> u32 {
        let mins = match mode {
            PomodoroSessionKind::Work => settings.pomodoro_work_minutes.max(1),
            PomodoroSessionKind::ShortBreak => settings.pomodoro_short_break_minutes.max(1),
            PomodoroSessionKind::LongBreak => settings.pomodoro_long_break_minutes.max(1),
        };
        mins * 60
    }

    pub fn set_mode(&mut self, settings: &corgi_core::Settings, mode: PomodoroSessionKind) {
        self.mode = mode;
        let secs = Self::duration_for_mode(settings, mode);
        self.total_secs = secs;
        self.remaining_secs = secs;
        self.running = false;
        self.last_tick = None;
        self.started_at_ms = None;
        let mins = (secs / 60).clamp(1, MAX_CUSTOM_FOCUS_MINUTES);
        self.duration_input = mins.to_string();
        self.duration_error = None;
    }

    pub fn progress(&self) -> f32 {
        if self.total_secs == 0 {
            return 0.0;
        }
        let elapsed = self.total_secs.saturating_sub(self.remaining_secs);
        (elapsed as f32 / self.total_secs as f32).clamp(0.0, 1.0)
    }

    pub fn formatted_remaining(&self) -> String {
        let mins = self.remaining_secs / 60;
        let secs = self.remaining_secs % 60;
        format!("{mins:02}:{secs:02}")
    }

    pub const fn mode_label(&self) -> &'static str {
        match self.mode {
            PomodoroSessionKind::Work => "Tập trung",
            PomodoroSessionKind::ShortBreak => "Nghỉ ngắn",
            PomodoroSessionKind::LongBreak => "Nghỉ dài",
        }
    }
}

#[derive(Debug, Clone)]
pub struct EisenhowerViewState {
    pub cached_revision: u64,
    pub cached_subject_filter: Option<String>,
    pub cached_search: String,
    pub cached_show_completed: bool,
    pub buckets: EisenhowerIndexBuckets,
    pub selected_task_id: Option<String>,
    pub dragged_task_id: Option<String>,
    pub collapse_q3_q4: bool,
    pub filter_subject_id: Option<String>,
    pub search_query: String,
    pub show_completed: bool,
    pub editing_task_id: Option<String>,
    pub edit_title: String,
    pub edit_description: String,
    pub edit_deadline_str: String,
    pub edit_deadline_error: Option<String>,
    pub edit_date_picker_open: bool,
    pub edit_date_picker_month: NaiveDate,
    pub edit_est_pomodoros: u32,
    pub edit_subject_id: Option<String>,
    pub edit_lms_url: String,
    pub edit_lms_url_error: Option<String>,
    pub edit_links: Vec<String>,
    pub edit_attach_error: Option<String>,
    pub edit_attach_info: Option<String>,
    pub edit_attachments: Vec<TaskAttachment>,
    pub edit_staged_files: Vec<PathBuf>,
    pub edit_removed_paths: Vec<String>,
    pub edit_drop_zone_rect: Option<egui::Rect>,
    pub file_picker: Option<PendingFilePicker>,
    pub task_card_rects: Vec<(String, egui::Rect)>,
    pub last_deleted_task: Option<Task>,
    pub urgency_banner_dismissed_rev: u64,
}

impl Default for EisenhowerViewState {
    fn default() -> Self {
        Self {
            cached_revision: 0,
            cached_subject_filter: None,
            cached_search: String::new(),
            cached_show_completed: true,
            buckets: EisenhowerIndexBuckets::default(),
            selected_task_id: None,
            dragged_task_id: None,
            collapse_q3_q4: false,
            filter_subject_id: None,
            search_query: String::new(),
            show_completed: true,
            editing_task_id: None,
            edit_title: String::new(),
            edit_description: String::new(),
            edit_deadline_str: String::new(),
            edit_deadline_error: None,
            edit_date_picker_open: false,
            edit_date_picker_month: Local::now().date_naive(),
            edit_est_pomodoros: 1,
            edit_subject_id: None,
            edit_lms_url: String::new(),
            edit_lms_url_error: None,
            edit_links: Vec::new(),
            edit_attach_error: None,
            edit_attach_info: None,
            edit_attachments: Vec::new(),
            edit_staged_files: Vec::new(),
            edit_removed_paths: Vec::new(),
            edit_drop_zone_rect: None,
            file_picker: None,
            task_card_rects: Vec::new(),
            last_deleted_task: None,
            urgency_banner_dismissed_rev: 0,
        }
    }
}

#[derive(Debug)]
pub struct QuickAddState {
    pub open: bool,
    pub title: String,
    pub description: String,
    pub quadrant: EisenhowerQuadrant,
    pub subject_id: Option<String>,
    pub deadline_str: String,
    pub deadline_error: Option<String>,
    pub date_picker_open: bool,
    pub date_picker_month: NaiveDate,
    pub est_pomodoros: u32,
    pub show_details: bool,
    pub focus_requested: bool,
    pub attachments: Vec<PathBuf>,
    pub drop_zone_rect: Option<egui::Rect>,
    pub file_picker: Option<PendingFilePicker>,
}

impl Default for QuickAddState {
    fn default() -> Self {
        Self {
            open: false,
            title: String::new(),
            description: String::new(),
            quadrant: EisenhowerQuadrant::Q1,
            subject_id: None,
            deadline_str: String::new(),
            deadline_error: None,
            date_picker_open: false,
            date_picker_month: Local::now().date_naive(),
            est_pomodoros: 1,
            show_details: false,
            focus_requested: false,
            attachments: Vec::new(),
            drop_zone_rect: None,
            file_picker: None,
        }
    }
}

pub struct AppState {
    pub workspace: Workspace,
    pub toasts: ToastManager,
    pub active_tab: AppTab,
    pub zen_mode: bool,
    pub selected_subject_id: Option<String>,
    pub study: StudyViewsState,

    pub pomodoro: PomodoroState,
    pub eisenhower: EisenhowerViewState,
    pub viewing_task_id: Option<String>,
    pub quick_add: QuickAddState,
    pub editing_sticky_id: Option<String>,
    pub close_confirm_open: bool,
    pub close_confirm_error: Option<String>,
    pub allow_close_with_unsaved: bool,
    pub theme_refresh_requested: bool,
}

impl AppState {
    pub fn new() -> Self {
        let root = resolve_initial_workspace_root();
        let workspace = Workspace::load(&root).unwrap_or_else(|_| {
            Workspace::load(std::env::temp_dir().join("CorgiStudy"))
                .expect("fallback workspace initialization")
        });

        let pomodoro = PomodoroState::from_settings(&workspace.settings);

        Self {
            workspace,
            toasts: ToastManager::new(),
            active_tab: AppTab::Dashboard,
            zen_mode: false,
            selected_subject_id: None,
            study: StudyViewsState::default(),
            pomodoro,
            eisenhower: EisenhowerViewState::default(),
            viewing_task_id: None,
            quick_add: QuickAddState::default(),
            editing_sticky_id: None,
            close_confirm_open: false,
            close_confirm_error: None,
            allow_close_with_unsaved: false,
            theme_refresh_requested: true,
        }
    }

    /// Attempts to persist the currently open note if it has unsaved edits.
    /// Returns `true` if clean or saved successfully, `false` if saving failed
    /// (preserving `editor_buffer` and `dirty = true`).
    pub fn flush_dirty_note(&mut self) -> bool {
        if !self.study.notes.dirty {
            return true;
        }
        let Some(note_id) = self.study.notes.open_note_id.clone() else {
            self.study.notes.dirty = false;
            self.study.notes.last_edit_at = None;
            return true;
        };
        let content = self.study.notes.editor_buffer.clone();
        match self.workspace.save_note_content(&note_id, &content) {
            Ok(()) => {
                self.study.notes.dirty = false;
                self.study.notes.last_edit_at = None;
                self.study.notes.last_save_error = None;
                true
            }
            Err(err) => {
                let msg = err.to_string();
                self.study.notes.last_save_error = Some(msg.clone());
                self.toasts.error("Không lưu được ghi chú", Some(msg));
                false
            }
        }
    }

    /// Debounced auto-save (~1.5s after last keystroke) so edits are not lost on abrupt close.
    pub fn maybe_autosave_note(&mut self) {
        if !self.study.notes.dirty || self.study.notes.last_save_error.is_some() {
            return;
        }
        if let Some(last) = self.study.notes.last_edit_at {
            if last.elapsed() >= Duration::from_millis(1500) {
                let _ = self.flush_dirty_note();
            }
        }
    }

    /// Starts a Pomodoro Work session linked to the specified task ID.
    pub fn start_pomodoro_for_task(&mut self, task_id: String) {
        let task_title = self
            .workspace
            .tasks
            .iter()
            .find(|t| t.id == task_id)
            .map(|t| t.title.clone());

        self.pomodoro.set_mode(&self.workspace.settings, PomodoroSessionKind::Work);
        self.pomodoro.linked_task_id = Some(task_id);
        self.pomodoro.running = true;
        self.pomodoro.last_tick = Some(Instant::now());
        self.pomodoro.started_at_ms = Some(now_ms());
        self.pomodoro.completion_modal_open = false;

        if let Some(title) = task_title {
            self.toasts.info(format!("Bắt đầu Pomodoro: {title}"));
        } else {
            self.toasts.info("Bắt đầu phiên Pomodoro mới");
        }
    }

    /// Signals that the UI theme/font scale should be re-applied on the next frame.
    pub fn request_theme_refresh(&mut self) {
        self.theme_refresh_requested = true;
    }

    /// Applies the workspace's theme mode, color scheme, and font size to `egui::Context`.
    pub fn sync_theme(&mut self, ctx: &egui::Context) {
        let ui_mode = core_to_ui_theme(self.workspace.settings.theme);
        let ui_scheme = core_to_ui_scheme(self.workspace.settings.color_scheme);
        let font_scale = (self.workspace.settings.font_size / 14.0).clamp(0.75, 1.60);
        corgi_ui::apply_theme_with_scheme(ctx, ui_mode, ui_scheme, font_scale);
        self.theme_refresh_requested = false;
    }

    /// Resets cached derived state, active modal/selection IDs, and idle timer settings
    /// after replacing `self.workspace` (e.g. workspace switch or backup restore).
    pub fn reset_transient_state_after_workspace_reload(&mut self) {
        self.selected_subject_id = None;

        self.eisenhower.cached_revision = 0;
        self.eisenhower.buckets = EisenhowerIndexBuckets::default();
        self.eisenhower.selected_task_id = None;
        self.eisenhower.dragged_task_id = None;
        self.eisenhower.filter_subject_id = None;
        self.eisenhower.editing_task_id = None;
        self.eisenhower.last_deleted_task = None;
        self.eisenhower.task_card_rects.clear();
        self.eisenhower.edit_attachments.clear();
        self.eisenhower.edit_staged_files.clear();
        self.eisenhower.edit_removed_paths.clear();
        self.eisenhower.edit_drop_zone_rect = None;
        self.eisenhower.file_picker = None;
        self.eisenhower.urgency_banner_dismissed_rev = 0;

        self.study.notes.cached_notes_rev = 0;
        self.study.notes.marked_dates.clear();
        self.study.notes.unload_buffer();

        self.study.subjects.editing_id = None;
        self.study.subjects.delete_confirm_id = None;
        self.study.files.editing_note_file_id = None;
        self.study.files.file_picker = None;
        self.study.exam_prep.editing_note_file_id = None;
        self.study.exam_prep.file_picker = None;
        self.study.school.editing_id = None;
        self.editing_sticky_id = None;

        self.pomodoro.linked_task_id = None;
        self.pomodoro.completed_task_id = None;
        self.pomodoro.completion_modal_open = false;
        if !self.pomodoro.running {
            self.pomodoro
                .set_mode(&self.workspace.settings, self.pomodoro.mode);
        }
    }

    /// Ensures Eisenhower index buckets are up to date with `workspace.revisions.tasks`
    /// and current filters (zero per-frame task cloning).
    pub fn ensure_eisenhower_cache(&mut self) {
        let rev = self.workspace.revisions.tasks;
        let cache_valid = self.eisenhower.cached_revision == rev
            && self.eisenhower.cached_subject_filter == self.eisenhower.filter_subject_id
            && self.eisenhower.cached_search == self.eisenhower.search_query
            && self.eisenhower.cached_show_completed == self.eisenhower.show_completed;

        if cache_valid {
            return;
        }

        let filter = TaskFilter {
            subject_id: self.eisenhower.filter_subject_id.clone(),
            include_completed: self.eisenhower.show_completed,
            search_query: if self.eisenhower.search_query.trim().is_empty() {
                None
            } else {
                Some(self.eisenhower.search_query.clone())
            },
        };
        self.eisenhower.buckets = partition_task_indices(&self.workspace.tasks, &filter);
        self.eisenhower.cached_revision = rev;
        self.eisenhower.cached_subject_filter = self.eisenhower.filter_subject_id.clone();
        self.eisenhower.cached_search = self.eisenhower.search_query.clone();
        self.eisenhower.cached_show_completed = self.eisenhower.show_completed;
    }

    /// Starts or resumes the Pomodoro timer.
    pub fn start_or_resume_pomodoro(&mut self) {
        if self.pomodoro.remaining_secs == 0 {
            let secs = PomodoroState::duration_for_mode(&self.workspace.settings, self.pomodoro.mode);
            self.pomodoro.total_secs = secs;
            self.pomodoro.remaining_secs = secs;
        }
        self.pomodoro.running = true;
        self.pomodoro.last_tick = Some(Instant::now());
        if self.pomodoro.started_at_ms.is_none() {
            self.pomodoro.started_at_ms = Some(now_ms());
        }
    }

    /// Pauses the Pomodoro timer.
    pub fn pause_pomodoro(&mut self) {
        self.pomodoro.running = false;
        self.pomodoro.last_tick = None;
    }

    /// Resets the current Pomodoro mode timer.
    pub fn reset_pomodoro(&mut self) {
        let mode = self.pomodoro.mode;
        self.pomodoro.set_mode(&self.workspace.settings, mode);
    }

    /// Skips the current Pomodoro phase cleanly without recording a completed work session.
    #[allow(dead_code)]
    pub fn skip_pomodoro(&mut self) {
        let next_mode = match self.pomodoro.mode {
            PomodoroSessionKind::Work => PomodoroSessionKind::ShortBreak,
            PomodoroSessionKind::ShortBreak | PomodoroSessionKind::LongBreak => {
                PomodoroSessionKind::Work
            }
        };
        self.pomodoro.set_mode(&self.workspace.settings, next_mode);
    }

    /// Advances the Pomodoro timer using wall-clock `Instant` delta.
    pub fn tick_pomodoro(&mut self) {
        if !self.pomodoro.running {
            return;
        }

        let now = Instant::now();
        let last = match self.pomodoro.last_tick {
            Some(t) => t,
            None => {
                self.pomodoro.last_tick = Some(now);
                return;
            }
        };

        let elapsed_secs = now.duration_since(last).as_secs();
        if elapsed_secs == 0 {
            return;
        }

        self.pomodoro.last_tick = Some(last + Duration::from_secs(elapsed_secs));
        let dec = elapsed_secs.min(u64::from(self.pomodoro.remaining_secs)) as u32;
        self.pomodoro.remaining_secs = self.pomodoro.remaining_secs.saturating_sub(dec);

        if self.pomodoro.remaining_secs == 0 {
            self.on_pomodoro_finished();
        }
    }

    fn on_pomodoro_finished(&mut self) {
        self.pomodoro.running = false;
        self.pomodoro.last_tick = None;

        let ended = now_ms();
        let started = self.pomodoro.started_at_ms.take().unwrap_or(ended);
        let duration_minutes = (self.pomodoro.total_secs / 60).max(1);
        let finished_mode = self.pomodoro.mode;

        let linked_subject = self.pomodoro.linked_task_id.as_ref().and_then(|tid| {
            self.workspace
                .tasks
                .iter()
                .find(|t| &t.id == tid)
                .and_then(|t| t.subject_id.clone())
        });

        let session = PomodoroSession {
            id: new_id(),
            kind: finished_mode,
            started_at: started,
            ended_at: ended,
            duration_minutes,
            completed: true,
            task_id: self.pomodoro.linked_task_id.clone(),
            subject_id: linked_subject,
            extra: Default::default(),
        };
        self.workspace.pomodoro.record_session(session);
        self.workspace.revisions.pomodoro = self.workspace.revisions.pomodoro.wrapping_add(1);
        let _ = self.workspace.save_pomodoro();

        if finished_mode == PomodoroSessionKind::Work {
            self.pomodoro.completed_work_cycles =
                self.pomodoro.completed_work_cycles.saturating_add(1);

            if let Some(ref tid) = self.pomodoro.linked_task_id {
                if let Some(task) = self.workspace.tasks.iter_mut().find(|t| &t.id == tid) {
                    task.pomodoros_spent = task.pomodoros_spent.saturating_add(1);
                    task.updated_at = Some(ended);
                    self.workspace.revisions.tasks = self.workspace.revisions.tasks.wrapping_add(1);
                    let _ = self.workspace.save_tasks();
                }
                self.pomodoro.completed_task_id = Some(tid.clone());
                self.pomodoro.completion_modal_open = true;
            } else {
                self.toasts
                    .success("Hoàn thành phiên tập trung! Hãy nghỉ ngơi một chút.");
                let cycles_target = self
                    .workspace
                    .settings
                    .pomodoro_cycles_before_long_break
                    .max(1);
                #[allow(unknown_lints, clippy::manual_is_multiple_of)]
                let next_mode = if self.pomodoro.completed_work_cycles % cycles_target == 0 {
                    PomodoroSessionKind::LongBreak
                } else {
                    PomodoroSessionKind::ShortBreak
                };
                self.pomodoro.set_mode(&self.workspace.settings, next_mode);
            }
        } else {
            self.toasts.info("Hết giờ nghỉ, quay lại học thôi.");
            self.pomodoro
                .set_mode(&self.workspace.settings, PomodoroSessionKind::Work);
        }
    }

    /// Returns true ONLY when background 1Hz ticking is genuinely needed
    /// (Pomodoro running) so idle CPU stays at ~0%.
    pub fn needs_1hz_repaint(&self) -> bool {
        self.pomodoro.running
    }

    /// Cycles theme mode: Light -> Dark -> Auto -> Light, saves settings, and triggers refresh.
    pub fn cycle_theme_mode(&mut self) {
        self.workspace.settings.theme = match self.workspace.settings.theme {
            CoreThemeMode::Light => CoreThemeMode::Dark,
            CoreThemeMode::Dark => CoreThemeMode::Auto,
            CoreThemeMode::Auto => CoreThemeMode::Light,
        };
        self.workspace.revisions.settings = self.workspace.revisions.settings.wrapping_add(1);
        let _ = self.workspace.save_settings();
        self.request_theme_refresh();
        let label = match self.workspace.settings.theme {
            CoreThemeMode::Light => "Sáng (Warm Paper & Matcha)",
            CoreThemeMode::Dark => "Tối (Midnight Café)",
            CoreThemeMode::Auto => "Giao diện tự đổi (18h–6h)",
        };
        self.toasts
            .replace_info_prefix("Giao diện:", format!("Giao diện: {label}"));
    }

    /// Records a file opened or revealed in Finder for the Dashboard "Học tiếp" card (keeps latest 5).
    pub fn record_recent_file(&mut self, stored_path: &str) {
        let trimmed = stored_path.trim();
        if trimmed.is_empty() {
            return;
        }
        let matched = self
            .workspace
            .files
            .iter()
            .find(|f| f.relative_path == trimmed);
        let name = matched
            .map(|f| f.name.clone())
            .or_else(|| {
                std::path::Path::new(trimmed)
                    .file_name()
                    .and_then(|s| s.to_str())
                    .map(|s| s.to_string())
            })
            .unwrap_or_else(|| trimmed.to_string());
        let subject_id = matched.and_then(|f| f.subject_id.clone());

        self.workspace
            .settings
            .recent_files
            .retain(|r| r.path != trimmed);
        self.workspace.settings.recent_files.insert(
            0,
            RecentOpenedFile {
                name,
                path: trimmed.to_string(),
                subject_id,
                opened_at: now_ms(),
            },
        );
        self.workspace.settings.recent_files.truncate(5);
        self.workspace.revisions.settings = self.workspace.revisions.settings.wrapping_add(1);
        let _ = self.workspace.save_settings();
    }

    /// Parses an optional deadline string (`DD/MM/YYYY` or `YYYY-MM-DD`) into local
    /// end-of-day (`23:59:59`) UTC milliseconds.
    ///
    /// Distinguishes an empty field (`Ok(None)`) from invalid input (`Err(...)`).
    pub fn parse_deadline_input(input: &str) -> Result<Option<i64>, String> {
        let trimmed = input.trim();
        if trimmed.is_empty() {
            return Ok(None);
        }
        let date = NaiveDate::parse_from_str(trimmed, "%d/%m/%Y")
            .or_else(|_| NaiveDate::parse_from_str(trimmed, "%Y-%m-%d"))
            .map_err(|_| {
                "Ngày không hợp lệ. Hãy chọn ngày hoặc nhập 30/11/2026.".to_string()
            })?;
        let dt = date
            .and_hms_opt(23, 59, 59)
            .ok_or_else(|| "Ngày không hợp lệ. Hãy chọn ngày hoặc nhập 30/11/2026.".to_string())?;
        use chrono::TimeZone;
        let local_dt = Local
            .from_local_datetime(&dt)
            .earliest()
            .or_else(|| Local.from_local_datetime(&dt).latest())
            .ok_or_else(|| "Ngày không hợp lệ. Hãy chọn ngày hoặc nhập 30/11/2026.".to_string())?;
        Ok(Some(local_dt.timestamp_millis()))
    }

    /// Formats a UTC ms deadline into `DD/MM/YYYY` for display & editing.
    pub fn format_deadline_input(deadline_ms: Option<i64>) -> String {
        let Some(ms) = deadline_ms else {
            return String::new();
        };
        chrono::DateTime::from_timestamp_millis(ms)
            .map(|dt| dt.with_timezone(&Local).format("%d/%m/%Y").to_string())
            .unwrap_or_default()
    }
}

pub fn core_to_ui_theme(mode: CoreThemeMode) -> UiThemeMode {
    match mode {
        CoreThemeMode::Light => UiThemeMode::Light,
        CoreThemeMode::Dark => UiThemeMode::Dark,
        CoreThemeMode::Auto => UiThemeMode::Auto,
    }
}

pub fn core_to_ui_scheme(scheme: CoreColorScheme) -> UiColorScheme {
    match scheme {
        CoreColorScheme::Matcha => UiColorScheme::Matcha,
        CoreColorScheme::Ocean => UiColorScheme::Ocean,
        CoreColorScheme::WarmCream => UiColorScheme::WarmCream,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::Datelike;

    #[test]
    fn qa04_parse_deadline_distinguishes_empty_and_invalid_dates() {
        assert_eq!(AppState::parse_deadline_input(""), Ok(None));
        assert_eq!(AppState::parse_deadline_input("   "), Ok(None));

        // Invalid calendar dates must return Err, never Ok(None)
        assert!(AppState::parse_deadline_input("2026-02-30").is_err());
        assert!(AppState::parse_deadline_input("30/02/2026").is_err());
        assert!(AppState::parse_deadline_input("2025-02-29").is_err());
        assert!(AppState::parse_deadline_input("abc").is_err());

        // Leap year & both DD/MM/YYYY and YYYY-MM-DD formats
        let leap_ms = AppState::parse_deadline_input("29/02/2024")
            .unwrap()
            .expect("valid leap date");
        let leap_local = chrono::DateTime::from_timestamp_millis(leap_ms)
            .unwrap()
            .with_timezone(&Local);
        assert_eq!(leap_local.year(), 2024);
        assert_eq!(leap_local.month(), 2);
        assert_eq!(leap_local.day(), 29);

        let iso_ms = AppState::parse_deadline_input("2026-11-30")
            .unwrap()
            .expect("valid iso date");
        let vi_ms = AppState::parse_deadline_input("30/11/2026")
            .unwrap()
            .expect("valid vi date");
        assert_eq!(iso_ms, vi_ms);
        assert_eq!(AppState::format_deadline_input(Some(vi_ms)), "30/11/2026");
    }

    #[test]
    fn pomodoro_finish_increments_linked_task_by_one() {
        let tmp = std::env::temp_dir().join(format!(
            "corgi_app_pomo_test_{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&tmp);
        let mut ws = Workspace::load(&tmp).unwrap();
        let task = Task::new("Ôn tập thuật toán", EisenhowerQuadrant::Q1);
        let task_id = task.id.clone();
        ws.tasks.push(task);
        ws.save_tasks().unwrap();

        let pomodoro = PomodoroState::from_settings(&ws.settings);
        let mut state = AppState {
            workspace: ws,
            toasts: ToastManager::new(),
            active_tab: AppTab::Pomodoro,
            zen_mode: false,
            selected_subject_id: None,
            study: StudyViewsState::default(),
            pomodoro,
            eisenhower: EisenhowerViewState::default(),
            viewing_task_id: None,
            quick_add: QuickAddState::default(),
            editing_sticky_id: None,
            close_confirm_open: false,
            close_confirm_error: None,
            allow_close_with_unsaved: false,
            theme_refresh_requested: false,
        };

        state.start_pomodoro_for_task(task_id.clone());
        state.pomodoro.total_secs = 60;
        state.pomodoro.remaining_secs = 0;
        state.on_pomodoro_finished();

        let updated = state
            .workspace
            .tasks
            .iter()
            .find(|t| t.id == task_id)
            .expect("linked task exists");
        assert_eq!(updated.pomodoros_spent, 1);
        assert_eq!(state.workspace.pomodoro.total_sessions, 1);
        assert!(state.pomodoro.completion_modal_open);

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn ba08_parse_custom_focus_minutes_validation() {
        assert_eq!(PomodoroState::parse_custom_focus_minutes("25"), Ok(25));
        assert_eq!(PomodoroState::parse_custom_focus_minutes("40"), Ok(40));
        assert_eq!(PomodoroState::parse_custom_focus_minutes(" 60 "), Ok(60));
        assert_eq!(PomodoroState::parse_custom_focus_minutes("180"), Ok(180));

        assert!(PomodoroState::parse_custom_focus_minutes("").is_err());
        assert!(PomodoroState::parse_custom_focus_minutes("   ").is_err());
        assert!(PomodoroState::parse_custom_focus_minutes("0").is_err());
        assert!(PomodoroState::parse_custom_focus_minutes("-10").is_err());
        assert!(PomodoroState::parse_custom_focus_minutes("25.5").is_err());
        assert!(PomodoroState::parse_custom_focus_minutes("25,5").is_err());
        assert!(PomodoroState::parse_custom_focus_minutes("abc").is_err());
        assert!(PomodoroState::parse_custom_focus_minutes("181").is_err());
    }

    #[test]
    fn workspace_reload_resets_eisenhower_cache_and_prevents_oob_panic() {
        let base = std::env::temp_dir().join(format!(
            "corgi_app_reload_cache_test_{}",
            std::process::id()
        ));
        let ws1_root = base.join("ws1");
        let ws2_root = base.join("ws2");
        let _ = std::fs::remove_dir_all(&base);

        let mut ws1 = Workspace::load(&ws1_root).unwrap();
        ws1.tasks.push(Task::new("Task 1", EisenhowerQuadrant::Q1));
        ws1.tasks.push(Task::new("Task 2", EisenhowerQuadrant::Q2));
        ws1.tasks.push(Task::new("Task 3", EisenhowerQuadrant::Q3));
        ws1.save_tasks().unwrap();

        let ws2 = Workspace::load(&ws2_root).unwrap();
        assert_eq!(ws1.revisions.tasks, 1);
        assert_eq!(ws2.revisions.tasks, 1);
        assert!(ws2.tasks.is_empty());

        let pomodoro = PomodoroState::from_settings(&ws1.settings);
        let mut state = AppState {
            workspace: ws1,
            toasts: ToastManager::new(),
            active_tab: AppTab::Eisenhower,
            zen_mode: false,
            selected_subject_id: None,
            study: StudyViewsState::default(),
            pomodoro,
            eisenhower: EisenhowerViewState::default(),
            viewing_task_id: None,
            quick_add: QuickAddState::default(),
            editing_sticky_id: None,
            close_confirm_open: false,
            close_confirm_error: None,
            allow_close_with_unsaved: false,
            theme_refresh_requested: false,
        };

        state.ensure_eisenhower_cache();
        assert_eq!(state.eisenhower.buckets.q1.len(), 1);
        assert_eq!(state.eisenhower.buckets.q2.len(), 1);
        assert_eq!(state.eisenhower.buckets.q3.len(), 1);

        state.workspace = ws2;
        state.reset_transient_state_after_workspace_reload();
        state.ensure_eisenhower_cache();

        assert!(state.eisenhower.buckets.q1.is_empty());
        assert!(state.eisenhower.buckets.q2.is_empty());
        assert!(state.eisenhower.buckets.q3.is_empty());
        assert!(state.eisenhower.buckets.q4.is_empty());

        let _ = std::fs::remove_dir_all(&base);
    }
}
