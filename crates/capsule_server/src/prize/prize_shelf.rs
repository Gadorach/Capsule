use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;
use std::sync::Arc;

use capsule_network::service::{Prize, PrizeDigest, PrizeFiles};
use capsule_update::release::VersionNumber;
use serde::Deserialize;
use walkdir::WalkDir;

use super::{PrizeError, ShelvedPrize};

/// File in which a mod tells about itself.
const MANIFEST: &str = "mod.toml";
/// What stands for every language in the name of a mod that has a single one.
const EVERY_LANGUAGE: &str = "en";
/// What stands between the identifier of a mod and its issue in the name of its folder.
const ISSUE_SEPARATOR: char = '-';

/// Mods that the server gives, by name.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PrizeShelf(BTreeMap<String, ShelvedPrize>);

/// What the server reads in the manifest of a mod.
#[derive(Debug, Deserialize)]
struct PrizeManifest {
    id: String,
    name: PrizeTitle,
}

/// The name of a mod.
#[derive(Debug, Deserialize)]
#[serde(untagged)]
enum PrizeTitle {
    /// The same for everybody.
    Common(String),
    /// By language.
    Localised(BTreeMap<String, String>),
}

/// One of the folders of a mod.
struct ReadPrize {
    id: String,
    /// The release that has brought it, or nothing when the owner has put it there.
    issue: Option<VersionNumber>,
    prize: ShelvedPrize,
}

impl ReadPrize {
    /// Whether it takes the place of another folder of the same mod: what the owner has put there comes first, then the last issue.
    fn replaces(&self, other: &Self) -> bool {
        match (self.issue, other.issue) {
            (None, _) => true,
            (Some(_), None) => false,
            (Some(own), Some(other)) => own > other,
        }
    }
}

impl PrizeShelf {
    /// Reads the folders of a folder, each of which is a mod.
    ///
    /// A folder is named after its mod, as `star`, or after its mod and the release that brings it, as `star-2026.12.31.1`.
    /// So a server that is installed again can be given a newer issue without anything being replaced.
    ///
    /// # Errors
    /// Fails when a folder is not a mod, cannot be read or takes too much room.
    pub fn read(folder: &Path) -> Result<Self, PrizeError> {
        let mut shelf: BTreeMap<String, ReadPrize> = BTreeMap::new();
        for entry in WalkDir::new(folder).min_depth(1).max_depth(1) {
            let entry = entry.map_err(|source| PrizeError::Folder {
                path: folder.to_owned(),
                source,
            })?;
            if entry.file_type().is_dir() {
                let read = read_prize(entry.path())?;
                if shelf.get(&read.id).is_none_or(|known| read.replaces(known)) {
                    shelf.insert(read.id.clone(), read);
                }
            }
        }
        Ok(Self(
            shelf.into_iter().map(|(name, read)| (name, read.prize)).collect(),
        ))
    }

    /// One of them.
    #[must_use]
    pub fn get(&self, name: &str) -> Option<&ShelvedPrize> {
        self.0.get(name)
    }

    /// All of them.
    #[must_use]
    pub fn all(&self) -> Vec<Prize> {
        self.0.iter().map(|(name, prize)| named(name, prize)).collect()
    }

    /// Those of a list that are there.
    #[must_use]
    pub fn known(&self, names: &BTreeSet<String>) -> Vec<Prize> {
        let known = names.iter().filter_map(|name| Some(named(name, self.get(name)?)));
        known.collect()
    }

    /// The name and the files of the one that has a digest.
    #[must_use]
    pub fn find(&self, digest: &PrizeDigest) -> Option<(&str, &Arc<[u8]>)> {
        let found = self.0.iter().find(|(_, prize)| prize.digest == *digest);
        found.map(|(name, prize)| (name.as_str(), &prize.packed))
    }
}

fn named(name: &str, prize: &ShelvedPrize) -> Prize {
    Prize {
        name: name.to_owned(),
        digest: prize.digest,
    }
}

/// The issue of a mod that the name of its folder tells, if any, or nothing at all when this is not the name of the mod.
fn issue_of(folder: &Path, id: &str) -> Option<Option<VersionNumber>> {
    let after = folder.file_name()?.to_str()?.strip_prefix(id)?;
    if after.is_empty() {
        return Some(None);
    }
    let number = after.strip_prefix(ISSUE_SEPARATOR)?.parse().ok()?;
    Some(Some(number))
}

