//! Compact `DateBadge`, `WeekStrip`, and `MiniCalendar` widgets for Daily Notes and Timetable.

use chrono::{Datelike, Days, Months, NaiveDate, Weekday};
use egui::{Align2, Color32, FontId, Frame, Margin, Pos2, Response, RichText, Rounding, Sense, Stroke, Ui, Vec2, Widget};

use crate::icons;
use crate::metrics::{font_icon, UiMetrics};
use crate::palette::{with_alpha, Palette};

/// Compact date pill/badge showing weekday + day number + month.
#[must_use = "Add with `ui.add(...)`."]
pub struct DateBadge {
    date: NaiveDate,
    is_today: bool,
    selected: bool,
    compact: bool,
}

impl DateBadge {
    /// Create a date badge for `date`.
    pub fn new(date: NaiveDate) -> Self {
        Self {
            date,
            is_today: false,
            selected: false,
            compact: false,
        }
    }

    /// Highlight as today's date.
    #[inline]
    pub fn today(mut self, is_today: bool) -> Self {
        self.is_today = is_today;
        self
    }

    /// Highlight as active/selected.
    #[inline]
    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }

    /// Compact inline pill (`"30/11"`) vs stacked mini-tile.
    #[inline]
    pub fn compact(mut self, compact: bool) -> Self {
        self.compact = compact;
        self
    }
}

impl Widget for DateBadge {
    fn ui(self, ui: &mut Ui) -> Response {
        let p = Palette::of(ui.ctx());
        let m = UiMetrics::of(ui.ctx());

        let (bg, fg, border) = if self.selected {
            (p.primary, p.on_primary, p.primary)
        } else if self.is_today {
            (
                with_alpha(p.primary, if p.is_dark { 40 } else { 26 }),
                p.primary,
                p.primary,
            )
        } else {
            (p.surface_alt, p.text, p.border)
        };

        if self.compact {
            let text = format!("{:02}/{:02}", self.date.day(), self.date.month());
            let frame = Frame::none()
                .fill(bg)
                .stroke(Stroke::new(1.0_f32, border))
                .rounding(Rounding::same(m.radius_pill))
                .inner_margin(Margin::symmetric(9.0, 3.0));
            return frame
                .show(ui, |ui| {
                    ui.label(RichText::new(text).size(m.font_xs).color(fg).strong());
                })
                .response;
        }

        let size = Vec2::new(44.0, 48.0);
        let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
        if ui.is_rect_visible(rect) {
            let painter = ui.painter();
            painter.rect(rect, Rounding::same(m.radius_md), bg, Stroke::new(1.0_f32, border));
            let wd = short_weekday(self.date.weekday());
            painter.text(
                Pos2::new(rect.center().x, rect.min.y + 13.0),
                Align2::CENTER_CENTER,
                wd,
                FontId::proportional(m.font_xs),
                if self.selected { p.on_primary } else { p.text_muted },
            );
            painter.text(
                Pos2::new(rect.center().x, rect.min.y + 32.0),
                Align2::CENTER_CENTER,
                format!("{}", self.date.day()),
                FontId::proportional(m.font_ct),
                fg,
            );
        }
        resp
    }
}

/// Compact 7-day horizontal week strip (Mon..Sun) for Daily Notes / Timetable navigation.
pub struct WeekStrip<'a> {
    selected: NaiveDate,
    today: Option<NaiveDate>,
    marked_dates: &'a [NaiveDate],
}

impl<'a> WeekStrip<'a> {
    /// Create a week strip centered on the week containing `selected`.
    pub fn new(selected: NaiveDate) -> Self {
        Self {
            selected,
            today: None,
            marked_dates: &[],
        }
    }

    /// Highlight `today` with a subtle accent ring.
    #[inline]
    pub fn today(mut self, today: NaiveDate) -> Self {
        self.today = Some(today);
        self
    }

    /// Show a small indicator dot under dates present in `dates` (e.g. dates with notes).
    #[inline]
    pub fn marked_dates(mut self, dates: &'a [NaiveDate]) -> Self {
        self.marked_dates = dates;
        self
    }

