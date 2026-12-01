use super::{AutoSave, EncryptedRecords, canonical_archive_root, restrict_directory};
use crate::{
    encrypted_store::key_material,
    error::{Error, Result},
};
use serde_json::Value;
use std::{fs, path::Path, sync::Arc};

impl AutoSave {
    /// Opens an encrypted archive in a private directory. Supply a dedicated
    /// random key and the stable owner identity. Use an empty directory for a
    /// new archive; this call never converts existing plaintext history.
    ///
    /// Encrypted autosave protects the record log; downloaded attachment files
    /// are written as before and are not encrypted. Each append atomically
    /// rewrites the affected chat log, up to 64 MiB including framing.
    pub fn open_encrypted(folder: &Path, key: [u8; 32], owner_auth_id: String) -> Result<Self> {
        let key = key_material(key)?;
        let folder = canonical_archive_root(folder)?;
        if folder.to_str().is_none() {
            return Err(Error::Storage);
        }
        if !folder.exists() {
            fs::create_dir_all(&folder).map_err(|_| Error::Storage)?;
            restrict_directory(&folder)?;
        }
        let encrypted = EncryptedRecords::open(&folder, key, owner_auth_id)?;
        Ok(Self {
            folder: Some(folder.clone()),
            saved_in: Some(folder),
            encrypted: Some(Arc::new(encrypted)),
        })
    }

    pub(crate) fn matches_encrypted_owner(&self, owner: &str) -> bool {
        self.encrypted
            .as_ref()
            .is_some_and(|store| store.matches_owner(owner))
    }

    pub(crate) fn restore_encrypted(&self, saved: Option<Value>) -> Result<(Self, Option<Value>)> {
        if let Some(setting) = saved
            .as_ref()
            .filter(|setting| setting.get("encrypted").is_some())
        {
            if setting.get("encrypted").and_then(Value::as_bool) != Some(true) {
                return Err(Error::InvalidState);
            }
            let folder = setting
                .get("folder")
                .and_then(Value::as_str)
                .ok_or(Error::InvalidState)?;
            self.check_encrypted_folder(Path::new(folder))?;
            let enabled = setting
                .get("on")
                .and_then(Value::as_bool)
                .ok_or(Error::InvalidState)?;
            return Ok((self.with_recording(enabled).0, None));
        }
        let (archive, setting) = self.with_recording(true);
        Ok((archive, Some(setting)))
    }

    fn check_encrypted_folder(&self, folder: &Path) -> Result<()> {
        let folder = canonical_archive_root(folder)?;
        if self.saved_in.as_deref() != Some(folder.as_path()) {
            return Err(Error::Storage);
        }
        self.check_root(&folder)
    }

    pub(crate) fn enable_encrypted(&self, folder: &Path) -> Result<(Self, Value)> {
        self.check_encrypted_folder(folder)?;
        Ok(self.with_recording(true))
    }
}
