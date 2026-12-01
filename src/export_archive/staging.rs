use std::{
    fs::{self, File},
    io,
    path::{Component, Path, PathBuf},
};

use crate::{errors::SecretChatError, media::parameter};

use super::ExportOptions;

const FALLBACK_CSS: &str = "body{margin:1rem auto;padding:0 1rem;max-width:50rem;color:#191919;background:#fff;font:1rem/1.5 system-ui,sans-serif}a{color:#145587}a:focus-visible{outline:2px solid #145587;outline-offset:2px}.pagination{display:flex;flex-wrap:wrap;gap:1rem}.pagination a{min-height:44px;display:inline-flex;align-items:center}.message,.service{border-bottom:1px solid #aaa;padding:.75rem 0}.text{overflow-wrap:anywhere}img,video,audio{max-width:100%;height:auto}";
const FALLBACK_JS: &str = "/* Page and reply links use standard HTML navigation. */\n";

pub(super) struct ArchiveStage {
    pub(super) path: PathBuf,
    published: bool,
}

impl ArchiveStage {
    pub(super) fn publish(mut self, destination: &Path) -> Result<(), SecretChatError> {
        // A trailing separator or '.' denotes the same directory, but rename
        // can reject that spelling when the destination does not yet exist.
        let destination: PathBuf = destination.components().collect();
        let destination = destination.as_path();
        let exists = verify_empty_output(destination)?;
        // Windows cannot rename a directory over an existing empty directory.
        // Remove only that verified-empty destination immediately before publish.
        #[cfg(windows)]
        if exists {
            fs::remove_dir(destination)
                .map_err(|_| parameter("could not prepare empty archive destination"))?;
        }
        #[cfg(not(windows))]
        let _ = exists;
        if fs::rename(&self.path, destination).is_err() {
            #[cfg(windows)]
            if exists {
                match fs::create_dir(destination) {
                    Ok(()) => {}
                    Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
                    Err(_) => return Err(parameter("could not restore empty archive destination")),
                }
            }
            return Err(parameter("could not publish completed archive"));
        }
        self.published = true;
        Ok(())
    }
}

impl Drop for ArchiveStage {
    fn drop(&mut self) {
        if !self.published {
            let _ = fs::remove_dir_all(&self.path);
        }
    }
}

pub(super) fn verify_output_path(path: &Path) -> Result<(), SecretChatError> {
    if !path
        .components()
        .any(|part| matches!(part, Component::Normal(_)))
        || path.components().any(|part| part == Component::ParentDir)
        || (!path.is_absolute()
            && matches!(
                path.components().next(),
                Some(Component::Prefix(_) | Component::RootDir)
            ))
    {
        return Err(parameter("unsafe archive output directory"));
    }
    Ok(())
}

fn verify_empty_output(path: &Path) -> Result<bool, SecretChatError> {
    if path
        .ancestors()
        .any(|part| fs::symlink_metadata(part).is_ok_and(|info| info.is_symlink()))
    {
        return Err(parameter("archive output path must not follow symlinks"));
    }
    match fs::symlink_metadata(path) {
        Ok(metadata) if !metadata.is_dir() => {
            return Err(parameter("archive output path is not a directory"));
        }
        Ok(_) => {}
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(false),
        Err(_) => return Err(parameter("could not inspect archive output directory")),
    }
    let mut entries =
        fs::read_dir(path).map_err(|_| parameter("could not inspect archive output directory"))?;
    if entries.next().is_some() {
        return Err(parameter("archive output directory is not empty"));
    }
    Ok(true)
}

pub(super) fn prepare_output(path: &Path) -> Result<ArchiveStage, SecretChatError> {
    verify_empty_output(path)?;
    let parent = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    let mut dirs = fs::DirBuilder::new();
    dirs.recursive(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        dirs.mode(0o700);
    }
    dirs.create(parent)
        .map_err(|_| parameter("could not create archive parent directory"))?;
    dirs.recursive(false);
    for _ in 0..10 {
        let mut random = [0; 16];
        getrandom::fill(&mut random).map_err(|_| SecretChatError::EntropyUnavailable {
            reason: "could not generate archive staging name".into(),
        })?;
        let path = parent.join(format!(".archive-{}.tmp", hex::encode(random)));
        match dirs.create(&path) {
            Ok(()) => {
                return Ok(ArchiveStage {
                    path,
                    published: false,
                });
            }
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(_) => return Err(parameter("could not create archive staging directory")),
        }
    }
    Err(parameter("could not allocate archive staging directory"))
}

pub(super) fn write_assets(options: &ExportOptions) -> Result<(), SecretChatError> {
    let root = &options.output_dir;
    for (relative, fallback) in [
        ("css/style.css", FALLBACK_CSS),
        ("js/script.js", FALLBACK_JS),
    ] {
        let relative = Path::new(relative);
        let parent = relative
            .parent()
            .ok_or_else(|| parameter("invalid archive asset path"))?;
        fs::create_dir(root.join(parent))
            .map_err(|_| parameter("could not create archive asset directory"))?;
        let dest = root.join(relative);
        let result = if let Some(source) = &options.assets_dir {
            let source = source.join(relative);
            if !fs::symlink_metadata(&source).is_ok_and(|info| info.is_file()) {
                return Err(parameter("missing or invalid archive CSS or script asset"));
            }
            copy_asset(&source, &dest)
        } else {
            fs::write(dest, fallback)
        };
        result.map_err(|_| parameter("could not write archive stylesheet or script"))?;
    }
    if let Some(source) = &options.assets_dir {
        let source = source.join("images");
        let items = match fs::read_dir(&source) {
            Ok(items) => items,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(()),
            Err(_) => return Err(parameter("could not read archive image assets")),
        };
        let dest = root.join("images");
        fs::create_dir(&dest).map_err(|_| parameter("could not create archive image directory"))?;
        for item in items {
            let item = item.map_err(|_| parameter("could not read archive image asset"))?;
            if item.file_type().is_ok_and(|kind| kind.is_file()) {
                copy_asset(&item.path(), &dest.join(item.file_name()))
                    .map_err(|_| parameter("could not copy archive image asset"))?;
            }
        }
    }
    Ok(())
}

fn copy_asset(source: &Path, destination: &Path) -> io::Result<()> {
    // Copy bytes without inheriting read-only source permissions, so a failed
    // export can remove every staged file on Windows as well as Unix.
    let mut input = crate::storage_file::open_regular_read(source)?;
    let mut output = File::create_new(destination)?;
    io::copy(&mut input, &mut output).map(|_| ())
}
