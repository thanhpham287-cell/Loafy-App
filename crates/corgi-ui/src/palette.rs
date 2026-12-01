//! Semantic color palettes and theme modes for `corgi-ui`.
//!
//! Ships two cohesive themes tailored for long study sessions:
//! - **Warm Paper & Matcha** (Light): warm cream paper background with matcha green accents.
//! - **Midnight Café** (Dark): deep espresso/charcoal surfaces with warm amber & matcha accents.

use chrono::Timelike;
use egui::{Color32, Context, Id};

/// User-selectable theme preference.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum ThemeMode {
    /// Warm Paper & Matcha light theme.
    #[default]
    Light,
    /// Midnight Café dark theme.
    Dark,
    /// Automatically switches to Dark between 18:00 and 06:00 local time, Light otherwise.
    Auto,
}

/// User-selectable color scheme preference (`BA04`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum ColorScheme {
    /// Warm Paper & Matcha (Xanh rêu — mặc định).
    #[default]
    Matcha,
    /// Calm Slate & Ocean Blue (Xanh lam).
    Ocean,
    /// Warm Cream & Chestnut (Kem ấm).
    WarmCream,
}

impl ColorScheme {
    /// Human-readable Vietnamese label for Settings UI.
    pub const fn label(self) -> &'static str {
        match self {
            ColorScheme::Matcha => "Xanh rêu",
            ColorScheme::Ocean => "Xanh lam",
            ColorScheme::WarmCream => "Kem ấm",
        }
    }

    /// All available schemes in display order.
    pub const ALL: [ColorScheme; 3] = [
        ColorScheme::Matcha,
        ColorScheme::Ocean,
        ColorScheme::WarmCream,
    ];
}

/// Concrete resolved luminance mode after evaluating [`ThemeMode::Auto`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ResolvedTheme {
    Light,
    Dark,
}

impl ThemeMode {
    /// Returns `true` when the given 24-hour clock hour (`0..24`) maps to Dark mode (`18:00..06:00`).
    #[inline]
    pub const fn is_dark_at_hour(hour: u32) -> bool {
        hour >= 18 || hour < 6
    }

    /// Resolve this [`ThemeMode`] for an explicit local hour (`0..24`).
    #[inline]
    pub const fn resolve_at_hour(self, hour: u32) -> ResolvedTheme {
        match self {
            ThemeMode::Light => ResolvedTheme::Light,
            ThemeMode::Dark => ResolvedTheme::Dark,
            ThemeMode::Auto => {
                if Self::is_dark_at_hour(hour) {
                    ResolvedTheme::Dark
                } else {
                    ResolvedTheme::Light
                }
            }
        }
    }

    /// Resolve this [`ThemeMode`] using the current local wall-clock time.
    pub fn resolve(self) -> ResolvedTheme {
        match self {
            ThemeMode::Light => ResolvedTheme::Light,
            ThemeMode::Dark => ResolvedTheme::Dark,
            ThemeMode::Auto => {
                let hour = chrono::Local::now().hour();
                self.resolve_at_hour(hour)
            }
        }
    }
}

