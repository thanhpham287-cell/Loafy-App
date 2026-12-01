//! Notes & Markdown Notebook view styled after Craft:
//! centered reading sheet, auto-opens today's note, collapsible sidebar, compact Markdown toolbar,
//! and live GFM split preview.

use std::time::Instant;

use chrono::{Local, NaiveDate};
use corgi_core::NoteIndexItem;
use corgi_ui::{
    font_icon, font_semibold, icons, with_alpha, ActionButton, Badge, BadgeTone, ButtonSize,
    Card, MiniCalendar, Palette, SegmentedControl, SegmentedOption, SegmentedSize, UiExt,
    UiMetrics,
};
use egui::{
    Align2, Color32, CursorIcon, FontFamily, FontId, Frame, Key, Margin, Modifiers, Pos2, Rect,
    RichText, Rounding, ScrollArea, Sense, Stroke, TextEdit, Ui, Vec2,
};

use crate::state::AppState;
use crate::stickers::{show_sticker, StickerKind};
use crate::views::note_editor::{
    apply_inline_style, char_to_byte_idx, cursor_inline_style_active, inline_markdown_layouter,
    parse_markdown_to_blocks, serialize_blocks_to_markdown, NoteBlock,
};
use crate::views::study_state::{format_timestamp_vi, parse_hex_color, NotesSubTab};

pub fn show(ui: &mut Ui, state: &mut AppState) {
    let p = Palette::of(ui.ctx());
    let m = UiMetrics::of(ui.ctx());
    let today = Local::now().date_naive();

    refresh_marked_dates_if_needed(state);
    auto_open_initial_note_if_needed(state, today);

    let total_width = ui.available_width();
    let left_width = 264.0_f32.min((total_width * 0.30).max(220.0));
    let avail_height = (ui.available_height() - 12.0).max(320.0);

    ui.horizontal_top(|ui| {
        ui.set_min_height(avail_height);
        ui.spacing_mut().item_spacing.x = m.space_md;

        // ── LEFT PANE: MASTER LIST (collapsible via QA06) ────────────────────
        if !state.study.notes.sidebar_collapsed {
            ui.vertical(|ui| {
                ui.set_width(left_width);
                ui.set_min_height(avail_height);

                Frame::none()
                    .fill(p.surface)
                    .stroke(Stroke::new(1.0_f32, p.border))
                    .rounding(Rounding::same(m.radius_lg))
                    .inner_margin(Margin::same(12.0))
                    .show(ui, |ui| {
                        ui.set_width((left_width - 24.0).max(190.0));
                        ui.set_min_height((avail_height - 24.0).max(280.0));

                        let mut sub_tab = state.study.notes.tab;
                        if SegmentedControl::new(
                            &mut sub_tab,
                            vec![
                                SegmentedOption::new(NotesSubTab::Daily, "Nhật ký")
                                    .icon(icons::FILE_TEXT),
                                SegmentedOption::new(NotesSubTab::SubjectNotes, "Theo môn")
                                    .icon(icons::FOLDER_OPEN),
                            ],
                        )
                        .size(SegmentedSize::Small)
                        .show(ui)
                        {
                            switch_notes_tab(state, sub_tab);
                            auto_open_initial_note_if_needed(state, today);
                        }

                        ui.add_space(10.0);

                        match state.study.notes.tab {
                            NotesSubTab::Daily => render_daily_sidebar(ui, state, today, &p, &m),
                            NotesSubTab::SubjectNotes => {
                                render_subject_notes_sidebar(ui, state, &p, &m)
                            }
                        }
                    });
            });
        }

        // ── RIGHT PANE: WRITING WORKSPACE ────────────────────────────────────
        ui.vertical(|ui| {
            ui.set_min_width(ui.available_width().max(240.0));
            ui.set_min_height(avail_height);
            render_note_workspace(ui, state, today, &p, &m);
        });
    });
}

fn note_display_title(meta: &NoteIndexItem) -> String {
    if let Some(ref iso) = meta.date {
        if let Ok(d) = NaiveDate::parse_from_str(iso, "%Y-%m-%d") {
            return format!("Nhật ký ngày {}", d.format("%d/%m/%Y"));
        }
    }
    meta.title.clone()
}

fn auto_open_initial_note_if_needed(state: &mut AppState, today: NaiveDate) {
    if state.study.notes.open_note_id.is_some() {
        return;
    }
    match state.study.notes.tab {
        NotesSubTab::Daily => {
            open_or_create_daily(state, today);
        }
        NotesSubTab::SubjectNotes => {
            let subj_filter = state.selected_subject_id.as_deref();
            let latest = state
                .workspace
                .notes_index
                .iter()
                .filter(|n| n.date.is_none())
                .filter(|n| match subj_filter {
                    Some(sid) => n.subject_id.as_deref() == Some(sid),
                    None => true,
                })
                .max_by_key(|n| n.updated_at)
                .cloned();
            if let Some(item) = latest {
                open_existing_note(state, &item);
            }
        }
    }
}

fn refresh_marked_dates_if_needed(state: &mut AppState) {
    let rev = state.workspace.revisions.notes;
    if state.study.notes.cached_notes_rev == rev {
        return;
    }
    let mut dates: Vec<NaiveDate> = state
        .workspace
        .notes_index
        .iter()
        .filter_map(|n| n.date.as_deref())
        .filter_map(|iso| NaiveDate::parse_from_str(iso, "%Y-%m-%d").ok())
        .collect();
    dates.sort_unstable();
    dates.dedup();
    state.study.notes.marked_dates = dates;
    state.study.notes.cached_notes_rev = rev;
}

fn switch_notes_tab(state: &mut AppState, next_tab: NotesSubTab) {
    if !state.flush_dirty_note() {
        return;
    }
    state.study.notes.unload_buffer();
    state.study.notes.tab = next_tab;
}

fn open_existing_note(state: &mut AppState, item: &NoteIndexItem) {
    if state.study.notes.open_note_id.as_deref() == Some(item.id.as_str()) {
        return;
    }
    if !state.flush_dirty_note() {
        return;
    }
    state.study.notes.unload_buffer();

    match state.workspace.load_note_content(item) {
        Ok(body) => {
            state.study.notes.open_note_id = Some(item.id.clone());
            state.study.notes.editor_buffer = body;
            state.study.notes.dirty = false;
            state.study.notes.last_edit_at = None;
            state.study.notes.last_save_error = None;
            if let Some(ref date_iso) = item.date {
                if let Ok(d) = NaiveDate::parse_from_str(date_iso, "%Y-%m-%d") {
                    state.study.notes.selected_date = d;
                    state.study.notes.visible_month = d;
                }
            }
        }
        Err(err) => {
            state.toasts.error("Không đọc được ghi chú", Some(err.to_string()));
        }
    }
}

fn open_or_create_daily(state: &mut AppState, date: NaiveDate) {
    if !state.flush_dirty_note() {
        return;
    }
    state.study.notes.unload_buffer();
    state.study.notes.selected_date = date;
    state.study.notes.visible_month = date;

    let iso = date.format("%Y-%m-%d").to_string();
    match state.workspace.get_or_create_daily_note(&iso) {
        Ok((item, body)) => {
            state.study.notes.open_note_id = Some(item.id);
            state.study.notes.editor_buffer = body;
            state.study.notes.dirty = false;
            state.study.notes.last_edit_at = None;
            state.study.notes.last_save_error = None;
        }
        Err(err) => {
            state.toasts.error("Không mở được nhật ký", Some(err.to_string()));
        }
    }
}

fn render_daily_sidebar(
    ui: &mut Ui,
    state: &mut AppState,
    today: NaiveDate,
    p: &Palette,
    m: &UiMetrics,
) {
    // Search + Today button on one clean row
    ui.horizontal(|ui| {
        let btn_w = (76.0 * m.font_scale).max(76.0);
        ui.add(
            m.singleline_input(&mut state.study.notes.search_query, "Tìm...")
                .desired_width((ui.available_width() - btn_w - m.space_sm).max(90.0)),
        );
        if ui
            .add(
                ActionButton::primary("Hôm nay")
                    .size(ButtonSize::Medium)
                    .min_width(btn_w),
            )
            .clicked()
        {
            open_or_create_daily(state, today);
        }
    });

    ui.space_sm();

    let marked_snapshot = state.study.notes.marked_dates.clone();
    let selected_date = state.study.notes.selected_date;
    let clicked_day = MiniCalendar::new(&mut state.study.notes.visible_month, selected_date)
        .today(today)
        .marked_dates(&marked_snapshot)
        .show(ui);

    if let Some(day) = clicked_day {
        open_or_create_daily(state, day);
    }

    ui.space_sm();
    ui.separator();
    ui.space_xs();

    let query = state.study.notes.search_query.trim().to_lowercase();
    let mut daily_indices: Vec<usize> = state
        .workspace
        .notes_index
        .iter()
        .enumerate()
        .filter(|(_, n)| n.date.is_some())
        .filter(|(_, n)| {
            query.is_empty()
                || n.title.to_lowercase().contains(&query)
                || n.date
                    .as_deref()
                    .is_some_and(|d| d.to_lowercase().contains(&query))
        })
        .map(|(i, _)| i)
        .collect();

    daily_indices.sort_by(|&a, &b| {
        let da = state.workspace.notes_index[a].date.as_deref().unwrap_or("");
        let db = state.workspace.notes_index[b].date.as_deref().unwrap_or("");
        db.cmp(da)
    });

    ui.muted_label(format!("Nhật ký gần đây ({})", daily_indices.len()));
    ui.space_xs();

    let mut to_open: Option<NoteIndexItem> = None;
    let row_h = 44.0;
    ScrollArea::vertical()
        .id_salt("daily_notes_list")
        .auto_shrink([false, false])
        .show_rows(ui, row_h, daily_indices.len(), |ui, row_range| {
            for row_idx in row_range {
                let idx = daily_indices[row_idx];
                let note = &state.workspace.notes_index[idx];
                let is_open = state.study.notes.open_note_id.as_deref() == Some(note.id.as_str());

                let display_title = note_display_title(note);
                if render_flat_note_row(
                    ui,
                    &display_title,
                    &format_timestamp_vi(note.updated_at),
                    None,
                    is_open,
                    p,
                    m,
                ) {
                    to_open = Some(note.clone());
                }
            }
        });

    if let Some(item) = to_open {
        open_existing_note(state, &item);
    }
}

