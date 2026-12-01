//! Block-based Markdown model, parser/serializer, and inline live-styled TextEdit layouter
//! powering the single-canvas Word-style note editor.

use std::sync::Arc;

use corgi_ui::{font_semibold, Palette};
use egui::{text::LayoutJob, Color32, FontId, Galley, Stroke, TextFormat, Ui};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NoteBlock {
    Paragraph(String),
    Heading { level: u8, text: String },
    BulletItem(String),
    NumberedItem(String),
    CheckItem { checked: bool, text: String },
    Quote(String),
    CodeBlock { lang: String, code: String },
    Table { rows: Vec<Vec<String>> },
    Divider,
}

impl NoteBlock {
    pub fn text(&self) -> Option<&str> {
        match self {
            NoteBlock::Paragraph(t)
            | NoteBlock::Heading { text: t, .. }
            | NoteBlock::BulletItem(t)
            | NoteBlock::NumberedItem(t)
            | NoteBlock::CheckItem { text: t, .. }
            | NoteBlock::Quote(t) => Some(t.as_str()),
            NoteBlock::CodeBlock { .. } | NoteBlock::Table { .. } | NoteBlock::Divider => None,
        }
    }

    pub fn text_mut(&mut self) -> Option<&mut String> {
        match self {
            NoteBlock::Paragraph(t)
            | NoteBlock::Heading { text: t, .. }
            | NoteBlock::BulletItem(t)
            | NoteBlock::NumberedItem(t)
            | NoteBlock::CheckItem { text: t, .. }
            | NoteBlock::Quote(t) => Some(t),
            NoteBlock::CodeBlock { .. } | NoteBlock::Table { .. } | NoteBlock::Divider => None,
        }
    }

    pub fn is_text_block(&self) -> bool {
        self.text().is_some()
    }
}

pub fn parse_markdown_to_blocks(md: &str) -> Vec<NoteBlock> {
    let lines: Vec<&str> = md.lines().collect();
    let mut blocks = Vec::new();
    let mut i = 0usize;

    while i < lines.len() {
        let line = lines[i];
        let trimmed = line.trim();

        // Fenced code block
        if let Some(rest) = trimmed.strip_prefix("```") {
            let lang = rest.trim().to_string();
            i += 1;
            let mut code_lines = Vec::new();
            while i < lines.len() {
                if lines[i].trim().starts_with("```") {
                    i += 1;
                    break;
                }
                code_lines.push(lines[i]);
                i += 1;
            }
            blocks.push(NoteBlock::CodeBlock {
                lang,
                code: code_lines.join("\n"),
            });
            continue;
        }

        // GFM pipe table
        if is_table_line(trimmed) {
            let mut raw_rows: Vec<Vec<String>> = Vec::new();
            while i < lines.len() && is_table_line(lines[i].trim()) {
                let row_trimmed = lines[i].trim();
                if !is_table_separator_row(row_trimmed) {
                    raw_rows.push(parse_table_row(row_trimmed));
                }
                i += 1;
            }
            if !raw_rows.is_empty() {
                let col_count = raw_rows.iter().map(Vec::len).max().unwrap_or(1).max(1);
                for row in &mut raw_rows {
                    while row.len() < col_count {
                        row.push(String::new());
                    }
                }
                blocks.push(NoteBlock::Table { rows: raw_rows });
            }
            continue;
        }

        // Horizontal rule
        if is_divider_line(trimmed) {
            blocks.push(NoteBlock::Divider);
            i += 1;
            continue;
        }

        // Headings (# .. ###)
        if let Some((level, text)) = parse_heading_line(line) {
            blocks.push(NoteBlock::Heading { level, text });
            i += 1;
            continue;
        }

        // Task checklist (- [ ] / - [x] / * [ ] / * [x])
        if let Some((checked, text)) = parse_check_line(line) {
            blocks.push(NoteBlock::CheckItem { checked, text });
            i += 1;
            continue;
        }

        // Bullet list (- / *)
        if let Some(text) = line.strip_prefix("- ").or_else(|| line.strip_prefix("* ")) {
            blocks.push(NoteBlock::BulletItem(text.to_string()));
            i += 1;
            continue;
        }

        // Numbered list (1. / 2. / ...)
        if let Some(text) = parse_numbered_line(line) {
            blocks.push(NoteBlock::NumberedItem(text));
            i += 1;
            continue;
        }

        // Blockquote (> ...)
        if let Some(text) = line.strip_prefix("> ").or_else(|| {
            if trimmed == ">" {
                Some("")
            } else {
                None
            }
        }) {
            blocks.push(NoteBlock::Quote(text.to_string()));
            i += 1;
            continue;
        }

        blocks.push(NoteBlock::Paragraph(line.to_string()));
        i += 1;
    }

    if blocks.is_empty() {
        blocks.push(NoteBlock::Paragraph(String::new()));
    }
    blocks
}

