//! Library file manager per subject (path-only links, OS drag-and-drop,
//! native file picker, manual path import, and safe unlink without touching original files).

use corgi_core::{normalize_nfc, now_ms};
use corgi_ui::{
    font_icon, icons, ActionButton, Badge, BadgeTone, ButtonSize, Card, Modal, Palette, UiExt,
    UiMetrics,
};
use egui::{RichText, ScrollArea, Stroke, TextEdit, Ui};

use crate::state::AppState;
use crate::stickers::file_type_badge_info;
use crate::views::study_state::{
    expand_tilde, file_manager_label, format_timestamp_vi, open_local_file_checked,
    parse_hex_color, reveal_path_in_file_manager, PendingFilePicker,
};

#[derive(Clone)]
enum FileRowAction {
    OpenExternal(String),
    RevealInFinder(String),
    EditNote(String),
    SetStatus { file_id: String, status: String },
    MoveToTrash(String),
}

pub fn show(ui: &mut Ui, state: &mut AppState) {
    let p = Palette::of(ui.ctx());
    let m = UiMetrics::of(ui.ctx());

    // Poll non-blocking file picker if open (L12)
    if let Some(picker) = state.study.files.file_picker.as_ref() {
        if let Some(picked) = picker.try_take() {
            state.study.files.file_picker = None;
            if !picked.is_empty() {
                let subject_id = state.selected_subject_id.clone();
                let mut linked = 0usize;
                for p in picked {
                    match state.workspace.import_file(&p, subject_id.as_deref(), "") {
                        Ok(_) => linked += 1,
                        Err(err) => {
                            state
                                .toasts
                                .error("Không thể liên kết tệp", Some(err.to_string()));
                        }
                    }
                }
                if linked > 0 {
                    state.toasts.success(format!(
                        "Đã liên kết {linked} tệp (không tạo bản sao)."
                    ));
                }
            }
        }
    }

    // Handle OS drag-and-drop files anywhere on this view
    handle_dropped_files(ui.ctx(), state);
    let hovering_files = !ui.ctx().input(|i| i.raw.hovered_files.is_empty());

    // Header + search (L09: concise placeholder)
    ui.horizontal_wrapped(|ui| {
        ui.section_title("Tài liệu học tập");
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.add(
                m.singleline_input(&mut state.study.files.search_query, "Tìm tài liệu...")
                    .desired_width((200.0 * m.font_scale).min(ui.available_width().max(140.0))),
            );
        });
    });
    ui.space_sm();

    // Subject & Subfolder filter bar
    Card::new()
        .padding(egui::Margin::symmetric(14.0, 10.0))
        .elevated(false)
        .show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.muted_label("Môn học:");
                let current_subj_text = state
                    .selected_subject_id
                    .as_deref()
                    .and_then(|sid| state.workspace.subjects.iter().find(|s| s.id == sid))
                    .map(|s| s.name.clone())
                    .unwrap_or_else(|| "Tất cả môn học".to_string());

                egui::ComboBox::from_id_salt("files_subject_selector")
                    .selected_text(current_subj_text)
                    .width(210.0)
                    .show_ui(ui, |ui| {
                        if ui
                            .selectable_label(state.selected_subject_id.is_none(), "Tất cả môn học")
                            .clicked()
                        {
                            state.selected_subject_id = None;
                        }
                        for subj in &state.workspace.subjects {
                            let sel =
                                state.selected_subject_id.as_deref() == Some(subj.id.as_str());
                            if ui.selectable_label(sel, &subj.name).clicked() {
                                state.selected_subject_id = Some(subj.id.clone());
                            }
                        }
                    });

                ui.separator();
                ui.muted_label("Trạng thái:");
                for (code, label) in [
                    (None, "Tất cả"),
                    (Some("chua-xem"), "Chưa xem"),
                    (Some("dang-hoc"), "Đang học"),
                    (Some("da-xong"), "Đã xong"),
                ] {
                    let sel = state.study.files.status_filter.as_deref() == code;
                    if ui.selectable_label(sel, label).clicked() {
                        state.study.files.status_filter = code.map(ToOwned::to_owned);
                    }
                }
            });
        });

    ui.space_sm();

    // Drag & Drop Zone + Native Picker + Manual Path Import Card (path-only)
    let drop_border = if hovering_files { p.primary } else { p.border };
    let drop_fill = if hovering_files {
        p.selected_bg
    } else {
        p.card
    };

    Card::new()
        .fill(drop_fill)
        .border_color(drop_border)
        .padding(egui::Margin::symmetric(14.0, 12.0))
        .show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                icons::icon_label(ui, icons::UPLOAD, m.font_xl, p.primary);
                if hovering_files {
                    ui.strong_label("Thả tệp vào đây để liên kết ngay vào tài liệu môn học!");
                } else {
                    ui.strong_label("Kéo & thả tệp từ Finder hoặc chọn tệp");
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let picking = state.study.files.file_picker.is_some();
                    if ui
                        .add(
                            ActionButton::primary(if picking {
                                "Đang mở hộp chọn..."
                            } else {
                                "Chọn tệp"
                            })
                            .icon(icons::PLUS)
                            .size(ButtonSize::Small)
                            .enabled(!picking),
                        )
                        .clicked()
                    {
                        state.study.files.file_picker = Some(PendingFilePicker::spawn(
                            ui.ctx(),
                            "Chọn tài liệu học tập",
                        ));
                    }
                });
            });

            ui.space_xs();
            // L05: Measure button width dynamically by font_scale and stack on narrow screens so "Thêm đường dẫn" never clips
            let add_path_btn_w = (152.0 * m.font_scale).max(152.0);
            let card_avail = ui.available_width();
            let enter_pressed = ui.input(|i| i.key_pressed(egui::Key::Enter));
            if card_avail < add_path_btn_w + 220.0 {
                let input_resp = ui.add(
                    m.singleline_input(
                        &mut state.study.files.manual_path_input,
                        "Nhập đường dẫn tệp (VD: ~/Downloads/Bai_giang.pdf)...",
                    )
                    .desired_width(f32::INFINITY),
                );
                ui.add_space(4.0);
                if ui
                    .add(
                        ActionButton::secondary("Thêm đường dẫn")
                            .icon(icons::PLUS)
                            .size(ButtonSize::Small),
                    )
                    .clicked()
                    || (input_resp.lost_focus() && enter_pressed)
                {
                    import_manual_path(state);
                }
            } else {
                ui.horizontal(|ui| {
                    let input_w = (card_avail - add_path_btn_w - 16.0).max(160.0);
                    let input_resp = ui.add(
                        m.singleline_input(
                            &mut state.study.files.manual_path_input,
                            "Nhập đường dẫn tệp (VD: ~/Downloads/Bai_giang.pdf)...",
                        )
                        .desired_width(input_w),
                    );

                    if ui
                        .add(
                            ActionButton::secondary("Thêm đường dẫn")
                                .icon(icons::PLUS)
                                .size(ButtonSize::Small),
                        )
                        .clicked()
                        || (input_resp.lost_focus() && enter_pressed)
                    {
                        import_manual_path(state);
                    }
                });
            }
        });

    ui.space_sm();

    // Filter file indices (normalize NFC so decomposed macOS filenames match search)
    let query = normalize_nfc(state.study.files.search_query.trim()).to_lowercase();
    let subj_filter = state.selected_subject_id.as_deref();
    let status_filter = state.study.files.status_filter.as_deref();

    let mut filtered_indices: Vec<usize> = state
        .workspace
        .files
        .iter()
        .enumerate()
        .filter(|(_, f)| match subj_filter {
            Some(sid) => f.subject_id.as_deref() == Some(sid),
            None => true,
        })
        .filter(|(_, f)| match status_filter {
            Some(st) => f.status == st,
            None => true,
        })
        .filter(|(_, f)| {
            query.is_empty()
                || normalize_nfc(&f.name).to_lowercase().contains(&query)
                || normalize_nfc(&f.note).to_lowercase().contains(&query)
                || normalize_nfc(&f.relative_path)
                    .to_lowercase()
                    .contains(&query)
        })
        .map(|(i, _)| i)
        .collect();

    filtered_indices.sort_by(|&a, &b| {
        state.workspace.files[b]
            .created_at
            .cmp(&state.workspace.files[a].created_at)
    });

    ui.horizontal(|ui| {
        ui.muted_label(format!("Hiển thị {} tệp tài liệu", filtered_indices.len()));
    });
    ui.space_xs();

    if filtered_indices.is_empty() {
        Card::new().elevated(false).show(ui, |ui| {
            ui.muted_label(
                "Chưa có tài liệu nào trong mục này. Hãy kéo-thả tệp PDF, DOCX, hình ảnh từ Finder vào cửa sổ!",
            );
        });
    } else {
        let mut action: Option<FileRowAction> = None;
        let avail_w = ui.available_width();
        let narrow_row = avail_w < 780.0 || m.font_scale > 1.25;
        let compact_actions = avail_w < 1020.0 || m.font_scale > 1.05;

        let render_file_row = |ui: &mut Ui, idx: usize, action: &mut Option<FileRowAction>| {
            let file = &state.workspace.files[idx];
            let subj = file
                .subject_id
                .as_deref()
                .and_then(|sid| state.workspace.subjects.iter().find(|s| s.id == sid));
            let (file_icon, ext_label) = file_type_badge_info(&file.name);
            let display_name = normalize_nfc(&file.name);

            let render_actions = |ui: &mut Ui, action: &mut Option<FileRowAction>| {
                if compact_actions {
                    ui.menu_button(
                        RichText::new(icons::ELLIPSIS_H)
                            .font(font_icon(m.font_md))
                            .color(p.text),
                        |ui| {
                            if ui
                                .button(format!(
                                    "{} Hiện trong {}",
                                    icons::FOLDER_OPEN,
                                    file_manager_label()
                                ))
                                .clicked()
                            {
                                *action =
                                    Some(FileRowAction::RevealInFinder(file.relative_path.clone()));
                                ui.close_menu();
                            }
                            if ui
                                .button(format!("{} Ghi chú tệp", icons::EDIT))
                                .clicked()
                            {
                                *action = Some(FileRowAction::EditNote(file.id.clone()));
                                ui.close_menu();
                            }
                            if ui
                                .button(format!("{} Gỡ khỏi danh sách", icons::TRASH))
                                .clicked()
                            {
                                *action = Some(FileRowAction::MoveToTrash(file.id.clone()));
                                ui.close_menu();
                            }
                        },
                    )
                    .response
                    .on_hover_text("Thao tác khác (Finder, Ghi chú, Gỡ)");
                } else {
                    if icons::icon_button(
                        ui,
                        icons::TRASH,
                        "Gỡ khỏi danh sách (giữ nguyên tệp gốc trên máy)",
                    )
                    .clicked()
                    {
                        *action = Some(FileRowAction::MoveToTrash(file.id.clone()));
                    }

                    if icons::icon_button(ui, icons::EDIT, "Ghi chú ngắn cho tệp").clicked() {
                        *action = Some(FileRowAction::EditNote(file.id.clone()));
                    }

                    if ui
                        .add(
                            ActionButton::secondary(file_manager_label())
                                .icon(icons::FOLDER_OPEN)
                                .size(ButtonSize::Small),
                        )
                        .on_hover_text("Hiện trong trình quản lý tệp")
                        .clicked()
                    {
                        *action = Some(FileRowAction::RevealInFinder(file.relative_path.clone()));
                    }
                }

                let next_status = next_file_status(&file.status);
                if ui
                    .add(ActionButton::secondary("Đổi trạng thái").size(ButtonSize::Small))
                    .on_hover_text("Chuyển trạng thái: Chưa xem -> Đang học -> Đã xong")
                    .clicked()
                {
                    *action = Some(FileRowAction::SetStatus {
                        file_id: file.id.clone(),
                        status: next_status.to_string(),
                    });
                }

                if ui
                    .add(
                        ActionButton::primary("Mở")
                            .icon(icons::EXTERNAL_LINK)
                            .size(ButtonSize::Small),
                    )
                    .on_hover_text("Mở bằng ứng dụng mặc định")
                    .clicked()
                {
                    *action = Some(FileRowAction::OpenExternal(file.relative_path.clone()));
                }
            };

            let render_info = |ui: &mut Ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.add(
                        egui::Label::new(
                            RichText::new(&display_name)
                                .size(m.font_md)
                                .color(p.text_strong)
                                .strong(),
                        )
                        .truncate(),
                    );
                    if let Some(s) = subj {
                        let c = parse_hex_color(&s.color, p.secondary);
                        ui.add(Badge::new(&s.name).color(c));
                    }
                    let (st_label, st_tone) = status_badge_meta(&file.status);
                    ui.add(Badge::new(st_label).tone(st_tone));
                });

                let subtitle = if file.note.trim().is_empty() {
                    format_timestamp_vi(file.created_at)
                } else {
                    format!("Ghi chú: {}", file.note)
                };
                ui.add(
                    egui::Label::new(RichText::new(subtitle).size(m.font_xs).color(p.text_muted))
                        .truncate(),
                );
            };

            egui::Frame::none()
                .fill(p.card)
                .stroke(Stroke::new(1.0_f32, p.border))
                .rounding(egui::Rounding::same(m.radius_md))
                .inner_margin(egui::Margin::symmetric(12.0, 8.0))
                .show(ui, |ui| {
                    ui.set_min_width(ui.available_width());
                    if narrow_row {
                        ui.horizontal(|ui| {
                            icons::icon_label(ui, file_icon, m.font_xl, p.primary);
                            ui.add(Badge::new(ext_label).tone(BadgeTone::Neutral));
                            ui.vertical(render_info);
                        });
                        ui.add_space(6.0);
                        ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing.x = 6.0;
                            render_actions(ui, action);
                        });
                    } else {
                        let row_w = ui.available_width();
                        let actions_w = if compact_actions {
                            255.0 * m.font_scale.max(1.0)
                        } else {
                            400.0 * m.font_scale.max(1.0)
                        };
                        let left_w = (row_w - 86.0 - actions_w - 16.0).max(120.0);
                        ui.horizontal(|ui| {
                            icons::icon_label(ui, file_icon, m.font_xl, p.primary);
                            ui.add(Badge::new(ext_label).tone(BadgeTone::Neutral));

                            ui.vertical(|ui| {
                                ui.set_width(left_w);
                                ui.set_max_width(left_w);
                                render_info(ui);
                            });

                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    ui.spacing_mut().item_spacing.x = 6.0;
                                    render_actions(ui, action);
                                },
                            );
                        });
                    }
                });
        };

        let scroll = ScrollArea::vertical()
            .id_salt("files_virtual_list")
            .auto_shrink([false, false]);

        if filtered_indices.len() <= 200 {
            scroll.show(ui, |ui| {
                for &idx in &filtered_indices {
                    render_file_row(ui, idx, &mut action);
                    ui.add_space(4.0);
                }
            });
        } else {
            let row_height = if narrow_row {
                104.0 * m.font_scale.max(1.0)
            } else {
                68.0 * m.font_scale.max(1.0)
            };
            scroll.show_rows(ui, row_height, filtered_indices.len(), |ui, range| {
                for row_i in range {
                    render_file_row(ui, filtered_indices[row_i], &mut action);
                }
            });
        }

        if let Some(act) = action {
            execute_file_action(state, act);
        }
    }

    render_file_note_modal(ui.ctx(), state);
}

