//! Animated sliding toggle switch for boolean settings.

use egui::{pos2, vec2, Color32, CursorIcon, FontId, Response, Rounding, Sense, Stroke, Ui, Widget, WidgetText};

use crate::metrics::UiMetrics;
use crate::palette::{with_alpha, Palette};

#[must_use = "Call `ui.add(...)` to render the switch."]
pub struct Switch<'a> {
    state: &'a mut bool,
    label: WidgetText,
    hide_label: bool,
    enabled: bool,
}

impl<'a> Switch<'a> {
    pub fn new(state: &'a mut bool, label: impl Into<WidgetText>) -> Self {
        Self {
            state,
            label: label.into(),
            hide_label: false,
            enabled: true,
        }
    }

    pub fn hide_label(mut self) -> Self {
        self.hide_label = true;
        self
    }

    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }
}

impl Widget for Switch<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        let p = Palette::of(ui.ctx());
        let m = UiMetrics::of(ui.ctx());

        let track_w = 38.0_f32;
        let track_h = 22.0_f32;
        let knob_pad = 3.0_f32;
        let knob_r = (track_h - knob_pad * 2.0) * 0.5;
        let gap = 8.0_f32;

        let label_str = self.label.text().to_owned();
        let galley = (!self.hide_label && !label_str.is_empty()).then(|| {
            ui.painter()
                .layout_no_wrap(label_str, FontId::proportional(m.font_md), p.text)
        });

        let desired = match &galley {
            Some(g) => vec2(track_w + gap + g.size().x, track_h.max(g.size().y)),
            None => vec2(track_w, track_h),
        };

        let sense = if self.enabled {
            Sense::click()
        } else {
            Sense::hover()
        };
        let (rect, mut response) = ui.allocate_exact_size(desired, sense);
        if self.enabled && response.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }

        if self.enabled && response.clicked() {
            *self.state = !*self.state;
            response.mark_changed();
        }

        if ui.is_rect_visible(rect) {
            let t = ui.ctx().animate_bool_responsive(response.id, *self.state);

            let track_rect = egui::Rect::from_min_size(
                pos2(rect.min.x, rect.center().y - track_h * 0.5),
                vec2(track_w, track_h),
            );

            let off_bg = p.surface_alt;
            let on_bg = if self.enabled {
                p.primary
            } else {
                with_alpha(p.primary, 110)
            };
            let track_fill = lerp_color(off_bg, on_bg, t);

            let track_rounding = Rounding::same(track_h * 0.5);
            ui.painter().rect_filled(track_rect, track_rounding, track_fill);
            if !*self.state {
                ui.painter().rect_stroke(
                    track_rect,
                    track_rounding,
                    Stroke::new(
                        1.0_f32,
                        if response.hovered() && self.enabled {
                            p.border_strong
                        } else {
                            p.border
                        },
                    ),
                );
            }

            let knob_x_off = track_rect.min.x + knob_pad + knob_r;
            let knob_x_on = track_rect.max.x - knob_pad - knob_r;
            let knob_x = egui::lerp(knob_x_off..=knob_x_on, t);
            let knob_center = pos2(knob_x, track_rect.center().y);

            let knob_color = if *self.state {
                p.on_primary
            } else {
                Color32::WHITE
            };
            ui.painter().circle_filled(knob_center, knob_r, knob_color);

            if let Some(g) = galley {
                let text_pos = pos2(
                    track_rect.max.x + gap,
                    rect.center().y - g.size().y * 0.5,
                );
                let fg = if self.enabled { p.text } else { p.text_faint };
                ui.painter().galley(text_pos, g, fg);
            }
        }

        response
    }
}

fn lerp_color(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let mix = |x: u8, y: u8| -> u8 { ((x as f32) + ((y as f32) - (x as f32)) * t).round() as u8 };
    Color32::from_rgba_unmultiplied(
        mix(a.r(), b.r()),
        mix(a.g(), b.g()),
        mix(a.b(), b.b()),
        mix(a.a(), b.a()),
    )
}
