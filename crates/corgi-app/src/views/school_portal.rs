//! School Portal Link Saver: save university portal links (timetable, grades, LMS)
//! and open them directly in the default browser with 1 click.

use corgi_core::SchoolLink;
use corgi_ui::{
    icons, ActionButton, ButtonSize, Card, CraftCardTone, Palette, UiExt, UiMetrics,
};
use egui::{Frame, Margin, RichText, Rounding, ScrollArea, Stroke, TextEdit, Ui};

use crate::state::AppState;
use crate::stickers::{show_sticker, StickerKind};
use crate::views::study_state::open_path_in_os;

pub fn show(ui: &mut Ui, state: &mut AppState) {
    let p = Palette::of(ui.ctx());
    let m = UiMetrics::of(ui.ctx());

    ScrollArea::vertical()
        .id_salt("school_portal_scroll")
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

                    ui.horizontal(|ui| {
                        show_sticker(ui, StickerKind::Avatar, 40.0);
                        ui.add_space(6.0);
                        ui.vertical(|ui| {
                            ui.section_title("Trang trường");
                            ui.muted_label("Lưu sẵn link cổng sinh viên, lịch học, bảng điểm và link ôn thi để mở nhanh.");
                        });
                    });

                    ui.space_md();

                    // Add / Edit Link Card with Craft Sky pastel frame
                    let is_editing = state.study.school.editing_id.is_some();
                    let (sky_border, sky_tint) = p.craft_card_colors(CraftCardTone::Sky);
                    Card::new()
                        .craft_frame(sky_border, Some(sky_tint))
                        .heading(if is_editing { "Sửa liên kết" } else { "Thêm liên kết mới" })
                        .heading_divider(true)
                        .show(ui, |ui| {
                            // Quick-fill preset chips when adding
                            if !is_editing {
                                ui.horizontal_wrapped(|ui| {
                                    ui.muted_label("Gợi ý tên:");
                                    for preset in [
                                        "Cổng sinh viên",
                                        "Thời khóa biểu",
                                        "Xem điểm",
                                        "Hệ thống học trực tuyến",
                                        "Link ôn thi",
                                    ] {
                                        if ui
                                            .add(ActionButton::ghost(preset).size(ButtonSize::Small))
                                            .clicked()
                                        {
                                            state.study.school.draft_title = preset.to_string();
                                        }
                                    }
                                });
                                ui.space_xs();
                            }

                    let card_w = ui.available_width();
                    let title_w = 220.0_f32.min(card_w);
                    let url_w = if card_w >= 520.0 {
                        (card_w - title_w - 24.0).max(200.0)
                    } else {
                        card_w.max(180.0)
                    };
                    ui.horizontal_wrapped(|ui| {
                        ui.vertical(|ui| {
                            ui.muted_label("Tên trang");
                            ui.add(
                                TextEdit::singleline(&mut state.study.school.draft_title)
                                    .hint_text("VD: Cổng sinh viên...")
                                    .desired_width(title_w),
                            );
                        });

                        ui.vertical(|ui| {
                            ui.muted_label("Đường dẫn (URL)");
                            let url_resp = ui.add(
                                TextEdit::singleline(&mut state.study.school.draft_url)
                                    .hint_text("https://...")
                                    .desired_width(url_w),
                            );
                            if url_resp.changed() {
                                state.study.school.url_error = None;
                            }
                            if let Some(ref err) = state.study.school.url_error {
                                ui.add_space(2.0);
                                ui.label(RichText::new(err).size(m.font_xs).color(p.danger));
                            }
                        });
                    });

                    ui.space_sm();
                    ui.horizontal(|ui| {
                        let save_label = if is_editing { "Cập nhật" } else { "Lưu liên kết" };
                        if ui
                            .add(
                                ActionButton::primary(save_label)
                                    .icon(if is_editing { icons::SAVE } else { icons::PLUS })
                                    .size(ButtonSize::Medium),
                            )
                            .clicked()
                        {
                            save_draft_link(state);
                        }

                        if is_editing
                            && ui
                                .add(ActionButton::secondary("Hủy").size(ButtonSize::Medium))
                                .clicked()
                        {
                            state.study.school.editing_id = None;
                            state.study.school.draft_title.clear();
                            state.study.school.draft_url.clear();
                            state.study.school.url_error = None;
                        }
                    });
                });

            ui.space_md();

            // Saved links list
            Card::new()
                .heading(format!("Đã lưu ({})", state.workspace.settings.school_links.len()))
                .show(ui, |ui| {
                    if state.workspace.settings.school_links.is_empty() {
                        ui.muted_label("Chưa có link nào. Dán URL trang của trường ở trên để mở nhanh khi cần.");
                    } else {
                        let mut open_url: Option<String> = None;
                        let mut edit_item: Option<SchoolLink> = None;
                        let mut delete_id: Option<String> = None;

                        for link in &state.workspace.settings.school_links {
                            Frame::none()
                                .fill(p.surface)
                                .stroke(Stroke::new(1.0_f32, p.border))
                                .rounding(Rounding::same(m.radius_sm))
                                .inner_margin(Margin::symmetric(14.0, 10.0))
                                .show(ui, |ui| {
                                    ui.set_min_width(ui.available_width());
                                    let row_w = ui.available_width();
                                    let actions_w = 290.0 * m.font_scale.max(1.0);
                                    let left_w = (row_w - actions_w - 12.0).max(120.0);
                                    ui.horizontal(|ui| {
                                        ui.vertical(|ui| {
                                            ui.set_width(left_w);
                                            ui.set_max_width(left_w);
                                            ui.add(
                                                egui::Label::new(
                                                    RichText::new(&link.title)
                                                        .size(m.font_md)
                                                        .color(p.text_strong)
                                                        .strong(),
                                                )
                                                .truncate(),
                                            );
                                            ui.add(
                                                egui::Label::new(
                                                    RichText::new(&link.url)
                                                        .size(m.font_xs)
                                                        .color(p.text_muted),
                                                )
                                                .truncate(),
                                            );
                                        });

                                        ui.with_layout(
                                            egui::Layout::right_to_left(egui::Align::Center),
                                            |ui| {
                                                ui.spacing_mut().item_spacing.x = 6.0;
                                                if ui
                                                    .add(
                                                        ActionButton::danger("")
                                                            .icon(icons::TRASH)
                                                            .size(ButtonSize::Small),
                                                    )
                                                    .on_hover_text("Xóa link")
                                                    .clicked()
                                                {
                                                    delete_id = Some(link.id.clone());
                                                }
                                                if ui
                                                    .add(
                                                        ActionButton::ghost("")
                                                            .icon(icons::EDIT)
                                                            .size(ButtonSize::Small),
                                                    )
                                                    .on_hover_text("Sửa")
                                                    .clicked()
                                                {
                                                    edit_item = Some(link.clone());
                                                }
                                                if ui
                                                    .add(
                                                        ActionButton::primary("Mở trong trình duyệt")
                                                            .icon(icons::EXTERNAL_LINK)
                                                            .size(ButtonSize::Small),
                                                    )
                                                    .clicked()
                                                {
                                                    open_url = Some(link.url.clone());
                                                }
                                            },
                                        );
                                    });
                                });
                            ui.add_space(6.0);
                        }

                        if let Some(url) = open_url {
                            match validate_and_normalize_url(&url) {
                                Ok(target) => {
                                    if let Err(err) = open_path_in_os(std::path::Path::new(&target))
                                    {
                                        state
                                            .toasts
                                            .error("Không mở được trình duyệt", Some(err.to_string()));
                                    }
                                }
                                Err(msg) => {
                                    state.toasts.error("Liên kết không hợp lệ", Some(msg));
                                }
                            }
                        }
                        if let Some(item) = edit_item {
                            state.study.school.editing_id = Some(item.id);
                            state.study.school.draft_title = item.title;
                            state.study.school.draft_url = item.url;
                            state.study.school.url_error = None;
                        }
                        if let Some(id) = delete_id {
                            state
                                .workspace
                                .settings
                                .school_links
                                .retain(|l| l.id != id);
                            state.workspace.revisions.settings =
                                state.workspace.revisions.settings.wrapping_add(1);
                            let _ = state.workspace.save_settings();
                            state.toasts.info("Đã xóa liên kết");
                        }
                    }
                });
                });
            });
        });
}