pub fn serialize_blocks_to_markdown(blocks: &[NoteBlock]) -> String {
    let mut out_lines: Vec<String> = Vec::with_capacity(blocks.len());
    let mut num_counter: usize = 1;

    for block in blocks {
        if !matches!(block, NoteBlock::NumberedItem(_)) {
            num_counter = 1;
        }

        match block {
            NoteBlock::Paragraph(t) => out_lines.push(t.clone()),
            NoteBlock::Heading { level, text } => {
                let hashes = "#".repeat((*level).clamp(1, 3) as usize);
                out_lines.push(format!("{hashes} {text}"));
            }
            NoteBlock::BulletItem(t) => out_lines.push(format!("- {t}")),
            NoteBlock::NumberedItem(t) => {
                out_lines.push(format!("{num_counter}. {t}"));
                num_counter += 1;
            }
            NoteBlock::CheckItem { checked, text } => {
                let mark = if *checked { "x" } else { " " };
                out_lines.push(format!("- [{mark}] {text}"));
            }
            NoteBlock::Quote(t) => out_lines.push(format!("> {t}")),
            NoteBlock::CodeBlock { lang, code } => {
                out_lines.push(format!("```{lang}\n{code}\n```"));
            }
            NoteBlock::Table { rows } => {
                if rows.is_empty() {
                    continue;
                }
                let cols = rows.iter().map(Vec::len).max().unwrap_or(1).max(1);
                let format_row = |cells: &[String]| -> String {
                    let mut line = String::from("|");
                    for c in 0..cols {
                        let raw = cells.get(c).map(String::as_str).unwrap_or("");
                        let escaped = raw.replace('\n', " ").replace('|', "\\|");
                        line.push(' ');
                        line.push_str(&escaped);
                        line.push_str(" |");
                    }
                    line
                };
                out_lines.push(format_row(&rows[0]));
                let mut sep = String::from("|");
                for _ in 0..cols {
                    sep.push_str(" --- |");
                }
                out_lines.push(sep);
                for row in rows.iter().skip(1) {
                    out_lines.push(format_row(row));
                }
            }
            NoteBlock::Divider => out_lines.push("---".to_string()),
        }
    }

    out_lines.join("\n")
}

fn is_table_line(trimmed: &str) -> bool {
    trimmed.starts_with('|') && trimmed[1..].contains('|')
}

fn is_table_separator_row(trimmed: &str) -> bool {
    let inner = trimmed.trim_matches('|');
    if inner.trim().is_empty() {
        return false;
    }
    inner.split('|').all(|cell| {
        let c = cell.trim();
        !c.is_empty() && c.chars().all(|ch| ch == '-' || ch == ':')
    })
}

fn parse_table_row(trimmed: &str) -> Vec<String> {
    let mut s = trimmed;
    if let Some(stripped) = s.strip_prefix('|') {
        s = stripped;
    }
    if let Some(stripped) = s.strip_suffix('|') {
        if !stripped.ends_with('\\') {
            s = stripped;
        }
    }

    let mut cells = Vec::new();
    let mut cur = String::new();
    let mut chars = s.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch == '\\' {
            if let Some(&next) = chars.peek() {
                if next == '|' {
                    cur.push('|');
                    chars.next();
                    continue;
                }
            }
            cur.push(ch);
        } else if ch == '|' {
            cells.push(cur.trim().to_string());
            cur.clear();
        } else {
            cur.push(ch);
        }
    }
    cells.push(cur.trim().to_string());
    cells
}

