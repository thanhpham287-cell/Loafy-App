//! Exam Prep (`Ôn thi`) view (`BA06`, `BA07`):
//! per-subject exam materials (path-only links, NFC filenames, per-file notes)
//! and direct navigation to `Trang trường` via `Link ôn thi`.

use std::path::PathBuf;

use corgi_core::{normalize_nfc, now_ms};
use corgi_ui::{
    font_icon, icons, ActionButton, Badge, ButtonSize, Card, CraftCardTone, Modal, Palette, UiExt,
    UiMetrics,
};
use egui::{Frame, Margin, RichText, Rounding, ScrollArea, Sense, Stroke, TextEdit, Ui};

use crate::state::{AppState, AppTab};
use crate::stickers::{file_type_badge_info, show_card_sticker_responsive, StickerKind};
use crate::views::study_state::{
    format_timestamp_vi, open_local_file_checked, parse_hex_color, PendingFilePicker,
};

enum ExamFileAction {
    Open(String),
    EditNote(String),
    RemoveLink(String),
}

pub fn show(ui: &mut Ui, state: &mut AppState) {
    let p = Palette::of(ui.ctx());
    let m = UiMetrics::of(ui.ctx());

    // Poll non-blocking file picker if open (L12)
    if let Some(picker) = state.study.exam_prep.file_picker.as_ref() {
        if let Some(picked) = picker.try_take() {
            state.study.exam_prep.file_picker = None;
            if !picked.is_empty() {
                attach_exam_files(state, &picked);
            }
        }
    }

    // Handle OS drag-and-drop directly onto Ôn thi
    handle_exam_dropped_files(ui.ctx(), state);
    let hovering_files = !ui.ctx().input(|i| i.raw.hovered_files.is_empty());

    ScrollArea::vertical()
        .id_salt("exam_prep_scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            let max_w = m.reading_max_width.min(ui.available_width());
            let side_pad = ((ui.available_width() - max_w) * 0.5).max(0.0);

            ui.horizontal_top(|ui| {
                if side_pad > 0.0 {
                    ui.add_space(side_pad);
                }
                ui.vertical(|ui| {
                    ui.set_max_width(max_w);

                    // Header Card with Craft Sage pastel frame + responsive Corgi Exam sticker (BA04, BA07)
                    let (sage_border, sage_tint) = p.craft_card_colors(CraftCardTone::Sage);
                    Card::new()
                        .craft_frame(sage_border, Some(sage_tint))
                        .show(ui, |ui| {
                        let card_w = ui.available_width();
                        let show_img = card_w >= 460.0 && m.font_scale <= 1.30;
                        let left_w = if show_img {
                            (card_w - 110.0).max(180.0)
                        } else {
                            card_w
                        };
                        ui.horizontal(|ui| {
                            ui.vertical(|ui| {
                                ui.set_max_width(left_w);
                                ui.section_title("Ôn thi");
                                ui.space_sm();
                                ui.horizontal_wrapped(|ui| {
                                    let picking = state.study.exam_prep.file_picker.is_some();
                                    if ui
                                        .add(
                                            ActionButton::primary(if picking {
                                                "Đang mở hộp chọn..."
                                            } else {
                                                "Chọn tệp ôn tập"
                                            })
                                            .icon(icons::PLUS)
                                            .size(ButtonSize::Medium)
                                            .enabled(!picking),
                                        )
                                        .clicked()
                                    {
                                        state.study.exam_prep.file_picker =
                                            Some(PendingFilePicker::spawn(
                                                ui.ctx(),
                                                "Chọn tài liệu ôn thi",
                                            ));
                                    }

                                    if ui
                                        .add(
                                            ActionButton::secondary("Link ôn thi")
                                                .icon(icons::EXTERNAL_LINK)
                                                .size(ButtonSize::Medium),
                                        )
                                        .on_hover_text("Mở Trang trường để lưu hoặc mở các liên kết ôn thi")
                                        .clicked()
                                    {
                                        state.study.school.editing_id = None;
                                        if state.study.school.draft_title.trim().is_empty() {
                                            state.study.school.draft_title =
                                                "Link ôn thi".to_string();
                                        }
                                        state.active_tab = AppTab::SchoolPortal;
                                    }
                                });
                            });

                            if show_img {
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        show_card_sticker_responsive(
                                            ui,
                                            StickerKind::Exam,
                                            card_w,
                                            m.font_scale,
                                        );
                                    },
                                );
                            }
                        });
                    });

                    ui.space_md();

                    // Subject filter + Drop zone + Search
                    let drop_border = if hovering_files { p.primary } else { p.border };
                    let drop_fill = if hovering_files {
                        p.selected_bg
                    } else {
                        p.card
                    };

                    Card::new()
                        .fill(drop_fill)
                        .border_color(drop_border)
                        .show(ui, |ui| {
                            ui.horizontal_wrapped(|ui| {
                                ui.muted_label("Môn học:");
                                let current_subj = state
                                    .selected_subject_id
                                    .as_deref()
                                    .and_then(|sid| {
                                        state.workspace.subjects.iter().find(|s| s.id == sid)
                                    })
                                    .map(|s| s.name.clone())
                                    .unwrap_or_else(|| "Tất cả môn học".to_string());

                                egui::ComboBox::from_id_salt("exam_prep_subject_combo")
                                    .selected_text(current_subj)
                                    .width(210.0)
                                    .show_ui(ui, |ui| {
                                        if ui
                                            .selectable_label(
                                                state.selected_subject_id.is_none(),
                                                "Tất cả môn học",
                                            )
                                            .clicked()
                                        {
                                            state.selected_subject_id = None;
                                        }
                                        for subj in &state.workspace.subjects {
                                            let sel = state.selected_subject_id.as_deref()
                                                == Some(subj.id.as_str());
                                            if ui.selectable_label(sel, &subj.name).clicked() {
                                                state.selected_subject_id = Some(subj.id.clone());
                                            }
                                        }
                                    });

                                ui.add(
                                    m.singleline_input(
                                        &mut state.study.exam_prep.search_query,
                                        "Tìm đề ôn...",
                                    )
                                    .desired_width((190.0 * m.font_scale).min(240.0)),
                                );
                            });

                            ui.space_xs();
                            ui.muted_label(if hovering_files {
                                "Thả tệp vào đây để gắn vào danh sách Ôn thi..."
                            } else {
                                "Kéo & thả PDF, Word hoặc ảnh vào đây."
                            });

                            if let Some(ref err) = state.study.exam_prep.attach_error {
                                ui.space_xs();
                                Frame::none()
                                    .fill(corgi_ui::with_alpha(p.danger, if p.is_dark { 40 } else { 22 }))
                                    .stroke(Stroke::new(1.0_f32, p.danger))
                                    .rounding(Rounding::same(m.radius_sm))
                                    .inner_margin(Margin::symmetric(10.0, 6.0))
                                    .show(ui, |ui| {
                                        ui.horizontal_wrapped(|ui| {
                                            icons::icon_label(
                                                ui,
                                                icons::ALERT_CIRCLE,
                                                m.font_sm,
                                                p.danger,
                                            );
                                            ui.label(
                                                RichText::new(err)
                                                    .size(m.font_sm)
                                                    .color(p.danger),
                                            );
                                        });
                                    });
                            }
                        });

                    ui.space_md();

                    // Filtered exam prep files
                    let query = normalize_nfc(state.study.exam_prep.search_query.trim())
                        .to_lowercase();
                    let subj_filter = state.selected_subject_id.as_deref();

                    let mut indices: Vec<usize> = state
                        .workspace
                        .files
                        .iter()
                        .enumerate()
                        .filter(|(_, f)| f.tags.iter().any(|t| t == "on-thi"))
                        .filter(|(_, f)| match subj_filter {
                            Some(sid) => f.subject_id.as_deref() == Some(sid),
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

                    indices.sort_by(|&a, &b| {
                        state.workspace.files[b]
                            .created_at
                            .cmp(&state.workspace.files[a].created_at)
                    });

                    ui.muted_label(format!("Tài liệu ôn thi ({})", indices.len()));
                    ui.space_xs();

                    if indices.is_empty() {
                        Card::new().elevated(false).show(ui, |ui| {
                            ui.muted_label(
                                "Chưa có tài liệu ôn thi cho môn này. Kéo thả tệp vào hoặc bấm \"Chọn tệp ôn tập\" ở trên.",
                            );
                        });
                    } else {
                        let mut pending: Option<ExamFileAction> = None;
                        for idx in indices {
                            let file = &state.workspace.files[idx];
                            let display_name = normalize_nfc(&file.name);
                            let (file_ic, ext_lbl) = file_type_badge_info(&display_name);
                            let subj = file
                                .subject_id
                                .as_deref()
                                .and_then(|sid| state.workspace.subjects.iter().find(|s| s.id == sid));

                            Frame::none()
                                .fill(p.card)
                                .stroke(Stroke::new(1.0_f32, p.border))
                                .rounding(Rounding::same(m.radius_md))
                                .inner_margin(Margin::symmetric(14.0, 10.0))
                                .show(ui, |ui| {
                                    ui.set_min_width(ui.available_width());
                                    let row_w = ui.available_width();
                                    let narrow = row_w < 540.0 || m.font_scale > 1.20;
                                    let info_w = if narrow {
                                        (row_w - 54.0).max(120.0)
                                    } else {
                                        (row_w - 260.0).max(140.0)
                                    };

                                    ui.horizontal(|ui| {
                                        // Craft mini-document badge
                                        let (badge_rect, _) = ui.allocate_exact_size(
                                            egui::vec2(38.0, 44.0),
                                            Sense::hover(),
                                        );
                                        ui.painter().rect_filled(
                                            badge_rect,
                                            Rounding::same(6.0),
                                            p.surface,
                                        );
                                        ui.painter().rect_stroke(
                                            badge_rect,
                                            Rounding::same(6.0),
                                            Stroke::new(1.0_f32, p.border),
                                        );
                                        ui.painter().text(
                                            egui::pos2(
                                                badge_rect.center().x,
                                                badge_rect.center().y - 7.0,
                                            ),
                                            egui::Align2::CENTER_CENTER,
                                            file_ic,
                                            font_icon(17.0),
                                            p.primary,
                                        );
                                        ui.painter().text(
                                            egui::pos2(
                                                badge_rect.center().x,
                                                badge_rect.center().y + 10.0,
                                            ),
                                            egui::Align2::CENTER_CENTER,
                                            ext_lbl,
                                            egui::FontId::proportional(10.0),
                                            p.text_muted,
                                        );

                                        ui.vertical(|ui| {
                                            ui.set_width(info_w);
                                            ui.set_max_width(info_w);
                                            ui.horizontal_wrapped(|ui| {
                                                ui.add(
                                                    egui::Label::new(
                                                        RichText::new(&display_name)
                                                            .size(m.font_md)
                                                            .color(p.text_strong)
                                                            .strong(),
                                                    )
                                                    .wrap(),
                                                );
                                                if let Some(s) = subj {
                                                    let c = parse_hex_color(&s.color, p.secondary);
                                                    ui.add(Badge::new(&s.name).color(c));
                                                }
                                            });
                                            if !file.note.trim().is_empty() {
                                                ui.label(
                                                    RichText::new(format!("Ghi chú: {}", file.note.trim()))
                                                        .size(m.font_sm)
                                                        .color(p.text),
                                                );
                                            }
                                            ui.add(
                                                egui::Label::new(
                                                    RichText::new(format_timestamp_vi(
                                                        file.created_at,
                                                    ))
                                                    .size(m.font_xs)
                                                    .color(p.text_muted),
                                                )
                                                .truncate(),
                                            );
                                        });

                                        if !narrow {
                                            ui.with_layout(
                                                egui::Layout::right_to_left(egui::Align::Center),
                                                |ui| {
                                                    ui.spacing_mut().item_spacing.x = 6.0;
                                                    if ui
                                                        .add(
                                                            ActionButton::ghost("")
                                                                .icon(icons::TRASH)
                                                                .size(ButtonSize::Small),
                                                        )
                                                        .on_hover_text("Gỡ khỏi Ôn thi (giữ nguyên tệp gốc)")
                                                        .clicked()
                                                    {
                                                        pending = Some(ExamFileAction::RemoveLink(
                                                            file.id.clone(),
                                                        ));
                                                    }
                                                    if ui
                                                        .add(
                                                            ActionButton::ghost("")
                                                                .icon(icons::EDIT)
                                                                .size(ButtonSize::Small),
                                                        )
                                                        .on_hover_text("Ghi chú cho tài liệu")
                                                        .clicked()
                                                    {
                                                        pending = Some(ExamFileAction::EditNote(
                                                            file.id.clone(),
                                                        ));
                                                    }
                                                    if ui
                                                        .add(
                                                            ActionButton::secondary("Mở tài liệu")
                                                                .icon(icons::EXTERNAL_LINK)
                                                                .size(ButtonSize::Small),
                                                        )
                                                        .clicked()
                                                    {
                                                        pending = Some(ExamFileAction::Open(
                                                            file.relative_path.clone(),
                                                        ));
                                                    }
                                                },
                                            );
                                        }
                                    });

                                    if narrow {
                                        ui.space_xs();
                                        ui.horizontal_wrapped(|ui| {
                                            ui.spacing_mut().item_spacing.x = 6.0;
                                            if ui
                                                .add(
                                                    ActionButton::secondary("Mở tài liệu")
                                                        .icon(icons::EXTERNAL_LINK)
                                                        .size(ButtonSize::Small),
                                                )
                                                .clicked()
                                            {
                                                pending = Some(ExamFileAction::Open(
                                                    file.relative_path.clone(),
                                                ));
                                            }
                                            if ui
                                                .add(
                                                    ActionButton::ghost("Ghi chú")
                                                        .icon(icons::EDIT)
                                                        .size(ButtonSize::Small),
                                                )
                                                .clicked()
                                            {
                                                pending =
                                                    Some(ExamFileAction::EditNote(file.id.clone()));
                                            }
                                            if ui
                                                .add(
                                                    ActionButton::ghost("Gỡ")
                                                        .icon(icons::TRASH)
                                                        .size(ButtonSize::Small),
                                                )
                                                .clicked()
                                            {
                                                pending = Some(ExamFileAction::RemoveLink(
                                                    file.id.clone(),
                                                ));
                                            }
                                        });
                                    }
                                });
                            ui.space_xs();
                        }

                        if let Some(act) = pending {
                            match act {
                                ExamFileAction::Open(path_str) => {
                                    match state.workspace.resolve_stored_path(&path_str) {
                                        Ok(full) => {
                                            if let Err(msg) = open_local_file_checked(&full) {
                                                state.toasts.error(
                                                    "Không mở được tài liệu",
                                                    Some(msg),
                                                );
                                            } else {
                                                state.record_recent_file(&path_str);
                                            }
                                        }
                                        Err(err) => {
                                            state.toasts.error(
                                                "Đường dẫn không hợp lệ",
                                                Some(err.to_string()),
                                            );
                                        }
                                    }
                                }
                                ExamFileAction::EditNote(fid) => {
                                    if let Some(f) =
                                        state.workspace.files.iter().find(|f| f.id == fid)
                                    {
                                        state.study.exam_prep.editing_note_file_id =
                                            Some(f.id.clone());
                                        state.study.exam_prep.note_draft = f.note.clone();
                                    }
                                }
                                ExamFileAction::RemoveLink(fid) => {
                                    match state.workspace.move_file_to_trash(&fid) {
                                        Ok(_) => {
                                            state.toasts.info(
                                                "Đã gỡ khỏi Ôn thi (tệp gốc trên máy vẫn giữ nguyên)",
                                            );
                                        }
                                        Err(err) => {
                                            state.toasts.error(
                                                "Không gỡ được liên kết",
                                                Some(err.to_string()),
                                            );
                                        }
                                    }
                                }
                            }
                        }
                    }

                    ui.space_lg();
                });
            });
        });

    render_exam_note_modal(ui.ctx(), state);
}

