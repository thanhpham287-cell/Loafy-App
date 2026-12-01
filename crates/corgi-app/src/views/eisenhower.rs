use std::path::{Path, PathBuf};

use chrono::Local;
use corgi_core::{
    detect_q2_promotion_suggestions, move_task_to_quadrant_number, normalize_nfc, now_ms,
    promote_tasks_to_q1, EisenhowerQuadrant, DEFAULT_URGENCY_THRESHOLD_MS,
};
use corgi_ui::{
    font_icon, font_semibold, icons, with_alpha, ActionButton, Badge, BadgeTone, ButtonSize,
    CraftCardTone, MiniCalendar, Modal, Palette, QuadrantBadge, UiExt, UiMetrics,
};
use egui::{
    Area, Color32, CursorIcon, Frame, Id, Key, Margin, Order, RichText, Rounding, ScrollArea,
    Sense, Stroke, Ui, Vec2,
};

use crate::state::AppState;
use crate::stickers::file_type_badge_info;
use crate::views::school_portal::validate_and_normalize_url;
use crate::views::study_state::{
    open_local_file_checked, open_path_in_os, reveal_path_in_file_manager, PendingFilePicker,
};

enum TaskAction {
    ToggleComplete(usize),
    StartPomodoro(String),
    Select(String),
    ViewInfo(String),
    Edit(usize),
    Delete(String),
    MoveToQuadrant(String, EisenhowerQuadrant),
    QuickAddInQuadrant(EisenhowerQuadrant),
}

