use chrono::{Duration as ChronoDuration, Local};
use corgi_core::{now_ms, PomodoroSessionKind};
use corgi_ui::{
    icons, with_alpha, ActionButton, Badge, BadgeTone, ButtonSize, Card, CraftCardTone, Palette,
    ProgressRing, SegmentedControl, SegmentedOption, UiExt, UiMetrics,
};
use egui::{
    Align2, FontId, Frame, Pos2, Rect, RichText, Rounding, ScrollArea, Sense, Stroke, Ui, Vec2,
};

use crate::state::{AppState, PomodoroState};
use crate::stickers::{show_card_sticker_responsive, StickerKind};

pub fn show(ui: &mut Ui, state: &mut AppState) {
    let p = Palette::of(ui.ctx());
    let m = UiMetrics::of(ui.ctx());

    ScrollArea::vertical()
        .id_salt("pomodoro_main_scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            if ui.available_width() >= 740.0 {
                ui.scope(|ui| {
                    ui.spacing_mut().item_spacing.x = m.space_md;
                    ui.columns(2, |cols| {
                        // Left column: Main Pomodoro Timer Card
                        show_timer_panel(&mut cols[0], state);

                        // Right column: Linked task + Settings + 7-day Focus Bar Chart
                        cols[1].vertical(|ui| {
                            show_linked_task_panel(ui, state);
                            ui.space_md();
                            show_focus_bar_chart(ui, state, &p, &m);
                        });
                    });
                });
            } else {
                show_timer_panel(ui, state);
                ui.space_md();
                show_linked_task_panel(ui, state);
                ui.space_md();
                show_focus_bar_chart(ui, state, &p, &m);
            }
        });
}

