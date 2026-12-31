use std::collections::BTreeMap;

use miniz_oxide::deflate::{CompressionLevel, compress_to_vec_zlib};
use miniz_oxide::inflate::decompress_to_vec_zlib_with_limit;

use super::is_inside;

/// The files of a prize by their names, which are paths from the folder of the mod with `/` between their parts.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PrizeFiles(pub BTreeMap<String, Vec<u8>>);

/// The files of a prize cannot be sent, or are not what a server sends.
#[derive(Debug, thiserror::Error)]
pub enum PrizeFilesError {
    /// They take too much room.
    #[error("the files of a prize take {length} bytes, and at most {longest} are allowed")]
    TooLong {
        /// Their number of bytes.
        length: usize,
        /// The most that are allowed.
        longest: usize,
    },
    /// They cannot be unpacked, or take too much room once they are.
    #[error("the files of a prize cannot be unpacked")]
    Packing,
    /// What is unpacked is not a list of files.
    #[error("the files of a prize cannot be read")]
    Unreadable(#[source] postcard::Error),
    /// A name leads out of the mod.
    #[error("`{name}` is not the name of a file of a mod")]
    Name {
        /// The name.
        name: String,
    },
}

impl PrizeFiles {
    /// Most bytes that a server sends.
    pub const LONGEST_PACKED: usize = 32 * 1024 * 1024;
    /// Most bytes once they are unpacked.
    pub const LONGEST: usize = 128 * 1024 * 1024;

    /// Packs the files, the same ones always giving the same bytes.
    ///
    /// # Errors
    /// Fails when they take too much room or when a name leads out of the mod.
    pub fn pack(&self) -> Result<Vec<u8>, PrizeFilesError> {
        self.check()?;
        let bytes = postcard::to_allocvec(&self.0).map_err(PrizeFilesError::Unreadable)?;
        check_length(bytes.len(), Self::LONGEST)?;
        let packed = compress_to_vec_zlib(&bytes, CompressionLevel::DefaultCompression as u8);
        check_length(packed.len(), Self::LONGEST_PACKED)?;
        Ok(packed)
    }

    /// The files that a server has packed.
    ///
    /// # Errors
    /// Fails when they are not packed as they should be, or when a name leads out of the mod.
    pub fn unpack(packed: &[u8]) -> Result<Self, PrizeFilesError> {
        check_length(packed.len(), Self::LONGEST_PACKED)?;
        let bytes = decompress_to_vec_zlib_with_limit(packed, Self::LONGEST);
        let bytes = bytes.map_err(|_| PrizeFilesError::Packing)?;
        let files = Self(postcard::from_bytes(&bytes).map_err(PrizeFilesError::Unreadable)?);
        files.check()?;
        Ok(files)
    }

    fn check(&self) -> Result<(), PrizeFilesError> {
        match self.0.keys().find(|name| !is_inside(name)) {
            Some(name) => Err(PrizeFilesError::Name { name: name.clone() }),
            None => Ok(()),
        }
    }
}

const fn check_length(length: usize, longest: usize) -> Result<(), PrizeFilesError> {
    if length > longest {
        return Err(PrizeFilesError::TooLong { length, longest });
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn files(names: &[&str]) -> PrizeFiles {
        PrizeFiles(
            names
                .iter()
                .map(|name| ((*name).to_owned(), name.as_bytes().repeat(9)))
                .collect(),
        )
    }

    #[test]
    fn the_files_of_a_prize_come_as_they_are() {
        let own = files(&["mod.toml", "content/borgs/star.toml", "assets/star.glb"]);
        let packed = own.pack().expect("few files");
        assert_eq!(packed, own.pack().expect("the same files"));
        assert_eq!(PrizeFiles::unpack(&packed).expect("the same files"), own);
        assert!(matches!(
            PrizeFiles::unpack(&packed[1..]),
            Err(PrizeFilesError::Packing)
        ));
    }

    #[test]
    fn no_file_goes_out_of_its_mod() {
        for name in [
            "",
            "../mod.toml",
            "/mod.toml",
            "C:/mod.toml",
            "content\\mod.toml",
            "content/../../a",
        ] {
            assert!(
                matches!(files(&[name]).pack(), Err(PrizeFilesError::Name { .. })),
                "{name}"
            );
        }
        let packed = postcard::to_allocvec(&files(&["../a"]).0).expect("a list");
        let packed = compress_to_vec_zlib(&packed, 1);
        assert!(matches!(
            PrizeFiles::unpack(&packed),
            Err(PrizeFilesError::Name { .. })
        ));
    }
}
