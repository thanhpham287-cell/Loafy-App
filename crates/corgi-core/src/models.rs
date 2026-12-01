use std::collections::BTreeMap;

use chrono::{Local, Timelike, Utc};
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use serde_json::Value;
use unicode_normalization::UnicodeNormalization;
use uuid::Uuid;

/// Standard 7 subfolders created inside `Library/<subject-slug>/` for every subject.
pub const STANDARD_LIBRARY_SUBFOLDERS: [&str; 7] = [
    "01_Tai_lieu",
    "02_Bai_tap",
    "03_De_thi",
    "04_Hinh_anh",
    "05_Media",
    "06_Ghi_chu",
    "99_Khac",
];

/// Default workspace path (`$HOME/CorgiStudy` on Unix/macOS, `%USERPROFILE%\CorgiStudy` on Windows).
pub fn default_workspace_root() -> std::path::PathBuf {
    if let Ok(home) = std::env::var("HOME").or_else(|_| std::env::var("USERPROFILE")) {
        std::path::PathBuf::from(home).join("CorgiStudy")
    } else {
        std::path::PathBuf::from("CorgiStudy")
    }
}

/// Returns current UTC timestamp in milliseconds since Unix epoch.
pub fn now_ms() -> i64 {
    Utc::now().timestamp_millis()
}

/// Generates a new UUID v4 string.
pub fn new_id() -> String {
    Uuid::new_v4().to_string()
}

/// Normalizes a string (e.g. macOS APFS/HFS+ decomposed NFD filenames) into Unicode NFC
/// so embedded Vietnamese subset fonts render every diacritic without `??` placeholders.
pub fn normalize_nfc(input: &str) -> String {
    input.nfc().collect()
}

/// Converts a subject or note name into an ASCII lowercase hyphenated slug
/// (handling Vietnamese diacritics cleanly, e.g. `"hệ thống thông tin"` -> `"he-thong-thong-tin"`).
pub fn slugify(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut prev_dash = true;

    for ch in input.chars() {
        let mapped = match ch {
            'a' | 'à' | 'á' | 'ả' | 'ã' | 'ạ' | 'ă' | 'ằ' | 'ắ' | 'ẳ' | 'ẵ' | 'ặ' | 'â' | 'ầ'
            | 'ấ' | 'ẩ' | 'ẫ' | 'ậ' | 'A' | 'À' | 'Á' | 'Ả' | 'Ã' | 'Ạ' | 'Ă' | 'Ằ' | 'Ắ'
            | 'Ẳ' | 'Ẵ' | 'Ặ' | 'Â' | 'Ầ' | 'Ấ' | 'Ẩ' | 'Ẫ' | 'Ậ' => Some('a'),
            'e' | 'è' | 'é' | 'ẻ' | 'ẽ' | 'ẹ' | 'ê' | 'ề' | 'ế' | 'ể' | 'ễ' | 'ệ' | 'E' | 'È'
            | 'É' | 'Ẻ' | 'Ẽ' | 'Ẹ' | 'Ê' | 'Ề' | 'Ế' | 'Ể' | 'Ễ' | 'Ệ' => Some('e'),
            'i' | 'ì' | 'í' | 'ỉ' | 'ĩ' | 'ị' | 'I' | 'Ì' | 'Í' | 'Ỉ' | 'Ĩ' | 'Ị' => Some('i'),
            'o' | 'ò' | 'ó' | 'ỏ' | 'õ' | 'ọ' | 'ô' | 'ồ' | 'ố' | 'ổ' | 'ỗ' | 'ộ' | 'ơ' | 'ờ'
            | 'ớ' | 'ở' | 'ỡ' | 'ợ' | 'O' | 'Ò' | 'Ó' | 'Ỏ' | 'Õ' | 'Ọ' | 'Ô' | 'Ồ' | 'Ố'
            | 'Ổ' | 'Ỗ' | 'Ộ' | 'Ơ' | 'Ờ' | 'Ớ' | 'Ở' | 'Ỡ' | 'Ợ' => Some('o'),
            'u' | 'ù' | 'ú' | 'ủ' | 'ũ' | 'ụ' | 'ư' | 'ừ' | 'ứ' | 'ử' | 'ữ' | 'ự' | 'U' | 'Ù'
            | 'Ú' | 'Ủ' | 'Ũ' | 'Ụ' | 'Ư' | 'Ừ' | 'Ứ' | 'Ử' | 'Ữ' | 'Ự' => Some('u'),
            'y' | 'ỳ' | 'ý' | 'ỷ' | 'ỹ' | 'ỵ' | 'Y' | 'Ỳ' | 'Ý' | 'Ỷ' | 'Ỹ' | 'Ỵ' => Some('y'),
            'đ' | 'Đ' => Some('d'),
            c if c.is_ascii_alphanumeric() => Some(c.to_ascii_lowercase()),
            // Skip combining marks from NFD decomposed Vietnamese text
            '\u{0300}'..='\u{036F}' => None,
            _ => {
                if !prev_dash {
                    out.push('-');
                    prev_dash = true;
                }
                None
            }
        };

        if let Some(c) = mapped {
            out.push(c);
            prev_dash = false;
        }
    }

    while out.ends_with('-') {
        out.pop();
    }
    if out.is_empty() {
        "untitled".to_string()
    } else {
        out
    }
}

