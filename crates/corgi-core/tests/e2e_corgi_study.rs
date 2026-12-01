use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use corgi_core::{
    calculate_cumulative_gpa, calculate_semester_gpa, calculate_subject_average, create_backup,
    detect_q2_promotion_suggestions, list_backups, move_task_to_quadrant_number,
    partition_task_indices, partition_tasks, promote_tasks_to_q1, restore_backup, score_10_to_4,
    score_10_to_letter, EisenhowerQuadrant, GradeItem, GradeSemester, PomodoroSession,
    PomodoroSessionKind, StickyNote, SubjectGrades, Task, TaskFilter, ThemeMode, TimetableSlot,
    Workspace, DEFAULT_URGENCY_THRESHOLD_MS, STANDARD_LIBRARY_SUBFOLDERS,
};
use serde_json::{json, Value};

const REAL_CORGI_STUDY_DIR: &str = "/Users/thanhpc/app ho\u{0323}c ta\u{0323}\u{0302}p/CorgiStudy";

struct TempWorkspaceDir(PathBuf);

impl TempWorkspaceDir {
    fn new(label: &str) -> std::io::Result<Self> {
        static SEQ: AtomicU64 = AtomicU64::new(1);
        let id = SEQ.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "corgi_e2e_{}_{}_{}",
            label,
            std::process::id(),
            id
        ));
        if dir.exists() {
            fs::remove_dir_all(&dir)?;
        }
        fs::create_dir_all(&dir)?;
        Ok(Self(dir))
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempWorkspaceDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn copy_dir_recursive(src: &Path, dst: &Path) -> std::io::Result<()> {
    fs::create_dir_all(dst)?;
    for entry in fs::read_dir(src)? {
        let entry = entry?;
        let src_path = entry.path();
        let dst_path = dst.join(entry.file_name());
        if src_path.is_dir() {
            copy_dir_recursive(&src_path, &dst_path)?;
        } else if src_path.is_file() {
            fs::copy(&src_path, &dst_path)?;
        }
    }
    Ok(())
}

/// Records relative file paths and exact byte contents under `root` (excluding `.DS_Store`)
/// so we can prove the original `/Users/thanhpc/app học tập/CorgiStudy/` was never mutated.
fn snapshot_directory_bytes(root: &Path) -> std::io::Result<BTreeMap<String, Vec<u8>>> {
    let mut map = BTreeMap::new();
    collect_snapshot_bytes(root, root, &mut map)?;
    Ok(map)
}

fn collect_snapshot_bytes(
    root: &Path,
    dir: &Path,
    out: &mut BTreeMap<String, Vec<u8>>,
) -> std::io::Result<()> {
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();
        let name = entry.file_name();
        if name.to_string_lossy() == ".DS_Store" {
            continue;
        }
        if path.is_dir() {
            collect_snapshot_bytes(root, &path, out)?;
        } else if path.is_file() {
            let rel = path
                .strip_prefix(root)
                .expect("strip_prefix")
                .to_string_lossy()
                .replace('\\', "/");
            out.insert(rel, fs::read(&path)?);
        }
    }
    Ok(())
}

