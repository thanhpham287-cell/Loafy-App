use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use corgi_core::{
    calculate_cumulative_gpa, calculate_semester_gpa, calculate_subject_average, create_backup,
    detect_q2_promotion_suggestions, list_backups, move_task_to_quadrant_number,
    partition_tasks, promote_tasks_to_q1, restore_backup, sanitize_relative_path, score_10_to_4,
    score_10_to_letter, slugify, CoreError, EisenhowerQuadrant, GradeItem, GradeSemester,
    PomodoroSession, PomodoroSessionKind, SubjectGrades, Task, TaskFilter, ThemeMode, Workspace,
    DEFAULT_URGENCY_THRESHOLD_MS, STANDARD_LIBRARY_SUBFOLDERS,
};

struct TempDir(PathBuf);

impl TempDir {
    fn new() -> std::io::Result<Self> {
        static COUNTER: AtomicU64 = AtomicU64::new(1);
        let seq = COUNTER.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "corgi_core_test_{}_{}",
            std::process::id(),
            seq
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

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

const REAL_CORGI_STUDY_DIR_NFD: &str = "/Users/thanhpc/app ho\u{0323}c ta\u{0323}\u{0302}p/CorgiStudy";
const REAL_CORGI_STUDY_DIR_NFC: &str = "/Users/thanhpc/app học tập/CorgiStudy";

fn copy_dir_recursive(src: &Path, dst: &Path) -> std::io::Result<()> {
    fs::create_dir_all(dst)?;
    for entry in fs::read_dir(src)? {
        let entry = entry?;
        let path = entry.path();
        let target = dst.join(entry.file_name());
        if path.is_dir() {
            copy_dir_recursive(&path, &target)?;
        } else {
            fs::copy(&path, &target)?;
        }
    }
    Ok(())
}

#[test]
fn real_corgi_study_copy_load_and_roundtrip() {
    let source = [REAL_CORGI_STUDY_DIR_NFD, REAL_CORGI_STUDY_DIR_NFC]
        .into_iter()
        .map(Path::new)
        .find(|p| p.exists())
        .unwrap_or_else(|| Path::new(REAL_CORGI_STUDY_DIR_NFD));
    assert!(
        source.exists(),
        "expected sample workspace at {} (or {})",
        REAL_CORGI_STUDY_DIR_NFD,
        REAL_CORGI_STUDY_DIR_NFC
    );

    let tmp = TempDir::new().unwrap();
    let copy_root = tmp.path().join("CorgiStudy");
    copy_dir_recursive(source, &copy_root).unwrap();

    let mut ws = Workspace::load(&copy_root).unwrap();

    // Verify subjects.json
    assert_eq!(ws.subjects.len(), 1);
    assert_eq!(ws.subjects[0].name, "hệ thống thông tin");
    assert_eq!(ws.subjects[0].slug, "he-thong-thong-tin");
    assert_eq!(ws.subjects[0].semester.as_deref(), Some("Học kỳ 2"));

    // Verify tasks.json
    assert_eq!(ws.tasks.len(), 1);
    assert_eq!(ws.tasks[0].title, "ngủ");
    assert_eq!(ws.tasks[0].eisenhower_quadrant, EisenhowerQuadrant::Q2);
    assert!(ws.tasks[0].completed);
    assert_eq!(ws.tasks[0].status, "done");

    // Verify notes-index.json + lazy markdown loading
    assert_eq!(ws.notes_index.len(), 2);
    let daily_body = ws.load_note_content(&ws.notes_index[0]).unwrap();
    assert!(daily_body.contains("Daily Note: 17/06/2026"));
    let subj_body = ws.load_note_content(&ws.notes_index[1]).unwrap();
    assert!(subj_body.contains("méo con"));

    // Verify files.json
    assert_eq!(ws.files.len(), 2);
    assert_eq!(ws.files[0].status, "chua-xem");

    // Verify grades.json
    assert_eq!(ws.grades.len(), 1);
    assert_eq!(ws.grades[0].name, "Học kỳ 2");
    assert_eq!(ws.grades[0].subjects[0].credits, 2.0);
    assert!(ws.grades[0].subjects[0].include_in_gpa);

    // Verify settings.json ({} defaults cleanly even when legacy flashcards.json exists on disk)
    assert_eq!(ws.settings.theme, ThemeMode::Auto);

    // Add extra field to verify preservation across round-trip
    ws.settings.extra.insert(
        "legacyCustomFlag".to_string(),
        serde_json::Value::Bool(true),
    );
    ws.save_all().unwrap();

    let reloaded = Workspace::load(&copy_root).unwrap();
    assert_eq!(reloaded.subjects, ws.subjects);
    assert_eq!(reloaded.tasks, ws.tasks);
    assert_eq!(reloaded.notes_index, ws.notes_index);
    assert_eq!(reloaded.files, ws.files);
    assert_eq!(reloaded.grades, ws.grades);
    assert_eq!(reloaded.settings, ws.settings);
    assert_eq!(
        reloaded.settings.extra.get("legacyCustomFlag"),
        Some(&serde_json::Value::Bool(true))
    );

    // Verify restoring the legacy backup zip into a clean temp dir
    let legacy_zip = copy_root
        .join("Backups")
        .join("CorgiBackup_2026-06-17T04-17-24-019Z.zip");
    assert!(legacy_zip.exists());
    let restore_dir = TempDir::new().unwrap();
    let report = restore_backup(&legacy_zip, restore_dir.path()).unwrap();
    assert!(report.files_restored >= 6);
    let restored_ws = Workspace::load(restore_dir.path()).unwrap();
    assert_eq!(restored_ws.subjects.len(), 1);
    assert_eq!(restored_ws.grades.len(), 1);
}

#[test]
fn workspace_subject_notes_library_trash_and_cache() {
    let tmp = TempDir::new().unwrap();
    let mut ws = Workspace::load(tmp.path()).unwrap();
    let init_subj_rev = ws.revisions.subjects;

    // Slugify Vietnamese + create subject with 7 standard subfolders
    assert_eq!(slugify("hệ thống thông tin"), "he-thong-thong-tin");
    assert_eq!(slugify("Cơ sở dữ liệu & Giải thuật"), "co-so-du-lieu-giai-thuat");

    let s1 = ws
        .create_subject("Cơ sở dữ liệu", "#3B82F6", Some("HK1".to_string()))
        .unwrap();
    assert_eq!(s1.slug, "co-so-du-lieu");
    assert_eq!(ws.revisions.subjects, init_subj_rev + 1);
    for sub in STANDARD_LIBRARY_SUBFOLDERS {
        assert!(tmp.path().join("Library").join(&s1.slug).join(sub).is_dir());
    }

    let s2 = ws.create_subject("Cơ sở dữ liệu", "#10B981", None).unwrap();
    assert_eq!(s2.slug, "co-so-du-lieu-2");

    // Daily note lazy create & atomic save
    let (daily, initial_body) = ws.get_or_create_daily_note("2026-11-30").unwrap();
    assert!(initial_body.contains("30/11/2026"));
    ws.save_note_content(&daily.id, "# Updated daily\n\n- Review Rust")
        .unwrap();
    let loaded = ws.load_note_content(&daily).unwrap();
    assert_eq!(loaded, "# Updated daily\n\n- Review Rust");

    // Subject note + trash
    let subj_note = ws
        .create_subject_note(Some(&s1.id), "Chương 1", "# Chương 1\nNội dung")
        .unwrap();
    let note_file = tmp.path().join(&subj_note.relative_path);
    assert!(note_file.exists());
    let trashed_note = ws.move_note_to_trash(&subj_note.id).unwrap();
    assert!(trashed_note.is_some());
    assert!(!note_file.exists());
    assert!(trashed_note.unwrap().exists());

    // Linked external file (path-only; never copies or deletes original file on disk)
    let external_src_dir = TempDir::new().unwrap();
    let src_file = external_src_dir.path().join("slide_ch1.pdf");
    fs::write(&src_file, b"PDF-CONTENT-12345").unwrap();

    let linked = ws
        .import_file(&src_file, Some(&s1.id), "01_Tai_lieu")
        .unwrap();
    assert_eq!(linked.relative_path, src_file.to_string_lossy());
    let removed = ws.move_file_to_trash(&linked.id).unwrap();
    assert!(removed.is_none());
    assert!(src_file.exists());

    // Audio cache clear
    let audio_cache = ws.audio_cache_dir();
    fs::write(audio_cache.join("track1.mp3"), vec![1u8; 1024]).unwrap();
    let freed = ws.clear_audio_cache().unwrap();
    assert_eq!(freed, 1024);
    assert_eq!(fs::read_dir(&audio_cache).unwrap().count(), 0);

    // Path traversal rejection
    assert!(matches!(
        sanitize_relative_path("../etc/passwd"),
        Err(CoreError::InvalidPath { .. })
    ));

    // Pomodoro stats recording
    ws.pomodoro.record_session(PomodoroSession {
        id: "p1".to_string(),
        kind: PomodoroSessionKind::Work,
        started_at: 1000,
        ended_at: 1000 + 25 * 60 * 1000,
        duration_minutes: 25,
        completed: true,
        task_id: None,
        subject_id: Some(s1.id),
        extra: Default::default(),
    });
    assert_eq!(ws.pomodoro.total_sessions, 1);
    assert_eq!(ws.pomodoro.total_focus_minutes, 25);
}

#[test]
fn eisenhower_matrix_sorting_and_auto_urgency() {
    let now = 1_700_000_000_000i64;
    let hour = 3_600_000i64;

    let mut t_q2_soon = Task::new("Ôn thi giữa kỳ", EisenhowerQuadrant::Q2);
    t_q2_soon.deadline = Some(now + 12 * hour);
    t_q2_soon.subject_id = Some("sub-1".to_string());

    let mut t_q2_later = Task::new("Đọc sách tham khảo", EisenhowerQuadrant::Q2);
    t_q2_later.deadline = Some(now + 10 * 24 * hour);

    let mut t_q2_done = Task::new("Bài tập tuần 1", EisenhowerQuadrant::Q2);
    t_q2_done.deadline = Some(now + 2 * hour);
    t_q2_done.set_completed(true, now - 1000);

    let mut t_q1 = Task::new("Nộp lab hôm nay", EisenhowerQuadrant::Q1);
    t_q1.deadline = Some(now + 3 * hour);

    let mut tasks = vec![t_q2_done.clone(), t_q2_later.clone(), t_q2_soon.clone(), t_q1];

    let matrix = partition_tasks(&tasks, &TaskFilter::all());
    assert_eq!(matrix.q1.len(), 1);
    assert_eq!(matrix.q2.len(), 3);
    // Active tasks sorted by deadline ascending, completed task pushed to bottom
    assert_eq!(matrix.q2[0].id, t_q2_soon.id);
    assert_eq!(matrix.q2[1].id, t_q2_later.id);
    assert_eq!(matrix.q2[2].id, t_q2_done.id);

    // Filter by subject
    let subj_filter = TaskFilter {
        subject_id: Some("sub-1".to_string()),
        include_completed: false,
        search_query: None,
    };
    let filtered = partition_tasks(&tasks, &subj_filter);
    assert_eq!(filtered.q2.len(), 1);
    assert_eq!(filtered.q2[0].id, t_q2_soon.id);

    // Auto-urgency detection (48h threshold)
    let suggestions = detect_q2_promotion_suggestions(&tasks, now, DEFAULT_URGENCY_THRESHOLD_MS);
    assert_eq!(suggestions.len(), 1);
    assert_eq!(suggestions[0].task_id, t_q2_soon.id);
    assert!(!suggestions[0].overdue);

    // Promote Q2 -> Q1 and verify flags synced
    let promoted = promote_tasks_to_q1(&mut tasks, &[t_q2_soon.id.clone()], now);
    assert_eq!(promoted, 1);
    assert_eq!(tasks[2].eisenhower_quadrant, EisenhowerQuadrant::Q1);
    assert!(tasks[2].is_important && tasks[2].is_urgent);

    // Quick quadrant transition by key 1..=4
    assert!(move_task_to_quadrant_number(&mut tasks[1], 4, now));
    assert_eq!(tasks[1].eisenhower_quadrant, EisenhowerQuadrant::Q4);
    assert!(!tasks[1].is_important && !tasks[1].is_urgent);
    assert!(!move_task_to_quadrant_number(&mut tasks[1], 9, now));
}

#[test]
fn task_path_attachments_and_legacy_workspace_compat() {
    let tmp = TempDir::new().unwrap();
    // Seed legacy srsAlgorithm in settings.json + flashcards.json to prove zero breakage (QA-08 exception)
    fs::create_dir_all(tmp.path().join("AppData")).unwrap();
    fs::write(
        tmp.path().join("AppData/settings.json"),
        r#"{"theme":"light","srsAlgorithm":"fsrs"}"#,
    )
    .unwrap();
    fs::write(
        tmp.path().join("AppData/flashcards.json"),
        r#"[{"id":"old-1","content":"Legacy card"}]"#,
    )
    .unwrap();

    let mut ws = Workspace::load(tmp.path()).unwrap();
    assert_eq!(ws.settings.theme, ThemeMode::Light);

    let mut task = Task::new("Nộp bài Phân tích kinh doanh", EisenhowerQuadrant::Q1);
    task.lms_url = Some("https://lms.example.edu.vn/course/123".to_string());
    let task_id = task.id.clone();
    ws.tasks.push(task);
    ws.save_tasks().unwrap();

    // Create external Vietnamese filename (decomposed NFD) to test NFC display & path-only attachment
    let ext_dir = TempDir::new().unwrap();
    let pdf_path = ext_dir.path().join("Đe\u{0302}\u{0300}_ba\u{0300}i_nho\u{0301}m_da\u{0300}i.pdf");
    fs::write(&pdf_path, b"%PDF-1.7 sample").unwrap();

    let att = ws.attach_file_path_to_task(&task_id, &pdf_path).unwrap();
    assert_eq!(att.name, "Đề_bài_nhóm_dài.pdf");
    assert_eq!(att.file_path, pdf_path.to_string_lossy());

    // Add per-file note and verify round-trip after reload
    ws.tasks[0].attachments[0].note = "Nhóm mình làm câu 2, xem tiêu chí chấm trang 3".to_string();
    ws.save_tasks().unwrap();

    let reloaded = Workspace::load(tmp.path()).unwrap();
    assert_eq!(reloaded.tasks[0].attachments.len(), 1);
    assert_eq!(
        reloaded.tasks[0].attachments[0].note,
        "Nhóm mình làm câu 2, xem tiêu chí chấm trang 3"
    );
    assert_eq!(
        reloaded.tasks[0].lms_url.as_deref(),
        Some("https://lms.example.edu.vn/course/123")
    );

    // Invalid paths (missing file / directory) must fail cleanly without creating entries (QA-06)
    let missing_path = ext_dir.path().join("khong_ton_tai.docx");
    assert!(ws.attach_file_path_to_task(&task_id, &missing_path).is_err());
    assert!(ws.attach_file_path_to_task(&task_id, ext_dir.path()).is_err());
    assert_eq!(ws.tasks[0].attachments.len(), 1);

    // Removing link must NOT delete the original file on disk
    ws.remove_task_attachment(&task_id, &att.id).unwrap();
    assert!(ws.tasks[0].attachments.is_empty());
    assert!(pdf_path.exists());
}

#[test]
fn gpa_subject_semester_and_cumulative_calculations() {
    assert_eq!(score_10_to_4(8.7), 4.0);
    assert_eq!(score_10_to_letter(8.7), "A");
    assert_eq!(score_10_to_4(8.1), 3.5);
    assert_eq!(score_10_to_letter(8.1), "B+");
    assert_eq!(score_10_to_4(3.9), 0.0);
    assert_eq!(score_10_to_letter(3.9), "F");

    let subj_a = SubjectGrades {
        id: "sg1".to_string(),
        name: "HTTT".to_string(),
        linked_subject_id: None,
        credits: 3.0,
        include_in_gpa: true,
        is_starred: false,
        columns: vec![
            GradeItem {
                id: "c1".into(),
                name: "CC".into(),
                weight: 0.1,
                score: Some(9.0),
                max_score: None,
                extra: Default::default(),
            },
            GradeItem {
                id: "c2".into(),
                name: "GK".into(),
                weight: 0.3,
                score: Some(8.0),
                max_score: None,
                extra: Default::default(),
            },
            GradeItem {
                id: "c3".into(),
                name: "CK".into(),
                weight: 0.6,
                score: Some(9.0),
                max_score: None,
                extra: Default::default(),
            },
        ],
        extra: Default::default(),
    };
    let avg_a = calculate_subject_average(&subj_a);
    // 0.1*9 + 0.3*8 + 0.6*9 = 0.9 + 2.4 + 5.4 = 8.7 -> 4.0 (A)
    assert_eq!(avg_a.score_10, Some(8.7));
    assert_eq!(avg_a.score_4, Some(4.0));
    assert_eq!(avg_a.letter, Some("A"));
    assert!(avg_a.is_complete);

    // Percentage weights (10, 40, 50)
    let subj_b = SubjectGrades {
        id: "sg2".to_string(),
        name: "CSDL".to_string(),
        linked_subject_id: None,
        credits: 2.0,
        include_in_gpa: true,
        is_starred: false,
        columns: vec![
            GradeItem {
                id: "c4".into(),
                name: "GK".into(),
                weight: 40.0,
                score: Some(7.0),
                max_score: None,
                extra: Default::default(),
            },
            GradeItem {
                id: "c5".into(),
                name: "CK".into(),
                weight: 60.0,
                score: Some(8.0),
                max_score: None,
                extra: Default::default(),
            },
        ],
        extra: Default::default(),
    };
    let avg_b = calculate_subject_average(&subj_b);
    // (40*7 + 60*8) / 100 = 7.6 -> 3.0 (B)
    assert_eq!(avg_b.score_10, Some(7.6));
    assert_eq!(avg_b.score_4, Some(3.0));

    let subj_excluded = SubjectGrades {
        id: "sg3".to_string(),
        name: "GDTC".to_string(),
        linked_subject_id: None,
        credits: 2.0,
        include_in_gpa: false,
        is_starred: false,
        columns: vec![GradeItem {
            id: "c6".into(),
            name: "CK".into(),
            weight: 1.0,
            score: Some(5.0),
            max_score: None,
            extra: Default::default(),
        }],
        extra: Default::default(),
    };

    let sem = GradeSemester {
        id: "sem1".into(),
        name: "HK1".into(),
        semester_type: "manual".into(),
        linked_semester: None,
        subjects: vec![subj_a, subj_b, subj_excluded],
        created_at: 0,
        updated_at: 0,
        extra: Default::default(),
    };

    let sem_summary = calculate_semester_gpa(&sem);
    assert_eq!(sem_summary.total_credits, 7.0);
    assert_eq!(sem_summary.counted_credits, 5.0);
    // (8.7*3 + 7.6*2) / 5 = (26.1 + 15.2) / 5 = 8.26
    assert_eq!(sem_summary.gpa_10, Some(8.26));
    // (4.0*3 + 3.0*2) / 5 = 18 / 5 = 3.6
    assert_eq!(sem_summary.gpa_4, Some(3.6));

    let cum = calculate_cumulative_gpa(&[sem]);
    assert_eq!(cum.gpa_10, Some(8.26));
    assert_eq!(cum.gpa_4, Some(3.6));
}

#[test]
fn backup_create_list_and_restore_roundtrip() {
    let src = TempDir::new().unwrap();
    let mut ws = Workspace::load(src.path()).unwrap();
    let subj = ws.create_subject("Mạng máy tính", "#EF4444", None).unwrap();
    ws.tasks.push(Task::new("Làm lab TCP", EisenhowerQuadrant::Q1));
    ws.save_tasks().unwrap();
    ws.create_subject_note(Some(&subj.id), "Week 1", "# TCP/IP\nSYN/ACK")
        .unwrap();

    // Cache/audio should NOT be included in backup
    fs::write(ws.audio_cache_dir().join("cached.mp3"), b"cache-bytes").unwrap();

    let zip_path = create_backup(src.path(), None).unwrap();
    assert!(zip_path.exists());

    let listed = list_backups(src.path()).unwrap();
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].path, zip_path);

