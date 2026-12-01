use chrono::{Local, Timelike};
use corgi_core::{normalize_nfc, now_ms};
use corgi_ui::{
    font_icon, font_serif, icons, ActionButton, Badge, BadgeTone, ButtonSize, Card,
    CraftCardTone, Palette, QuadrantBadge, UiExt, UiMetrics,
};
use egui::{CursorIcon, Frame, Margin, RichText, Rounding, ScrollArea, Sense, Stroke, Ui};

use crate::state::{AppState, AppTab};
use crate::stickers::{
    file_type_badge_info, show_card_sticker_compact, show_card_sticker_responsive, StickerKind,
};
use crate::views::study_state::open_local_file_checked;

pub fn show(ui: &mut Ui, state: &mut AppState) {
    let p = Palette::of(ui.ctx());
    let m = UiMetrics::of(ui.ctx());

    ScrollArea::vertical()
        .id_salt("dashboard_main_scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            let avail_w = ui.available_width();
            let now = Local::now();
            let greeting = match now.hour() {
                5..=10 => "Chào buổi sáng",
                11..=13 => "Chào buổi trưa",
                14..=17 => "Chào buổi chiều",
                _ => "Chào buổi tối",
            };
            let date_str = now.format("%d/%m/%Y").to_string();

            // BA01: Compact editorial greeting without repetitive subcopy or KPI stat cards
            ui.horizontal_wrapped(|ui| {
                ui.label(
                    RichText::new(format!("{greeting} · {date_str}"))
                        .font(font_serif(m.font_xl))
                        .color(p.text_strong),
                );
            });

            ui.space_sm();

            // BA01 + BA04: Primary Focus Action Card at the top with state-aware Corgi illustration
            show_focus_hero_card(ui, state, avail_w);

            ui.space_md();

            // BA01: Học tiếp & Việc hôm nay immediately below (2 cols on wide, 1 col on narrow)
            if avail_w >= 860.0 {
                ui.scope(|ui| {
                    ui.spacing_mut().item_spacing.x = m.space_md;
                    ui.columns(2, |cols| {
                        cols[0].vertical(|ui| {
                            show_continue_learning_card(ui, state, Some(210.0));
                        });
                        cols[1].vertical(|ui| {
                            show_todays_tasks_card(ui, state, Some(210.0));
                        });
                    });
                });
            } else {
                show_continue_learning_card(ui, state, None);
                ui.space_md();
                show_todays_tasks_card(ui, state, None);
            }
        });
}

