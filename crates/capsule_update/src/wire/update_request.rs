use capsule_network::message::WireMessage;
use serde::{Deserialize, Serialize};

use super::WantedFile;
use crate::release::PlatformName;

/// What a copy of the game asks the server.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum UpdateRequest {
    /// The packed list of the last release for a kind of computer, which comes after its length.
    ///
    /// It has no bytes when there is no such release.
    Release(PlatformName),
    /// The packed bytes of some files, one after the other in the order they are asked for.
    ///
    /// The answer ends early when the server does not have one of them any more.
    Files(Vec<WantedFile>),
}

impl WireMessage for UpdateRequest {
    const LONGEST: usize = 1024 * 1024;
}

#[cfg(test)]
mod tests {
    use capsule_network::message::{read, written};

    use super::*;
    use crate::release::FileDigest;

    #[test]
    fn a_request_never_changes_its_shape() {
        let platform = "windows-x86_64".parse().expect("a platform");
        let release = written(&UpdateRequest::Release(platform)).expect("a request");
        assert_eq!(release, b"\x00\x0ewindows-x86_64");
        let file = WantedFile {
            digest: FileDigest::of(b"file"),
            from: 300,
        };
        let files = UpdateRequest::Files(vec![file]);
        let bytes = written(&files).expect("a request");
        assert_eq!(
            (bytes.len(), &bytes[..2], &bytes[34..]),
            (36, &[1, 1][..], &[0xac, 2][..])
        );
        assert_eq!(read::<UpdateRequest>(&bytes).expect("the same request"), files);
    }
}