fn render_subject_notes_sidebar(
    ui: &mut Ui,
    state: &mut AppState,
    p: &Palette,
    m: &UiMetrics,
) {
    // Subject filter
    let current_subj_label = state
        .selected_subject_id
        .as_deref()
        .and_then(|sid| state.workspace.subjects.iter().find(|s| s.id == sid))
        .map(|s| s.name.clone())
        .unwrap_or_else(|| "Tất cả môn học".to_string());

    egui::ComboBox::from_id_salt("notes_subject_filter")
        .selected_text(current_subj_label)
        .width(ui.available_width())
        .show_ui(ui, |ui| {
            if ui
                .selectable_label(state.selected_subject_id.is_none(), "Tất cả môn học")
                .clicked()
            {
                state.selected_subject_id = None;
            }
            for subj in &state.workspace.subjects {
                let selected = state.selected_subject_id.as_deref() == Some(subj.id.as_str());
                if ui.selectable_label(selected, &subj.name).clicked() {
                    state.selected_subject_id = Some(subj.id.clone());
                }
            }
        });

    ui.space_xs();

    // Quick create new note row (L11: matched control height & vertical center alignment)
    ui.horizontal(|ui| {
        let btn_w = (76.0 * m.font_scale).max(76.0);
        let enter_pressed = ui.input(|i| i.key_pressed(egui::Key::Enter));
        let title_resp = ui.add(
            m.singleline_input(
                &mut state.study.notes.new_subject_note_title,
                "Tên ghi chú mới...",
            )
            .desired_width((ui.available_width() - btn_w - m.space_sm).max(90.0)),
        );
        let create_clicked = ui
            .add(
                ActionButton::primary("Tạo")
                    .icon(icons::PLUS)
                    .size(ButtonSize::Medium)
                    .min_width(btn_w),
            )
            .clicked()
            || (title_resp.lost_focus() && enter_pressed);

        if create_clicked {
            create_subject_note_from_input(state);
        }
    });

    ui.space_xs();
    ui.add(
        m.singleline_input(&mut state.study.notes.search_query, "Tìm ghi chú...")
            .desired_width(f32::INFINITY),
    );

    ui.space_xs();
    ui.separator();
    ui.space_xs();

    let query = state.study.notes.search_query.trim().to_lowercase();
    let subj_filter = state.selected_subject_id.as_deref();
    let mut note_indices: Vec<usize> = state
        .workspace
        .notes_index
        .iter()
        .enumerate()
        .filter(|(_, n)| n.date.is_none())
        .filter(|(_, n)| match subj_filter {
            Some(sid) => n.subject_id.as_deref() == Some(sid),
            None => true,
        })
        .filter(|(_, n)| query.is_empty() || n.title.to_lowercase().contains(&query))
        .map(|(i, _)| i)
        .collect();

    note_indices.sort_by(|&a, &b| {
        state.workspace.notes_index[b]
            .updated_at
            .cmp(&state.workspace.notes_index[a].updated_at)
    });

    ui.muted_label(format!("Ghi chú ({})", note_indices.len()));
    ui.space_xs();

    let mut to_open: Option<NoteIndexItem> = None;
    let row_h = 46.0;
    ScrollArea::vertical()
        .id_salt("subject_notes_list")
        .auto_shrink([false, false])
        .show_rows(ui, row_h, note_indices.len(), |ui, row_range| {
            for row_idx in row_range {
                let idx = note_indices[row_idx];
                let note = &state.workspace.notes_index[idx];
                let is_open = state.study.notes.open_note_id.as_deref() == Some(note.id.as_str());
                let subj_meta = note
                    .subject_id
                    .as_deref()
                    .and_then(|sid| state.workspace.subjects.iter().find(|s| s.id == sid))
                    .map(|s| (s.name.as_str(), parse_hex_color(&s.color, p.secondary)));

                let sub_line = match subj_meta {
                    Some((name, _)) => format!("{name} · {}", format_timestamp_vi(note.updated_at)),
                    None => format_timestamp_vi(note.updated_at),
                };
                let dot_color = subj_meta.map(|(_, c)| c);

                if render_flat_note_row(ui, &note.title, &sub_line, dot_color, is_open, p, m) {
                    to_open = Some(note.clone());
                }
            }
        });

    if let Some(item) = to_open {
        open_existing_note(state, &item);
    }
}

fn create_subject_note_from_input(state: &mut AppState) {
    let title = state.study.notes.new_subject_note_title.trim().to_string();
    if title.is_empty() {
        state.toasts.warning("Nhập tên ghi chú trước đã.");
        return;
    }
    if !state.flush_dirty_note() {
        return;
    }
    state.study.notes.unload_buffer();
    let sid = state.selected_subject_id.clone();
    match state.workspace.create_subject_note(sid.as_deref(), title, "") {
        Ok(created) => {
            state.study.notes.new_subject_note_title.clear();
            if let Ok(body) = state.workspace.load_note_content(&created) {
                state.study.notes.open_note_id = Some(created.id);
                state.study.notes.editor_buffer = body;
            }
            state.toasts.success("Đã tạo ghi chú mới");
        }
        Err(err) => {
            state.toasts.error("Không tạo được ghi chú", Some(err.to_string()));
        }
    }
}

fn render_flat_note_row(
    ui: &mut Ui,
    title: &str,
    subtitle: &str,
    dot_color: Option<egui::Color32>,
    is_open: bool,
    p: &Palette,
    m: &UiMetrics,
) -> bool {
    let fill = if is_open {
        with_alpha(p.primary, if p.is_dark { 46 } else { 28 })
    } else {
        egui::Color32::TRANSPARENT
    };

    let resp = Frame::none()
        .fill(fill)
        .rounding(Rounding::same(m.radius_sm))
        .inner_margin(Margin::symmetric(10.0, 6.0))
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.horizontal(|ui| {
                if let Some(dc) = dot_color {
                    let (r, _) = ui.allocate_exact_size(egui::vec2(8.0, 12.0), egui::Sense::hover());
                    ui.painter().circle_filled(r.center(), 3.5, dc);
                }
                ui.add(
                    egui::Label::new(
                        RichText::new(title)
                            .size(m.font_sm)
                            .color(if is_open { p.primary } else { p.text_strong })
                            .strong(),
                    )
                    .truncate(),
                );
            });
            ui.add(
                egui::Label::new(
                    RichText::new(subtitle)
                        .size(m.font_xs)
                        .color(p.text_muted),
                )
                .truncate(),
            );
        })
        .response
        .interact(egui::Sense::click());

    if resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        if !is_open {
            ui.painter().rect_filled(
                resp.rect,
                Rounding::same(m.radius_sm),
                with_alpha(p.surface_alt, 140),
            );
        }
    }
    resp.clicked()
}