    let dst = TempDir::new().unwrap();
    let report = restore_backup(&zip_path, dst.path()).unwrap();
    assert!(report.files_restored >= 3);
    assert!(!dst.path().join("Cache/audio/cached.mp3").exists());

    let restored = Workspace::load(dst.path()).unwrap();
    assert_eq!(restored.subjects.len(), 1);
    assert_eq!(restored.subjects[0].slug, "mang-may-tinh");
    assert_eq!(restored.tasks.len(), 1);
    assert_eq!(restored.tasks[0].title, "Làm lab TCP");
    assert_eq!(restored.notes_index.len(), 1);
    let note_text = restored.load_note_content(&restored.notes_index[0]).unwrap();
    assert_eq!(note_text, "# TCP/IP\nSYN/ACK");
}

#[test]
fn theme_auto_mode_hours() {
    assert!(ThemeMode::Dark.is_dark_at_hour(12));
    assert!(!ThemeMode::Light.is_dark_at_hour(22));
    assert!(ThemeMode::Auto.is_dark_at_hour(18));
    assert!(ThemeMode::Auto.is_dark_at_hour(23));
    assert!(ThemeMode::Auto.is_dark_at_hour(0));
    assert!(ThemeMode::Auto.is_dark_at_hour(5));
    assert!(!ThemeMode::Auto.is_dark_at_hour(6));
    assert!(!ThemeMode::Auto.is_dark_at_hour(12));
    assert!(!ThemeMode::Auto.is_dark_at_hour(17));
}