fn handle_dropped_files(ctx: &egui::Context, state: &mut AppState) {
    let dropped = ctx.input(|i| i.raw.dropped_files.clone());
    if dropped.is_empty() {
        return;
    }

    let subject_id = state.selected_subject_id.clone();

    let mut imported_count = 0usize;
    for df in dropped {
        if let Some(path) = df.path {
            match state
                .workspace
                .import_file(&path, subject_id.as_deref(), "")
            {
                Ok(_) => {
                    imported_count += 1;
                }
                Err(err) => {
                    state
                        .toasts
                        .error("Không thể liên kết tệp kéo-thả", Some(err.to_string()));
                }
            }
        }
    }

    if imported_count > 0 {
        state
            .toasts
            .success(format!("Đã thêm {imported_count} tệp!"));
    }
}

fn import_manual_path(state: &mut AppState) {
    let raw = state.study.files.manual_path_input.trim();
    if raw.is_empty() {
        state.toasts.warning("Vui lòng nhập đường dẫn tệp cần thêm");
        return;
    }
    let path = expand_tilde(raw);
    let subject_id = state.selected_subject_id.clone();

    match state
        .workspace
        .import_file(&path, subject_id.as_deref(), "")
    {
        Ok(entry) => {
            state.study.files.manual_path_input.clear();
            state
                .toasts
                .success(format!("Đã liên kết tệp \"{}\"", entry.name));
        }
        Err(err) => {
            state
                .toasts
                .error("Không tìm thấy hoặc không đọc được tệp", Some(err.to_string()));
        }
    }
}

