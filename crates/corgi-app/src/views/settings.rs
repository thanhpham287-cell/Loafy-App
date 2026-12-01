//! Settings & Backup view: clean 2-column setting rows inspired by macOS / Linear.

use std::path::PathBuf;

use corgi_core::backup::{create_backup, list_backups, restore_backup};
use corgi_core::{
    default_workspace_root, normalize_nfc, save_workspace_root_pointer,
    ColorScheme as CoreColorScheme, ThemeMode as CoreThemeMode, Workspace,
};
use corgi_ui::{
    icons, ActionButton, Badge, BadgeTone, ButtonSize, ColorScheme as UiColorScheme, Card, Modal,
    Palette, SegmentedControl, SegmentedOption, UiExt, UiMetrics,
};
use egui::{DragValue, RichText, Rounding, Sense, Slider, Stroke, TextEdit, Ui, Vec2};

use crate::state::{core_to_ui_scheme, core_to_ui_theme, AppState};
use crate::stickers::{show_sticker, StickerKind};
use crate::views::study_state::{
    expand_tilde, file_manager_label, format_bytes, format_timestamp_vi, open_path_in_os,
    reveal_path_in_file_manager,
};

#[derive(Clone)]
enum BackupRowAction {
    RevealInFinder(PathBuf),
    AskRestore(PathBuf),
}