fn is_divider_line(trimmed: &str) -> bool {
    let no_ws: String = trimmed.chars().filter(|c| !c.is_whitespace()).collect();
    if no_ws.len() < 3 {
        return false;
    }
    let first = no_ws.chars().next().unwrap_or(' ');
    matches!(first, '-' | '*' | '_') && no_ws.chars().all(|c| c == first)
}

fn parse_heading_line(line: &str) -> Option<(u8, String)> {
    let trimmed = line.trim_start();
    let hashes = trimmed.chars().take_while(|&c| c == '#').count();
    if (1..=6).contains(&hashes) {
        let rest = &trimmed[hashes..];
        if let Some(body) = rest.strip_prefix(' ') {
            return Some((hashes.min(3) as u8, body.to_string()));
        }
    }
    None
}

fn parse_check_line(line: &str) -> Option<(bool, String)> {
    for (prefix, checked) in [
        ("- [ ] ", false),
        ("- [x] ", true),
        ("- [X] ", true),
        ("* [ ] ", false),
        ("* [x] ", true),
        ("* [X] ", true),
    ] {
        if let Some(rest) = line.strip_prefix(prefix) {
            return Some((checked, rest.to_string()));
        }
    }
    for (exact, checked) in [
        ("- [ ]", false),
        ("- [x]", true),
        ("- [X]", true),
        ("* [ ]", false),
        ("* [x]", true),
        ("* [X]", true),
    ] {
        if line.trim_end() == exact {
            return Some((checked, String::new()));
        }
    }
    None
}

fn parse_numbered_line(line: &str) -> Option<String> {
    let digits = line.chars().take_while(|c| c.is_ascii_digit()).count();
    if digits == 0 {
        return None;
    }
    line[digits..].strip_prefix(". ").map(ToOwned::to_owned)
}

pub fn char_to_byte_idx(s: &str, char_idx: usize) -> usize {
    s.char_indices()
        .nth(char_idx)
        .map(|(b, _)| b)
        .unwrap_or(s.len())
}

/// Wraps a selected char range in `text` with `marker` (e.g. `**`, `*`, `~~`, `` ` ``)
/// or inserts `placeholder` at cursor if nothing is selected.
pub fn apply_inline_style(
    text: &mut String,
    cursor_range: Option<(usize, usize)>,
    marker: &str,
    placeholder: &str,
) -> (usize, usize) {
    let m_chars = marker.chars().count();
    if let Some((cs, ce)) = cursor_range {
        let (cs, ce) = (cs.min(ce), cs.max(ce));
        let char_len = text.chars().count();
        let (cs, ce) = (cs.min(char_len), ce.min(char_len));
        let bs = char_to_byte_idx(text, cs);
        let be = char_to_byte_idx(text, ce);
        if bs < be {
            // Toggle off if already wrapped right outside the selection.
            if bs >= marker.len()
                && be + marker.len() <= text.len()
                && &text[bs - marker.len()..bs] == marker
                && &text[be..be + marker.len()] == marker
            {
                text.replace_range(be..be + marker.len(), "");
                text.replace_range(bs - marker.len()..bs, "");
                return (cs - m_chars, ce - m_chars);
            }
            // Toggle off if selection itself includes the surrounding markers.
            let selected = &text[bs..be];
            if selected.len() >= marker.len() * 2
                && selected.starts_with(marker)
                && selected.ends_with(marker)
            {
                let inner = selected[marker.len()..selected.len() - marker.len()].to_string();
                text.replace_range(bs..be, &inner);
                return (cs, ce - 2 * m_chars);
            }
            let replacement = format!("{marker}{selected}{marker}");
            text.replace_range(bs..be, &replacement);
            let sel_chars = ce - cs;
            return (cs + m_chars, cs + m_chars + sel_chars);
        }
        if bs == be
            && bs >= marker.len()
            && be + marker.len() <= text.len()
            && &text[bs - marker.len()..bs] == marker
            && &text[be..be + marker.len()] == marker
        {
            text.replace_range(bs - marker.len()..be + marker.len(), "");
            return (cs - m_chars, cs - m_chars);
        }
        let insertion = format!("{marker}{placeholder}{marker}");
        text.insert_str(bs, &insertion);
        let p_chars = placeholder.chars().count();
        return (cs + m_chars, cs + m_chars + p_chars);
    }

    let start_c = text.chars().count() + m_chars;
    text.push_str(marker);
    text.push_str(placeholder);
    text.push_str(marker);
    (start_c, start_c + placeholder.chars().count())
}

