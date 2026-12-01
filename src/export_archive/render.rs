use std::{collections::BTreeMap, fs, path::PathBuf};

use serde_json::{Map, Value, json};

use crate::{
    autosave::SavedMediaRecord,
    errors::SecretChatError,
    export::{escape_html_text, html_text::month_name, safe_http_href},
    media::{SecretMediaKind, parameter},
};

use super::{Attachment, ExportOptions, ExportedMessage};

fn archive_year(year: i16) -> String {
    if year < 0 {
        format!("-{:04}", year.unsigned_abs())
    } else {
        format!("{year:04}")
    }
}

fn archive_timestamp(date: &jiff::ZonedDateTime) -> String {
    let (year, month, day) = (date.year(), date.month(), date.day());
    let (hour, minute, second) = (date.hour(), date.minute(), date.second());
    let year = archive_year(year);
    format!("{year}-{month:02}-{day:02}T{hour:02}:{minute:02}:{second:02}")
}

pub(super) fn json_message(entry: &ExportedMessage<'_>) -> Value {
    let msg = entry.message;
    let mut data = Map::new();
    data.insert("id".into(), json!(msg.id));
    data.insert("type".into(), json!("message"));
    data.insert("date".into(), json!(archive_timestamp(&entry.date)));
    data.insert("date_unixtime".into(), json!(msg.date_unix.to_string()));
    data.insert("from".into(), json!(msg.sender_name));
    data.insert("from_id".into(), json!(format!("user{}", msg.sender_id)));
    if let Some(reply) = msg.reply_to_msg_id {
        data.insert("reply_to_message_id".into(), json!(reply));
    }
    if let Some(seconds) = msg.ttl_seconds {
        data.insert("self_destruct_period_seconds".into(), json!(seconds));
    }
    if let Some(media) = &msg.media {
        use SecretMediaKind::*;
        let (key, media_type) = match media.kind {
            Photo => ("photo", None),
            Document => ("file", None),
            Video => ("file", Some("video_file")),
            Audio => ("file", Some("audio_file")),
            VoiceNote => ("file", Some("voice_message")),
            VideoNote => ("file", Some("video_message")),
            Sticker => ("file", Some("sticker")),
            Gif => ("file", Some("animation")),
        };
        let path: &str = match &entry.attachment {
            Attachment::Copied { path, .. } => path,
            Attachment::Skipped(reason) => reason,
            Attachment::None => "(File unavailable, please try again later)",
        };
        data.insert(key.into(), json!(path));
        if media.kind == Photo {
            data.insert("photo_file_size".into(), json!(media.size_bytes));
        } else {
            data.insert("file_name".into(), json!(media.file_name));
            data.insert("file_size".into(), json!(media.size_bytes));
            data.insert("mime_type".into(), json!(media.mime_type));
        }
        if let Some(kind) = media_type {
            data.insert("media_type".into(), json!(kind));
        }
        for (name, value) in [
            ("width", media.width),
            ("height", media.height),
            ("duration_seconds", media.duration_secs),
        ] {
            if let Some(value) = value {
                data.insert(name.into(), json!(value));
            }
        }
    }
    data.insert("text".into(), json!(msg.text));
    let entities = if msg.text.is_empty() {
        json!([])
    } else {
        json!([{"type": "plain", "text": msg.text}])
    };
    data.insert("text_entities".into(), entities);
    Value::Object(data)
}

fn page_name(index: usize) -> String {
    if index == 0 {
        "messages.html".into()
    } else {
        format!("messages{}.html", index + 1)
    }
}