/// Validates and normalizes an HTTP/HTTPS URL (`QA05`).
///
/// Accepts URLs with or without scheme (defaulting to `https://`), rejects non-HTTP(S)
/// schemes, whitespace/control chars, empty hosts, and invalid domain/IP strings.
pub fn validate_and_normalize_url(raw: &str) -> Result<String, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err("Vui lòng nhập đường dẫn trang web (ví dụ: portal.edu.vn).".to_string());
    }
    if trimmed.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return Err(
            "Liên kết không hợp lệ. Không được chứa khoảng trắng hoặc ký tự điều khiển."
                .to_string(),
        );
    }

    let normalized = if let Some(idx) = trimmed.find("://") {
        let scheme = &trimmed[..idx];
        if !scheme.eq_ignore_ascii_case("http") && !scheme.eq_ignore_ascii_case("https") {
            return Err("Chỉ hỗ trợ liên kết bắt đầu bằng http:// hoặc https://.".to_string());
        }
        format!("{}://{}", scheme.to_ascii_lowercase(), &trimmed[idx + 3..])
    } else if trimmed.contains(':')
        && !trimmed.starts_with('[')
        && trimmed
            .split_once(':')
            .is_some_and(|(lhs, rhs)| !lhs.contains('.') && !rhs.chars().all(|c| c.is_ascii_digit()))
    {
        return Err("Liên kết không hợp lệ. Hãy nhập địa chỉ web dạng https://...".to_string());
    } else {
        format!("https://{trimmed}")
    };

    let after_scheme = normalized
        .split_once("://")
        .map(|(_, rest)| rest)
        .unwrap_or("");
    let authority = after_scheme
        .split(['/', '?', '#'])
        .next()
        .unwrap_or("");
    let host_port = authority
        .rsplit_once('@')
        .map(|(_, hp)| hp)
        .unwrap_or(authority);

    if host_port.is_empty() {
        return Err("Liên kết thiếu tên máy chủ (ví dụ: https://example.com).".to_string());
    }

    let host = if host_port.starts_with('[') {
        let Some(end) = host_port.find(']') else {
            return Err("Địa chỉ IPv6 trong liên kết không hợp lệ.".to_string());
        };
        let ip_inner = &host_port[1..end];
        let rest = &host_port[end + 1..];
        if !rest.is_empty() {
            let Some(port_str) = rest.strip_prefix(':') else {
                return Err("Cổng mạng trong liên kết không hợp lệ.".to_string());
            };
            validate_port(port_str)?;
        }
        if ip_inner.parse::<std::net::IpAddr>().is_err() {
            return Err("Địa chỉ IPv6 trong liên kết không hợp lệ.".to_string());
        }
        return Ok(normalized);
    } else if let Some((h, port_str)) = host_port.rsplit_once(':') {
        validate_port(port_str)?;
        h
    } else {
        host_port
    };

    if host.is_empty() {
        return Err("Liên kết thiếu tên miền hợp lệ.".to_string());
    }

    if host.eq_ignore_ascii_case("localhost") || host.parse::<std::net::IpAddr>().is_ok() {
        return Ok(normalized);
    }

    if !is_valid_domain(host) {
        return Err("Liên kết không hợp lệ. Hãy nhập tên miền đầy đủ (ví dụ: https://example.com).".to_string());
    }

    Ok(normalized)
}

