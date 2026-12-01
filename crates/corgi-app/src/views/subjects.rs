//! Subjects view: clean 2-column card grid + modal creation/editing.

use corgi_core::now_ms;
use corgi_ui::{
    blend_opaque, ensure_contrast, icons, with_alpha, ActionButton, ButtonSize, Card, Modal,
    Palette, Tag, UiExt, UiMetrics,
};
use egui::{Color32, RichText, Rounding, ScrollArea, Sense, Stroke, TextEdit, Ui, Vec2};

use crate::state::{AppState, AppTab};
use crate::stickers::{show_sticker, StickerKind};
use crate::views::study_state::{
    parse_hex_color, subject_icon_glyph, NotesSubTab, SUBJECT_COLOR_PRESETS, SUBJECT_ICON_PRESETS,
};

enum SubjectAction {
    StartEdit(String),
    AskDelete(String),
    JumpFiles(String),
    JumpNotes(String),
    JumpExamPrep(String),
}

pub fn show(ui: &mut Ui, state: &mut AppState) {
    let p = Palette::of(ui.ctx());
    let m = UiMetrics::of(ui.ctx());

    // Header: Title + Search + "+ Thêm môn" (L09: concise placeholder & aligned height)
    ui.horizontal_wrapped(|ui| {
        ui.section_title("Môn học");
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            if ui
                .add(
                    ActionButton::primary("Thêm môn")
                        .icon(icons::PLUS)
                        .size(ButtonSize::Medium),
                )
                .clicked()
            {
                state.study.subjects.create_modal_open = true;
            }
            ui.add(
                m.singleline_input(&mut state.study.subjects.search_query, "Tìm môn...")
                    .desired_width((190.0 * m.font_scale).min(ui.available_width().max(130.0))),
            );
        });
    });

    ui.space_sm();

    // Semester filter tags (only shown if semesters exist)
    let mut distinct_semesters: Vec<String> = state
        .workspace
        .subjects
        .iter()
        .filter_map(|s| s.semester.as_ref())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect();
    distinct_semesters.sort();
    distinct_semesters.dedup();

    if !distinct_semesters.is_empty() {
        ui.horizontal_wrapped(|ui| {
            let all_sel = state.study.subjects.semester_filter.is_none();
            if Tag::new("Tất cả")
                .selected(all_sel)
                .show(ui)
                .response
                .clicked()
            {
                state.study.subjects.semester_filter = None;
            }
            for sem in &distinct_semesters {
                let sel = state.study.subjects.semester_filter.as_deref() == Some(sem.as_str());
                if Tag::new(sem)
                    .selected(sel)
                    .color(p.primary)
                    .show(ui)
                    .response
                    .clicked()
                {
                    state.study.subjects.semester_filter = if sel {
                        None
                    } else {
                        Some(sem.clone())
                    };
                }
            }
        });
        ui.space_sm();
    }

    // Filtered subjects
    let query = state.study.subjects.search_query.trim().to_lowercase();
    let sem_filter = state.study.subjects.semester_filter.as_deref();

    let filtered_indices: Vec<usize> = state
        .workspace
        .subjects
        .iter()
        .enumerate()
        .filter(|(_, s)| match sem_filter {
            Some(sf) => s.semester.as_deref().map(str::trim) == Some(sf),
            None => true,
        })
        .filter(|(_, s)| {
            query.is_empty()
                || s.name.to_lowercase().contains(&query)
                || s.semester
                    .as_deref()
                    .is_some_and(|sem| sem.to_lowercase().contains(&query))
        })
        .map(|(i, _)| i)
        .collect();

    if filtered_indices.is_empty() {
        Card::new().show(ui, |ui| {
            ui.horizontal(|ui| {
                show_sticker(ui, StickerKind::Avatar, 52.0);
                ui.add_space(10.0);
                ui.vertical(|ui| {
                    ui.strong_label("Chưa có môn học nào");
                    ui.muted_label("Thêm môn để gom tài liệu, ghi chú và thẻ ôn tập vào một chỗ.");
                });
            });
            ui.space_md();
            if ui
                .add(
                    ActionButton::primary("Thêm môn đầu tiên")
                        .icon(icons::PLUS)
                        .size(ButtonSize::Medium),
                )
                .clicked()
            {
                state.study.subjects.create_modal_open = true;
            }
        });
    } else {
        let mut pending_action: Option<SubjectAction> = None;

        ScrollArea::vertical()
            .id_salt("subjects_cards_scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                let use_two_cols = ui.available_width() >= 680.0;
                if use_two_cols {
                    for pair in filtered_indices.chunks(2) {
                        ui.scope(|ui| {
                            ui.spacing_mut().item_spacing.x = m.space_md;
                            ui.columns(2, |cols| {
                                render_subject_card(
                                    &mut cols[0],
                                    state,
                                    pair[0],
                                    &p,
                                    &m,
                                    &mut pending_action,
                                );
                                if let Some(&idx2) = pair.get(1) {
                                    render_subject_card(
                                        &mut cols[1],
                                        state,
                                        idx2,
                                        &p,
                                        &m,
                                        &mut pending_action,
                                    );
                                }
                            });
                        });
                        ui.space_sm();
                    }
                } else {
                    for &idx in &filtered_indices {
                        render_subject_card(ui, state, idx, &p, &m, &mut pending_action);
                        ui.space_sm();
                    }
                }
            });

        if let Some(action) = pending_action {
            handle_subject_action(state, action);
        }
    }

    render_create_subject_modal(ui.ctx(), state, &p);
    render_edit_subject_modal(ui.ctx(), state, &p);
    render_delete_subject_modal(ui.ctx(), state);
}

