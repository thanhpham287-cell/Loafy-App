//! Lightweight GFM Markdown preview renderer using `pulldown-cmark` directly onto [`egui::Ui`].
//!
//! Supports headings (H1–H6), bold, italic, strikethrough, inline code,
//! fenced/indented code blocks, blockquotes, ordered/unordered lists, GFM task
//! lists (`[x]`/`[ ]`), horizontal rules, clickable links, and tables — with
//! zero `syntect` dependency.

use egui::{
    text::LayoutJob, Color32, FontFamily, FontId, Frame, Margin, RichText, Rounding, Stroke,
    TextFormat, Ui,
};
use pulldown_cmark::{CodeBlockKind, Event, HeadingLevel, Options, Parser, Tag, TagEnd};

use crate::icons;
use crate::metrics::UiMetrics;
use crate::palette::{with_alpha, Palette};

/// Configurable GFM Markdown renderer.
#[derive(Clone, Debug)]
pub struct MarkdownViewer {
    heading_scale: f32,
}

impl Default for MarkdownViewer {
    fn default() -> Self {
        Self::new()
    }
}

impl MarkdownViewer {
    /// Create a markdown viewer with default typography proportions.
    pub fn new() -> Self {
        Self { heading_scale: 1.0 }
    }

    /// Scale heading sizes relative to the active theme metrics.
    #[inline]
    pub fn heading_scale(mut self, scale: f32) -> Self {
        self.heading_scale = scale.clamp(0.75, 1.5);
        self
    }

    /// Render `source` Markdown onto `ui`.
    pub fn show(&self, ui: &mut Ui, source: &str) {
        render_markdown_with_scale(ui, source, self.heading_scale);
    }
}

/// Convenience function to render GFM Markdown onto `ui` using active theme metrics.
pub fn render_markdown(ui: &mut Ui, source: &str) {
    render_markdown_with_scale(ui, source, 1.0);
}

#[derive(Clone, Debug)]
enum InlinePiece {
    Text {
        text: String,
        bold: bool,
        italic: bool,
        strike: bool,
        code: bool,
    },
    Link {
        text: String,
        url: String,
    },
}

#[derive(Clone, Debug)]
enum ListKind {
    Unordered,
    Ordered(u64),
}

struct InlineState {
    bold: bool,
    italic: bool,
    strike: bool,
    link_url: Option<String>,
    link_buf: String,
    pieces: Vec<InlinePiece>,
}

impl InlineState {
    fn new() -> Self {
        Self {
            bold: false,
            italic: false,
            strike: false,
            link_url: None,
            link_buf: String::new(),
            pieces: Vec::new(),
        }
    }

    fn push_text(&mut self, s: &str, code: bool) {
        if self.link_url.is_some() {
            self.link_buf.push_str(s);
            return;
        }
        self.pieces.push(InlinePiece::Text {
            text: s.to_owned(),
            bold: self.bold,
            italic: self.italic,
            strike: self.strike,
            code,
        });
    }

    fn flush_link(&mut self) {
        if let Some(url) = self.link_url.take() {
            let text = if self.link_buf.is_empty() {
                url.clone()
            } else {
                std::mem::take(&mut self.link_buf)
            };
            self.pieces.push(InlinePiece::Link { text, url });
        }
    }

    fn has_links(&self) -> bool {
        self.pieces
            .iter()
            .any(|p| matches!(p, InlinePiece::Link { .. }))
    }

    fn take_pieces(&mut self) -> Vec<InlinePiece> {
        std::mem::take(&mut self.pieces)
    }
}

fn make_text_format(
    p: &Palette,
    font_size: f32,
    bold: bool,
    italic: bool,
    strike: bool,
    code: bool,
    override_color: Option<Color32>,
) -> TextFormat {
    let family = if code {
        FontFamily::Monospace
    } else if bold {
        crate::metrics::semibold_family()
    } else {
        FontFamily::Proportional
    };
    let color = override_color.unwrap_or(if code {
        p.primary
    } else if bold {
        p.text_strong
    } else {
        p.text
    });
    let mut fmt = TextFormat {
        font_id: FontId::new(if code { font_size * 0.92 } else { font_size }, family),
        color,
        italics: italic,
        strikethrough: if strike {
            Stroke::new(1.0_f32, p.text_muted)
        } else {
            Stroke::NONE
        },
        ..Default::default()
    };
    if code {
        fmt.background = p.surface_alt;
    }
    if bold && !code {
        // egui uses color contrast + slight underline/size or font weight; keeping text_strong makes bold crisp.
        fmt.color = p.text_strong;
    }
    fmt
}