    /// Render the week strip and return `Some(clicked_date)` when a day is clicked.
    pub fn show(self, ui: &mut Ui) -> Option<NaiveDate> {
        let monday_offset = self.selected.weekday().num_days_from_monday() as u64;
        let monday = self
            .selected
            .checked_sub_days(Days::new(monday_offset))
            .unwrap_or(self.selected);

        let p = Palette::of(ui.ctx());
        let m = UiMetrics::of(ui.ctx());
        let mut clicked = None;

        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            for i in 0..7u64 {
                let day = monday.checked_add_days(Days::new(i)).unwrap_or(monday);
                let is_selected = day == self.selected;
                let is_today = self.today == Some(day);
                let is_marked = self.marked_dates.contains(&day);

                let (rect, resp) = ui.allocate_exact_size(Vec2::new(38.0, 48.0), Sense::click());
                if ui.is_rect_visible(rect) {
                    let (bg, fg, border) = if is_selected {
                        (p.primary, p.on_primary, p.primary)
                    } else if resp.hovered() {
                        (p.surface_alt, p.text_strong, p.border_strong)
                    } else if is_today {
                        (
                            with_alpha(p.primary, if p.is_dark { 36 } else { 22 }),
                            p.primary,
                            p.primary,
                        )
                    } else {
                        (p.card, p.text, p.border)
                    };

                    let painter = ui.painter();
                    painter.rect(rect, Rounding::same(m.radius_sm), bg, Stroke::new(1.0_f32, border));
                    painter.text(
                        Pos2::new(rect.center().x, rect.min.y + 12.0),
                        Align2::CENTER_CENTER,
                        short_weekday(day.weekday()),
                        FontId::proportional(m.font_xs),
                        if is_selected { p.on_primary } else { p.text_muted },
                    );
                    painter.text(
                        Pos2::new(rect.center().x, rect.min.y + 28.0),
                        Align2::CENTER_CENTER,
                        format!("{}", day.day()),
                        FontId::proportional(m.font_md),
                        fg,
                    );
                    if is_marked {
                        let dot_color = if is_selected { p.on_primary } else { p.secondary };
                        painter.circle_filled(
                            Pos2::new(rect.center().x, rect.max.y - 6.0),
                            2.2,
                            dot_color,
                        );
                    }
                }
                if resp.clicked() {
                    clicked = Some(day);
                }
            }
        });

        clicked
    }
}

/// Compact interactive month calendar helper for Daily Notes / Timetable.
pub struct MiniCalendar<'a> {
    visible_month: &'a mut NaiveDate,
    selected: NaiveDate,
    today: Option<NaiveDate>,
    marked_dates: &'a [NaiveDate],
}

impl<'a> MiniCalendar<'a> {
    /// Create a mini-calendar showing `visible_month`'s month and highlighting `selected`.
    pub fn new(visible_month: &'a mut NaiveDate, selected: NaiveDate) -> Self {
        Self {
            visible_month,
            selected,
            today: None,
            marked_dates: &[],
        }
    }

    /// Highlight `today`.
    #[inline]
    pub fn today(mut self, today: NaiveDate) -> Self {
        self.today = Some(today);
        self
    }

    /// Show small indicator dots under dates in `dates`.
    #[inline]
    pub fn marked_dates(mut self, dates: &'a [NaiveDate]) -> Self {
        self.marked_dates = dates;
        self
    }

    /// Render the mini-calendar and return `Some(date)` when a day cell is clicked.
    pub fn show(self, ui: &mut Ui) -> Option<NaiveDate> {
        let p = Palette::of(ui.ctx());
        let m = UiMetrics::of(ui.ctx());

        let year = self.visible_month.year();
        let month = self.visible_month.month();
        let first_of_month =
            NaiveDate::from_ymd_opt(year, month, 1).unwrap_or(*self.visible_month);
        let leading_blanks = first_of_month.weekday().num_days_from_monday() as i64;
        let days_in_month = days_in_month(year, month);

        self.render_inner(ui, &p, &m, first_of_month, leading_blanks, days_in_month)
    }