fn render_note_workspace(
    ui: &mut Ui,
    state: &mut AppState,
    today: NaiveDate,
    p: &Palette,
    m: &UiMetrics,
) {
    let Some(open_id) = state.study.notes.open_note_id.clone() else {
        Card::new().show(ui, |ui| {
            ui.add_space(16.0);
            ui.horizontal(|ui| {
                show_sticker(ui, StickerKind::Avatar, 56.0);
                ui.add_space(10.0);
                ui.vertical(|ui| {
                    ui.strong_label("Chưa có ghi chú nào cho mục này");
                    ui.muted_label("Nhập tên ở cột trái để tạo mới, hoặc mở nhanh nhật ký hôm nay.");
                });
            });
            ui.space_md();
            let diary_btn = if state.study.notes.tab == NotesSubTab::SubjectNotes {
                ActionButton::secondary("Mở nhật ký hôm nay")
                    .icon(icons::FILE_TEXT)
                    .size(ButtonSize::Small)
            } else {
                ActionButton::primary("Viết nhật ký hôm nay")
                    .icon(icons::FILE_TEXT)
                    .size(ButtonSize::Medium)
            };
            if ui.add(diary_btn).clicked() {
                state.study.notes.tab = NotesSubTab::Daily;
                open_or_create_daily(state, today);
            }
        });
        return;
    };

    let note_meta = state
        .workspace
        .notes_index
        .iter()
        .find(|n| n.id == open_id)
        .cloned();

    let Some(meta) = note_meta else {
        state.study.notes.unload_buffer();
        return;
    };

    let mut trigger_save = false;
    let mut trigger_trash = false;

    if ui.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::S)) {
        trigger_save = true;
    }

    let avail_w = ui.available_width();
    let display_title = note_display_title(&meta);
    let actions_w = 100.0 * m.font_scale.max(1.0);
    let compact_header = avail_w < actions_w + 260.0;

    let render_header_title_group = |ui: &mut Ui, state: &mut AppState| {
        ui.spacing_mut().item_spacing.x = 8.0;

        let toggle_label = if state.study.notes.sidebar_collapsed {
            "Hiện lịch"
        } else {
            "Gập lịch"
        };
        if ui
            .add(
                ActionButton::ghost(toggle_label)
                    .icon(if state.study.notes.sidebar_collapsed {
                        icons::ARROW_RIGHT
                    } else {
                        icons::ARROW_LEFT
                    })
                    .size(ButtonSize::Small),
            )
            .on_hover_text("Gập hoặc mở cột lịch và danh sách ghi chú")
            .clicked()
        {
            state.study.notes.sidebar_collapsed = !state.study.notes.sidebar_collapsed;
        }

        ui.add(
            egui::Label::new(
                RichText::new(&display_title)
                    .size(m.font_lg)
                    .color(p.text_strong)
                    .strong(),
            )
            .truncate(),
        );
        if state.study.notes.dirty {
            ui.add(Badge::new("Chưa lưu").tone(BadgeTone::Warning));
        } else {
            ui.add(Badge::new("Đã lưu").tone(BadgeTone::Success));
        }
        if let Some(sid) = meta.subject_id.as_deref() {
            if let Some(subj) = state.workspace.subjects.iter().find(|s| s.id == sid) {
                let c = parse_hex_color(&subj.color, p.primary);
                ui.add(Badge::new(&subj.name).color(c));
            }
        }
    };

    let render_header_actions = |ui: &mut Ui,
                                 _state: &mut AppState,
                                 trigger_save: &mut bool,
                                 trigger_trash: &mut bool| {
        ui.spacing_mut().item_spacing.x = 6.0;

        if ui
            .add(
                ActionButton::secondary("")
                    .icon(icons::SAVE)
                    .size(ButtonSize::Small),
            )
            .on_hover_text("Lưu ghi chú (⌘S)")
            .clicked()
        {
            *trigger_save = true;
        }

        if ui
            .add(
                ActionButton::danger("")
                    .icon(icons::TRASH)
                    .size(ButtonSize::Small),
            )
            .on_hover_text("Xóa ghi chú")
            .clicked()
        {
            *trigger_trash = true;
        }
    };

    // QA06: Place title & save status on a dedicated row when width is constrained
    if compact_header {
        ui.horizontal_wrapped(|ui| {
            render_header_title_group(ui, state);
        });
        ui.add_space(4.0);
        ui.horizontal_wrapped(|ui| {
            render_header_actions(ui, state, &mut trigger_save, &mut trigger_trash);
        });
    } else {
        let title_max_w = (avail_w - actions_w - 12.0).max(160.0);
        ui.horizontal(|ui| {
            ui.horizontal(|ui| {
                ui.set_max_width(title_max_w);
                render_header_title_group(ui, state);
            });

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 6.0;

                if ui
                    .add(
                        ActionButton::danger("")
                            .icon(icons::TRASH)
                            .size(ButtonSize::Small),
                    )
                    .on_hover_text("Xóa ghi chú")
                    .clicked()
                {
                    trigger_trash = true;
                }

                if ui
                    .add(
                        ActionButton::secondary("")
                            .icon(icons::SAVE)
                            .size(ButtonSize::Small),
                    )
                    .on_hover_text("Lưu ghi chú (⌘S)")
                    .clicked()
                {
                    trigger_save = true;
                }
            });
        });
    }

    if trigger_save {
        let content = state.study.notes.editor_buffer.clone();
        match state.workspace.save_note_content(&open_id, &content) {
            Ok(()) => {
                state.study.notes.dirty = false;
                state.study.notes.last_edit_at = None;
                state.study.notes.last_save_error = None;
                state.toasts.success("Đã lưu ghi chú");
            }
            Err(err) => {
                let msg = err.to_string();
                state.study.notes.last_save_error = Some(msg.clone());
                state.toasts.error("Không lưu được ghi chú", Some(msg));
            }
        }
    }

    if trigger_trash {
        match state.workspace.move_note_to_trash(&open_id) {
            Ok(_) => {
                state.study.notes.unload_buffer();
                state.toasts.info("Đã chuyển ghi chú vào Thùng rác");
            }
            Err(err) => {
                state.toasts.error("Không xóa được ghi chú", Some(err.to_string()));
            }
        }
        return;
    }

    if let Some(err_msg) = state.study.notes.last_save_error.clone() {
        ui.space_xs();
        Frame::none()
            .fill(with_alpha(p.danger, if p.is_dark { 40 } else { 24 }))
            .stroke(Stroke::new(1.0_f32, p.danger))
            .rounding(Rounding::same(m.radius_sm))
            .inner_margin(Margin::symmetric(10.0, 6.0))
            .show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.label(
                        RichText::new(format!(
                            "{} Chưa lưu được bản nháp: {err_msg}",
                            icons::ALERT_CIRCLE
                        ))
                        .size(m.font_sm)
                        .color(p.danger),
                    );
                    if ui
                        .add(ActionButton::primary("Thử lại").size(ButtonSize::Small))
                        .clicked()
                        && state.flush_dirty_note()
                    {
                        state.toasts.success("Đã lưu ghi chú");
                    }
                });
            });
    }

    ui.space_sm();

    // Single unified Word-style document canvas
    let body_height = (ui.available_height() - 12.0).max(240.0);
    let body_avail_w = ui.available_width();
    let sheet_w = body_avail_w.min(860.0);
    let side_pad = ((body_avail_w - sheet_w) * 0.5).max(0.0);

    ui.horizontal_top(|ui| {
        if side_pad > 0.0 {
            ui.add_space(side_pad);
        }
        render_word_document_canvas(ui, state, &open_id, sheet_w, body_height, p, m);
    });
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum MdFormatAction {
    H1,
    H2,
    H3,
    Bold,
    Italic,
    Strike,
    Bullet,
    Numbered,
    Checklist,
    Quote,
    CodeBlock,
    Divider,
}

#[derive(Clone, Copy)]
enum RibbonGlyph {
    Text(&'static str, bool, bool, bool, bool), // text, semibold, italic, strike, mono
    BulletList,
    NumberedList,
    Checklist,
    Quote,
    Table,
    Divider,
}

fn ribbon_divider(ui: &mut Ui, p: &Palette) {
    let (r, _) = ui.allocate_exact_size(Vec2::new(7.0, 20.0), Sense::hover());
    ui.painter().line_segment(
        [
            Pos2::new(r.center().x, r.min.y + 3.0),
            Pos2::new(r.center().x, r.max.y - 3.0),
        ],
        Stroke::new(1.0_f32, p.border),
    );
}

fn ribbon_icon_button(
    ui: &mut Ui,
    glyph: RibbonGlyph,
    tooltip: &str,
    active: bool,
    p: &Palette,
) -> bool {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(28.0), Sense::click());
    if resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    if active {
        ui.painter().rect(
            rect,
            Rounding::same(6.0),
            p.selected_bg,
            Stroke::new(1.2_f32, p.primary),
        );
    } else if resp.hovered() {
        ui.painter().rect(
            rect,
            Rounding::same(6.0),
            p.surface_alt,
            Stroke::new(1.0_f32, p.border),
        );
    }

    let fg = if active || resp.hovered() {
        p.primary
    } else {
        p.text_strong
    };
    let c = rect.center();

    match glyph {
        RibbonGlyph::Text(txt, semibold, italic, strike, mono) => {
            let font = if mono {
                FontId::new(11.5, FontFamily::Monospace)
            } else if semibold {
                font_semibold(13.0)
            } else {
                FontId::proportional(13.0)
            };
            let galley = if italic {
                let mut job = egui::text::LayoutJob::default();
                job.append(
                    txt,
                    0.0,
                    egui::TextFormat {
                        font_id: font,
                        color: fg,
                        italics: true,
                        ..Default::default()
                    },
                );
                ui.painter().layout_job(job)
            } else {
                ui.painter().layout_no_wrap(txt.to_owned(), font, fg)
            };
            let text_pos = Pos2::new(c.x - galley.size().x * 0.5, c.y - galley.size().y * 0.5);
            ui.painter().galley(text_pos, galley, fg);
            if strike {
                ui.painter().line_segment(
                    [Pos2::new(c.x - 5.5, c.y), Pos2::new(c.x + 5.5, c.y)],
                    Stroke::new(1.4_f32, fg),
                );
            }
        }
        RibbonGlyph::BulletList => {
            for dy in [-4.5_f32, 0.0, 4.5] {
                ui.painter()
                    .circle_filled(Pos2::new(c.x - 5.5, c.y + dy), 1.4, p.primary);
                ui.painter().line_segment(
                    [
                        Pos2::new(c.x - 2.0, c.y + dy),
                        Pos2::new(c.x + 6.5, c.y + dy),
                    ],
                    Stroke::new(1.4_f32, fg),
                );
            }
        }
        RibbonGlyph::NumberedList => {
            ui.painter().text(
                Pos2::new(c.x - 5.5, c.y - 3.2),
                Align2::CENTER_CENTER,
                "1",
                font_semibold(9.0),
                p.primary,
            );
            ui.painter().text(
                Pos2::new(c.x - 5.5, c.y + 3.8),
                Align2::CENTER_CENTER,
                "2",
                font_semibold(9.0),
                p.primary,
            );
            for dy in [-3.2_f32, 3.8] {
                ui.painter().line_segment(
                    [
                        Pos2::new(c.x - 1.5, c.y + dy),
                        Pos2::new(c.x + 6.5, c.y + dy),
                    ],
                    Stroke::new(1.4_f32, fg),
                );
            }
        }
        RibbonGlyph::Checklist => {
            let box_r = Rect::from_center_size(Pos2::new(c.x - 4.0, c.y), Vec2::splat(8.5));
            ui.painter().rect_stroke(
                box_r,
                Rounding::same(2.0),
                Stroke::new(1.3_f32, p.primary),
            );
            ui.painter().text(
                box_r.center(),
                Align2::CENTER_CENTER,
                icons::CHECK,
                font_icon(7.5),
                p.primary,
            );
            ui.painter().line_segment(
                [Pos2::new(c.x + 2.0, c.y), Pos2::new(c.x + 7.5, c.y)],
                Stroke::new(1.4_f32, fg),
            );
        }
        RibbonGlyph::Quote => {
            ui.painter().rect_filled(
                Rect::from_min_max(
                    Pos2::new(c.x - 6.0, c.y - 5.5),
                    Pos2::new(c.x - 3.6, c.y + 5.5),
                ),
                Rounding::same(1.0),
                p.primary,
            );
            for dy in [-2.8_f32, 2.8] {
                ui.painter().line_segment(
                    [
                        Pos2::new(c.x - 1.0, c.y + dy),
                        Pos2::new(c.x + 6.5, c.y + dy),
                    ],
                    Stroke::new(1.4_f32, fg),
                );
            }
        }
        RibbonGlyph::Table => {
            let tbl = Rect::from_center_size(c, Vec2::new(14.0, 11.0));
            ui.painter()
                .rect_stroke(tbl, Rounding::same(2.0), Stroke::new(1.3_f32, fg));
            ui.painter().line_segment(
                [
                    Pos2::new(tbl.center().x, tbl.min.y),
                    Pos2::new(tbl.center().x, tbl.max.y),
                ],
                Stroke::new(1.1_f32, fg),
            );
            ui.painter().line_segment(
                [
                    Pos2::new(tbl.min.x, tbl.center().y),
                    Pos2::new(tbl.max.x, tbl.center().y),
                ],
                Stroke::new(1.1_f32, fg),
            );
        }
        RibbonGlyph::Divider => {
            ui.painter().line_segment(
                [Pos2::new(c.x - 7.0, c.y), Pos2::new(c.x + 7.0, c.y)],
                Stroke::new(1.8_f32, fg),
            );
        }
    }

