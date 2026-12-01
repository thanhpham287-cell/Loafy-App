use std::time::Duration;

use chrono::Local;
use corgi_core::{now_ms, EisenhowerQuadrant, PomodoroSessionKind, Task};
use corgi_ui::{
    font_icon, font_semibold, icons, with_alpha, ActionButton, ButtonSize, MiniCalendar, Modal,
    Palette, UiMetrics,
};
use egui::{
    epaint::Shadow, CursorIcon, Frame, Key, Margin, Modifiers, RichText, Rounding, Stroke, Vec2,
};

use crate::components;
use crate::state::{core_to_ui_scheme, core_to_ui_theme, AppState, AppTab};
use crate::stickers::{show_sticker, StickerKind};
use crate::views;

pub struct CorgiApp {
    pub state: AppState,
    did_initial_maximize: bool,
    last_active_tab: AppTab,
}

impl CorgiApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let mut state = AppState::new();
        let ui_mode = core_to_ui_theme(state.workspace.settings.theme);
        let ui_scheme = core_to_ui_scheme(state.workspace.settings.color_scheme);
        let font_scale = (state.workspace.settings.font_size / 14.0).clamp(0.75, 1.60);
        cc.egui_ctx.options_mut(|o| {
            o.reduce_texture_memory = true;
        });
        corgi_ui::install_fonts_and_theme_with_scheme(&cc.egui_ctx, ui_mode, ui_scheme, font_scale);
        state.theme_refresh_requested = false;
        let last_active_tab = state.active_tab;
        Self {
            state,
            did_initial_maximize: false,
            last_active_tab,
        }
    }

    /// Releases transient buffers and unused sticker textures when `active_tab` changes.
    fn handle_tab_transition(&mut self, ctx: &egui::Context) -> bool {
        if self.state.active_tab == self.last_active_tab {
            return false;
        }
        match self.last_active_tab {
            AppTab::DailyNotes => {
                let _ = self.state.flush_dirty_note();
                if !self.state.study.notes.dirty {
                    self.state.study.notes.unload_buffer();
                }
            }
            AppTab::Settings => {
                self.state.study.settings.release_transient();
            }
            AppTab::Eisenhower => {
                self.state.eisenhower.task_card_rects.clear();
                self.state.eisenhower.task_card_rects.shrink_to_fit();
            }
            _ => {}
        }
        crate::stickers::evict_unused_for_tab(ctx, self.state.active_tab);
        self.last_active_tab = self.state.active_tab;
        true
    }

    /// Renders a complete UI frame (shared by `eframe::App::update` and headless tests).
    pub(crate) fn render_ui(&mut self, ctx: &egui::Context) {
        if !self.did_initial_maximize {
            self.did_initial_maximize = true;
            ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(true));
        }

        // Keep theme synced (handles Auto 18h-6h transitions & Settings updates cheaply).
        self.state.sync_theme(ctx);

        // Global Cmd+K / Ctrl+K shortcut for Quick Add.
        if ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::K)) {
            self.state.quick_add.open = !self.state.quick_add.open;
            if self.state.quick_add.open {
                self.state.quick_add.focus_requested = true;
            }
        }

        // Advance Pomodoro timer & debounced note auto-save.
        self.state.tick_pomodoro();
        self.state.maybe_autosave_note();

        // Handle window close / Cmd+Q safely so unsaved note drafts are never lost (QA01).
        if ctx.input(|i| i.viewport().close_requested())
            && !self.state.allow_close_with_unsaved
            && self.state.study.notes.dirty
            && !self.state.flush_dirty_note()
        {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.state.close_confirm_open = true;
            self.state.close_confirm_error = self.state.study.notes.last_save_error.clone();
        }

        // Event-driven 1Hz repaint: ONLY wake at 1Hz while timer is active (0% idle CPU),
        // plus a short wake while a dirty note awaits debounced auto-save.
        if self.state.needs_1hz_repaint() {
            ctx.request_repaint_after(Duration::from_secs(1));
        } else if self.state.study.notes.dirty
            && self.state.study.notes.last_edit_at.is_some()
            && self.state.study.notes.last_save_error.is_none()
        {
            ctx.request_repaint_after(Duration::from_millis(500));
        }

        let p = Palette::of(ctx);
        let m = UiMetrics::of(ctx);

        // Full-height Floating Rounded Left Sidebar (Craft style, no top bar cutting across it)
        if !self.state.zen_mode {
            egui::SidePanel::left("corgi_sidebar")
                .resizable(false)
                .exact_width(m.sidebar_width + 14.0)
                .frame(
                    Frame::none()
                        .fill(p.bg)
                        .stroke(Stroke::NONE)
                        .inner_margin(Margin {
                            left: 10.0,
                            right: 4.0,
                            top: 10.0,
                            bottom: 10.0,
                        }),
                )
                .show(ctx, |ui| {
                    Frame::none()
                        .fill(p.surface)
                        .stroke(Stroke::new(1.0_f32, p.border))
                        .rounding(Rounding::same(16.0))
                        .inner_margin(Margin::symmetric(10.0, 14.0))
                        .shadow(Shadow {
                            offset: egui::vec2(0.0, 4.0),
                            blur: 18.0,
                            spread: 0.0,
                            color: with_alpha(
                                egui::Color32::BLACK,
                                if p.is_dark { 48 } else { 14 },
                            ),
                        })
                        .show(ui, |ui| {
                            ui.set_min_height(ui.available_height());
                            show_sidebar(ui, &mut self.state);
                        });
                });
        }

        // Release transient buffers and unused sticker textures if sidebar (or prior logic) changed tab.
        self.handle_tab_transition(ctx);

        // Main Content Area with Craft-style Floating Pill Toolbar inside right canvas
        egui::CentralPanel::default()
            .frame(
                Frame::none()
                    .fill(p.bg)
                    .inner_margin(Margin {
                        left: 20.0,
                        right: 20.0,
                        top: 8.0,
                        bottom: 10.0,
                    }),
            )
            .show(ctx, |ui| {
                components::topbar::show(ui, &mut self.state);
                ui.add_space(6.0);

                match self.state.active_tab {
                    AppTab::Dashboard => views::dashboard::show(ui, &mut self.state),
                    AppTab::Eisenhower => views::eisenhower::show(ui, &mut self.state),
                    AppTab::Pomodoro => views::pomodoro::show(ui, &mut self.state),
                    AppTab::DailyNotes => views::daily_notes::show(ui, &mut self.state),
                    AppTab::Subjects => views::subjects::show(ui, &mut self.state),
                    AppTab::Files => views::files::show(ui, &mut self.state),
                    AppTab::ExamPrep => views::exam_prep::show(ui, &mut self.state),
                    AppTab::SchoolPortal => views::school_portal::show(ui, &mut self.state),
                    AppTab::Settings => views::settings::show(ui, &mut self.state),
                }
            });

        // If a view button switched tabs mid-frame, clean up immediately and request a repaint.
        if self.handle_tab_transition(ctx) {
            ctx.request_repaint();
        }

        // Global Modals
        show_quick_add_modal(ctx, &mut self.state);
        views::eisenhower::show_task_info_modal(ctx, &mut self.state);
        if self.state.active_tab != AppTab::Eisenhower {
            views::eisenhower::show_edit_task_modal(ctx, &mut self.state, false);
        }
        show_pomodoro_completion_modal(ctx, &mut self.state);
        show_unsaved_close_modal(ctx, &mut self.state);

        // Toast notifications overlay
        self.state.toasts.show(ctx);
    }
}