fn default_subject_color() -> String {
    "#F5A623".to_string()
}

fn default_subject_icon() -> String {
    "folder".to_string()
}

fn default_subject_type() -> String {
    "subject".to_string()
}

fn default_task_status() -> String {
    "todo".to_string()
}

fn default_file_status() -> String {
    "chua-xem".to_string()
}

fn default_sticky_color() -> String {
    "#FEF08A".to_string()
}

fn default_true() -> bool {
    true
}

fn default_manual_type() -> String {
    "manual".to_string()
}

fn default_font_size() -> f32 {
    14.0
}

fn default_lofi_volume() -> f32 {
    0.6
}

fn default_ambient_volume() -> f32 {
    0.4
}

fn default_pomodoro_work() -> u32 {
    25
}

fn default_pomodoro_short_break() -> u32 {
    5
}

fn default_pomodoro_long_break() -> u32 {
    20
}

fn default_pomodoro_cycles() -> u32 {
    4
}

/// Subject metadata stored in `AppData/subjects.json`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Subject {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub slug: String,
    #[serde(default = "default_subject_color")]
    pub color: String,
    #[serde(default = "default_subject_icon")]
    pub icon: String,
    #[serde(default)]
    pub relative_path: String,
    #[serde(rename = "type", default = "default_subject_type")]
    pub subject_type: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub semester: Option<String>,
    #[serde(default)]
    pub created_at: i64,
    #[serde(default)]
    pub updated_at: i64,
    #[serde(flatten)]
    pub extra: BTreeMap<String, Value>,
}

impl Subject {
    /// Creates a new `Subject` with generated UUID, slug, and standard `Library/<slug>` path.
    pub fn new(name: impl Into<String>, color: impl Into<String>, semester: Option<String>) -> Self {
        let name = name.into();
        let slug = slugify(&name);
        let ts = now_ms();
        Self {
            id: new_id(),
            name,
            relative_path: format!("Library/{}", slug),
            slug,
            color: color.into(),
            icon: default_subject_icon(),
            subject_type: default_subject_type(),
            semester,
            created_at: ts,
            updated_at: ts,
            extra: BTreeMap::new(),
        }
    }
}

/// Eisenhower Matrix quadrant (`1..=4`).
///
/// Serializes as integer `1..=4` for 100% compatibility with `tasks.json`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub enum EisenhowerQuadrant {
    /// Q1: Important & Urgent (Do first)
    Q1 = 1,
    /// Q2: Important & Not Urgent (Schedule)
    #[default]
    Q2 = 2,
    /// Q3: Not Important & Urgent (Delegate)
    Q3 = 3,
    /// Q4: Not Important & Not Urgent (Eliminate)
    Q4 = 4,
}

impl EisenhowerQuadrant {
    /// Converts `1..=4` into `EisenhowerQuadrant`.
    pub fn from_number(n: u8) -> Option<Self> {
        match n {
            1 => Some(Self::Q1),
            2 => Some(Self::Q2),
            3 => Some(Self::Q3),
            4 => Some(Self::Q4),
            _ => None,
        }
    }

    /// Returns numeric quadrant (`1..=4`).
    pub fn as_number(self) -> u8 {
        self as u8
    }

    /// Derives quadrant from `(is_important, is_urgent)`.
    pub fn from_flags(is_important: bool, is_urgent: bool) -> Self {
        match (is_important, is_urgent) {
            (true, true) => Self::Q1,
            (true, false) => Self::Q2,
            (false, true) => Self::Q3,
            (false, false) => Self::Q4,
        }
    }