    resp.on_hover_text(tooltip).clicked()
}


enum BlockAction {
    SplitAt { idx: usize, cursor_char: usize },
    BackspaceAtStart(usize),
    FocusPrev(usize),
    FocusNext(usize),
    DeleteBlock(usize),
    AddTableRow(usize),
    RemoveTableRow(usize),
    AddTableCol(usize),
    RemoveTableCol(usize),
}

fn apply_block_action(
    blocks: &mut Vec<NoteBlock>,
    focused_block: &mut usize,
    request_focus_block: &mut Option<(usize, usize)>,
    action: BlockAction,
) {
    match action {
        BlockAction::SplitAt { idx, cursor_char } => {
            if idx >= blocks.len() {
                return;
            }
            enum SplitKind {
                Plain,
                Bullet,
                Numbered,
                Check,
                Quote,
            }
            let (kind, is_empty_list, left, right) = match &blocks[idx] {
                NoteBlock::Paragraph(t) => {
                    let b = char_to_byte_idx(t, cursor_char);
                    (SplitKind::Plain, false, t[..b].to_string(), t[b..].to_string())
                }
                NoteBlock::Heading { text, .. } => {
                    let b = char_to_byte_idx(text, cursor_char);
                    (
                        SplitKind::Plain,
                        false,
                        text[..b].to_string(),
                        text[b..].to_string(),
                    )
                }
                NoteBlock::BulletItem(t) => {
                    let b = char_to_byte_idx(t, cursor_char);
                    (
                        SplitKind::Bullet,
                        t.trim().is_empty(),
                        t[..b].to_string(),
                        t[b..].to_string(),
                    )
                }
                NoteBlock::NumberedItem(t) => {
                    let b = char_to_byte_idx(t, cursor_char);
                    (
                        SplitKind::Numbered,
                        t.trim().is_empty(),
                        t[..b].to_string(),
                        t[b..].to_string(),
                    )
                }
                NoteBlock::CheckItem { text, .. } => {
                    let b = char_to_byte_idx(text, cursor_char);
                    (
                        SplitKind::Check,
                        text.trim().is_empty(),
                        text[..b].to_string(),
                        text[b..].to_string(),
                    )
                }
                NoteBlock::Quote(t) => {
                    let b = char_to_byte_idx(t, cursor_char);
                    (
                        SplitKind::Quote,
                        t.trim().is_empty(),
                        t[..b].to_string(),
                        t[b..].to_string(),
                    )
                }
                _ => return,
            };

            if is_empty_list {
                blocks[idx] = NoteBlock::Paragraph(String::new());
                *focused_block = idx;
                *request_focus_block = Some((idx, 0));
                return;
            }

            if let Some(txt) = blocks[idx].text_mut() {
                *txt = left;
            }
            let next_block = match kind {
                SplitKind::Plain => NoteBlock::Paragraph(right),
                SplitKind::Bullet => NoteBlock::BulletItem(right),
                SplitKind::Numbered => NoteBlock::NumberedItem(right),
                SplitKind::Check => NoteBlock::CheckItem {
                    checked: false,
                    text: right,
                },
                SplitKind::Quote => NoteBlock::Quote(right),
            };
            blocks.insert(idx + 1, next_block);
            *focused_block = idx + 1;
            *request_focus_block = Some((idx + 1, 0));
        }
        BlockAction::BackspaceAtStart(idx) => {
            if idx >= blocks.len() {
                return;
            }
            match &blocks[idx] {
                NoteBlock::Heading { text, .. }
                | NoteBlock::BulletItem(text)
                | NoteBlock::NumberedItem(text)
                | NoteBlock::CheckItem { text, .. }
                | NoteBlock::Quote(text) => {
                    blocks[idx] = NoteBlock::Paragraph(text.clone());
                    *focused_block = idx;
                    *request_focus_block = Some((idx, 0));
                }
                NoteBlock::Paragraph(cur) if idx > 0 => {
                    let cur_text = cur.clone();
                    if blocks[idx - 1].is_text_block() {
                        let prev_len = blocks[idx - 1]
                            .text()
                            .map(|s| s.chars().count())
                            .unwrap_or(0);
                        if let Some(prev_mut) = blocks[idx - 1].text_mut() {
                            prev_mut.push_str(&cur_text);
                        }
                        blocks.remove(idx);
                        *focused_block = idx - 1;
                        *request_focus_block = Some((idx - 1, prev_len));
                    } else if matches!(blocks[idx - 1], NoteBlock::Divider) {
                        blocks.remove(idx - 1);
                        *focused_block = idx - 1;
                        *request_focus_block = Some((idx - 1, 0));
                    }
                }
                _ => {}
            }
        }
        BlockAction::FocusPrev(idx) => {
            if let Some(prev_idx) = (0..idx).rev().find(|&j| blocks[j].is_text_block()) {
                let len = blocks[prev_idx]
                    .text()
                    .map(|s| s.chars().count())
                    .unwrap_or(0);
                *focused_block = prev_idx;
                *request_focus_block = Some((prev_idx, len));
            }
        }
        BlockAction::FocusNext(idx) => {
            if let Some(next_idx) = ((idx + 1)..blocks.len()).find(|&j| blocks[j].is_text_block()) {
                *focused_block = next_idx;
                *request_focus_block = Some((next_idx, 0));
            }
        }
        BlockAction::DeleteBlock(idx) => {
            if idx < blocks.len() {
                blocks.remove(idx);
                if blocks.is_empty() {
                    blocks.push(NoteBlock::Paragraph(String::new()));
                }
                let next_focus = idx.min(blocks.len() - 1);
                *focused_block = next_focus;
                if blocks[next_focus].is_text_block() {
                    *request_focus_block = Some((next_focus, 0));
                }
            }
        }
        BlockAction::AddTableRow(idx) => {
            if let Some(NoteBlock::Table { rows }) = blocks.get_mut(idx) {
                let cols = rows.first().map(Vec::len).unwrap_or(2).max(1);
                rows.push(vec![String::new(); cols]);
            }
        }
        BlockAction::RemoveTableRow(idx) => {
            if let Some(NoteBlock::Table { rows }) = blocks.get_mut(idx) {
                if rows.len() > 2 {
                    rows.pop();
                }
            }
        }
        BlockAction::AddTableCol(idx) => {
            if let Some(NoteBlock::Table { rows }) = blocks.get_mut(idx) {
                for row in rows.iter_mut() {
                    row.push(String::new());
                }
            }
        }
        BlockAction::RemoveTableCol(idx) => {
            if let Some(NoteBlock::Table { rows }) = blocks.get_mut(idx) {
                let cols = rows.first().map(Vec::len).unwrap_or(0);
                if cols > 1 {
                    for row in rows.iter_mut() {
                        row.pop();
                    }
                }
            }
        }
    }
}