pub fn show(ui: &mut Ui, state: &mut AppState) {
    let p = Palette::of(ui.ctx());
    let m = UiMetrics::of(ui.ctx());

    ensure_settings_view_initialized(state);

    egui::ScrollArea::vertical()
        .id_salt("settings_main_scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            let max_w = m.reading_max_width.min(ui.available_width());
            let side_pad = ((ui.available_width() - max_w) * 0.5).max(0.0);
            ui.horizontal_top(|ui| {
                if side_pad > 0.0 {
                    ui.add_space(side_pad);
                }
                ui.vertical(|ui| {
                    ui.set_max_width(max_w);

            // Header with Corgi sticker
            ui.horizontal(|ui| {
                show_sticker(ui, StickerKind::Avatar, 40.0);
                ui.add_space(6.0);
                ui.vertical(|ui| {
                    ui.section_title("Cài đặt");
                    ui.muted_label("Chỉnh giao diện, lịch ôn tập và sao lưu dữ liệu.");
                });
            });

            ui.space_md();

            // ── 1. APPEARANCE & STUDY PREFERENCES ────────────────────────────
            Card::new().heading("Giao diện & Học tập").show(ui, |ui| {
                // Row: Theme mode
                setting_row(
                    ui,
                    "Màu giao diện",
                    "Chọn Sáng, Tối hoặc tự đổi lúc 18h–6h",
                    &p,
                    &m,
                    |ui| {
                        let mut cur_theme = state.workspace.settings.theme;
                        if SegmentedControl::new(
                            &mut cur_theme,
                            vec![
                                SegmentedOption::new(CoreThemeMode::Light, "Sáng"),
                                SegmentedOption::new(CoreThemeMode::Dark, "Tối"),
                                SegmentedOption::new(CoreThemeMode::Auto, "Giao diện tự đổi"),
                            ],
                        )
                        .show(ui)
                        {
                            state.workspace.settings.theme = cur_theme;
                            save_settings_and_sync_theme(ui.ctx(), state);
                        }
                    },
                );

                ui.separator();

                // Row: Color scheme across entire app (BA04) with live swatch preview
                setting_row(
                    ui,
                    "Bảng màu toàn app",
                    "Chọn Xanh rêu, Xanh lam hoặc Kem ấm (xem trước và lưu tự động)",
                    &p,
                    &m,
                    |ui| {
                        let resolved_mode = core_to_ui_theme(state.workspace.settings.theme).resolve();
                        ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing = Vec2::new(8.0, 6.0);
                            for (core_scheme, ui_scheme, label) in [
                                (CoreColorScheme::Matcha, UiColorScheme::Matcha, "Xanh rêu"),
                                (CoreColorScheme::Ocean, UiColorScheme::Ocean, "Xanh lam"),
                                (
                                    CoreColorScheme::WarmCream,
                                    UiColorScheme::WarmCream,
                                    "Kem ấm",
                                ),
                            ] {
                                let preview_p =
                                    Palette::for_resolved_scheme(resolved_mode, ui_scheme);
                                let selected = state.workspace.settings.color_scheme == core_scheme;
                                let frame = egui::Frame::none()
                                    .fill(if selected {
                                        preview_p.selected_bg
                                    } else {
                                        preview_p.card
                                    })
                                    .stroke(Stroke::new(
                                        if selected { 2.0_f32 } else { 1.0_f32 },
                                        if selected {
                                            preview_p.primary
                                        } else {
                                            preview_p.border
                                        },
                                    ))
                                    .rounding(Rounding::same(m.radius_sm))
                                    .inner_margin(egui::Margin::symmetric(10.0, 6.0));
                                let resp = frame
                                    .show(ui, |ui| {
                                        ui.horizontal(|ui| {
                                            ui.spacing_mut().item_spacing.x = 4.0;
                                            for swatch in [
                                                preview_p.bg,
                                                preview_p.card,
                                                preview_p.primary,
                                            ] {
                                                let (r, _) = ui.allocate_exact_size(
                                                    Vec2::splat(12.0),
                                                    Sense::hover(),
                                                );
                                                ui.painter().circle_filled(r.center(), 5.5, swatch);
                                                ui.painter().circle_stroke(
                                                    r.center(),
                                                    5.5,
                                                    Stroke::new(1.0_f32, preview_p.border_strong),
                                                );
                                            }
                                            ui.add_space(2.0);
                                            ui.label(
                                                RichText::new(label)
                                                    .size(m.font_sm)
                                                    .color(if selected {
                                                        preview_p.primary
                                                    } else {
                                                        preview_p.text_strong
                                                    })
                                                    .strong(),
                                            );
                                        });
                                    })
                                    .response
                                    .interact(Sense::click());
                                if resp.hovered() {
                                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                                }
                                if resp.clicked() && !selected {
                                    state.workspace.settings.color_scheme = core_scheme;
                                    let _ = core_to_ui_scheme(core_scheme);
                                    save_settings_and_sync_theme(ui.ctx(), state);
                                }
                            }
                        });
                    },
                );

                ui.separator();

                // Row: Font size
                setting_row(
                    ui,
                    "Cỡ chữ hiển thị",
                    "Phóng to hoặc thu nhỏ toàn bộ chữ trong app",
                    &p,
                    &m,
                    |ui| {
                        ui.horizontal(|ui| {
                            let mut preset = if state.workspace.settings.font_size <= 13.0 {
                                0u8
                            } else if state.workspace.settings.font_size >= 15.5 {
                                2u8
                            } else {
                                1u8
                            };
                            if SegmentedControl::new(
                                &mut preset,
                                vec![
                                    SegmentedOption::new(0u8, "Nhỏ"),
                                    SegmentedOption::new(1u8, "Vừa"),
                                    SegmentedOption::new(2u8, "Lớn"),
                                ],
                            )
                            .show(ui)
                            {
                                state.workspace.settings.font_size = match preset {
                                    0 => 12.5,
                                    2 => 16.0,
                                    _ => 14.0,
                                };
                                save_settings_and_sync_theme(ui.ctx(), state);
                            }

                            ui.add_space(6.0);
                            let mut font_scale =
                                (state.workspace.settings.font_size / 14.0).clamp(0.75, 1.60);
                            let slider = Slider::new(&mut font_scale, 0.85..=1.40)
                                .step_by(0.05)
                                .show_value(false);
                            if ui.add(slider).changed() {
                                state.workspace.settings.font_size =
                                    (14.0 * font_scale * 10.0).round() / 10.0;
                                save_settings_and_sync_theme(ui.ctx(), state);
                            }
                            ui.muted_label(format!("{:.0}%", font_scale * 100.0));
                        });
                    },
                );

                ui.separator();

                // Row: Pomodoro durations (L08: always pair each label with its input in left-to-right reading order)
                setting_row(
                    ui,
                    "Thời lượng Tập trung",
                    "Số phút cho mỗi phiên học và giờ nghỉ",
                    &p,
                    &m,
                    |ui| {
                        ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing = Vec2::new(10.0, 6.0);

                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 4.0;
                                ui.muted_label("Tập trung:");
                                let mut work = state.workspace.settings.pomodoro_work_minutes;
                                if ui
                                    .add(
                                        DragValue::new(&mut work)
                                            .range(1..=crate::state::MAX_CUSTOM_FOCUS_MINUTES)
                                            .suffix(" phút"),
                                    )
                                    .changed()
                                {
                                    state.workspace.settings.pomodoro_work_minutes = work;
                                    if !state.pomodoro.running {
                                        state.pomodoro.set_mode(
                                            &state.workspace.settings,
                                            state.pomodoro.mode,
                                        );
                                    }
                                    save_settings_only(state);
                                }
                            });

                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 4.0;
                                ui.muted_label("Nghỉ ngắn:");
                                let mut sb = state.workspace.settings.pomodoro_short_break_minutes;
                                if ui
                                    .add(DragValue::new(&mut sb).range(1..=30).suffix(" phút"))
                                    .changed()
                                {
                                    state.workspace.settings.pomodoro_short_break_minutes = sb;
                                    if !state.pomodoro.running
                                        && state.pomodoro.mode == corgi_core::PomodoroSessionKind::ShortBreak
                                    {
                                        state.pomodoro.set_mode(
                                            &state.workspace.settings,
                                            state.pomodoro.mode,
                                        );
                                    }
                                    save_settings_only(state);
                                }
                            });

                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 4.0;
                                ui.muted_label("Nghỉ dài:");
                                let mut lb = state.workspace.settings.pomodoro_long_break_minutes;
                                if ui
                                    .add(DragValue::new(&mut lb).range(5..=60).suffix(" phút"))
                                    .changed()
                                {
                                    state.workspace.settings.pomodoro_long_break_minutes = lb;
                                    if !state.pomodoro.running
                                        && state.pomodoro.mode == corgi_core::PomodoroSessionKind::LongBreak
                                    {
                                        state.pomodoro.set_mode(
                                            &state.workspace.settings,
                                            state.pomodoro.mode,
                                        );
                                    }
                                    save_settings_only(state);
                                }
                            });
                        });
                    },
                );
            });

            ui.space_md();

            // ── 2. WORKSPACE PATH ────────────────────────────────────────────
            Card::new()
                .heading("Thư mục dữ liệu")
                .subtitle("Nơi lưu toàn bộ ghi chú, việc cần làm và tài liệu trên máy.")
                .show(ui, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.muted_label("Đang dùng:");
                        let root_display = normalize_nfc(&state.workspace.root.to_string_lossy());
                        ui.add(
                            Badge::new(&root_display)
                                .tone(BadgeTone::Primary)
                                .icon(icons::FOLDER_OPEN),
                        );

                        if ui
                            .add(
                                ActionButton::secondary(format!("Mở {}", file_manager_label()))
                                    .icon(icons::EXTERNAL_LINK)
                                    .size(ButtonSize::Small),
                            )
                            .clicked()
                        {
                            let _ = open_path_in_os(&state.workspace.root);
                        }
                    });

                    ui.space_sm();
                    ui.horizontal_wrapped(|ui| {
                        ui.add(
                            TextEdit::singleline(&mut state.study.settings.workspace_path_input)
                                .hint_text("~/CorgiStudy")
                                .desired_width((ui.available_width() - 250.0).max(200.0)),
                        );

                        if ui
                            .add(
                                ActionButton::primary("Áp dụng")
                                    .icon(icons::CHECK)
                                    .size(ButtonSize::Small),
                            )
                            .clicked()
                        {
                            let target = expand_tilde(&state.study.settings.workspace_path_input);
                            switch_workspace_root(ui.ctx(), state, target);
                        }

                        if ui
                            .add(ActionButton::secondary("Mặc định").size(ButtonSize::Small))
                            .on_hover_text("Đặt lại về ~/CorgiStudy")
                            .clicked()
                        {
                            let def_root = default_workspace_root();
                            state.study.settings.workspace_path_input =
                                def_root.to_string_lossy().to_string();
                            switch_workspace_root(ui.ctx(), state, def_root);
                        }
                    });
                });

            ui.space_md();

            // ── 3. ZIP BACKUP & RESTORE ──────────────────────────────────────
            Card::new()
                .heading("Sao lưu & Khôi phục")
                .subtitle("Đóng gói dữ liệu thành file .zip để mang sang máy khác hoặc dự phòng.")
                .show(ui, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        if ui
                            .add(
                                ActionButton::primary("Sao lưu ngay")
                                    .icon(icons::DOWNLOAD)
                                    .size(ButtonSize::Medium),
                            )
                            .clicked()
                        {
                            let _ = state.workspace.save_all();
                            match create_backup(&state.workspace.root, None) {
                                Ok(zip_path) => {
                                    refresh_backups_list(state);
                                    let fname = zip_path
                                        .file_name()
                                        .and_then(|s| s.to_str())
                                        .unwrap_or("backup.zip");
                                    state.toasts.success(format!("Đã tạo: {fname}"));
                                }
                                Err(err) => {
                                    state.toasts.error("Không sao lưu được", Some(err.to_string()));
                                }
                            }
                        }

                        if ui
                            .add(
                                ActionButton::secondary("Làm mới")
                                    .icon(icons::REFRESH)
                                    .size(ButtonSize::Medium),
                            )
                            .clicked()
                        {
                            refresh_backups_list(state);
                        }

                        if ui
                            .add(
                                ActionButton::secondary("Mở thư mục")
                                    .icon(icons::FOLDER_OPEN)
                                    .size(ButtonSize::Medium),
                            )
                            .clicked()
                        {
                            let _ = open_path_in_os(&state.workspace.backups_dir());
                        }
                    });

                    ui.space_sm();

                    ui.horizontal_wrapped(|ui| {
                        ui.muted_label("Khôi phục từ file:");
                        ui.add(
                            TextEdit::singleline(
                                &mut state.study.settings.manual_restore_zip_input,
                            )
                            .hint_text("Đường dẫn tới file .zip...")
                            .desired_width((ui.available_width() - 240.0).max(160.0)),
                        );
                        if ui
                            .add(
                                ActionButton::secondary("Khôi phục")
                                    .icon(icons::UPLOAD)
                                    .size(ButtonSize::Small),
                            )
                            .clicked()
                        {
                            let raw = state.study.settings.manual_restore_zip_input.trim();
                            if raw.is_empty() {
                                state.toasts.warning("Chưa nhập đường dẫn file .zip");
                            } else {
                                let path = expand_tilde(raw);
                                if !path.is_file() {
                                    state.toasts.error(
                                        "Không thấy file .zip",
                                        Some(path.to_string_lossy().to_string()),
                                    );
                                } else {
                                    state.study.settings.pending_restore_zip = Some(path);
                                }
                            }
                        }
                    });

                    ui.space_sm();
                    ui.muted_label(format!(
                        "Bản sao lưu đã tạo ({})",
                        state.study.settings.backups.len()
                    ));
                    ui.space_xs();

                    if state.study.settings.backups.is_empty() {
                        ui.muted_label("Chưa có bản sao lưu nào. Bấm \"Sao lưu ngay\" để tạo bản đầu tiên.");
                    } else {
                        let mut row_action: Option<BackupRowAction> = None;

                        for info in &state.study.settings.backups {
                            egui::Frame::none()
                                .fill(p.surface)
                                .stroke(Stroke::new(1.0_f32, p.border))
                                .rounding(egui::Rounding::same(m.radius_sm))
                                .inner_margin(egui::Margin::symmetric(12.0, 8.0))
                                .show(ui, |ui| {
                                    ui.set_min_width(ui.available_width());
                                    let row_w = ui.available_width();
                                    let left_w = (row_w - 230.0 * m.font_scale.max(1.0) - 12.0)
                                        .max(120.0);
                                    ui.horizontal(|ui| {
                                        ui.vertical(|ui| {
                                            ui.set_width(left_w);
                                            ui.set_max_width(left_w);
                                            ui.add(
                                                egui::Label::new(
                                                    RichText::new(&info.file_name)
                                                        .size(m.font_md)
                                                        .color(p.text_strong)
                                                        .strong(),
                                                )
                                                .truncate(),
                                            );
                                            ui.muted_label(format!(
                                                "{} · {}",
                                                format_bytes(info.size_bytes),
                                                format_timestamp_vi(info.modified_ms)
                                            ));
                                        });

                                        ui.with_layout(
                                            egui::Layout::right_to_left(egui::Align::Center),
                                            |ui| {
                                                if ui
                                                    .add(
                                                        ActionButton::secondary("Khôi phục")
                                                            .icon(icons::UPLOAD)
                                                            .size(ButtonSize::Small),
                                                    )
                                                    .clicked()
                                                {
                                                    row_action = Some(BackupRowAction::AskRestore(
                                                        info.path.clone(),
                                                    ));
                                                }
                                                if ui
                                                    .add(
                                                        ActionButton::ghost(file_manager_label())
                                                            .icon(icons::FOLDER_OPEN)
                                                            .size(ButtonSize::Small),
                                                    )
                                                    .clicked()
                                                {
                                                    row_action =
                                                        Some(BackupRowAction::RevealInFinder(
                                                            info.path.clone(),
                                                        ));
                                                }
                                            },
                                        );
                                    });
                                });
                            ui.add_space(4.0);
                        }

                        if let Some(act) = row_action {
                            match act {
                                BackupRowAction::RevealInFinder(path) => {
                                    let _ = reveal_path_in_file_manager(&path);
                                }
                                BackupRowAction::AskRestore(path) => {
                                    state.study.settings.pending_restore_zip = Some(path);
                                }
                            }
                        }
                    }
                });

                ui.space_lg();
                });
            });
        });

    render_restore_confirm_modal(ui.ctx(), state);
}