/// Returns `true` when the cursor/selection in `text` sits inside a matching `marker` span.
pub fn cursor_inline_style_active(
    text: &str,
    cursor_range: Option<(usize, usize)>,
    marker: &str,
) -> bool {
    let Some((cs, ce)) = cursor_range else {
        return false;
    };
    let (cs, ce) = (cs.min(ce), cs.max(ce));
    let char_len = text.chars().count();
    let bs = char_to_byte_idx(text, cs.min(char_len));
    let be = char_to_byte_idx(text, ce.min(char_len));

    if bs >= marker.len()
        && be + marker.len() <= text.len()
        && &text[bs - marker.len()..bs] == marker
        && &text[be..be + marker.len()] == marker
    {
        return true;
    }

    if bs < be {
        let selected = &text[bs..be];
        if selected.len() >= marker.len() * 2
            && selected.starts_with(marker)
            && selected.ends_with(marker)
        {
            return true;
        }
    }

    // Check if cursor sits inside a non-empty span on the same line: ...<marker>...|...<marker>...
    let before = &text[..bs];
    let after = &text[be..];
    if let (Some(open_idx), Some(close_rel)) = (before.rfind(marker), after.find(marker)) {
        if !before[open_idx + marker.len()..].contains('\n') && !after[..close_rel].contains('\n')
        {
            // Avoid counting `**` as `*`
            if marker == "*" {
                let open_is_bold = before[..open_idx].ends_with('*')
                    || before[open_idx + 1..].starts_with('*');
                let close_is_bold = (close_rel > 0 && after[close_rel - 1..].starts_with("**"))
                    || after[close_rel + 1..].starts_with('*');
                return !open_is_bold && !close_is_bold;
            }
            return true;
        }
    }
    false
}

/// Custom `egui::TextEdit` layouter that styles inline Markdown (`**bold**`, `*italic*`,
/// `~~strike~~`, `` `code` ``) live inside the single-canvas editor while keeping 1:1
/// character positions with `text`.
#[allow(clippy::too_many_arguments)]
fn find_closing_single_star(s: &str) -> Option<usize> {
    let bytes = s.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'\n' {
            return None;
        }
        if bytes[i] == b'*' {
            if i + 1 < bytes.len() && bytes[i + 1] == b'*' {
                if i + 2 < bytes.len() && bytes[i + 2] == b'*' {
                    return Some(i);
                }
                i += 2;
                continue;
            }
            return Some(i);
        }
        i += 1;
    }
    None
}

fn make_inline_text_format(
    bold: bool,
    italic: bool,
    strike: bool,
    font_size: f32,
    base_color: Color32,
    p: &Palette,
) -> TextFormat {
    let font_id = if bold {
        font_semibold(font_size + 0.5)
    } else {
        FontId::proportional(font_size)
    };
    let color = if bold && !strike {
        p.text_strong
    } else if strike {
        p.text_muted
    } else {
        base_color
    };
    let strikethrough = if strike {
        Stroke::new(1.5_f32, color)
    } else {
        Stroke::NONE
    };
    TextFormat {
        font_id,
        color,
        italics: italic,
        strikethrough,
        ..Default::default()
    }
}

