use super::{NeighbourError, Neighbours};
use crate::DecodeError;
use crate::edit::ModelEdit;
use crate::exchange::ExchangeScene;
use crate::texture::TextureImage;

/// A file to decode.
#[derive(Debug, Clone, Copy)]
pub struct SourceFile<'a> {
    /// What it holds.
    pub content: &'a [u8],
    /// The files beside it.
    pub neighbours: &'a dyn Neighbours,
    /// What has been changed in its model, one after another.
    pub edits: &'a [&'a ModelEdit],
}

/// Nothing is beside the file.
#[derive(Debug)]
struct NoNeighbours;

impl Neighbours for NoNeighbours {
    fn read(&self, _name: &str) -> Result<Vec<u8>, NeighbourError> {
        Err("nothing is beside this file".into())
    }
}

impl<'a> SourceFile<'a> {
    /// A file that has everything it needs.
    #[must_use]
    pub const fn alone(content: &'a [u8]) -> Self {
        Self {
            content,
            neighbours: &NoNeighbours,
            edits: &[],
        }
    }

    /// Whether a file begins with the mark of a format that the disc does not have.
    #[must_use]
    pub fn is_marked(content: &[u8]) -> bool {
        TextureImage::recognises(content) || ExchangeScene::recognises(content)
    }

    /// Reads the first of the files beside it that can be read, all of them being names of the same one.
    pub(crate) fn neighbour(&self, names: &[String]) -> Result<Vec<u8>, DecodeError> {
        let mut failure = None;
        for name in names {
            match self.neighbours.read(name) {
                Ok(content) => return Ok(content),
                Err(source) => {
                    failure.get_or_insert(DecodeError::Neighbour {
                        name: name.clone(),
                        source,
                    });
                }
            }
        }
        Err(failure.unwrap_or(DecodeError::UnnamedNeighbour))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug)]
    struct Folder;

    impl Neighbours for Folder {
        fn read(&self, name: &str) -> Result<Vec<u8>, NeighbourError> {
            (name == "wood.png")
                .then(|| vec![7])
                .ok_or_else(|| "no such file".into())
        }
    }

    #[test]
    fn a_file_is_found_under_any_of_its_names() {
        let file = SourceFile {
            content: &[],
            neighbours: &Folder,
            edits: &[],
        };
        let names = ["pictures/wood.png", "wood.png"].map(str::to_owned);
        assert_eq!(file.neighbour(&names).expect("a file"), [7]);
    }

    #[test]
    fn a_missing_file_is_named() {
        let error = SourceFile::alone(&[]).neighbour(&["wood.png".to_owned()]);
        let error = error.expect_err("nothing is beside it");
        assert_eq!(error.to_string(), "cannot read `wood.png`, which the file names");
    }
}
