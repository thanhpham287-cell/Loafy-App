//! Soft elevated `Card` container and `StatCard` KPI widget.

use egui::{
    epaint::Shadow, Color32, Frame, InnerResponse, Margin, Response, RichText, Rounding, Sense,
    Stroke, Ui, Vec2, Widget, WidgetText,
};

use crate::metrics::{font_semibold, UiMetrics};
use crate::palette::{with_alpha, Palette};

/// Soft elevated rounded card container for grouping related content (Craft-inspired).
#[derive(Default)]
#[must_use = "Call `.show(ui, |ui| ...)` to render the card."]
pub struct Card {
    heading: Option<WidgetText>,
    subtitle: Option<WidgetText>,
    padding: Option<Margin>,
    fill: Option<Color32>,
    border_color: Option<Color32>,
    border_width: Option<f32>,
    heading_divider: bool,
    bordered: bool,
    elevated: bool,
    rounding: Option<Rounding>,
}

impl Card {
    /// Create a card with default theme padding (`20px`), soft `16px` corners, and 1px hairline border.
    pub fn new() -> Self {
        Self {
            heading: None,
            subtitle: None,
            padding: None,
            fill: None,
            border_color: None,
            border_width: None,
            heading_divider: false,
            bordered: true,
            elevated: true,
            rounding: None,
        }
    }

    /// Optional card heading rendered at the top.
    pub fn heading(mut self, heading: impl Into<WidgetText>) -> Self {
        self.heading = Some(heading.into());
        self
    }

    /// Optional muted subtitle rendered under the heading.
    pub fn subtitle(mut self, subtitle: impl Into<WidgetText>) -> Self {
        self.subtitle = Some(subtitle.into());
        self
    }

    /// Override inner padding margin.
    pub fn padding(mut self, margin: impl Into<Margin>) -> Self {
        self.padding = Some(margin.into());
        self
    }

    /// Override background fill color.
    pub fn fill(mut self, fill: Color32) -> Self {
        self.fill = Some(fill);
        self
    }

    /// Override border color.
    pub fn border_color(mut self, color: Color32) -> Self {
        self.border_color = Some(color);
        self
    }

    /// Apply Craft-style pastel outer frame (`2.5px` colored border + optional soft tint fill).
    pub fn craft_frame(mut self, border_color: Color32, tint_fill: Option<Color32>) -> Self {
        self.bordered = true;
        self.border_color = Some(border_color);
        self.border_width = Some(2.5);
        if let Some(fill) = tint_fill {
            self.fill = Some(fill);
        }
        self
    }

    /// Draw a subtle 1px hairline divider directly below the card heading/subtitle.
    pub fn heading_divider(mut self, show: bool) -> Self {
        self.heading_divider = show;
        self
    }

    /// Enable or disable the 1px border (default: `true`).
    pub fn bordered(mut self, bordered: bool) -> Self {
        self.bordered = bordered;
        self
    }

    /// Enable or disable soft elevation shadow (default: `true`).
    pub fn elevated(mut self, elevated: bool) -> Self {
        self.elevated = elevated;
        self
    }

    /// Override corner rounding.
    pub fn rounding(mut self, rounding: impl Into<Rounding>) -> Self {
        self.rounding = Some(rounding.into());
        self
    }

    /// Render the card and its body contents.
    pub fn show<R>(self, ui: &mut Ui, add_contents: impl FnOnce(&mut Ui) -> R) -> InnerResponse<R> {
        let p = Palette::of(ui.ctx());
        let m = UiMetrics::of(ui.ctx());

        let margin = self.padding.unwrap_or_else(|| m.card_margin());
        let rounding = self.rounding.unwrap_or_else(|| Rounding::same(m.radius_lg));
        let stroke = if self.bordered {
            Stroke::new(
                self.border_width.unwrap_or(1.0_f32),
                self.border_color.unwrap_or(p.border),
            )
        } else {
            Stroke::NONE
        };
        let shadow = if self.elevated {
            Shadow {
                offset: egui::vec2(0.0, 5.0),
                blur: 22.0,
                spread: 0.0,
                color: with_alpha(Color32::BLACK, if p.is_dark { 44 } else { 14 }),
            }
        } else {
            Shadow::NONE
        };

        let frame = Frame::none()
            .fill(self.fill.unwrap_or(p.card))
            .stroke(stroke)
            .rounding(rounding)
            .inner_margin(margin)
            .shadow(shadow);

        frame.show(ui, |ui| {
            if let Some(h) = self.heading {
                ui.label(
                    RichText::new(h.text())
                        .font(font_semibold(m.font_ct))
                        .color(p.text_strong),
                );
                if let Some(sub) = self.subtitle {
                    ui.add_space(2.0);
                    ui.label(RichText::new(sub.text()).size(m.font_sm).color(p.text_muted));
                }
                if self.heading_divider {
                    ui.add_space(m.space_sm);
                    ui.separator();
                    ui.add_space(m.space_sm);
                } else {
                    ui.add_space(m.space_sm);
                }
            } else if let Some(sub) = self.subtitle {
                ui.label(RichText::new(sub.text()).size(m.font_sm).color(p.text_muted));
                if self.heading_divider {
                    ui.add_space(m.space_sm);
                    ui.separator();
                    ui.add_space(m.space_sm);
                } else {
                    ui.add_space(m.space_sm);
                }
            }
            add_contents(ui)
        })
    }
}