/// Full semantic color palette for `corgi-ui`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Palette {
    /// `true` for Midnight Café (dark), `false` for Warm Paper & Matcha (light).
    pub is_dark: bool,

    // ── Surfaces ─────────────────────────────────────────────────────────────
    /// Root application canvas background.
    pub bg: Color32,
    /// Sidebars, toolbars, and secondary containers.
    pub surface: Color32,
    /// Elevated cards and content panels.
    pub card: Color32,
    /// Hover fills, input wells, and code blocks.
    pub surface_alt: Color32,
    /// Overlays: modals, popovers, toasts.
    pub elevated: Color32,
    /// Selected navigation item and active row highlight fill.
    pub selected_bg: Color32,

    // ── Borders ──────────────────────────────────────────────────────────────
    /// Subtle hairline border for cards and dividers.
    pub border: Color32,
    /// Stronger border for hovered/focused controls.
    pub border_strong: Color32,

    // ── Text ─────────────────────────────────────────────────────────────────
    /// Primary reading text.
    pub text: Color32,
    /// High-contrast headings and active labels.
    pub text_strong: Color32,
    /// Secondary captions and metadata.
    pub text_muted: Color32,
    /// Placeholders and disabled hints.
    pub text_faint: Color32,

    // ── Brand & Focus Accents ────────────────────────────────────────────────
    /// Primary brand accent (Matcha green in Light, Warm Amber in Dark).
    pub primary: Color32,
    /// Primary accent hover state.
    pub primary_hover: Color32,
    /// Primary accent active/pressed state.
    pub primary_active: Color32,
    /// Foreground text painted on top of `primary`.
    pub on_primary: Color32,
    /// Complementary secondary accent (Warm Amber / Matcha Sage).
    pub secondary: Color32,
    /// Focus ring, text selection, and active tab highlight.
    pub focus: Color32,

    // ── Semantic Status ──────────────────────────────────────────────────────
    /// Positive / completed state.
    pub success: Color32,
    /// Caution / due-soon state.
    pub warning: Color32,
    /// Destructive / overdue / error state.
    pub danger: Color32,
    /// Informational state.
    pub info: Color32,

    // ── Eisenhower Matrix Quadrant Accents ───────────────────────────────────
    /// Q1: Urgent & Important (Do First) — warm terracotta.
    pub q1_urgent_important: Color32,
    /// Q2: Not Urgent & Important (Schedule) — matcha sage.
    pub q2_not_urgent_important: Color32,
    /// Q3: Urgent & Not Important (Delegate) — warm honey amber.
    pub q3_urgent_not_important: Color32,
    /// Q4: Not Urgent & Not Important (Eliminate) — muted stone.
    pub q4_not_urgent_not_important: Color32,
}

/// Pastel frame accent tones inspired by Craft document grid cards.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CraftCardTone {
    Coral,
    Sage,
    Butter,
    Sky,
}

impl Palette {
    /// **Warm Paper & Matcha** (Light theme — BA02 WCAG AA & Craft-inspired calm surfaces).
    pub const fn warm_paper_matcha() -> Self {
        Self {
            is_dark: false,

            bg: Color32::from_rgb(0xF5, 0xF3, 0xEF),
            surface: Color32::from_rgb(0xEC, 0xE9, 0xE2),
            card: Color32::from_rgb(0xFC, 0xFB, 0xF8),
            surface_alt: Color32::from_rgb(0xE5, 0xE2, 0xDA),
            elevated: Color32::from_rgb(0xFC, 0xFB, 0xF8),
            selected_bg: Color32::from_rgb(0xE3, 0xEC, 0xE4),

            border: Color32::from_rgb(0xDD, 0xD8, 0xCE),
            border_strong: Color32::from_rgb(0x7A, 0x82, 0x77),

            text: Color32::from_rgb(0x23, 0x27, 0x20),
            text_strong: Color32::from_rgb(0x17, 0x1B, 0x15),
            text_muted: Color32::from_rgb(0x52, 0x5B, 0x50),
            text_faint: Color32::from_rgb(0x5B, 0x64, 0x59),

            primary: Color32::from_rgb(0x36, 0x5F, 0x4C),
            primary_hover: Color32::from_rgb(0x2B, 0x4E, 0x3E),
            primary_active: Color32::from_rgb(0x21, 0x3E, 0x31),
            on_primary: Color32::from_rgb(0xFF, 0xFF, 0xFF),
            secondary: Color32::from_rgb(0x7A, 0x4E, 0x1D),
            focus: Color32::from_rgb(0x36, 0x5F, 0x4C),

            success: Color32::from_rgb(0x2B, 0x61, 0x41),
            warning: Color32::from_rgb(0x82, 0x50, 0x08),
            danger: Color32::from_rgb(0xA8, 0x32, 0x28),
            info: Color32::from_rgb(0x2B, 0x5C, 0x7A),

            q1_urgent_important: Color32::from_rgb(0xA8, 0x3A, 0x28),
            q2_not_urgent_important: Color32::from_rgb(0x36, 0x5F, 0x4C),
            q3_urgent_not_important: Color32::from_rgb(0x82, 0x50, 0x08),
            q4_not_urgent_not_important: Color32::from_rgb(0x52, 0x5B, 0x50),
        }
    }