fn setting_row(
    ui: &mut Ui,
    title: &str,
    hint: &str,
    p: &Palette,
    m: &UiMetrics,
    control: impl FnOnce(&mut Ui),
) {
    ui.add_space(4.0);
    let avail_w = ui.available_width();
    if avail_w < 680.0 || m.font_scale > 1.10 {
        ui.vertical(|ui| {
            ui.label(
                RichText::new(title)
                    .size(m.font_md)
                    .color(p.text_strong)
                    .strong(),
            );
            ui.label(RichText::new(hint).size(m.font_xs).color(p.text_muted));
            ui.add_space(6.0);
            control(ui);
        });
    } else {
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.set_min_width(230.0);
                ui.set_max_width((avail_w * 0.42).max(230.0));
                ui.label(
                    RichText::new(title)
                        .size(m.font_md)
                        .color(p.text_strong)
                        .strong(),
                );
                ui.label(RichText::new(hint).size(m.font_xs).color(p.text_muted));
            });

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                    control(ui);
                });
            });
        });
    }
    ui.add_space(4.0);
}

fn ensure_settings_view_initialized(state: &mut AppState) {
    let root_changed = state.study.settings.initialized_root.as_ref() != Some(&state.workspace.root);
    if root_changed {
        state.study.settings.initialized_root = Some(state.workspace.root.clone());
        state.study.settings.workspace_path_input =
            state.workspace.root.to_string_lossy().to_string();
        state.study.settings.backups_loaded = false;
    }

    if !state.study.settings.backups_loaded {
        refresh_backups_list(state);
    }
}