fn flush_inline_pieces(
    ui: &mut Ui,
    pieces: Vec<InlinePiece>,
    p: &Palette,
    font_size: f32,
    override_color: Option<Color32>,
    has_links: bool,
) {
    if pieces.is_empty() {
        return;
    }

    if !has_links {
        let mut job = LayoutJob::default();
        for piece in pieces {
            if let InlinePiece::Text {
                text,
                bold,
                italic,
                strike,
                code,
            } = piece
            {
                let fmt = make_text_format(
                    p,
                    font_size,
                    bold,
                    italic,
                    strike,
                    code,
                    override_color,
                );
                job.append(&text, 0.0, fmt);
            }
        }
        ui.add(egui::Label::new(job).wrap());
        return;
    }

    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        let mut job = LayoutJob::default();
        for piece in pieces {
            match piece {
                InlinePiece::Text {
                    text,
                    bold,
                    italic,
                    strike,
                    code,
                } => {
                    let fmt = make_text_format(
                        p,
                        font_size,
                        bold,
                        italic,
                        strike,
                        code,
                        override_color,
                    );
                    job.append(&text, 0.0, fmt);
                }
                InlinePiece::Link { text, url } => {
                    if !job.is_empty() {
                        ui.label(std::mem::take(&mut job));
                    }
                    let link_rt = RichText::new(text)
                        .size(font_size)
                        .color(p.primary)
                        .underline();
                    ui.hyperlink_to(link_rt, url);
                }
            }
        }
        if !job.is_empty() {
            ui.label(job);
        }
    });
}

