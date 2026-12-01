use grammers_client::media::Downloadable;
use grammers_tl_types::functions::upload;

use super::{
    CachedDh, GrammersTransport, cache_error, from_file, msg, peer, rejected, t, tl, wire_id,
};
use crate::{
    errors::SecretChatError,
    transport::{
        BIG_FILE_THRESHOLD, DhConfigData, EncryptedChatWire, EncryptedFileRef, EncryptedFileUpload,
        EstablishmentTransport, MAX_FILE_BYTES, PART_SIZE, Rpc,
    },
};

impl EstablishmentTransport for GrammersTransport {
    fn get_dh_config(&self, version: i32, random_length: i32) -> Rpc<'_, DhConfigData> {
        Box::pin(async move {
            use tl::enums::messages::DhConfig;
            if !(0..=256).contains(&random_length) || version < 0 {
                return Err(rejected(None, "invalid DH config request"));
            }
            let response = self
                .bound(&msg::GetDhConfig {
                    version,
                    random_length,
                })
                .await?;
            let mut cache = self.dh.lock().map_err(|_| cache_error())?;
            let (g, p, version, random) = match response {
                DhConfig::Config(c) => {
                    if c.p.len() == 256
                        && c.version > 0
                        && cache.as_ref().is_none_or(|old| old.version <= c.version)
                    {
                        *cache = Some(CachedDh {
                            version: c.version,
                            g: c.g,
                            p: c.p.clone(),
                        });
                    }
                    (c.g, c.p, c.version, c.random)
                }
                DhConfig::NotModified(c) => {
                    let cached = cache
                        .as_ref()
                        .filter(|cached| cached.version == version)
                        .ok_or_else(|| rejected(None, "server omitted uncached DH parameters"))?;
                    (cached.g, cached.p.clone(), version, c.random)
                }
            };
            if random.len() != random_length as usize {
                return Err(rejected(
                    None,
                    "server returned unexpected DH entropy length",
                ));
            }
            Ok(DhConfigData {
                g,
                p,
                version,
                random,
            })
        })
    }

    fn request_encryption(
        &self,
        peer_user_id: i64,
        access_hash: i64,
        random_id: i32,
        g_a: Vec<u8>,
    ) -> Rpc<'_, EncryptedChatWire> {
        Box::pin(async move {
            let user_id = t::InputUser {
                user_id: peer_user_id,
                access_hash,
            }
            .into();
            let reply = self
                .bound(&msg::RequestEncryption {
                    user_id,
                    random_id,
                    g_a,
                })
                .await?;
            let wire = EncryptedChatWire::from(&reply);
            if let EncryptedChatWire::Waiting {
                chat_id,
                access_hash,
                admin_id,
                participant_id,
                ..
            } = wire
            {
                if (admin_id, participant_id)
                    != (self.core_binding()?.authorization.user_id, peer_user_id)
                {
                    return Err(rejected(
                        Some(i64::from(chat_id)),
                        "requested chat returned unexpected participants",
                    ));
                }
                self.register_chat(chat_id, access_hash)?;
            }
            Ok(wire)
        })
    }

    fn accept_encryption(
        &self,
        chat_id: i32,
        access_hash: i64,
        g_b: Vec<u8>,
        key_fingerprint: i64,
    ) -> Rpc<'_, EncryptedChatWire> {
        Box::pin(async move {
            let peer = peer(chat_id, access_hash);
            let reply = self
                .bound(&msg::AcceptEncryption {
                    peer,
                    g_b,
                    key_fingerprint,
                })
                .await?;
            let wire = EncryptedChatWire::from(&reply);
            if let EncryptedChatWire::Active {
                chat_id: id,
                access_hash: hash,
                participant_id,
                ..
            } = wire
            {
                if (id, hash, participant_id)
                    != (
                        chat_id,
                        access_hash,
                        self.core_binding()?.authorization.user_id,
                    )
                {
                    return Err(rejected(
                        Some(i64::from(chat_id)),
                        "accepted chat returned unexpected binding",
                    ));
                }
                self.register_chat(chat_id, access_hash)?;
            }
            Ok(wire)
        })
    }

    fn discard_encryption(&self, chat_id: i32, delete_history: bool) -> Rpc<'_, bool> {
        Box::pin(async move {
            wire_id(i64::from(chat_id))?;
            let discarded = self
                .bound(&msg::DiscardEncryption {
                    chat_id,
                    delete_history,
                })
                .await?;
            if discarded {
                self.unregister_chat(chat_id);
            }
            Ok(discarded)
        })
    }

    fn send_encrypted_file(
        &self,
        chat_id: i32,
        access_hash: i64,
        random_id: i64,
        data: Vec<u8>,
        file: EncryptedFileUpload,
    ) -> Rpc<'_, i32> {
        use tl::enums::messages::SentEncryptedMessage::SentEncryptedFile;
        Box::pin(async move {
            let key_fingerprint = file.key_fingerprint;
            let file = input_upload(file)?;
            let peer = peer(chat_id, access_hash);
            let reply = self
                .bound(&msg::SendEncryptedFile {
                    silent: false,
                    peer,
                    random_id,
                    data,
                    file,
                })
                .await?;
            match reply {
                SentEncryptedFile(sent)
                    if from_file(&sent.file)
                        .is_some_and(|f| f.key_fingerprint == key_fingerprint) =>
                {
                    Ok(sent.date)
                }
                _ => Err(rejected(
                    Some(i64::from(chat_id)),
                    "server did not confirm the encrypted file",
                )),
            }
        })
    }

    fn send_encrypted_file_reference(
        &self,
        chat_id: i32,
        access_hash: i64,
        random_id: i64,
        data: Vec<u8>,
        file: EncryptedFileRef,
    ) -> Rpc<'_, i32> {
        use tl::enums::messages::SentEncryptedMessage::SentEncryptedFile;
        Box::pin(async move {
            if file.id == 0 {
                return Err(rejected(
                    Some(i64::from(chat_id)),
                    "encrypted file reference id cannot be zero",
                ));
            }
            let key_fingerprint = file.key_fingerprint;
            let peer = peer(chat_id, access_hash);
            let input = tl::enums::InputEncryptedFile::File(t::InputEncryptedFile {
                id: file.id,
                access_hash: file.access_hash,
            });
            let reply = self
                .bound(&msg::SendEncryptedFile {
                    silent: false,
                    peer,
                    random_id,
                    data,
                    file: input,
                })
                .await?;
            match reply {
                SentEncryptedFile(sent)
                    if from_file(&sent.file)
                        .is_some_and(|f| f.key_fingerprint == key_fingerprint) =>
                {
                    Ok(sent.date)
                }
                _ => Err(rejected(
                    Some(i64::from(chat_id)),
                    "server did not confirm the forwarded encrypted file",
                )),
            }
        })
    }

    fn upload_encrypted_bytes(
        &self,
        ciphertext: Vec<u8>,
        key_fingerprint: i32,
    ) -> Rpc<'_, EncryptedFileUpload> {
        Box::pin(async move {
            check_file_size(ciphertext.len() as u64)?;
            self.verified_binding_id().await?;
            let mut random = [0; 8];
            getrandom::fill(&mut random).map_err(|_| SecretChatError::EntropyUnavailable {
                reason: "could not generate an upload ID".into(),
            })?;
            let id = i64::from_le_bytes(random);
            if id == 0 {
                return Err(rejected(None, "invalid generated upload ID"));
            }
            let is_big = ciphertext.len() > BIG_FILE_THRESHOLD;
            let parts = ciphertext.len().div_ceil(PART_SIZE) as i32;
            for (part, chunk) in ciphertext.chunks(PART_SIZE).enumerate() {
                let file_id = id;
                let file_part = part as i32;
                let bytes = chunk.to_vec();
                let ok = if is_big {
                    self.invoke(&upload::SaveBigFilePart {
                        file_id,
                        file_part,
                        file_total_parts: parts,
                        bytes,
                    })
                    .await?
                } else {
                    self.invoke(&upload::SaveFilePart {
                        file_id,
                        file_part,
                        bytes,
                    })
                    .await?
                };
                if !ok {
                    return Err(rejected(None, "server rejected an encrypted upload part"));
                }
            }
            let md5_checksum = if is_big {
                String::new()
            } else {
                hex::encode(crate::media::md5_digest(&ciphertext))
            };
            Ok(EncryptedFileUpload {
                id,
                parts,
                md5_checksum,
                key_fingerprint,
                is_big,
            })
        })
    }

    fn download_encrypted_bytes(&self, file: &EncryptedFileRef) -> Rpc<'_, Vec<u8>> {
        let file = file.clone();
        Box::pin(async move {
            let total = check_file_size(file.size as u64)?;
            if file.dc_id <= 0 || file.id == 0 {
                return Err(rejected(None, "invalid encrypted file location"));
            }
            self.verified_binding_id().await?;
            // The existing client handles upload.getFile and the account's DC routing.
            let mut download = self.client.iter_download(&file);
            let mut bytes = Vec::new();
            while let Some(part) = self
                .with_current_key(download.next(), "encrypted file download failed")
                .await?
            {
                if part.len() > total - bytes.len() {
                    return Err(rejected(
                        None,
                        "server returned an invalid encrypted file length",
                    ));
                }
                bytes
                    .try_reserve(part.len())
                    .map_err(|_| rejected(None, "insufficient memory for encrypted file"))?;
                bytes.extend(part);
            }
            if bytes.len() != total {
                return Err(rejected(None, "encrypted file download was truncated"));
            }
            Ok(bytes)
        })
    }
}