    /// **Midnight Sage** (Dark theme — BA02 WCAG AA & Craft-inspired calm surfaces).
    pub const fn midnight_cafe() -> Self {
        Self {
            is_dark: true,

            bg: Color32::from_rgb(0x17, 0x1B, 0x19),
            surface: Color32::from_rgb(0x1C, 0x21, 0x1E),
            card: Color32::from_rgb(0x20, 0x26, 0x22),
            surface_alt: Color32::from_rgb(0x28, 0x30, 0x2B),
            elevated: Color32::from_rgb(0x24, 0x2B, 0x27),
            selected_bg: Color32::from_rgb(0x30, 0x43, 0x38),

            border: Color32::from_rgb(0x32, 0x3B, 0x35),
            border_strong: Color32::from_rgb(0x6D, 0x7C, 0x72),

            text: Color32::from_rgb(0xE6, 0xEA, 0xE4),
            text_strong: Color32::from_rgb(0xF3, 0xF6, 0xF1),
            text_muted: Color32::from_rgb(0xB0, 0xBA, 0xB0),
            text_faint: Color32::from_rgb(0xA6, 0xB0, 0xA6),

            primary: Color32::from_rgb(0xA1, 0xC8, 0xB2),
            primary_hover: Color32::from_rgb(0xB5, 0xD5, 0xC3),
            primary_active: Color32::from_rgb(0x8B, 0xB8, 0x9F),
            on_primary: Color32::from_rgb(0x17, 0x24, 0x1D),
            secondary: Color32::from_rgb(0xD9, 0xB4, 0x7E),
            focus: Color32::from_rgb(0xA1, 0xC8, 0xB2),

            success: Color32::from_rgb(0x8F, 0xD1, 0xA4),
            warning: Color32::from_rgb(0xE8, 0xBA, 0x6B),
            danger: Color32::from_rgb(0xF0, 0x8A, 0x7D),
            info: Color32::from_rgb(0x8E, 0xC2, 0xDC),

            q1_urgent_important: Color32::from_rgb(0xF0, 0x8A, 0x7D),
            q2_not_urgent_important: Color32::from_rgb(0x8F, 0xD1, 0xA4),
            q3_urgent_not_important: Color32::from_rgb(0xE8, 0xBA, 0x6B),
            q4_not_urgent_not_important: Color32::from_rgb(0xB0, 0xBA, 0xB0),
        }
    }

    /// **Ocean Blue** (Light theme — calm slate paper & ocean blue accent, WCAG AA).
    pub const fn ocean_light() -> Self {
        Self {
            is_dark: false,

            bg: Color32::from_rgb(0xF2, 0xF5, 0xF8),
            surface: Color32::from_rgb(0xE7, 0xED, 0xF3),
            card: Color32::from_rgb(0xFA, 0xFC, 0xFE),
            surface_alt: Color32::from_rgb(0xDF, 0xE6, 0xEE),
            elevated: Color32::from_rgb(0xFA, 0xFC, 0xFE),
            selected_bg: Color32::from_rgb(0xDC, 0xE9, 0xF5),

            border: Color32::from_rgb(0xD1, 0xDB, 0xE5),
            border_strong: Color32::from_rgb(0x6D, 0x7B, 0x88),

            text: Color32::from_rgb(0x1E, 0x25, 0x2B),
            text_strong: Color32::from_rgb(0x12, 0x17, 0x1C),
            text_muted: Color32::from_rgb(0x4D, 0x5A, 0x66),
            text_faint: Color32::from_rgb(0x54, 0x61, 0x6E),

            primary: Color32::from_rgb(0x27, 0x57, 0x7A),
            primary_hover: Color32::from_rgb(0x1E, 0x46, 0x63),
            primary_active: Color32::from_rgb(0x17, 0x37, 0x4F),
            on_primary: Color32::from_rgb(0xFF, 0xFF, 0xFF),
            secondary: Color32::from_rgb(0x7A, 0x4E, 0x1D),
            focus: Color32::from_rgb(0x27, 0x57, 0x7A),

            success: Color32::from_rgb(0x2B, 0x61, 0x41),
            warning: Color32::from_rgb(0x82, 0x50, 0x08),
            danger: Color32::from_rgb(0xA8, 0x32, 0x28),
            info: Color32::from_rgb(0x27, 0x57, 0x7A),

            q1_urgent_important: Color32::from_rgb(0xA8, 0x3A, 0x28),
            q2_not_urgent_important: Color32::from_rgb(0x27, 0x57, 0x7A),
            q3_urgent_not_important: Color32::from_rgb(0x82, 0x50, 0x08),
            q4_not_urgent_not_important: Color32::from_rgb(0x4D, 0x5A, 0x66),
        }
    }