fn render_markdown_with_scale(ui: &mut Ui, source: &str, heading_scale: f32) {
    let p = Palette::of(ui.ctx());
    let m = UiMetrics::of(ui.ctx());

    let opts = Options::ENABLE_STRIKETHROUGH | Options::ENABLE_TABLES | Options::ENABLE_TASKLISTS;
    let parser = Parser::new_ext(source, opts);

    let mut inline = InlineState::new();
    let mut heading_level: Option<HeadingLevel> = None;
    let mut in_blockquote = false;
    let mut in_code_block = false;
    let mut code_lang = String::new();
    let mut code_buf = String::new();

    let mut list_stack: Vec<ListKind> = Vec::new();
    let mut pending_task_marker: Option<bool> = None;
    let mut item_active = false;

    // Simple table buffer
    let mut in_table = false;
    let mut table_rows: Vec<Vec<String>> = Vec::new();
    let mut current_row: Vec<String> = Vec::new();
    let mut in_cell = false;
    let mut cell_buf = String::new();

    for event in parser {
        match event {
            Event::Start(Tag::Heading { level, .. }) => {
                heading_level = Some(level);
            }
            Event::End(TagEnd::Heading(_)) => {
                let level = heading_level.take().unwrap_or(HeadingLevel::H2);
                let size = match level {
                    HeadingLevel::H1 => m.font_2xl * heading_scale,
                    HeadingLevel::H2 => m.font_xl * heading_scale,
                    HeadingLevel::H3 => m.font_lg * heading_scale,
                    HeadingLevel::H4 => m.font_ct * heading_scale,
                    _ => m.font_md * heading_scale,
                };
                ui.add_space(m.space_sm);
                let has_links = inline.has_links();
                let pieces = inline.take_pieces();
                flush_inline_pieces(ui, pieces, &p, size, Some(p.text_strong), has_links);
                if matches!(level, HeadingLevel::H1 | HeadingLevel::H2) {
                    ui.add_space(2.0);
                    ui.separator();
                }
                ui.add_space(m.space_xs);
            }

            Event::Start(Tag::Paragraph) => {}
            Event::End(TagEnd::Paragraph) => {
                let has_links = inline.has_links();
                let pieces = inline.take_pieces();
                if in_blockquote {
                    render_blockquote_pieces(ui, pieces, &p, &m, has_links);
                } else if item_active {
                    render_list_item_pieces(
                        ui,
                        pieces,
                        &p,
                        &m,
                        &mut list_stack,
                        pending_task_marker.take(),
                        has_links,
                    );
                } else {
                    flush_inline_pieces(ui, pieces, &p, m.font_md, None, has_links);
                    ui.add_space(m.space_xs);
                }
            }

            Event::Start(Tag::BlockQuote(_)) => {
                in_blockquote = true;
            }
            Event::End(TagEnd::BlockQuote(_)) => {
                if !inline.pieces.is_empty() {
                    let has_links = inline.has_links();
                    let pieces = inline.take_pieces();
                    render_blockquote_pieces(ui, pieces, &p, &m, has_links);
                }
                in_blockquote = false;
                ui.add_space(m.space_xs);
            }

            Event::Start(Tag::CodeBlock(kind)) => {
                in_code_block = true;
                code_buf.clear();
                code_lang = match kind {
                    CodeBlockKind::Fenced(lang) => lang.to_string(),
                    CodeBlockKind::Indented => String::new(),
                };
            }
            Event::End(TagEnd::CodeBlock) => {
                in_code_block = false;
                let trimmed = code_buf.trim_end_matches('\n');
                Frame::none()
                    .fill(p.surface_alt)
                    .stroke(Stroke::new(1.0_f32, p.border))
                    .rounding(Rounding::same(m.radius_sm))
                    .inner_margin(Margin::same(10.0))
                    .show(ui, |ui| {
                        ui.set_min_width(ui.available_width());
                        if !code_lang.is_empty() {
                            ui.label(
                                RichText::new(&code_lang)
                                    .size(m.font_xs)
                                    .color(p.text_muted),
                            );
                            ui.add_space(4.0);
                        }
                        ui.add(
                            egui::Label::new(
                                RichText::new(trimmed)
                                    .family(FontFamily::Monospace)
                                    .size(m.font_mono)
                                    .color(p.text),
                            )
                            .wrap(),
                        );
                    });
                code_buf.clear();
                code_lang.clear();
                ui.add_space(m.space_xs);
            }

            Event::Start(Tag::List(start_idx)) => {
                list_stack.push(match start_idx {
                    Some(n) => ListKind::Ordered(n),
                    None => ListKind::Unordered,
                });
            }
            Event::End(TagEnd::List(_)) => {
                list_stack.pop();
                if list_stack.is_empty() {
                    ui.add_space(m.space_xs);
                }
            }

            Event::Start(Tag::Item) => {
                item_active = true;
                pending_task_marker = None;
            }
            Event::End(TagEnd::Item) => {
                if !inline.pieces.is_empty() || pending_task_marker.is_some() {
                    let has_links = inline.has_links();
                    let pieces = inline.take_pieces();
                    render_list_item_pieces(
                        ui,
                        pieces,
                        &p,
                        &m,
                        &mut list_stack,
                        pending_task_marker.take(),
                        has_links,
                    );
                }
                item_active = false;
            }

            Event::TaskListMarker(checked) => {
                pending_task_marker = Some(checked);
            }

            Event::Start(Tag::Emphasis) => inline.italic = true,
            Event::End(TagEnd::Emphasis) => inline.italic = false,
            Event::Start(Tag::Strong) => inline.bold = true,
            Event::End(TagEnd::Strong) => inline.bold = false,
            Event::Start(Tag::Strikethrough) => inline.strike = true,
            Event::End(TagEnd::Strikethrough) => inline.strike = false,

            Event::Start(Tag::Link { dest_url, .. }) => {
                inline.link_url = Some(dest_url.to_string());
                inline.link_buf.clear();
            }
            Event::End(TagEnd::Link) => {
                inline.flush_link();
            }

            Event::Start(Tag::Table(_)) => {
                in_table = true;
                table_rows.clear();
            }
            Event::End(TagEnd::Table) => {
                in_table = false;
                render_table(ui, &table_rows, &p, &m);
                table_rows.clear();
                ui.add_space(m.space_xs);
            }
            Event::Start(Tag::TableHead) | Event::Start(Tag::TableRow) => {
                current_row.clear();
            }
            Event::End(TagEnd::TableHead) | Event::End(TagEnd::TableRow) => {
                if !current_row.is_empty() {
                    table_rows.push(std::mem::take(&mut current_row));
                }
            }
            Event::Start(Tag::TableCell) => {
                in_cell = true;
                cell_buf.clear();
            }
            Event::End(TagEnd::TableCell) => {
                in_cell = false;
                current_row.push(std::mem::take(&mut cell_buf));
            }

            Event::Text(text) => {
                if in_code_block {
                    code_buf.push_str(&text);
                } else if in_table && in_cell {
                    cell_buf.push_str(&text);
                } else {
                    inline.push_text(&text, false);
                }
            }
            Event::Code(code) => {
                if in_table && in_cell {
                    cell_buf.push_str(&code);
                } else {
                    inline.push_text(&code, true);
                }
            }
            Event::SoftBreak => {
                if in_code_block {
                    code_buf.push('\n');
                } else {
                    inline.push_text("\n", false);
                }
            }
            Event::HardBreak => {
                if in_code_block {
                    code_buf.push('\n');
                } else {
                    inline.push_text("\n", false);
                }
            }
            Event::Rule => {
                ui.add_space(m.space_xs);
                ui.separator();
                ui.add_space(m.space_xs);
            }
            _ => {}
        }
    }
}

