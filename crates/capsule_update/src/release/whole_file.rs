use std::ffi::OsString;
use std::fs;
use std::io;
use std::path::Path;

use super::FileDigest;

/// What the name of a file that is being written ends with.
const UNFINISHED: &str = ".part";

/// Writes a file that is never seen half written, in a folder that is made if it is not there.
pub fn write_whole(path: &Path, bytes: &[u8]) -> io::Result<()> {
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder)?;
    }
    let mut unfinished = OsString::from(path);
    unfinished.push(UNFINISHED);
    fs::write(&unfinished, bytes)?;
    fs::rename(&unfinished, path)
}

/// Sums up a file, or gives nothing when it is not there.
pub fn digest_of(path: &Path) -> io::Result<Option<FileDigest>> {
    match fs::read(path) {
        Ok(bytes) => Ok(Some(FileDigest::of(&bytes))),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error),
    }
}
