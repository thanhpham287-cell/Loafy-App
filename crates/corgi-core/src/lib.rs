pub mod backup;
pub mod eisenhower;
pub mod error;
pub mod gpa;
pub mod models;
pub mod workspace;

pub use backup::{create_backup, list_backups, restore_backup, BackupInfo, RestoreReport};
pub use eisenhower::{
    compare_tasks_in_quadrant, detect_q2_promotion_suggestions, move_task_to_quadrant_number,
    partition_task_indices, partition_tasks, promote_tasks_to_q1, EisenhowerIndexBuckets,
    EisenhowerMatrix, TaskFilter, UrgencySuggestion, DEFAULT_URGENCY_THRESHOLD_MS,
};
pub use error::{CoreError, Result};
pub use gpa::{
    calculate_cumulative_gpa, calculate_semester_gpa, calculate_subject_average, score_10_to_4,
    score_10_to_letter, CumulativeGpaSummary, SemesterGpaSummary, SubjectAverage,
};
pub use models::{
    default_workspace_root, new_id, normalize_nfc, now_ms, slugify, AmbientPreset, AudioPresets,
    ColorScheme, EisenhowerQuadrant, GradeItem, GradeSemester, LibraryFile, NoteIndexItem,
    PomodoroSession, PomodoroSessionKind, PomodoroStats, RecentOpenedFile, SchoolLink, Settings,
    StickyNote,
    Subject, SubjectGrades, Task, TaskAttachment, ThemeMode, TimetableSlot,
    STANDARD_LIBRARY_SUBFOLDERS,
};
pub use workspace::{
    active_workspace_config_path, atomic_write_bytes, atomic_write_json,
    load_saved_workspace_root, load_workspace_root_from, resolve_initial_workspace_root,
    sanitize_relative_path, save_workspace_root_pointer, save_workspace_root_to, Workspace,
    WorkspaceRevisions,
};
