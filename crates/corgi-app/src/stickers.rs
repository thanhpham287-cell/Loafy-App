//! Embedded storybook watercolor Corgi illustrations cached once in `egui::Context`.

use std::path::Path;

use corgi_ui::icons;
use egui::{ColorImage, Context, Image, Rounding, TextureHandle, TextureOptions, Ui, Vec2};

const CORGI_HERO_PNG: &[u8] = include_bytes!("../../../assets/stickers/corgi_hero.png");
const CORGI_AVATAR_PNG: &[u8] = include_bytes!("../../../assets/stickers/corgi_avatar.png");
const CORGI_TASKS_PNG: &[u8] = include_bytes!("../../../assets/stickers/corgi_tasks.png");
const CORGI_EXAM_PNG: &[u8] = include_bytes!("../../../assets/stickers/corgi_exam.png");
const CORGI_FOCUS_PNG: &[u8] = include_bytes!("../../../assets/stickers/corgi_focus.png");
const CORGI_FOLDER_PNG: &[u8] = include_bytes!("../../../assets/stickers/corgi_folder.png");

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum StickerKind {
    Hero,
    Avatar,
    Tasks,
    Exam,
    Focus,
    Folder,
}

impl StickerKind {
    fn key(self) -> &'static str {
        match self {
            StickerKind::Hero => "corgi_img_hero",
            StickerKind::Avatar => "corgi_img_avatar",
            StickerKind::Tasks => "corgi_img_tasks",
            StickerKind::Exam => "corgi_img_exam",
            StickerKind::Focus => "corgi_img_focus",
            StickerKind::Folder => "corgi_img_folder",
        }
    }

    fn bytes(self) -> &'static [u8] {
        match self {
            StickerKind::Hero => CORGI_HERO_PNG,
            StickerKind::Avatar => CORGI_AVATAR_PNG,
            StickerKind::Tasks => CORGI_TASKS_PNG,
            StickerKind::Exam => CORGI_EXAM_PNG,
            StickerKind::Focus => CORGI_FOCUS_PNG,
            StickerKind::Folder => CORGI_FOLDER_PNG,
        }
    }
}

fn load_or_get_texture(ctx: &Context, kind: StickerKind) -> Option<TextureHandle> {
    let id = egui::Id::new(kind.key());
    if let Some(handle) = ctx.data(|d| d.get_temp::<TextureHandle>(id)) {
        return Some(handle);
    }

    let img = image::load_from_memory_with_format(kind.bytes(), image::ImageFormat::Png).ok()?;
    let rgba = img.to_rgba8();
    let size = [rgba.width() as usize, rgba.height() as usize];
    let color_image = ColorImage::from_rgba_unmultiplied(size, rgba.as_raw());
    let handle = ctx.load_texture(kind.key(), color_image, TextureOptions::LINEAR);
    ctx.data_mut(|d| d.insert_temp(id, handle.clone()));
    Some(handle)
}

/// Drops cached sticker `TextureHandle`s that are not needed on `active_tab`
/// so GPU/CPU texture memory shrinks immediately on tab switches.
pub fn evict_unused_for_tab(ctx: &Context, active_tab: crate::state::AppTab) {
    use crate::state::AppTab;

    const ALL_KINDS: [StickerKind; 6] = [
        StickerKind::Hero,
        StickerKind::Avatar,
        StickerKind::Tasks,
        StickerKind::Exam,
        StickerKind::Focus,
        StickerKind::Folder,
    ];

    let keep = |kind: StickerKind| -> bool {
        if kind == StickerKind::Avatar {
            return true;
        }
        match active_tab {
            AppTab::Dashboard => matches!(
                kind,
                StickerKind::Hero | StickerKind::Focus | StickerKind::Folder | StickerKind::Tasks
            ),
            AppTab::Pomodoro => kind == StickerKind::Focus,
            AppTab::ExamPrep => kind == StickerKind::Exam,
            _ => false,
        }
    };

    ctx.data_mut(|d| {
        for kind in ALL_KINDS {
            if !keep(kind) {
                d.remove::<TextureHandle>(egui::Id::new(kind.key()));
            }
        }
    });
}

/// Render a square rounded Corgi illustration (`size x size`).
pub fn show_sticker(ui: &mut Ui, kind: StickerKind, size: f32) {
    show_sticker_sized(ui, kind, Vec2::splat(size), Rounding::same(size * 0.22));
}

/// Render a Corgi illustration with explicit `size` and corner `rounding`.
pub fn show_sticker_sized(ui: &mut Ui, kind: StickerKind, size: Vec2, rounding: Rounding) {
    if let Some(tex) = load_or_get_texture(ui.ctx(), kind) {
        ui.add(
            Image::new(&tex)
                .fit_to_exact_size(size)
                .rounding(rounding),
        );
    }
}

/// Computes responsive sticker size (`15–20%` of card width, clamped `56..=108px`),
/// returning `None` when space is too narrow or font scale is too large (`BA04` / `QA-04`).
pub fn responsive_card_sticker_size(card_width: f32, font_scale: f32) -> Option<f32> {
    if card_width < 460.0 || font_scale > 1.30 {
        return None;
    }
    Some((card_width * 0.17).clamp(56.0, 108.0))
}