fn handle_exam_dropped_files(ctx: &egui::Context, state: &mut AppState) {
    let dropped = ctx.input(|i| i.raw.dropped_files.clone());
    if dropped.is_empty() {
        return;
    }
    let paths: Vec<PathBuf> = dropped.into_iter().filter_map(|df| df.path).collect();
    if paths.is_empty() {
        state.study.exam_prep.attach_error =
            Some("Không đọc được đường dẫn từ tệp đã thả.".to_string());
        return;
    }
    attach_exam_files(state, &paths);
}

fn attach_exam_files(state: &mut AppState, paths: &[PathBuf]) {
    let subject_id = state.selected_subject_id.clone();
    let mut added = 0usize;
    let mut errors: Vec<String> = Vec::new();

    for path in paths {
        match state.workspace.import_file_with_tags(
            path,
            subject_id.as_deref(),
            "03_De_thi",
            vec!["on-thi".to_string()],
        ) {
            Ok(_) => added += 1,
            Err(err) => errors.push(format!("{}: {err}", path.display())),
        }
    }

    if errors.is_empty() {
        state.study.exam_prep.attach_error = None;
    } else {
        state.study.exam_prep.attach_error = Some(errors.join("\n"));
    }

    if added > 0 {
        state
            .toasts
            .success(format!("Đã thêm {added} tài liệu ôn thi."));
    }
}

fn render_exam_note_modal(ctx: &egui::Context, state: &mut AppState) {
    let Some(fid) = state.study.exam_prep.editing_note_file_id.clone() else {
        return;
    };

    let mut open = true;
    let mut save_clicked = false;

    Modal::new("edit_exam_file_note_modal", &mut open)
        .heading("Ghi chú tài liệu ôn thi")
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
                TextEdit::multiline(&mut state.study.exam_prep.note_draft)
                    .desired_rows(3)
                    .desired_width(f32::INFINITY)
                    .hint_text("VD: Ôn kỹ câu 2–4, trọng tâm chương 5..."),
            );
        });

    if !open {
        state.study.exam_prep.editing_note_file_id = None;
        return;
    }

    if save_clicked {
        if let Some(f) = state.workspace.files.iter_mut().find(|f| f.id == fid) {
            f.note = state.study.exam_prep.note_draft.trim().to_string();
            f.updated_at = now_ms();
        }
        state.workspace.revisions.files = state.workspace.revisions.files.wrapping_add(1);
        let _ = state.workspace.save_files();
        state.study.exam_prep.editing_note_file_id = None;
        state.toasts.success("Đã cập nhật ghi chú tài liệu");
    }
}