/// Seeds a faithful replica of `CorgiStudy/` when running in headless CI (e.g. GitHub Actions)
/// where `/Users/thanhpc/app học tập/CorgiStudy/` is not present on the runner.
fn seed_fallback_corgi_study_fixture(target: &Path) -> std::io::Result<()> {
    for rel in [
        "AppData",
        "Backups",
        "Library/he-thong-thong-tin/01_Tai_lieu",
        "Notes/Daily",
        "Notes/Subject_Notes",
        "Tasks",
        "Trash",
    ] {
        fs::create_dir_all(target.join(rel))?;
    }

    fs::write(
        target.join("AppData/subjects.json"),
        r##"[
  {
    "id": "960148bb-88e1-45b8-9c4a-c94eba28e43f",
    "name": "hệ thống thông tin",
    "slug": "he-thong-thong-tin",
    "color": "#F5A623",
    "icon": "folder",
    "relativePath": "Library/he-thong-thong-tin",
    "type": "subject",
    "semester": "Học kỳ 2",
    "createdAt": 1781637523106,
    "updatedAt": 1781637523106
  }
]"##,
    )?;

    fs::write(
        target.join("AppData/tasks.json"),
        r#"[
  {
    "title": "ngủ",
    "description": "ngủ ngon",
    "subjectId": "960148bb-88e1-45b8-9c4a-c94eba28e43f",
    "relatedFileIds": [],
    "isImportant": true,
    "isUrgent": false,
    "eisenhowerQuadrant": 2,
    "status": "done",
    "deadline": 1781827200000,
    "id": "1f8c42db-ddd5-4a76-90a1-aab27efb7bf4",
    "createdAt": 1781791799791,
    "completedAt": 1781854626268
  }
]"#,
    )?;

    fs::write(
        target.join("AppData/notes-index.json"),
        r#"[
  {
    "id": "fae7e5f1-0dcb-427d-9fea-987c4b924504",
    "title": "Daily Note - 17/06/2026",
    "date": "2026-06-17",
    "relativePath": "Notes/Daily/2026-06-17.md",
    "updatedAt": 1781696537736
  },
  {
    "id": "02cf55c7-454b-4cd0-8536-52063b3ebbc3",
    "title": "ngủ",
    "subjectId": "960148bb-88e1-45b8-9c4a-c94eba28e43f",
    "relativePath": "Notes/Subject_Notes/he-thong-thong-tin_1781699721006.md",
    "updatedAt": 1783430423888
  }
]"#,
    )?;

    fs::write(
        target.join("AppData/files.json"),
        r#"[
  {
    "id": "6ae67ada-5c08-48ab-9b1c-5d3403080527",
    "name": "Ôn thi HTTT GK.pdf",
    "subjectId": "960148bb-88e1-45b8-9c4a-c94eba28e43f",
    "relativePath": "/Users/thanhpc/Library/CloudStorage/OneDrive-t6cjf/STUDY/HỌC KỲ 2/HTTTQL/Ôn thi HTTT GK.pdf",
    "originalPath": "/Users/thanhpc/Library/CloudStorage/OneDrive-t6cjf/STUDY/HỌC KỲ 2/HTTTQL/Ôn thi HTTT GK.pdf",
    "tags": [],
    "status": "chua-xem",
    "note": "",
    "createdAt": 1781637551840,
    "updatedAt": 1781637551840
  },
  {
    "id": "46bac9bf-1caa-4fb3-bca9-61be7850b77a",
    "name": "Ôn thi HTTT GK.docx",
    "subjectId": "960148bb-88e1-45b8-9c4a-c94eba28e43f",
    "relativePath": "Library/he-thong-thong-tin/01_Tai_lieu/Ôn thi HTTT GK.docx",
    "originalPath": "Library/he-thong-thong-tin/01_Tai_lieu/Ôn thi HTTT GK.docx",
    "tags": [],
    "status": "chua-xem",
    "note": "",
    "createdAt": 1781791170081,
    "updatedAt": 1781791170081
  }
]"#,
    )?;

    fs::write(
        target.join("AppData/flashcards.json"),
        r#"[
  {
    "id": "19ebe742-48ed-4ca3-82c4-f8aa664a542a",
    "content": "Nội dung ghi chú...",
    "sourceUrl": "Môn: hệ thống thông tin",
    "createdAt": 1781699724756,
    "nextReviewDate": 1781786131672,
    "interval": 1,
    "easeFactor": 1.96,
    "repetitions": 0
  }
]"#,
    )?;

    fs::write(
        target.join("AppData/grades.json"),
        r#"[
  {
    "id": "729df91a-0f9d-45fb-bda4-aa36c337a931",
    "name": "Học kỳ 2",
    "type": "auto",
    "linkedSemester": "Học kỳ 2",
    "subjects": [
      {
        "id": "2678ee0f-bb5d-4727-9098-db7e1d9038dd",
        "name": "hệ thống thông tin",
        "linkedSubjectId": "960148bb-88e1-45b8-9c4a-c94eba28e43f",
        "credits": 2,
        "includeInGPA": true,
        "isStarred": false,
        "columns": []
      }
    ],
    "createdAt": 1781640125990,
    "updatedAt": 1781640125990
  }
]"#,
    )?;

    fs::write(target.join("AppData/settings.json"), "{}")?;
    fs::write(
        target.join("Notes/Daily/2026-06-17.md"),
        "# Daily Note: 17/06/2026\n\n- Ôn bài",
    )?;
    fs::write(
        target.join("Notes/Subject_Notes/he-thong-thong-tin_1781699721006.md"),
        "# ngủ\n\nméo con",
    )?;
    fs::write(
        target.join("Library/he-thong-thong-tin/01_Tai_lieu/Ôn thi HTTT GK.docx"),
        b"DOCX-FIXTURE",
    )?;
    Ok(())
}