fn render_subject_card(
    ui: &mut Ui,
    state: &AppState,
    idx: usize,
    p: &Palette,
    m: &UiMetrics,
    pending_action: &mut Option<SubjectAction>,
) {
    let subj = &state.workspace.subjects[idx];
    let subj_color = parse_hex_color(&subj.color, p.primary);
    let icon_glyph = subject_icon_glyph(&subj.icon);

    let file_cnt = state
        .workspace
        .files
        .iter()
        .filter(|f| f.subject_id.as_deref() == Some(subj.id.as_str()))
        .count();
    let note_cnt = state
        .workspace
        .notes_index
        .iter()
        .filter(|n| n.subject_id.as_deref() == Some(subj.id.as_str()))
        .count();

    let card = Card::new().craft_frame(with_alpha(subj_color, if p.is_dark { 170 } else { 150 }), None);
    card.show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.set_min_height((128.0 * m.font_scale).round());
            ui.horizontal(|ui| {
                // High-contrast rounded colored icon box
                let box_size = Vec2::splat(38.0);
                let (box_rect, _) = ui.allocate_exact_size(box_size, Sense::hover());
                let box_bg = blend_opaque(p.card, subj_color, if p.is_dark { 0.24 } else { 0.14 });
                let icon_fg = ensure_contrast(subj_color, box_bg, p.text_strong, 4.5);
                ui.painter()
                    .rect_filled(box_rect, Rounding::same(10.0), box_bg);
                ui.painter().rect_stroke(
                    box_rect,
                    Rounding::same(10.0),
                    Stroke::new(1.0_f32, with_alpha(subj_color, if p.is_dark { 110 } else { 75 })),
                );
                ui.painter().text(
                    box_rect.center(),
                    egui::Align2::CENTER_CENTER,
                    icon_glyph,
                    corgi_ui::font_icon(m.font_lg),
                    icon_fg,
                );

                ui.add_space(6.0);

                let card_w = ui.available_width();
                let title_w = (card_w - 84.0).max(80.0);
                ui.vertical(|ui| {
                    ui.set_width(title_w);
                    ui.set_max_width(title_w);
                    ui.add(
                        egui::Label::new(
                            RichText::new(&subj.name)
                                .size(m.font_ct)
                                .color(p.text_strong)
                                .strong(),
                        )
                        .truncate(),
                    );
                    let sem_text = subj
                        .semester
                        .as_deref()
                        .map(str::trim)
                        .filter(|s| !s.is_empty());
                    if let Some(sem) = sem_text {
                        ui.add(
                            egui::Label::new(
                                RichText::new(sem)
                                    .size(m.font_xs)
                                    .color(p.text_muted),
                            )
                            .truncate(),
                        );
                    } else {
                        ui.add(
                            egui::Label::new(
                                RichText::new("Chưa gắn học kỳ")
                                    .size(m.font_xs)
                                    .color(p.text_faint),
                            )
                            .truncate(),
                        );
                    }
                });

                ui.with_layout(egui::Layout::right_to_left(egui::Align::TOP), |ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    if ui
                        .add(
                            ActionButton::ghost("")
                                .icon(icons::TRASH)
                                .size(ButtonSize::Small),
                        )
                        .on_hover_text("Xóa môn")
                        .clicked()
                    {
                        *pending_action = Some(SubjectAction::AskDelete(subj.id.clone()));
                    }
                    if ui
                        .add(
                            ActionButton::ghost("")
                                .icon(icons::EDIT)
                                .size(ButtonSize::Small),
                        )
                        .on_hover_text("Sửa môn")
                        .clicked()
                    {
                        *pending_action = Some(SubjectAction::StartEdit(subj.id.clone()));
                    }
                });
            });

            ui.space_sm();
            ui.label(
                RichText::new(format!("{file_cnt} tài liệu · {note_cnt} ghi chú"))
                    .size(m.font_sm)
                    .color(p.text_muted),
            );

            ui.space_sm();
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                if ui
                    .add(
                        ActionButton::secondary("Tài liệu")
                            .icon(icons::FOLDER_OPEN)
                            .size(ButtonSize::Small),
                    )
                    .clicked()
                {
                    *pending_action = Some(SubjectAction::JumpFiles(subj.id.clone()));
                }
                if ui
                    .add(
                        ActionButton::secondary("Ghi chú")
                            .icon(icons::FILE_TEXT)
                            .size(ButtonSize::Small),
                    )
                    .clicked()
                {
                    *pending_action = Some(SubjectAction::JumpNotes(subj.id.clone()));
                }
                if ui
                    .add(
                        ActionButton::secondary("Ôn thi")
                            .icon(icons::FILE_TEXT)
                            .size(ButtonSize::Small),
                    )
                    .clicked()
                {
                    *pending_action = Some(SubjectAction::JumpExamPrep(subj.id.clone()));
                }
            });
        });
}