pub fn show(ui: &mut Ui, state: &mut AppState) {
    let p = Palette::of(ui.ctx());
    let m = UiMetrics::of(ui.ctx());

    // Ensure revision-cached index buckets are up to date (zero per-frame Task cloning).
    state.ensure_eisenhower_cache();

    // Keyboard shortcuts 1..4 for selected task when no text widget or modal is open.
    if !ui.ctx().wants_keyboard_input()
        && !state.quick_add.open
        && state.eisenhower.editing_task_id.is_none()
    {
        if let Some(selected_id) = state.eisenhower.selected_task_id.clone() {
            let target_num = ui.ctx().input(|i| {
                if i.key_pressed(Key::Num1) {
                    Some(1u8)
                } else if i.key_pressed(Key::Num2) {
                    Some(2u8)
                } else if i.key_pressed(Key::Num3) {
                    Some(3u8)
                } else if i.key_pressed(Key::Num4) {
                    Some(4u8)
                } else {
                    None
                }
            });

            if let Some(num) = target_num {
                if let Some(task) = state.workspace.tasks.iter_mut().find(|t| t.id == selected_id) {
                    if task.eisenhower_quadrant.as_number() != num
                        && move_task_to_quadrant_number(task, num, now_ms())
                    {
                        let title = task.title.clone();
                        state.workspace.revisions.tasks =
                            state.workspace.revisions.tasks.wrapping_add(1);
                        let _ = state.workspace.save_tasks();
                        state.toasts.info(format!("Đã chuyển \"{title}\" sang Q{num}"));
                        state.ensure_eisenhower_cache();
                    }
                }
            }
        }
    }

    // Header Toolbar: aligned controls without overlap at 1080x600 / 140% (L04, L09)
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = Vec2::new(8.0, 6.0);

        let search_w = (190.0 * m.font_scale).min(ui.available_width().max(130.0));
        ui.add(
            m.singleline_input(&mut state.eisenhower.search_query, "Tìm việc...")
                .desired_width(search_w),
        );

        // Subject filter
        let current_subj_label = state
            .eisenhower
            .filter_subject_id
            .as_deref()
            .and_then(|sid| state.workspace.subjects.iter().find(|s| s.id == sid))
            .map(|s| s.name.as_str())
            .unwrap_or("Tất cả môn học");

        egui::ComboBox::from_id_salt("eisenhower_subject_filter")
            .selected_text(current_subj_label)
            .width((155.0 * m.font_scale).min(210.0))
            .height(m.control_height)
            .show_ui(ui, |ui| {
                ui.selectable_value(
                    &mut state.eisenhower.filter_subject_id,
                    None,
                    "Tất cả môn học",
                );
                for subj in &state.workspace.subjects {
                    ui.selectable_value(
                        &mut state.eisenhower.filter_subject_id,
                        Some(subj.id.clone()),
                        &subj.name,
                    );
                }
            });

        ui.checkbox(&mut state.eisenhower.show_completed, "Hiện đã xong");

        let collapse_label = if state.eisenhower.collapse_q3_q4 {
            "Hiện Q3/Q4"
        } else {
            "Thu gọn Q3/Q4"
        };
        let collapse_icon = if state.eisenhower.collapse_q3_q4 {
            icons::CHEVRON_DOWN
        } else {
            icons::CHEVRON_RIGHT
        };
        if ui
            .add(
                ActionButton::secondary(collapse_label)
                    .icon(collapse_icon)
                    .size(ButtonSize::Small),
            )
            .on_hover_text("Ẩn/hiện Q3 & Q4 để đỡ rối mắt")
            .clicked()
        {
            state.eisenhower.collapse_q3_q4 = !state.eisenhower.collapse_q3_q4;
        }

        if ui
            .add(
                ActionButton::primary("Thêm việc")
                    .icon(icons::PLUS)
                    .size(ButtonSize::Small),
            )
            .clicked()
        {
            state.quick_add.open = true;
            state.quick_add.focus_requested = true;
        }

        if state.eisenhower.selected_task_id.is_some() {
            ui.label(
                RichText::new("Phím 1–4 để chuyển ô")
                    .size(m.font_xs)
                    .color(p.text_muted),
            );
        }
    });

    // Re-sync cache immediately if search/filter changed in toolbar
    state.ensure_eisenhower_cache();

    ui.add_space(5.0);

    // Auto-Urgency Banner for Q2 tasks approaching deadline
    let suggestions = detect_q2_promotion_suggestions(
        &state.workspace.tasks,
        now_ms(),
        DEFAULT_URGENCY_THRESHOLD_MS,
    );
    if !suggestions.is_empty()
        && state.eisenhower.urgency_banner_dismissed_rev != state.workspace.revisions.tasks
    {
        let mut promote_all = false;
        let mut dismiss = false;

        Frame::none()
            .fill(with_alpha(p.warning, if p.is_dark { 36 } else { 28 }))
            .stroke(Stroke::new(1.0_f32, with_alpha(p.warning, 160)))
            .rounding(Rounding::same(m.radius_md))
            .inner_margin(Margin::symmetric(12.0, 8.0))
            .show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.label(
                        RichText::new(format!(
                            "{} Có {} công việc Q2 sắp đến hạn hoặc quá hạn:",
                            icons::WARNING,
                            suggestions.len()
                        ))
                        .size(m.font_sm)
                        .color(p.text_strong)
                        .strong(),
                    );
                    let preview_titles: Vec<&str> = suggestions
                        .iter()
                        .take(2)
                        .map(|s| s.title.as_str())
                        .collect();
                    let extra = if suggestions.len() > 2 {
                        format!(" (+{})", suggestions.len() - 2)
                    } else {
                        String::new()
                    };
                    ui.label(
                        RichText::new(format!("{}{}", preview_titles.join(", "), extra))
                            .size(m.font_sm)
                            .color(p.text_muted),
                    );

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui
                            .add(
                                ActionButton::ghost("")
                                    .icon(icons::CLOSE)
                                    .size(ButtonSize::Small),
                            )
                            .on_hover_text("Ẩn thông báo")
                            .clicked()
                        {
                            dismiss = true;
                        }
                        let promo_btn = egui::Button::new(
                            RichText::new("Đẩy lên Q1 ngay")
                                .size(m.font_sm)
                                .color(p.on_primary)
                                .strong(),
                        )
                        .fill(p.warning)
                        .stroke(Stroke::NONE)
                        .rounding(Rounding::same(m.radius_sm));
                        if ui.add(promo_btn).clicked() {
                            promote_all = true;
                        }
                    });
                });
            });

        if promote_all {
            let ids: Vec<String> = suggestions.iter().map(|s| s.task_id.clone()).collect();
            let count = promote_tasks_to_q1(&mut state.workspace.tasks, &ids, now_ms());
            if count > 0 {
                state.workspace.revisions.tasks =
                    state.workspace.revisions.tasks.wrapping_add(1);
                let _ = state.workspace.save_tasks();
                state
                    .toasts
                    .success(format!("Đã đẩy {count} công việc lên Q1 (Làm ngay)."));
                state.ensure_eisenhower_cache();
            }
        } else if dismiss {
            state.eisenhower.urgency_banner_dismissed_rev = state.workspace.revisions.tasks;
        }

        ui.add_space(4.0);
    }

    // Undo Delete Banner (QA02)
    if let Some(deleted) = state.eisenhower.last_deleted_task.clone() {
        let mut restore = false;
        let mut dismiss_undo = false;
        Frame::none()
            .fill(with_alpha(p.info, if p.is_dark { 34 } else { 22 }))
            .stroke(Stroke::new(1.0_f32, with_alpha(p.info, 160)))
            .rounding(Rounding::same(m.radius_md))
            .inner_margin(Margin::symmetric(12.0, 8.0))
            .show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.label(
                        RichText::new(format!("Đã xóa \"{}\".", deleted.title))
                            .size(m.font_sm)
                            .color(p.text_strong),
                    );
                    if ui
                        .add(ActionButton::primary("Hoàn tác").size(ButtonSize::Small))
                        .clicked()
                    {
                        restore = true;
                    }
                    if ui
                        .add(ActionButton::ghost("Đóng").size(ButtonSize::Small))
                        .clicked()
                    {
                        dismiss_undo = true;
                    }
                });
            });
        if restore {
            state.workspace.tasks.push(deleted);
            state.workspace.revisions.tasks = state.workspace.revisions.tasks.wrapping_add(1);
            let _ = state.workspace.save_tasks();
            state.eisenhower.last_deleted_task = None;
            state.ensure_eisenhower_cache();
            state.toasts.success("Đã khôi phục công việc.");
        } else if dismiss_undo {
            state.eisenhower.last_deleted_task = None;
        }
        ui.add_space(4.0);
    }

    // 2x2 Matrix Layout
    let mut actions: Vec<TaskAction> = Vec::new();
    let mut new_drag_id: Option<String> = None;
    let mut card_rects: Vec<(String, egui::Rect)> = Vec::new();
    let dragged_id = state.eisenhower.dragged_task_id.clone();
    let pointer_released = ui.ctx().input(|i| i.pointer.any_released());
    let os_hovering_files =
        state.eisenhower.editing_task_id.is_none() && ui.ctx().input(|i| !i.raw.hovered_files.is_empty());
    let os_hovered_task_id: Option<String> = if os_hovering_files {
        ui.ctx().pointer_latest_pos().and_then(|pos| {
            state
                .eisenhower
                .task_card_rects
                .iter()
                .rev()
                .find(|(_, r)| r.contains(pos))
                .map(|(id, _)| id.clone())
        })
    } else {
        None
    };

    let avail_h = ui.available_height();
    let avail_w = ui.available_width();
    let wide_grid = avail_w >= 760.0;
    let grid_gap = 10.0;
    let equal_row_h = ((avail_h - grid_gap - 2.0) * 0.5).max(190.0);
    let top_row_h = if !wide_grid {
        240.0
    } else if state.eisenhower.collapse_q3_q4 {
        (avail_h - 48.0).max(240.0)
    } else {
        equal_row_h
    };
    let bottom_row_h = if !wide_grid { 240.0 } else { equal_row_h };

    let render_wide_grid = |ui: &mut Ui,
                            state: &mut AppState,
                            actions: &mut Vec<TaskAction>,
                            new_drag_id: &mut Option<String>,
                            card_rects: &mut Vec<(String, egui::Rect)>| {
        ui.scope(|ui| {
            ui.spacing_mut().item_spacing = Vec2::new(grid_gap, 0.0);

            // Top Row: Q1 | Q2
            ui.columns(2, |cols| {
                render_quadrant(
                    &mut cols[0],
                    state,
                    EisenhowerQuadrant::Q1,
                    "Làm ngay",
                    "Q1 · Khẩn cấp & Quan trọng",
                    top_row_h,
                    dragged_id.as_deref(),
                    pointer_released,
                    os_hovered_task_id.as_deref(),
                    actions,
                    new_drag_id,
                    card_rects,
                );
                render_quadrant(
                    &mut cols[1],
                    state,
                    EisenhowerQuadrant::Q2,
                    "Lên lịch",
                    "Q2 · Quan trọng & Không gấp",
                    top_row_h,
                    dragged_id.as_deref(),
                    pointer_released,
                    os_hovered_task_id.as_deref(),
                    actions,
                    new_drag_id,
                    card_rects,
                );
            });

            ui.add_space(grid_gap);

            // Bottom Row: Q3 | Q4 (collapsible)
            if state.eisenhower.collapse_q3_q4 {
                let q3_count = state.eisenhower.buckets.q3.len();
                let q4_count = state.eisenhower.buckets.q4.len();
                Frame::none()
                    .fill(p.surface)
                    .stroke(Stroke::new(1.0_f32, p.border))
                    .rounding(Rounding::same(m.radius_md))
                    .inner_margin(Margin::symmetric(12.0, 8.0))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.muted_label(format!(
                                "Nhóm phụ đang thu gọn • Nhờ hỗ trợ: {q3_count} việc • Để sau: {q4_count} việc"
                            ));
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    if ui
                                        .add(ActionButton::ghost("Mở rộng").size(ButtonSize::Small))
                                        .clicked()
                                    {
                                        state.eisenhower.collapse_q3_q4 = false;
                                    }
                                },
                            );
                        });
                    });
            } else {
                ui.columns(2, |cols| {
                    render_quadrant(
                        &mut cols[0],
                        state,
                        EisenhowerQuadrant::Q3,
                        "Nhờ hỗ trợ",
                        "Q3 · Khẩn cấp & Không quan trọng",
                        bottom_row_h,
                        dragged_id.as_deref(),
                        pointer_released,
                        os_hovered_task_id.as_deref(),
                        actions,
                        new_drag_id,
                        card_rects,
                    );
                    render_quadrant(
                        &mut cols[1],
                        state,
                        EisenhowerQuadrant::Q4,
                        "Để sau",
                        "Q4 · Không gấp & Không quan trọng",
                        bottom_row_h,
                        dragged_id.as_deref(),
                        pointer_released,
                        os_hovered_task_id.as_deref(),
                        actions,
                        new_drag_id,
                        card_rects,
                    );
                });
            }
        });
    };

    if wide_grid {
        let needs_overflow_scroll =
            !state.eisenhower.collapse_q3_q4 && avail_h < equal_row_h * 2.0 + grid_gap;
        if needs_overflow_scroll {
            ScrollArea::vertical()
                .id_salt("eisenhower_wide_overflow_scroll")
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    render_wide_grid(ui, state, &mut actions, &mut new_drag_id, &mut card_rects);
                });
        } else {
            render_wide_grid(ui, state, &mut actions, &mut new_drag_id, &mut card_rects);
        }
    } else {
        ScrollArea::vertical()
            .id_salt("eisenhower_narrow_stack")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                render_quadrant(
                    ui,
                    state,
                    EisenhowerQuadrant::Q1,
                    "Làm ngay",
                    "Q1 · Khẩn cấp & Quan trọng",
                    top_row_h,
                    dragged_id.as_deref(),
                    pointer_released,
                    os_hovered_task_id.as_deref(),
                    &mut actions,
                    &mut new_drag_id,
                    &mut card_rects,
                );
                ui.space_sm();
                render_quadrant(
                    ui,
                    state,
                    EisenhowerQuadrant::Q2,
                    "Lên lịch",
                    "Q2 · Quan trọng & Không gấp",
                    top_row_h,
                    dragged_id.as_deref(),
                    pointer_released,
                    os_hovered_task_id.as_deref(),
                    &mut actions,
                    &mut new_drag_id,
                    &mut card_rects,
                );
                ui.space_sm();
                if !state.eisenhower.collapse_q3_q4 {
                    render_quadrant(
                        ui,
                        state,
                        EisenhowerQuadrant::Q3,
                        "Nhờ hỗ trợ",
                        "Q3 · Khẩn cấp & Không quan trọng",
                        bottom_row_h,
                        dragged_id.as_deref(),
                        pointer_released,
                        os_hovered_task_id.as_deref(),
                        &mut actions,
                        &mut new_drag_id,
                        &mut card_rects,
                    );
                    ui.space_sm();
                    render_quadrant(
                        ui,
                        state,
                        EisenhowerQuadrant::Q4,
                        "Để sau",
                        "Q4 · Không gấp & Không quan trọng",
                        bottom_row_h,
                        dragged_id.as_deref(),
                        pointer_released,
                        os_hovered_task_id.as_deref(),
                        &mut actions,
                        &mut new_drag_id,
                        &mut card_rects,
                    );
                }
            });
    }

    state.eisenhower.task_card_rects = card_rects;

    // L01: Direct OS Finder drop onto a task card on the Eisenhower board (when modal isn't open).
    let mut board_consumed_drop = false;
    if state.eisenhower.editing_task_id.is_none() {
        let board_dropped: Vec<PathBuf> = ui.ctx().input(|i| {
            i.raw
                .dropped_files
                .iter()
                .filter_map(|df| df.path.clone())
                .collect()
        });
        let had_raw_drop = ui.ctx().input(|i| !i.raw.dropped_files.is_empty());
        if !board_dropped.is_empty() || had_raw_drop {
            board_consumed_drop = true;
            let pointer_pos = ui.ctx().pointer_latest_pos();
            let target_tid = pointer_pos
                .and_then(|pos| {
                    state
                        .eisenhower
                        .task_card_rects
                        .iter()
                        .rev()
                        .find(|(_, r)| r.contains(pos))
                        .map(|(id, _)| id.clone())
                })
                .or_else(|| state.eisenhower.selected_task_id.clone());

            if let Some(tid) = target_tid {
                if let Some(idx) = state.workspace.tasks.iter().position(|t| t.id == tid) {
                    begin_edit_task(state, idx);
                    if !board_dropped.is_empty() {
                        stage_paths_into_edit_draft(state, &tid, &board_dropped);
                    } else {
                        state.eisenhower.edit_attach_error =
                            Some("Không đọc được đường dẫn của tệp vừa thả.".to_string());
                    }
                }
            } else {
                state.toasts.warning(
                    "Hãy thả tệp trực tiếp lên một thẻ công việc hoặc mở việc rồi thả vào vùng Đính kèm tệp.",
                );
            }
        }
    }

    // Floating drag preview ghost while dragging a task card
    if let Some(ref drag_id) = state.eisenhower.dragged_task_id {
        if let Some(pointer_pos) = ui.ctx().pointer_latest_pos() {
            if let Some(task) = state.workspace.tasks.iter().find(|t| &t.id == drag_id) {
                Area::new(Id::new("eisenhower_drag_ghost"))
                    .order(Order::Tooltip)
                    .fixed_pos(pointer_pos + Vec2::new(12.0, 12.0))
                    .interactable(false)
                    .show(ui.ctx(), |ui| {
                        Frame::none()
                            .fill(p.elevated)
                            .stroke(Stroke::new(1.5_f32, p.primary))
                            .rounding(Rounding::same(m.radius_sm))
                            .inner_margin(Margin::symmetric(10.0, 6.0))
                            .show(ui, |ui| {
                                ui.label(
                                    RichText::new(&task.title)
                                        .size(m.font_sm)
                                        .color(p.text_strong)
                                        .strong(),
                                );
                            });
                    });
            }
        }
    }

    if let Some(started_id) = new_drag_id {
        state.eisenhower.dragged_task_id = Some(started_id);
    } else if pointer_released {
        state.eisenhower.dragged_task_id = None;
    }

    // Apply collected actions safely
    for action in actions {
        match action {
            TaskAction::ToggleComplete(idx) => {
                if let Some(task) = state.workspace.tasks.get_mut(idx) {
                    task.set_completed(!task.completed, now_ms());
                    state.workspace.revisions.tasks =
                        state.workspace.revisions.tasks.wrapping_add(1);
                    let _ = state.workspace.save_tasks();
                }
            }
            TaskAction::StartPomodoro(tid) => {
                state.start_pomodoro_for_task(tid);
            }
            TaskAction::Select(tid) => {
                state.eisenhower.selected_task_id = Some(tid);
            }
            TaskAction::ViewInfo(tid) => {
                state.eisenhower.selected_task_id = Some(tid.clone());
                state.viewing_task_id = Some(tid);
            }
            TaskAction::Edit(idx) => {
                begin_edit_task(state, idx);
            }
            TaskAction::Delete(tid) => {
                if let Some(pos) = state.workspace.tasks.iter().position(|t| t.id == tid) {
                    let removed = state.workspace.tasks.remove(pos);
                    state.eisenhower.last_deleted_task = Some(removed);
                }
                if state.eisenhower.selected_task_id.as_deref() == Some(tid.as_str()) {
                    state.eisenhower.selected_task_id = None;
                }
                if state.pomodoro.linked_task_id.as_deref() == Some(tid.as_str()) {
                    state.pomodoro.linked_task_id = None;
                }
                state.workspace.revisions.tasks =
                    state.workspace.revisions.tasks.wrapping_add(1);
                let _ = state.workspace.save_tasks();
                state.toasts.info("Đã xóa công việc (có thể bấm Hoàn tác).");
            }
            TaskAction::MoveToQuadrant(tid, target_q) => {
                if let Some(task) = state.workspace.tasks.iter_mut().find(|t| t.id == tid) {
                    if task.eisenhower_quadrant != target_q {
                        task.set_quadrant(target_q, now_ms());
                        let title = task.title.clone();
                        state.workspace.revisions.tasks =
                            state.workspace.revisions.tasks.wrapping_add(1);
                        let _ = state.workspace.save_tasks();
                        state.toasts.info(format!(
                            "Đã chuyển \"{title}\" sang {}",
                            target_q.short_label()
                        ));
                    }
                }
            }
            TaskAction::QuickAddInQuadrant(q) => {
                state.quick_add.quadrant = q;
                state.quick_add.open = true;
                state.quick_add.focus_requested = true;
            }
        }
    }

    // Task Edit Modal
    show_edit_task_modal(ui.ctx(), state, board_consumed_drop);
}

