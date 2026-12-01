//! Mutually-exclusive segmented control inspired by modern macOS / linear UI.

use egui::{pos2, vec2, Color32, CursorIcon, FontId, Galley, Rect, Rounding, Sense, Stroke, Ui};
use std::sync::Arc;

use crate::metrics::{font_icon, UiMetrics};
use crate::palette::{with_alpha, Palette};

pub struct SegmentedOption<'a, T: Copy + PartialEq> {
    pub value: T,
    pub label: &'a str,
    pub icon: Option<&'a str>,
    pub tooltip: Option<&'a str>,
}

impl<'a, T: Copy + PartialEq> SegmentedOption<'a, T> {
    pub fn new(value: T, label: &'a str) -> Self {
        Self {
            value,
            label,
            icon: None,
            tooltip: None,
        }
    }

    pub fn icon(mut self, icon: &'a str) -> Self {
        self.icon = Some(icon);
        self
    }

    pub fn tooltip(mut self, tip: &'a str) -> Self {
        self.tooltip = Some(tip);
        self
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum SegmentedSize {
    Small,
    #[default]
    Medium,
}

pub struct SegmentedControl<'a, T: Copy + PartialEq> {
    current: &'a mut T,
    options: Vec<SegmentedOption<'a, T>>,
    size: SegmentedSize,
}

impl<'a, T: Copy + PartialEq> SegmentedControl<'a, T> {
    pub fn new(current: &'a mut T, options: Vec<SegmentedOption<'a, T>>) -> Self {
        Self {
            current,
            options,
            size: SegmentedSize::Medium,
        }
    }

    pub fn size(mut self, size: SegmentedSize) -> Self {
        self.size = size;
        self
    }

    /// Render the segmented control and return `true` if the selected value changed.
    pub fn show(self, ui: &mut Ui) -> bool {
        if self.options.is_empty() {
            return false;
        }

        let p = Palette::of(ui.ctx());
        let m = UiMetrics::of(ui.ctx());

        let (font_size, pad_x, pad_y, track_pad) = match self.size {
            SegmentedSize::Small => (m.font_xs, 10.0, 5.0, 3.0),
            SegmentedSize::Medium => (m.font_sm, 13.0, 6.0, 3.0),
        };

        struct Measured {
            icon_g: Option<Arc<Galley>>,
            label_g: Arc<Galley>,
            width: f32,
            height: f32,
        }

        let mut measured = Vec::with_capacity(self.options.len());
        let mut total_w = track_pad * 2.0;
        let mut max_seg_h = 0.0_f32;

        for opt in &self.options {
            let icon_size = (font_size * 1.25).round();
            let icon_g = opt.icon.map(|ic| {
                ui.painter().layout_no_wrap(
                    ic.to_owned(),
                    font_icon(icon_size),
                    Color32::PLACEHOLDER,
                )
            });
            let label_g = ui.painter().layout_no_wrap(
                opt.label.to_owned(),
                FontId::proportional(font_size),
                Color32::PLACEHOLDER,
            );
            let gap = if icon_g.is_some() && !opt.label.is_empty() {
                5.0
            } else {
                0.0
            };
            let iw = icon_g.as_ref().map_or(0.0, |g| g.size().x);
            let lw = label_g.size().x;
            let ih = icon_g.as_ref().map_or(0.0, |g| g.size().y);
            let lh = label_g.size().y;

            let w = iw + gap + lw + pad_x * 2.0;
            let h = ih.max(lh) + pad_y * 2.0;
            total_w += w;
            max_seg_h = max_seg_h.max(h);

            measured.push(Measured {
                icon_g,
                label_g,
                width: w,
                height: h,
            });
        }

        let total_h = max_seg_h + track_pad * 2.0;
        let (track_rect, _) = ui.allocate_exact_size(vec2(total_w, total_h), Sense::hover());

        ui.painter().rect_filled(
            track_rect,
            Rounding::same(m.radius_sm + 2.0),
            p.surface_alt,
        );
        ui.painter().rect_stroke(
            track_rect,
            Rounding::same(m.radius_sm + 2.0),
            Stroke::new(1.0_f32, p.border),
        );

        let mut changed = false;
        let mut x = track_rect.min.x + track_pad;
        let seg_y = track_rect.min.y + track_pad;

        for (opt, meas) in self.options.iter().zip(measured.into_iter()) {
            let seg_rect = Rect::from_min_size(pos2(x, seg_y), vec2(meas.width, max_seg_h));
            let id = ui.make_persistent_id(("seg_opt", opt.label, x as i32));
            let resp = ui.interact(seg_rect, id, Sense::click());
            if resp.hovered() {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            }

            let is_active = *self.current == opt.value;
            if is_active {
                ui.painter()
                    .rect_filled(seg_rect, Rounding::same(m.radius_sm), p.card);
                ui.painter().rect_stroke(
                    seg_rect,
                    Rounding::same(m.radius_sm),
                    Stroke::new(
                        1.0_f32,
                        with_alpha(p.primary, if p.is_dark { 150 } else { 110 }),
                    ),
                );
            } else if resp.hovered() {
                ui.painter().rect_filled(
                    seg_rect,
                    Rounding::same(m.radius_sm),
                    with_alpha(p.card, 110),
                );
            }

            let fg = if is_active {
                p.primary
            } else if resp.hovered() {
                p.text_strong
            } else {
                p.text_muted
            };

            let gap = if meas.icon_g.is_some() && !opt.label.is_empty() {
                5.0
            } else {
                0.0
            };
            let iw = meas.icon_g.as_ref().map_or(0.0, |g| g.size().x);
            let lw = meas.label_g.size().x;
            let content_w = iw + gap + lw;
            let mut cx = seg_rect.center().x - content_w * 0.5;
            if let Some(ig) = meas.icon_g {
                let pos = pos2(cx, seg_rect.center().y - ig.size().y * 0.5);
                ui.painter().galley(pos, ig, fg);
                cx += iw + gap;
            }
            let lpos = pos2(cx, seg_rect.center().y - meas.label_g.size().y * 0.5);
            ui.painter().galley(lpos, meas.label_g, fg);

            if let Some(tip) = opt.tooltip {
                let _ = resp.clone().on_hover_text(tip);
            }

            if resp.clicked() && !is_active {
                *self.current = opt.value;
                changed = true;
            }

            let _ = meas.height;
            x += meas.width;
        }

        changed
    }
}