fn handle_subject_action(state: &mut AppState, action: SubjectAction) {
    match action {
        SubjectAction::StartEdit(id) => {
            if let Some(subj) = state.workspace.subjects.iter().find(|s| s.id == id) {
                state.study.subjects.editing_id = Some(subj.id.clone());
                state.study.subjects.edit_name = subj.name.clone();
                state.study.subjects.edit_semester = subj.semester.clone().unwrap_or_default();
                state.study.subjects.edit_color = subj.color.clone();
                state.study.subjects.edit_icon = subj.icon.clone();
            }
        }
        SubjectAction::AskDelete(id) => {
            state.study.subjects.delete_confirm_id = Some(id);
        }
        SubjectAction::JumpFiles(id) => {
            state.selected_subject_id = Some(id);
            state.active_tab = AppTab::Files;
        }
        SubjectAction::JumpNotes(id) => {
            if !state.flush_dirty_note() {
                return;
            }
            state.selected_subject_id = Some(id);
            state.study.notes.tab = NotesSubTab::SubjectNotes;
            state.study.notes.unload_buffer();
            state.active_tab = AppTab::DailyNotes;
        }
        SubjectAction::JumpExamPrep(id) => {
            state.selected_subject_id = Some(id);
            state.active_tab = AppTab::ExamPrep;
        }
    }
}

fn render_color_swatches(ui: &mut Ui, current_hex: &mut String, active_border: Color32) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        for (name, hex) in SUBJECT_COLOR_PRESETS {
            let color = parse_hex_color(hex, Color32::GRAY);
            let is_sel = current_hex.eq_ignore_ascii_case(hex);
            let size = Vec2::splat(if is_sel { 24.0 } else { 20.0 });
            let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
            if ui.is_rect_visible(rect) {
                ui.painter()
                    .circle_filled(rect.center(), size.x * 0.44, color);
                if is_sel {
                    ui.painter().circle_stroke(
                        rect.center(),
                        size.x * 0.48,
                        Stroke::new(2.0_f32, active_border),
                    );
                }
            }
            if resp.on_hover_text(*name).clicked() {
                *current_hex = (*hex).to_string();
            }
        }
    });
}

