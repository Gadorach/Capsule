#[cfg(all(feature = "system-fonts", not(target_os = "vita")))]
use fontique::{Collection, CollectionOptions};

/// The usual font of a family that is installed on the computer: its file, and its position there.
#[cfg(all(feature = "system-fonts", not(target_os = "vita")))]
#[must_use]
pub fn installed_font(family: &str) -> Option<(Vec<u8>, u32)> {
    let mut fonts = Collection::new(CollectionOptions {
        shared: false,
        system_fonts: true,
    });
    let family = fonts.family_by_name(family)?;
    let font = family.fonts().get(family.default_font_index())?;
    Some((font.load(None)?.as_ref().to_vec(), font.index()))
}

/// Without a system font service, the shelf uses bundled or disc fonts.
#[cfg(any(not(feature = "system-fonts"), target_os = "vita"))]
#[must_use]
pub fn installed_font(_family: &str) -> Option<(Vec<u8>, u32)> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_family_nobody_has_is_not_found() {
        assert!(installed_font("A family that nobody has").is_none());
    }
}