impl eframe::App for CorgiApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.render_ui(ctx);
    }

    fn raw_input_hook(&mut self, _ctx: &egui::Context, raw_input: &mut egui::RawInput) {
        // Narrower font/texture atlas => less CPU+GPU memory (stickers are <=224px).
        raw_input.max_texture_side = Some(raw_input.max_texture_side.unwrap_or(1024).min(1024));
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        if !self.state.allow_close_with_unsaved {
            let _ = self.state.flush_dirty_note();
        }
    }
}

fn show_sidebar(ui: &mut egui::Ui, state: &mut AppState) {
    let p = Palette::of(ui.ctx());
    let m = UiMetrics::of(ui.ctx());

    // Brand header styled after Craft's workspace row ("Mei's Space" + collapse icon)
    ui.horizontal(|ui| {
        ui.add_space(4.0);
        show_sticker(ui, StickerKind::Avatar, 28.0);
        ui.add_space(6.0);
        ui.label(
            RichText::new("Loafy")
                .font(font_semibold(m.font_md))
                .color(p.text_strong),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui
                .add(
                    ActionButton::ghost("")
                        .icon(icons::ARROW_LEFT)
                        .size(ButtonSize::Small),
                )
                .on_hover_text("Thu gọn thanh bên")
                .clicked()
            {
                state.zen_mode = true;
            }
        });
    });

    ui.add_space(14.0);

    let groups: [(Option<&str>, &[AppTab]); 3] = [
        (
            None,
            &[
                AppTab::Dashboard,
                AppTab::Eisenhower,
                AppTab::Pomodoro,
                AppTab::DailyNotes,
                AppTab::ExamPrep,
            ],
        ),
        (
            Some("Quản lý"),
            &[AppTab::Subjects, AppTab::Files, AppTab::SchoolPortal],
        ),
        (Some("Hệ thống"), &[AppTab::Settings]),
    ];

    egui::ScrollArea::vertical()
        .id_salt("corgi_sidebar_scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 2.0;

            for (g_idx, (group_name, tabs)) in groups.iter().enumerate() {
                if g_idx > 0 {
                    ui.add_space(14.0);
                }
                if let Some(title) = group_name {
                    ui.horizontal(|ui| {
                        ui.add_space(10.0);
                        ui.label(
                            RichText::new(*title)
                                .font(font_semibold(m.font_xs))
                                .color(p.text_muted),
                        );
                    });
                    ui.add_space(4.0);
                }

                for &tab in *tabs {
                    let selected = state.active_tab == tab;
                    let w = ui.available_width();
                    let h = 38.0;
                    let (rect, resp) =
                        ui.allocate_exact_size(Vec2::new(w, h), egui::Sense::click());
                    if resp.hovered() {
                        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                    }

                    if selected {
                        let sel_fill = if p.is_dark { p.selected_bg } else { p.card };
                        ui.painter().rect_filled(rect, Rounding::same(10.0), sel_fill);
                        ui.painter().rect_stroke(
                            rect,
                            Rounding::same(10.0),
                            Stroke::new(1.0_f32, p.border),
                        );
                    } else if resp.hovered() {
                        ui.painter()
                            .rect_filled(rect, Rounding::same(10.0), p.surface_alt);
                    }

                    let fg = if selected { p.text_strong } else { p.text };
                    let font_id = if selected {
                        font_semibold(m.font_sm)
                    } else {
                        egui::FontId::proportional(m.font_sm)
                    };
                    let icon_g = ui.painter().layout_no_wrap(
                        tab.icon().to_string(),
                        font_icon(m.font_ct + 1.0),
                        if selected { p.primary } else { p.text_muted },
                    );
                    let ix = rect.min.x + 12.0;
                    ui.painter().galley(
                        egui::pos2(ix, rect.center().y - icon_g.size().y * 0.5),
                        icon_g,
                        if selected { p.primary } else { p.text_muted },
                    );
                    let galley =
                        ui.painter()
                            .layout_no_wrap(tab.label().to_string(), font_id, fg);
                    ui.painter().galley(
                        egui::pos2(ix + 28.0, rect.center().y - galley.size().y * 0.5),
                        galley,
                        fg,
                    );

                    if resp.clicked() {
                        state.active_tab = tab;
                    }
                }
            }
        });
}