fn render_create_subject_modal(ctx: &egui::Context, state: &mut AppState, p: &Palette) {
    if !state.study.subjects.create_modal_open {
        return;
    }

    let mut open = true;
    let mut create_clicked = false;

    Modal::new("create_subject_modal", &mut open)
        .heading("Thêm môn học")
        .subtitle("Tạo thư mục lưu tài liệu và ghi chú cho môn mới")
        .max_width(460.0)
        .footer(|ui| {
            if ui
                .add(ActionButton::primary("Tạo môn").icon(icons::PLUS))
                .clicked()
            {
                create_clicked = true;
            }
        })
        .show(ctx, |ui| {
            ui.strong_label("Tên môn học *");
            ui.add(
                TextEdit::singleline(&mut state.study.subjects.new_name)
                    .hint_text("VD: Giải tích 2, Hệ điều hành...")
                    .desired_width(f32::INFINITY),
            );

            ui.space_sm();
            ui.strong_label("Học kỳ (không bắt buộc)");
            ui.add(
                TextEdit::singleline(&mut state.study.subjects.new_semester)
                    .hint_text("VD: Học kỳ 1")
                    .desired_width(f32::INFINITY),
            );

            ui.space_sm();
            ui.strong_label("Biểu tượng");
            ui.horizontal_wrapped(|ui| {
                for (key, label) in SUBJECT_ICON_PRESETS {
                    let sel = state.study.subjects.new_icon == *key;
                    if ui
                        .add(
                            ActionButton::secondary(*label)
                                .icon(subject_icon_glyph(key))
                                .size(ButtonSize::Small)
                                .active(sel),
                        )
                        .clicked()
                    {
                        state.study.subjects.new_icon = (*key).to_string();
                    }
                }
            });

            ui.space_sm();
            ui.strong_label("Màu sắc");
            render_color_swatches(ui, &mut state.study.subjects.new_color, p.text_strong);
        });

    if !open {
        state.study.subjects.create_modal_open = false;
        return;
    }

    if create_clicked {
        let name = state.study.subjects.new_name.trim().to_string();
        if name.is_empty() {
            state.toasts.warning("Nhập tên môn học trước đã.");
            return;
        }
        let sem = {
            let s = state.study.subjects.new_semester.trim();
            if s.is_empty() {
                None
            } else {
                Some(s.to_string())
            }
        };
        let color = state.study.subjects.new_color.clone();
        let chosen_icon = state.study.subjects.new_icon.clone();
        match state.workspace.create_subject(name, color, sem) {
            Ok(created) => {
                if chosen_icon != "folder" {
                    if let Some(s) = state
                        .workspace
                        .subjects
                        .iter_mut()
                        .find(|s| s.id == created.id)
                    {
                        s.icon = chosen_icon;
                        let _ = state.workspace.save_subjects();
                    }
                }
                state.study.subjects.new_name.clear();
                state.study.subjects.new_semester.clear();
                state.study.subjects.create_modal_open = false;
                state.selected_subject_id = Some(created.id);
                state.toasts.success(format!("Đã thêm môn \"{}\"", created.name));
            }
            Err(err) => {
                state.toasts.error("Không tạo được môn học", Some(err.to_string()));
            }
        }
    }
}

fn render_edit_subject_modal(ctx: &egui::Context, state: &mut AppState, p: &Palette) {
    let Some(edit_id) = state.study.subjects.editing_id.clone() else {
        return;
    };

    let mut open = true;
    let mut save_clicked = false;

    Modal::new("edit_subject_modal", &mut open)
        .heading("Sửa môn học")
        .max_width(460.0)
        .footer(|ui| {
            if ui
                .add(ActionButton::primary("Lưu lại").icon(icons::SAVE))
                .clicked()
            {
                save_clicked = true;
            }
        })
        .show(ctx, |ui| {
            ui.strong_label("Tên môn học");
            ui.add(
                TextEdit::singleline(&mut state.study.subjects.edit_name)
                    .desired_width(f32::INFINITY),
            );

            ui.space_sm();
            ui.strong_label("Học kỳ");
            ui.add(
                TextEdit::singleline(&mut state.study.subjects.edit_semester)
                    .hint_text("VD: Học kỳ 2")
                    .desired_width(f32::INFINITY),
            );

            ui.space_sm();
            ui.strong_label("Biểu tượng");
            ui.horizontal_wrapped(|ui| {
                for (key, label) in SUBJECT_ICON_PRESETS {
                    let sel = state.study.subjects.edit_icon == *key;
                    if ui
                        .add(
                            ActionButton::secondary(*label)
                                .icon(subject_icon_glyph(key))
                                .size(ButtonSize::Small)
                                .active(sel),
                        )
                        .clicked()
                    {
                        state.study.subjects.edit_icon = (*key).to_string();
                    }
                }
            });

            ui.space_sm();
            ui.strong_label("Màu sắc");
            render_color_swatches(ui, &mut state.study.subjects.edit_color, p.text_strong);
        });

    if !open {
        state.study.subjects.editing_id = None;
        return;
    }

    if save_clicked {
        let new_name = state.study.subjects.edit_name.trim().to_string();
        if new_name.is_empty() {
            state.toasts.warning("Tên môn học không được trống.");
            return;
        }
        if let Some(subj) = state
            .workspace
            .subjects
            .iter_mut()
            .find(|s| s.id == edit_id)
        {
            subj.name = new_name;
            let sem = state.study.subjects.edit_semester.trim();
            subj.semester = if sem.is_empty() {
                None
            } else {
                Some(sem.to_string())
            };
            subj.color = state.study.subjects.edit_color.clone();
            subj.icon = state.study.subjects.edit_icon.clone();
            subj.updated_at = now_ms();
        }
        state.workspace.revisions.subjects = state.workspace.revisions.subjects.wrapping_add(1);
        match state.workspace.save_subjects() {
            Ok(()) => {
                state.study.subjects.editing_id = None;
                state.toasts.success("Đã cập nhật môn học");
            }
            Err(err) => {
                state.toasts.error("Không lưu được thay đổi", Some(err.to_string()));
            }
        }
    }
}