fn refresh_backups_list(state: &mut AppState) {
    match list_backups(&state.workspace.root) {
        Ok(list) => {
            state.study.settings.backups = list;
            state.study.settings.backups_loaded = true;
        }
        Err(_) => {
            state.study.settings.backups.clear();
            state.study.settings.backups_loaded = true;
        }
    }
}

fn switch_workspace_root(ctx: &egui::Context, state: &mut AppState, new_root: PathBuf) {
    if new_root.as_os_str().is_empty() {
        state.toasts.warning("Đường dẫn chưa hợp lệ.");
        return;
    }

    // QA01 / KT01: save any dirty note first; keep draft & current workspace if saving fails.
    if !state.flush_dirty_note() {
        state
            .toasts
            .warning("Chưa lưu được ghi chú đang mở nên chưa đổi thư mục.");
        return;
    }

    if let Err(err) = state.workspace.save_all() {
        state.toasts.error(
            "Không lưu được dữ liệu hiện tại trước khi chuyển",
            Some(err.to_string()),
        );
        return;
    }

    match Workspace::load(&new_root) {
        Ok(mut loaded) => {
            state.study.notes.unload_buffer();
            loaded.settings.workspace_path = Some(new_root.to_string_lossy().to_string());
            let _ = loaded.save_settings();
            if let Err(err) = save_workspace_root_pointer(&new_root) {
                state.toasts.error(
                    "Đã mở thư mục mới nhưng không lưu được lựa chọn khởi động",
                    Some(err.to_string()),
                );
            }
            state.workspace = loaded;
            state.reset_transient_state_after_workspace_reload();
            state.study.settings.initialized_root = None;
            state.sync_theme(ctx);
            state.toasts.success(format!(
                "Đã đổi thư mục sang {}",
                new_root.to_string_lossy()
            ));
        }
        Err(err) => {
            state.toasts.error("Không mở được thư mục", Some(err.to_string()));
        }
    }
}