    fn render_inner(
        self,
        ui: &mut Ui,
        p: &Palette,
        m: &UiMetrics,
        first_of_month: NaiveDate,
        leading_blanks: i64,
        days_in_month: u32,
    ) -> Option<NaiveDate> {
        let mut clicked_date = None;
        let cell_size = Vec2::new(30.0, 28.0);

        Frame::none()
            .fill(p.card)
            .stroke(Stroke::new(1.0_f32, p.border))
            .rounding(Rounding::same(m.radius_lg))
            .inner_margin(Margin::same(12.0))
            .show(ui, |ui| {
                ui.set_width(7.0 * cell_size.x + 6.0 * 4.0);

                // Month navigation header.
                ui.horizontal(|ui| {
                    if ui
                        .add(
                            egui::Button::new(
                                RichText::new(icons::ARROW_LEFT)
                                    .font(font_icon(m.font_md))
                                    .color(p.text_muted),
                            )
                            .frame(false),
                        )
                        .clicked()
                    {
                        if let Some(prev) = first_of_month.checked_sub_months(Months::new(1)) {
                            *self.visible_month = prev;
                        }
                    }

                    ui.with_layout(egui::Layout::centered_and_justified(egui::Direction::LeftToRight), |ui| {
                        ui.label(
                            RichText::new(format!(
                                "{} {}",
                                month_name(first_of_month.month()),
                                first_of_month.year()
                            ))
                            .size(m.font_md)
                            .color(p.text_strong)
                            .strong(),
                        );
                    });

                    if ui
                        .add(
                            egui::Button::new(
                                RichText::new(icons::ARROW_RIGHT)
                                    .font(font_icon(m.font_md))
                                    .color(p.text_muted),
                            )
                            .frame(false),
                        )
                        .clicked()
                    {
                        if let Some(next) = first_of_month.checked_add_months(Months::new(1)) {
                            *self.visible_month = next;
                        }
                    }
                });

                ui.add_space(6.0);

                // Weekday headers (Mon..Sun).
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    for lbl in ["T2", "T3", "T4", "T5", "T6", "T7", "CN"] {
                        let (r, _) = ui.allocate_exact_size(Vec2::new(cell_size.x, 18.0), Sense::hover());
                        ui.painter().text(
                            r.center(),
                            Align2::CENTER_CENTER,
                            lbl,
                            FontId::proportional(m.font_xs),
                            p.text_muted,
                        );
                    }
                });

                ui.add_space(4.0);

                // 6-row grid.
                let total_cells = (leading_blanks as u32 + days_in_month).div_ceil(7) * 7;
                for row_start in (0..total_cells).step_by(7) {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 4.0;
                        for col in 0..7 {
                            let idx = (row_start + col) as i64 - leading_blanks;
                            if idx < 0 || idx >= days_in_month as i64 {
                                ui.allocate_exact_size(cell_size, Sense::hover());
                                continue;
                            }
                            let day_num = (idx + 1) as u32;
                            let date = NaiveDate::from_ymd_opt(
                                first_of_month.year(),
                                first_of_month.month(),
                                day_num,
                            )
                            .unwrap_or(first_of_month);

                            let is_selected = date == self.selected;
                            let is_today = self.today == Some(date);
                            let is_marked = self.marked_dates.contains(&date);

                            let (rect, resp) = ui.allocate_exact_size(cell_size, Sense::click());
                            if ui.is_rect_visible(rect) {
                                let (bg, fg, stroke) = if is_selected {
                                    (p.primary, p.on_primary, Stroke::NONE)
                                } else if resp.hovered() {
                                    (p.surface_alt, p.text_strong, Stroke::NONE)
                                } else if is_today {
                                    (
                                        with_alpha(p.primary, if p.is_dark { 36 } else { 24 }),
                                        p.primary,
                                        Stroke::new(1.0_f32, p.primary),
                                    )
                                } else {
                                    (Color32::TRANSPARENT, p.text, Stroke::NONE)
                                };

                                let painter = ui.painter();
                                painter.rect(rect, Rounding::same(m.radius_sm), bg, stroke);
                                painter.text(
                                    Pos2::new(rect.center().x, rect.center().y - if is_marked { 2.0 } else { 0.0 }),
                                    Align2::CENTER_CENTER,
                                    format!("{day_num}"),
                                    FontId::proportional(m.font_sm),
                                    fg,
                                );
                                if is_marked {
                                    painter.circle_filled(
                                        Pos2::new(rect.center().x, rect.max.y - 4.0),
                                        2.0,
                                        if is_selected { p.on_primary } else { p.secondary },
                                    );
                                }
                            }
                            if resp.clicked() {
                                clicked_date = Some(date);
                            }
                        }
                    });
                }
            });

        clicked_date
    }
}

const fn short_weekday(w: Weekday) -> &'static str {
    match w {
        Weekday::Mon => "T2",
        Weekday::Tue => "T3",
        Weekday::Wed => "T4",
        Weekday::Thu => "T5",
        Weekday::Fri => "T6",
        Weekday::Sat => "T7",
        Weekday::Sun => "CN",
    }
}

const fn month_name(month: u32) -> &'static str {
    match month {
        1 => "Tháng 1",
        2 => "Tháng 2",
        3 => "Tháng 3",
        4 => "Tháng 4",
        5 => "Tháng 5",
        6 => "Tháng 6",
        7 => "Tháng 7",
        8 => "Tháng 8",
        9 => "Tháng 9",
        10 => "Tháng 10",
        11 => "Tháng 11",
        _ => "Tháng 12",
    }
}

/// Number of days in `(year, month)` (`1..=12`).
pub fn days_in_month(year: i32, month: u32) -> u32 {
    let first = NaiveDate::from_ymd_opt(year, month, 1);
    let next = first.and_then(|d| d.checked_add_months(Months::new(1)));
    match (first, next) {
        (Some(a), Some(b)) => (b - a).num_days() as u32,
        _ => 30,
    }
}