    /// **Ocean Night** (Dark theme — deep slate navy surfaces & soft sky blue accent, WCAG AA).
    pub const fn ocean_dark() -> Self {
        Self {
            is_dark: true,

            bg: Color32::from_rgb(0x14, 0x19, 0x20),
            surface: Color32::from_rgb(0x19, 0x20, 0x29),
            card: Color32::from_rgb(0x1D, 0x25, 0x2F),
            surface_alt: Color32::from_rgb(0x25, 0x2F, 0x3C),
            elevated: Color32::from_rgb(0x21, 0x2A, 0x35),
            selected_bg: Color32::from_rgb(0x26, 0x39, 0x4C),

            border: Color32::from_rgb(0x2E, 0x3A, 0x48),
            border_strong: Color32::from_rgb(0x69, 0x7B, 0x8F),

            text: Color32::from_rgb(0xE4, 0xEB, 0xF2),
            text_strong: Color32::from_rgb(0xF2, 0xF6, 0xFA),
            text_muted: Color32::from_rgb(0xA8, 0xB6, 0xC4),
            text_faint: Color32::from_rgb(0x9F, 0xAD, 0xBC),

            primary: Color32::from_rgb(0x8C, 0xC0, 0xE3),
            primary_hover: Color32::from_rgb(0xA3, 0xCE, 0xE9),
            primary_active: Color32::from_rgb(0x73, 0xAF, 0xD8),
            on_primary: Color32::from_rgb(0x11, 0x1E, 0x2B),
            secondary: Color32::from_rgb(0xD9, 0xB4, 0x7E),
            focus: Color32::from_rgb(0x8C, 0xC0, 0xE3),

            success: Color32::from_rgb(0x8F, 0xD1, 0xA4),
            warning: Color32::from_rgb(0xE8, 0xBA, 0x6B),
            danger: Color32::from_rgb(0xF0, 0x8A, 0x7D),
            info: Color32::from_rgb(0x8C, 0xC0, 0xE3),

            q1_urgent_important: Color32::from_rgb(0xF0, 0x8A, 0x7D),
            q2_not_urgent_important: Color32::from_rgb(0x8C, 0xC0, 0xE3),
            q3_urgent_not_important: Color32::from_rgb(0xE8, 0xBA, 0x6B),
            q4_not_urgent_not_important: Color32::from_rgb(0xA8, 0xB6, 0xC4),
        }
    }

    /// **Warm Cream** (Light theme — cozy warm cream paper & chestnut accent, WCAG AA).
    pub const fn warm_cream_light() -> Self {
        Self {
            is_dark: false,

            bg: Color32::from_rgb(0xF7, 0xF2, 0xE9),
            surface: Color32::from_rgb(0xEF, 0xE8, 0xDA),
            card: Color32::from_rgb(0xFD, 0xFB, 0xF7),
            surface_alt: Color32::from_rgb(0xE8, 0xDF, 0xCE),
            elevated: Color32::from_rgb(0xFD, 0xFB, 0xF7),
            selected_bg: Color32::from_rgb(0xEF, 0xE2, 0xCE),

            border: Color32::from_rgb(0xDF, 0xD5, 0xC3),
            border_strong: Color32::from_rgb(0x7D, 0x70, 0x60),

            text: Color32::from_rgb(0x2A, 0x22, 0x1C),
            text_strong: Color32::from_rgb(0x1B, 0x15, 0x11),
            text_muted: Color32::from_rgb(0x58, 0x4B, 0x3F),
            text_faint: Color32::from_rgb(0x5E, 0x51, 0x45),

            primary: Color32::from_rgb(0x7D, 0x47, 0x22),
            primary_hover: Color32::from_rgb(0x68, 0x3A, 0x1B),
            primary_active: Color32::from_rgb(0x55, 0x2F, 0x15),
            on_primary: Color32::from_rgb(0xFF, 0xFF, 0xFF),
            secondary: Color32::from_rgb(0x36, 0x5F, 0x4C),
            focus: Color32::from_rgb(0x7D, 0x47, 0x22),

            success: Color32::from_rgb(0x2B, 0x61, 0x41),
            warning: Color32::from_rgb(0x82, 0x50, 0x08),
            danger: Color32::from_rgb(0xA8, 0x32, 0x28),
            info: Color32::from_rgb(0x2B, 0x5C, 0x7A),

            q1_urgent_important: Color32::from_rgb(0xA8, 0x3A, 0x28),
            q2_not_urgent_important: Color32::from_rgb(0x36, 0x5F, 0x4C),
            q3_urgent_not_important: Color32::from_rgb(0x82, 0x50, 0x08),
            q4_not_urgent_not_important: Color32::from_rgb(0x58, 0x4B, 0x3F),
        }
    }

