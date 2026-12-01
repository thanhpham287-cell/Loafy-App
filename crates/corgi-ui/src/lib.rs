//! `corgi-ui` — Lightweight design system, Vietnamese font loader, themes, and widgets
//! for CorgiStudy in Pure Rust (`egui 0.29`).

pub mod icons;
pub mod metrics;
pub mod palette;
pub mod theme;
pub mod widgets;

pub use metrics::{
    font_icon, font_semibold, font_serif, icon_family, semibold_family, serif_family, UiExt,
    UiMetrics,
};
pub use palette::{
    blend_opaque, contrast_ratio, ensure_contrast, relative_luminance, with_alpha, ColorScheme,
    CraftCardTone, Palette, ResolvedTheme, ThemeMode,
};
pub use theme::{
    apply_palette_to_style, apply_theme, apply_theme_with_scheme, install_fonts,
    install_fonts_and_theme, install_fonts_and_theme_with_scheme, ICON_FAMILY_NAME,
    MONO_FONT_BYTES, SANS_FONT_BYTES, SANS_SEMIBOLD_BYTES, SEMIBOLD_FAMILY_NAME,
    SERIF_FAMILY_NAME, SERIF_SEMIBOLD_BYTES,
};
pub use widgets::{
    days_in_month, render_markdown, ActionButton, Badge, BadgeTone, ButtonSize, ButtonVariant,
    Card, DateBadge, MarkdownViewer, MiniCalendar, Modal, ProgressRing, QuadrantBadge,
    SegmentedControl, SegmentedOption, SegmentedSize, StatCard, Switch, Tag, TagResponse,
    ToastItem, ToastKind, ToastManager, WeekStrip,
};

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::NaiveDate;
    use egui::{Context, RawInput};

    fn run_frame(ctx: &Context, input: RawInput, mut draw: impl FnMut(&Context, &mut egui::Ui)) {
        let _ = ctx.run(input, |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                draw(ctx, ui);
            });
        });
    }

    #[test]
    fn auto_theme_hours_match_18_to_06_dark_schedule() {
        for hour in 0..24 {
            let resolved = ThemeMode::Auto.resolve_at_hour(hour);
            if !(6..18).contains(&hour) {
                assert_eq!(resolved, ResolvedTheme::Dark, "hour {hour} should be Dark");
            } else {
                assert_eq!(
                    resolved,
                    ResolvedTheme::Light,
                    "hour {hour} should be Light"
                );
            }
        }
        assert_eq!(ThemeMode::Light.resolve_at_hour(22), ResolvedTheme::Light);
        assert_eq!(ThemeMode::Dark.resolve_at_hour(12), ResolvedTheme::Dark);
    }

    #[test]
    fn install_fonts_and_theme_sets_palettes_and_metrics() {
        let ctx = Context::default();

        install_fonts_and_theme(&ctx, ThemeMode::Light, 1.0);
        assert_eq!(Palette::of(&ctx), Palette::warm_paper_matcha());
        assert!(!ctx.style().visuals.dark_mode);
        assert_eq!(UiMetrics::of(&ctx).font_scale, 1.0);

        install_fonts_and_theme(&ctx, ThemeMode::Dark, 1.25);
        assert_eq!(Palette::of(&ctx), Palette::midnight_cafe());
        assert!(ctx.style().visuals.dark_mode);
        assert!((UiMetrics::of(&ctx).font_scale - 1.25).abs() < 1e-6);

        // Embedded fonts should be compact and non-empty.
        assert!(std::hint::black_box(SANS_FONT_BYTES).len() > 10_000);
        assert!(std::hint::black_box(MONO_FONT_BYTES).len() > 10_000);
        assert!(std::hint::black_box(icons::ICON_FONT_BYTES).len() > 1_000);
    }

    #[test]
    fn icon_font_family_persists_across_font_scales() {
        let ctx = Context::default();
        install_fonts_and_theme_with_scheme(&ctx, ThemeMode::Light, ColorScheme::Matcha, 1.0);

        // Simulate in-session scaling 100% -> 115% -> 140% and switching color schemes
        for (mode, scheme, scale) in [
            (ThemeMode::Light, ColorScheme::Matcha, 1.0),
            (ThemeMode::Light, ColorScheme::Matcha, 1.15),
            (ThemeMode::Dark, ColorScheme::Ocean, 1.40),
            (ThemeMode::Light, ColorScheme::WarmCream, 0.85),
        ] {
            apply_theme_with_scheme(&ctx, mode, scheme, scale);
            run_frame(&ctx, RawInput::default(), |_ctx, ui| {
                let _ = ui.add(
                    ActionButton::primary("Bắt đầu")
                        .icon(icons::PLAY)
                        .size(ButtonSize::Small),
                );
                let _ = icons::icon_button(ui, icons::EDIT, "Sửa");
            });

            ctx.fonts(|f| {
                let locked = f.lock();
                let defs = locked.fonts.definitions();
                let icon_fam = defs
                    .families
                    .get(&icon_family())
                    .expect("icon family registered");
                assert_eq!(
                    icon_fam.first().map(String::as_str),
                    Some(icons::ICON_FONT_KEY),
                    "ICON_FONT_KEY must remain first in icon_family at scale {scale}"
                );

                let semibold_fam = defs
                    .families
                    .get(&semibold_family())
                    .expect("semibold family registered");
                let icon_pos = semibold_fam
                    .iter()
                    .position(|k| k == icons::ICON_FONT_KEY)
                    .expect("ICON_FONT_KEY in semibold_family");
                let sans_sb_pos = semibold_fam
                    .iter()
                    .position(|k| k == theme::SANS_SEMIBOLD_KEY)
                    .expect("SANS_SEMIBOLD_KEY in semibold_family");
                assert!(
                    icon_pos < sans_sb_pos,
                    "ICON_FONT_KEY must precede Inter-SemiBold (PUA collision guard) at scale {scale}"
                );
                drop(locked);

                assert!(f.has_glyphs(&font_icon(15.0), icons::PLAY));
                assert!(f.has_glyphs(&font_icon(15.0), icons::EDIT));
                assert!(f.has_glyphs(&font_icon(15.0), icons::TRASH));
                assert!(f.has_glyphs(&font_icon(15.0), icons::ARROW_RIGHT));
            });
        }
    }

    #[test]
    fn toast_manager_queues_and_expires() {
        let mut toasts = ToastManager::new()
            .with_max_visible(3)
            .with_default_duration(2.0);
        assert!(toasts.is_empty());

        toasts.info("One");
        toasts.success("Two");
        toasts.warning("Three");
        toasts.error("Four", Some("Detail".into()));

        // Capped at max_visible = 3.
        assert_eq!(toasts.len(), 3);

        toasts.prune_at(10.0);
        assert_eq!(toasts.len(), 3);

        // Info/Success/Warning expire at 10 + 2.0 + 0.25 = 12.25; Error has 6.0s duration.
        toasts.prune_at(13.0);
        assert_eq!(toasts.len(), 1);

        toasts.prune_at(17.0);
        assert!(toasts.is_empty());

        // Deduplicates identical toasts and replaces by prefix.
        toasts.info("Đã lưu");
        toasts.info("Đã lưu");
        assert_eq!(toasts.len(), 1);

        toasts.replace_info_prefix("Giao diện:", "Giao diện: Sáng");
        toasts.replace_info_prefix("Giao diện:", "Giao diện: Tối");
        assert_eq!(toasts.len(), 2);
    }

    #[test]
    fn badge_tones_meet_wcag_aa_across_all_schemes_and_modes() {
        let tones = [
            BadgeTone::Primary,
            BadgeTone::Success,
            BadgeTone::Warning,
            BadgeTone::Danger,
            BadgeTone::Info,
            BadgeTone::Neutral,
        ];
        let palettes = [
            ("Matcha Light", Palette::warm_paper_matcha()),
            ("Matcha Dark", Palette::midnight_cafe()),
            ("Ocean Light", Palette::ocean_light()),
            ("Ocean Dark", Palette::ocean_dark()),
            ("WarmCream Light", Palette::warm_cream_light()),
            ("WarmCream Dark", Palette::warm_cream_dark()),
        ];
        for (name, p) in palettes {
            for tone in tones {
                let fg = tone.foreground(&p);
                let bg = tone.background(&p);
                let ratio = contrast_ratio(fg, bg);
                assert!(
                    ratio >= 4.5,
                    "Badge contrast failed for {name}/{tone:?}: {ratio:.2}"
                );
            }
        }
    }

    #[test]
    fn headless_render_smoke_test_all_widgets() {
        let ctx = Context::default();
        install_fonts_and_theme(&ctx, ThemeMode::Light, 1.0);

        let mut modal_open = true;
        let today = NaiveDate::from_ymd_opt(2026, 11, 30).unwrap();
        let mut visible_month = today;
        let marked = [today];
        let mut toasts = ToastManager::new();
        toasts.success("Đã lưu ghi chú tiếng Việt!");

        run_frame(&ctx, RawInput::default(), |ctx, ui| {
            ui.section_title("Học tập cùng CorgiStudy");
            ui.muted_label("Kiểm tra giao diện tiếng Việt có dấu đầy đủ: ă â đ ê ô ơ ư.");
            ui.space_sm();

            Card::new()
                .heading("Tổng quan")
                .subtitle("Hôm nay")
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.add(
                            StatCard::new("Pomodoro", "4")
                                .subtitle("100 phút")
                                .icon(icons::PLAY),
                        );
                        ui.add(
                            ProgressRing::new(0.65)
                                .size(120.0)
                                .center_text("16:15")
                                .subtitle("Tập trung"),
                        );
                        ui.add(ProgressRing::new(f32::NAN).size(64.0));
                        ui.add(ProgressRing::new(1.5).size(64.0));
                    });

                    ui.horizontal(|ui| {
                        ui.add(Badge::new("Đang học").tone(BadgeTone::Success));
                        ui.add(QuadrantBadge::new(1));
                        ui.add(QuadrantBadge::new(2).compact(true));
                        let _ = Tag::new("Giải tích").removable(true).show(ui);
                    });
                });

            ui.space_md();
            MarkdownViewer::new().show(
                ui,
                "# Ghi chú\n\n- [x] Ôn **Toán rời rạc**\n- [ ] Đọc *chương 3* với `O(n log n)`\n\n> Trích dẫn hay\n\n| Môn | Điểm |\n| --- | --- |\n| Giải tích | 9.0 |\n\n```rust\nlet x = 42;\n```\n\n[Link](https://example.com)\n",
            );

            ui.space_md();
            ui.add(DateBadge::new(today).today(true));
            let _ = WeekStrip::new(today).today(today).marked_dates(&marked).show(ui);
            let _ = MiniCalendar::new(&mut visible_month, today)
                .today(today)
                .marked_dates(&marked)
                .show(ui);

            Modal::new("quick_add", &mut modal_open)
                .heading("Thêm nhanh")
                .subtitle("Nhấn Esc để đóng")
                .footer(|ui| {
                    let _ = ui.button("Lưu");
                })
                .show(ctx, |ui| {
                    ui.label("Nội dung modal");
                });

            toasts.show(ctx);
        });
        assert!(modal_open);

        // Pressing Escape should close the modal.
        let mut esc_input = RawInput::default();
        esc_input.events.push(egui::Event::Key {
            key: egui::Key::Escape,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        });
        run_frame(&ctx, esc_input, |ctx, _ui| {
            Modal::new("quick_add", &mut modal_open)
                .heading("Thêm nhanh")
                .show(ctx, |ui| {
                    ui.label("Nội dung modal");
                });
        });
        assert!(!modal_open);
    }

    #[test]
    fn calendar_days_in_month_handles_leap_years() {
        assert_eq!(days_in_month(2024, 2), 29);
        assert_eq!(days_in_month(2025, 2), 28);
        assert_eq!(days_in_month(2026, 11), 30);
        assert_eq!(days_in_month(2026, 12), 31);
    }

    #[test]
    fn markdown_lists_empty_tasks_and_inline_styles_render_cleanly() {
        let ctx = Context::default();
        install_fonts_and_theme(&ctx, ThemeMode::Dark, 1.0);
        run_frame(&ctx, RawInput::default(), |_ctx, ui| {
            MarkdownViewer::new().show(
                ui,
                "- [ ]\n- [x] xong\n- một\n1. hai\n**đậm** *nghiêng* ~~gạch~~",
            );
        });
    }
}
