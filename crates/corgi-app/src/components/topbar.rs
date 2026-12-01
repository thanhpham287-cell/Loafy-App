use corgi_core::ThemeMode;
use corgi_ui::{font_icon, font_semibold, icons, with_alpha, Palette, UiMetrics};
use egui::{epaint::Shadow, CursorIcon, Frame, Margin, RichText, Rounding, Sense, Stroke, Ui, Vec2};

use crate::state::{AppState, AppTab};

pub fn show(ui: &mut Ui, state: &mut AppState) {
    let p = Palette::of(ui.ctx());
    let m = UiMetrics::of(ui.ctx());
    let pill_shadow = Shadow {
        offset: egui::vec2(0.0, 2.0),
        blur: 10.0,
        spread: 0.0,
        color: with_alpha(egui::Color32::BLACK, if p.is_dark { 38 } else { 12 }),
    };

    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 10.0;

        // Craft-style circular `+` Quick Add button (dark circle in light mode, light circle in dark mode)
        let (plus_rect, plus_resp) =
            ui.allocate_exact_size(Vec2::splat(32.0), Sense::click());
        if plus_resp.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }
        let plus_fill = if plus_resp.hovered() {
            p.primary
        } else {
            p.text_strong
        };
        let plus_fg = if plus_resp.hovered() {
            p.on_primary
        } else {
            p.card
        };
        ui.painter()
            .circle_filled(plus_rect.center(), 16.0, plus_fill);
        ui.painter().text(
            plus_rect.center(),
            egui::Align2::CENTER_CENTER,
            icons::PLUS,
            font_icon(17.0),
            plus_fg,
        );
        if plus_resp
            .on_hover_text("Thêm việc nhanh (⌘K)")
            .clicked()
        {
            state.quick_add.open = true;
            state.quick_add.focus_requested = true;
        }

        // Reopen floating sidebar pill when collapsed (QA-01)
        if state.zen_mode {
            let reopen = Frame::none()
                .fill(p.card)
                .stroke(Stroke::new(1.0_f32, p.border))
                .rounding(Rounding::same(m.radius_pill))
                .inner_margin(Margin::symmetric(12.0, 5.0))
                .shadow(pill_shadow)
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;
                        icons::icon_label(ui, icons::MENU, m.font_md + 1.0, p.primary);
                        ui.label(
                            RichText::new("Mở thanh bên")
                                .font(font_semibold(m.font_sm))
                                .color(p.text_strong),
                        );
                    });
                });
            let hit = ui.interact(
                reopen.response.rect,
                ui.make_persistent_id("topbar_reopen_sidebar"),
                Sense::click(),
            );
            if hit.hovered() {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            }
            if hit
                .on_hover_text("Hiện lại thanh điều hướng bên trái")
                .clicked()
            {
                state.zen_mode = false;
            }
        }

        ui.label(
            RichText::new(state.active_tab.label())
                .font(font_semibold(m.font_ct))
                .color(p.text_strong),
        );

        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 8.0;

            // Floating Theme toggle pill
            let theme_tip = match state.workspace.settings.theme {
                ThemeMode::Light => "Giao diện Sáng (bấm để đổi)",
                ThemeMode::Dark => "Giao diện Tối (bấm để đổi)",
                ThemeMode::Auto => "Giao diện tự đổi 18h–6h (bấm để đổi)",
            };
            let theme_label = match state.workspace.settings.theme {
                ThemeMode::Light => "Sáng",
                ThemeMode::Dark => "Tối",
                ThemeMode::Auto => "Tự đổi",
            };
            let theme_pill = Frame::none()
                .fill(p.card)
                .stroke(Stroke::new(1.0_f32, p.border))
                .rounding(Rounding::same(m.radius_pill))
                .inner_margin(Margin::symmetric(12.0, 5.0))
                .shadow(pill_shadow)
                .show(ui, |ui| {
                    ui.label(
                        RichText::new(theme_label)
                            .font(font_semibold(m.font_sm))
                            .color(p.text_strong),
                    );
                });
            let theme_hit = ui.interact(
                theme_pill.response.rect,
                ui.make_persistent_id("topbar_theme_pill"),
                Sense::click(),
            );
            if theme_hit.hovered() {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            }
            if theme_hit.on_hover_text(theme_tip).clicked() {
                state.cycle_theme_mode();
            }

            // Floating Mini Pomodoro timer pill
            let pomo_color = if state.pomodoro.running {
                p.primary
            } else {
                p.text_strong
            };
            Frame::none()
                .fill(if state.pomodoro.running {
                    p.selected_bg
                } else {
                    p.card
                })
                .stroke(Stroke::new(
                    1.0_f32,
                    if state.pomodoro.running {
                        p.primary
                    } else {
                        p.border
                    },
                ))
                .rounding(Rounding::same(m.radius_pill))
                .inner_margin(Margin::symmetric(12.0, 5.0))
                .shadow(pill_shadow)
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;

                        let toggle_icon = if state.pomodoro.running {
                            icons::PAUSE
                        } else {
                            icons::PLAY
                        };
                        if ui
                            .add(
                                egui::Button::new(
                                    RichText::new(toggle_icon)
                                        .font(font_icon(m.font_md))
                                        .color(pomo_color),
                                )
                                .frame(false),
                            )
                            .on_hover_text(if state.pomodoro.running {
                                "Tạm dừng"
                            } else {
                                "Bắt đầu tập trung"
                            })
                            .clicked()
                        {
                            if state.pomodoro.running {
                                state.pause_pomodoro();
                            } else {
                                state.start_or_resume_pomodoro();
                            }
                        }

                        let time_resp = ui.add(
                            egui::Label::new(
                                RichText::new(state.pomodoro.formatted_remaining())
                                    .monospace()
                                    .size(m.font_sm)
                                    .color(pomo_color)
                                    .strong(),
                            )
                            .sense(egui::Sense::click()),
                        );
                        if time_resp
                            .on_hover_text("Mở màn hình Tập trung")
                            .clicked()
                        {
                            state.active_tab = AppTab::Pomodoro;
                        }
                    });
                });
        });
    });
}