fn apply_toolbar_format_to_blocks(
    blocks: &mut Vec<NoteBlock>,
    focused_block: &mut usize,
    last_cursor_range: &mut Option<(usize, usize)>,
    request_focus_block: &mut Option<(usize, usize)>,
    action: MdFormatAction,
) {
    if blocks.is_empty() {
        blocks.push(NoteBlock::Paragraph(String::new()));
    }
    let idx = (*focused_block).min(blocks.len() - 1);

    match action {
        MdFormatAction::Bold | MdFormatAction::Italic | MdFormatAction::Strike => {
            let marker = match action {
                MdFormatAction::Bold => "**",
                MdFormatAction::Italic => "*",
                MdFormatAction::Strike => "~~",
                _ => unreachable!(),
            };
            if let Some(txt) = blocks[idx].text_mut() {
                let (ns, ne) = apply_inline_style(txt, *last_cursor_range, marker, "");
                *last_cursor_range = Some((ns, ne));
                *request_focus_block = Some((idx, ne));
            } else {
                let mut new_text = String::new();
                let (ns, ne) = apply_inline_style(&mut new_text, None, marker, "");
                let insert_at = (idx + 1).min(blocks.len());
                blocks.insert(insert_at, NoteBlock::Paragraph(new_text));
                *focused_block = insert_at;
                *last_cursor_range = Some((ns, ne));
                *request_focus_block = Some((insert_at, ne));
            }
        }
        MdFormatAction::H1 | MdFormatAction::H2 | MdFormatAction::H3 => {
            let level = match action {
                MdFormatAction::H1 => 1,
                MdFormatAction::H2 => 2,
                MdFormatAction::H3 => 3,
                _ => 1,
            };
            if let Some(cur_txt) = blocks[idx].text().map(ToOwned::to_owned) {
                let already_same = matches!(
                    blocks[idx],
                    NoteBlock::Heading { level: l, .. } if l == level
                );
                blocks[idx] = if already_same {
                    NoteBlock::Paragraph(cur_txt.clone())
                } else {
                    NoteBlock::Heading {
                        level,
                        text: cur_txt.clone(),
                    }
                };
                let c = last_cursor_range
                    .map(|(_, e)| e.min(cur_txt.chars().count()))
                    .unwrap_or_else(|| cur_txt.chars().count());
                *request_focus_block = Some((idx, c));
            } else {
                let insert_at = (idx + 1).min(blocks.len());
                blocks.insert(
                    insert_at,
                    NoteBlock::Heading {
                        level,
                        text: String::new(),
                    },
                );
                *focused_block = insert_at;
                *request_focus_block = Some((insert_at, 0));
            }
        }
        MdFormatAction::Bullet
        | MdFormatAction::Numbered
        | MdFormatAction::Checklist
        | MdFormatAction::Quote => {
            if let Some(cur_txt) = blocks[idx].text().map(ToOwned::to_owned) {
                let already_same = matches!(
                    (&blocks[idx], action),
                    (NoteBlock::BulletItem(_), MdFormatAction::Bullet)
                        | (NoteBlock::NumberedItem(_), MdFormatAction::Numbered)
                        | (NoteBlock::CheckItem { .. }, MdFormatAction::Checklist)
                        | (NoteBlock::Quote(_), MdFormatAction::Quote)
                );
                blocks[idx] = if already_same {
                    NoteBlock::Paragraph(cur_txt.clone())
                } else {
                    match action {
                        MdFormatAction::Bullet => NoteBlock::BulletItem(cur_txt.clone()),
                        MdFormatAction::Numbered => NoteBlock::NumberedItem(cur_txt.clone()),
                        MdFormatAction::Checklist => NoteBlock::CheckItem {
                            checked: false,
                            text: cur_txt.clone(),
                        },
                        MdFormatAction::Quote => NoteBlock::Quote(cur_txt.clone()),
                        _ => unreachable!(),
                    }
                };
                let c = last_cursor_range
                    .map(|(_, e)| e.min(cur_txt.chars().count()))
                    .unwrap_or_else(|| cur_txt.chars().count());
                *request_focus_block = Some((idx, c));
            } else {
                let new_block = match action {
                    MdFormatAction::Bullet => NoteBlock::BulletItem(String::new()),
                    MdFormatAction::Numbered => NoteBlock::NumberedItem(String::new()),
                    MdFormatAction::Checklist => NoteBlock::CheckItem {
                        checked: false,
                        text: String::new(),
                    },
                    MdFormatAction::Quote => NoteBlock::Quote(String::new()),
                    _ => unreachable!(),
                };
                let insert_at = (idx + 1).min(blocks.len());
                blocks.insert(insert_at, new_block);
                *focused_block = insert_at;
                *request_focus_block = Some((insert_at, 0));
            }
        }
        MdFormatAction::CodeBlock => {
            if let Some(cur_txt) = blocks[idx].text().map(ToOwned::to_owned) {
                blocks[idx] = NoteBlock::CodeBlock {
                    lang: String::new(),
                    code: cur_txt,
                };
                if idx + 1 == blocks.len() {
                    blocks.push(NoteBlock::Paragraph(String::new()));
                }
                *focused_block = idx;
                *request_focus_block = Some((idx, 0));
            } else {
                let insert_at = (idx + 1).min(blocks.len());
                blocks.insert(
                    insert_at,
                    NoteBlock::CodeBlock {
                        lang: String::new(),
                        code: String::new(),
                    },
                );
                if insert_at + 1 == blocks.len() {
                    blocks.push(NoteBlock::Paragraph(String::new()));
                }
                *focused_block = insert_at;
                *request_focus_block = Some((insert_at, 0));
            }
        }
        MdFormatAction::Divider => {
            let insert_at = (idx + 1).min(blocks.len());
            blocks.insert(insert_at, NoteBlock::Divider);
            if insert_at + 1 == blocks.len() || !blocks[insert_at + 1].is_text_block() {
                blocks.insert(insert_at + 1, NoteBlock::Paragraph(String::new()));
            }
            *focused_block = insert_at + 1;
            *request_focus_block = Some((insert_at + 1, 0));
        }
    }
}

fn insert_table_block(
    blocks: &mut Vec<NoteBlock>,
    focused_block: &mut usize,
    rows: usize,
    cols: usize,
) {
    let r = rows.clamp(1, 8);
    let c = cols.clamp(1, 8);
    let insert_at = (*focused_block + 1).min(blocks.len());
    blocks.insert(
        insert_at,
        NoteBlock::Table {
            rows: vec![vec![String::new(); c]; r],
        },
    );
    if insert_at + 1 == blocks.len() || !blocks[insert_at + 1].is_text_block() {
        blocks.insert(insert_at + 1, NoteBlock::Paragraph(String::new()));
    }
    *focused_block = insert_at;
}