#[allow(clippy::too_many_arguments)]
fn render_quadrant(
    ui: &mut Ui,
    state: &AppState,
    quadrant: EisenhowerQuadrant,
    title: &str,
    subtitle: &str,
    min_height: f32,
    dragged_id: Option<&str>,
    pointer_released: bool,
    os_hovered_task_id: Option<&str>,
    actions: &mut Vec<TaskAction>,
    new_drag_id: &mut Option<String>,
    card_rects: &mut Vec<(String, egui::Rect)>,
) {
    let p = Palette::of(ui.ctx());
    let m = UiMetrics::of(ui.ctx());
    let q_num = quadrant.as_number();
    let q_color = p.quadrant_color(q_num);
    let craft_tone = match quadrant {
        EisenhowerQuadrant::Q1 => CraftCardTone::Coral,
        EisenhowerQuadrant::Q2 => CraftCardTone::Sage,
        EisenhowerQuadrant::Q3 => CraftCardTone::Butter,
        EisenhowerQuadrant::Q4 => CraftCardTone::Sky,
    };
    let (craft_border, _) = p.craft_card_colors(craft_tone);
    let indices = state.eisenhower.buckets.quadrant(quadrant);
    let active_count = indices
        .iter()
        .filter(|&&idx| !state.workspace.tasks[idx].completed)
        .count();

    let mut is_drop_hovered = false;
    if dragged_id.is_some() {
        if let Some(pos) = ui.ctx().pointer_latest_pos() {
            let approx_rect = egui::Rect::from_min_size(
                ui.cursor().min,
                Vec2::new(ui.available_width(), min_height),
            );
            is_drop_hovered = approx_rect.contains(pos);
        }
    }

    let frame = Frame::none()
        .fill(if is_drop_hovered {
            with_alpha(q_color, if p.is_dark { 32 } else { 22 })
        } else {
            p.card
        })
        .stroke(Stroke::new(
            2.5_f32,
            if is_drop_hovered { q_color } else { craft_border },
        ))
        .rounding(Rounding::same(m.radius_lg))
        .inner_margin(Margin::same(12.0));

    let resp = frame.show(ui, |ui| {
        ui.spacing_mut().item_spacing = Vec2::new(m.space_sm, m.space_sm);
        let inner_h = (min_height - 24.0).max(140.0);
        ui.set_min_height(inner_h);
        ui.set_max_height(inner_h);
        ui.set_width(ui.available_width());

        // Quadrant Header (L04: badge + title + count on line 1, subtitle cleanly below so nothing overlaps/clips)
        ui.horizontal(|ui| {
            ui.add(QuadrantBadge::new(q_num).compact(true));
            ui.label(
                RichText::new(title)
                    .font(font_semibold(m.font_ct))
                    .color(p.text_strong),
            );
            let active_count_str = active_count.to_string();
            ui.add(Badge::new(&active_count_str).tone(BadgeTone::Neutral));

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui
                    .add(
                        ActionButton::ghost("")
                            .icon(icons::PLUS)
                            .size(ButtonSize::Small),
                    )
                    .on_hover_text(format!("Thêm việc vào {}", quadrant.short_label()))
                    .clicked()
                {
                    actions.push(TaskAction::QuickAddInQuadrant(quadrant));
                }
            });
        });
        ui.add(
            egui::Label::new(RichText::new(subtitle).size(m.font_xs).color(p.text_muted))
                .truncate(),
        )
        .on_hover_text(subtitle);

        ui.add_space(6.0);
        ui.separator();
        ui.add_space(6.0);

        // Task list inside quadrant (scrollable, height computed dynamically after header)
        let list_h = ui.available_height().max(60.0);
        ScrollArea::vertical()
            .id_salt(("eisenhower_scroll", q_num))
            .max_height(list_h)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                if indices.is_empty() {
                    ui.muted_label("Nhấn + để thêm.");
                } else {
                    for &task_idx in indices {
                        render_task_card(
                            ui,
                            state,
                            task_idx,
                            q_color,
                            os_hovered_task_id,
                            actions,
                            new_drag_id,
                            card_rects,
                        );
                        ui.add_space(6.0);
                    }
                }
            });
    });

    // Drop target handling on pointer release
    if let Some(drag_task_id) = dragged_id {
        if pointer_released {
            if let Some(pos) = ui.ctx().pointer_latest_pos() {
                if resp.response.rect.contains(pos) {
                    actions.push(TaskAction::MoveToQuadrant(
                        drag_task_id.to_string(),
                        quadrant,
                    ));
                }
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn render_task_card(
    ui: &mut Ui,
    state: &AppState,
    task_idx: usize,
    q_color: Color32,
    os_hovered_task_id: Option<&str>,
    actions: &mut Vec<TaskAction>,
    new_drag_id: &mut Option<String>,
    card_rects: &mut Vec<(String, egui::Rect)>,
) {
    let p = Palette::of(ui.ctx());
    let m = UiMetrics::of(ui.ctx());
    let task = &state.workspace.tasks[task_idx];

    let is_selected = state.eisenhower.selected_task_id.as_deref() == Some(task.id.as_str());
    let is_os_drop_target = os_hovered_task_id == Some(task.id.as_str());
    let is_active_pomo =
        state.pomodoro.linked_task_id.as_deref() == Some(task.id.as_str()) && state.pomodoro.running;

    let fill = if is_os_drop_target {
        p.selected_bg
    } else if task.completed {
        with_alpha(p.surface_alt, if p.is_dark { 110 } else { 150 })
    } else if is_active_pomo {
        corgi_ui::blend_opaque(p.surface_alt, p.primary, if p.is_dark { 0.14 } else { 0.10 })
    } else {
        p.surface_alt
    };

    let stroke = if is_os_drop_target {
        Stroke::new(2.0_f32, p.primary)
    } else if is_selected {
        Stroke::new(1.5_f32, q_color)
    } else if is_active_pomo {
        Stroke::new(1.2_f32, p.primary)
    } else {
        Stroke::new(1.0_f32, p.border)
    };

    let card_resp = Frame::none()
        .fill(fill)
        .stroke(stroke)
        .rounding(Rounding::same(m.radius_sm))
        .inner_margin(Margin::symmetric(10.0, 8.0))
        .show(ui, |ui| {
            ui.spacing_mut().interact_size = Vec2::splat(32.0);
            let has_chips = task.subject_id.is_some()
                || task.deadline.is_some()
                || task.pomodoros_spent > 0
                || task.pomodoros_estimated > 0
                || !task.attachments.is_empty()
                || !task.all_links().is_empty();
            let row_h = if has_chips { 46.0 } else { 34.0 };
            ui.allocate_ui_with_layout(
                Vec2::new(ui.available_width(), row_h),
                egui::Layout::left_to_right(egui::Align::Center),
                |ui| {
                // Explicit 32x32 drag handle (QA02: never cover child buttons with outer Sense)
                let (grip_rect, grip_resp) =
                    ui.allocate_exact_size(Vec2::splat(32.0), Sense::drag());
                if ui.is_rect_visible(grip_rect) {
                    let grip_color = if grip_resp.hovered() || grip_resp.dragged() {
                        p.primary
                    } else {
                        p.text_muted
                    };
                    ui.painter().text(
                        grip_rect.center(),
                        egui::Align2::CENTER_CENTER,
                        icons::ELLIPSIS_V,
                        font_icon(m.font_md),
                        grip_color,
                    );
                }
                if grip_resp.dragged() {
                    ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
                } else if grip_resp.hovered() {
                    ui.ctx().set_cursor_icon(CursorIcon::Grab);
                }
                if grip_resp.drag_started() {
                    *new_drag_id = Some(task.id.clone());
                    actions.push(TaskAction::Select(task.id.clone()));
                }
                let grip_resp = grip_resp.on_hover_text("Kéo để chuyển ô");

                // 32x32 hit-target checkbox
                let mut done = task.completed;
                let (cb_rect, cb_hit) = ui.allocate_exact_size(Vec2::splat(32.0), Sense::click());
                let box_rect = egui::Rect::from_center_size(cb_rect.center(), Vec2::splat(18.0));
                if ui.is_rect_visible(cb_rect) {
                    let cb_fill = if done { p.primary } else { p.card };
                    let cb_stroke = if cb_hit.hovered() {
                        Stroke::new(1.5_f32, p.focus)
                    } else {
                        Stroke::new(1.5_f32, if done { p.primary } else { p.border_strong })
                    };
                    ui.painter()
                        .rect(box_rect, Rounding::same(4.0), cb_fill, cb_stroke);
                    if done {
                        ui.painter().text(
                            box_rect.center(),
                            egui::Align2::CENTER_CENTER,
                            icons::CHECK,
                            font_icon(12.0),
                            p.on_primary,
                        );
                    }
                }
                if cb_hit.hovered() {
                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                }
                if cb_hit
                    .on_hover_text(if done { "Bỏ đánh dấu xong" } else { "Đánh dấu hoàn thành" })
                    .clicked()
                {
                    done = !done;
                    let _ = done;
                    actions.push(TaskAction::ToggleComplete(task_idx));
                }

                let row_w = ui.available_width();
                let left_w = (row_w - 152.0).max(120.0);

                // Title & metadata column FIRST with bounded width (strictly 2 lines)
                ui.vertical(|ui| {
                    ui.set_width(left_w);
                    ui.set_max_width(left_w);
                    ui.spacing_mut().item_spacing.y = 4.0;
                    let mut title_rt = RichText::new(&task.title)
                        .size(m.font_md)
                        .color(if task.completed {
                            p.text_faint
                        } else {
                            p.text_strong
                        });
                    if task.completed {
                        title_rt = title_rt.strikethrough();
                    }
                    let title_resp = ui.add(
                        egui::Label::new(title_rt)
                            .truncate()
                            .sense(Sense::click_and_drag()),
                    );
                    let title_resp = title_resp.on_hover_text(&task.title);
                    if title_resp.clicked() {
                        actions.push(TaskAction::Select(task.id.clone()));
                    }
                    if title_resp.drag_started() {
                        *new_drag_id = Some(task.id.clone());
                        actions.push(TaskAction::Select(task.id.clone()));
                    }

                    let context_closure = |ui: &mut Ui| {
                        ui.label(
                            RichText::new("Chuyển sang")
                                .size(m.font_xs)
                                .color(p.text_muted),
                        );
                        for (q, label) in [
                            (EisenhowerQuadrant::Q1, "Làm ngay (Q1)"),
                            (EisenhowerQuadrant::Q2, "Lên lịch (Q2)"),
                            (EisenhowerQuadrant::Q3, "Nhờ hỗ trợ (Q3)"),
                            (EisenhowerQuadrant::Q4, "Để sau (Q4)"),
                        ] {
                            if task.eisenhower_quadrant != q && ui.button(label).clicked() {
                                actions.push(TaskAction::MoveToQuadrant(task.id.clone(), q));
                                ui.close_menu();
                            }
                        }
                    };
                    title_resp.context_menu(context_closure);
                    grip_resp.context_menu(|ui| {
                        ui.label(
                            RichText::new("Chuyển sang")
                                .size(m.font_xs)
                                .color(p.text_muted),
                        );
                        for (q, label) in [
                            (EisenhowerQuadrant::Q1, "Làm ngay (Q1)"),
                            (EisenhowerQuadrant::Q2, "Lên lịch (Q2)"),
                            (EisenhowerQuadrant::Q3, "Nhờ hỗ trợ (Q3)"),
                            (EisenhowerQuadrant::Q4, "Để sau (Q4)"),
                        ] {
                            if task.eisenhower_quadrant != q && ui.button(label).clicked() {
                                actions.push(TaskAction::MoveToQuadrant(task.id.clone(), q));
                                ui.close_menu();
                            }
                        }
                    });

                    // Single-line metadata chips row (never wraps to a 3rd line)
                    let links = task.all_links();
                    if has_chips {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 4.0;

                            if let Some(ref sid) = task.subject_id {
                                if let Some(subj) =
                                    state.workspace.subjects.iter().find(|s| &s.id == sid)
                                {
                                    ui.add(Badge::new(&subj.name).tone(BadgeTone::Info));
                                }
                            }

                            if let Some(dl) = task.deadline {
                                let dl_str = AppState::format_deadline_input(Some(dl));
                                let overdue = !task.completed && dl < now_ms();
                                let tone = if overdue {
                                    BadgeTone::Danger
                                } else {
                                    BadgeTone::Warning
                                };
                                ui.add(Badge::new(&dl_str).tone(tone))
                                    .on_hover_text(format!("Hạn: {dl_str}"));
                            }

                            if task.pomodoros_spent > 0 || task.pomodoros_estimated > 0 {
                                let pomo_label = if task.pomodoros_estimated > 0 {
                                    format!(
                                        "{}/{} phiên",
                                        task.pomodoros_spent, task.pomodoros_estimated
                                    )
                                } else {
                                    format!("{} phiên", task.pomodoros_spent)
                                };
                                ui.add(Badge::new(&pomo_label).tone(BadgeTone::Primary));
                            }

                            if !task.attachments.is_empty() {
                                let att_lbl = format!("{} tệp", task.attachments.len());
                                ui.add(
                                    Badge::new(&att_lbl)
                                        .icon(icons::FILE_TEXT)
                                        .tone(BadgeTone::Neutral),
                                );
                            }

                            if !links.is_empty() {
                                let link_lbl = if links.len() == 1 {
                                    String::new()
                                } else {
                                    links.len().to_string()
                                };
                                ui.add(
                                    Badge::new(&link_lbl)
                                        .icon(icons::EXTERNAL_LINK)
                                        .tone(BadgeTone::Info),
                                )
                                .on_hover_text(links.join("\n"));
                            }
                        });
                    }
                });

                // Right-side action buttons AFTER the bounded left column
                let mut move_target: Option<EisenhowerQuadrant> = None;
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;

                    if ui
                        .add(
                            egui::Button::new(
                                RichText::new(icons::TRASH)
                                    .font(font_icon(15.0))
                                    .color(p.text),
                            )
                            .min_size(Vec2::splat(32.0))
                            .fill(Color32::TRANSPARENT)
                            .stroke(Stroke::new(1.0_f32, p.border))
                            .rounding(Rounding::same(8.0)),
                        )
                        .on_hover_text("Xóa việc")
                        .clicked()
                    {
                        actions.push(TaskAction::Delete(task.id.clone()));
                    }

                    if ui
                        .add(
                            egui::Button::new(
                                RichText::new(icons::EDIT)
                                    .font(font_icon(15.0))
                                    .color(p.text),
                            )
                            .min_size(Vec2::splat(32.0))
                            .fill(Color32::TRANSPARENT)
                            .stroke(Stroke::new(1.0_f32, p.border))
                            .rounding(Rounding::same(8.0)),
                        )
                        .on_hover_text("Sửa việc")
                        .clicked()
                    {
                        actions.push(TaskAction::Edit(task_idx));
                    }

                    let move_resp = ui
                        .add(
                            egui::Button::new(
                                RichText::new(icons::ARROW_RIGHT)
                                    .font(font_icon(15.0))
                                    .color(p.text),
                            )
                            .min_size(Vec2::splat(32.0))
                            .fill(Color32::TRANSPARENT)
                            .stroke(Stroke::new(1.0_f32, p.border))
                            .rounding(Rounding::same(8.0)),
                        )
                        .on_hover_text("Chuyển sang ô khác");
                    let move_popup_id = ui.make_persistent_id(("move_q_menu", &task.id));
                    if move_resp.clicked() {
                        ui.memory_mut(|mem| mem.toggle_popup(move_popup_id));
                    }
                    egui::popup_below_widget(
                        ui,
                        move_popup_id,
                        &move_resp,
                        egui::PopupCloseBehavior::CloseOnClick,
                        |ui| {
                            ui.set_min_width(150.0);
                            ui.label(
                                RichText::new("Chuyển sang")
                                    .size(m.font_xs)
                                    .color(p.text_muted),
                            );
                            for (q, label) in [
                                (EisenhowerQuadrant::Q1, "Làm ngay (Q1)"),
                                (EisenhowerQuadrant::Q2, "Lên lịch (Q2)"),
                                (EisenhowerQuadrant::Q3, "Nhờ hỗ trợ (Q3)"),
                                (EisenhowerQuadrant::Q4, "Để sau (Q4)"),
                            ] {
                                if task.eisenhower_quadrant != q && ui.button(label).clicked() {
                                    move_target = Some(q);
                                }
                            }
                        },
                    );

                    // One-click Pomodoro Play button on every task card (32x32)
                    let play_btn = egui::Button::new(
                        RichText::new(icons::PLAY)
                            .font(font_icon(15.0))
                            .color(p.on_primary),
                    )
                    .min_size(Vec2::splat(32.0))
                    .fill(if is_active_pomo { p.success } else { p.primary })
                    .stroke(Stroke::NONE)
                    .rounding(Rounding::same(8.0));
                    if ui
                        .add(play_btn)
                        .on_hover_text("Bắt đầu tập trung cho việc này")
                        .clicked()
                    {
                        actions.push(TaskAction::StartPomodoro(task.id.clone()));
                    }
                });

                if let Some(q) = move_target {
                    actions.push(TaskAction::MoveToQuadrant(task.id.clone(), q));
                }
            });
        });

    let card_rect = card_resp.response.rect;
    let pointer_pos = ui.ctx().pointer_latest_pos();
    if state.viewing_task_id.is_none()
        && state.eisenhower.editing_task_id.is_none()
        && !state.quick_add.open
        && pointer_pos.is_some_and(|pt| card_rect.contains(pt))
        && ui.ctx().input(|i| i.pointer.primary_clicked())
        && actions.iter().all(|a| matches!(a, TaskAction::Select(_)))
    {
        actions.push(TaskAction::ViewInfo(task.id.clone()));
    }
    card_rects.push((task.id.clone(), card_rect));
}