/// Compact dashboard KPI / summary stat card.
#[must_use = "Add with `ui.add(...)`."]
pub struct StatCard<'a> {
    title: &'a str,
    value: &'a str,
    subtitle: Option<&'a str>,
    accent: Option<Color32>,
    icon: Option<&'a str>,
    width: Option<f32>,
    clickable: bool,
}

impl<'a> StatCard<'a> {
    /// Create a stat card with a title and primary metric value.
    pub fn new(title: &'a str, value: &'a str) -> Self {
        Self {
            title,
            value,
            subtitle: None,
            accent: None,
            icon: None,
            width: None,
            clickable: false,
        }
    }

    /// Set secondary descriptive subtitle (e.g. `"5 sessions today"`).
    #[inline]
    pub fn subtitle(mut self, subtitle: &'a str) -> Self {
        self.subtitle = Some(subtitle);
        self
    }

    /// Set the accent color for the top/left accent mark and value highlight.
    #[inline]
    pub fn accent(mut self, color: Color32) -> Self {
        self.accent = Some(color);
        self
    }

    /// Set an optional icon glyph rendered beside the title.
    #[inline]
    pub fn icon(mut self, icon: &'a str) -> Self {
        self.icon = Some(icon);
        self
    }

    /// Fix the minimum width of the stat card.
    #[inline]
    pub fn width(mut self, width: f32) -> Self {
        self.width = Some(width.max(80.0));
        self
    }

    /// Make this stat card clickable with subtle hover feedback.
    #[inline]
    pub fn clickable(mut self, clickable: bool) -> Self {
        self.clickable = clickable;
        self
    }
}

impl Widget for StatCard<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        let p = Palette::of(ui.ctx());
        let m = UiMetrics::of(ui.ctx());
        let accent = self.accent.unwrap_or(p.primary);

        let min_w = self.width.unwrap_or(0.0).min(ui.available_width());
        let frame = Frame::none()
            .fill(p.card)
            .stroke(Stroke::new(1.0_f32, p.border))
            .rounding(Rounding::same(m.radius_lg))
            .inner_margin(Margin::symmetric(m.card_padding, 14.0));

        let inner = frame.show(ui, |ui| {
            if min_w > 0.0 {
                ui.set_min_width((min_w - m.card_padding * 2.0).max(40.0));
            }
            ui.horizontal(|ui| {
                if let Some(ic) = self.icon {
                    let dot_size = Vec2::splat(22.0);
                    let (dot_rect, _) = ui.allocate_exact_size(dot_size, Sense::hover());
                    ui.painter().rect_filled(
                        dot_rect,
                        Rounding::same(6.0),
                        with_alpha(accent, if p.is_dark { 42 } else { 30 }),
                    );
                    ui.painter().text(
                        dot_rect.center(),
                        egui::Align2::CENTER_CENTER,
                        ic,
                        egui::FontId::proportional(m.font_sm),
                        accent,
                    );
                }
                ui.add(
                    egui::Label::new(
                        RichText::new(self.title)
                            .size(m.font_sm)
                            .color(p.text_muted),
                    )
                    .wrap(),
                );
            });

            ui.add_space(6.0);
            ui.label(
                RichText::new(self.value)
                    .font(font_semibold(m.font_xl))
                    .color(p.text_strong),
            );

            if let Some(sub) = self.subtitle {
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    let (dot_rect, _) =
                        ui.allocate_exact_size(Vec2::splat(7.0), Sense::hover());
                    ui.painter()
                        .circle_filled(dot_rect.center(), 3.0, accent);
                    ui.add(
                        egui::Label::new(RichText::new(sub).size(m.font_xs).color(p.text_muted))
                            .wrap(),
                    );
                });
            }
        });

        if self.clickable {
            let resp = ui.interact(
                inner.response.rect,
                inner.response.id.with("stat_click"),
                Sense::click(),
            );
            if resp.hovered() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                ui.painter().rect_stroke(
                    inner.response.rect,
                    Rounding::same(m.radius_lg),
                    Stroke::new(1.5_f32, accent),
                );
            }
            resp
        } else {
            inner.response
        }
    }
}