    /// Returns `(is_important, is_urgent)` matching this quadrant.
    pub fn to_flags(self) -> (bool, bool) {
        match self {
            Self::Q1 => (true, true),
            Self::Q2 => (true, false),
            Self::Q3 => (false, true),
            Self::Q4 => (false, false),
        }
    }

    /// Returns short code `"Q1"`..`"Q4"`.
    pub fn short_label(self) -> &'static str {
        match self {
            Self::Q1 => "Q1",
            Self::Q2 => "Q2",
            Self::Q3 => "Q3",
            Self::Q4 => "Q4",
        }
    }

    /// Returns human-readable description.
    pub fn title(self) -> &'static str {
        match self {
            Self::Q1 => "Làm ngay (Quan trọng & Khẩn cấp)",
            Self::Q2 => "Lên lịch (Quan trọng & Không khẩn cấp)",
            Self::Q3 => "Ủy thác (Không quan trọng & Khẩn cấp)",
            Self::Q4 => "Loại bỏ (Không quan trọng & Không khẩn cấp)",
        }
    }
}

impl Serialize for EisenhowerQuadrant {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_u8(self.as_number())
    }
}

impl<'de> Deserialize<'de> for EisenhowerQuadrant {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let value = Value::deserialize(deserializer)?;
        match value {
            Value::Number(n) => {
                if let Some(u) = n.as_u64() {
                    if let Some(q) = u8::try_from(u).ok().and_then(Self::from_number) {
                        return Ok(q);
                    }
                }
                Err(serde::de::Error::custom(format!("invalid quadrant number: {n}")))
            }
            Value::String(s) => match s.trim().to_ascii_uppercase().as_str() {
                "1" | "Q1" => Ok(Self::Q1),
                "2" | "Q2" => Ok(Self::Q2),
                "3" | "Q3" => Ok(Self::Q3),
                "4" | "Q4" => Ok(Self::Q4),
                _ => Err(serde::de::Error::custom(format!("invalid quadrant string: {s}"))),
            },
            other => Err(serde::de::Error::custom(format!(
                "expected integer 1..=4 for eisenhowerQuadrant, got {other}"
            ))),
        }
    }
}

/// Path-only file attachment linked to a [`Task`] (never copies physical bytes).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TaskAttachment {
    pub id: String,
    pub name: String,
    pub file_path: String,
    #[serde(default)]
    pub note: String,
    #[serde(default)]
    pub created_at: i64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct TaskRaw {
    id: String,
    title: String,
    #[serde(default)]
    description: String,
    #[serde(default)]
    subject_id: Option<String>,
    #[serde(default)]
    related_file_ids: Vec<String>,
    #[serde(default)]
    attachments: Vec<TaskAttachment>,
    #[serde(default)]
    lms_url: Option<String>,
    #[serde(default)]
    links: Vec<String>,
    #[serde(default)]
    is_important: bool,
    #[serde(default)]
    is_urgent: bool,
    #[serde(default)]
    eisenhower_quadrant: Option<EisenhowerQuadrant>,
    #[serde(default = "default_task_status")]
    status: String,
    #[serde(default)]
    completed: Option<bool>,
    #[serde(default, alias = "dueDate")]
    deadline: Option<i64>,
    #[serde(default, alias = "pomodoros_spent")]
    pomodoros_spent: u32,
    #[serde(default, alias = "pomodoros_estimated", alias = "estimatedPomodoros")]
    pomodoros_estimated: u32,
    #[serde(default)]
    created_at: i64,
    #[serde(default)]
    updated_at: Option<i64>,
    #[serde(default)]
    completed_at: Option<i64>,
    #[serde(flatten)]
    extra: BTreeMap<String, Value>,
}

/// Task item stored in `AppData/tasks.json`.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Task {
    pub id: String,
    pub title: String,
    #[serde(default)]
    pub description: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub subject_id: Option<String>,
    #[serde(default)]
    pub related_file_ids: Vec<String>,
    #[serde(default)]
    pub attachments: Vec<TaskAttachment>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lms_url: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub links: Vec<String>,
    #[serde(default)]
    pub is_important: bool,
    #[serde(default)]
    pub is_urgent: bool,
    pub eisenhower_quadrant: EisenhowerQuadrant,
    #[serde(default = "default_task_status")]
    pub status: String,
    #[serde(default)]
    pub completed: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub deadline: Option<i64>,
    #[serde(default)]
    pub pomodoros_spent: u32,
    #[serde(default)]
    pub pomodoros_estimated: u32,
    #[serde(default)]
    pub created_at: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub updated_at: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub completed_at: Option<i64>,
    #[serde(flatten)]
    pub extra: BTreeMap<String, Value>,
}

