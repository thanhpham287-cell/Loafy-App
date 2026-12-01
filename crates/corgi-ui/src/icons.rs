//! Icon font glyphs and lightweight icon helpers for `corgi-ui`.
//!
//! Uses a compact ~22 KB icon font (`corgi-icons.ttf`, derived from Lucide +
//! DejaVu key/arrow symbols) embedded directly into the binary.

use egui::{Color32, RichText, Sense, Ui, Vec2};

use crate::metrics::font_icon;

/// Embedded icon font bytes (`corgi-icons.ttf`, ~22.7 KB).
pub const ICON_FONT_BYTES: &[u8] = include_bytes!("../../../assets/fonts/corgi-icons.ttf");

/// Font key registered in `egui::FontDefinitions` for icons.
pub const ICON_FONT_KEY: &str = "corgi-icons";

// ── Arrows & Keys (DejaVu subset) ────────────────────────────────────────────

/// Left arrow (`←`).
pub const ARROW_LEFT_SYM: &str = "\u{2190}";
/// Up arrow (`↑`).
pub const ARROW_UP_SYM: &str = "\u{2191}";
/// Right arrow (`→`).
pub const ARROW_RIGHT_SYM: &str = "\u{2192}";
/// Down arrow (`↓`).
pub const ARROW_DOWN_SYM: &str = "\u{2193}";
/// Vertical ellipsis (`⋮`).
pub const ELLIPSIS_V: &str = "\u{22EE}";
/// Horizontal ellipsis (`⋯`).
pub const ELLIPSIS_H: &str = "\u{22EF}";
/// macOS Command key (`⌘`).
pub const KEY_CMD: &str = "\u{2318}";
/// macOS Option/Alt key (`⌥`).
pub const KEY_ALT: &str = "\u{2325}";
/// Shift key (`⇧`).
pub const KEY_SHIFT: &str = "\u{21E7}";
/// Control key (`⌃`).
pub const KEY_CTRL: &str = "\u{2303}";
/// Return key (`⏎`).
pub const KEY_RETURN: &str = "\u{23CE}";
/// Small up triangle (`▴`).
pub const TRIANGLE_UP: &str = "\u{25B4}";
/// Small right triangle (`▸`).
pub const TRIANGLE_RIGHT: &str = "\u{25B8}";
/// Small down triangle (`▾`).
pub const TRIANGLE_DOWN: &str = "\u{25BE}";
/// Small left triangle (`◂`).
pub const TRIANGLE_LEFT: &str = "\u{25C2}";
/// Check mark (`✓`).
pub const CHECK: &str = "\u{2713}";
/// Cross / close mark (`✗`).
pub const CLOSE: &str = "\u{2717}";

// ── Lucide UI Icons (Private Use Area) ───────────────────────────────────────

/// Upload tray.
pub const UPLOAD: &str = "\u{E000}";
/// Download tray.
pub const DOWNLOAD: &str = "\u{E001}";
/// Search magnifier.
pub const SEARCH: &str = "\u{E002}";
/// Pin / sticky.
pub const PIN: &str = "\u{E003}";
/// Copy / duplicate.
pub const COPY: &str = "\u{E004}";
/// Circular alert.
pub const ALERT_CIRCLE: &str = "\u{E005}";
/// Network / graph.
pub const NETWORK: &str = "\u{E006}";
/// Zoom in.
pub const ZOOM_IN: &str = "\u{E007}";
/// Zoom out.
pub const ZOOM_OUT: &str = "\u{E008}";
/// Power.
pub const POWER: &str = "\u{E009}";
/// Trash / delete.
pub const TRASH: &str = "\u{E00A}";
/// Pencil / edit.
pub const EDIT: &str = "\u{E00B}";
/// Plus / add.
pub const PLUS: &str = "\u{E00C}";
/// Terminal.
pub const TERMINAL: &str = "\u{E00D}";
/// Key.
pub const KEY: &str = "\u{E00E}";
/// Refresh / sync.
pub const REFRESH: &str = "\u{E00F}";
/// Arrow up (Lucide).
pub const ARROW_UP: &str = "\u{E010}";
/// Arrow down (Lucide).
pub const ARROW_DOWN: &str = "\u{E011}";
/// Info circle.
pub const INFO: &str = "\u{E012}";
/// Warning triangle.
pub const WARNING: &str = "\u{E013}";
/// Error circle.
pub const ERROR_CIRCLE: &str = "\u{E014}";
/// Success check circle.
pub const CHECK_CIRCLE: &str = "\u{E015}";
/// Settings gear.
pub const SETTINGS: &str = "\u{E016}";
/// Hamburger menu.
pub const MENU: &str = "\u{E017}";
/// Arrow left (Lucide).
pub const ARROW_LEFT: &str = "\u{E018}";
/// Arrow right (Lucide).
pub const ARROW_RIGHT: &str = "\u{E019}";
/// External link.
pub const EXTERNAL_LINK: &str = "\u{E01A}";
/// Chevron right.
pub const CHEVRON_RIGHT: &str = "\u{E01B}";
/// Chevron down.
pub const CHEVRON_DOWN: &str = "\u{E01C}";
/// Funnel / filter.
pub const FILTER: &str = "\u{E01D}";
/// Eye / show.
pub const EYE: &str = "\u{E01E}";
/// Eye off / hide.
pub const EYE_OFF: &str = "\u{E01F}";
/// Home.
pub const HOME: &str = "\u{E020}";
/// Lock.
pub const LOCK: &str = "\u{E021}";
/// Save / disk.
pub const SAVE: &str = "\u{E022}";
/// Folder.
pub const FOLDER: &str = "\u{E023}";
/// Open folder.
pub const FOLDER_OPEN: &str = "\u{E024}";
/// Play.
pub const PLAY: &str = "\u{E025}";
/// Pause.
pub const PAUSE: &str = "\u{E026}";
/// Stop square.
pub const STOP: &str = "\u{E027}";
/// File.
pub const FILE: &str = "\u{E028}";
/// Text / markdown file.
pub const FILE_TEXT: &str = "\u{E029}";
/// Image file.
pub const FILE_IMAGE: &str = "\u{E02E}";

/// Build styled [`RichText`] for an icon glyph at the given point size and color.
#[inline]
pub fn icon_text(icon: &str, size: f32, color: Color32) -> RichText {
    RichText::new(icon).font(font_icon(size)).color(color)
}

/// Render a non-interactive icon label at the given size and color.
pub fn icon_label(ui: &mut Ui, icon: &str, size: f32, color: Color32) -> egui::Response {
    ui.label(icon_text(icon, size, color))
}

/// Render a compact square icon button (>= 32x32 hit target) with a hover tooltip and accessible label.
pub fn icon_button(ui: &mut Ui, icon: &str, tooltip: &str) -> egui::Response {
    let dim = ui.spacing().interact_size.y.max(32.0);
    let size = Vec2::splat(dim);
    let btn = egui::Button::new(RichText::new(icon).font(font_icon(18.0)))
        .min_size(size)
        .sense(Sense::click());
    let resp = ui.add(btn);
    if !tooltip.is_empty() {
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, tooltip));
        resp.on_hover_text(tooltip)
    } else {
        resp
    }
}
