//! Gives the program its icon and its name on Windows, and what tells its sources from others.

use std::path::{Path, PathBuf};
use std::{fs, io};

use crc32fast::Hasher;
use winresource::WindowsResource;

/// The icon, from the folder of the crate.
const ICON: &str = "../../content/assets/icon.ico";
const NAME: &str = "Capsule";
/// The crates of the program, from the folder of this one.
const CRATES: &str = "..";
/// The versions of the crates it depends on.
const LOCK: &str = "../../Cargo.lock";
/// Folder of a crate where its sources are.
const SOURCES: &str = "src";
/// What the program knows the digest of its sources by.
const SOURCES_VARIABLE: &str = "CAPSULE_SOURCES";

fn main() -> io::Result<()> {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed={ICON}");
    println!("cargo:rustc-env={SOURCES_VARIABLE}={:08x}", sources_digest()?);
    // The build script runs on the machine that builds, which may not be the one the game is for.
    if std::env::var_os("CARGO_CFG_WINDOWS").is_none() {
        return Ok(());
    }
    WindowsResource::new()
        .set_icon(ICON)
        .set("FileDescription", NAME)
        .set("ProductName", NAME)
        .compile()
}

/// Sums up the sources, the same way on every system.
fn sources_digest() -> io::Result<u32> {
    let mut files = vec![PathBuf::from(LOCK)];
    for entry in fs::read_dir(CRATES)? {
        let sources = entry?.path().join(SOURCES);
        if sources.is_dir() {
            println!("cargo:rerun-if-changed={}", sources.display());
            find(&sources, &mut files)?;
        }
    }
    println!("cargo:rerun-if-changed={LOCK}");
    files.sort();
    let mut digest = Hasher::new();
    for file in files {
        // A system can end the lines of a text with another character.
        let bytes: Vec<u8> = fs::read(file)?
            .into_iter()
            .filter(|byte| *byte != b'\r')
            .collect();
        digest.update(&(bytes.len() as u64).to_le_bytes());
        digest.update(&bytes);
    }
    Ok(digest.finalize())
}

/// Finds every file of a folder and of those inside it.
fn find(folder: &Path, files: &mut Vec<PathBuf>) -> io::Result<()> {
    for entry in fs::read_dir(folder)? {
        let path = entry?.path();
        if path.is_dir() {
            find(&path, files)?;
        } else {
            files.push(path);
        }
    }
    Ok(())
}