pub fn begin_edit_task(state: &mut AppState, idx: usize) {
    if let Some(task) = state.workspace.tasks.get(idx) {
        state.eisenhower.editing_task_id = Some(task.id.clone());
        state.eisenhower.edit_title = task.title.clone();
        state.eisenhower.edit_description = task.description.clone();
        state.eisenhower.edit_deadline_str = AppState::format_deadline_input(task.deadline);
        state.eisenhower.edit_deadline_error = None;
        state.eisenhower.edit_date_picker_open = false;
        state.eisenhower.edit_est_pomodoros = task.pomodoros_estimated;
        state.eisenhower.edit_subject_id = task.subject_id.clone();
        state.eisenhower.edit_links = task.all_links();
        state.eisenhower.edit_lms_url.clear();
        state.eisenhower.edit_lms_url_error = None;
        state.eisenhower.edit_attach_error = None;
        state.eisenhower.edit_attach_info = None;
        state.eisenhower.edit_attachments = task.attachments.clone();
        state.eisenhower.edit_staged_files.clear();
        state.eisenhower.edit_removed_paths.clear();
        state.eisenhower.edit_drop_zone_rect = None;
    }
}

fn is_duplicate_attachment(
    state: &AppState,
    existing: &[corgi_core::TaskAttachment],
    candidate_path: &Path,
) -> bool {
    let candidate_name = candidate_path
        .file_name()
        .and_then(|s| s.to_str())
        .map(normalize_nfc)
        .unwrap_or_default()
        .to_lowercase();
    let candidate_len = std::fs::metadata(candidate_path).ok().map(|m| m.len());
    let candidate_canon = std::fs::canonicalize(candidate_path).ok();

    existing.iter().any(|att| {
        let existing_name = normalize_nfc(&att.name).to_lowercase();
        let resolved = state.workspace.resolve_task_attachment_path(&att.file_path);
        if let (Some(c_canon), Ok(e_canon)) = (&candidate_canon, std::fs::canonicalize(&resolved)) {
            if c_canon == &e_canon {
                return true;
            }
        }
        if !candidate_name.is_empty() && existing_name == candidate_name {
            let existing_len = std::fs::metadata(&resolved).ok().map(|m| m.len());
            if candidate_len.is_some() && candidate_len == existing_len {
                return true;
            }
        }
        false
    })
}