pub(super) fn write_pages(
    options: &ExportOptions,
    entries: &[ExportedMessage<'_>],
) -> Result<Vec<PathBuf>, SecretChatError> {
    let page_size = options.messages_per_page;
    let count = entries.len().div_ceil(page_size).max(1);
    let links: BTreeMap<_, _> = entries
        .iter()
        .enumerate()
        .map(|(index, entry)| (entry.message.id, index / page_size))
        .collect();
    let title = escape_html_text(&options.chat_title)?;
    let mut paths = Vec::with_capacity(count);
    for page in 0..count {
        let mut html = format!(
            "<!doctype html>\n<html lang=\"en\"><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width, initial-scale=1\"><title>{title}</title><link rel=\"stylesheet\" href=\"css/style.css\"><script src=\"js/script.js\" defer></script></head><body><div class=\"page_wrap\"><header class=\"page_header\"><div class=\"content\"><h1 class=\"text\" dir=\"auto\">{title}</h1></div></header><main class=\"page_body chat_page\"><div class=\"history\">\n"
        );
        let start = page * page_size;
        let end = start.saturating_add(page_size).min(entries.len());
        let mut date = None;
        for entry in &entries[start..end] {
            if date != Some(entry.date.date()) {
                date = Some(entry.date.date());
                html.push_str(&format!(
                    "<div class=\"message service\"><h2 class=\"body details\">{} {} {}</h2></div>\n",
                    entry.date.day(),
                    month_name(entry.date.month()),
                    archive_year(entry.date.year()),
                ));
            }
            write_message(&mut html, entry, page, &links)?;
        }
        if entries.is_empty() {
            html.push_str("<p>No saved messages in the selected range.</p>\n");
        }
        if count > 1 {
            html.push_str("<nav class=\"pagination\" aria-label=\"Archive pages\">");
            if page > 0 {
                html.push_str(&format!(
                    "<a rel=\"prev\" href=\"{}\">Previous messages</a>",
                    page_name(page - 1)
                ));
            }
            if page + 1 < count {
                html.push_str(&format!(
                    "<a rel=\"next\" href=\"{}\">Next messages</a>",
                    page_name(page + 1)
                ));
            }
            html.push_str("</nav>\n");
        }
        html.push_str("</div></main></div></body></html>\n");
        let path = options.output_dir.join(page_name(page));
        fs::write(&path, html).map_err(|_| parameter("could not write archive HTML page"))?;
        paths.push(path);
    }
    Ok(paths)
}

fn write_message(
    html: &mut String,
    entry: &ExportedMessage<'_>,
    page: usize,
    links: &BTreeMap<i64, usize>,
) -> Result<(), SecretChatError> {
    let msg = entry.message;
    let sender = escape_html_text(&msg.sender_name)?;
    html.push_str(&format!("<article class=\"message default clearfix\" id=\"message{}\"><div class=\"body\"><time class=\"pull_right date details\" datetime=\"{}+00:00\">{:02}:{:02} UTC</time><div class=\"from_name\" dir=\"auto\">{sender}</div>", msg.id, archive_timestamp(&entry.date), entry.date.hour(), entry.date.minute()));
    if let Some(reply) = msg.reply_to_msg_id {
        if let Some(&target) = links.get(&reply) {
            let prefix = if target == page {
                String::new()
            } else {
                page_name(target)
            };
            html.push_str(&format!("<div class=\"reply_to details\"><a href=\"{prefix}#message{reply}\">In reply to message</a></div>"));
        } else {
            html.push_str(
                "<div class=\"reply_to details\">Reply to a message outside this archive</div>",
            );
        }
    }
    if let Some(media) = &msg.media {
        write_attachment(html, media, &entry.attachment)?;
    }
    if !msg.text.is_empty() {
        html.push_str("<div class=\"text\" dir=\"auto\">");
        write_text(html, &msg.text)?;
        html.push_str("</div>");
    }
    html.push_str("</div></article>\n");
    Ok(())
}

fn write_text(html: &mut String, text: &str) -> Result<(), SecretChatError> {
    for part in text.split_inclusive(char::is_whitespace) {
        let token = part.trim_end();
        let tail = &part[token.len()..];
        let visible = escape_html_text(token)?;
        if (token.starts_with("https://") || token.starts_with("http://"))
            && let Ok(Some(href)) = safe_http_href(token)
        {
            html.push_str(&format!(
                "<a href=\"{}\" rel=\"noopener noreferrer\">{visible}</a>",
                escape_html_text(&href)?
            ));
        } else {
            html.push_str(&visible);
        }
        html.push_str(&escape_html_text(tail)?.replace('\n', "<br>\n"));
    }
    Ok(())
}

fn write_attachment(
    html: &mut String,
    media: &SavedMediaRecord,
    attachment: &Attachment,
) -> Result<(), SecretChatError> {
    let name = escape_html_text(&media.file_name)?;
    match attachment {
        Attachment::Copied { path, thumb } => {
            let url = relative_url(path);
            let extension = path
                .rsplit('.')
                .next()
                .unwrap_or_default()
                .to_ascii_lowercase();
            html.push_str("<div class=\"media_wrap clearfix\">");
            if matches!(
                media.kind,
                SecretMediaKind::Photo | SecretMediaKind::Sticker | SecretMediaKind::Gif
            ) && matches!(
                extension.as_str(),
                "jpg" | "jpeg" | "png" | "webp" | "gif" | "avif"
            ) {
                let source = thumb
                    .as_ref()
                    .map_or_else(|| url.clone(), |path| relative_url(path));
                html.push_str(&format!("<a href=\"{url}\" download><img src=\"{source}\" alt=\"{name}\" loading=\"lazy\"></a> "));
            } else if matches!(
                media.kind,
                SecretMediaKind::Video | SecretMediaKind::VideoNote | SecretMediaKind::Gif
            ) && matches!(extension.as_str(), "mp4" | "webm")
            {
                html.push_str(&format!(
                    "<video controls preload=\"none\" src=\"{url}\" aria-label=\"{name}\"></video> "
                ));
            } else if matches!(
                media.kind,
                SecretMediaKind::VoiceNote | SecretMediaKind::Audio
            ) && matches!(
                extension.as_str(),
                "ogg" | "opus" | "mp3" | "m4a" | "wav" | "flac"
            ) {
                html.push_str(&format!(
                    "<audio controls preload=\"none\" src=\"{url}\" aria-label=\"{name}\"></audio> "
                ));
            }
            html.push_str(&format!(
                "<a href=\"{url}\" download dir=\"auto\">{name}</a></div>"
            ));
        }
        Attachment::Skipped(reason) => {
            html.push_str(&format!(
                "<div class=\"media_wrap details\"><span dir=\"auto\">{name}</span> {reason}</div>"
            ));
        }
        Attachment::None => {}
    }
    Ok(())
}

fn relative_url(path: &str) -> String {
    const HEX: &[u8; 16] = b"0123456789ABCDEF";
    let mut output = String::new();
    for byte in path.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'/' | b'-' | b'_' | b'.' | b'~') {
            output.push(char::from(byte));
        } else {
            output.push('%');
            output.push(char::from(HEX[(byte / 16) as usize]));
            output.push(char::from(HEX[(byte % 16) as usize]));
        }
    }
    output
}