fn show_focus_hero_card(ui: &mut Ui, state: &mut AppState, avail_w: f32) {
    let p = Palette::of(ui.ctx());
    let m = UiMetrics::of(ui.ctx());
    let (sage_border, sage_tint) = p.craft_card_colors(CraftCardTone::Sage);

    let is_running = state.pomodoro.running;
    let is_paused = !is_running && state.pomodoro.remaining_secs < state.pomodoro.total_secs;
    let is_active_session = is_running || is_paused;

    let sticker = if is_active_session {
        StickerKind::Focus
    } else {
        StickerKind::Hero
    };

    Card::new()
        .craft_frame(sage_border, Some(sage_tint))
        .show(ui, |ui| {
            let card_w = ui.available_width();
            let show_img = avail_w >= 540.0 && card_w >= 460.0 && m.font_scale <= 1.30;
            let text_w = if show_img {
                (card_w - (card_w * 0.17).clamp(56.0, 108.0) - 20.0).max(200.0)
            } else {
                card_w
            };

            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.set_max_width(text_w);

                    if is_active_session {
                        let (status_txt, status_tone) = if is_running {
                            ("Đang tập trung", BadgeTone::Primary)
                        } else {
                            ("Tạm dừng", BadgeTone::Warning)
                        };
                        ui.horizontal_wrapped(|ui| {
                            ui.label(
                                RichText::new(state.pomodoro.formatted_remaining())
                                    .monospace()
                                    .size(m.font_2xl)
                                    .color(p.text_strong)
                                    .strong(),
                            );
                            ui.add(Badge::new(status_txt).tone(status_tone));
                        });

                        if let Some(ref tid) = state.pomodoro.linked_task_id {
                            if let Some(t) = state.workspace.tasks.iter().find(|t| &t.id == tid) {
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(format!("Đang làm: {}", t.title))
                                            .size(m.font_sm)
                                            .color(p.text_muted),
                                    )
                                    .truncate(),
                                );
                            }
                        }

                        ui.space_sm();
                        ui.horizontal_wrapped(|ui| {
                            if ui
                                .add(
                                    ActionButton::primary("Vào phiên")
                                        .icon(icons::PLAY)
                                        .size(ButtonSize::Medium),
                                )
                                .clicked()
                            {
                                state.active_tab = AppTab::Pomodoro;
                            }

                            if is_running {
                                if ui
                                    .add(
                                        ActionButton::secondary("Tạm dừng")
                                            .icon(icons::PAUSE)
                                            .size(ButtonSize::Medium),
                                    )
                                    .clicked()
                                {
                                    state.pause_pomodoro();
                                }
                            } else if ui
                                .add(
                                    ActionButton::secondary("Tiếp tục")
                                        .icon(icons::PLAY)
                                        .size(ButtonSize::Medium),
                                )
                                .clicked()
                            {
                                state.start_or_resume_pomodoro();
                            }
                        });
                    } else {
                        let mins = state.pomodoro.total_secs / 60;
                        let mins_lbl = format!("{mins} phút");
                        ui.horizontal_wrapped(|ui| {
                            ui.card_title("Phiên tập trung");
                            ui.add(Badge::new(&mins_lbl).tone(BadgeTone::Primary));
                        });
                        ui.space_xs();
                        ui.horizontal_wrapped(|ui| {
                            if ui
                                .add(
                                    ActionButton::primary("Bắt đầu tập trung")
                                        .icon(icons::PLAY)
                                        .size(ButtonSize::Medium),
                                )
                                .clicked()
                            {
                                state.start_or_resume_pomodoro();
                            }

                            if ui
                                .add(
                                    ActionButton::secondary("Chỉnh thời lượng")
                                        .icon(icons::EDIT)
                                        .size(ButtonSize::Medium),
                                )
                                .clicked()
                            {
                                state.active_tab = AppTab::Pomodoro;
                            }
                        });
                    }
                });

                if show_img {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        show_card_sticker_responsive(ui, sticker, card_w, m.font_scale);
                    });
                }
            });
        });
}

