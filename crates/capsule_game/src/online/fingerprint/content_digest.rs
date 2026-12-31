use std::fmt::{self, Debug, Write};
use std::path::{Path, PathBuf};
use std::{fs, io};

use capsule_content::definition::DefinitionKind;
use capsule_content::layer::Layer;
use crc32fast::Hasher;

use super::FingerprintError;

/// Sums up in a number the files that change what happens in a game.
#[derive(Debug, Clone, Default)]
pub(super) struct ContentDigest(Hasher);

impl ContentDigest {
    /// The number.
    pub(super) fn finish(self) -> u32 {
        self.0.finalize()
    }

    /// Adds what the `Debug` of a value writes.
    pub(super) fn value(&mut self, value: &impl Debug) {
        // Only a destination that is full stops a text from being written.
        let _: fmt::Result = write!(self, "{value:?};");
    }

    /// Adds the definitions of a folder that change what happens, and tells whether there is any.
    pub(super) fn definitions(&mut self, folder: &Path) -> Result<bool, FingerprintError> {
        let layer = Layer::read(String::new(), folder)?;
        let mut definitions = layer.definitions.iter().filter(|(key, _)| counts(key.kind));
        let first = definitions.next();
        for definition in first.iter().copied().chain(definitions) {
            self.value(&definition);
        }
        Ok(first.is_some())
    }

    /// Adds a text, or every file of a folder, which do not have to exist.
    pub(super) fn files(&mut self, path: &Path) -> Result<(), FingerprintError> {
        let mut files = Vec::new();
        find(path, &mut files)?;
        files.sort();
        for file in files {
            let bytes = fs::read(&file).map_err(|source| unreadable(&file, source))?;
            self.value(&file.file_name());
            self.0.update(&(bytes.len() as u64).to_le_bytes());
            self.0.update(&bytes);
        }
        Ok(())
    }
}

impl Write for ContentDigest {
    fn write_str(&mut self, text: &str) -> fmt::Result {
        self.0.update(text.as_bytes());
        Ok(())
    }
}

/// Whether the definitions of a kind change what happens, and not only what is seen.
const fn counts(kind: DefinitionKind) -> bool {
    !matches!(
        kind,
        DefinitionKind::LightFade
            | DefinitionKind::Glow
            | DefinitionKind::Dye
            | DefinitionKind::Repaint
            | DefinitionKind::Portrait
            | DefinitionKind::Retouch
            | DefinitionKind::Lettering
            | DefinitionKind::Text
            | DefinitionKind::Palette
            | DefinitionKind::Soundtrack
            | DefinitionKind::Picture
            | DefinitionKind::Presence
            | DefinitionKind::Form
    )
}

/// Finds a file, or every file of a folder and of those inside it.
fn find(path: &Path, files: &mut Vec<PathBuf>) -> Result<(), FingerprintError> {
    if path.is_file() {
        files.push(path.to_owned());
    }
    if !path.is_dir() {
        return Ok(());
    }
    for entry in fs::read_dir(path).map_err(|source| unreadable(path, source))? {
        find(&entry.map_err(|source| unreadable(path, source))?.path(), files)?;
    }
    Ok(())
}

fn unreadable(path: &Path, source: io::Error) -> FingerprintError {
    FingerprintError::File {
        path: path.to_owned(),
        source,
    }
}
