//! The programs of the graphics card, checked without any card.

use std::fs;
use std::path::{Path, PathBuf};

use naga::front::wgsl;
use naga::valid::{Capabilities, ValidationFlags, Validator};

/// The shaders of a folder and of those inside it.
fn shaders(folder: &Path) -> Vec<PathBuf> {
    let entries = fs::read_dir(folder).expect("a folder");
    let paths = entries.map(|entry| entry.expect("an entry").path());
    paths
        .flat_map(|path| {
            if path.is_dir() {
                return shaders(&path);
            }
            let is_shader = path.extension().is_some_and(|extension| extension == "wgsl");
            Vec::from_iter(is_shader.then_some(path))
        })
        .collect()
}

#[test]
fn every_shader_can_be_used() {
    let shaders = shaders(&Path::new(env!("CARGO_MANIFEST_DIR")).join("src"));
    assert!(!shaders.is_empty());
    for path in shaders {
        let source = fs::read_to_string(&path).expect("a text");
        let module = wgsl::parse_str(&source)
            .unwrap_or_else(|error| panic!("{}: {}", path.display(), error.emit_to_string(&source)));
        let checked = Validator::new(ValidationFlags::all(), Capabilities::empty()).validate(&module);
        assert!(checked.is_ok(), "{}: {:?}", path.display(), checked.err());
    }
}