fn render_word_document_canvas(
    ui: &mut Ui,
    state: &mut AppState,
    open_id: &str,
    width: f32,
    height: f32,
    p: &Palette,
    m: &UiMetrics,
) {
    if state.study.notes.blocks_synced_note_id.as_deref() != Some(open_id) {
        state.study.notes.blocks = parse_markdown_to_blocks(&state.study.notes.editor_buffer);
        state.study.notes.blocks_synced_note_id = Some(open_id.to_string());
        state.study.notes.focused_block = 0;
        state.study.notes.request_focus_block = None;
        state.study.notes.table_picker_open = false;
    }
    if state.study.notes.blocks.is_empty() {
        state
            .study
            .notes
            .blocks
            .push(NoteBlock::Paragraph(String::new()));
    }

    ui.vertical(|ui| {
        ui.set_width(width);
        ui.set_min_height(height);

        Frame::none()
            .fill(p.card)
            .stroke(Stroke::new(1.0_f32, p.border))
            .rounding(Rounding::same(m.radius_lg))
            .inner_margin(Margin::same(16.0))
            .show(ui, |ui| {
                ui.set_width((width - 32.0).max(160.0));
                ui.set_min_height((height - 32.0).max(200.0));

                let mut blocks_changed = false;
                let mut pending_format: Option<MdFormatAction> = None;

                // Cmd+B / Cmd+I shortcuts on active text block
                let focused_idx = state
                    .study
                    .notes
                    .focused_block
                    .min(state.study.notes.blocks.len().saturating_sub(1));
                let focused_block_id = ui.make_persistent_id(("note_block", open_id, focused_idx));
                if ui.ctx().memory(|mem| mem.has_focus(focused_block_id)) {
                    if ui.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::B)) {
                        pending_format = Some(MdFormatAction::Bold);
                    } else if ui.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::I)) {
                        pending_format = Some(MdFormatAction::Italic);
                    }
                }

                let active_block = state.study.notes.blocks.get(focused_idx);
                let active_txt = active_block.and_then(|b| b.text());
                let is_bold = active_txt.is_some_and(|t| {
                    cursor_inline_style_active(t, state.study.notes.last_cursor_range, "**")
                });
                let is_italic = active_txt.is_some_and(|t| {
                    cursor_inline_style_active(t, state.study.notes.last_cursor_range, "*")
                });
                let is_strike = active_txt.is_some_and(|t| {
                    cursor_inline_style_active(t, state.study.notes.last_cursor_range, "~~")
                });
                let is_h1 = matches!(active_block, Some(NoteBlock::Heading { level: 1, .. }));
                let is_h2 = matches!(active_block, Some(NoteBlock::Heading { level: 2, .. }));
                let is_h3 = matches!(active_block, Some(NoteBlock::Heading { level: 3, .. }));
                let is_bullet = matches!(active_block, Some(NoteBlock::BulletItem(_)));
                let is_numbered = matches!(active_block, Some(NoteBlock::NumberedItem(_)));
                let is_check = matches!(active_block, Some(NoteBlock::CheckItem { .. }));
                let is_quote = matches!(active_block, Some(NoteBlock::Quote(_)));

                // Word-style compact icon ribbon toolbar
                Frame::none()
                    .fill(p.surface)
                    .stroke(Stroke::new(1.0_f32, p.border))
                    .rounding(Rounding::same(m.radius_sm))
                    .inner_margin(Margin::symmetric(6.0, 4.0))
                    .show(ui, |ui| {
                        ui.set_min_width(ui.available_width());
                        ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing = Vec2::new(2.0, 2.0);

                            // Group 1: Headings
                            for (lbl, act, is_act, tip) in [
                                ("H1", MdFormatAction::H1, is_h1, "Tiêu đề lớn"),
                                ("H2", MdFormatAction::H2, is_h2, "Tiêu đề mục"),
                                ("H3", MdFormatAction::H3, is_h3, "Tiêu đề nhỏ"),
                            ] {
                                if ribbon_icon_button(
                                    ui,
                                    RibbonGlyph::Text(lbl, true, false, false, false),
                                    tip,
                                    is_act,
                                    p,
                                ) {
                                    pending_format = Some(act);
                                }
                            }

                            ribbon_divider(ui, p);

                            // Group 2: Inline Styles (B / I / S)
                            if ribbon_icon_button(
                                ui,
                                RibbonGlyph::Text("B", true, false, false, false),
                                "In đậm (⌘B)",
                                is_bold,
                                p,
                            ) {
                                pending_format = Some(MdFormatAction::Bold);
                            }
                            if ribbon_icon_button(
                                ui,
                                RibbonGlyph::Text("I", false, true, false, false),
                                "In nghiêng (⌘I)",
                                is_italic,
                                p,
                            ) {
                                pending_format = Some(MdFormatAction::Italic);
                            }
                            if ribbon_icon_button(
                                ui,
                                RibbonGlyph::Text("S", false, false, true, false),
                                "Gạch ngang",
                                is_strike,
                                p,
                            ) {
                                pending_format = Some(MdFormatAction::Strike);
                            }

                            ribbon_divider(ui, p);

                            // Group 3: Lists, Quote, Code, Table Picker, Divider
                            if ribbon_icon_button(
                                ui,
                                RibbonGlyph::BulletList,
                                "Danh sách dấu chấm",
                                is_bullet,
                                p,
                            ) {
                                pending_format = Some(MdFormatAction::Bullet);
                            }
                            if ribbon_icon_button(
                                ui,
                                RibbonGlyph::NumberedList,
                                "Danh sách đánh số",
                                is_numbered,
                                p,
                            ) {
                                pending_format = Some(MdFormatAction::Numbered);
                            }
                            if ribbon_icon_button(
                                ui,
                                RibbonGlyph::Checklist,
                                "Danh sách việc cần làm",
                                is_check,
                                p,
                            ) {
                                pending_format = Some(MdFormatAction::Checklist);
                            }
                            if ribbon_icon_button(
                                ui,
                                RibbonGlyph::Quote,
                                "Trích dẫn",
                                is_quote,
                                p,
                            ) {
                                pending_format = Some(MdFormatAction::Quote);
                            }
                            if ribbon_icon_button(
                                ui,
                                RibbonGlyph::Text("</>", false, false, false, true),
                                "Khối mã nguồn",
                                false,
                                p,
                            ) {
                                pending_format = Some(MdFormatAction::CodeBlock);
                            }
                            if ribbon_icon_button(
                                ui,
                                RibbonGlyph::Table,
                                "Chèn bảng (chọn số hàng × cột)",
                                state.study.notes.table_picker_open,
                                p,
                            ) {
                                state.study.notes.table_picker_open =
                                    !state.study.notes.table_picker_open;
                            }
                            if ribbon_icon_button(
                                ui,
                                RibbonGlyph::Divider,
                                "Đường kẻ ngăn cách",
                                false,
                                p,
                            ) {
                                pending_format = Some(MdFormatAction::Divider);
                            }
                        });
                    });

                // Word-style 5x5 interactive table size picker
                if state.study.notes.table_picker_open {
                    ui.add_space(4.0);
                    let mut picked_table: Option<(usize, usize)> = None;
                    let mut hover_dims: Option<(usize, usize)> = None;
                    Frame::none()
                        .fill(p.elevated)
                        .stroke(Stroke::new(1.0_f32, p.border_strong))
                        .rounding(Rounding::same(m.radius_sm))
                        .inner_margin(Margin::same(10.0))
                        .show(ui, |ui| {
                            let mut cell_resps: Vec<(usize, usize, egui::Response)> =
                                Vec::with_capacity(25);
                            let mut hovered_cell: Option<(usize, usize)> = None;

                            ui.vertical(|ui| {
                                ui.spacing_mut().item_spacing = Vec2::splat(3.0);
                                for r in 0..5usize {
                                    ui.horizontal(|ui| {
                                        ui.spacing_mut().item_spacing.x = 3.0;
                                        for c in 0..5usize {
                                            let (_rect, resp) = ui.allocate_exact_size(
                                                Vec2::splat(20.0),
                                                Sense::click(),
                                            );
                                            if resp.hovered() {
                                                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                                                hovered_cell = Some((r, c));
                                            }
                                            if resp.clicked() {
                                                picked_table = Some((r + 1, c + 1));
                                            }
                                            cell_resps.push((r, c, resp));
                                        }
                                    });
                                }
                            });

                            hover_dims = hovered_cell;
                            for (r, c, resp) in cell_resps {
                                let highlighted =
                                    hovered_cell.is_some_and(|(hr, hc)| r <= hr && c <= hc);
                                ui.painter().rect(
                                    resp.rect,
                                    Rounding::same(3.0),
                                    if highlighted { p.selected_bg } else { p.card },
                                    Stroke::new(
                                        if highlighted { 1.4_f32 } else { 1.0_f32 },
                                        if highlighted { p.primary } else { p.border },
                                    ),
                                );
                            }

                            ui.add_space(4.0);
                            let caption = match hover_dims {
                                Some((r, c)) => format!("Chèn bảng {} × {}", r + 1, c + 1),
                                None => "Chọn kích thước bảng".to_string(),
                            };
                            ui.label(RichText::new(caption).size(m.font_xs).color(p.text_muted));
                        });

                    if let Some((rows, cols)) = picked_table {
                        insert_table_block(
                            &mut state.study.notes.blocks,
                            &mut state.study.notes.focused_block,
                            rows,
                            cols,
                        );
                        state.study.notes.table_picker_open = false;
                        blocks_changed = true;
                    }
                }

                if let Some(action) = pending_format {
                    state.study.notes.table_picker_open = false;
                    apply_toolbar_format_to_blocks(
                        &mut state.study.notes.blocks,
                        &mut state.study.notes.focused_block,
                        &mut state.study.notes.last_cursor_range,
                        &mut state.study.notes.request_focus_block,
                        action,
                    );
                    blocks_changed = true;
                }

                ui.add_space(10.0);

                // Document body ScrollArea
                let scroll_h = (ui.available_height() - 56.0).max(140.0);
                let mut block_action: Option<BlockAction> = None;

                ScrollArea::vertical()
                    .id_salt(("note_word_canvas_scroll", open_id))
                    .auto_shrink([false, false])
                    .max_height(scroll_h)
                    .show(ui, |ui| {
                        ui.spacing_mut().item_spacing.y = 4.0;
                        let content_w = ui.available_width().max(120.0);
                        let mut num_counter = 1usize;
                        let block_count = state.study.notes.blocks.len();

                        for idx in 0..block_count {
                            let is_numbered = matches!(
                                state.study.notes.blocks[idx],
                                NoteBlock::NumberedItem(_)
                            );
                            if !is_numbered {
                                num_counter = 1;
                            }

                            let block_id = ui.make_persistent_id(("note_block", open_id, idx));
                            let has_focus = ui.ctx().memory(|mem| mem.has_focus(block_id));

                            if let Some(txt_len) = state.study.notes.blocks[idx]
                                .text()
                                .map(|s| s.chars().count())
                            {
                                if has_focus && block_action.is_none() {
                                    ui.input_mut(|i| {
                                        if i.consume_key(Modifiers::NONE, Key::Enter) {
                                            let cursor = state
                                                .study
                                                .notes
                                                .last_cursor_range
                                                .map(|(a, _)| a.min(txt_len))
                                                .unwrap_or(txt_len);
                                            block_action = Some(BlockAction::SplitAt {
                                                idx,
                                                cursor_char: cursor,
                                            });
                                        } else if i.key_pressed(Key::Backspace)
                                            && state.study.notes.last_cursor_range == Some((0, 0))
                                        {
                                            i.events.retain(|ev| {
                                                !matches!(
                                                    ev,
                                                    egui::Event::Key {
                                                        key: Key::Backspace,
                                                        pressed: true,
                                                        ..
                                                    }
                                                )
                                            });
                                            block_action = Some(BlockAction::BackspaceAtStart(idx));
                                        } else if i.key_pressed(Key::ArrowUp)
                                            && state.study.notes.last_cursor_range == Some((0, 0))
                                        {
                                            i.events.retain(|ev| {
                                                !matches!(
                                                    ev,
                                                    egui::Event::Key {
                                                        key: Key::ArrowUp,
                                                        pressed: true,
                                                        ..
                                                    }
                                                )
                                            });
                                            block_action = Some(BlockAction::FocusPrev(idx));
                                        } else if i.key_pressed(Key::ArrowDown)
                                            && state.study.notes.last_cursor_range
                                                == Some((txt_len, txt_len))
                                        {
                                            i.events.retain(|ev| {
                                                !matches!(
                                                    ev,
                                                    egui::Event::Key {
                                                        key: Key::ArrowDown,
                                                        pressed: true,
                                                        ..
                                                    }
                                                )
                                            });
                                            block_action = Some(BlockAction::FocusNext(idx));
                                        }
                                    });
                                }
                            }

                            let req_focus_here = state
                                .study
                                .notes
                                .request_focus_block
                                .filter(|(b_idx, _)| *b_idx == idx)
                                .map(|(_, c)| c);

                            let mut render_text_edit = |ui: &mut Ui,
                                                        txt: &mut String,
                                                        font_size: f32,
                                                        base_color: Color32,
                                                        base_semibold: bool,
                                                        base_strike: bool,
                                                        hint: &str|
                             -> bool {
                                let mut layouter =
                                    |ui: &Ui, string: &str, wrap_width: f32| {
                                        inline_markdown_layouter(
                                            ui,
                                            string,
                                            wrap_width,
                                            font_size,
                                            base_color,
                                            base_semibold,
                                            base_strike,
                                            p,
                                        )
                                    };
                                let mut output = TextEdit::multiline(txt)
                                    .id(block_id)
                                    .desired_width(f32::INFINITY)
                                    .desired_rows(1)
                                    .frame(false)
                                    .hint_text(hint)
                                    .layouter(&mut layouter)
                                    .show(ui);

                                if let Some(target_c) = req_focus_here {
                                    output.response.request_focus();
                                    let restored_range = match state.study.notes.last_cursor_range {
                                        Some((s, e)) if s < e => (s, e),
                                        _ => (target_c, target_c),
                                    };
                                    output.state.cursor.set_char_range(Some(
                                        egui::text::CCursorRange::two(
                                            egui::text::CCursor::new(restored_range.0),
                                            egui::text::CCursor::new(restored_range.1),
                                        ),
                                    ));
                                    output.state.store(ui.ctx(), block_id);
                                    state.study.notes.focused_block = idx;
                                    state.study.notes.last_cursor_range = Some(restored_range);
                                    state.study.notes.request_focus_block = None;
                                } else if output.response.has_focus()
                                    || output.response.gained_focus()
                                {
                                    state.study.notes.focused_block = idx;
                                    if let Some(cr) = output.cursor_range {
                                        let a = cr.primary.ccursor.index;
                                        let b = cr.secondary.ccursor.index;
                                        state.study.notes.last_cursor_range =
                                            Some((a.min(b), a.max(b)));
                                    }
                                }
                                output.response.changed()
                            };

                            let only_empty_para = block_count == 1
                                && matches!(
                                    &state.study.notes.blocks[0],
                                    NoteBlock::Paragraph(s) if s.is_empty()
                                );

                            match &mut state.study.notes.blocks[idx] {
                                NoteBlock::Heading { level, text } => {
                                    let size = match *level {
                                        1 => m.font_xl,
                                        2 => m.font_lg,
                                        _ => m.font_ct,
                                    };
                                    ui.add_space(4.0);
                                    if render_text_edit(
                                        ui,
                                        text,
                                        size,
                                        p.text_strong,
                                        true,
                                        false,
                                        "",
                                    ) {
                                        blocks_changed = true;
                                    }
                                    if *level == 1 {
                                        ui.separator();
                                    }
                                }
                                NoteBlock::Paragraph(text) => {
                                    let hint = if only_empty_para {
                                        "Viết ghi chú của bạn ở đây..."
                                    } else {
                                        ""
                                    };
                                    if render_text_edit(
                                        ui,
                                        text,
                                        m.font_md,
                                        p.text,
                                        false,
                                        false,
                                        hint,
                                    ) {
                                        blocks_changed = true;
                                    }
                                }
                                NoteBlock::BulletItem(text) => {
                                    let line_h = ui
                                        .text_style_height(&egui::TextStyle::Body)
                                        .max(m.font_md * 1.35);
                                    ui.horizontal_top(|ui| {
                                        ui.spacing_mut().item_spacing.x = 6.0;
                                        let (r, _) = ui.allocate_exact_size(
                                            Vec2::new(14.0, line_h),
                                            Sense::hover(),
                                        );
                                        ui.painter().circle_filled(
                                            Pos2::new(r.center().x, r.min.y + line_h * 0.52),
                                            2.7,
                                            p.primary,
                                        );
                                        if render_text_edit(
                                            ui,
                                            text,
                                            m.font_md,
                                            p.text,
                                            false,
                                            false,
                                            "",
                                        ) {
                                            blocks_changed = true;
                                        }
                                    });
                                }
                                NoteBlock::NumberedItem(text) => {
                                    let line_h = ui
                                        .text_style_height(&egui::TextStyle::Body)
                                        .max(m.font_md * 1.35);
                                    let n = num_counter;
                                    num_counter += 1;
                                    ui.horizontal_top(|ui| {
                                        ui.spacing_mut().item_spacing.x = 6.0;
                                        let (r, _) = ui.allocate_exact_size(
                                            Vec2::new(22.0, line_h),
                                            Sense::hover(),
                                        );
                                        ui.painter().text(
                                            Pos2::new(r.max.x - 1.0, r.min.y + line_h * 0.5),
                                            Align2::RIGHT_CENTER,
                                            format!("{n}."),
                                            font_semibold(m.font_sm),
                                            p.primary,
                                        );
                                        if render_text_edit(
                                            ui,
                                            text,
                                            m.font_md,
                                            p.text,
                                            false,
                                            false,
                                            "",
                                        ) {
                                            blocks_changed = true;
                                        }
                                    });
                                }
                                NoteBlock::CheckItem { checked, text } => {
                                    let line_h = ui
                                        .text_style_height(&egui::TextStyle::Body)
                                        .max(m.font_md * 1.35);
                                    ui.horizontal_top(|ui| {
                                        ui.spacing_mut().item_spacing.x = 6.0;
                                        let (r, cb_resp) = ui.allocate_exact_size(
                                            Vec2::new(18.0, line_h),
                                            Sense::click(),
                                        );
                                        if cb_resp.hovered() {
                                            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                                        }
                                        let box_rect = Rect::from_center_size(
                                            Pos2::new(r.center().x, r.min.y + line_h * 0.5),
                                            Vec2::splat(15.0),
                                        );
                                        if *checked {
                                            ui.painter().rect_filled(
                                                box_rect,
                                                Rounding::same(4.0),
                                                p.success,
                                            );
                                            ui.painter().text(
                                                box_rect.center(),
                                                Align2::CENTER_CENTER,
                                                icons::CHECK,
                                                font_icon(10.5),
                                                p.on_primary,
                                            );
                                        } else {
                                            ui.painter().rect_stroke(
                                                box_rect,
                                                Rounding::same(4.0),
                                                Stroke::new(
                                                    1.5_f32,
                                                    if cb_resp.hovered() {
                                                        p.primary
                                                    } else {
                                                        p.border_strong
                                                    },
                                                ),
                                            );
                                        }
                                        if cb_resp.clicked() {
                                            *checked = !*checked;
                                            blocks_changed = true;
                                        }
                                        let fg = if *checked { p.text_muted } else { p.text };
                                        if render_text_edit(
                                            ui,
                                            text,
                                            m.font_md,
                                            fg,
                                            false,
                                            *checked,
                                            "",
                                        ) {
                                            blocks_changed = true;
                                        }
                                    });
                                }
                                NoteBlock::Quote(text) => {
                                    let resp = Frame::none()
                                        .fill(with_alpha(p.primary, if p.is_dark { 22 } else { 14 }))
                                        .rounding(Rounding::same(m.radius_sm))
                                        .inner_margin(Margin {
                                            left: 14.0,
                                            right: 10.0,
                                            top: 6.0,
                                            bottom: 6.0,
                                        })
                                        .show(ui, |ui| {
                                            ui.set_min_width((content_w - 24.0).max(80.0));
                                            if render_text_edit(
                                                ui,
                                                text,
                                                m.font_md,
                                                p.text_muted,
                                                false,
                                                false,
                                                "",
                                            ) {
                                                blocks_changed = true;
                                            }
                                        });
                                    let r = resp.response.rect;
                                    let bar = Rect::from_min_max(
                                        r.min,
                                        Pos2::new(r.min.x + 3.5, r.max.y),
                                    );
                                    ui.painter()
                                        .rect_filled(bar, Rounding::same(2.0), p.primary);
                                }
                                NoteBlock::CodeBlock { lang, code } => {
                                    let code_id =
                                        ui.make_persistent_id(("note_code_block", open_id, idx));
                                    Frame::none()
                                        .fill(p.surface_alt)
                                        .stroke(Stroke::new(1.0_f32, p.border))
                                        .rounding(Rounding::same(m.radius_sm))
                                        .inner_margin(Margin::same(10.0))
                                        .show(ui, |ui| {
                                            ui.set_min_width((content_w - 20.0).max(80.0));
                                            ui.horizontal(|ui| {
                                                let lang_resp = ui.add(
                                                    TextEdit::singleline(lang)
                                                        .hint_text("ngôn ngữ")
                                                        .font(FontId::proportional(m.font_xs))
                                                        .desired_width(120.0)
                                                        .frame(false),
                                                );
                                                if lang_resp.changed() {
                                                    blocks_changed = true;
                                                }
                                                ui.with_layout(
                                                    egui::Layout::right_to_left(
                                                        egui::Align::Center,
                                                    ),
                                                    |ui| {
                                                        if ui
                                                            .add(
                                                                ActionButton::ghost("")
                                                                    .icon(icons::TRASH)
                                                                    .size(ButtonSize::Small),
                                                            )
                                                            .on_hover_text("Xóa khối code")
                                                            .clicked()
                                                        {
                                                            block_action =
                                                                Some(BlockAction::DeleteBlock(idx));
                                                        }
                                                    },
                                                );
                                            });
                                            ui.add_space(2.0);
                                            let resp = ui.add(
                                                TextEdit::multiline(code)
                                                    .id(code_id)
                                                    .font(FontId::new(
                                                        m.font_mono,
                                                        FontFamily::Monospace,
                                                    ))
                                                    .desired_width(f32::INFINITY)
                                                    .desired_rows(2)
                                                    .frame(false)
                                                    .lock_focus(true),
                                            );
                                            if req_focus_here.is_some() {
                                                resp.request_focus();
                                                state.study.notes.focused_block = idx;
                                                state.study.notes.request_focus_block = None;
                                            } else if resp.has_focus() {
                                                state.study.notes.focused_block = idx;
                                            }
                                            if resp.changed() {
                                                blocks_changed = true;
                                            }
                                        });
                                }
                                NoteBlock::Table { rows } => {
                                    ui.add_space(4.0);
                                    let cols = rows.first().map(Vec::len).unwrap_or(1).max(1);
                                    let row_cnt = rows.len();

                                    // Compact table control bar
                                    ui.horizontal(|ui| {
                                        ui.with_layout(
                                            egui::Layout::right_to_left(egui::Align::Center),
                                            |ui| {
                                                ui.spacing_mut().item_spacing.x = 4.0;
                                                if ui
                                                    .add(
                                                        ActionButton::ghost("")
                                                            .icon(icons::TRASH)
                                                            .size(ButtonSize::Small),
                                                    )
                                                    .on_hover_text("Xóa bảng")
                                                    .clicked()
                                                {
                                                    block_action =
                                                        Some(BlockAction::DeleteBlock(idx));
                                                }
                                                if cols > 1
                                                    && ui
                                                        .add(
                                                            ActionButton::ghost("-C")
                                                                .size(ButtonSize::Small),
                                                        )
                                                        .on_hover_text("Xóa cột cuối")
                                                        .clicked()
                                                {
                                                    block_action =
                                                        Some(BlockAction::RemoveTableCol(idx));
                                                }
                                                if row_cnt > 2
                                                    && ui
                                                        .add(
                                                            ActionButton::ghost("-H")
                                                                .size(ButtonSize::Small),
                                                        )
                                                        .on_hover_text("Xóa hàng cuối")
                                                        .clicked()
                                                {
                                                    block_action =
                                                        Some(BlockAction::RemoveTableRow(idx));
                                                }
                                                if ui
                                                    .add(
                                                        ActionButton::secondary("+C")
                                                            .size(ButtonSize::Small),
                                                    )
                                                    .on_hover_text("Thêm cột")
                                                    .clicked()
                                                {
                                                    block_action =
                                                        Some(BlockAction::AddTableCol(idx));
                                                }
                                                if ui
                                                    .add(
                                                        ActionButton::secondary("+H")
                                                            .size(ButtonSize::Small),
                                                    )
                                                    .on_hover_text("Thêm hàng")
                                                    .clicked()
                                                {
                                                    block_action =
                                                        Some(BlockAction::AddTableRow(idx));
                                                }
                                            },
                                        );
                                    });

                                    let col_w = ((content_w - 4.0) / cols as f32).max(84.0);
                                    let grid_total_w = col_w * cols as f32;

                                    let mut draw_grid = |ui: &mut Ui| {
                                        Frame::none()
                                            .stroke(Stroke::new(1.0_f32, p.border_strong))
                                            .rounding(Rounding::same(6.0))
                                            .show(ui, |ui| {
                                                egui::Grid::new(("note_table_grid", open_id, idx))
                                                    .spacing([0.0, 0.0])
                                                    .show(ui, |ui| {
                                                        for (r_idx, row) in
                                                            rows.iter_mut().enumerate()
                                                        {
                                                            let is_header = r_idx == 0;
                                                            let cell_fill = if is_header {
                                                                p.surface
                                                            } else {
                                                                p.card
                                                            };
                                                            for (c_idx, cell) in
                                                                row.iter_mut().enumerate()
                                                            {
                                                                let cell_id = ui
                                                                    .make_persistent_id((
                                                                        "note_table_cell",
                                                                        open_id,
                                                                        idx,
                                                                        r_idx,
                                                                        c_idx,
                                                                    ));
                                                                Frame::none()
                                                                    .fill(cell_fill)
                                                                    .stroke(Stroke::new(
                                                                        0.8_f32,
                                                                        p.border,
                                                                    ))
                                                                    .inner_margin(Margin::symmetric(
                                                                        8.0, 6.0,
                                                                    ))
                                                                    .show(ui, |ui| {
                                                                        ui.set_width(
                                                                            (col_w - 16.0)
                                                                                .max(60.0),
                                                                        );
                                                                        ui.set_min_height(20.0);
                                                                        let cell_font = if is_header
                                                                        {
                                                                            font_semibold(m.font_sm)
                                                                        } else {
                                                                            FontId::proportional(
                                                                                m.font_sm,
                                                                            )
                                                                        };
                                                                        let resp = ui.add(
                                                                            TextEdit::multiline(
                                                                                cell,
                                                                            )
                                                                            .id(cell_id)
                                                                            .font(cell_font)
                                                                            .hint_text(
                                                                                if is_header {
                                                                                    "Tiêu đề..."
                                                                                } else {
                                                                                    "..."
                                                                                },
                                                                            )
                                                                            .desired_width(
                                                                                f32::INFINITY,
                                                                            )
                                                                            .desired_rows(1)
                                                                            .frame(false),
                                                                        );
                                                                        if resp.has_focus() {
                                                                            state
                                                                                .study
                                                                                .notes
                                                                                .focused_block =
                                                                                idx;
                                                                        }
                                                                        if resp.changed() {
                                                                            blocks_changed = true;
                                                                        }
                                                                    });
                                                            }
                                                            ui.end_row();
                                                        }
                                                    });
                                            });
                                    };

                                    if grid_total_w > content_w {
                                        ScrollArea::horizontal()
                                            .id_salt(("note_table_hscroll", open_id, idx))
                                            .auto_shrink([false, true])
                                            .show(ui, |ui| {
                                                draw_grid(ui);
                                            });
                                    } else {
                                        draw_grid(ui);
                                    }
                                    ui.add_space(4.0);
                                }
                                NoteBlock::Divider => {
                                    ui.add_space(4.0);
                                    ui.horizontal(|ui| {
                                        let sep_w = (content_w - 30.0).max(80.0);
                                        let (r, _) = ui.allocate_exact_size(
                                            Vec2::new(sep_w, 16.0),
                                            Sense::hover(),
                                        );
                                        ui.painter().line_segment(
                                            [
                                                Pos2::new(r.min.x, r.center().y),
                                                Pos2::new(r.max.x, r.center().y),
                                            ],
                                            Stroke::new(1.0_f32, p.border_strong),
                                        );
                                        if ui
                                            .add(
                                                ActionButton::ghost("")
                                                    .icon(icons::CLOSE)
                                                    .size(ButtonSize::Small),
                                            )
                                            .on_hover_text("Xóa đường kẻ")
                                            .clicked()
                                        {
                                            block_action = Some(BlockAction::DeleteBlock(idx));
                                        }
                                    });
                                    ui.add_space(4.0);
                                }
                            }
                        }

                        // Clickable blank canvas area below the last block
                        let rem_h = ui.available_height().max(64.0);
                        let (_, blank_resp) = ui.allocate_exact_size(
                            Vec2::new(ui.available_width(), rem_h),
                            Sense::click(),
                        );
                        if blank_resp.clicked() {
                            state.study.notes.table_picker_open = false;
                            if let Some(last_idx) = state
                                .study
                                .notes
                                .blocks
                                .iter()
                                .rposition(NoteBlock::is_text_block)
                                .filter(|&j| j + 1 == state.study.notes.blocks.len())
                            {
                                let end_c = state.study.notes.blocks[last_idx]
                                    .text()
                                    .map(|s| s.chars().count())
                                    .unwrap_or(0);
                                state.study.notes.focused_block = last_idx;
                                state.study.notes.request_focus_block = Some((last_idx, end_c));
                            } else {
                                state
                                    .study
                                    .notes
                                    .blocks
                                    .push(NoteBlock::Paragraph(String::new()));
                                let new_idx = state.study.notes.blocks.len() - 1;
                                state.study.notes.focused_block = new_idx;
                                state.study.notes.request_focus_block = Some((new_idx, 0));
                                blocks_changed = true;
                            }
                        }
                    });

                if let Some(act) = block_action {
                    apply_block_action(
                        &mut state.study.notes.blocks,
                        &mut state.study.notes.focused_block,
                        &mut state.study.notes.request_focus_block,
                        act,
                    );
                    blocks_changed = true;
                }

                if blocks_changed {
                    state.study.notes.editor_buffer =
                        serialize_blocks_to_markdown(&state.study.notes.blocks);
                    state.study.notes.dirty = true;
                    state.study.notes.last_edit_at = Some(Instant::now());
                    state.study.notes.last_save_error = None;
                }

                ui.add_space(4.0);
                ui.separator();
                ui.add_space(2.0);
                ui.horizontal(|ui| {
                    let words = state.study.notes.editor_buffer.split_whitespace().count();
                    let chars = state.study.notes.editor_buffer.chars().count();
                    ui.label(
                        RichText::new(format!("{words} từ · {chars} ký tự"))
                            .size(m.font_xs)
                            .color(p.text_muted),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui
                            .add(
                                ActionButton::ghost("")
                                    .icon(icons::COPY)
                                    .size(ButtonSize::Small),
                            )
                            .on_hover_text("Sao chép toàn bộ nội dung")
                            .clicked()
                        {
                            ui.ctx()
                                .copy_text(state.study.notes.editor_buffer.clone());
                            state.toasts.success("Đã sao chép ghi chú.");
                        }
                    });
                });
            });
    });
}

