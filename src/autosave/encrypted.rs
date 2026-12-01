use crate::{
    encrypted_store::{seal, unseal},
    error::{Error, Result},
    storage_file::{self, MAX_STORE_BYTES},
};
use std::{
    fs::{self, File},
    io::ErrorKind,
    path::Path,
    sync::atomic::{AtomicBool, Ordering},
};
use zeroize::Zeroizing;

const MARKER: &str = ".encrypted-autosave";
const INDEX: &[u8; 16] = b"KSC-AUTOSAVE-V1\0";
const LOG: &[u8; 16] = b"KSC-AUTO-LOG-V1\0";
const PENDING: &[u8; 16] = b"KSC-AUTO-OWE-V1\0";

pub(super) struct EncryptedRecords {
    owner: String,
    pid: u32,
    key: Zeroizing<[u8; 32]>,
    lock: File,
    uncertain: AtomicBool,
}

impl Drop for EncryptedRecords {
    fn drop(&mut self) {
        if self.pid == std::process::id() {
            let _ = self.lock.unlock();
        }
    }
}

impl EncryptedRecords {
    pub(super) fn open(root: &Path, key: Zeroizing<[u8; 32]>, owner: String) -> Result<Self> {
        if owner.is_empty() || owner.len() > 1024 {
            return Err(Error::Authorization);
        }
        let path = root.join(MARKER);
        let lock = storage_file::lock_store(&path).map_err(|_| Error::Storage)?;
        let store = Self {
            owner,
            pid: std::process::id(),
            key,
            lock,
            uncertain: AtomicBool::new(false),
        };
        let raw =
            storage_file::read_private_store_with_limit(&path, 128).map_err(|_| Error::Storage)?;
        if let Some(raw) = raw {
            if !unseal(&raw, &store.key, INDEX, store.owner.as_bytes())?.is_empty() {
                return Err(Error::InvalidState);
            }
        } else {
            for entry in fs::read_dir(root).map_err(|_| Error::Storage)? {
                if entry.map_err(|_| Error::Storage)?.file_name() != ".encrypted-autosave.lock" {
                    return Err(Error::InvalidState);
                }
            }
            store.write(&path, INDEX, store.owner.as_bytes(), b"")?;
        }
        for entry in fs::read_dir(root).map_err(|_| Error::Storage)? {
            let entry = entry.map_err(|_| Error::Storage)?;
            let name = entry.file_name();
            let Some(id) = name.to_str().and_then(|name| name.parse::<i32>().ok()) else {
                continue;
            };
            if !entry.file_type().map_err(|_| Error::Storage)?.is_dir()
                || name != id.to_string().as_str()
            {
                return Err(Error::InvalidState);
            }
            let dir = entry.path();
            for plaintext in ["messages.jsonl", "pending.json"] {
                match fs::symlink_metadata(dir.join(plaintext)) {
                    Err(error) if error.kind() == ErrorKind::NotFound => {}
                    _ => return Err(Error::InvalidState),
                }
            }
            store.read_log(&dir)?;
            store.read_pending(&dir)?;
        }
        Ok(store)
    }

    pub(super) fn refuse_plaintext(root: &Path) -> Result<()> {
        match fs::symlink_metadata(root.join(MARKER)) {
            Err(error) if error.kind() == ErrorKind::NotFound => Ok(()),
            _ => Err(Error::Storage),
        }
    }

    pub(super) fn matches_owner(&self, owner: &str) -> bool {
        use subtle::ConstantTimeEq;
        bool::from(self.owner.as_bytes().ct_eq(owner.as_bytes()))
    }

    pub(super) fn ensure_owner(&self) -> Result<()> {
        if self.pid != std::process::id() || self.uncertain.load(Ordering::Acquire) {
            return Err(Error::Storage);
        }
        Ok(())
    }

    fn binding(&self, dir: &Path) -> Result<Vec<u8>> {
        let id: i32 = dir
            .file_name()
            .and_then(|name| name.to_str())
            .and_then(|name| name.parse().ok())
            .ok_or(Error::InvalidState)?;
        Ok([self.owner.as_bytes(), &id.to_le_bytes()].concat())
    }

    fn read(&self, dir: &Path, file: &str, magic: &[u8; 16]) -> Result<Option<Zeroizing<Vec<u8>>>> {
        self.ensure_owner()?;
        match fs::symlink_metadata(dir) {
            Ok(meta) if meta.file_type().is_dir() => {}
            Err(error) if error.kind() == ErrorKind::NotFound => return Ok(None),
            _ => return Err(Error::Storage),
        }
        let raw = storage_file::read_private_store(&dir.join(file)).map_err(|_| Error::Storage)?;
        raw.map(|raw| unseal(&raw, &self.key, magic, &self.binding(dir)?))
            .transpose()
    }

    fn write(&self, path: &Path, magic: &[u8; 16], aad: &[u8], plaintext: &[u8]) -> Result<()> {
        self.ensure_owner()?;
        let raw = seal(plaintext, &self.key, magic, aad, MAX_STORE_BYTES)?;
        storage_file::atomic_replace(path, &raw).map_err(|error| {
            if error.replaced {
                self.uncertain.store(true, Ordering::Release);
            }
            Error::Storage
        })
    }

    pub(super) fn read_log(&self, dir: &Path) -> Result<Option<Zeroizing<Vec<u8>>>> {
        self.read(dir, "messages.enc", LOG)
    }

    pub(super) fn append(&self, dir: &Path, record: &serde_json::Value) -> Result<()> {
        let mut bytes = self
            .read_log(dir)?
            .unwrap_or_else(|| Zeroizing::new(Vec::new()));
        serde_json::to_writer(&mut *bytes, record).map_err(|_| Error::Storage)?;
        bytes.push(b'\n');
        self.write(&dir.join("messages.enc"), LOG, &self.binding(dir)?, &bytes)
    }

    pub(super) fn read_pending(&self, dir: &Path) -> Result<Option<Zeroizing<Vec<u8>>>> {
        self.read(dir, "pending.enc", PENDING)
    }

    pub(super) fn write_pending(&self, dir: &Path, bytes: &[u8]) -> Result<()> {
        self.write(
            &dir.join("pending.enc"),
            PENDING,
            &self.binding(dir)?,
            bytes,
        )
    }
}