fn show_quick_add_modal(ctx: &egui::Context, state: &mut AppState) {
    if !state.quick_add.open {
        return;
    }

    if let Some(picker) = state.quick_add.file_picker.as_ref() {
        if let Some(picked) = picker.try_take() {
            state.quick_add.file_picker = None;
            for path in picked {
                if !state.quick_add.attachments.contains(&path) {
                    state.quick_add.attachments.push(path);
                }
            }
        }
    }

    let dropped_paths: Vec<std::path::PathBuf> = ctx.input(|i| {
        i.raw
            .dropped_files
            .iter()
            .filter_map(|df| df.path.clone())
            .collect()
    });
    if !dropped_paths.is_empty() {
        for path in dropped_paths {
            if !state.quick_add.attachments.contains(&path) {
                state.quick_add.attachments.push(path);
            }
        }
    }

    let p = Palette::of(ctx);
    let m = UiMetrics::of(ctx);
    let mut open = state.quick_add.open;
    let mut submit = false;
    let mut cancel = false;
    let mut pick_files_clicked = false;
    let mut remove_att_idx: Option<usize> = None;

    Modal::new("corgi_quick_add_modal", &mut open)
        .heading("Thêm việc")
        .subtitle("Mở nhanh bằng ⌘K")
        .max_width(480.0)
        .show(ctx, |ui| {
            ui.label(RichText::new("Tên công việc").size(m.font_sm).color(p.text_muted));
            let title_resp = ui.add(
                egui::TextEdit::singleline(&mut state.quick_add.title)
                    .font(egui::FontId::proportional(m.font_sm))
                    .hint_text("Ví dụ: Ôn chương 4 Giải tích...")
                    .margin(Margin::symmetric(10.0, 6.0))
                    .vertical_align(egui::Align::Center)
                    .min_size(Vec2::new(0.0, 30.0))
                    .desired_width(f32::INFINITY),
            );
            if state.quick_add.focus_requested {
                title_resp.request_focus();
                state.quick_add.focus_requested = false;
            }
            if title_resp.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                submit = true;
            }

            ui.add_space(8.0);
            ui.label(
                RichText::new("Mức độ ưu tiên")
                    .size(m.font_sm)
                    .color(p.text_muted),
            );
            ui.horizontal_wrapped(|ui| {
                for (q, label) in [
                    (EisenhowerQuadrant::Q1, "Làm ngay (Q1)"),
                    (EisenhowerQuadrant::Q2, "Lên lịch (Q2)"),
                    (EisenhowerQuadrant::Q3, "Nhờ hỗ trợ (Q3)"),
                    (EisenhowerQuadrant::Q4, "Để sau (Q4)"),
                ] {
                    let active = state.quick_add.quadrant == q;
                    let q_color = p.quadrant_color(q.as_number());
                    let btn = egui::Button::new(
                        RichText::new(label)
                            .size(m.font_xs)
                            .color(if active { p.on_primary } else { p.text }),
                    )
                    .fill(if active { q_color } else { p.surface_alt })
                    .min_size(Vec2::new(0.0, 32.0))
                    .rounding(Rounding::same(m.radius_sm));
                    if ui.add(btn).clicked() {
                        state.quick_add.quadrant = q;
                    }
                }
            });

            ui.add_space(8.0);
            ui.label(
                RichText::new("Hạn chót")
                    .size(m.font_sm)
                    .color(p.text_muted),
            );
            ui.horizontal(|ui| {
                let dl_resp = ui.add(
                    egui::TextEdit::singleline(&mut state.quick_add.deadline_str)
                        .font(egui::FontId::proportional(m.font_sm))
                        .hint_text("30/11/2026")
                        .margin(Margin::symmetric(10.0, 6.0))
                        .vertical_align(egui::Align::Center)
                        .min_size(Vec2::new(0.0, 30.0))
                        .desired_width(150.0),
                );
                if dl_resp.changed() {
                    state.quick_add.deadline_error = None;
                }
                if ui
                    .add(
                        ActionButton::secondary(if state.quick_add.date_picker_open {
                            "Đóng lịch"
                        } else {
                            "Chọn ngày"
                        })
                        .size(ButtonSize::Small),
                    )
                    .clicked()
                {
                    state.quick_add.date_picker_open = !state.quick_add.date_picker_open;
                }
                if !state.quick_add.deadline_str.trim().is_empty()
                    && ui
                        .add(ActionButton::ghost("Xóa hạn").size(ButtonSize::Small))
                        .clicked()
                {
                    state.quick_add.deadline_str.clear();
                    state.quick_add.deadline_error = None;
                }
            });

            if let Some(ref err) = state.quick_add.deadline_error {
                ui.add_space(4.0);
                ui.label(RichText::new(err).size(m.font_xs).color(p.danger));
            } else if !state.quick_add.deadline_str.trim().is_empty() {
                if let Ok(Some(ms)) = AppState::parse_deadline_input(&state.quick_add.deadline_str) {
                    let formatted = AppState::format_deadline_input(Some(ms));
                    ui.add_space(2.0);
                    ui.label(
                        RichText::new(format!("Sẽ lưu hạn: {formatted} (23:59)"))
                            .size(m.font_xs)
                            .color(p.text_muted),
                    );
                }
            }

            if state.quick_add.date_picker_open {
                ui.add_space(6.0);
                let today = Local::now().date_naive();
                let selected = AppState::parse_deadline_input(&state.quick_add.deadline_str)
                    .ok()
                    .flatten()
                    .and_then(chrono::DateTime::from_timestamp_millis)
                    .map(|dt| dt.with_timezone(&Local).date_naive())
                    .unwrap_or(today);
                if let Some(picked) = MiniCalendar::new(&mut state.quick_add.date_picker_month, selected)
                    .today(today)
                    .show(ui)
                {
                    state.quick_add.deadline_str = picked.format("%d/%m/%Y").to_string();
                    state.quick_add.deadline_error = None;
                    state.quick_add.date_picker_open = false;
                }
            }

            ui.add_space(8.0);
            let details_label = if state.quick_add.show_details {
                "Ẩn chi tiết"
            } else {
                "Thêm chi tiết"
            };
            if ui
                .add(
                    ActionButton::ghost(details_label)
                        .icon(if state.quick_add.show_details {
                            icons::CHEVRON_DOWN
                        } else {
                            icons::CHEVRON_RIGHT
                        })
                        .size(ButtonSize::Small),
                )
                .clicked()
            {
                state.quick_add.show_details = !state.quick_add.show_details;
            }

            if state.quick_add.show_details {
                ui.add_space(6.0);
                ui.label(
                    RichText::new("Ghi chú (không bắt buộc)")
                        .size(m.font_sm)
                        .color(p.text_muted),
                );
                ui.add(
                    egui::TextEdit::multiline(&mut state.quick_add.description)
                        .font(egui::FontId::proportional(m.font_sm))
                        .margin(Margin::symmetric(10.0, 7.0))
                        .desired_rows(2)
                        .desired_width(f32::INFINITY)
                        .hint_text("Thêm chi tiết..."),
                );

                ui.add_space(8.0);
                ui.horizontal_wrapped(|ui| {
                    ui.vertical(|ui| {
                        ui.label(
                            RichText::new("Dự kiến phiên tập trung")
                                .size(m.font_sm)
                                .color(p.text_muted),
                        );
                        ui.add(
                            egui::DragValue::new(&mut state.quick_add.est_pomodoros)
                                .range(0..=20)
                                .suffix(" phiên"),
                        );
                    });

                    if !state.workspace.subjects.is_empty() {
                        ui.add_space(16.0);
                        ui.vertical(|ui| {
                            ui.label(
                                RichText::new("Môn học")
                                    .size(m.font_sm)
                                    .color(p.text_muted),
                            );
                            let selected_label = state
                                .quick_add
                                .subject_id
                                .as_deref()
                                .and_then(|sid| {
                                    state.workspace.subjects.iter().find(|s| s.id == sid)
                                })
                                .map(|s| s.name.as_str())
                                .unwrap_or("Không gắn môn");

                            egui::ComboBox::from_id_salt("quick_add_subject_combo")
                                .selected_text(selected_label)
                                .width(220.0)
                                .show_ui(ui, |ui| {
                                    ui.selectable_value(
                                        &mut state.quick_add.subject_id,
                                        None,
                                        "Không gắn môn",
                                    );
                                    for subj in &state.workspace.subjects {
                                        ui.selectable_value(
                                            &mut state.quick_add.subject_id,
                                            Some(subj.id.clone()),
                                            &subj.name,
                                        );
                                    }
                                });
                        });
                    }
                });
            }

            ui.add_space(8.0);
            let hovering_files = ctx.input(|i| !i.raw.hovered_files.is_empty());
            let pointer_pos = ctx.pointer_latest_pos();
            let hovering_drop = hovering_files
                && match (pointer_pos, state.quick_add.drop_zone_rect) {
                    (Some(pos), Some(r)) => r.contains(pos),
                    _ => false,
                };
            let drop_resp = egui::Frame::none()
                .fill(if hovering_drop {
                    corgi_ui::blend_opaque(p.surface, p.primary, if p.is_dark { 0.18 } else { 0.12 })
                } else {
                    p.surface
                })
                .stroke(egui::Stroke::new(
                    if hovering_drop { 1.8_f32 } else { 1.0_f32 },
                    if hovering_drop { p.primary } else { p.border },
                ))
                .rounding(egui::Rounding::same(m.radius_md))
                .inner_margin(egui::Margin::same(10.0))
                .show(ui, |ui| {
                    ui.set_min_width(ui.available_width());
                    ui.horizontal(|ui| {
                        icons::icon_label(ui, icons::UPLOAD, m.font_md, p.primary);
                        ui.label(
                            RichText::new("Đính kèm tệp")
                                .size(m.font_sm)
                                .color(p.text_strong)
                                .strong(),
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            let picking = state.quick_add.file_picker.is_some();
                            if ui
                                .add(
                                    ActionButton::secondary(if picking {
                                        "Đang mở..."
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
                        });
                    });
                    ui.label(
                        RichText::new(if hovering_drop {
                            "Thả tệp vào đây để đính kèm vào công việc..."
                        } else {
                            "Kéo thả tài liệu vào đây hoặc bấm Chọn tệp."
                        })
                        .size(m.font_xs)
                        .color(if hovering_drop { p.primary } else { p.text_muted }),
                    );
                    if !state.quick_add.attachments.is_empty() {
                        ui.add_space(6.0);
                        for (idx, path) in state.quick_add.attachments.iter().enumerate() {
                            let fname = path
                                .file_name()
                                .and_then(|s| s.to_str())
                                .unwrap_or("Tệp");
                            ui.horizontal(|ui| {
                                ui.label(
                                    RichText::new(format!("• {fname}"))
                                        .size(m.font_xs)
                                        .color(p.text),
                                );
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        if ui
                                            .add(
                                                ActionButton::ghost("")
                                                    .icon(icons::CLOSE)
                                                    .size(ButtonSize::Small),
                                            )
                                            .clicked()
                                        {
                                            remove_att_idx = Some(idx);
                                        }
                                    },
                                );
                            });
                        }
                    }
                });
            state.quick_add.drop_zone_rect = Some(drop_resp.response.rect);

            ui.add_space(12.0);
            ui.horizontal(|ui| {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui
                        .add(ActionButton::primary("Thêm việc").icon(icons::PLUS))
                        .clicked()
                    {
                        submit = true;
                    }
                    if ui.add(ActionButton::secondary("Hủy")).clicked() {
                        cancel = true;
                    }
                });
            });
        });

    if let Some(idx) = remove_att_idx {
        if idx < state.quick_add.attachments.len() {
            state.quick_add.attachments.remove(idx);
        }
    }

    if pick_files_clicked && state.quick_add.file_picker.is_none() {
        state.quick_add.file_picker = Some(crate::views::study_state::PendingFilePicker::spawn(
            ctx,
            "Chọn tệp đính kèm cho công việc",
        ));
    }

    if cancel {
        state.quick_add.deadline_error = None;
        state.quick_add.date_picker_open = false;
        state.quick_add.attachments.clear();
        state.quick_add.file_picker = None;
        open = false;
    }

    if submit {
        let title = state.quick_add.title.trim().to_string();
        if title.is_empty() {
            state.toasts.warning("Vui lòng nhập tiêu đề công việc.");
        } else {
            match AppState::parse_deadline_input(&state.quick_add.deadline_str) {
                Err(err_msg) => {
                    state.quick_add.deadline_error = Some(err_msg);
                }
                Ok(parsed_deadline) => {
                    let mut task = Task::new(title.clone(), state.quick_add.quadrant);
                    task.description = state.quick_add.description.trim().to_string();
                    task.subject_id = state.quick_add.subject_id.clone();
                    task.deadline = parsed_deadline;
                    task.pomodoros_estimated = state.quick_add.est_pomodoros;

                    let pending_files = std::mem::take(&mut state.quick_add.attachments);
                    for path in pending_files {
                        if let Ok(att) =
                            corgi_core::Workspace::make_path_only_task_attachment(&path)
                        {
                            task.attachments.push(att);
                        }
                    }

                    state.workspace.tasks.push(task);
                    state.workspace.revisions.tasks =
                        state.workspace.revisions.tasks.wrapping_add(1);
                    if let Err(err) = state.workspace.save_tasks() {
                        state
                            .toasts
                            .error("Không thể lưu công việc", Some(err.to_string()));
                    } else {
                        state.toasts.success(format!("Đã thêm: {title}"));
                    }

                    state.quick_add.title.clear();
                    state.quick_add.description.clear();
                    state.quick_add.deadline_str.clear();
                    state.quick_add.deadline_error = None;
                    state.quick_add.date_picker_open = false;
                    state.quick_add.file_picker = None;
                    state.quick_add.est_pomodoros = 1;
                    open = false;
                }
            }
        }
    }

    state.quick_add.open = open;
}