fn render_delete_subject_modal(ctx: &egui::Context, state: &mut AppState) {
    let Some(del_id) = state.study.subjects.delete_confirm_id.clone() else {
        return;
    };

    let subj_name = state
        .workspace
        .subjects
        .iter()
        .find(|s| s.id == del_id)
        .map(|s| s.name.clone())
        .unwrap_or_else(|| "môn học này".to_string());

    let mut open = true;
    let mut confirmed = false;

    Modal::new("delete_subject_modal", &mut open)
        .heading("Xóa môn học?")
        .subtitle("File tài liệu trên máy vẫn được giữ nguyên.")
        .footer(|ui| {
            if ui
                .add(ActionButton::danger("Xóa môn").icon(icons::TRASH))
                .clicked()
            {
                confirmed = true;
            }
        })
        .show(ctx, |ui| {
            ui.label(format!("Xóa \"{subj_name}\" khỏi danh sách môn học?"));
        });

    if !open {
        state.study.subjects.delete_confirm_id = None;
        return;
    }

    if confirmed {
        state.workspace.subjects.retain(|s| s.id != del_id);
        if state.selected_subject_id.as_deref() == Some(del_id.as_str()) {
            state.selected_subject_id = None;
        }
        if state.eisenhower.filter_subject_id.as_deref() == Some(del_id.as_str()) {
            state.eisenhower.filter_subject_id = None;
        }
        if state.quick_add.subject_id.as_deref() == Some(del_id.as_str()) {
            state.quick_add.subject_id = None;
        }
        if state.eisenhower.edit_subject_id.as_deref() == Some(del_id.as_str()) {
            state.eisenhower.edit_subject_id = None;
        }
        state.workspace.revisions.subjects = state.workspace.revisions.subjects.wrapping_add(1);
        match state.workspace.save_subjects() {
            Ok(()) => {
                state.toasts.info(format!("Đã xóa môn \"{subj_name}\""));
            }
            Err(err) => {
                state.toasts.error("Không xóa được môn", Some(err.to_string()));
            }
        }
        state.study.subjects.delete_confirm_id = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use corgi_ui::{contrast_ratio, ThemeMode};

    #[test]
    fn subject_icon_contrast_meets_wcag_aa_for_all_presets_light_and_dark() {
        for mode in [ThemeMode::Light, ThemeMode::Dark] {
            let resolved = mode.resolve();
            let p = Palette::for_resolved_scheme(resolved, corgi_ui::ColorScheme::default());
            for (name, hex) in SUBJECT_COLOR_PRESETS {
                let subj_color = parse_hex_color(hex, p.primary);
                let box_bg = blend_opaque(p.card, subj_color, if p.is_dark { 0.24 } else { 0.14 });
                let icon_fg = ensure_contrast(subj_color, box_bg, p.text_strong, 4.5);
                let ratio = contrast_ratio(icon_fg, box_bg);
                assert!(
                    ratio >= 4.5,
                    "Preset {name} ({hex}) on {:?} contrast {ratio:.2} < 4.5",
                    mode
                );
            }
        }
    }
}