fn stage_paths_into_edit_draft(state: &mut AppState, _task_id: &str, paths: &[PathBuf]) {
    let mut attached = 0usize;
    let mut errs: Vec<String> = Vec::new();
    let mut dups: Vec<String> = Vec::new();

    for path in paths {
        if is_duplicate_attachment(state, &state.eisenhower.edit_attachments, path) {
            let fname = path
                .file_name()
                .and_then(|s| s.to_str())
                .map(normalize_nfc)
                .unwrap_or_else(|| path.display().to_string());
            dups.push(format!("Tệp \"{fname}\" đã có trong công việc này."));
            continue;
        }
        match corgi_core::Workspace::make_path_only_task_attachment(path) {
            Ok(att) => {
                state.eisenhower.edit_attachments.push(att);
                attached += 1;
            }
            Err(err) => errs.push(format!("{}: {err}", path.display())),
        }
    }

    if errs.is_empty() && dups.is_empty() {
        state.eisenhower.edit_attach_error = None;
        state.eisenhower.edit_attach_info = None;
    } else {
        let mut msgs = errs;
        msgs.extend(dups);
        state.eisenhower.edit_attach_error = Some(msgs.join("\n"));
    }

    if attached > 0 {
        state.eisenhower.edit_attach_info = Some(format!(
            "Đã thêm {attached} tệp vào bản nháp (bấm \"Lưu thay đổi\" để xác nhận)."
        ));
    }
}

fn discard_staged_edit_files(state: &mut AppState) {
    state.eisenhower.edit_staged_files.clear();
    state.eisenhower.edit_attachments.clear();
    state.eisenhower.edit_removed_paths.clear();
    state.eisenhower.edit_attach_info = None;
    state.eisenhower.edit_drop_zone_rect = None;
    state.eisenhower.file_picker = None;
}