impl<'de> Deserialize<'de> for Task {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let raw = TaskRaw::deserialize(deserializer)?;
        let quadrant = raw.eisenhower_quadrant.unwrap_or_else(|| {
            EisenhowerQuadrant::from_flags(raw.is_important, raw.is_urgent)
        });
        let completed = raw
            .completed
            .unwrap_or_else(|| raw.status.eq_ignore_ascii_case("done"));
        let status = if completed && !raw.status.eq_ignore_ascii_case("done") {
            "done".to_string()
        } else {
            raw.status
        };
        Ok(Self {
            id: raw.id,
            title: raw.title,
            description: raw.description,
            subject_id: raw.subject_id,
            related_file_ids: raw.related_file_ids,
            attachments: raw.attachments,
            lms_url: raw.lms_url,
            links: raw.links,
            is_important: raw.is_important,
            is_urgent: raw.is_urgent,
            eisenhower_quadrant: quadrant,
            status,
            completed,
            deadline: raw.deadline,
            pomodoros_spent: raw.pomodoros_spent,
            pomodoros_estimated: raw.pomodoros_estimated,
            created_at: raw.created_at,
            updated_at: raw.updated_at,
            completed_at: raw.completed_at,
            extra: raw.extra,
        })
    }
}

impl Task {
    /// Creates a new incomplete task placed in `quadrant`.
    pub fn new(title: impl Into<String>, quadrant: EisenhowerQuadrant) -> Self {
        let (is_important, is_urgent) = quadrant.to_flags();
        let ts = now_ms();
        Self {
            id: new_id(),
            title: title.into(),
            description: String::new(),
            subject_id: None,
            related_file_ids: Vec::new(),
            attachments: Vec::new(),
            lms_url: None,
            links: Vec::new(),
            is_important,
            is_urgent,
            eisenhower_quadrant: quadrant,
            status: default_task_status(),
            completed: false,
            deadline: None,
            pomodoros_spent: 0,
            pomodoros_estimated: 0,
            created_at: ts,
            updated_at: Some(ts),
            completed_at: None,
            extra: BTreeMap::new(),
        }
    }

    /// Marks the task completed or active, keeping `completed`, `status`, and `completed_at` synced.
    pub fn set_completed(&mut self, done: bool, timestamp_ms: i64) {
        self.completed = done;
        self.status = if done {
            "done".to_string()
        } else {
            "todo".to_string()
        };
        self.completed_at = if done { Some(timestamp_ms) } else { None };
        self.updated_at = Some(timestamp_ms);
    }

    /// Returns all non-empty deduplicated links associated with this task (combining `links` and legacy `lms_url`).
    pub fn all_links(&self) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        for link in &self.links {
            let t = link.trim();
            if !t.is_empty() && !out.iter().any(|x| x == t) {
                out.push(t.to_string());
            }
        }
        if let Some(ref u) = self.lms_url {
            let t = u.trim();
            if !t.is_empty() && !out.iter().any(|x| x == t) {
                out.push(t.to_string());
            }
        }
        out
    }

    /// Moves the task to a new Eisenhower quadrant and updates `is_important`/`is_urgent`.
    pub fn set_quadrant(&mut self, quadrant: EisenhowerQuadrant, timestamp_ms: i64) {
        self.eisenhower_quadrant = quadrant;
        let (imp, urg) = quadrant.to_flags();
        self.is_important = imp;
        self.is_urgent = urg;
        self.updated_at = Some(timestamp_ms);
    }
}

/// Note index metadata stored in `AppData/notes-index.json`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NoteIndexItem {
    pub id: String,
    pub title: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub date: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub subject_id: Option<String>,
    pub relative_path: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tags: Vec<String>,
    #[serde(default)]
    pub updated_at: i64,
    #[serde(flatten)]
    pub extra: BTreeMap<String, Value>,
}

/// Quick sticky note item stored in `AppData/sticky-notes.json` (optional).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StickyNote {
    pub id: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub content: String,
    #[serde(default = "default_sticky_color")]
    pub color: String,
    #[serde(default)]
    pub pinned: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub subject_id: Option<String>,
    #[serde(default)]
    pub created_at: i64,
    #[serde(default)]
    pub updated_at: i64,
    #[serde(flatten)]
    pub extra: BTreeMap<String, Value>,
}

