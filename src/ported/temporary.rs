//! Track temporary-file owners and reap only proven inactive entries.

use std::{
    fs, io,
    path::{Path, PathBuf},
    process,
    sync::atomic::{AtomicU64, Ordering},
};

type Outcome<T> = Result<T, String>;
static NEXT: AtomicU64 = AtomicU64::new(0);

fn valid_prefix(prefix: &str) -> Outcome<()> {
    if !prefix.is_empty()
        && prefix
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b".-_".contains(&b))
    {
        Ok(())
    } else {
        Err("ValueError: expected a nonempty ASCII fixture prefix".into())
    }
}

#[cfg(test)]
fn owner(name: &str, prefix: &str) -> Option<u32> {
    let (pid, tail) = name
        .strip_prefix(prefix)?
        .strip_suffix(".tmp")?
        .split_once('-')?;
    if pid.starts_with('0')
        || !pid.bytes().all(|b| b.is_ascii_digit())
        || tail.is_empty()
        || !tail
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
    {
        return None;
    }
    pid.parse().ok()
}

fn io_error(error: io::Error) -> String {
    format!("OSError: {:?}", error.kind())
}

fn scratch() -> Outcome<PathBuf> {
    let root = std::env::temp_dir();
    for _ in 0..20 {
        let id = NEXT.fetch_add(1, Ordering::Relaxed);
        let path = root.join(format!("tsc-oracle-{}-{id}", process::id()));
        match fs::create_dir(&path) {
            Ok(()) => return path.canonicalize().map_err(io_error),
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => (),
            Err(e) => return Err(io_error(e)),
        }
    }
    Err("OSError: could not create fixture directory".into())
}
struct Scratch(PathBuf);
impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

pub fn owned_roundtrip(prefix: String) -> Outcome<Vec<bool>> {
    valid_prefix(&prefix)?;
    let path = Scratch(scratch()?);
    let file = crate::temporary::create(&path.0, &prefix)
        .map_err(|_| "OSError: could not create owned temporary file")?;
    let current = file.path().to_owned();
    crate::temporary::cleanup(&path.0, &prefix);
    let while_active = current.is_file();
    drop(file);
    crate::temporary::cleanup(&path.0, &prefix);
    Ok(vec![while_active, current.exists()])
}

pub fn cleanup_fixture(prefix: String, owners: Vec<String>) -> Outcome<Vec<bool>> {
    valid_prefix(&prefix)?;
    let path = Scratch(scratch()?);
    let paths = owners
        .iter()
        .map(|owner| {
            path.0.join(format!(
                "{prefix}{}.tmp",
                owner.replace("{self}", &process::id().to_string())
            ))
        })
        .collect::<Vec<_>>();
    for item in &paths {
        if item.parent() == Some(path.0.as_path()) {
            fs::write(item, b"fixture").map_err(io_error)?;
        }
    }
    crate::temporary::cleanup(&path.0, &prefix);
    Ok(paths
        .iter()
        .map(|item| item.parent() == Some(path.0.as_path()) && item.exists())
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn owner_syntax_rejects_unproven_names() {
        assert_eq!(owner("x-194-own.tmp", "x-"), Some(194));
        assert_eq!(owner("x-0194-own.tmp", "x-"), None);
        assert_eq!(owner("x-194-OWN.tmp", "x-"), None);
        assert_eq!(owner("x-4294967296-own.tmp", "x-"), None);
    }
    #[test]
    fn cleanup_only_reaps_after_release() {
        assert_eq!(owned_roundtrip(".fixture-".into()), Ok(vec![true, false]));
    }
}