#[test]
fn kt01_workspace_pointer_persists_across_reloads() {
    let tmp = TempDir::new().unwrap();
    let ws_a = tmp.path().join("WorkspaceA");
    let ws_b = tmp.path().join("WorkspaceB");
    let ptr_file = tmp.path().join("config").join("workspace.json");

    let mut a = Workspace::load(&ws_a).unwrap();
    a.tasks.push(Task::new("Task A", EisenhowerQuadrant::Q1));
    a.save_tasks().unwrap();
    corgi_core::save_workspace_root_to(&ptr_file, &ws_a).unwrap();

    let mut b = Workspace::load(&ws_b).unwrap();
    b.tasks.push(Task::new("Task B", EisenhowerQuadrant::Q2));
    b.save_tasks().unwrap();
    corgi_core::save_workspace_root_to(&ptr_file, &ws_b).unwrap();

    let loaded_root = corgi_core::load_workspace_root_from(&ptr_file).unwrap();
    assert_eq!(loaded_root, ws_b);

    let reopened = Workspace::load(&loaded_root).unwrap();
    assert_eq!(reopened.tasks.len(), 1);
    assert_eq!(reopened.tasks[0].title, "Task B");
}

#[test]
fn kt02_restore_replaces_leftovers_and_rolls_back_on_corrupt_zip() {
    let src = TempDir::new().unwrap();
    let mut ws_src = Workspace::load(src.path()).unwrap();
    ws_src
        .tasks
        .push(Task::new("From Backup", EisenhowerQuadrant::Q1));
    ws_src.save_tasks().unwrap();
    let zip_path = create_backup(src.path(), None).unwrap();

    // Target workspace has its own task + stale note file + existing Backups/Cache
    let dst = TempDir::new().unwrap();
    let mut ws_dst = Workspace::load(dst.path()).unwrap();
    ws_dst
        .tasks
        .push(Task::new("Original Live Task", EisenhowerQuadrant::Q2));
    ws_dst.save_tasks().unwrap();
    let stale_note = dst.path().join("Notes/Subject_Notes/stale.md");
    fs::write(&stale_note, b"should be removed on replace restore").unwrap();
    let existing_backup_marker = dst.path().join("Backups/keep_me.txt");
    fs::write(&existing_backup_marker, b"keep").unwrap();

    // 1. Corrupt ZIP mid-archive: truncate valid zip bytes and verify live data stays intact
    let raw_zip = fs::read(&zip_path).unwrap();
    let corrupt_zip = dst.path().join("Backups/corrupt.zip");
    fs::write(&corrupt_zip, &raw_zip[..raw_zip.len() / 2]).unwrap();
    assert!(restore_backup(&corrupt_zip, dst.path()).is_err());

    let after_failed = Workspace::load(dst.path()).unwrap();
    assert_eq!(after_failed.tasks.len(), 1);
    assert_eq!(after_failed.tasks[0].title, "Original Live Task");
    assert!(stale_note.exists());

    // 2. Valid ZIP restore replaces 5 data folders (removing stale_note) while keeping Backups/
    let report = restore_backup(&zip_path, dst.path()).unwrap();
    assert!(report.files_restored >= 1);
    assert!(!stale_note.exists());
    assert!(existing_backup_marker.exists());

    let after_ok = Workspace::load(dst.path()).unwrap();
    assert_eq!(after_ok.tasks.len(), 1);
    assert_eq!(after_ok.tasks[0].title, "From Backup");
}