#[cfg(test)]
mod tests {
    use super::{
        apply_block_action, apply_toolbar_format_to_blocks, insert_table_block, BlockAction,
        MdFormatAction,
    };
    use crate::views::note_editor::{
        parse_markdown_to_blocks, serialize_blocks_to_markdown, NoteBlock,
    };

    #[test]
    fn toolbar_bold_wraps_selection_in_focused_paragraph() {
        let mut blocks = vec![NoteBlock::Paragraph("Học toán cao cấp".to_string())];
        let mut focused = 0usize;
        let mut sel = Some((4, 8));
        let mut req = None;
        apply_toolbar_format_to_blocks(
            &mut blocks,
            &mut focused,
            &mut sel,
            &mut req,
            MdFormatAction::Bold,
        );
        assert_eq!(
            blocks[0],
            NoteBlock::Paragraph("Học **toán** cao cấp".to_string())
        );
        assert_eq!(req, Some((0, 10)));
    }

    #[test]
    fn enter_splits_checklist_and_empty_item_exits_list() {
        let mut blocks = vec![NoteBlock::CheckItem {
            checked: false,
            text: "Việc mộtViệc hai".to_string(),
        }];
        let mut focused = 0usize;
        let mut req = None;
        apply_block_action(
            &mut blocks,
            &mut focused,
            &mut req,
            BlockAction::SplitAt {
                idx: 0,
                cursor_char: 8,
            },
        );
        assert_eq!(blocks.len(), 2);
        assert_eq!(
            blocks[0],
            NoteBlock::CheckItem {
                checked: false,
                text: "Việc một".to_string()
            }
        );
        assert_eq!(
            blocks[1],
            NoteBlock::CheckItem {
                checked: false,
                text: "Việc hai".to_string()
            }
        );

        blocks.push(NoteBlock::CheckItem {
            checked: false,
            text: String::new(),
        });
        apply_block_action(
            &mut blocks,
            &mut focused,
            &mut req,
            BlockAction::SplitAt {
                idx: 2,
                cursor_char: 0,
            },
        );
        assert_eq!(blocks[2], NoteBlock::Paragraph(String::new()));
    }