fn show_timer_panel(ui: &mut Ui, state: &mut AppState) {
    let p = Palette::of(ui.ctx());
    let m = UiMetrics::of(ui.ctx());
    let (sage_border, _) = p.craft_card_colors(CraftCardTone::Sage);

    Card::new().craft_frame(sage_border, None).show(ui, |ui| {
        let card_w = ui.available_width();
        ui.horizontal_wrapped(|ui| {
            ui.vertical(|ui| {
                ui.card_title("Đồng hồ Tập trung");
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let (status_label, status_tone) = if state.pomodoro.completion_modal_open {
                    ("Hoàn tất", BadgeTone::Success)
                } else if state.pomodoro.running {
                    ("Đang chạy", BadgeTone::Primary)
                } else if state.pomodoro.remaining_secs < state.pomodoro.total_secs {
                    ("Tạm dừng", BadgeTone::Warning)
                } else {
                    ("Chưa bắt đầu", BadgeTone::Neutral)
                };
                ui.add(Badge::new(status_label).tone(status_tone));
            });
        });
        ui.space_sm();
        // Mode selector + responsive Corgi Focus sticker (BA04)
        ui.horizontal_wrapped(|ui| {
            let mut cur_mode = state.pomodoro.mode;
            if SegmentedControl::new(
                &mut cur_mode,
                vec![
                    SegmentedOption::new(PomodoroSessionKind::Work, "Tập trung"),
                    SegmentedOption::new(PomodoroSessionKind::ShortBreak, "Nghỉ ngắn"),
                    SegmentedOption::new(PomodoroSessionKind::LongBreak, "Nghỉ dài"),
                ],
            )
            .show(ui)
            {
                state.pomodoro.set_mode(&state.workspace.settings, cur_mode);
            }

            if card_w >= 460.0 && m.font_scale <= 1.30 {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    show_card_sticker_responsive(ui, StickerKind::Focus, card_w, m.font_scale);
                });
            }
        });

        ui.space_md();

        // BA08 & L07: Quick presets + custom "Thời lượng (phút)" input right beside the timer for all modes.
        // Keep the frame visible (disabled while running) so the timer and buttons never jump vertically.
        {
            let mode = state.pomodoro.mode;
            let (presets, hint): ([u32; 3], &str) = match mode {
                PomodoroSessionKind::Work => ([25, 45, 60], "25"),
                PomodoroSessionKind::ShortBreak => ([5, 10, 15], "5"),
                PomodoroSessionKind::LongBreak => ([15, 20, 30], "20"),
            };
            let current_mins = state.pomodoro.total_secs / 60;
            let editing_enabled = !state.pomodoro.running;
            Frame::none()
                .fill(p.surface)
                .stroke(Stroke::new(1.0_f32, p.border))
                .rounding(Rounding::same(m.radius_md))
                .inner_margin(egui::Margin::symmetric(12.0, 9.0))
                .show(ui, |ui| {
                    ui.set_min_width(ui.available_width());
                    ui.add_enabled_ui(editing_enabled, |ui| {
                        ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing = Vec2::new(6.0, 6.0);
                            for preset in presets {
                                let active = state.pomodoro.duration_error.is_none()
                                    && current_mins == preset;
                                let lbl = format!("{preset} phút");
                                if ui
                                    .add(
                                        ActionButton::secondary(lbl)
                                            .size(ButtonSize::Small)
                                            .active(active),
                                    )
                                    .clicked()
                                {
                                    state.pomodoro.apply_current_mode_minutes(preset);
                                    match mode {
                                        PomodoroSessionKind::Work => {
                                            state.workspace.settings.pomodoro_work_minutes = preset;
                                        }
                                        PomodoroSessionKind::ShortBreak => {
                                            state.workspace.settings.pomodoro_short_break_minutes =
                                                preset;
                                        }
                                        PomodoroSessionKind::LongBreak => {
                                            state.workspace.settings.pomodoro_long_break_minutes =
                                                preset;
                                        }
                                    }
                                    state.workspace.revisions.settings =
                                        state.workspace.revisions.settings.wrapping_add(1);
                                    let _ = state.workspace.save_settings();
                                }
                            }

                            // Keep label and numeric input together in one non-breaking horizontal group (L07)
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 6.0;
                                ui.label(
                                    RichText::new("Thời lượng (phút):")
                                        .size(m.font_sm)
                                        .color(p.text_strong)
                                        .strong(),
                                );
                                let resp = ui.add(
                                    m.singleline_input(&mut state.pomodoro.duration_input, hint)
                                        .desired_width((58.0 * m.font_scale).max(58.0)),
                                );
                                if resp.changed() {
                                    match PomodoroState::parse_custom_focus_minutes(
                                        &state.pomodoro.duration_input,
                                    ) {
                                        Ok(mins) => {
                                            state.pomodoro.duration_error = None;
                                            let secs = mins * 60;
                                            state.pomodoro.total_secs = secs;
                                            state.pomodoro.remaining_secs = secs;
                                            state.pomodoro.started_at_ms = None;
                                            match mode {
                                                PomodoroSessionKind::Work => {
                                                    state.workspace.settings.pomodoro_work_minutes =
                                                        mins;
                                                }
                                                PomodoroSessionKind::ShortBreak => {
                                                    state
                                                        .workspace
                                                        .settings
                                                        .pomodoro_short_break_minutes = mins;
                                                }
                                                PomodoroSessionKind::LongBreak => {
                                                    state
                                                        .workspace
                                                        .settings
                                                        .pomodoro_long_break_minutes = mins;
                                                }
                                            }
                                            state.workspace.revisions.settings =
                                                state.workspace.revisions.settings.wrapping_add(1);
                                            let _ = state.workspace.save_settings();
                                        }
                                        Err(err) => {
                                            state.pomodoro.duration_error = Some(err);
                                        }
                                    }
                                }
                            });
                        });
                    });

                    if let Some(ref err) = state.pomodoro.duration_error {
                        ui.add_space(4.0);
                        ui.horizontal_wrapped(|ui| {
                            icons::icon_label(ui, icons::ALERT_CIRCLE, m.font_sm, p.danger);
                            ui.label(RichText::new(err).size(m.font_xs).color(p.danger));
                        });
                    }
                });

            ui.space_md();
        }

        // Large ProgressRing
        let ring_color = match state.pomodoro.mode {
            PomodoroSessionKind::Work => p.primary,
            PomodoroSessionKind::ShortBreak => p.success,
            PomodoroSessionKind::LongBreak => p.info,
        };
        let formatted = state.pomodoro.formatted_remaining();
        let subtitle = state.pomodoro.mode_label();
        let can_start = state.pomodoro.running || state.pomodoro.duration_error.is_none();

        ui.vertical_centered(|ui| {
            ui.add(
                ProgressRing::new(state.pomodoro.progress())
                    .size(224.0)
                    .stroke_width(12.0)
                    .accent_color(ring_color)
                    .center_text(&formatted)
                    .subtitle(subtitle),
            );

            ui.space_lg();

            // Primary control buttons (L07: consistent 3-state label & bounded width so card never overflows into column 2)
            let is_paused = !state.pomodoro.running
                && state.pomodoro.remaining_secs < state.pomodoro.total_secs;
            let main_min_w = (128.0 * m.font_scale).max(128.0);
            let sec_min_w = (92.0 * m.font_scale).max(92.0);
            let group_w = (main_min_w + sec_min_w * 2.0 + 16.0).min(ui.available_width());

            ui.allocate_ui_with_layout(
                Vec2::new(group_w, 0.0),
                egui::Layout::left_to_right(egui::Align::Center).with_main_wrap(true),
                |ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(8.0, 8.0);

                    let main_btn = if state.pomodoro.running {
                        ActionButton::primary("Tạm dừng")
                            .icon(icons::PAUSE)
                            .size(ButtonSize::Large)
                            .min_width(main_min_w)
                    } else if is_paused {
                        ActionButton::primary("Tiếp tục")
                            .icon(icons::PLAY)
                            .size(ButtonSize::Large)
                            .min_width(main_min_w)
                            .enabled(can_start)
                    } else {
                        ActionButton::primary("Bắt đầu")
                            .icon(icons::PLAY)
                            .size(ButtonSize::Large)
                            .min_width(main_min_w)
                            .enabled(can_start)
                    };

                    if ui.add(main_btn).clicked() && can_start {
                        if state.pomodoro.running {
                            state.pause_pomodoro();
                        } else {
                            state.start_or_resume_pomodoro();
                        }
                    }

                    if ui
                        .add(
                            ActionButton::secondary("Đặt lại")
                                .icon(icons::REFRESH)
                                .size(ButtonSize::Large)
                                .min_width(sec_min_w),
                        )
                        .clicked()
                    {
                        state.reset_pomodoro();
                    }
                },
            );

            ui.space_md();
            let today_date = Local::now().date_naive();
            let today_sessions = state
                .workspace
                .pomodoro
                .sessions
                .iter()
                .filter(|s| {
                    s.completed
                        && s.kind == PomodoroSessionKind::Work
                        && chrono::DateTime::from_timestamp_millis(s.ended_at)
                            .is_some_and(|dt| dt.with_timezone(&Local).date_naive() == today_date)
                })
                .count();
            ui.muted_label(format!("Hôm nay: {today_sessions} phiên xong"));
        });
    });
}

