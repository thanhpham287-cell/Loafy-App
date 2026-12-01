//! Pill `Badge`, `Tag`, and Eisenhower `QuadrantBadge` widgets.

use egui::{
    Color32, FontId, Pos2, Response, RichText, Rounding, Sense, Stroke, Ui, Vec2, Widget,
};

use crate::icons;
use crate::metrics::{font_icon, UiMetrics};
use crate::palette::{blend_opaque, ensure_contrast, with_alpha, Palette};

/// Semantic color tone for [`Badge`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum BadgeTone {
    /// Primary theme accent (Matcha / Amber).
    Primary,
    /// Positive / completed state.
    Success,
    /// Caution / due soon state.
    Warning,
    /// Urgent / error / overdue state.
    Danger,
    /// Informational accent.
    Info,
    /// Neutral muted pill.
    Neutral,
    /// Explicit custom accent color.
    Custom(Color32),
}

impl BadgeTone {
    /// Resolve base accent color from the active [`Palette`].
    fn accent(self, p: &Palette) -> Color32 {
        match self {
            BadgeTone::Primary => p.primary,
            BadgeTone::Success => p.success,
            BadgeTone::Warning => p.warning,
            BadgeTone::Danger => p.danger,
            BadgeTone::Info => p.info,
            BadgeTone::Neutral => p.text_muted,
            BadgeTone::Custom(c) => c,
        }
    }

    /// Resolve opaque pill background color so parent card tints never wash out contrast.
    pub fn background(self, p: &Palette) -> Color32 {
        let accent = self.accent(p);
        let base = if p.is_dark { p.surface } else { p.card };
        let t = match self {
            BadgeTone::Neutral => {
                if p.is_dark {
                    0.16
                } else {
                    0.09
                }
            }
            _ => {
                if p.is_dark {
                    0.20
                } else {
                    0.13
                }
            }
        };
        blend_opaque(base, accent, t)
    }

    /// Resolve foreground color guaranteed to meet WCAG AA (`>= 4.5:1`) on `self.background(p)`.
    pub fn foreground(self, p: &Palette) -> Color32 {
        let bg = self.background(p);
        let raw_fg = self.accent(p);
        ensure_contrast(raw_fg, bg, p.text_strong, 4.5)
    }
}

/// Compact rounded pill badge for status labels, counts, and metadata.
#[must_use = "Add with `ui.add(...)`."]
pub struct Badge<'a> {
    text: &'a str,
    tone: BadgeTone,
    icon: Option<&'a str>,
    preserve_case: bool,
}

impl<'a> Badge<'a> {
    /// Create a neutral pill badge.
    pub fn new(text: &'a str) -> Self {
        Self {
            text,
            tone: BadgeTone::Neutral,
            icon: None,
            preserve_case: true,
        }
    }

    /// Set semantic tone.
    #[inline]
    pub fn tone(mut self, tone: BadgeTone) -> Self {
        self.tone = tone;
        self
    }

    /// Shorthand for `tone(BadgeTone::Custom(color))`.
    #[inline]
    pub fn color(mut self, color: Color32) -> Self {
        self.tone = BadgeTone::Custom(color);
        self
    }

    /// Prepend an optional icon glyph inside the pill.
    #[inline]
    pub fn icon(mut self, icon: &'a str) -> Self {
        self.icon = Some(icon);
        self
    }

    /// Uppercase the badge label (useful for status tags like `"DONE"`).
    #[inline]
    pub fn uppercase(mut self) -> Self {
        self.preserve_case = false;
        self
    }
}

impl Widget for Badge<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        let p = Palette::of(ui.ctx());
        let m = UiMetrics::of(ui.ctx());
        let fg = self.tone.foreground(&p);
        let bg = self.tone.background(&p);

        let label_str: String = if let Some(ic) = self.icon {
            if self.text.is_empty() {
                ic.to_owned()
            } else if self.preserve_case {
                format!("{ic} {}", self.text)
            } else {
                format!("{ic} {}", self.text.to_uppercase())
            }
        } else if self.preserve_case {
            self.text.to_owned()
        } else {
            self.text.to_uppercase()
        };

        let galley = ui.painter().layout_no_wrap(
            label_str,
            FontId::proportional(m.font_xs),
            fg,
        );

        let pad = Vec2::new(9.0, 3.5);
        let desired = galley.size() + pad * 2.0;
        let (rect, response) = ui.allocate_exact_size(desired, Sense::hover());

        if ui.is_rect_visible(rect) {
            let border = blend_opaque(bg, fg, 0.24);
            ui.painter()
                .rect(rect, Rounding::same(m.radius_pill), bg, Stroke::new(1.0_f32, border));
            let pos = Pos2::new(rect.min.x + pad.x, rect.center().y - galley.size().y * 0.5);
            ui.painter().galley(pos, galley, fg);
        }

        response
    }
}

