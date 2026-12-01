//! Centered `Modal` overlay dialog (for Quick Add `Cmd+K`, Pomodoro prompts, confirmations).

use egui::{
    epaint::Shadow, Align2, Area, Color32, Context, Frame, Id, InnerResponse, Key, Margin,
    Modifiers, Order, RichText, Rounding, Sense, Stroke, Ui, Vec2, WidgetText,
};

use crate::icons;
use crate::metrics::{font_icon, UiMetrics};
use crate::palette::{with_alpha, Palette};

type FooterFn<'a> = Box<dyn FnOnce(&mut Ui) + 'a>;

/// Centered modal overlay with dimmed backdrop, `Esc` dismissal, and optional footer.
#[must_use = "Call `.show(ctx, |ui| ...)` to render the modal."]
pub struct Modal<'a> {
    id: Id,
    open: &'a mut bool,
    heading: Option<WidgetText>,
    subtitle: Option<WidgetText>,
    max_width: f32,
    closable: bool,
    close_on_backdrop: bool,
    close_on_escape: bool,
    footer: Option<FooterFn<'a>>,
}

impl<'a> Modal<'a> {
    /// Create a modal keyed by `id_source` and bound to `open`.
    pub fn new(id_source: impl std::hash::Hash, open: &'a mut bool) -> Self {
        Self {
            id: Id::new(id_source),
            open,
            heading: None,
            subtitle: None,
            max_width: 460.0,
            closable: true,
            close_on_backdrop: true,
            close_on_escape: true,
            footer: None,
        }
    }

    /// Set the modal title.
    pub fn heading(mut self, heading: impl Into<WidgetText>) -> Self {
        self.heading = Some(heading.into());
        self
    }

    /// Set an optional muted subtitle under the title.
    pub fn subtitle(mut self, subtitle: impl Into<WidgetText>) -> Self {
        self.subtitle = Some(subtitle.into());
        self
    }

    /// Set maximum dialog width in points (default: `460.0`).
    #[inline]
    pub fn max_width(mut self, width: f32) -> Self {
        self.max_width = width.max(220.0);
        self
    }

    /// Show or hide the top-right close button (default: `true`).
    #[inline]
    pub fn closable(mut self, closable: bool) -> Self {
        self.closable = closable;
        self
    }

    /// Close modal when clicking the dimmed backdrop (default: `true`).
    #[inline]
    pub fn close_on_backdrop(mut self, close: bool) -> Self {
        self.close_on_backdrop = close;
        self
    }

    /// Close modal when pressing `Escape` (default: `true`).
    #[inline]
    pub fn close_on_escape(mut self, close: bool) -> Self {
        self.close_on_escape = close;
        self
    }

    /// Provide a footer closure rendered at the bottom of the dialog.
    pub fn footer(mut self, footer: impl FnOnce(&mut Ui) + 'a) -> Self {
        self.footer = Some(Box::new(footer));
        self
    }

    /// Render the modal if `*open` is `true`. Returns `None` when closed.
    pub fn show<R>(
        self,
        ctx: &Context,
        body: impl FnOnce(&mut Ui) -> R,
    ) -> Option<InnerResponse<R>> {
        if !*self.open {
            return None;
        }

        let p = Palette::of(ctx);
        let m = UiMetrics::of(ctx);
        let screen = ctx.screen_rect();

        let mut should_close = false;

        if self.closable && self.close_on_escape {
            let esc_pressed = ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape));
            if esc_pressed {
                should_close = true;
            }
        }

        // Full-screen dimmed backdrop swallowing clicks underneath (Order::Middle so it
        // always sits above panels on Order::Background and never above the dialog on Order::Foreground).
        let backdrop_id = self.id.with("backdrop");
        Area::new(backdrop_id)
            .order(Order::Middle)
            .fixed_pos(screen.min)
            .interactable(true)
            .show(ctx, |ui| {
                let (_, bg_resp) = ui.allocate_exact_size(screen.size(), Sense::click());
                let scrim_alpha = if p.is_dark { 160 } else { 95 };
                ui.painter().rect_filled(
                    screen,
                    Rounding::ZERO,
                    with_alpha(Color32::BLACK, scrim_alpha),
                );
                if self.closable && self.close_on_backdrop && bg_resp.clicked() {
                    should_close = true;
                }
            });

        // Centered dialog card.
        let card_width = self.max_width.min((screen.width() - 32.0).max(200.0));
        let card_id = self.id.with("dialog");
        let area_resp = Area::new(card_id)
            .order(Order::Foreground)
            .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
            .interactable(true)
            .show(ctx, |ui| {
                let frame = Frame::none()
                    .fill(p.elevated)
                    .stroke(Stroke::new(1.0_f32, p.border_strong))
                    .rounding(Rounding::same(m.radius_lg))
                    .inner_margin(Margin::same(20.0))
                    .shadow(Shadow {
                        offset: Vec2::new(0.0, 12.0),
                        blur: 32.0,
                        spread: 0.0,
                        color: with_alpha(Color32::BLACK, if p.is_dark { 150 } else { 42 }),
                    });

                frame
                    .show(ui, |ui| {
                        ui.set_width(card_width - 40.0);

                        if self.heading.is_some() || self.closable {
                            ui.horizontal(|ui| {
                                ui.vertical(|ui| {
                                    if let Some(h) = self.heading {
                                        ui.label(
                                            RichText::new(h.text())
                                                .size(m.font_lg)
                                                .color(p.text_strong)
                                                .strong(),
                                        );
                                    }
                                    if let Some(sub) = self.subtitle {
                                        ui.add_space(2.0);
                                        ui.label(
                                            RichText::new(sub.text())
                                                .size(m.font_sm)
                                                .color(p.text_muted),
                                        );
                                    }
                                });
                                if self.closable {
                                    ui.with_layout(
                                        egui::Layout::right_to_left(egui::Align::TOP),
                                        |ui| {
                                            let close = ui.add(
                                                egui::Button::new(
                                                    RichText::new(icons::CLOSE)
                                                        .font(font_icon(m.font_md))
                                                        .color(p.text_muted),
                                                )
                                                .frame(false),
                                            );
                                            if close.clicked() {
                                                should_close = true;
                                            }
                                        },
                                    );
                                }
                            });
                            ui.add_space(m.space_md);
                        }

                        let out = body(ui);

                        if let Some(footer_fn) = self.footer {
                            ui.add_space(m.space_lg);
                            ui.separator();
                            ui.add_space(m.space_sm);
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    footer_fn(ui);
                                },
                            );
                        }

                        out
                    })
                    .inner
            });

        if should_close {
            *self.open = false;
        }

        Some(area_resp)
    }
}