#[allow(clippy::too_many_arguments)]
fn append_inline_markdown(
    job: &mut LayoutJob,
    text: &str,
    bold: bool,
    italic: bool,
    strike: bool,
    font_size: f32,
    base_color: Color32,
    p: &Palette,
    marker_fmt: &TextFormat,
) {
    let mut i = 0usize;
    let mut plain_start = 0usize;

    while i < text.len() {
        let rest = &text[i..];

        // Bold + Italic `***...***`
        if let Some(after) = rest.strip_prefix("***") {
            if let Some(rel_end) = after.find("***") {
                if !after[..rel_end].contains('\n') {
                    if plain_start < i {
                        let fmt = make_inline_text_format(bold, italic, strike, font_size, base_color, p);
                        job.append(&text[plain_start..i], 0.0, fmt);
                    }
                    job.append("***", 0.0, marker_fmt.clone());
                    if rel_end > 0 {
                        append_inline_markdown(
                            job,
                            &after[..rel_end],
                            true,
                            true,
                            strike,
                            font_size,
                            base_color,
                            p,
                            marker_fmt,
                        );
                    }
                    job.append("***", 0.0, marker_fmt.clone());
                    i += 3 + rel_end + 3;
                    plain_start = i;
                    continue;
                }
            }
        }

        // Bold `**...**`
        if let Some(after) = rest.strip_prefix("**") {
            if let Some(rel_end) = after.find("**") {
                if !after[..rel_end].contains('\n') {
                    if plain_start < i {
                        let fmt = make_inline_text_format(bold, italic, strike, font_size, base_color, p);
                        job.append(&text[plain_start..i], 0.0, fmt);
                    }
                    job.append("**", 0.0, marker_fmt.clone());
                    if rel_end > 0 {
                        append_inline_markdown(
                            job,
                            &after[..rel_end],
                            true,
                            italic,
                            strike,
                            font_size,
                            base_color,
                            p,
                            marker_fmt,
                        );
                    }
                    job.append("**", 0.0, marker_fmt.clone());
                    i += 2 + rel_end + 2;
                    plain_start = i;
                    continue;
                }
            } else {
                // Standalone `**` from empty italic `*` + `*`: hide markers cleanly.
                if plain_start < i {
                    let fmt = make_inline_text_format(bold, italic, strike, font_size, base_color, p);
                    job.append(&text[plain_start..i], 0.0, fmt);
                }
                job.append("**", 0.0, marker_fmt.clone());
                i += 2;
                plain_start = i;
                continue;
            }
        }

        // Strikethrough `~~...~~`
        if let Some(after) = rest.strip_prefix("~~") {
            if let Some(rel_end) = after.find("~~") {
                if !after[..rel_end].contains('\n') {
                    if plain_start < i {
                        let fmt = make_inline_text_format(bold, italic, strike, font_size, base_color, p);
                        job.append(&text[plain_start..i], 0.0, fmt);
                    }
                    job.append("~~", 0.0, marker_fmt.clone());
                    if rel_end > 0 {
                        append_inline_markdown(
                            job,
                            &after[..rel_end],
                            bold,
                            italic,
                            true,
                            font_size,
                            base_color,
                            p,
                            marker_fmt,
                        );
                    }
                    job.append("~~", 0.0, marker_fmt.clone());
                    i += 2 + rel_end + 2;
                    plain_start = i;
                    continue;
                }
            }
        }

        // Italic `*...*`
        if rest.starts_with('*') && !rest.starts_with("**") {
            let after = &rest[1..];
            if let Some(rel_end) = find_closing_single_star(after) {
                if plain_start < i {
                    let fmt = make_inline_text_format(bold, italic, strike, font_size, base_color, p);
                    job.append(&text[plain_start..i], 0.0, fmt);
                }
                job.append("*", 0.0, marker_fmt.clone());
                if rel_end > 0 {
                    append_inline_markdown(
                        job,
                        &after[..rel_end],
                        bold,
                        true,
                        strike,
                        font_size,
                        base_color,
                        p,
                        marker_fmt,
                    );
                }
                job.append("*", 0.0, marker_fmt.clone());
                i += 1 + rel_end + 1;
                plain_start = i;
                continue;
            }
        }

        let ch_len = rest.chars().next().map(char::len_utf8).unwrap_or(1);
        i += ch_len;
    }

    if plain_start < text.len() {
        let fmt = make_inline_text_format(bold, italic, strike, font_size, base_color, p);
        job.append(&text[plain_start..], 0.0, fmt);
    }
}

pub fn build_inline_markdown_job(
    text: &str,
    wrap_width: f32,
    font_size: f32,
    base_color: Color32,
    base_semibold: bool,
    base_strike: bool,
    p: &Palette,
) -> LayoutJob {
    let mut job = LayoutJob::default();
    job.wrap.max_width = wrap_width.max(40.0);

    // Use alpha = 1 (non-zero!) so egui/TextEdit never treats the color as unset/TRANSPARENT
    // and falls back to the default visible text color.
    let marker_fmt = TextFormat {
        font_id: FontId::proportional(0.5),
        color: Color32::from_rgba_unmultiplied(p.card.r(), p.card.g(), p.card.b(), 1),
        ..Default::default()
    };

    append_inline_markdown(
        &mut job,
        text,
        base_semibold,
        false,
        base_strike,
        font_size,
        base_color,
        p,
        &marker_fmt,
    );

    job
}