fn show_linked_task_panel(ui: &mut Ui, state: &mut AppState) {
    let p = Palette::of(ui.ctx());
    let m = UiMetrics::of(ui.ctx());

    Card::new()
        .heading("Việc đang làm")
        .subtitle("Gắn phiên học vào một việc ưu tiên")
        .show(ui, |ui| {
            let current_label = state
                .pomodoro
                .linked_task_id
                .as_deref()
                .and_then(|tid| state.workspace.tasks.iter().find(|t| t.id == tid))
                .map(|t| t.title.as_str())
                .unwrap_or("Chưa gắn công việc");

            egui::ComboBox::from_id_salt("pomodoro_linked_task_combo")
                .selected_text(current_label)
                .width(ui.available_width().min(360.0))
                .show_ui(ui, |ui| {
                    ui.selectable_value(
                        &mut state.pomodoro.linked_task_id,
                        None,
                        "Không gắn công việc",
                    );
                    for task in &state.workspace.tasks {
                        if !task.completed {
                            let label = format!(
                                "[{}] {}",
                                task.eisenhower_quadrant.short_label(),
                                task.title
                            );
                            ui.selectable_value(
                                &mut state.pomodoro.linked_task_id,
                                Some(task.id.clone()),
                                label,
                            );
                        }
                    }
                });

            if let Some(tid) = state.pomodoro.linked_task_id.clone() {
                if let Some(task) = state.workspace.tasks.iter().find(|t| t.id == tid) {
                    ui.space_sm();
                    let pomo_text = if task.pomodoros_estimated > 0 {
                        format!(
                            "Tiến độ: {}/{} phiên Pomodoro",
                            task.pomodoros_spent, task.pomodoros_estimated
                        )
                    } else {
                        format!("Đã chạy: {} phiên Pomodoro", task.pomodoros_spent)
                    };
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(pomo_text).size(m.font_sm).color(p.text_muted));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui
                                .add(
                                    ActionButton::primary("Đánh dấu xong")
                                        .icon(icons::CHECK_CIRCLE)
                                        .size(ButtonSize::Small),
                                )
                                .clicked()
                            {
                                if let Some(t) =
                                    state.workspace.tasks.iter_mut().find(|t| t.id == tid)
                                {
                                    t.set_completed(true, now_ms());
                                    let title = t.title.clone();
                                    state.workspace.revisions.tasks =
                                        state.workspace.revisions.tasks.wrapping_add(1);
                                    let _ = state.workspace.save_tasks();
                                    state.pomodoro.linked_task_id = None;
                                    state.toasts.success(format!("Đã hoàn thành: {title}"));
                                }
                            }
                        });
                    });
                }
            }
        });
}