pub fn show_task_info_modal(ctx: &egui::Context, state: &mut AppState) {
    let Some(view_id) = state.viewing_task_id.clone() else {
        return;
    };
    let Some(task_idx) = state.workspace.tasks.iter().position(|t| t.id == view_id) else {
        state.viewing_task_id = None;
        return;
    };

    let task = state.workspace.tasks[task_idx].clone();
    let p = Palette::of(ctx);
    let m = UiMetrics::of(ctx);
    let mut open = true;
    let mut open_edit = false;
    let mut start_pomo = false;
    let mut open_att_path: Option<String> = None;
    let mut reveal_att_path: Option<String> = None;
    let mut open_lms: Option<String> = None;

    Modal::new("corgi_task_info_modal", &mut open)
        .heading(&task.title)
        .max_width(540.0)
        .show(ctx, |ui| {
            // Badges row: Quadrant, Status, Subject, Deadline, Pomodoros
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(6.0, 6.0);
                let q_num = task.eisenhower_quadrant.as_number();
                let q_label = match q_num {
                    1 => "Q1 · Làm ngay",
                    2 => "Q2 · Lên lịch",
                    3 => "Q3 · Nhờ hỗ trợ",
                    _ => "Q4 · Để sau",
                };
                let q_tone = match q_num {
                    1 => BadgeTone::Danger,
                    2 => BadgeTone::Primary,
                    3 => BadgeTone::Warning,
                    _ => BadgeTone::Neutral,
                };
                ui.add(Badge::new(q_label).tone(q_tone));

                ui.add(
                    Badge::new(if task.completed {
                        "Đã hoàn thành"
                    } else {
                        "Đang thực hiện"
                    })
                    .tone(if task.completed {
                        BadgeTone::Success
                    } else {
                        BadgeTone::Neutral
                    }),
                );

                if let Some(ref sid) = task.subject_id {
                    if let Some(subj) = state.workspace.subjects.iter().find(|s| &s.id == sid) {
                        ui.add(Badge::new(&subj.name).tone(BadgeTone::Info));
                    }
                }

                if let Some(dl) = task.deadline {
                    let dl_str = AppState::format_deadline_input(Some(dl));
                    let overdue = !task.completed && dl < now_ms();
                    ui.add(
                        Badge::new(&format!("Hạn chót: {dl_str}")).tone(if overdue {
                            BadgeTone::Danger
                        } else {
                            BadgeTone::Warning
                        }),
                    );
                }

                if task.pomodoros_spent > 0 || task.pomodoros_estimated > 0 {
                    let pomo_lbl = if task.pomodoros_estimated > 0 {
                        format!("{}/{} phiên", task.pomodoros_spent, task.pomodoros_estimated)
                    } else {
                        format!("{} phiên", task.pomodoros_spent)
                    };
                    ui.add(Badge::new(&pomo_lbl).tone(BadgeTone::Primary));
                }
            });

            if !task.description.trim().is_empty() {
                ui.add_space(10.0);
                Frame::none()
                    .fill(p.surface)
                    .stroke(Stroke::new(1.0_f32, p.border))
                    .rounding(Rounding::same(m.radius_md))
                    .inner_margin(Margin::same(12.0))
                    .show(ui, |ui| {
                        ui.set_min_width(ui.available_width());
                        ui.label(
                            RichText::new("Ghi chú")
                                .size(m.font_xs)
                                .color(p.text_muted)
                                .strong(),
                        );
                        ui.add_space(4.0);
                        ui.label(
                            RichText::new(task.description.trim())
                                .size(m.font_sm)
                                .color(p.text),
                        );
                    });
            }

            let task_links = task.all_links();
            if !task_links.is_empty() {
                ui.add_space(10.0);
                Frame::none()
                    .fill(p.surface)
                    .stroke(Stroke::new(1.0_f32, p.border))
                    .rounding(Rounding::same(m.radius_md))
                    .inner_margin(Margin::same(12.0))
                    .show(ui, |ui| {
                        ui.set_min_width(ui.available_width());
                        ui.label(
                            RichText::new(format!("Liên kết ({})", task_links.len()))
                                .size(m.font_sm)
                                .color(p.text_strong)
                                .strong(),
                        );
                        ui.add_space(6.0);
                        for link_url in &task_links {
                            Frame::none()
                                .fill(p.card)
                                .stroke(Stroke::new(1.0_f32, p.border))
                                .rounding(Rounding::same(m.radius_sm))
                                .inner_margin(Margin::symmetric(10.0, 6.0))
                                .show(ui, |ui| {
                                    ui.set_min_width(ui.available_width());
                                    ui.horizontal(|ui| {
                                        let left_w = (ui.available_width() - 120.0).max(100.0);
                                        ui.vertical(|ui| {
                                            ui.set_width(left_w);
                                            ui.add(
                                                egui::Label::new(
                                                    RichText::new(link_url)
                                                        .size(m.font_sm)
                                                        .color(p.text_strong),
                                                )
                                                .truncate(),
                                            )
                                            .on_hover_text(link_url);
                                        });
                                        ui.with_layout(
                                            egui::Layout::right_to_left(egui::Align::Center),
                                            |ui| {
                                                if ui
                                                    .add(
                                                        ActionButton::secondary("Mở liên kết")
                                                            .icon(icons::EXTERNAL_LINK)
                                                            .size(ButtonSize::Small),
                                                    )
                                                    .clicked()
                                                {
                                                    open_lms = Some(link_url.clone());
                                                }
                                            },
                                        );
                                    });
                                });
                            ui.add_space(4.0);
                        }
                    });
            }

            ui.add_space(10.0);
            Frame::none()
                .fill(p.surface)
                .stroke(Stroke::new(1.0_f32, p.border))
                .rounding(Rounding::same(m.radius_md))
                .inner_margin(Margin::same(12.0))
                .show(ui, |ui| {
                    ui.set_min_width(ui.available_width());
                    ui.label(
                        RichText::new(format!("Tài liệu đính kèm ({})", task.attachments.len()))
                            .size(m.font_sm)
                            .color(p.text_strong)
                            .strong(),
                    );
                    if task.attachments.is_empty() {
                        ui.add_space(4.0);
                        ui.label(
                            RichText::new("Chưa có tài liệu đính kèm.")
                                .size(m.font_xs)
                                .color(p.text_muted),
                        );
                    } else {
                        ui.add_space(6.0);
                        for att in &task.attachments {
                            let disp = normalize_nfc(&att.name);
                            Frame::none()
                                .fill(p.card)
                                .stroke(Stroke::new(1.0_f32, p.border))
                                .rounding(Rounding::same(m.radius_sm))
                                .inner_margin(Margin::symmetric(10.0, 6.0))
                                .show(ui, |ui| {
                                    ui.set_min_width(ui.available_width());
                                    ui.horizontal(|ui| {
                                        let left_w = (ui.available_width() - 165.0).max(100.0);
                                        ui.vertical(|ui| {
                                            ui.set_width(left_w);
                                            ui.add(
                                                egui::Label::new(
                                                    RichText::new(&disp)
                                                        .size(m.font_sm)
                                                        .color(p.text_strong),
                                                )
                                                .truncate(),
                                            );
                                            if !att.note.trim().is_empty() {
                                                ui.label(
                                                    RichText::new(att.note.trim())
                                                        .size(m.font_xs)
                                                        .color(p.text_muted),
                                                );
                                            }
                                        });
                                        ui.with_layout(
                                            egui::Layout::right_to_left(egui::Align::Center),
                                            |ui| {
                                                if ui
                                                    .add(
                                                        ActionButton::ghost("")
                                                            .icon(icons::FOLDER_OPEN)
                                                            .size(ButtonSize::Small),
                                                    )
                                                    .on_hover_text("Mở thư mục chứa tệp gốc")
                                                    .clicked()
                                                {
                                                    reveal_att_path = Some(att.file_path.clone());
                                                }
                                                if ui
                                                    .add(
                                                        ActionButton::secondary("Mở tài liệu")
                                                            .icon(icons::EXTERNAL_LINK)
                                                            .size(ButtonSize::Small),
                                                    )
                                                    .clicked()
                                                {
                                                    open_att_path = Some(att.file_path.clone());
                                                }
                                            },
                                        );
                                    });
                                });
                            ui.add_space(4.0);
                        }
                    }
                });

            ui.add_space(12.0);
            ui.horizontal(|ui| {
                if ui
                    .add(
                        ActionButton::ghost("Chỉnh sửa")
                            .icon(icons::EDIT)
                            .size(ButtonSize::Small),
                    )
                    .clicked()
                {
                    open_edit = true;
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.add(ActionButton::secondary("Đóng")).clicked() {
                        state.viewing_task_id = None;
                    }
                    if !task.completed
                        && ui
                            .add(ActionButton::primary("Bắt đầu tập trung").icon(icons::PLAY))
                            .clicked()
                    {
                        start_pomo = true;
                    }
                });
            });
        });

    if !open {
        state.viewing_task_id = None;
    }
    if let Some(path_str) = open_att_path {
        let resolved = state.workspace.resolve_task_attachment_path(&path_str);
        if let Err(msg) = open_local_file_checked(&resolved) {
            state.toasts.error("Không mở được tệp đính kèm", Some(msg));
        } else {
            state.record_recent_file(&path_str);
        }
    }
    if let Some(path_str) = reveal_att_path {
        let resolved = state.workspace.resolve_task_attachment_path(&path_str);
        if !resolved.exists() {
            state
                .toasts
                .error("Không tìm thấy tệp gốc trên ổ đĩa", None);
        } else if let Err(err) = reveal_path_in_file_manager(&resolved) {
            state
                .toasts
                .error("Không mở được thư mục", Some(err.to_string()));
        } else {
            state.record_recent_file(&path_str);
        }
    }
    if let Some(url) = open_lms {
        if let Ok(norm) = validate_and_normalize_url(&url) {
            let _ = open_path_in_os(Path::new(&norm));
        }
    }
    if open_edit {
        state.viewing_task_id = None;
        begin_edit_task(state, task_idx);
    }
    if start_pomo {
        state.viewing_task_id = None;
        state.start_pomodoro_for_task(task.id);
    }
}