#[allow(clippy::too_many_arguments)]
pub fn inline_markdown_layouter(
    ui: &Ui,
    text: &str,
    wrap_width: f32,
    font_size: f32,
    base_color: Color32,
    base_semibold: bool,
    base_strike: bool,
    p: &Palette,
) -> Arc<Galley> {
    let job = build_inline_markdown_job(
        text,
        wrap_width,
        font_size,
        base_color,
        base_semibold,
        base_strike,
        p,
    );
    ui.fonts(|f| f.layout_job(job))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn markdown_blocks_roundtrip_including_tables_and_vietnamese() {
        let md = [
            "# Kế hoạch ôn tập",
            "## Chương 1",
            "- [ ] Làm bài tập",
            "- [x] Đọc giáo trình",
            "- Ghi chú nhanh",
            "1. Bước một",
            "2. Bước hai",
            "> Công thức quan trọng",
            "```rust",
            "let x = 1;",
            "```",
            "| Môn học | Tiến độ |",
            "| --- | --- |",
            "| Giải tích | Đã xong |",
            "| Đại số | Đang học |",
            "---",
            "Đoạn **chữ đậm** bình thường",
        ]
        .join("\n");

        let blocks = parse_markdown_to_blocks(&md);
        assert_eq!(blocks.len(), 12);
        assert_eq!(
            blocks[0],
            NoteBlock::Heading {
                level: 1,
                text: "Kế hoạch ôn tập".to_string()
            }
        );
        assert_eq!(
            blocks[2],
            NoteBlock::CheckItem {
                checked: false,
                text: "Làm bài tập".to_string()
            }
        );
        assert_eq!(
            blocks[3],
            NoteBlock::CheckItem {
                checked: true,
                text: "Đọc giáo trình".to_string()
            }
        );
        assert_eq!(
            blocks[9],
            NoteBlock::Table {
                rows: vec![
                    vec!["Môn học".to_string(), "Tiến độ".to_string()],
                    vec!["Giải tích".to_string(), "Đã xong".to_string()],
                    vec!["Đại số".to_string(), "Đang học".to_string()],
                ]
            }
        );

        let serialized = serialize_blocks_to_markdown(&blocks);
        assert_eq!(serialized, md);
        assert_eq!(parse_markdown_to_blocks(&serialized), blocks);
    }

    #[test]
    fn inline_style_wraps_selected_vietnamese_range() {
        let mut text = "Học toán rời rạc".to_string();
        let new_sel = apply_inline_style(&mut text, Some((4, 8)), "**", "chữ đậm");
        assert_eq!(text, "Học **toán** rời rạc");
        assert_eq!(new_sel, (6, 10));
    }

    #[test]
    fn inline_markdown_job_renders_bold_italic_strike_and_hides_markers() {
        let p = Palette::midnight_cafe();
        let job = build_inline_markdown_job(
            "**đậm** *nghiêng* ~~gạch~~ *~~nghiêng gạch~~*",
            600.0,
            15.0,
            p.text,
            false,
            false,
            &p,
        );

        let slice_for = |needle: &str| {
            job.sections
                .iter()
                .find(|s| &job.text[s.byte_range.clone()] == needle)
                .unwrap_or_else(|| panic!("missing section for {needle:?}"))
        };

        assert_eq!(
            slice_for("đậm").format.font_id.family,
            egui::FontFamily::Name(corgi_ui::SEMIBOLD_FAMILY_NAME.into())
        );
        assert!(slice_for("nghiêng").format.italics);
        assert_ne!(slice_for("gạch").format.strikethrough, Stroke::NONE);

        let nested = slice_for("nghiêng gạch");
        assert!(nested.format.italics);
        assert_ne!(nested.format.strikethrough, Stroke::NONE);

        for sec in &job.sections {
            let txt = &job.text[sec.byte_range.clone()];
            if matches!(txt, "*" | "**" | "***" | "~~") {
                assert!(sec.format.color.a() <= 1, "marker {txt:?} should be hidden");
                assert_ne!(sec.format.color, Color32::TRANSPARENT);
            }
        }
    }
}
