//! Crisp, well-padded action buttons inspired by modern desktop UI patterns.
//!
//! Provides four clear visual tiers (`Primary`, `Secondary`, `Ghost`, `Danger`)
//! and three size presets (`Small`, `Medium`, `Large`).

use egui::{
    pos2, vec2, Color32, CursorIcon, FontId, Galley, Response, Sense, Stroke, TextWrapMode, Ui,
    Vec2, Widget, WidgetText,
};
use std::sync::Arc;

use crate::metrics::{font_icon, semibold_family, UiMetrics};
use crate::palette::{with_alpha, Palette};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum ButtonVariant {
    Primary,
    #[default]
    Secondary,
    Ghost,
    Danger,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum ButtonSize {
    Small,
    #[default]
    Medium,
    Large,
}

impl ButtonSize {
    fn padding(self) -> Vec2 {
        match self {
            ButtonSize::Small => vec2(10.0, 5.0),
            ButtonSize::Medium => vec2(14.0, 7.0),
            ButtonSize::Large => vec2(18.0, 9.0),
        }
    }

    fn min_height(self, m: &UiMetrics) -> f32 {
        match self {
            ButtonSize::Small => (28.0 * m.font_scale).max(26.0),
            ButtonSize::Medium => (34.0 * m.font_scale).max(32.0),
            ButtonSize::Large => (40.0 * m.font_scale).max(38.0),
        }
    }

    fn font_size(self, m: &UiMetrics) -> f32 {
        match self {
            ButtonSize::Small => m.font_sm,
            ButtonSize::Medium => m.font_md,
            ButtonSize::Large => m.font_ct,
        }
    }
}

#[must_use = "Call `ui.add(...)` to render the button."]
pub struct ActionButton {
    label: WidgetText,
    icon: Option<String>,
    variant: ButtonVariant,
    size: ButtonSize,
    min_width: Option<f32>,
    full_width: bool,
    enabled: bool,
    active: bool,
}

impl ActionButton {
    pub fn primary(label: impl Into<WidgetText>) -> Self {
        Self::new(label).variant(ButtonVariant::Primary)
    }

    pub fn secondary(label: impl Into<WidgetText>) -> Self {
        Self::new(label).variant(ButtonVariant::Secondary)
    }

    pub fn ghost(label: impl Into<WidgetText>) -> Self {
        Self::new(label).variant(ButtonVariant::Ghost)
    }

    pub fn danger(label: impl Into<WidgetText>) -> Self {
        Self::new(label).variant(ButtonVariant::Danger)
    }

    pub fn new(label: impl Into<WidgetText>) -> Self {
        Self {
            label: label.into(),
            icon: None,
            variant: ButtonVariant::Secondary,
            size: ButtonSize::Medium,
            min_width: None,
            full_width: false,
            enabled: true,
            active: false,
        }
    }

    pub fn variant(mut self, variant: ButtonVariant) -> Self {
        self.variant = variant;
        self
    }

    pub fn size(mut self, size: ButtonSize) -> Self {
        self.size = size;
        self
    }

    pub fn icon(mut self, icon: impl Into<String>) -> Self {
        self.icon = Some(icon.into());
        self
    }

    pub fn min_width(mut self, width: f32) -> Self {
        self.min_width = Some(width);
        self
    }

    pub fn full_width(mut self, full: bool) -> Self {
        self.full_width = full;
        self
    }

    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    pub fn active(mut self, active: bool) -> Self {
        self.active = active;
        self
    }
}

impl Widget for ActionButton {
    fn ui(self, ui: &mut Ui) -> Response {
        let p = Palette::of(ui.ctx());
        let m = UiMetrics::of(ui.ctx());

        let font_size = self.size.font_size(&m);
        let pad = self.size.padding();
        let min_h = self.size.min_height(&m);

        let text_str = self.label.text().to_owned();
        let font_id = FontId::new(font_size, semibold_family());

        let icon_size = (font_size * 1.28).round();
        let icon_galley: Option<Arc<Galley>> = self.icon.as_ref().map(|ic| {
            ui.painter()
                .layout_no_wrap(ic.clone(), font_icon(icon_size), Color32::PLACEHOLDER)
        });
        let text_galley: Option<Arc<Galley>> = if text_str.is_empty() {
            None
        } else {
            let mut job = egui::text::LayoutJob::single_section(
                text_str,
                egui::TextFormat {
                    font_id,
                    color: Color32::PLACEHOLDER,
                    ..Default::default()
                },
            );
            job.wrap = egui::text::TextWrapping {
                max_width: f32::INFINITY,
                break_anywhere: false,
                overflow_character: None,
                ..Default::default()
            };
            Some(ui.fonts(|f| f.layout_job(job)))
        };

        let gap = if icon_galley.is_some() && text_galley.is_some() {
            7.0
        } else {
            0.0
        };
        let icon_w = icon_galley.as_ref().map_or(0.0, |g| g.size().x);
        let text_w = text_galley.as_ref().map_or(0.0, |g| g.size().x);
        let content_w = icon_w + gap + text_w;

        let mut desired_w = content_w + pad.x * 2.0;
        if let Some(mw) = self.min_width {
            desired_w = desired_w.max(mw);
        }
        if self.full_width {
            desired_w = desired_w.max(ui.available_width());
        }
        if icon_galley.is_some() && text_galley.is_none() && self.min_width.is_none() {
            desired_w = desired_w.max(min_h);
        }

        let sense = if self.enabled {
            Sense::click()
        } else {
            Sense::hover()
        };
        let (rect, response) = ui.allocate_exact_size(vec2(desired_w, min_h), sense);
        if self.enabled && response.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }

        if ui.is_rect_visible(rect) {
            let hovered = self.enabled && response.hovered();
            let pressed = self.enabled && response.is_pointer_button_down_on();

            let (fill, stroke, fg) = match self.variant {
                ButtonVariant::Primary => {
                    let bg = if !self.enabled {
                        with_alpha(p.primary, 110)
                    } else if pressed {
                        p.primary_active
                    } else if hovered {
                        p.primary_hover
                    } else {
                        p.primary
                    };
                    (bg, Stroke::NONE, p.on_primary)
                }
                ButtonVariant::Secondary => {
                    let bg = if !self.enabled {
                        p.surface
                    } else if pressed || self.active {
                        p.selected_bg
                    } else if hovered {
                        p.surface_alt
                    } else {
                        p.card
                    };
                    let border_col = if self.active {
                        p.primary
                    } else if hovered && self.enabled {
                        p.border_strong
                    } else {
                        p.border
                    };
                    let fg = if !self.enabled {
                        p.text_faint
                    } else if self.active {
                        p.primary
                    } else {
                        p.text_strong
                    };
                    (bg, Stroke::new(1.0_f32, border_col), fg)
                }
                ButtonVariant::Ghost => {
                    let bg = if !self.enabled {
                        Color32::TRANSPARENT
                    } else if pressed || self.active {
                        p.selected_bg
                    } else if hovered {
                        p.surface_alt
                    } else {
                        Color32::TRANSPARENT
                    };
                    let fg = if !self.enabled {
                        p.text_faint
                    } else if self.active {
                        p.primary
                    } else {
                        p.text
                    };
                    (bg, Stroke::NONE, fg)
                }
                ButtonVariant::Danger => {
                    let bg = if !self.enabled {
                        with_alpha(p.danger, 90)
                    } else if pressed {
                        with_alpha(p.danger, 215)
                    } else if hovered {
                        p.danger
                    } else {
                        with_alpha(p.danger, if p.is_dark { 42 } else { 24 })
                    };
                    let fg = if !self.enabled {
                        p.text_faint
                    } else if hovered || pressed {
                        p.on_primary
                    } else {
                        p.danger
                    };
                    let border = if hovered || pressed {
                        Stroke::NONE
                    } else {
                        Stroke::new(1.0_f32, with_alpha(p.danger, 120))
                    };
                    (bg, border, fg)
                }
            };

            let rounding = egui::Rounding::same(m.radius_sm);
            ui.painter().rect_filled(rect, rounding, fill);
            if stroke != Stroke::NONE {
                ui.painter().rect_stroke(rect, rounding, stroke);
            }
            if self.enabled && response.has_focus() {
                ui.painter().rect_stroke(
                    rect.expand(1.0),
                    rounding,
                    Stroke::new(2.0_f32, p.focus),
                );
            }

            // Paint centered icon + text with foreground color
            let start_x = rect.center().x - content_w * 0.5;
            let mut cursor_x = start_x;
            if let Some(ig) = icon_galley {
                let icon_pos = pos2(cursor_x, rect.center().y - ig.size().y * 0.5);
                ui.painter().galley(icon_pos, ig, fg);
                cursor_x += icon_w + gap;
            }
            if let Some(tg) = text_galley {
                let text_pos = pos2(cursor_x, rect.center().y - tg.size().y * 0.5);
                ui.painter().galley(text_pos, tg, fg);
            }
        }

        let _ = TextWrapMode::Truncate;
        response
    }
}