fn validate_port(port_str: &str) -> Result<(), String> {
    if port_str.is_empty()
        || !port_str.chars().all(|c| c.is_ascii_digit())
        || port_str.parse::<u16>().map(|p| p == 0).unwrap_or(true)
    {
        return Err("Số cổng trong liên kết không hợp lệ.".to_string());
    }
    Ok(())
}

fn is_valid_domain(host: &str) -> bool {
    let labels: Vec<&str> = host.split('.').collect();
    if labels.len() < 2 {
        return false;
    }
    for label in &labels {
        if label.is_empty()
            || label.len() > 63
            || label.starts_with('-')
            || label.ends_with('-')
            || !label.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
        {
            return false;
        }
    }
    let tld = labels.last().copied().unwrap_or("");
    tld.len() >= 2 && tld.chars().any(|c| c.is_ascii_alphabetic())
}

fn save_draft_link(state: &mut AppState) {
    let title = state.study.school.draft_title.trim().to_string();
    let raw_url = state.study.school.draft_url.trim().to_string();

    let final_url = match validate_and_normalize_url(&raw_url) {
        Ok(url) => {
            state.study.school.url_error = None;
            url
        }
        Err(msg) => {
            state.study.school.url_error = Some(msg);
            return;
        }
    };

    let final_title = if title.is_empty() {
        final_url.clone()
    } else {
        title
    };

    let prev_links = state.workspace.settings.school_links.clone();
    let editing_id = state.study.school.editing_id.clone();

    if let Some(ref edit_id) = editing_id {
        if let Some(existing) = state
            .workspace
            .settings
            .school_links
            .iter_mut()
            .find(|l| &l.id == edit_id)
        {
            existing.title = final_title;
            existing.url = final_url;
        }
    } else {
        state
            .workspace
            .settings
            .school_links
            .push(SchoolLink::new(final_title, final_url));
    }

    match state.workspace.save_settings() {
        Ok(()) => {
            state.workspace.revisions.settings =
                state.workspace.revisions.settings.wrapping_add(1);
            state.study.school.editing_id = None;
            state.study.school.draft_title.clear();
            state.study.school.draft_url.clear();
            state.study.school.url_error = None;
            state.toasts.success(if editing_id.is_some() {
                "Đã cập nhật liên kết"
            } else {
                "Đã lưu liên kết"
            });
        }
        Err(err) => {
            state.workspace.settings.school_links = prev_links;
            state
                .toasts
                .error("Không lưu được cài đặt", Some(err.to_string()));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::validate_and_normalize_url;

    #[test]
    fn qa05_validates_http_https_urls_and_rejects_invalid_strings() {
        assert!(validate_and_normalize_url("").is_err());
        assert!(validate_and_normalize_url("khong phai url").is_err());
        assert!(validate_and_normalize_url("notadomain").is_err());
        assert!(validate_and_normalize_url("ftp://example.com").is_err());
        assert!(validate_and_normalize_url("javascript:alert(1)").is_err());
        assert!(validate_and_normalize_url("https://bad host.com").is_err());

        assert_eq!(
            validate_and_normalize_url("example.com"),
            Ok("https://example.com".to_string())
        );
        assert_eq!(
            validate_and_normalize_url("https://portal.edu.vn/login?next=1"),
            Ok("https://portal.edu.vn/login?next=1".to_string())
        );
        assert_eq!(
            validate_and_normalize_url("http://localhost:8080"),
            Ok("http://localhost:8080".to_string())
        );
    }
}