pub fn show_edit_task_modal(ctx: &egui::Context, state: &mut AppState, skip_drop: bool) {
    let Some(edit_id) = state.eisenhower.editing_task_id.clone() else {
        return;
    };

    // Poll non-blocking file picker result if open (L12)
    if let Some(picker) = state.eisenhower.file_picker.as_ref() {
        if let Some(picked) = picker.try_take() {
            state.eisenhower.file_picker = None;
            if !picked.is_empty() {
                stage_paths_into_edit_draft(state, &edit_id, &picked);
            }
        }
    }

    // Handle OS drag-and-drop only when dropped inside the "Đính kèm tệp" zone (L02, BA05)
    if !skip_drop {
        let dropped_paths: Vec<PathBuf> = ctx.input(|i| {
            i.raw
                .dropped_files
                .iter()
                .filter_map(|df| df.path.clone())
                .collect()
        });
        let had_raw_drop = ctx.input(|i| !i.raw.dropped_files.is_empty());
        if !dropped_paths.is_empty() || had_raw_drop {
            let pointer_pos = ctx.pointer_latest_pos();
            let in_drop_zone = match (pointer_pos, state.eisenhower.edit_drop_zone_rect) {
                (Some(pos), Some(rect)) => rect.contains(pos),
                _ => true,
            };
            if !in_drop_zone {
                state.eisenhower.edit_attach_error = Some(
                    "Thả tệp ngoài vùng Đính kèm tệp. Hãy kéo vào đúng khung \"Đính kèm tệp\"."
                        .to_string(),
                );
                state.eisenhower.edit_attach_info = None;
            } else if !dropped_paths.is_empty() {
                stage_paths_into_edit_draft(state, &edit_id, &dropped_paths);
            } else {
                state.eisenhower.edit_attach_error =
                    Some("Không đọc được đường dẫn của tệp vừa thả.".to_string());
            }
        }
    }

    let hovering_files = ctx.input(|i| !i.raw.hovered_files.is_empty());
    let hovering_in_drop_zone = if hovering_files {
        match (ctx.pointer_latest_pos(), state.eisenhower.edit_drop_zone_rect) {
            (Some(pos), Some(rect)) => rect.contains(pos),
            _ => true,
        }
    } else {
        false
    };

    let p = Palette::of(ctx);
    let m = UiMetrics::of(ctx);
    let mut open = true;
    let mut save = false;
    let mut cancel = false;
    let mut remove_att_id: Option<String> = None;
    let mut open_att_path: Option<String> = None;
    let mut pick_files_clicked = false;
    let mut add_link_clicked = false;
    let mut open_link_idx: Option<usize> = None;
    let mut remove_link_idx: Option<usize> = None;
    let mut note_edits: Vec<(String, String)> = Vec::new();
    let mut drop_zone_rect_this_frame: Option<egui::Rect> = None;

    Modal::new("corgi_edit_task_modal", &mut open)
        .heading("Chỉnh sửa công việc & Đề bài")
        .max_width(590.0)
        .show(ctx, |ui| {
            ScrollArea::vertical()
                .id_salt("edit_task_modal_scroll")
                .max_height((ctx.screen_rect().height() - 180.0).max(260.0))
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    ui.label(RichText::new("Tiêu đề").size(m.font_sm).color(p.text_muted));
                    ui.add(
                        egui::TextEdit::singleline(&mut state.eisenhower.edit_title)
                            .desired_width(f32::INFINITY),
                    );

                    ui.add_space(8.0);
                    ui.label(
                        RichText::new("Ghi chú chung của việc")
                            .size(m.font_sm)
                            .color(p.text_muted),
                    );
                    ui.add(
                        egui::TextEdit::multiline(&mut state.eisenhower.edit_description)
                            .desired_rows(2)
                            .desired_width(f32::INFINITY)
                            .hint_text("Kế hoạch làm bài, nhắc nhở chung..."),
                    );

                    ui.add_space(10.0);

                    // ── BA05: Transactional Attachments (workspace copy + per-file notes) ──
                    let attach_bg = if hovering_in_drop_zone {
                        p.selected_bg
                    } else {
                        p.surface
                    };
                    let attach_border = if hovering_in_drop_zone {
                        p.primary
                    } else {
                        p.border
                    };
                    let drop_resp = Frame::none()
                        .fill(attach_bg)
                        .stroke(Stroke::new(
                            if hovering_in_drop_zone { 2.0_f32 } else { 1.0_f32 },
                            attach_border,
                        ))
                        .rounding(Rounding::same(m.radius_md))
                        .inner_margin(Margin::same(12.0))
                        .show(ui, |ui| {
                            ui.set_min_width(ui.available_width());
                            ui.horizontal_wrapped(|ui| {
                                icons::icon_label(ui, icons::UPLOAD, m.font_md, p.primary);
                                ui.label(
                                    RichText::new("Đính kèm tệp")
                                        .size(m.font_md)
                                        .color(p.text_strong)
                                        .strong(),
                                );
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        let picking = state.eisenhower.file_picker.is_some();
                                        if ui
                                            .add(
                                                ActionButton::secondary(if picking {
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
                                            pick_files_clicked = true;
                                        }
                                    },
                                );
                            });
                            ui.label(
                                RichText::new(if hovering_in_drop_zone {
                                    "Thả tệp vào đây để đính kèm..."
                                } else if hovering_files {
                                    "Đưa tệp vào đúng khung \"Đính kèm tệp\" bên dưới để thêm..."
                                } else {
                                    "Kéo thả tài liệu vào khung này hoặc bấm Chọn tệp."
                                })
                                .size(m.font_xs)
                                .color(if hovering_in_drop_zone {
                                    p.primary
                                } else {
                                    p.text_muted
                                }),
                            );

                            if let Some(ref info) = state.eisenhower.edit_attach_info {
                                ui.add_space(4.0);
                                ui.label(
                                    RichText::new(info)
                                        .size(m.font_xs)
                                        .color(p.primary),
                                );
                            }

                            if let Some(ref err) = state.eisenhower.edit_attach_error {
                                ui.add_space(6.0);
                                Frame::none()
                                    .fill(with_alpha(p.danger, if p.is_dark { 40 } else { 22 }))
                                    .stroke(Stroke::new(1.0_f32, p.danger))
                                    .rounding(Rounding::same(m.radius_sm))
                                    .inner_margin(Margin::symmetric(8.0, 5.0))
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
                                                    .size(m.font_xs)
                                                    .color(p.danger),
                                            );
                                        });
                                    });
                            }

                            let attachments = state.eisenhower.edit_attachments.clone();
                            if !attachments.is_empty() {
                                ui.add_space(8.0);
                                for att in attachments {
                                    let display_name = normalize_nfc(&att.name);
                                    let (file_ic, ext_lbl) = file_type_badge_info(&display_name);
                                    let mut note_val = att.note.clone();

                                    Frame::none()
                                        .fill(p.card)
                                        .stroke(Stroke::new(1.0_f32, p.border))
                                        .rounding(Rounding::same(m.radius_sm))
                                        .inner_margin(Margin::symmetric(10.0, 8.0))
                                        .show(ui, |ui| {
                                            ui.set_min_width(ui.available_width());
                                            ui.horizontal(|ui| {
                                                // Mini Craft file badge
                                                let (b_rect, _) = ui.allocate_exact_size(
                                                    Vec2::new(32.0, 36.0),
                                                    Sense::hover(),
                                                );
                                                ui.painter().rect_filled(
                                                    b_rect,
                                                    Rounding::same(5.0),
                                                    p.surface,
                                                );
                                                ui.painter().rect_stroke(
                                                    b_rect,
                                                    Rounding::same(5.0),
                                                    Stroke::new(1.0_f32, p.border),
                                                );
                                                ui.painter().text(
                                                    egui::pos2(
                                                        b_rect.center().x,
                                                        b_rect.center().y - 5.0,
                                                    ),
                                                    egui::Align2::CENTER_CENTER,
                                                    file_ic,
                                                    font_icon(12.0),
                                                    p.primary,
                                                );
                                                ui.painter().text(
                                                    egui::pos2(
                                                        b_rect.center().x,
                                                        b_rect.center().y + 8.0,
                                                    ),
                                                    egui::Align2::CENTER_CENTER,
                                                    ext_lbl,
                                                    egui::FontId::proportional(9.0),
                                                    p.text_muted,
                                                );

                                                let info_w =
                                                    (ui.available_width() - 185.0).max(110.0);
                                                ui.vertical(|ui| {
                                                    ui.set_width(info_w);
                                                    ui.set_max_width(info_w);
                                                    ui.add(
                                                        egui::Label::new(
                                                            RichText::new(&display_name)
                                                                .size(m.font_sm)
                                                                .color(p.text_strong)
                                                                .strong(),
                                                        )
                                                        .wrap(),
                                                    );
                                                });

                                                ui.with_layout(
                                                    egui::Layout::right_to_left(egui::Align::Center),
                                                    |ui| {
                                                        if ui
                                                            .add(
                                                                ActionButton::ghost("")
                                                                    .icon(icons::TRASH)
                                                                    .size(ButtonSize::Small),
                                                            )
                                                            .on_hover_text(
                                                                "Gỡ đính kèm (bấm Lưu thay đổi để xác nhận)",
                                                            )
                                                            .clicked()
                                                        {
                                                            remove_att_id = Some(att.id.clone());
                                                        }
                                                        if ui
                                                            .add(
                                                                ActionButton::secondary(
                                                                    "Mở tài liệu",
                                                                )
                                                                .icon(icons::EXTERNAL_LINK)
                                                                .size(ButtonSize::Small),
                                                            )
                                                            .clicked()
                                                        {
                                                            open_att_path =
                                                                Some(att.file_path.clone());
                                                        }
                                                    },
                                                );
                                            });

                                            ui.add_space(4.0);
                                            let note_resp = ui.add(
                                                egui::TextEdit::singleline(&mut note_val)
                                                    .hint_text(
                                                        "Ghi chú riêng cho tệp này (VD: Nhóm làm câu 2...)...",
                                                    )
                                                    .desired_width(f32::INFINITY),
                                            );
                                            if note_resp.changed() {
                                                note_edits.push((att.id, note_val));
                                            }
                                        });
                                    ui.add_space(4.0);
                                }
                            }
                        });
                    drop_zone_rect_this_frame = Some(drop_resp.response.rect);

                    ui.add_space(8.0);
                    ui.label(
                        RichText::new("Liên kết (tùy chọn)")
                            .size(m.font_sm)
                            .color(p.text_muted),
                    );
                    ui.horizontal(|ui| {
                        let btn_w = (76.0 * m.font_scale).max(76.0);
                        let link_w = (ui.available_width() - btn_w - m.space_sm).max(150.0);
                        let link_resp = ui.add(
                            m.singleline_input(&mut state.eisenhower.edit_lms_url, "https://...")
                                .desired_width(link_w),
                        );
                        if link_resp.changed() {
                            state.eisenhower.edit_lms_url_error = None;
                        }
                        if ui
                            .add(
                                ActionButton::secondary("Thêm")
                                    .icon(icons::PLUS)
                                    .size(ButtonSize::Medium)
                                    .min_width(btn_w)
                                    .enabled(!state.eisenhower.edit_lms_url.trim().is_empty()),
                            )
                            .clicked()
                            || (link_resp.lost_focus()
                                && ui.input(|i| i.key_pressed(egui::Key::Enter))
                                && !state.eisenhower.edit_lms_url.trim().is_empty())
                        {
                            add_link_clicked = true;
                        }
                    });
                    if let Some(ref err) = state.eisenhower.edit_lms_url_error {
                        ui.add_space(2.0);
                        ui.label(RichText::new(err).size(m.font_xs).color(p.danger));
                    }
                    if !state.eisenhower.edit_links.is_empty() {
                        ui.add_space(6.0);
                        for (idx, link_url) in state.eisenhower.edit_links.iter().enumerate() {
                            Frame::none()
                                .fill(p.surface)
                                .stroke(Stroke::new(1.0_f32, p.border))
                                .rounding(Rounding::same(m.radius_sm))
                                .inner_margin(Margin::symmetric(10.0, 5.0))
                                .show(ui, |ui| {
                                    ui.set_min_width(ui.available_width());
                                    ui.horizontal(|ui| {
                                        let left_w = (ui.available_width() - 80.0).max(100.0);
                                        ui.vertical(|ui| {
                                            ui.set_width(left_w);
                                            ui.add(
                                                egui::Label::new(
                                                    RichText::new(link_url)
                                                        .size(m.font_xs)
                                                        .color(p.text),
                                                )
                                                .truncate(),
                                            )
                                            .on_hover_text(link_url);
                                        });
                                        ui.with_layout(
                                            egui::Layout::right_to_left(egui::Align::Center),
                                            |ui| {
                                                if ui
                                                    .add(
                                                        ActionButton::ghost("")
                                                            .icon(icons::TRASH)
                                                            .size(ButtonSize::Small),
                                                    )
                                                    .on_hover_text("Xóa liên kết")
                                                    .clicked()
                                                {
                                                    remove_link_idx = Some(idx);
                                                }
                                                if ui
                                                    .add(
                                                        ActionButton::ghost("")
                                                            .icon(icons::EXTERNAL_LINK)
                                                            .size(ButtonSize::Small),
                                                    )
                                                    .on_hover_text("Mở liên kết trong trình duyệt")
                                                    .clicked()
                                                {
                                                    open_link_idx = Some(idx);
                                                }
                                            },
                                        );
                                    });
                                });
                            ui.add_space(4.0);
                        }
                    }

                    ui.add_space(8.0);
                    ui.horizontal_wrapped(|ui| {
                        ui.vertical(|ui| {
                            ui.label(
                                RichText::new("Hạn chót")
                                    .size(m.font_sm)
                                    .color(p.text_muted),
                            );
                            ui.horizontal(|ui| {
                                let dl_resp = ui.add(
                                    egui::TextEdit::singleline(
                                        &mut state.eisenhower.edit_deadline_str,
                                    )
                                    .hint_text("30/11/2026")
                                    .desired_width(150.0),
                                );
                                if dl_resp.changed() {
                                    state.eisenhower.edit_deadline_error = None;
                                }
                                if ui
                                    .add(
                                        ActionButton::secondary(
                                            if state.eisenhower.edit_date_picker_open {
                                                "Đóng lịch"
                                            } else {
                                                "Chọn ngày"
                                            },
                                        )
                                        .size(ButtonSize::Small),
                                    )
                                    .clicked()
                                {
                                    state.eisenhower.edit_date_picker_open =
                                        !state.eisenhower.edit_date_picker_open;
                                }
                            });
                            if let Some(ref err) = state.eisenhower.edit_deadline_error {
                                ui.add_space(2.0);
                                ui.label(RichText::new(err).size(m.font_xs).color(p.danger));
                            }
                        });
                        ui.add_space(12.0);
                        ui.vertical(|ui| {
                            ui.label(
                                RichText::new("Dự kiến phiên tập trung")
                                    .size(m.font_sm)
                                    .color(p.text_muted),
                            );
                            ui.add(
                                egui::DragValue::new(&mut state.eisenhower.edit_est_pomodoros)
                                    .range(0..=20)
                                    .suffix(" phiên"),
                            );
                        });
                    });

                    if state.eisenhower.edit_date_picker_open {
                        ui.add_space(6.0);
                        let today = Local::now().date_naive();
                        let selected =
                            AppState::parse_deadline_input(&state.eisenhower.edit_deadline_str)
                                .ok()
                                .flatten()
                                .and_then(chrono::DateTime::from_timestamp_millis)
                                .map(|dt| dt.with_timezone(&Local).date_naive())
                                .unwrap_or(today);
                        if let Some(picked) = MiniCalendar::new(
                            &mut state.eisenhower.edit_date_picker_month,
                            selected,
                        )
                        .today(today)
                        .show(ui)
                        {
                            state.eisenhower.edit_deadline_str =
                                picked.format("%d/%m/%Y").to_string();
                            state.eisenhower.edit_deadline_error = None;
                            state.eisenhower.edit_date_picker_open = false;
                        }
                    }

                    if !state.workspace.subjects.is_empty() {
                        ui.add_space(8.0);
                        let subj_name = state
                            .eisenhower
                            .edit_subject_id
                            .as_deref()
                            .and_then(|sid| state.workspace.subjects.iter().find(|s| s.id == sid))
                            .map(|s| s.name.as_str())
                            .unwrap_or("Không gắn môn");
                        egui::ComboBox::from_id_salt("edit_task_subject_combo")
                            .selected_text(subj_name)
                            .width(240.0)
                            .show_ui(ui, |ui| {
                                ui.selectable_value(
                                    &mut state.eisenhower.edit_subject_id,
                                    None,
                                    "Không gắn môn",
                                );
                                for subj in &state.workspace.subjects {
                                    ui.selectable_value(
                                        &mut state.eisenhower.edit_subject_id,
                                        Some(subj.id.clone()),
                                        &subj.name,
                                    );
                                }
                            });
                    }
                });

            ui.add_space(12.0);
            ui.horizontal(|ui| {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui
                        .add(ActionButton::primary("Lưu thay đổi").icon(icons::SAVE))
                        .clicked()
                    {
                        save = true;
                    }
                    if ui.add(ActionButton::secondary("Hủy")).clicked() {
                        cancel = true;
                    }
                });
            });
        });

    state.eisenhower.edit_drop_zone_rect = drop_zone_rect_this_frame;

    if !note_edits.is_empty() {
        for (att_id, new_note) in note_edits {
            if let Some(att) = state
                .eisenhower
                .edit_attachments
                .iter_mut()
                .find(|a| a.id == att_id)
            {
                att.note = new_note;
            }
        }
    }

    if pick_files_clicked && state.eisenhower.file_picker.is_none() {
        state.eisenhower.file_picker = Some(PendingFilePicker::spawn(
            ctx,
            "Chọn đề bài hoặc tài liệu đính kèm",
        ));
    }

    if let Some(att_id) = remove_att_id {
        if let Some(pos) = state
            .eisenhower
            .edit_attachments
            .iter()
            .position(|a| a.id == att_id)
        {
            let removed = state.eisenhower.edit_attachments.remove(pos);
            state
                .eisenhower
                .edit_removed_paths
                .push(removed.file_path);
            state.eisenhower.edit_attach_info = Some(
                "Đã gỡ tệp khỏi bản nháp (bấm \"Lưu thay đổi\" để xác nhận, hoặc \"Hủy\" để giữ lại)."
                    .to_string(),
            );
        }
    }

    if let Some(path_str) = open_att_path {
        let resolved = state.workspace.resolve_task_attachment_path(&path_str);
        if let Err(msg) = open_local_file_checked(&resolved) {
            state.eisenhower.edit_attach_error = Some(msg.clone());
            state.toasts.error("Không mở được tệp đính kèm", Some(msg));
        } else {
            state.record_recent_file(&path_str);
        }
    }

    if add_link_clicked {
        match validate_and_normalize_url(&state.eisenhower.edit_lms_url) {
            Ok(norm_url) => {
                if !state.eisenhower.edit_links.iter().any(|u| u == &norm_url) {
                    state.eisenhower.edit_links.push(norm_url);
                }
                state.eisenhower.edit_lms_url.clear();
                state.eisenhower.edit_lms_url_error = None;
            }
            Err(msg) => {
                state.eisenhower.edit_lms_url_error = Some(msg);
            }
        }
    }

    if let Some(idx) = remove_link_idx {
        if idx < state.eisenhower.edit_links.len() {
            state.eisenhower.edit_links.remove(idx);
        }
    }

    if let Some(idx) = open_link_idx {
        if let Some(url) = state.eisenhower.edit_links.get(idx).cloned() {
            if let Err(err) = open_path_in_os(Path::new(&url)) {
                state
                    .toasts
                    .error("Không mở được trình duyệt", Some(err.to_string()));
            }
        }
    }

    if cancel {
        open = false;
    }

    let mut committed_save = false;
    if save {
        let title = state.eisenhower.edit_title.trim().to_string();
        if title.is_empty() {
            state.toasts.warning("Tiêu đề không được để trống.");
        } else {
            let pending_link_res = if state.eisenhower.edit_lms_url.trim().is_empty() {
                Ok(None)
            } else {
                validate_and_normalize_url(&state.eisenhower.edit_lms_url).map(Some)
            };

            match (
                AppState::parse_deadline_input(&state.eisenhower.edit_deadline_str),
                pending_link_res,
            ) {
                (Err(err_msg), _) => {
                    state.eisenhower.edit_deadline_error = Some(err_msg);
                }
                (_, Err(url_err)) => {
                    state.eisenhower.edit_lms_url_error = Some(url_err);
                }
                (Ok(parsed_deadline), Ok(pending_link)) => {
                    if let Some(norm_url) = pending_link {
                        if !state.eisenhower.edit_links.iter().any(|u| u == &norm_url) {
                            state.eisenhower.edit_links.push(norm_url);
                        }
                        state.eisenhower.edit_lms_url.clear();
                    }
                    if let Some(task) = state.workspace.tasks.iter_mut().find(|t| t.id == edit_id) {
                        task.title = title;
                        task.description = state.eisenhower.edit_description.trim().to_string();
                        task.deadline = parsed_deadline;
                        task.links = state.eisenhower.edit_links.clone();
                        task.lms_url = task.links.first().cloned();
                        task.pomodoros_estimated = state.eisenhower.edit_est_pomodoros;
                        task.subject_id = state.eisenhower.edit_subject_id.clone();
                        task.attachments = state.eisenhower.edit_attachments.clone();
                        task.updated_at = Some(now_ms());
                        state.workspace.revisions.tasks =
                            state.workspace.revisions.tasks.wrapping_add(1);
                        if let Err(err) = state.workspace.save_tasks() {
                            state
                                .toasts
                                .error("Không lưu được công việc", Some(err.to_string()));
                        } else {
                            state.eisenhower.edit_removed_paths.clear();
                            state.eisenhower.edit_staged_files.clear();
                            committed_save = true;
                            state.toasts.success("Đã lưu công việc.");
                        }
                    }
                    if committed_save {
                        open = false;
                    }
                }
            }
        }
    }

    if !open {
        if !committed_save {
            discard_staged_edit_files(state);
        } else {
            state.eisenhower.edit_attachments.clear();
            state.eisenhower.edit_removed_paths.clear();
            state.eisenhower.edit_attach_info = None;
            state.eisenhower.edit_drop_zone_rect = None;
            state.eisenhower.file_picker = None;
        }
        state.eisenhower.editing_task_id = None;
        state.eisenhower.edit_deadline_error = None;
        state.eisenhower.edit_lms_url_error = None;
        state.eisenhower.edit_attach_error = None;
        state.eisenhower.edit_date_picker_open = false;
    }
}
