//! Reproduce the bundled SDK supplement from a verified official source checkout.
use crate::common::{Level, file_log};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    ffi::OsString,
    path::{Path, PathBuf},
    process::ExitCode,
};
const USAGE: &str =
    "Usage: grammers-secret-chat prepare-sdk --source OFFICIAL_CHECKOUT --output NEW_DIRECTORY";

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct Upstream {
    repository: String,
    revision: String,
    sha256: BTreeMap<String, String>,
}
fn verify(source: &Path) -> Result<(), ()> {
    let manifest: Upstream = serde_json::from_str(include_str!(
        "../../../vendor/grammers/upstream-hashes.json"
    ))
    .map_err(|_| ())?;
    if manifest.repository != "https://codeberg.org/Lonami/grammers"
        || manifest.revision.len() != 40
        || !manifest
            .revision
            .bytes()
            .all(|byte| byte.is_ascii_hexdigit())
        || manifest.sha256.is_empty()
    {
        return Err(());
    }
    for (name, expected) in manifest.sha256 {
        let path = source.join(name);
        if path.ancestors().any(|path| {
            std::fs::symlink_metadata(path).is_ok_and(|meta| meta.file_type().is_symlink())
        }) {
            return Err(());
        }
        let bytes = std::fs::read(path).map_err(|_| ())?;
        if hex::encode(Sha256::digest(bytes)) != expected {
            return Err(());
        }
    }
    Ok(())
}
include!(concat!(env!("OUT_DIR"), "/bundled_sdk.rs"));
fn write_bundle(target: &Path) -> Result<(), ()> {
    for (relative, bytes) in SDK_FILES {
        let path = target.join(relative);
        std::fs::create_dir_all(path.parent().ok_or(())?).map_err(|_| ())?;
        std::fs::write(path, bytes).map_err(|_| ())?;
    }
    Ok(())
}
fn prepare(mut args: impl Iterator<Item = OsString>) -> Result<(), (&'static str, u8)> {
    let mut source: Option<PathBuf> = None;
    let mut output: Option<PathBuf> = None;
    while let Some(arg) = args.next() {
        match arg.to_str() {
            Some("--help" | "-h") if source.is_none() && output.is_none() => {
                println!("{USAGE}");
                return Ok(());
            }
            Some("--version" | "-V") if source.is_none() && output.is_none() => {
                println!(
                    "grammers-secret-chat prepare-sdk {}",
                    env!("CARGO_PKG_VERSION")
                );
                return Ok(());
            }
            Some("--source") if source.is_none() => {
                source = Some(args.next().ok_or((USAGE, 2))?.into());
            }
            Some("--output") if output.is_none() => {
                output = Some(args.next().ok_or((USAGE, 2))?.into());
            }
            _ => return Err((USAGE, 2)),
        }
    }
    let source = source.ok_or(("The official upstream source is required", 2))?;
    let output = output.ok_or(("A new output directory is required", 2))?;
    verify(&source).map_err(|_| {
        (
            "The upstream source checksum does not match the pinned official revision",
            2,
        )
    })?;
    file_log(Level::Info, "Verified the pinned upstream source checksums");
    if std::fs::symlink_metadata(&output).is_ok() {
        return Err(("The output directory must not already exist", 2));
    }
    let parent = output
        .parent()
        .filter(|path| !path.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    std::fs::create_dir_all(parent).map_err(|_| ("The SDK output could not be staged", 1))?;
    let stage = tempfile::Builder::new()
        .prefix(".prepared-grammers-")
        .tempdir_in(parent)
        .map_err(|_| ("The SDK output could not be staged", 1))?;
    write_bundle(stage.path()).map_err(|_| ("The SDK supplement could not be staged", 1))?;
    std::fs::rename(stage.path(), output)
        .map_err(|_| ("The SDK output could not be committed", 1))?;
    let _ = stage.keep();
    file_log(Level::Info, "Committed the SDK supplement");
    println!("Verified official grammers source and prepared the Rust SDK supplement.");
    Ok(())
}
pub(super) fn run(args: impl Iterator<Item = OsString>) -> ExitCode {
    match prepare(args) {
        Ok(()) => ExitCode::SUCCESS,
        Err((message, code)) => {
            eprintln!("ERROR: {message}.");
            file_log(Level::Error, format_args!("{message} exit_code={code}"));
            ExitCode::from(code)
        }
    }
}