fn show_continue_learning_card(ui: &mut Ui, state: &mut AppState, min_inner_h: Option<f32>) {
    let p = Palette::of(ui.ctx());
    let m = UiMetrics::of(ui.ctx());
    let (sky_border, sky_tint) = p.craft_card_colors(CraftCardTone::Sky);

    Card::new()
        .craft_frame(sky_border, Some(sky_tint))
        .show(ui, |ui| {
            if let Some(h) = min_inner_h {
                ui.set_min_height(h);
            }
            let card_w = ui.available_width();
            let show_img = card_w >= 400.0 && m.font_scale <= 1.30;
            ui.horizontal(|ui| {
                ui.card_title("Học tiếp");
                if show_img {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        show_card_sticker_compact(ui, StickerKind::Folder, card_w, m.font_scale);
                    });
                }
            });
            ui.space_xs();
            ui.separator();
            ui.space_sm();
            let recent: Vec<(String, String, Option<String>)> = state
                .workspace
                .settings
                .recent_files
                .iter()
                .take(5)
                .map(|rf| {
                    let subj_id = rf.subject_id.as_deref().or_else(|| {
                        state
                            .workspace
                            .files
                            .iter()
                            .find(|f| f.relative_path == rf.path)
                            .and_then(|f| f.subject_id.as_deref())
                    });
                    let subj = subj_id
                        .and_then(|sid| state.workspace.subjects.iter().find(|s| s.id == sid))
                        .map(|s| s.name.clone());
                    (normalize_nfc(&rf.name), rf.path.clone(), subj)
                })
                .collect();

            if recent.is_empty() {
                ui.muted_label("Chưa có tài liệu nào được mở gần đây.");
                ui.space_xs();
                ui.horizontal_wrapped(|ui| {
                    if ui
                        .add(
                            ActionButton::secondary("Mở Tài liệu")
                                .icon(icons::FOLDER_OPEN)
                                .size(ButtonSize::Small),
                        )
                        .clicked()
                    {
                        state.active_tab = AppTab::Files;
                    }
                    if ui
                        .add(
                            ActionButton::ghost("Ôn thi")
                                .icon(icons::FILE_TEXT)
                                .size(ButtonSize::Small),
                        )
                        .clicked()
                    {
                        state.active_tab = AppTab::ExamPrep;
                    }
                });
            } else {
                let mut open_path: Option<String> = None;
                for (name, path, subj) in &recent {
                    let (file_ic, ext_lbl) = file_type_badge_info(name);
                    let row_resp = Frame::none()
                        .fill(p.card)
                        .stroke(Stroke::new(1.0_f32, p.border))
                        .rounding(Rounding::same(m.radius_md))
                        .inner_margin(Margin::symmetric(10.0, 8.0))
                        .show(ui, |ui| {
                            ui.set_min_width(ui.available_width());
                            let row_w = ui.available_width();
                            let left_w = (row_w - 72.0).max(100.0);
                            ui.allocate_ui_with_layout(
                                egui::vec2(row_w, 38.0),
                                egui::Layout::left_to_right(egui::Align::Center),
                                |ui| {
                                    let (badge_rect, _) = ui.allocate_exact_size(
                                        egui::vec2(32.0, 36.0),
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
                                            badge_rect.center().y - 5.0,
                                        ),
                                        egui::Align2::CENTER_CENTER,
                                        file_ic,
                                        font_icon(15.0),
                                        p.primary,
                                    );
                                    ui.painter().text(
                                        egui::pos2(
                                            badge_rect.center().x,
                                            badge_rect.center().y + 8.0,
                                        ),
                                        egui::Align2::CENTER_CENTER,
                                        ext_lbl,
                                        egui::FontId::proportional(9.0),
                                        p.text_muted,
                                    );

                                    if let Some(s) = subj {
                                        ui.allocate_ui_with_layout(
                                            egui::vec2(left_w, 38.0),
                                            egui::Layout::top_down(egui::Align::LEFT),
                                            |ui| {
                                                ui.spacing_mut().item_spacing.y = 2.0;
                                                ui.add_space(2.0);
                                                ui.add(
                                                    egui::Label::new(
                                                        RichText::new(name)
                                                            .size(m.font_sm)
                                                            .color(p.text_strong)
                                                            .strong(),
                                                    )
                                                    .truncate(),
                                                );
                                                ui.add(
                                                    egui::Label::new(
                                                        RichText::new(s)
                                                            .size(m.font_xs)
                                                            .color(p.text_muted),
                                                    )
                                                    .truncate(),
                                                );
                                            },
                                        );
                                    } else {
                                        ui.allocate_ui_with_layout(
                                            egui::vec2(left_w, 38.0),
                                            egui::Layout::left_to_right(egui::Align::Center),
                                            |ui| {
                                                ui.add(
                                                    egui::Label::new(
                                                        RichText::new(name)
                                                            .size(m.font_sm)
                                                            .color(p.text_strong)
                                                            .strong(),
                                                    )
                                                    .truncate(),
                                                );
                                            },
                                        );
                                    }

                                    ui.with_layout(
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| {
                                            icons::icon_label(
                                                ui,
                                                icons::EXTERNAL_LINK,
                                                m.font_md,
                                                p.primary,
                                            );
                                        },
                                    );
                                },
                            );
                        })
                        .response
                        .interact(Sense::click());

                    if row_resp.hovered() {
                        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                    }
                    let tip = format!("Mở: {name}");
                    if row_resp.on_hover_text(tip).clicked() {
                        open_path = Some(path.clone());
                    }
                    ui.space_xs();
                }

                if let Some(p_str) = open_path {
                    match state.workspace.resolve_stored_path(&p_str) {
                        Ok(full) => {
                            if let Err(msg) = open_local_file_checked(&full) {
                                state.toasts.error("Không mở được tài liệu", Some(msg));
                            } else {
                                state.record_recent_file(&p_str);
                            }
                        }
                        Err(err) => {
                            state
                                .toasts
                                .error("Đường dẫn không hợp lệ", Some(err.to_string()));
                        }
                    }
                }
            }
        });
}

