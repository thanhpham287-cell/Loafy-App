//! Layout spacing, typography scale, and corner-radius tokens for `corgi-ui`.

use egui::{Context, FontFamily, FontId, Id, Margin, RichText, Style, TextStyle, Ui, Vec2};

use crate::palette::Palette;
use crate::theme::{ICON_FAMILY_NAME, SEMIBOLD_FAMILY_NAME, SERIF_FAMILY_NAME};

/// Returns the `FontFamily` for crisp UI semibold headings, sidebar items, and buttons.
#[inline]
pub fn semibold_family() -> FontFamily {
    FontFamily::Name(SEMIBOLD_FAMILY_NAME.into())
}

/// Returns the `FontFamily` for Craft-style editorial serif titles.
#[inline]
pub fn serif_family() -> FontFamily {
    FontFamily::Name(SERIF_FAMILY_NAME.into())
}

/// Returns the dedicated `FontFamily` for embedded UI icons (`corgi-icons.ttf`).
#[inline]
pub fn icon_family() -> FontFamily {
    FontFamily::Name(ICON_FAMILY_NAME.into())
}

/// Builds a semibold [`FontId`] at `size`.
#[inline]
pub fn font_semibold(size: f32) -> FontId {
    FontId::new(size, semibold_family())
}

/// Builds an editorial serif [`FontId`] at `size`.
#[inline]
pub fn font_serif(size: f32) -> FontId {
    FontId::new(size, serif_family())
}

/// Builds a dedicated icon [`FontId`] at `size` (`L06`: immune to font-scale fallback shifts).
#[inline]
pub fn font_icon(size: f32) -> FontId {
    FontId::new(size, icon_family())
}

/// Spacing, typography, and rounding design tokens scaled by `font_scale`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct UiMetrics {
    /// User-configured font scaling multiplier (clamped to `0.75..=1.60`).
    pub font_scale: f32,

    // ── Typography ───────────────────────────────────────────────────────────
    /// Metadata / badge text size (`11.0 * scale`).
    pub font_xs: f32,
    /// Secondary caption text size (`12.5 * scale`).
    pub font_sm: f32,
    /// Default reading body size (`15.0 * scale`).
    pub font_md: f32,
    /// Card / panel title size (`17.0 * scale`).
    pub font_ct: f32,
    /// Section heading size (`20.0 * scale`).
    pub font_lg: f32,
    /// Page / modal heading size (`25.0 * scale`).
    pub font_xl: f32,
    /// Hero / Pomodoro timer display size (`30.0 * scale`).
    pub font_2xl: f32,
    /// Monospace code / numeric text size (`13.5 * scale`).
    pub font_mono: f32,

    // ── Spacing (generous Craft-like breathing room) ─────────────────────────
    /// Extra-small gap (`4.0`).
    pub space_xs: f32,
    /// Small inline gap (`8.0`).
    pub space_sm: f32,
    /// Standard group gap (`12.0`).
    pub space_md: f32,
    /// Section gap (`18.0`).
    pub space_lg: f32,
    /// Major block gap (`26.0`).
    pub space_xl: f32,

    // ── Soft Rounded Corners (8–14px) ────────────────────────────────────────
    /// Small control radius (`8.0`) — buttons, inputs, chips, sidebar pills.
    pub radius_sm: f32,
    /// Medium container radius (`10.0`) — attachment cards, menus, popovers.
    pub radius_md: f32,
    /// Large surface radius (`14.0`) — Craft-style document sheets, cards, modals.
    pub radius_lg: f32,
    /// Pill radius (`999.0`) — badges & tags.
    pub radius_pill: f32,

    // ── Control Dimensions ───────────────────────────────────────────────────
    /// Minimum interactive height for buttons & inputs (`32.0 * scale`).
    pub control_height: f32,
    /// Standard button padding.
    pub button_padding: Vec2,
    /// Generous inner margin for cards (`18.0`).
    pub card_padding: f32,
    /// Default navigation sidebar width (`232.0`, in 220–240px range).
    pub sidebar_width: f32,
    /// Centered reading/document sheet max width (`790.0`, in 760–820px range).
    pub reading_max_width: f32,
}

impl Default for UiMetrics {
    fn default() -> Self {
        Self::new(1.0)
    }
}

impl UiMetrics {
    /// Construct metrics scaled by `font_scale` (clamped safely to `0.75..=1.60`).
    pub fn new(font_scale: f32) -> Self {
        let s = if font_scale.is_finite() {
            font_scale.clamp(0.75, 1.60)
        } else {
            1.0
        };
        Self {
            font_scale: s,
            font_xs: 12.0 * s,
            font_sm: 13.5 * s,
            font_md: 15.0 * s,
            font_ct: 17.0 * s,
            font_lg: 20.0 * s,
            font_xl: 25.0 * s,
            font_2xl: 30.0 * s,
            font_mono: 13.5 * s,

            space_xs: 4.0,
            space_sm: 8.0,
            space_md: 12.0,
            space_lg: 18.0,
            space_xl: 26.0,

            radius_sm: 9.0,
            radius_md: 12.0,
            radius_lg: 16.0,
            radius_pill: 999.0,

            control_height: (32.0 * s).max(28.0),
            button_padding: Vec2::new(12.0, 6.0),
            card_padding: 20.0,
            sidebar_width: 232.0,
            reading_max_width: 790.0,
        }
    }