fn save_settings_and_sync_theme(ctx: &egui::Context, state: &mut AppState) {
    save_settings_only(state);
    state.sync_theme(ctx);
}

fn save_settings_only(state: &mut AppState) {
    state.workspace.revisions.settings = state.workspace.revisions.settings.wrapping_add(1);
    if let Err(err) = state.workspace.save_settings() {
        state.toasts.error("Không lưu được cài đặt", Some(err.to_string()));
    }
}

fn render_restore_confirm_modal(ctx: &egui::Context, state: &mut AppState) {
    let Some(zip_path) = state.study.settings.pending_restore_zip.clone() else {
        return;
    };

    let zip_name = zip_path
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("backup.zip")
        .to_string();

    let mut open = true;
    let mut confirmed = false;

    Modal::new("confirm_restore_backup_modal", &mut open)
        .heading("Khôi phục dữ liệu?")
        .subtitle("Thay thế toàn bộ dữ liệu học tập hiện tại (AppData, Notes, Library, Tasks, Trash) bằng bản sao lưu này. Thư mục Backups và Cache được giữ lại.")
        .footer(|ui| {
            if ui
                .add(ActionButton::danger("Khôi phục ngay").icon(icons::UPLOAD))
                .clicked()
            {
                confirmed = true;
            }
        })
        .show(ctx, |ui| {
            ui.strong_label(format!("File: {zip_name}"));
            ui.space_xs();
            ui.muted_label(format!(
                "Thư mục đích: {}",
                state.workspace.root.to_string_lossy()
            ));
        });

    if !open {
        state.study.settings.pending_restore_zip = None;
        return;
    }

    if confirmed {
        state.study.settings.pending_restore_zip = None;

        match restore_backup(&zip_path, &state.workspace.root) {
            Ok(report) => match Workspace::load(&state.workspace.root) {
                Ok(reloaded) => {
                    state.workspace = reloaded;
                    state.reset_transient_state_after_workspace_reload();
                    state.study.settings.initialized_root = None;
                    state.sync_theme(ctx);
                    refresh_backups_list(state);
                    state.toasts.success(format!(
                        "Đã khôi phục {} file ({})",
                        report.files_restored,
                        format_bytes(report.bytes_written)
                    ));
                }
                Err(err) => {
                    state.toasts.error("Khôi phục xong nhưng không nạp lại được", Some(err.to_string()));
                }
            },
            Err(err) => {
                state.toasts.error("Khôi phục thất bại (dữ liệu cũ vẫn nguyên vẹn)", Some(err.to_string()));
            }
        }
    }
}