impl StickyNote {
    pub fn new(title: impl Into<String>, content: impl Into<String>) -> Self {
        let ts = now_ms();
        Self {
            id: new_id(),
            title: title.into(),
            content: content.into(),
            color: default_sticky_color(),
            pinned: false,
            subject_id: None,
            created_at: ts,
            updated_at: ts,
            extra: BTreeMap::new(),
        }
    }
}

/// Library file metadata stored in `AppData/files.json`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LibraryFile {
    pub id: String,
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub subject_id: Option<String>,
    pub relative_path: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub original_path: Option<String>,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default = "default_file_status")]
    pub status: String,
    #[serde(default)]
    pub note: String,
    #[serde(default)]
    pub created_at: i64,
    #[serde(default)]
    pub updated_at: i64,
    #[serde(flatten)]
    pub extra: BTreeMap<String, Value>,
}

/// Individual grade component (column) inside a subject's grade sheet.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GradeItem {
    #[serde(default = "new_id")]
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub weight: f64,
    #[serde(default)]
    pub score: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_score: Option<f64>,
    #[serde(flatten)]
    pub extra: BTreeMap<String, Value>,
}

/// Grade configuration and columns for a subject inside a `GradeSemester`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SubjectGrades {
    pub id: String,
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub linked_subject_id: Option<String>,
    #[serde(default)]
    pub credits: f64,
    #[serde(default = "default_true", rename = "includeInGPA")]
    pub include_in_gpa: bool,
    #[serde(default)]
    pub is_starred: bool,
    #[serde(default)]
    pub columns: Vec<GradeItem>,
    #[serde(flatten)]
    pub extra: BTreeMap<String, Value>,
}

/// Semester container in `AppData/grades.json`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GradeSemester {
    pub id: String,
    pub name: String,
    #[serde(rename = "type", default = "default_manual_type")]
    pub semester_type: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub linked_semester: Option<String>,
    #[serde(default)]
    pub subjects: Vec<SubjectGrades>,
    #[serde(default)]
    pub created_at: i64,
    #[serde(default)]
    pub updated_at: i64,
    #[serde(flatten)]
    pub extra: BTreeMap<String, Value>,
}

/// Weekly timetable slot stored in `AppData/timetable.json` (optional).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TimetableSlot {
    pub id: String,
    /// Day of week: 1 = Monday .. 7 = Sunday.
    pub day_of_week: u8,
    /// Start time in minutes from midnight (0..1440).
    pub start_minute: u16,
    /// End time in minutes from midnight (0..1440).
    pub end_minute: u16,
    pub title: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub subject_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub room: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lecturer: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    #[serde(flatten)]
    pub extra: BTreeMap<String, Value>,
}

/// Kind of Pomodoro session.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum PomodoroSessionKind {
    #[default]
    Work,
    ShortBreak,
    LongBreak,
}

/// Completed or cancelled Pomodoro session record.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PomodoroSession {
    pub id: String,
    #[serde(default)]
    pub kind: PomodoroSessionKind,
    pub started_at: i64,
    pub ended_at: i64,
    pub duration_minutes: u32,
    #[serde(default = "default_true")]
    pub completed: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub task_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub subject_id: Option<String>,
    #[serde(flatten)]
    pub extra: BTreeMap<String, Value>,
}

/// Aggregate Pomodoro history & statistics stored in `AppData/pomodoro.json` (optional).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct PomodoroStats {
    #[serde(default)]
    pub total_sessions: u32,
    #[serde(default)]
    pub total_focus_minutes: u64,
    #[serde(default)]
    pub sessions: Vec<PomodoroSession>,
    #[serde(flatten)]
    pub extra: BTreeMap<String, Value>,
}

impl PomodoroStats {
    /// Records a session and updates aggregate totals for completed work sessions.
    pub fn record_session(&mut self, session: PomodoroSession) {
        if session.completed && session.kind == PomodoroSessionKind::Work {
            self.total_sessions = self.total_sessions.saturating_add(1);
            self.total_focus_minutes = self
                .total_focus_minutes
                .saturating_add(u64::from(session.duration_minutes));
        }
        self.sessions.push(session);
    }
}

/// Theme preference stored in `AppData/settings.json`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum ThemeMode {
    Light,
    Dark,
    #[default]
    Auto,
}

/// App-wide color scheme preference stored in `AppData/settings.json` (`BA04`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum ColorScheme {
    /// Warm Paper & Matcha (Xanh rêu — mặc định).
    #[default]
    Matcha,
    /// Calm Slate & Ocean Blue (Xanh lam).
    Ocean,
    /// Warm Cream & Chestnut (Kem ấm).
    WarmCream,
}