    /// Standard card inner [`Margin`].
    #[inline]
    pub fn card_margin(&self) -> Margin {
        Margin::same(self.card_padding)
    }

    /// Apply typography and spacing tokens to an [`egui::Style`].
    pub fn apply_to_style(&self, style: &mut Style) {
        style.text_styles = [
            (
                TextStyle::Small,
                FontId::new(self.font_xs, FontFamily::Proportional),
            ),
            (
                TextStyle::Body,
                FontId::new(self.font_md, FontFamily::Proportional),
            ),
            (
                TextStyle::Button,
                FontId::new(self.font_sm, semibold_family()),
            ),
            (
                TextStyle::Heading,
                FontId::new(self.font_xl, serif_family()),
            ),
            (
                TextStyle::Monospace,
                FontId::new(self.font_mono, FontFamily::Monospace),
            ),
        ]
        .into();

        style.spacing.item_spacing = Vec2::new(self.space_sm, self.space_sm);
        style.spacing.button_padding = self.button_padding;
        style.spacing.window_margin = Margin::same(self.card_padding);
        style.spacing.menu_margin = Margin::same(self.space_sm);
        style.spacing.interact_size.y = self.control_height;
        style.spacing.indent = 18.0;
    }

    fn storage_id() -> Id {
        Id::new("corgi_ui_metrics")
    }

    /// Store metrics in `ctx` temp data.
    pub fn store(self, ctx: &Context) {
        ctx.data_mut(|d| d.insert_temp(Self::storage_id(), self));
    }

    /// Retrieve active [`UiMetrics`] from `ctx`, or `UiMetrics::default()`.
    pub fn of(ctx: &Context) -> Self {
        ctx.data(|d| d.get_temp::<Self>(Self::storage_id()))
            .unwrap_or_default()
    }

    /// Build a vertically centered single-line [`egui::TextEdit`] with balanced left/right padding.
    pub fn singleline_input<'t>(
        &self,
        text: &'t mut dyn egui::TextBuffer,
        hint: impl Into<egui::WidgetText>,
    ) -> egui::TextEdit<'t> {
        let v_pad = ((self.control_height - self.font_md * 1.2) * 0.5).max(5.0);
        egui::TextEdit::singleline(text)
            .hint_text(hint)
            .margin(Margin::symmetric(10.0, v_pad))
            .vertical_align(egui::Align::Center)
            .min_size(Vec2::new(0.0, self.control_height))
    }
}

/// Ergonomic spacing and typography helpers on [`egui::Ui`].
pub trait UiExt {
    /// Add `space_xs` (`4px`).
    fn space_xs(&mut self);
    /// Add `space_sm` (`8px`).
    fn space_sm(&mut self);
    /// Add `space_md` (`12px`).
    fn space_md(&mut self);
    /// Add `space_lg` (`16px`).
    fn space_lg(&mut self);
    /// Add `space_xl` (`24px`).
    fn space_xl(&mut self);

    /// Render a prominent section heading.
    fn section_title(&mut self, text: impl Into<String>) -> egui::Response;
    /// Render a card/panel title.
    fn card_title(&mut self, text: impl Into<String>) -> egui::Response;
    /// Render secondary muted text.
    fn muted_label(&mut self, text: impl Into<String>) -> egui::Response;
    /// Render emphasized body text.
    fn strong_label(&mut self, text: impl Into<String>) -> egui::Response;
}

impl UiExt for Ui {
    fn space_xs(&mut self) {
        self.add_space(UiMetrics::of(self.ctx()).space_xs);
    }

    fn space_sm(&mut self) {
        self.add_space(UiMetrics::of(self.ctx()).space_sm);
    }

    fn space_md(&mut self) {
        self.add_space(UiMetrics::of(self.ctx()).space_md);
    }

    fn space_lg(&mut self) {
        self.add_space(UiMetrics::of(self.ctx()).space_lg);
    }

    fn space_xl(&mut self) {
        self.add_space(UiMetrics::of(self.ctx()).space_xl);
    }

    fn section_title(&mut self, text: impl Into<String>) -> egui::Response {
        let p = Palette::of(self.ctx());
        let m = UiMetrics::of(self.ctx());
        self.label(
            RichText::new(text.into())
                .font(font_serif(m.font_xl))
                .color(p.text_strong),
        )
    }

    fn card_title(&mut self, text: impl Into<String>) -> egui::Response {
        let p = Palette::of(self.ctx());
        let m = UiMetrics::of(self.ctx());
        self.label(
            RichText::new(text.into())
                .font(font_semibold(m.font_ct))
                .color(p.text_strong),
        )
    }

    fn muted_label(&mut self, text: impl Into<String>) -> egui::Response {
        let p = Palette::of(self.ctx());
        let m = UiMetrics::of(self.ctx());
        self.label(
            RichText::new(text.into())
                .size(m.font_sm)
                .color(p.text_muted),
        )
    }

    fn strong_label(&mut self, text: impl Into<String>) -> egui::Response {
        let p = Palette::of(self.ctx());
        let m = UiMetrics::of(self.ctx());
        self.label(
            RichText::new(text.into())
                .font(font_semibold(m.font_md))
                .color(p.text_strong),
        )
    }
}