    #[test]
    fn insert_and_edit_word_table_roundtrips_to_markdown() {
        let mut blocks = vec![NoteBlock::Heading {
            level: 1,
            text: "Lịch ôn".to_string(),
        }];
        let mut focused = 0usize;
        insert_table_block(&mut blocks, &mut focused, 2, 3);
        assert_eq!(blocks.len(), 3);
        if let NoteBlock::Table { rows } = &mut blocks[1] {
            rows[0] = vec!["Môn".into(), "Ngày".into(), "Trạng thái".into()];
            rows[1] = vec!["Toán".into(), "Thứ 3".into(), "Xong".into()];
        }
        let md = serialize_blocks_to_markdown(&blocks);
        let parsed = parse_markdown_to_blocks(&md);
        assert_eq!(parsed.len(), 2);
        assert!(matches!(parsed[1], NoteBlock::Table { .. }));
    }

    #[test]
    fn toolbar_bold_inserts_empty_markers_and_toggles_selection() {
        // Empty cursor inserts **** with cursor right in the middle (no placeholder text)
        let mut blocks = vec![NoteBlock::Paragraph(String::new())];
        let mut focused = 0usize;
        let mut sel = None;
        let mut req = None;
        apply_toolbar_format_to_blocks(
            &mut blocks,
            &mut focused,
            &mut sel,
            &mut req,
            MdFormatAction::Bold,
        );
        assert_eq!(blocks[0], NoteBlock::Paragraph("****".to_string()));
        assert_eq!(sel, Some((2, 2)));

        // Calling Bold twice on selected text toggles bold on and off
        let mut blocks = vec![NoteBlock::Paragraph("Học toán".to_string())];
        let mut sel = Some((4, 8));
        apply_toolbar_format_to_blocks(
            &mut blocks,
            &mut focused,
            &mut sel,
            &mut req,
            MdFormatAction::Bold,
        );
        assert_eq!(blocks[0], NoteBlock::Paragraph("Học **toán**".to_string()));
        assert_eq!(sel, Some((6, 10)));

        apply_toolbar_format_to_blocks(
            &mut blocks,
            &mut focused,
            &mut sel,
            &mut req,
            MdFormatAction::Bold,
        );
        assert_eq!(blocks[0], NoteBlock::Paragraph("Học toán".to_string()));
        assert_eq!(sel, Some((4, 8)));
    }
}