/// Renders a transparent-background Corgi illustration sized proportionally to `card_width`.
/// Automatically hides when the card is narrow or font scale is large so text & buttons remain clear.
pub fn show_card_sticker_responsive(
    ui: &mut Ui,
    kind: StickerKind,
    card_width: f32,
    font_scale: f32,
) -> bool {
    if let Some(dim) = responsive_card_sticker_size(card_width, font_scale) {
        show_sticker_sized(ui, kind, Vec2::splat(dim), Rounding::ZERO);
        true
    } else {
        false
    }
}

/// Compact variant for secondary card headers so the header stays balanced.
pub fn show_card_sticker_compact(
    ui: &mut Ui,
    kind: StickerKind,
    card_width: f32,
    font_scale: f32,
) -> bool {
    if card_width < 400.0 || font_scale > 1.30 {
        return false;
    }
    let dim = (card_width * 0.10).clamp(38.0, 52.0);
    show_sticker_sized(ui, kind, Vec2::splat(dim), Rounding::ZERO);
    true
}

/// Returns `(icon_glyph, short_type_label)` for a file name (`BA04` Craft-style file badges).
pub fn file_type_badge_info(file_name: &str) -> (&'static str, &'static str) {
    let ext = Path::new(file_name)
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    match ext.as_str() {
        "pdf" => (icons::FILE_TEXT, "PDF"),
        "doc" | "docx" => (icons::FILE_TEXT, "DOC"),
        "ppt" | "pptx" | "key" => (icons::FILE_TEXT, "PPT"),
        "xls" | "xlsx" | "csv" => (icons::FILE_TEXT, "XLS"),
        "md" | "txt" | "rtf" => (icons::FILE_TEXT, "TXT"),
        "png" | "jpg" | "jpeg" | "gif" | "webp" | "heic" | "svg" => (icons::FILE_IMAGE, "IMG"),
        "zip" | "rar" | "7z" => (icons::FOLDER, "ZIP"),
        _ => (icons::FILE, "FILE"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::GenericImageView;

    #[test]
    fn all_embedded_stickers_decode_cleanly_with_expected_dimensions_and_alpha() {
        let specs = [
            (StickerKind::Avatar, false),
            (StickerKind::Hero, false),
            (StickerKind::Tasks, true),
            (StickerKind::Exam, true),
            (StickerKind::Focus, true),
            (StickerKind::Folder, true),
        ];

        for (kind, expect_transparent_corner) in specs {
            let img = image::load_from_memory_with_format(kind.bytes(), image::ImageFormat::Png)
                .unwrap_or_else(|e| panic!("failed to decode {:?}: {e}", kind));
            let (w, h) = img.dimensions();
            assert!(w > 0 && w <= 224, "{:?} width {w} out of bounds", kind);
            assert!(h > 0 && h <= 224, "{:?} height {h} out of bounds", kind);
            if expect_transparent_corner {
                let rgba = img.to_rgba8();
                assert_eq!(
                    rgba.get_pixel(0, 0)[3],
                    0,
                    "{:?} should preserve transparent corner alpha",
                    kind
                );
            }
        }
    }

    #[test]
    fn evict_unused_for_tab_drops_only_irrelevant_textures() {
        let ctx = Context::default();
        let all = [
            StickerKind::Hero,
            StickerKind::Avatar,
            StickerKind::Tasks,
            StickerKind::Exam,
            StickerKind::Focus,
            StickerKind::Folder,
        ];
        for kind in all {
            assert!(load_or_get_texture(&ctx, kind).is_some());
        }

        evict_unused_for_tab(&ctx, crate::state::AppTab::Settings);
        ctx.data(|d| {
            assert!(d.get_temp::<TextureHandle>(egui::Id::new(StickerKind::Avatar.key())).is_some());
            for kind in [
                StickerKind::Hero,
                StickerKind::Tasks,
                StickerKind::Exam,
                StickerKind::Focus,
                StickerKind::Folder,
            ] {
                assert!(
                    d.get_temp::<TextureHandle>(egui::Id::new(kind.key())).is_none(),
                    "{:?} should be evicted on Settings tab",
                    kind
                );
            }
        });

        assert!(load_or_get_texture(&ctx, StickerKind::Exam).is_some());
        assert!(load_or_get_texture(&ctx, StickerKind::Hero).is_some());
        evict_unused_for_tab(&ctx, crate::state::AppTab::ExamPrep);
        ctx.data(|d| {
            assert!(d.get_temp::<TextureHandle>(egui::Id::new(StickerKind::Avatar.key())).is_some());
            assert!(d.get_temp::<TextureHandle>(egui::Id::new(StickerKind::Exam.key())).is_some());
            assert!(d.get_temp::<TextureHandle>(egui::Id::new(StickerKind::Hero.key())).is_none());
        });
    }
}