fn show_todays_tasks_card(ui: &mut Ui, state: &mut AppState, min_inner_h: Option<f32>) {
    let p = Palette::of(ui.ctx());
    let m = UiMetrics::of(ui.ctx());
    let (coral_border, coral_tint) = p.craft_card_colors(CraftCardTone::Coral);

    Card::new()
        .craft_frame(coral_border, Some(coral_tint))
        .show(ui, |ui| {
            if let Some(h) = min_inner_h {
                ui.set_min_height(h);
            }
            let card_w = ui.available_width();
            let show_img = card_w >= 400.0 && m.font_scale <= 1.30;
            ui.horizontal(|ui| {
                ui.card_title("Việc hôm nay");
                if show_img {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        show_card_sticker_compact(ui, StickerKind::Tasks, card_w, m.font_scale);
                    });
                }
            });
            ui.space_xs();
            ui.separator();
            ui.space_sm();

            // Prioritize incomplete tasks nearest to their deadline at the top.
            let mut preview_indices: Vec<usize> = state
                .workspace
                .tasks
                .iter()
                .enumerate()
                .filter(|(_, t)| !t.completed)
                .map(|(idx, _)| idx)
                .collect();
            preview_indices.sort_by_key(|&idx| {
                let t = &state.workspace.tasks[idx];
                (
                    t.deadline.is_none(),
                    t.deadline.unwrap_or(i64::MAX),
                    t.eisenhower_quadrant.as_number(),
                )
            });
            preview_indices.truncate(5);

            let mut toggle_complete_idx: Option<usize> = None;
            let mut start_pomo_id: Option<String> = None;
            let mut open_info_id: Option<String> = None;
            let mut drop_on_task: Option<(usize, Vec<std::path::PathBuf>)> = None;

            let can_drop_here = !state.quick_add.open
                && state.eisenhower.editing_task_id.is_none()
                && state.viewing_task_id.is_none();
            let hovering_files =
                can_drop_here && ui.ctx().input(|i| !i.raw.hovered_files.is_empty());
            let dropped_files: Vec<std::path::PathBuf> = if can_drop_here {
                ui.ctx().input(|i| {
                    i.raw
                        .dropped_files
                        .iter()
                        .filter_map(|df| df.path.clone())
                        .collect()
                })
            } else {
                Vec::new()
            };
            let pointer_pos = ui.ctx().pointer_latest_pos();

            if preview_indices.is_empty() {
                ui.muted_label("Chưa có việc hôm nay.");
                ui.space_xs();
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
            } else {
                for idx in preview_indices {
                    let task = &state.workspace.tasks[idx];
                    let q_num = task.eisenhower_quadrant.as_number();
                    let is_active_pomo = state.pomodoro.linked_task_id.as_deref()
                        == Some(task.id.as_str())
                        && state.pomodoro.running;

                    let card_resp = Frame::none()
                        .fill(if is_active_pomo {
                            corgi_ui::blend_opaque(
                                p.card,
                                p.primary,
                                if p.is_dark { 0.14 } else { 0.10 },
                            )
                        } else {
                            p.card
                        })
                        .stroke(Stroke::new(
                            1.0_f32,
                            if is_active_pomo { p.primary } else { p.border },
                        ))
                        .rounding(Rounding::same(m.radius_sm))
                        .inner_margin(Margin::symmetric(10.0, 8.0))
                        .show(ui, |ui| {
                            let row_w = ui.available_width();
                            let left_w = (row_w - 125.0).max(100.0);
                            let row_h = if task.deadline.is_some() { 38.0 } else { 34.0 };
                            ui.allocate_ui_with_layout(
                                egui::vec2(row_w, row_h),
                                egui::Layout::left_to_right(egui::Align::Center),
                                |ui| {
                                    let mut done = task.completed;
                                    if ui.checkbox(&mut done, "").changed() {
                                        toggle_complete_idx = Some(idx);
                                    }

                                    ui.add(QuadrantBadge::new(q_num).compact(true));

                                    if let Some(dl) = task.deadline {
                                        let dl_str = AppState::format_deadline_input(Some(dl));
                                        let overdue = !task.completed && dl < now_ms();
                                        ui.allocate_ui_with_layout(
                                            egui::vec2(left_w, row_h),
                                            egui::Layout::top_down(egui::Align::LEFT),
                                            |ui| {
                                                ui.spacing_mut().item_spacing.y = 2.0;
                                                ui.add_space(2.0);
                                                ui.add(
                                                    egui::Label::new(
                                                        RichText::new(&task.title)
                                                            .size(m.font_md)
                                                            .color(p.text_strong),
                                                    )
                                                    .truncate(),
                                                );
                                                ui.label(
                                                    RichText::new(format!("Hạn: {dl_str}"))
                                                        .size(m.font_xs)
                                                        .color(if overdue {
                                                            p.danger
                                                        } else {
                                                            p.text_muted
                                                        }),
                                                );
                                            },
                                        );
                                    } else {
                                        ui.allocate_ui_with_layout(
                                            egui::vec2(left_w, row_h),
                                            egui::Layout::left_to_right(egui::Align::Center),
                                            |ui| {
                                                ui.add(
                                                    egui::Label::new(
                                                        RichText::new(&task.title)
                                                            .size(m.font_md)
                                                            .color(p.text_strong),
                                                    )
                                                    .truncate(),
                                                );
                                            },
                                        );
                                    }

                                    ui.with_layout(
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| {
                                            let play_btn = egui::Button::new(
                                                RichText::new(icons::PLAY)
                                                    .font(font_icon(16.0))
                                                    .color(p.on_primary),
                                            )
                                            .min_size(egui::vec2(32.0, 32.0))
                                            .fill(p.primary)
                                            .stroke(Stroke::NONE)
                                            .rounding(Rounding::same(8.0));
                                            if ui
                                                .add(play_btn)
                                                .on_hover_text("Bắt đầu tập trung cho việc này")
                                                .clicked()
                                            {
                                                start_pomo_id = Some(task.id.clone());
                                            }
                                        },
                                    );
                                },
                            );
                        });

                    let row_rect = card_resp.response.rect;
                    if can_drop_here && pointer_pos.is_some_and(|pt| row_rect.contains(pt)) {
                        if hovering_files {
                            ui.painter().rect_stroke(
                                row_rect,
                                Rounding::same(m.radius_sm),
                                Stroke::new(2.0_f32, p.primary),
                            );
                        } else {
                            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                        }
                        if ui.ctx().input(|i| i.pointer.primary_clicked())
                            && toggle_complete_idx.is_none()
                            && start_pomo_id.is_none()
                        {
                            open_info_id = Some(task.id.clone());
                        }
                    }
                    if !dropped_files.is_empty()
                        && pointer_pos.is_some_and(|pt| row_rect.contains(pt))
                    {
                        drop_on_task = Some((idx, dropped_files.clone()));
                    }

                    ui.space_xs();
                }

                if ui
                    .add(
                        ActionButton::ghost("Xem tất cả việc ưu tiên")
                            .icon(icons::ARROW_RIGHT)
                            .size(ButtonSize::Small),
                    )
                    .clicked()
                {
                    state.active_tab = AppTab::Eisenhower;
                }
            }

            if let Some(tid) = open_info_id {
                state.viewing_task_id = Some(tid);
            }
            if let Some((idx, paths)) = drop_on_task {
                if state.workspace.tasks.get(idx).is_some() {
                    let mut attached = 0usize;
                    let mut new_atts = Vec::new();
                    for path in &paths {
                        if let Ok(att) = corgi_core::Workspace::make_path_only_task_attachment(path)
                        {
                            new_atts.push(att);
                            attached += 1;
                        }
                    }
                    if attached > 0 {
                        if let Some(task) = state.workspace.tasks.get_mut(idx) {
                            task.attachments.extend(new_atts);
                            task.updated_at = Some(now_ms());
                        }
                        state.workspace.revisions.tasks =
                            state.workspace.revisions.tasks.wrapping_add(1);
                        let _ = state.workspace.save_tasks();
                        state
                            .toasts
                            .success(format!("Đã đính kèm {attached} tệp vào công việc"));
                    }
                }
            }
            if let Some(idx) = toggle_complete_idx {
                if let Some(task) = state.workspace.tasks.get_mut(idx) {
                    task.set_completed(!task.completed, now_ms());
                    state.workspace.revisions.tasks =
                        state.workspace.revisions.tasks.wrapping_add(1);
                    let _ = state.workspace.save_tasks();
                    state.toasts.success("Đã cập nhật trạng thái công việc.");
                }
            }
            if let Some(tid) = start_pomo_id {
                state.start_pomodoro_for_task(tid);
            }
        });
}