/// Injects custom unknown fields directly into the raw JSON files in `app_data_dir`
/// to verify `#[serde(flatten)]` preserves forward/backward-compatible metadata.
fn inject_unknown_json_fields(app_data_dir: &Path) {
    let array_files = [
        ("subjects.json", "customSubjectMeta", json!({"lecturer": "TS. Nguyễn Văn A"})),
        ("tasks.json", "customTaskPriorityTag", json!("critical-exam")),
        ("notes-index.json", "customWordCount", json!(420)),
        ("files.json", "customChecksumSha256", json!("deadbeefcafe1234")),
        ("grades.json", "customAcademicYear", json!("2025-2026")),
    ];

    for (filename, key, val) in array_files {
        let path = app_data_dir.join(filename);
        let raw = fs::read_to_string(&path).expect("read json array");
        let mut parsed: Value = serde_json::from_str(&raw).expect("parse json array");
        let arr = parsed.as_array_mut().expect("must be array");
        assert!(!arr.is_empty(), "{filename} should have at least 1 item");
        arr[0]
            .as_object_mut()
            .expect("item must be object")
            .insert(key.to_string(), val);
        fs::write(&path, serde_json::to_string_pretty(&parsed).unwrap()).expect("write json");
    }

    let settings_path = app_data_dir.join("settings.json");
    let raw_settings = fs::read_to_string(&settings_path).expect("read settings.json");
    let mut settings_val: Value = serde_json::from_str(&raw_settings).expect("parse settings.json");
    let obj = settings_val.as_object_mut().expect("settings object");
    obj.insert(
        "legacyElectronWindowBounds".to_string(),
        json!({"width": 1280, "height": 820}),
    );
    fs::write(
        &settings_path,
        serde_json::to_string_pretty(&settings_val).unwrap(),
    )
    .expect("write settings.json");
}