fn read_prize(folder: &Path) -> Result<ReadPrize, PrizeError> {
    let mut files = PrizeFiles::default();
    for entry in WalkDir::new(folder).sort_by_file_name() {
        let entry = entry.map_err(|source| PrizeError::Folder {
            path: folder.to_owned(),
            source,
        })?;
        if !entry.file_type().is_file() {
            continue;
        }
        let content = fs::read(entry.path()).map_err(|source| PrizeError::File {
            path: entry.path().to_owned(),
            source,
        })?;
        let inside = entry.path().strip_prefix(folder).unwrap_or(entry.path());
        let parts: Vec<_> = inside.iter().map(|part| part.to_string_lossy()).collect();
        files.0.insert(parts.join("/"), content);
    }
    let not_a_mod = |source| PrizeError::Manifest {
        path: folder.to_owned(),
        source,
    };
    let manifest = files.0.get(MANIFEST).ok_or_else(|| not_a_mod(None))?;
    let manifest: PrizeManifest =
        toml::from_slice(manifest).map_err(|source| not_a_mod(Some(Box::new(source))))?;
    let issue = issue_of(folder, &manifest.id).ok_or_else(|| not_a_mod(None))?;
    let packed = files.pack().map_err(|source| PrizeError::Files {
        path: folder.to_owned(),
        source,
    })?;
    let titles = match manifest.name {
        PrizeTitle::Common(name) => BTreeMap::from([(EVERY_LANGUAGE.to_owned(), name)]),
        PrizeTitle::Localised(names) => names,
    };
    let prize = ShelvedPrize {
        digest: PrizeDigest::of(&packed),
        titles,
        packed: packed.into(),
    };
    Ok(ReadPrize {
        id: manifest.id,
        issue,
        prize,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_folder_that_is_a_mod_can_be_given() {
        let folder = std::env::temp_dir().join(format!("capsule_prizes_{}", std::process::id()));
        let own = folder.join("star");
        fs::create_dir_all(own.join("content/borgs")).expect("a folder");
        let manifest = "id = \"star\"\nversion = \"1.0.0\"\nname = { fr = \"Étoile\", en = \"Star\" }\n";
        fs::write(own.join(MANIFEST), manifest).expect("a file");
        fs::write(own.join("content/borgs/star.toml"), "speed = 2").expect("a file");
        fs::write(folder.join("notes.txt"), "nothing").expect("a file");
        let shelf = PrizeShelf::read(&folder).expect("a prize");
        let prize = shelf.get("star").expect("the prize");
        assert_eq!(prize.titles["fr"], "Étoile");
        let files = PrizeFiles::unpack(&prize.packed).expect("its files");
        assert_eq!(files.0["content/borgs/star.toml"], b"speed = 2");
        assert_eq!(shelf.find(&prize.digest).expect("the prize").0, "star");
        let names = ["star", "gone"].map(str::to_owned);
        assert_eq!(shelf.known(&names.into()), shelf.all());
        assert_eq!(shelf.all().len(), 1);

        for name in ["moon", "star-2", "star_2026.12.31.1"] {
            let other = folder.join(name);
            fs::rename(&own, &other).expect("a folder");
            assert!(
                matches!(PrizeShelf::read(&folder), Err(PrizeError::Manifest { .. })),
                "{name}"
            );
            fs::rename(&other, &own).expect("a folder");
        }
        fs::remove_dir_all(folder).expect("the folder of the test");
    }

    #[test]
    fn the_last_issue_of_a_mod_is_given_unless_the_owner_has_put_another_one() {
        let folder = std::env::temp_dir().join(format!("capsule_issues_{}", std::process::id()));
        let given = |name: &str, speed: &str| {
            let own = folder.join(name);
            fs::create_dir_all(&own).expect("a folder");
            fs::write(own.join(MANIFEST), "id = 'star'\nname = 'Star'").expect("a file");
            fs::write(own.join("speed.toml"), speed).expect("a file");
            let shelf = PrizeShelf::read(&folder).expect("some mods");
            assert_eq!(shelf.all().len(), 1);
            let files = PrizeFiles::unpack(&shelf.get("star").expect("the mod").packed);
            String::from_utf8(files.expect("its files").0["speed.toml"].clone()).expect("a text")
        };
        assert_eq!(given("star-2026.12.31.9", "9"), "9");
        assert_eq!(given("star-2026.12.31.10", "10"), "10");
        assert_eq!(given("star-2026.12.30.12", "12"), "10");
        assert_eq!(given("star", "own"), "own");
        assert_eq!(given("star-2027.1.1.1", "later"), "own");
        fs::remove_dir_all(folder).expect("the folder of the test");
    }
}