#[test]
fn nfc_normalization_fixes_macos_nfd_vietnamese_filenames() {
    let nfd = "KDC_ma\u{0302}\u{0303}u test.docx";
    assert_eq!(corgi_core::normalize_nfc(nfd), "KDC_mẫu test.docx");
}

#[test]
fn task_attachment_copy_survives_source_move_and_backup_restore() {
    let ws_dir = TempDir::new().unwrap();
    fs::create_dir_all(ws_dir.path().join("AppData")).unwrap();
    fs::write(
        ws_dir.path().join("AppData/flashcards.json"),
        r#"[{"id":"fc-legacy-1","front":"Ôn tập"}]"#,
    )
    .unwrap();

    let mut ws = Workspace::load(ws_dir.path()).unwrap();
    let task = Task::new("Nộp bài tập lớn", EisenhowerQuadrant::Q1);
    let task_id = task.id.clone();
    ws.tasks.push(task);
    ws.save_tasks().unwrap();

    let downloads = TempDir::new().unwrap();
    let src_pdf = downloads.path().join("Đe\u{0302}\u{0300}_ba\u{0300}i.pdf");
    let src_weird = downloads.path().join("du_lieu.corgidata");
    fs::write(&src_pdf, b"%PDF-1.7 test payload").unwrap();
    fs::write(&src_weird, b"custom binary content").unwrap();

    let mut att1 = Workspace::make_path_only_task_attachment(&src_pdf).unwrap();
    let att2 = Workspace::make_path_only_task_attachment(&src_weird).unwrap();
    att1.note = "Ghi chú riêng cho PDF".to_string();

    assert!(Path::new(&att1.file_path).is_absolute());
    assert!(!ws.task_attachments_dir(&task_id).exists());

    ws.tasks[0].attachments.push(att1);
    ws.tasks[0].attachments.push(att2);
    ws.save_tasks().unwrap();

    let reloaded = Workspace::load(ws_dir.path()).unwrap();
    assert_eq!(reloaded.tasks[0].attachments.len(), 2);
    let resolved1 = reloaded.resolve_task_attachment_path(&reloaded.tasks[0].attachments[0].file_path);
    let resolved2 = reloaded.resolve_task_attachment_path(&reloaded.tasks[0].attachments[1].file_path);
    assert_eq!(fs::read(resolved1).unwrap(), b"%PDF-1.7 test payload");
    assert_eq!(fs::read(resolved2).unwrap(), b"custom binary content");

    // Backup & restore into a fresh workspace preserves attachment links and legacy flashcards.json
    let zip_path = create_backup(ws_dir.path(), None).unwrap();
    let restored_dir = TempDir::new().unwrap();
    let _ = Workspace::load(restored_dir.path()).unwrap();
    restore_backup(&zip_path, restored_dir.path()).unwrap();

    let restored = Workspace::load(restored_dir.path()).unwrap();
    assert_eq!(restored.tasks[0].attachments.len(), 2);
    assert_eq!(
        restored.tasks[0].attachments[0].note,
        "Ghi chú riêng cho PDF"
    );
    let r1 = restored.resolve_task_attachment_path(&restored.tasks[0].attachments[0].file_path);
    assert_eq!(fs::read(r1).unwrap(), b"%PDF-1.7 test payload");
    assert!(restored_dir.path().join("AppData/flashcards.json").is_file());
}

#[test]
fn settings_color_scheme_roundtrip_and_legacy_default() {
    let tmp = TempDir::new().unwrap();
    fs::create_dir_all(tmp.path().join("AppData")).unwrap();
    fs::write(
        tmp.path().join("AppData/settings.json"),
        r#"{"theme":"light","fontSize":14.0}"#,
    )
    .unwrap();

    let mut ws = Workspace::load(tmp.path()).unwrap();
    assert_eq!(ws.settings.color_scheme, corgi_core::ColorScheme::Matcha);

    ws.settings.color_scheme = corgi_core::ColorScheme::Ocean;
    ws.save_settings().unwrap();
    assert_eq!(
        Workspace::load(tmp.path()).unwrap().settings.color_scheme,
        corgi_core::ColorScheme::Ocean
    );

    ws.settings.color_scheme = corgi_core::ColorScheme::WarmCream;
    ws.save_settings().unwrap();
    assert_eq!(
        Workspace::load(tmp.path()).unwrap().settings.color_scheme,
        corgi_core::ColorScheme::WarmCream
    );
}
