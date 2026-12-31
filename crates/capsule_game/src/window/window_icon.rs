use std::path::Path;

use anyhow::Context as _;
use winit::window::Icon;

/// Reads the picture of a window.
///
/// # Errors
/// Fails when the file is missing or is not a picture.
pub fn read_icon(path: &Path) -> anyhow::Result<Icon> {
    let picture = image::open(path).with_context(|| format!("cannot read {}", path.display()))?;
    let picture = picture.into_rgba8();
    let (width, height) = picture.dimensions();
    Ok(Icon::from_rgba(picture.into_raw(), width, height)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_game_ships_the_picture_of_its_window() {
        let assets = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content/assets");
        assert!(read_icon(&assets.join("icon.png")).is_ok());
        assert!(read_icon(&assets.join("missing.png")).is_err());
    }
}