fn render_blockquote_pieces(
    ui: &mut Ui,
    pieces: Vec<InlinePiece>,
    p: &Palette,
    m: &UiMetrics,
    has_links: bool,
) {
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
            ui.set_min_width(ui.available_width());
            flush_inline_pieces(ui, pieces, p, m.font_md, Some(p.text_muted), has_links);
        });
    let r = resp.response.rect;
    let bar = egui::Rect::from_min_max(r.min, egui::pos2(r.min.x + 3.5, r.max.y));
    ui.painter()
        .rect_filled(bar, Rounding::same(2.0), p.primary);
}

fn render_list_item_pieces(
    ui: &mut Ui,
    mut pieces: Vec<InlinePiece>,
    p: &Palette,
    m: &UiMetrics,
    list_stack: &mut [ListKind],
    task_marker: Option<bool>,
    has_links: bool,
) {
    let depth = list_stack.len().saturating_sub(1);
    let indent = (depth as f32) * 18.0;

    if task_marker == Some(true) {
        for piece in &mut pieces {
            if let InlinePiece::Text { strike, .. } = piece {
                *strike = true;
            }
        }
    }
    let text_color = if task_marker == Some(true) {
        Some(p.text_muted)
    } else {
        None
    };

    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        if indent > 0.0 {
            ui.add_space(indent);
        }

        let line_h = ui
            .text_style_height(&egui::TextStyle::Body)
            .max(m.font_md * 1.35);

        match task_marker {
            Some(checked) => {
                let (rect, _) =
                    ui.allocate_exact_size(egui::vec2(16.0, line_h), egui::Sense::hover());
                let box_rect = egui::Rect::from_center_size(
                    egui::pos2(rect.center().x, rect.min.y + line_h * 0.5),
                    egui::vec2(14.0, 14.0),
                );
                if checked {
                    ui.painter()
                        .rect_filled(box_rect, Rounding::same(3.5), p.success);
                    ui.painter().text(
                        box_rect.center(),
                        egui::Align2::CENTER_CENTER,
                        icons::CHECK,
                        crate::metrics::font_icon(10.0),
                        p.on_primary,
                    );
                } else {
                    ui.painter().rect_stroke(
                        box_rect,
                        Rounding::same(3.5),
                        Stroke::new(1.5_f32, p.border_strong),
                    );
                }
            }
            None => match list_stack.last_mut() {
                Some(ListKind::Ordered(n)) => {
                    let (rect, _) =
                        ui.allocate_exact_size(egui::vec2(22.0, line_h), egui::Sense::hover());
                    let label = format!("{n}.");
                    *n += 1;
                    ui.painter().text(
                        egui::pos2(rect.max.x - 1.0, rect.min.y + line_h * 0.5),
                        egui::Align2::RIGHT_CENTER,
                        label,
                        crate::metrics::font_semibold(m.font_sm),
                        p.primary,
                    );
                }
                _ => {
                    let (rect, _) =
                        ui.allocate_exact_size(egui::vec2(12.0, line_h), egui::Sense::hover());
                    let center = egui::pos2(rect.center().x, rect.min.y + line_h * 0.52);
                    if depth == 0 {
                        ui.painter().circle_filled(center, 2.6, p.primary);
                    } else {
                        ui.painter()
                            .circle_stroke(center, 2.6, Stroke::new(1.3_f32, p.primary));
                    }
                }
            },
        }

        ui.vertical(|ui| {
            flush_inline_pieces(ui, pieces, p, m.font_md, text_color, has_links);
        });
    });
}

fn render_table(ui: &mut Ui, rows: &[Vec<String>], p: &Palette, m: &UiMetrics) {
    if rows.is_empty() {
        return;
    }
    Frame::none()
        .fill(p.card)
        .stroke(Stroke::new(1.0_f32, p.border))
        .rounding(Rounding::same(m.radius_sm))
        .inner_margin(Margin::same(8.0))
        .show(ui, |ui| {
            egui::Grid::new(ui.id().with("md_table"))
                .striped(true)
                .spacing([16.0, 6.0])
                .show(ui, |ui| {
                    for (row_idx, row) in rows.iter().enumerate() {
                        for cell in row {
                            if row_idx == 0 {
                                ui.label(
                                    RichText::new(cell)
                                        .size(m.font_sm)
                                        .color(p.text_strong)
                                        .strong(),
                                );
                            } else {
                                ui.label(
                                    RichText::new(cell)
                                        .size(m.font_sm)
                                        .color(p.text),
                                );
                            }
                        }
                        ui.end_row();
                    }
                });
        });
}
