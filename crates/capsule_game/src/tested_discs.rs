//! The discs of the tests, named by `CAPSULE_TEST_DISCS` and separated like `PATH`.

use std::path::{Path, PathBuf};

use capsule_content::library::{ContentLibrary, ContentPaths};
use capsule_content::modification::ContentChoices;

const DISCS_VARIABLE: &str = "CAPSULE_TEST_DISCS";
/// Folder to read the content from, instead of the one of the repository.
const ROOT_VARIABLE: &str = "CAPSULE_TEST_ROOT";

/// The discs to play with.
pub fn discs() -> Vec<PathBuf> {
    let discs = std::env::var_os(DISCS_VARIABLE).unwrap_or_default();
    std::env::split_paths(&discs)
        .filter(|disc| !disc.as_os_str().is_empty())
        .collect()
}

/// Everything a disc has, with the mods of a folder, which can be one of the repository, and the choices of a player.
pub fn library_with(
    disc: &Path,
    modifications: impl AsRef<Path>,
    choices: ContentChoices,
) -> anyhow::Result<ContentLibrary> {
    library_in(disc, &[], modifications, choices)
}

/// The same content for a player with some languages, the favourite one first.
pub fn library_in(
    disc: &Path,
    languages: &[&str],
    modifications: impl AsRef<Path>,
    choices: ContentChoices,
) -> anyhow::Result<ContentLibrary> {
    library_among(disc, languages, &[modifications.as_ref()], choices)
}

/// The same content with the mods of several folders.
pub fn library_among(
    disc: &Path,
    languages: &[&str],
    modifications: &[&Path],
    choices: ContentChoices,
) -> anyhow::Result<ContentLibrary> {
    let root = std::env::var_os(ROOT_VARIABLE).map_or_else(
        || Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."),
        PathBuf::from,
    );
    let library = ContentLibrary::load(&ContentPaths {
        content: root.join("content"),
        modifications: modifications.iter().map(|folder| root.join(folder)).collect(),
        disc: disc.to_path_buf(),
        languages: languages.iter().map(|language| (*language).to_owned()).collect(),
        choices,
        shared: None,
        carried: Vec::new(),
    })?;
    Ok(library)
}

/// Everything a disc has, without any mod.
pub fn library(disc: &Path) -> anyhow::Result<ContentLibrary> {
    library_with(disc, "none", ContentChoices::default())
}