fn execute_file_action(state: &mut AppState, action: FileRowAction) {
    match action {
        FileRowAction::OpenExternal(stored_path) => {
            match state.workspace.resolve_stored_path(&stored_path) {
                Ok(full) => {
                    if let Err(msg) = open_local_file_checked(&full) {
                        state.toasts.error("Không thể mở tệp", Some(msg));
                    } else {
                        state.record_recent_file(&stored_path);
                    }
                }
                Err(err) => {
                    state
                        .toasts
                        .error("Đường dẫn tệp không hợp lệ", Some(err.to_string()));
                }
            }
        }
        FileRowAction::RevealInFinder(stored_path) => {
            match state.workspace.resolve_stored_path(&stored_path) {
                Ok(full) => {
                    if !full.exists() {
                        state.toasts.error(
                            "Không tìm thấy tệp trên ổ đĩa",
                            Some(full.to_string_lossy().to_string()),
                        );
                        return;
                    }
                    if let Err(err) = reveal_path_in_file_manager(&full) {
                        state
                            .toasts
                            .error("Không thể mở trình quản lý tệp", Some(err.to_string()));
                    } else {
                        state.record_recent_file(&stored_path);
                    }
                }
                Err(err) => {
                    state
                        .toasts
                        .error("Đường dẫn tệp không hợp lệ", Some(err.to_string()));
                }
            }
        }
        FileRowAction::EditNote(file_id) => {
            if let Some(f) = state.workspace.files.iter().find(|f| f.id == file_id) {
                state.study.files.editing_note_file_id = Some(f.id.clone());
                state.study.files.edit_note_buf = f.note.clone();
            }
        }
        FileRowAction::SetStatus { file_id, status } => {
            if let Some(f) = state.workspace.files.iter_mut().find(|f| f.id == file_id) {
                f.status = status;
                f.updated_at = now_ms();
            }
            state.workspace.revisions.files = state.workspace.revisions.files.wrapping_add(1);
            let _ = state.workspace.save_files();
        }
        FileRowAction::MoveToTrash(file_id) => match state.workspace.move_file_to_trash(&file_id) {
            Ok(_) => {
                state
                    .toasts
                    .info("Đã gỡ liên kết khỏi danh sách (tệp gốc trên máy vẫn giữ nguyên)");
            }
            Err(err) => {
                state
                    .toasts
                    .error("Không thể gỡ liên kết tệp", Some(err.to_string()));
            }
        },
    }
}