fn show_focus_bar_chart(ui: &mut Ui, state: &AppState, p: &Palette, m: &UiMetrics) {
    let today = Local::now().date_naive();
    let mut days: [(chrono::NaiveDate, u64); 7] = [(today, 0); 7];
    for (i, slot) in days.iter_mut().enumerate() {
        let offset = (6 - i) as i64;
        *slot = (today - ChronoDuration::days(offset), 0);
    }

    for sess in &state.workspace.pomodoro.sessions {
        if !sess.completed || sess.kind != PomodoroSessionKind::Work {
            continue;
        }
        if let Some(dt) = chrono::DateTime::from_timestamp_millis(sess.ended_at) {
            let d = dt.with_timezone(&Local).date_naive();
            for (slot_date, mins) in &mut days {
                if *slot_date == d {
                    *mins = mins.saturating_add(u64::from(sess.duration_minutes));
                    break;
                }
            }
        }
    }

    let week_total: u64 = days.iter().map(|(_, mins)| *mins).sum();
    let max_mins = days.iter().map(|(_, mins)| *mins).max().unwrap_or(0).max(25);

    Card::new()
        .heading("Thống kê tập trung 7 ngày qua")
        .heading_divider(true)
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            if week_total == 0 && state.workspace.pomodoro.total_sessions == 0 {
                ui.muted_label(
                    "Chưa có phiên nào trong 7 ngày qua. Bấm \"Bắt đầu\" để ghi nhận thời gian tập trung.",
                );
                return;
            }
            let chart_height = 170.0;
            let avail_w = ui.available_width().max(200.0);
            let (rect, response) =
                ui.allocate_exact_size(Vec2::new(avail_w, chart_height), Sense::hover());

            if ui.is_rect_visible(rect) {
                let painter = ui.painter();
                let top_pad = 18.0;
                let bottom_pad = 26.0;
                let plot_top = rect.min.y + top_pad;
                let plot_bottom = rect.max.y - bottom_pad;
                let plot_h = (plot_bottom - plot_top).max(20.0);

                // Subtle horizontal baseline
                painter.line_segment(
                    [
                        Pos2::new(rect.min.x, plot_bottom),
                        Pos2::new(rect.max.x, plot_bottom),
                    ],
                    Stroke::new(1.0_f32, p.border),
                );

                let col_w = rect.width() / 7.0;
                let bar_w = (col_w * 0.52).clamp(16.0, 44.0);

                for (i, (date, mins)) in days.iter().enumerate() {
                    let cx = rect.min.x + col_w * (i as f32 + 0.5);
                    let ratio = (*mins as f32 / max_mins as f32).clamp(0.0, 1.0);
                    let bar_h = if *mins > 0 {
                        (plot_h * ratio).max(6.0)
                    } else {
                        3.0
                    };

                    let bar_rect = Rect::from_min_max(
                        Pos2::new(cx - bar_w * 0.5, plot_bottom - bar_h),
                        Pos2::new(cx + bar_w * 0.5, plot_bottom),
                    );

                    let is_today = *date == today;
                    let bar_color = if *mins == 0 {
                        with_alpha(p.border_strong, 90)
                    } else if is_today {
                        p.primary
                    } else {
                        with_alpha(p.primary, if p.is_dark { 170 } else { 150 })
                    };

                    painter.rect_filled(bar_rect, Rounding::same(4.0), bar_color);

                    // Minutes value above bar
                    if *mins > 0 {
                        painter.text(
                            Pos2::new(cx, bar_rect.min.y - 4.0),
                            Align2::CENTER_BOTTOM,
                            format!("{mins}p"),
                            FontId::proportional(m.font_xs),
                            p.text_muted,
                        );
                    }

                    // Date label below axis (dd/mm)
                    let day_label = date.format("%d/%m").to_string();
                    painter.text(
                        Pos2::new(cx, plot_bottom + 6.0),
                        Align2::CENTER_TOP,
                        day_label,
                        FontId::proportional(m.font_xs),
                        if is_today { p.primary } else { p.text_muted },
                    );
                }
            }

            let _ = response.on_hover_text("Số phút tập trung (Pomodoro) mỗi ngày trong 7 ngày gần nhất");
        });
}
