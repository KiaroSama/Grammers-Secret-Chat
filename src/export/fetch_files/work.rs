use std::collections::BTreeSet;

use crate::export::{
    model::{Document, File, Photo},
    model_actions::Action,
    model_media::MediaContent,
    model_message::Message,
    parse_rich::{RichVisitor, visit_rich_message},
    settings::MediaSettings,
};

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum FileSlot {
    Main,
    Thumb,
    RichPhoto(i64),
    RichDocument(i64),
    RichThumb(i64),
}
#[derive(Debug, Clone, PartialEq)]
pub struct FileWork {
    pub file: File,
    pub media_type: u32,
    pub controlling_size: u64,
    pub rich: bool,
    pub slot: FileSlot,
}
impl FileWork {
    pub fn apply(self, message: &mut Message) {
        let target = match self.slot {
            FileSlot::Main => message.file_mut(),
            FileSlot::Thumb => match &mut message.media.content {
                Some(MediaContent::Document(d)) => Some(&mut d.thumb.file),
                _ => None,
            },
            FileSlot::RichPhoto(id) => message
                .rich_message
                .as_mut()
                .and_then(|r| r.photos.get_mut(&id))
                .map(|p| &mut p.image.file),
            FileSlot::RichDocument(id) => message
                .rich_message
                .as_mut()
                .and_then(|r| r.documents.get_mut(&id))
                .map(|d| &mut d.file),
            FileSlot::RichThumb(id) => message
                .rich_message
                .as_mut()
                .and_then(|r| r.documents.get_mut(&id))
                .map(|d| &mut d.thumb.file),
        };
        if let Some(target) = target {
            *target = self.file;
        }
    }
}
pub fn message_file_work(message: &Message) -> Vec<FileWork> {
    let mut work = Vec::new();
    let action_photo = matches!(
        message.action.content,
        Some(Action::ChatEditPhoto(_) | Action::SuggestProfilePhoto(_))
    );
    let mut main = if action_photo {
        Some(message.file())
    } else {
        None
    };
    let mut main_type = MediaSettings::PHOTO;
    let mut doc = None;
    match &message.media.content {
        Some(MediaContent::Photo(p)) => {
            main.get_or_insert_with(|| p.image.file.clone());
        }
        Some(MediaContent::Document(d)) => {
            doc = Some(d);
            if main.is_none() {
                main = Some(d.file.clone());
                main_type = d.media_type();
            }
        }
        Some(MediaContent::SharedContact(c)) => {
            main.get_or_insert_with(|| c.vcard.clone());
        }
        _ => {}
    }
    let size = main.as_ref().map_or(0, |f| f.size);
    if let Some(file) = main {
        work.push(FileWork {
            file,
            media_type: main_type,
            controlling_size: size,
            rich: false,
            slot: FileSlot::Main,
        });
    }
    if let Some(d) = doc.filter(|d| d.thumb.width > 0) {
        work.push(FileWork {
            file: d.thumb.file.clone(),
            media_type: d.media_type(),
            controlling_size: size,
            rich: false,
            slot: FileSlot::Thumb,
        });
    }
    struct Visitor {
        work: Vec<FileWork>,
        seen: BTreeSet<FileSlot>,
    }
    impl Visitor {
        fn add(&mut self, file: &File, media_type: u32, size: u64, slot: FileSlot) {
            if self.seen.insert(slot.clone()) {
                self.work.push(FileWork {
                    file: file.clone(),
                    media_type,
                    controlling_size: size,
                    rich: true,
                    slot,
                });
            }
        }
    }
    impl RichVisitor for Visitor {
        fn photo(&mut self, p: &mut Photo) {
            self.add(
                &p.image.file,
                MediaSettings::PHOTO,
                p.image.file.size,
                FileSlot::RichPhoto(p.id),
            );
        }
        fn document(&mut self, d: &mut Document) {
            self.add(
                &d.file,
                d.media_type(),
                d.file.size,
                FileSlot::RichDocument(d.id),
            );
            if d.thumb.width > 0 {
                self.add(
                    &d.thumb.file,
                    d.media_type(),
                    d.file.size,
                    FileSlot::RichThumb(d.id),
                );
            }
        }
    }
    if let Some(mut rich) = message.rich_message.clone() {
        let mut visitor = Visitor {
            work: vec![],
            seen: BTreeSet::new(),
        };
        visit_rich_message(&mut rich, &mut visitor);
        work.extend(visitor.work);
    }
    work
}