fn render_file_note_modal(ctx: &egui::Context, state: &mut AppState) {
    let Some(fid) = state.study.files.editing_note_file_id.clone() else {
        return;
    };

    let mut open = true;
    let mut save_clicked = false;

    Modal::new("edit_file_note_modal", &mut open)
        .heading("Ghi chú cho tệp tài liệu")
        .footer(|ui| {
            if ui
                .add(ActionButton::primary("Lưu ghi chú").icon(icons::SAVE))
                .clicked()
            {
                save_clicked = true;
            }
        })
        .show(ctx, |ui| {
            ui.add(
                TextEdit::multiline(&mut state.study.files.edit_note_buf)
                    .desired_rows(3)
                    .desired_width(f32::INFINITY)
                    .hint_text("VD: Đọc kỹ chương 2 & chương 4 cho kỳ thi giữa kỳ..."),
            );
        });

    if !open {
        state.study.files.editing_note_file_id = None;
        return;
    }

    if save_clicked {
        if let Some(f) = state.workspace.files.iter_mut().find(|f| f.id == fid) {
            f.note = state.study.files.edit_note_buf.trim().to_string();
            f.updated_at = now_ms();
        }
        state.workspace.revisions.files = state.workspace.revisions.files.wrapping_add(1);
        let _ = state.workspace.save_files();
        state.study.files.editing_note_file_id = None;
        state.toasts.success("Đã cập nhật ghi chú tài liệu");
    }
}

fn status_badge_meta(status: &str) -> (&'static str, BadgeTone) {
    match status {
        "dang-hoc" => ("Đang học", BadgeTone::Warning),
        "da-xong" => ("Đã xong", BadgeTone::Success),
        _ => ("Chưa xem", BadgeTone::Neutral),
    }
}

fn next_file_status(current: &str) -> &'static str {
    match current {
        "chua-xem" => "dang-hoc",
        "dang-hoc" => "da-xong",
        _ => "chua-xem",
    }
}