fn show_pomodoro_completion_modal(ctx: &egui::Context, state: &mut AppState) {
    if !state.pomodoro.completion_modal_open {
        return;
    }

    let p = Palette::of(ctx);
    let m = UiMetrics::of(ctx);
    let mut open = state.pomodoro.completion_modal_open;

    let task_id = state.pomodoro.completed_task_id.clone();
    let task_info = task_id.as_deref().and_then(|tid| {
        state
            .workspace
            .tasks
            .iter()
            .find(|t| t.id == tid)
            .map(|t| (t.title.clone(), t.pomodoros_spent, t.pomodoros_estimated))
    });

    let mut action: Option<u8> = None;

    Modal::new("corgi_pomo_completion_modal", &mut open)
        .heading("Xong một phiên tập trung!")
        .subtitle("Chọn bước tiếp theo")
        .max_width(440.0)
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                show_sticker(ui, StickerKind::Avatar, 52.0);
                ui.add_space(8.0);
                if let Some((title, spent, est)) = &task_info {
                    ui.vertical(|ui| {
                        ui.label(
                            RichText::new(title)
                                .size(m.font_ct)
                                .color(p.text_strong)
                                .strong(),
                        );
                        ui.add_space(2.0);
                        let est_str = if *est > 0 {
                            format!("Đã học {spent}/{est} phiên")
                        } else {
                            format!("Đã học {spent} phiên")
                        };
                        ui.label(RichText::new(est_str).size(m.font_sm).color(p.text_muted));
                    });
                } else {
                    ui.label(
                        RichText::new("Nghỉ ngơi chút rồi làm tiếp nhé.")
                            .size(m.font_md)
                            .color(p.text),
                    );
                }
            });
            ui.add_space(14.0);

            ui.vertical_centered_justified(|ui| {
                ui.spacing_mut().item_spacing.y = 8.0;

                if ui
                    .add(
                        ActionButton::primary("Đánh dấu xong việc")
                            .icon(icons::CHECK_CIRCLE)
                            .size(ButtonSize::Large)
                            .full_width(true),
                    )
                    .clicked()
                {
                    action = Some(1);
                }

                if ui
                    .add(
                        ActionButton::secondary("Học thêm 1 phiên")
                            .icon(icons::PLAY)
                            .size(ButtonSize::Large)
                            .full_width(true),
                    )
                    .clicked()
                {
                    action = Some(2);
                }

                if ui
                    .add(
                        ActionButton::ghost("Nghỉ ngắn")
                            .size(ButtonSize::Medium)
                            .full_width(true),
                    )
                    .clicked()
                {
                    action = Some(3);
                }
            });
        });

    match action {
        Some(1) => {
            if let Some(tid) = task_id {
                let completed_title = state
                    .workspace
                    .tasks
                    .iter_mut()
                    .find(|t| t.id == tid)
                    .map(|task| {
                        task.set_completed(true, now_ms());
                        task.title.clone()
                    });
                if let Some(title) = completed_title {
                    state.workspace.revisions.tasks =
                        state.workspace.revisions.tasks.wrapping_add(1);
                    let _ = state.workspace.save_tasks();
                    state.toasts.success(format!("Đã hoàn thành: {title}"));
                }
            }
            state.pomodoro.linked_task_id = None;
            state
                .pomodoro
                .set_mode(&state.workspace.settings, PomodoroSessionKind::ShortBreak);
            open = false;
        }
        Some(2) => {
            if let Some(tid) = task_id {
                state.start_pomodoro_for_task(tid);
            } else {
                state
                    .pomodoro
                    .set_mode(&state.workspace.settings, PomodoroSessionKind::Work);
                state.start_or_resume_pomodoro();
            }
            open = false;
        }
        Some(3) => {
            let cycles_target = state
                .workspace
                .settings
                .pomodoro_cycles_before_long_break
                .max(1);
            #[allow(unknown_lints, clippy::manual_is_multiple_of)]
            let break_mode = if state.pomodoro.completed_work_cycles % cycles_target == 0 {
                PomodoroSessionKind::LongBreak
            } else {
                PomodoroSessionKind::ShortBreak
            };
            state
                .pomodoro
                .set_mode(&state.workspace.settings, break_mode);
            state.start_or_resume_pomodoro();
            open = false;
        }
        _ => {}
    }

    state.pomodoro.completion_modal_open = open;
    if !open {
        state.pomodoro.completed_task_id = None;
    }
}