/// Response returned by [`Tag::show`].
pub struct TagResponse {
    /// Underlying interaction response for the tag pill.
    pub response: Response,
    /// `true` if the user clicked the remove (`×`) affordance.
    pub removed: bool,
}

/// Interactive or removable pill tag (for subjects, note tags, filters).
#[must_use = "Call `.show(ui)` or `ui.add(...)`."]
pub struct Tag<'a> {
    text: &'a str,
    color: Option<Color32>,
    selected: bool,
    removable: bool,
}

impl<'a> Tag<'a> {
    /// Create a pill tag with label `text`.
    pub fn new(text: &'a str) -> Self {
        Self {
            text,
            color: None,
            selected: false,
            removable: false,
        }
    }

    /// Tint the tag with a custom accent color (e.g. subject color).
    #[inline]
    pub fn color(mut self, color: Color32) -> Self {
        self.color = Some(color);
        self
    }

    /// Highlight the tag as active/selected.
    #[inline]
    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }

    /// Show a clickable remove `✗` button inside the tag.
    #[inline]
    pub fn removable(mut self, removable: bool) -> Self {
        self.removable = removable;
        self
    }

    /// Render the tag and return [`TagResponse`].
    pub fn show(self, ui: &mut Ui) -> TagResponse {
        let p = Palette::of(ui.ctx());
        let m = UiMetrics::of(ui.ctx());
        let accent = self.color.unwrap_or(p.primary);

        let (bg, fg, stroke) = if self.selected {
            (accent, p.on_primary, Stroke::NONE)
        } else {
            let base = if p.is_dark { p.surface } else { p.card };
            let bg = blend_opaque(base, accent, if p.is_dark { 0.18 } else { 0.12 });
            let fg = ensure_contrast(accent, bg, p.text_strong, 4.5);
            (bg, fg, Stroke::new(1.0_f32, blend_opaque(bg, fg, 0.25)))
        };

        let mut removed = false;
        let frame_resp = egui::Frame::none()
            .fill(bg)
            .stroke(stroke)
            .rounding(Rounding::same(m.radius_pill))
            .inner_margin(egui::Margin::symmetric(9.0, 3.0))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    let lbl = ui.add(
                        egui::Label::new(
                            RichText::new(self.text).size(m.font_xs).color(fg),
                        )
                        .sense(Sense::click()),
                    );
                    if self.removable {
                        let x_resp = ui.add(
                            egui::Label::new(
                                RichText::new(icons::CLOSE)
                                    .font(font_icon(m.font_sm))
                                    .color(with_alpha(fg, 200)),
                            )
                            .sense(Sense::click()),
                        );
                        if x_resp.clicked() {
                            removed = true;
                        }
                    }
                    lbl
                })
                .inner
            });

        TagResponse {
            response: frame_resp.inner.union(frame_resp.response),
            removed,
        }
    }
}

impl Widget for Tag<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        self.show(ui).response
    }
}

/// Eisenhower Matrix quadrant pill badge (`Q1`..`Q4`).
#[must_use = "Add with `ui.add(...)`."]
pub struct QuadrantBadge {
    quadrant: u8,
    compact: bool,
}

impl QuadrantBadge {
    /// Create a badge for Eisenhower quadrant `1..=4`.
    pub fn new(quadrant: u8) -> Self {
        Self {
            quadrant: quadrant.clamp(1, 4),
            compact: false,
        }
    }

    /// Render short `"Q1"`..`"Q4"` text instead of `"Q1 · Do First"`.
    #[inline]
    pub fn compact(mut self, compact: bool) -> Self {
        self.compact = compact;
        self
    }

    /// Default label for each Eisenhower quadrant.
    pub const fn default_label(quadrant: u8, compact: bool) -> &'static str {
        if compact {
            match quadrant {
                1 => "Q1",
                2 => "Q2",
                3 => "Q3",
                _ => "Q4",
            }
        } else {
            match quadrant {
                1 => "Q1 · Do First",
                2 => "Q2 · Schedule",
                3 => "Q3 · Delegate",
                _ => "Q4 · Eliminate",
            }
        }
    }
}

impl Widget for QuadrantBadge {
    fn ui(self, ui: &mut Ui) -> Response {
        let p = Palette::of(ui.ctx());
        let color = p.quadrant_color(self.quadrant);
        let label = Self::default_label(self.quadrant, self.compact);
        ui.add(Badge::new(label).color(color))
    }
}