    /// **Warm Cacao** (Dark theme — cozy espresso/cacao surfaces & warm caramel accent, WCAG AA).
    pub const fn warm_cream_dark() -> Self {
        Self {
            is_dark: true,

            bg: Color32::from_rgb(0x1B, 0x17, 0x14),
            surface: Color32::from_rgb(0x21, 0x1C, 0x18),
            card: Color32::from_rgb(0x26, 0x20, 0x1B),
            surface_alt: Color32::from_rgb(0x30, 0x28, 0x22),
            elevated: Color32::from_rgb(0x2B, 0x24, 0x1E),
            selected_bg: Color32::from_rgb(0x3F, 0x31, 0x24),

            border: Color32::from_rgb(0x3B, 0x32, 0x2A),
            border_strong: Color32::from_rgb(0x7B, 0x6D, 0x5F),

            text: Color32::from_rgb(0xEF, 0xE8, 0xE0),
            text_strong: Color32::from_rgb(0xF9, 0xF5, 0xF0),
            text_muted: Color32::from_rgb(0xBF, 0xB2, 0xA5),
            text_faint: Color32::from_rgb(0xB5, 0xA8, 0x9B),

            primary: Color32::from_rgb(0xE2, 0xB0, 0x7E),
            primary_hover: Color32::from_rgb(0xEB, 0xC1, 0x96),
            primary_active: Color32::from_rgb(0xD5, 0x9E, 0x66),
            on_primary: Color32::from_rgb(0x21, 0x17, 0x0E),
            secondary: Color32::from_rgb(0xA1, 0xC8, 0xB2),
            focus: Color32::from_rgb(0xE2, 0xB0, 0x7E),

            success: Color32::from_rgb(0x8F, 0xD1, 0xA4),
            warning: Color32::from_rgb(0xE8, 0xBA, 0x6B),
            danger: Color32::from_rgb(0xF0, 0x8A, 0x7D),
            info: Color32::from_rgb(0x8E, 0xC2, 0xDC),

            q1_urgent_important: Color32::from_rgb(0xF0, 0x8A, 0x7D),
            q2_not_urgent_important: Color32::from_rgb(0x8F, 0xD1, 0xA4),
            q3_urgent_not_important: Color32::from_rgb(0xE8, 0xBA, 0x6B),
            q4_not_urgent_not_important: Color32::from_rgb(0xBF, 0xB2, 0xA5),
        }
    }

    /// Returns the palette matching a resolved theme (default Matcha scheme).
    #[inline]
    pub const fn for_resolved(resolved: ResolvedTheme) -> Self {
        Self::for_resolved_scheme(resolved, ColorScheme::Matcha)
    }

    /// Returns the palette matching a resolved theme and [`ColorScheme`].
    #[inline]
    pub const fn for_resolved_scheme(resolved: ResolvedTheme, scheme: ColorScheme) -> Self {
        match (scheme, resolved) {
            (ColorScheme::Matcha, ResolvedTheme::Light) => Self::warm_paper_matcha(),
            (ColorScheme::Matcha, ResolvedTheme::Dark) => Self::midnight_cafe(),
            (ColorScheme::Ocean, ResolvedTheme::Light) => Self::ocean_light(),
            (ColorScheme::Ocean, ResolvedTheme::Dark) => Self::ocean_dark(),
            (ColorScheme::WarmCream, ResolvedTheme::Light) => Self::warm_cream_light(),
            (ColorScheme::WarmCream, ResolvedTheme::Dark) => Self::warm_cream_dark(),
        }
    }

    /// Returns the palette matching a [`ThemeMode`] (resolving `Auto` against local time).
    #[inline]
    pub fn for_mode(mode: ThemeMode) -> Self {
        Self::for_resolved(mode.resolve())
    }