fn show_unsaved_close_modal(ctx: &egui::Context, state: &mut AppState) {
    if !state.close_confirm_open {
        return;
    }

    let p = Palette::of(ctx);
    let m = UiMetrics::of(ctx);
    let mut open = state.close_confirm_open;
    let mut choice: Option<u8> = None;

    Modal::new("corgi_unsaved_close_modal", &mut open)
        .heading("Chưa lưu được ghi chú")
        .subtitle("Bản nháp hiện tại chưa thể ghi xuống đĩa. Bạn muốn làm gì trước khi thoát?")
        .max_width(440.0)
        .show(ctx, |ui| {
            if let Some(ref err) = state.close_confirm_error {
                ui.label(
                    RichText::new(format!("Chi tiết lỗi: {err}"))
                        .size(m.font_sm)
                        .color(p.danger),
                );
                ui.add_space(10.0);
            }
            ui.horizontal_wrapped(|ui| {
                if ui
                    .add(ActionButton::primary("Thử lại").icon(icons::SAVE))
                    .clicked()
                {
                    choice = Some(1);
                }
                if ui.add(ActionButton::secondary("Hủy thoát")).clicked() {
                    choice = Some(2);
                }
                if ui.add(ActionButton::danger("Thoát không lưu")).clicked() {
                    choice = Some(3);
                }
            });
        });

    match choice {
        Some(1) => {
            if state.flush_dirty_note() {
                state.close_confirm_open = false;
                state.close_confirm_error = None;
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            } else {
                state.close_confirm_error = state.study.notes.last_save_error.clone();
            }
        }
        Some(2) => {
            state.close_confirm_open = false;
        }
        Some(3) => {
            state.allow_close_with_unsaved = true;
            state.close_confirm_open = false;
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
        _ => {
            state.close_confirm_open = open;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::{EisenhowerViewState, PomodoroState, QuickAddState};
    use crate::views::study_state::StudyViewsState;
    use corgi_core::{Subject, Workspace};
    use corgi_ui::ToastManager;

    #[test]
    fn headless_smoke_test_render_all_nine_tabs_without_panic() {
        let tmp = std::env::temp_dir().join(format!(
            "corgi_app_headless_9_tabs_{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&tmp);
        let mut ws = Workspace::load(&tmp).expect("temp workspace");
        ws.subjects.push(Subject::new(
            "Toán rời rạc",
            "#4A7C59",
            Some("Học kỳ 1".to_string()),
        ));
        ws.tasks.push(Task::new("Làm bài tập", EisenhowerQuadrant::Q1));

        let ctx = egui::Context::default();
        ctx.options_mut(|o| {
            o.reduce_texture_memory = true;
        });
        corgi_ui::install_fonts_and_theme_with_scheme(
            &ctx,
            core_to_ui_theme(ws.settings.theme),
            core_to_ui_scheme(ws.settings.color_scheme),
            1.0,
        );

        let pomodoro = PomodoroState::from_settings(&ws.settings);
        let state = AppState {
            workspace: ws,
            toasts: ToastManager::new(),
            active_tab: AppTab::Dashboard,
            zen_mode: false,
            selected_subject_id: None,
            study: StudyViewsState::default(),
            pomodoro,
            eisenhower: EisenhowerViewState::default(),
            viewing_task_id: None,
            quick_add: QuickAddState::default(),
            editing_sticky_id: None,
            close_confirm_open: false,
            close_confirm_error: None,
            allow_close_with_unsaved: false,
            theme_refresh_requested: false,
        };

        let mut app = CorgiApp {
            state,
            did_initial_maximize: true,
            last_active_tab: AppTab::Dashboard,
        };

        let all_tabs = [
            AppTab::Dashboard,
            AppTab::Eisenhower,
            AppTab::Pomodoro,
            AppTab::DailyNotes,
            AppTab::Subjects,
            AppTab::Files,
            AppTab::ExamPrep,
            AppTab::SchoolPortal,
            AppTab::Settings,
        ];

        let raw_input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(1280.0, 800.0),
            )),
            ..Default::default()
        };

        for tab in all_tabs {
            app.state.active_tab = tab;
            let _ = ctx.run(raw_input.clone(), |ctx| {
                app.render_ui(ctx);
            });
            assert_eq!(app.last_active_tab, tab);
        }

        let _ = std::fs::remove_dir_all(&tmp);
    }
}