impl ThemeMode {
    /// Resolves whether dark mode should be active at a given local hour (`0..=23`).
    /// `Auto` uses Dark between `18:00` and `05:59` (`hour >= 18 || hour < 6`), Light otherwise.
    pub fn is_dark_at_hour(self, hour: u32) -> bool {
        match self {
            Self::Light => false,
            Self::Dark => true,
            Self::Auto => !(6..18).contains(&hour),
        }
    }

    /// Resolves whether dark mode should be active at the current local wall-clock time.
    pub fn is_dark_now(self) -> bool {
        self.is_dark_at_hour(Local::now().hour())
    }
}

/// Ambient mixer preset state for a single channel (`rain`, `cafe`, `fireplace`, `forest`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AmbientPreset {
    #[serde(default)]
    pub enabled: bool,
    #[serde(default = "default_ambient_volume")]
    pub volume: f32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub custom_file: Option<String>,
}

impl Default for AmbientPreset {
    fn default() -> Self {
        Self {
            enabled: false,
            volume: default_ambient_volume(),
            custom_file: None,
        }
    }
}

/// Audio preset configuration stored inside `Settings`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AudioPresets {
    #[serde(default = "default_lofi_volume")]
    pub lofi_volume: f32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lofi_folder: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lofi_stream_url: Option<String>,
    #[serde(default = "default_true")]
    pub fade_out_on_pomodoro_end: bool,
    #[serde(default = "default_ambient_map")]
    pub ambient: BTreeMap<String, AmbientPreset>,
    #[serde(flatten)]
    pub extra: BTreeMap<String, Value>,
}

fn default_ambient_map() -> BTreeMap<String, AmbientPreset> {
    let mut map = BTreeMap::new();
    for ch in ["rain", "cafe", "fireplace", "forest"] {
        map.insert(ch.to_string(), AmbientPreset::default());
    }
    map
}

impl Default for AudioPresets {
    fn default() -> Self {
        Self {
            lofi_volume: default_lofi_volume(),
            lofi_folder: None,
            lofi_stream_url: None,
            fade_out_on_pomodoro_end: true,
            ambient: default_ambient_map(),
            extra: BTreeMap::new(),
        }
    }
}

/// Saved university portal / external study link stored in `Settings`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SchoolLink {
    pub id: String,
    pub title: String,
    pub url: String,
}

impl SchoolLink {
    pub fn new(title: impl Into<String>, url: impl Into<String>) -> Self {
        Self {
            id: new_id(),
            title: title.into(),
            url: url.into(),
        }
    }
}

/// Recently opened or revealed file entry tracked in `settings.json` for "Học tiếp".
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RecentOpenedFile {
    pub name: String,
    pub path: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub subject_id: Option<String>,
    #[serde(default)]
    pub opened_at: i64,
}

/// Global user settings stored in `AppData/settings.json`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Settings {
    #[serde(default)]
    pub theme: ThemeMode,
    #[serde(default)]
    pub color_scheme: ColorScheme,
    #[serde(default = "default_font_size")]
    pub font_size: f32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub workspace_path: Option<String>,
    #[serde(default)]
    pub audio_presets: AudioPresets,
    #[serde(default = "default_pomodoro_work")]
    pub pomodoro_work_minutes: u32,
    #[serde(default = "default_pomodoro_short_break")]
    pub pomodoro_short_break_minutes: u32,
    #[serde(default = "default_pomodoro_long_break")]
    pub pomodoro_long_break_minutes: u32,
    #[serde(default = "default_pomodoro_cycles")]
    pub pomodoro_cycles_before_long_break: u32,
    #[serde(default)]
    pub school_links: Vec<SchoolLink>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub recent_files: Vec<RecentOpenedFile>,
    #[serde(flatten)]
    pub extra: BTreeMap<String, Value>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            theme: ThemeMode::Auto,
            color_scheme: ColorScheme::Matcha,
            font_size: default_font_size(),
            workspace_path: None,
            audio_presets: AudioPresets::default(),
            pomodoro_work_minutes: default_pomodoro_work(),
            pomodoro_short_break_minutes: default_pomodoro_short_break(),
            pomodoro_long_break_minutes: default_pomodoro_long_break(),
            pomodoro_cycles_before_long_break: default_pomodoro_cycles(),
            school_links: Vec::new(),
            recent_files: Vec::new(),
            extra: BTreeMap::new(),
        }
    }
}