    /// Returns Craft-style `(frame_border, subtle_tint_fill)` pair for a pastel card tone.
    #[inline]
    pub const fn craft_card_colors(&self, tone: CraftCardTone) -> (Color32, Color32) {
        if self.is_dark {
            match tone {
                CraftCardTone::Coral => (
                    Color32::from_rgb(0x9C, 0x56, 0x52),
                    Color32::from_rgb(0x27, 0x1D, 0x1D),
                ),
                CraftCardTone::Sage => (
                    Color32::from_rgb(0x52, 0x82, 0x67),
                    Color32::from_rgb(0x1D, 0x28, 0x22),
                ),
                CraftCardTone::Butter => (
                    Color32::from_rgb(0x8D, 0x7D, 0x42),
                    Color32::from_rgb(0x26, 0x24, 0x1B),
                ),
                CraftCardTone::Sky => (
                    Color32::from_rgb(0x4D, 0x7E, 0x94),
                    Color32::from_rgb(0x1C, 0x25, 0x2B),
                ),
            }
        } else {
            match tone {
                CraftCardTone::Coral => (
                    Color32::from_rgb(0xF2, 0x8B, 0x82),
                    Color32::from_rgb(0xFD, 0xF2, 0xF2),
                ),
                CraftCardTone::Sage => (
                    Color32::from_rgb(0x7F, 0xB5, 0x94),
                    Color32::from_rgb(0xF2, 0xF8, 0xF4),
                ),
                CraftCardTone::Butter => (
                    Color32::from_rgb(0xE6, 0xD3, 0x7A),
                    Color32::from_rgb(0xFC, 0xF9, 0xEB),
                ),
                CraftCardTone::Sky => (
                    Color32::from_rgb(0x7C, 0xC4, 0xDF),
                    Color32::from_rgb(0xF1, 0xF8, 0xFB),
                ),
            }
        }
    }

    /// Accent color for an Eisenhower quadrant (`1..=4`).
    #[inline]
    pub const fn quadrant_color(&self, quadrant: u8) -> Color32 {
        match quadrant {
            1 => self.q1_urgent_important,
            2 => self.q2_not_urgent_important,
            3 => self.q3_urgent_not_important,
            _ => self.q4_not_urgent_not_important,
        }
    }

    fn storage_id() -> Id {
        Id::new("corgi_ui_palette")
    }

    /// Store this palette in `ctx` temp data for widgets to read.
    pub fn store(self, ctx: &Context) {
        ctx.data_mut(|d| d.insert_temp(Self::storage_id(), self));
    }

    /// Retrieve the active palette from `ctx`, falling back to `ctx.style().visuals.dark_mode`.
    pub fn of(ctx: &Context) -> Self {
        if let Some(p) = ctx.data(|d| d.get_temp::<Self>(Self::storage_id())) {
            return p;
        }
        if ctx.style().visuals.dark_mode {
            Self::midnight_cafe()
        } else {
            Self::warm_paper_matcha()
        }
    }
}

/// Return a copy of `color` with its alpha channel replaced by `alpha`.
#[inline]
pub fn with_alpha(color: Color32, alpha: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), alpha)
}

/// Linearly blend two opaque colors (`t = 0.0` returns `bg`, `t = 1.0` returns `fg`).
#[inline]
pub fn blend_opaque(bg: Color32, fg: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let inv = 1.0 - t;
    Color32::from_rgb(
        (f32::from(bg.r()) * inv + f32::from(fg.r()) * t).round() as u8,
        (f32::from(bg.g()) * inv + f32::from(fg.g()) * t).round() as u8,
        (f32::from(bg.b()) * inv + f32::from(fg.b()) * t).round() as u8,
    )
}

/// Ensure `fg` meets at least `min_ratio` contrast against `bg` by nudging toward `fallback`.
pub fn ensure_contrast(fg: Color32, bg: Color32, fallback: Color32, min_ratio: f64) -> Color32 {
    if contrast_ratio(fg, bg) >= min_ratio {
        return fg;
    }
    for step in 1..=10 {
        let candidate = blend_opaque(fg, fallback, step as f32 / 10.0);
        if contrast_ratio(candidate, bg) >= min_ratio {
            return candidate;
        }
    }
    fallback
}

/// Relative luminance according to WCAG 2.1 (`0.0..=1.0`).
pub fn relative_luminance(c: Color32) -> f64 {
    fn chan(v: u8) -> f64 {
        let s = f64::from(v) / 255.0;
        if s <= 0.03928 {
            s / 12.92
        } else {
            ((s + 0.055) / 1.055).powf(2.4)
        }
    }
    0.2126 * chan(c.r()) + 0.7152 * chan(c.g()) + 0.0722 * chan(c.b())
}