impl Downloadable for EncryptedFileRef {
    fn to_raw_input_location(&self) -> Option<tl::enums::InputFileLocation> {
        Some(
            t::InputEncryptedFileLocation {
                id: self.id,
                access_hash: self.access_hash,
            }
            .into(),
        )
    }

    fn size(&self) -> Option<usize> {
        usize::try_from(self.size).ok()
    }

    fn dc_id(&self) -> Option<i32> {
        Some(self.dc_id)
    }
}

fn input_upload(
    file: EncryptedFileUpload,
) -> Result<tl::enums::InputEncryptedFile, SecretChatError> {
    let EncryptedFileUpload {
        id,
        parts,
        md5_checksum,
        key_fingerprint,
        is_big,
    } = file;
    if id == 0 || parts <= 0 {
        return Err(rejected(None, "encrypted upload has no file ID or parts"));
    }
    if is_big {
        return Ok(t::InputEncryptedFileBigUploaded {
            id,
            parts,
            key_fingerprint,
        }
        .into());
    }
    if md5_checksum.len() != 32 || !md5_checksum.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(rejected(
            None,
            "small encrypted upload has an invalid checksum",
        ));
    }
    Ok(t::InputEncryptedFileUploaded {
        id,
        parts,
        md5_checksum,
        key_fingerprint,
    }
    .into())
}

fn check_file_size(size: u64) -> Result<usize, SecretChatError> {
    if size == 0 || size > MAX_FILE_BYTES || !size.is_multiple_of(16) {
        return Err(rejected(None, "invalid encrypted file size"));
    }
    usize::try_from(size).map_err(|_| rejected(None, "invalid encrypted file size"))
}