#[test]
fn e2e_full_corgi_study_workflow_backup_restore_and_immutability() {
    // -------------------------------------------------------------------------
    // 1. Copy `/Users/thanhpc/app học tập/CorgiStudy/` to temp dir (NEVER mutate original)
    // -------------------------------------------------------------------------
    let real_source = Path::new(REAL_CORGI_STUDY_DIR);
    let original_snapshot = if real_source.exists() {
        Some(snapshot_directory_bytes(real_source).expect("snapshot real CorgiStudy"))
    } else {
        None
    };

    let tmp_primary = TempWorkspaceDir::new("primary").expect("create primary temp dir");
    let ws_root = tmp_primary.path().join("CorgiStudy");

    if real_source.exists() {
        copy_dir_recursive(real_source, &ws_root).expect("copy CorgiStudy to temp dir");
    } else {
        seed_fallback_corgi_study_fixture(&ws_root).expect("seed fallback fixture");
    }

    // Load initial real data from copied AppData/*.json
    let ws_initial = Workspace::load(&ws_root).expect("load copied workspace");
    assert_eq!(ws_initial.subjects.len(), 1);
    assert_eq!(ws_initial.subjects[0].name, "hệ thống thông tin");
    assert_eq!(ws_initial.subjects[0].slug, "he-thong-thong-tin");
    assert_eq!(ws_initial.subjects[0].semester.as_deref(), Some("Học kỳ 2"));

    assert_eq!(ws_initial.tasks.len(), 1);
    assert_eq!(ws_initial.tasks[0].title, "ngủ");
    assert_eq!(
        ws_initial.tasks[0].eisenhower_quadrant,
        EisenhowerQuadrant::Q2
    );
    assert!(ws_initial.tasks[0].completed);
    assert_eq!(ws_initial.tasks[0].status, "done");

    assert_eq!(ws_initial.notes_index.len(), 2);
    let existing_daily = ws_initial
        .load_note_content(&ws_initial.notes_index[0])
        .expect("load existing daily note");
    assert!(existing_daily.contains("17/06/2026"));
    let existing_subj_note = ws_initial
        .load_note_content(&ws_initial.notes_index[1])
        .expect("load existing subject note");
    assert!(existing_subj_note.contains("méo con"));

    assert_eq!(ws_initial.files.len(), 2);
    assert_eq!(ws_initial.grades.len(), 1);
    assert_eq!(ws_initial.grades[0].name, "Học kỳ 2");
    assert_eq!(ws_initial.settings.theme, ThemeMode::Auto);
    assert_eq!(ws_initial.settings.audio_presets.ambient.len(), 4);

    // Inject unknown extra JSON fields across all 7 AppData/*.json files and reload
    inject_unknown_json_fields(&ws_root.join("AppData"));
    let mut ws = Workspace::load(&ws_root).expect("reload workspace with extra JSON fields");

    // -------------------------------------------------------------------------
    // 2. Create new subject with 7 standard `Library/<slug>/` subfolders + file import
    // -------------------------------------------------------------------------
    let rev_subj_before = ws.revisions.subjects;
    let ai_subject = ws
        .create_subject(
            "Trí tuệ nhân tạo & Học máy",
            "#6366F1",
            Some("Học kỳ 1".to_string()),
        )
        .expect("create AI subject");
    assert_eq!(ai_subject.slug, "tri-tue-nhan-tao-hoc-may");
    assert_eq!(
        ai_subject.relative_path,
        "Library/tri-tue-nhan-tao-hoc-may"
    );
    assert_eq!(ws.revisions.subjects, rev_subj_before + 1);
    assert_eq!(ws.subjects.len(), 2);

    for subfolder in STANDARD_LIBRARY_SUBFOLDERS {
        let dir = ws_root
            .join("Library")
            .join(&ai_subject.slug)
            .join(subfolder);
        assert!(
            dir.is_dir(),
            "missing standard subfolder {}",
            dir.display()
        );
    }

    // Link external study documents (path-only; never copies or deletes physical files)
    let ext_dir = TempWorkspaceDir::new("ext_files").expect("ext dir");
    let lecture_pdf = ext_dir.path().join("Bai_giang_AI_Chuong_1.pdf");
    fs::write(&lecture_pdf, b"%PDF-1.7 AI Lecture Notes").expect("write lecture pdf");
    let imported_pdf = ws
        .import_file(&lecture_pdf, Some(&ai_subject.id), "01_Tai_lieu")
        .expect("link pdf into files.json");
    assert_eq!(imported_pdf.relative_path, lecture_pdf.to_string_lossy());

    let draft_doc = ext_dir.path().join("Ban_nhap_de_cuong.txt");
    fs::write(&draft_doc, b"ban nhap tam thoi").expect("write draft");
    let imported_draft = ws
        .import_file(&draft_doc, Some(&ai_subject.id), "99_Khac")
        .expect("link draft");
    let removed_link = ws
        .move_file_to_trash(&imported_draft.id)
        .expect("unlink draft from files.json");
    assert!(removed_link.is_none());
    assert!(draft_doc.is_file(), "original file on disk must never be deleted");

    // -------------------------------------------------------------------------
    // 3. Eisenhower tasks: Q1–Q4 creation, quadrant moves, auto-urgency Q2->Q1, completed sort
    // -------------------------------------------------------------------------
    let base_now = 1_790_000_000_000i64;
    let hour = 3_600_000i64;

    let mut t_q1_later = Task::new("Nộp báo cáo đồ án HTTT", EisenhowerQuadrant::Q1);
    t_q1_later.subject_id = Some(ws.subjects[0].id.clone());
    t_q1_later.deadline = Some(base_now + 8 * hour);

    let mut t_q1_sooner = Task::new("Fix bug bài lab AI", EisenhowerQuadrant::Q1);
    t_q1_sooner.subject_id = Some(ai_subject.id.clone());
    t_q1_sooner.deadline = Some(base_now + 2 * hour);

    let mut t_q1_done = Task::new("Đăng ký nhóm tiểu luận", EisenhowerQuadrant::Q1);
    t_q1_done.deadline = Some(base_now + hour);
    t_q1_done.set_completed(true, base_now - 30 * 60_000);

    let mut t_q2_due_soon = Task::new("Ôn tập giữa kỳ Học máy", EisenhowerQuadrant::Q2);
    t_q2_due_soon.subject_id = Some(ai_subject.id.clone());
    t_q2_due_soon.deadline = Some(base_now + 18 * hour); // within 48h threshold

    let mut t_q2_overdue = Task::new("Tóm tắt paper Transformer", EisenhowerQuadrant::Q2);
    t_q2_overdue.subject_id = Some(ai_subject.id.clone());
    t_q2_overdue.deadline = Some(base_now - 3 * hour); // overdue

    let mut t_q2_far = Task::new("Chuẩn bị đề tài cuối kỳ", EisenhowerQuadrant::Q2);
    t_q2_far.deadline = Some(base_now + 14 * 24 * hour); // outside 48h threshold

    let mut t_q3 = Task::new("Trả lời email câu lạc bộ", EisenhowerQuadrant::Q3);
    t_q3.deadline = Some(base_now + 5 * hour);

    let mut t_q4 = Task::new("Sắp xếp lại hình nền desktop", EisenhowerQuadrant::Q4);
    // Test moving Q4 -> Q3 -> Q4 via numeric shortcuts 1..=4
    assert!(move_task_to_quadrant_number(&mut t_q4, 3, base_now));
    assert_eq!(t_q4.eisenhower_quadrant, EisenhowerQuadrant::Q3);
    assert!(!t_q4.is_important && t_q4.is_urgent);
    assert!(move_task_to_quadrant_number(&mut t_q4, 4, base_now));
    assert_eq!(t_q4.eisenhower_quadrant, EisenhowerQuadrant::Q4);
    assert!(!t_q4.is_important && !t_q4.is_urgent);

    let q2_due_soon_id = t_q2_due_soon.id.clone();
    let q2_overdue_id = t_q2_overdue.id.clone();
    let q1_sooner_id = t_q1_sooner.id.clone();
    let q1_later_id = t_q1_later.id.clone();
    let q1_done_id = t_q1_done.id.clone();

    ws.tasks.extend([
        t_q1_done,
        t_q1_later,
        t_q1_sooner,
        t_q2_due_soon,
        t_q2_overdue,
        t_q2_far,
        t_q3,
        t_q4,
    ]);

    // Verify completed sort in Q1 BEFORE promotion: active sorted by deadline asc, completed at bottom
    let initial_matrix = partition_tasks(&ws.tasks, &TaskFilter::all());
    assert_eq!(initial_matrix.q1.len(), 3);
    assert_eq!(initial_matrix.q1[0].id, q1_sooner_id);
    assert_eq!(initial_matrix.q1[1].id, q1_later_id);
    assert_eq!(initial_matrix.q1[2].id, q1_done_id);
    assert_eq!(initial_matrix.q3.len(), 1);
    assert_eq!(initial_matrix.q4.len(), 1);

    // Verify Q2 includes active tasks on top and legacy completed task ("ngủ") at the bottom
    assert_eq!(initial_matrix.q2.len(), 4);
    assert!(initial_matrix.q2.last().unwrap().completed);
    assert_eq!(initial_matrix.q2.last().unwrap().title, "ngủ");

    // Detect auto-urgency Q2 -> Q1 promotion suggestions (within 48h or overdue, excluding completed)
    let suggestions =
        detect_q2_promotion_suggestions(&ws.tasks, base_now, DEFAULT_URGENCY_THRESHOLD_MS);
    assert_eq!(suggestions.len(), 2);
    assert_eq!(suggestions[0].task_id, q2_overdue_id);
    assert!(suggestions[0].overdue);
    assert_eq!(suggestions[1].task_id, q2_due_soon_id);
    assert!(!suggestions[1].overdue);

    let ids_to_promote: Vec<String> = suggestions.iter().map(|s| s.task_id.clone()).collect();
    let promoted_count = promote_tasks_to_q1(&mut ws.tasks, &ids_to_promote, base_now);
    assert_eq!(promoted_count, 2);

    // Verify promoted tasks are now in Q1 and index buckets match reference partitioning
    let buckets = partition_task_indices(&ws.tasks, &TaskFilter::all());
    assert_eq!(buckets.q1.len(), 5);
    assert_eq!(ws.tasks[*buckets.q1.first().unwrap()].id, q2_overdue_id);
    assert_eq!(ws.tasks[*buckets.q1.last().unwrap()].id, q1_done_id);
    ws.save_tasks().expect("save tasks");

    // -------------------------------------------------------------------------
    // 4. Daily & Subject Markdown notes: lazy create, save, reload, idempotency
    // -------------------------------------------------------------------------
    let (daily_item, default_daily_md) = ws
        .get_or_create_daily_note("2026-11-30")
        .expect("create daily note");
    assert!(default_daily_md.contains("30/11/2026"));

    let updated_daily_md =
        "# Daily Note: 30/11/2026\n\n- [x] Ôn tập FSRS\n- [ ] Giải đề thi mẫu Trí tuệ nhân tạo\n";
    ws.save_note_content(&daily_item.id, updated_daily_md)
        .expect("save daily note markdown");

    let notes_count_after_daily = ws.notes_index.len();
    let (daily_reopened, reopened_body) = ws
        .get_or_create_daily_note("2026-11-30")
        .expect("reopen existing daily note");
    assert_eq!(daily_reopened.id, daily_item.id);
    assert_eq!(ws.notes_index.len(), notes_count_after_daily);
    assert_eq!(reopened_body, updated_daily_md);

    let subj_note = ws
        .create_subject_note(
            Some(&ai_subject.id),
            "Chương 2: Gradient Descent & Backpropagation",
            "# Gradient Descent\n\nCông thức cập nhật trọng số: `w = w - lr * grad`.\n",
        )
        .expect("create subject note");
    assert!(ws_root.join(&subj_note.relative_path).is_file());

    let appended_subj_md = "# Gradient Descent\n\nCông thức cập nhật trọng số: `w = w - lr * grad`.\n\n## Adam Optimizer\nKết hợp Momentum và RMSProp.\n";
    ws.save_note_content(&subj_note.id, appended_subj_md)
        .expect("update subject note");
    assert_eq!(
        ws.load_note_content(&subj_note).expect("reload subj note"),
        appended_subj_md
    );

    // -------------------------------------------------------------------------
    // 5. Task path-only attachments + LMS URL
    // -------------------------------------------------------------------------
    let att = ws
        .attach_file_path_to_task(&q1_sooner_id, &lecture_pdf)
        .expect("attach path-only pdf to task");
    assert_eq!(att.file_path, lecture_pdf.to_string_lossy());
    if let Some(t) = ws.tasks.iter_mut().find(|t| t.id == q1_sooner_id) {
        t.lms_url = Some("https://lms.example.edu.vn/lab-ai".to_string());
        t.attachments[0].note = "Xem phần phụ lục 2".to_string();
    }
    ws.save_tasks().expect("save tasks with attachments");

    // -------------------------------------------------------------------------
    // 6. GPA: subject average, semester GPA, and cumulative GPA (scale 10 & scale 4)
    // -------------------------------------------------------------------------
    // Populate grade columns for existing Semester "Học kỳ 2" -> "hệ thống thông tin" (2 credits)
    // 0.2 * 8.0 + 0.3 * 8.5 + 0.5 * 9.0 = 1.6 + 2.55 + 4.5 = 8.65 -> 4.0 (A)
    ws.grades[0].subjects[0].columns = vec![
        GradeItem {
            id: "hk2-cc".to_string(),
            name: "Chuyên cần".to_string(),
            weight: 0.2,
            score: Some(8.0),
            max_score: None,
            extra: Default::default(),
        },
        GradeItem {
            id: "hk2-gk".to_string(),
            name: "Giữa kỳ".to_string(),
            weight: 0.3,
            score: Some(8.5),
            max_score: None,
            extra: Default::default(),
        },
        GradeItem {
            id: "hk2-ck".to_string(),
            name: "Cuối kỳ".to_string(),
            weight: 0.5,
            score: Some(9.0),
            max_score: None,
            extra: Default::default(),
        },
    ];

    let httt_avg = calculate_subject_average(&ws.grades[0].subjects[0]);
    assert_eq!(httt_avg.score_10, Some(8.65));
    assert_eq!(httt_avg.score_4, Some(4.0));
    assert_eq!(httt_avg.letter, Some("A"));
    assert!(httt_avg.is_complete);

    // Add Semester "Học kỳ 1" with:
    // - AI subject (4 credits, percentage weights 30/70, custom max_score=20 on midterm):
    //   midterm 15/20 -> 7.5; final 8.0/10 -> 8.0 => 0.3*7.5 + 0.7*8.0 = 2.25 + 5.6 = 7.85 -> 3.0 (B)
    // - Giải tích (3 credits, 40/60): 0.4*6.5 + 0.6*7.0 = 2.6 + 4.2 = 6.80 -> 2.5 (C+)
    // - Giáo dục thể chất (2 credits, include_in_gpa = false): score 9.0 (excluded from GPA)
    let hk1 = GradeSemester {
        id: "sem-hk1-2026".to_string(),
        name: "Học kỳ 1".to_string(),
        semester_type: "manual".to_string(),
        linked_semester: Some("Học kỳ 1".to_string()),
        subjects: vec![
            SubjectGrades {
                id: "sg-ai".to_string(),
                name: ai_subject.name.clone(),
                linked_subject_id: Some(ai_subject.id.clone()),
                credits: 4.0,
                include_in_gpa: true,
                is_starred: true,
                columns: vec![
                    GradeItem {
                        id: "ai-gk".to_string(),
                        name: "Giữa kỳ (thang 20)".to_string(),
                        weight: 30.0,
                        score: Some(15.0),
                        max_score: Some(20.0),
                        extra: Default::default(),
                    },
                    GradeItem {
                        id: "ai-ck".to_string(),
                        name: "Cuối kỳ".to_string(),
                        weight: 70.0,
                        score: Some(8.0),
                        max_score: None,
                        extra: Default::default(),
                    },
                ],
                extra: Default::default(),
            },
            SubjectGrades {
                id: "sg-gt".to_string(),
                name: "Giải tích".to_string(),
                linked_subject_id: None,
                credits: 3.0,
                include_in_gpa: true,
                is_starred: false,
                columns: vec![
                    GradeItem {
                        id: "gt-gk".to_string(),
                        name: "Giữa kỳ".to_string(),
                        weight: 40.0,
                        score: Some(6.5),
                        max_score: None,
                        extra: Default::default(),
                    },
                    GradeItem {
                        id: "gt-ck".to_string(),
                        name: "Cuối kỳ".to_string(),
                        weight: 60.0,
                        score: Some(7.0),
                        max_score: None,
                        extra: Default::default(),
                    },
                ],
                extra: Default::default(),
            },
            SubjectGrades {
                id: "sg-gdtc".to_string(),
                name: "Giáo dục thể chất".to_string(),
                linked_subject_id: None,
                credits: 2.0,
                include_in_gpa: false,
                is_starred: false,
                columns: vec![GradeItem {
                    id: "gdtc-ck".to_string(),
                    name: "Thực hành".to_string(),
                    weight: 100.0,
                    score: Some(9.0),
                    max_score: None,
                    extra: Default::default(),
                }],
                extra: Default::default(),
            },
        ],
        created_at: base_now,
        updated_at: base_now,
        extra: Default::default(),
    };

    let hk1_gpa = calculate_semester_gpa(&hk1);
    assert_eq!(hk1_gpa.total_credits, 9.0);
    assert_eq!(hk1_gpa.counted_credits, 7.0);
    // HK1 GPA 10: (7.85 * 4 + 6.80 * 3) / 7 = (31.4 + 20.4) / 7 = 51.8 / 7 = 7.40
    assert_eq!(hk1_gpa.gpa_10, Some(7.4));
    // HK1 GPA 4: (3.0 * 4 + 2.5 * 3) / 7 = 19.5 / 7 = 2.7857... -> 2.79
    assert_eq!(hk1_gpa.gpa_4, Some(2.79));
    assert_eq!(score_10_to_4(7.85), 3.0);
    assert_eq!(score_10_to_letter(6.8), "C+");

    ws.grades.push(hk1);

    let cumulative = calculate_cumulative_gpa(&ws.grades);
    assert_eq!(cumulative.total_credits, 11.0); // 2 (HK2) + 9 (HK1)
    assert_eq!(cumulative.counted_credits, 9.0); // 2 (HK2) + 7 (HK1)
    // Cumulative GPA 10: (8.65 * 2 + 7.85 * 4 + 6.80 * 3) / 9 = (17.3 + 31.4 + 20.4) / 9 = 69.1 / 9 = 7.68
    assert_eq!(cumulative.gpa_10, Some(7.68));
    // Cumulative GPA 4: (4.0 * 2 + 3.0 * 4 + 2.5 * 3) / 9 = 27.5 / 9 = 3.06
    assert_eq!(cumulative.gpa_4, Some(3.06));

    // Also add StickyNote, TimetableSlot, and PomodoroSession so optional collections round-trip too
    ws.sticky_notes
        .push(StickyNote::new("Nhắc lịch thi", "Mang thẻ sinh viên phòng B204"));
    ws.timetable.push(TimetableSlot {
        id: "slot-mon-morning".to_string(),
        day_of_week: 2,
        start_minute: 7 * 60 + 30,
        end_minute: 9 * 60 + 30,
        title: ai_subject.name.clone(),
        subject_id: Some(ai_subject.id.clone()),
        room: Some("B1-302".to_string()),
        lecturer: Some("PGS. Trần Thị B".to_string()),
        color: Some("#6366F1".to_string()),
        note: None,
        extra: Default::default(),
    });
    ws.pomodoro.record_session(PomodoroSession {
        id: "pomo-e2e-1".to_string(),
        kind: PomodoroSessionKind::Work,
        started_at: base_now,
        ended_at: base_now + 25 * 60_000,
        duration_minutes: 25,
        completed: true,
        task_id: Some(q1_sooner_id),
        subject_id: Some(ai_subject.id.clone()),
        extra: Default::default(),
    });

    ws.save_all().expect("atomic save_all");

    // -------------------------------------------------------------------------
    // 7. Create `.zip` backup and restore into a second temp directory; verify full integrity
    // -------------------------------------------------------------------------
    // Write a transient audio cache file to verify `Cache/` is omitted from backup archives
    fs::write(ws.audio_cache_dir().join("lofi_temp_track.mp3"), vec![7u8; 512])
        .expect("seed audio cache");

    let created_zip = create_backup(&ws_root, None).expect("create zip backup");
    assert!(created_zip.is_file());
    let backups = list_backups(&ws_root).expect("list backups");
    assert!(backups.iter().any(|b| b.path == created_zip));

    let tmp_restored = TempWorkspaceDir::new("restored").expect("create second temp dir");
    let restore_report =
        restore_backup(&created_zip, tmp_restored.path()).expect("restore backup to second dir");
    assert!(restore_report.files_restored >= 12);
    assert!(
        !tmp_restored
            .path()
            .join("Cache/audio/lofi_temp_track.mp3")
            .exists(),
        "Cache/audio must not be included in backup archives"
    );

    let restored = Workspace::load(tmp_restored.path()).expect("load restored workspace");
    assert_eq!(restored.subjects, ws.subjects);
    assert_eq!(restored.tasks, ws.tasks);
    assert_eq!(restored.notes_index, ws.notes_index);
    assert_eq!(restored.sticky_notes, ws.sticky_notes);
    assert_eq!(restored.files, ws.files);
    assert_eq!(restored.grades, ws.grades);
    assert_eq!(restored.timetable, ws.timetable);
    assert_eq!(restored.pomodoro, ws.pomodoro);
    assert_eq!(restored.settings, ws.settings);

    // Verify all 7 standard subfolders exist in restored dir and linked path persisted
    for subfolder in STANDARD_LIBRARY_SUBFOLDERS {
        assert!(tmp_restored
            .path()
            .join("Library")
            .join(&ai_subject.slug)
            .join(subfolder)
            .is_dir());
    }
    assert!(restored
        .files
        .iter()
        .any(|f| f.id == imported_pdf.id && f.relative_path == lecture_pdf.to_string_lossy()));

    // Verify Markdown note bodies survived backup + restore identically
    let restored_daily = restored
        .notes_index
        .iter()
        .find(|n| n.id == daily_item.id)
        .expect("find restored daily note");
    assert_eq!(
        restored.load_note_content(restored_daily).unwrap(),
        updated_daily_md
    );
    let restored_subj_note = restored
        .notes_index
        .iter()
        .find(|n| n.id == subj_note.id)
        .expect("find restored subject note");
    assert_eq!(
        restored.load_note_content(restored_subj_note).unwrap(),
        appended_subj_md
    );

    // -------------------------------------------------------------------------
    // 8. Verify unknown JSON fields were preserved across load -> mutate -> save -> backup -> restore
    // -------------------------------------------------------------------------
    assert_eq!(
        restored.subjects[0].extra.get("customSubjectMeta"),
        Some(&json!({"lecturer": "TS. Nguyễn Văn A"}))
    );
    assert_eq!(
        restored.tasks[0].extra.get("customTaskPriorityTag"),
        Some(&json!("critical-exam"))
    );
    assert_eq!(
        restored.notes_index[0].extra.get("customWordCount"),
        Some(&json!(420))
    );
    assert_eq!(
        restored.files[0].extra.get("customChecksumSha256"),
        Some(&json!("deadbeefcafe1234"))
    );
    assert_eq!(
        restored.grades[0].extra.get("customAcademicYear"),
        Some(&json!("2025-2026"))
    );
    assert_eq!(
        restored.settings.extra.get("legacyElectronWindowBounds"),
        Some(&json!({"width": 1280, "height": 820}))
    );

    // Also verify raw JSON on disk still contains the unknown key
    let raw_restored_subjects: Value = serde_json::from_str(
        &fs::read_to_string(tmp_restored.path().join("AppData/subjects.json")).unwrap(),
    )
    .unwrap();
    assert_eq!(
        raw_restored_subjects[0]["customSubjectMeta"]["lecturer"],
        json!("TS. Nguyễn Văn A")
    );

    // -------------------------------------------------------------------------
    // 9. Prove original `/Users/thanhpc/app học tập/CorgiStudy/` was NEVER mutated
    // -------------------------------------------------------------------------
    if let Some(before) = original_snapshot {
        let after =
            snapshot_directory_bytes(real_source).expect("re-snapshot real CorgiStudy after E2E");
        assert_eq!(
            before, after,
            "original CorgiStudy directory must never be mutated by tests!"
        );
    }
}