/// WCAG 2.1 contrast ratio (`1.0..=21.0`) between foreground and background colors.
pub fn contrast_ratio(fg: Color32, bg: Color32) -> f64 {
    let l1 = relative_luminance(fg);
    let l2 = relative_luminance(bg);
    let (hi, lo) = if l1 >= l2 { (l1, l2) } else { (l2, l1) };
    (hi + 0.05) / (lo + 0.05)
}

#[cfg(test)]
mod wcag_tests {
    use super::*;

    fn assert_aa_normal(name: &str, fg: Color32, bg: Color32) {
        let ratio = contrast_ratio(fg, bg);
        assert!(
            ratio >= 4.5,
            "WCAG AA normal text failed for {name}: ratio {ratio:.2} < 4.5 (fg={fg:?}, bg={bg:?})"
        );
    }

    fn assert_aa_ui(name: &str, fg: Color32, bg: Color32) {
        let ratio = contrast_ratio(fg, bg);
        assert!(
            ratio >= 3.0,
            "WCAG AA UI/large contrast failed for {name}: ratio {ratio:.2} < 3.0 (fg={fg:?}, bg={bg:?})"
        );
    }

    #[test]
    fn light_and_dark_palettes_meet_wcag_aa() {
        for (mode_name, p) in [
            ("Matcha Light", Palette::warm_paper_matcha()),
            ("Matcha Dark", Palette::midnight_cafe()),
            ("Ocean Light", Palette::ocean_light()),
            ("Ocean Dark", Palette::ocean_dark()),
            ("WarmCream Light", Palette::warm_cream_light()),
            ("WarmCream Dark", Palette::warm_cream_dark()),
        ] {
            for (bg_name, bg) in [
                ("bg", p.bg),
                ("surface", p.surface),
                ("card", p.card),
                ("surface_alt", p.surface_alt),
                ("selected_bg", p.selected_bg),
            ] {
                assert_aa_normal(&format!("{mode_name} text on {bg_name}"), p.text, bg);
                assert_aa_normal(
                    &format!("{mode_name} text_strong on {bg_name}"),
                    p.text_strong,
                    bg,
                );
                assert_aa_normal(
                    &format!("{mode_name} text_muted on {bg_name}"),
                    p.text_muted,
                    bg,
                );
                assert_aa_normal(
                    &format!("{mode_name} text_faint on {bg_name}"),
                    p.text_faint,
                    bg,
                );
                assert_aa_normal(&format!("{mode_name} primary on {bg_name}"), p.primary, bg);
            }

            assert_aa_normal(
                &format!("{mode_name} on_primary on primary"),
                p.on_primary,
                p.primary,
            );
            assert_aa_normal(
                &format!("{mode_name} on_primary on primary_hover"),
                p.on_primary,
                p.primary_hover,
            );

            for (st_name, st_col) in [
                ("secondary", p.secondary),
                ("success", p.success),
                ("warning", p.warning),
                ("danger", p.danger),
                ("info", p.info),
                ("q1", p.q1_urgent_important),
                ("q2", p.q2_not_urgent_important),
                ("q3", p.q3_urgent_not_important),
                ("q4", p.q4_not_urgent_not_important),
            ] {
                assert_aa_normal(&format!("{mode_name} {st_name} on card"), st_col, p.card);
                assert_aa_normal(&format!("{mode_name} {st_name} on bg"), st_col, p.bg);
                assert_aa_ui(
                    &format!("{mode_name} {st_name} UI on surface"),
                    st_col,
                    p.surface,
                );
            }

            assert_aa_ui(&format!("{mode_name} focus on card"), p.focus, p.card);
            assert_aa_ui(&format!("{mode_name} focus on bg"), p.focus, p.bg);

            for (tone_name, tone) in [
                ("Coral", CraftCardTone::Coral),
                ("Sage", CraftCardTone::Sage),
                ("Butter", CraftCardTone::Butter),
                ("Sky", CraftCardTone::Sky),
            ] {
                let (border_c, tint) = p.craft_card_colors(tone);
                assert_aa_normal(&format!("{mode_name} text on {tone_name} tint"), p.text, tint);
                assert_aa_normal(
                    &format!("{mode_name} text_strong on {tone_name} tint"),
                    p.text_strong,
                    tint,
                );
                assert_aa_normal(
                    &format!("{mode_name} text_muted on {tone_name} tint"),
                    p.text_muted,
                    tint,
                );
                assert_aa_normal(
                    &format!("{mode_name} primary on {tone_name} tint"),
                    p.primary,
                    tint,
                );
                let _ = border_c;
            }
        }
    }
}
