//! Export saved history as a plaintext Telegram Desktop-style archive.

mod media;
mod render;
mod staging;

use std::{
    collections::BTreeSet,
    fs,
    path::{Path, PathBuf},
};

use jiff::{Timestamp, ZonedDateTime, tz::TimeZone};
use serde_json::json;

pub use crate::export::DecodedImageBudget;

use crate::{autosave::SavedSecretMessage, errors::SecretChatError, media::parameter};

use media::{copy_media, verify_media_relative};
use render::{json_message, write_pages};
use staging::{prepare_output, verify_output_path, write_assets};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ExportFormat {
    Html,
    Json,
    HtmlAndJson,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ExportMediaFilter {
    pub photos: bool,
    pub videos: bool,
    pub voice_messages: bool,
    pub video_messages: bool,
    pub stickers: bool,
    pub gifs: bool,
    pub files: bool,
    pub size_limit_bytes: u64,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ExportOptions {
    pub chat_id: i32,
    pub chat_title: String,
    pub peer_id: i64,
    pub format: ExportFormat,
    pub output_dir: PathBuf,
    pub assets_dir: Option<PathBuf>,
    pub media_root: Option<PathBuf>,
    pub media_filter: ExportMediaFilter,
    pub date_from_unix: Option<i64>,
    pub date_to_unix: Option<i64>,
    pub messages_per_page: usize,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ExportReport {
    pub output_dir: PathBuf,
    pub html_pages: Vec<PathBuf>,
    pub json_path: Option<PathBuf>,
    pub copied_media: usize,
    pub skipped_media: usize,
    pub exported_messages: usize,
}

struct ExportedMessage<'a> {
    message: &'a SavedSecretMessage,
    date: ZonedDateTime,
    attachment: Attachment,
}

#[derive(Default)]
enum Attachment {
    #[default]
    None,
    Skipped(&'static str),
    Copied {
        path: String,
        thumb: Option<String>,
    },
}

/// Writes plaintext to a new or empty output directory. Build failures discard
/// a private staging directory before any completed archive is published. Keep
/// the destination's parent private and supply only trusted assets. Publication
/// is not a crash-durability guarantee; newly created parent directories can remain.
pub fn export_saved_chat(
    messages: &[SavedSecretMessage],
    options: &ExportOptions,
) -> Result<ExportReport, SecretChatError> {
    export_saved_chat_with(messages, options, |_| Ok(()))
}

/// Export an archive with an opt-in JPEG thumbnail budget.
/// An image outside the budget is copied as usual but gets no thumbnail.
pub fn export_saved_chat_with_image_budget(
    messages: &[SavedSecretMessage],
    options: &ExportOptions,
    budget: DecodedImageBudget,
) -> Result<ExportReport, SecretChatError> {
    export_saved_chat_inner(messages, options, |_| Ok(()), Some(budget))
}

pub(crate) fn export_saved_chat_with(
    messages: &[SavedSecretMessage],
    options: &ExportOptions,
    write_extra: impl FnOnce(&Path) -> Result<(), SecretChatError>,
) -> Result<ExportReport, SecretChatError> {
    export_saved_chat_inner(messages, options, write_extra, None)
}

fn export_saved_chat_inner(
    messages: &[SavedSecretMessage],
    options: &ExportOptions,
    write_extra: impl FnOnce(&Path) -> Result<(), SecretChatError>,
    budget: Option<DecodedImageBudget>,
) -> Result<ExportReport, SecretChatError> {
    let html = options.format != ExportFormat::Json;
    if html && options.messages_per_page == 0 {
        return Err(parameter("messages per page must be greater than zero"));
    }
    if options
        .date_from_unix
        .zip(options.date_to_unix)
        .is_some_and(|(from, to)| from > to)
    {
        return Err(parameter("invalid archive date range"));
    }
    verify_output_path(&options.output_dir)?;
    let mut selected: Vec<_> = messages
        .iter()
        .filter(|msg| {
            msg.chat_id == options.chat_id
                && options
                    .date_from_unix
                    .is_none_or(|start| msg.date_unix >= start)
                && options.date_to_unix.is_none_or(|end| msg.date_unix <= end)
        })
        .collect();
    selected.sort_unstable_by_key(|msg| (msg.date_unix, msg.id));
    let mut ids = BTreeSet::new();
    let mut entries = Vec::with_capacity(selected.len());
    for message in selected {
        if !ids.insert(message.id) {
            return Err(parameter("archive contains duplicate message IDs"));
        }
        if let Some(relative) = message
            .media
            .as_ref()
            .and_then(|m| m.local_rel_path.as_deref())
        {
            verify_media_relative(relative)?;
        }
        let date = Timestamp::from_second(message.date_unix)
            .map_err(|_| parameter("archive message date is out of range"))?
            .to_zoned_datetime(TimeZone::UTC);
        entries.push(ExportedMessage {
            message,
            date,
            attachment: Attachment::None,
        });
    }
    let stage = prepare_output(&options.output_dir)?;
    let mut staged_options = options.clone();
    staged_options.output_dir = stage.path.clone();
    let mut report = ExportReport {
        output_dir: options.output_dir.clone(),
        html_pages: Vec::new(),
        json_path: None,
        copied_media: 0,
        skipped_media: 0,
        exported_messages: entries.len(),
    };
    if html {
        write_assets(&staged_options)?;
    }
    for entry in &mut entries {
        if let Some(media) = &entry.message.media {
            entry.attachment = copy_media(media, &staged_options, entry.message.id, html, budget)?;
            match entry.attachment {
                Attachment::Copied { .. } => report.copied_media += 1,
                Attachment::Skipped(_) => report.skipped_media += 1,
                Attachment::None => {}
            }
        }
    }
    if html {
        report.html_pages = write_pages(&staged_options, &entries)?
            .into_iter()
            .map(|path| {
                path.strip_prefix(&stage.path)
                    .map(|relative| options.output_dir.join(relative))
                    .map_err(|_| parameter("invalid archive page destination"))
            })
            .collect::<Result<_, _>>()?;
    }
    if options.format != ExportFormat::Html {
        let path = stage.path.join("result.json");
        let value = json!({
            "name": options.chat_title,
            "type": "personal_chat",
            "id": options.peer_id,
            "messages": entries.iter().map(json_message).collect::<Vec<_>>(),
        });
        let text = serde_json::to_string_pretty(&value)
            .map_err(|_| parameter("could not serialize archive JSON"))?;
        fs::write(&path, text).map_err(|_| parameter("could not write archive JSON"))?;
        report.json_path = Some(options.output_dir.join("result.json"));
    }
    write_extra(&stage.path)?;
    stage.publish(&options.output_dir)?;
    Ok(report)
}
