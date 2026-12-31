use std::cell::RefCell;
use std::fs;
use std::path::PathBuf;

use capsule_content::definition::{FontSource, LetteringDefinition, LetteringFont};
use capsule_model::font::{LetterStyle, Lettering};
use capsule_screen::shelf::installed_font;
use tracing::warn;

use super::LookColour;

/// The fonts of the words, each one being read when its letters are first needed.
#[derive(Debug)]
pub struct LetterFonts {
    /// Folder of the files.
    assets: PathBuf,
    /// Those that have been looked for, with nothing for those that are not there.
    known: RefCell<Vec<(FontSource, Option<Lettering>)>>,
}

impl LetterFonts {
    /// Reads the files of the fonts in a folder.
    pub const fn new(assets: PathBuf) -> Self {
        Self {
            assets,
            known: RefCell::new(Vec::new()),
        }
    }

    /// The letters of the first font that has those of a text, or else of the first one that is there.
    ///
    /// The density is how many pixels a unit of the lettering has.
    pub fn letters(
        &self,
        definition: &LetteringDefinition,
        density: f32,
        colour: LookColour,
        text: &str,
    ) -> Option<Lettering> {
        let mut first = None;
        for font in &definition.fonts {
            let style = style(definition, font, density, colour);
            let Some(letters) = self.font(&font.source, style) else {
                continue;
            };
            if letters.has(text) {
                return Some(letters);
            }
            first.get_or_insert(letters);
        }
        first
    }

    fn font(&self, source: &FontSource, style: LetterStyle) -> Option<Lettering> {
        let mut known = self.known.borrow_mut();
        let place = known
            .iter()
            .position(|(one, _)| one == source)
            .unwrap_or_else(|| {
                known.push((source.clone(), self.read(source, style)));
                known.len() - 1
            });
        let (_, font) = &known[place];
        font.as_ref().map(|font| font.restyled(style))
    }

    fn read(&self, source: &FontSource, style: LetterStyle) -> Option<Lettering> {
        let (font, index) = match source {
            FontSource::Installed(family) => installed_font(family)?,
            FontSource::File(file) => {
                let read = fs::read(self.assets.join(file.as_str()));
                let read = read.inspect_err(|error| warn!(%file, "a font cannot be read: {error}"));
                (read.ok()?, 0)
            }
        };
        let letters = Lettering::new(font, index, style);
        letters
            .inspect_err(|error| warn!(?source, "a font cannot be used: {error}"))
            .ok()
    }
}

/// How a font is drawn for a unit to have some pixels.
fn style(
    definition: &LetteringDefinition,
    font: &LetteringFont,
    density: f32,
    colour: LookColour,
) -> LetterStyle {
    let share = density / definition.density;
    let style = definition.style(font);
    LetterStyle {
        height: style.height * share,
        weight: style.weight * share,
        spacing: style.spacing * share,
        edge: style.edge * share,
        colour: colour.into(),
        ..style
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use capsule_content::library::ContentPaths;

    use super::*;

    fn white() -> LookColour {
        LookColour::from([1.0; 3])
    }

    fn fonts() -> LetterFonts {
        let content = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content");
        LetterFonts::new(ContentPaths::assets_of(&content))
    }

    fn definition(fonts: &str) -> LetteringDefinition {
        let written =
            format!("fonts = [{fonts}]\nheight = 10.0\nedge = 1.0\ncolour = [0, 0, 0]\ndensity = 2.0");
        toml::from_str(&written).expect("a valid definition")
    }

    #[test]
    fn a_font_that_is_not_there_is_replaced_by_the_next_one() {
        let definition = definition("{ installed = 'A family that nobody has' }, { file = 'boogaloo.ttf' }");
        let fonts = fonts();
        let letters = fonts
            .letters(&definition, 3.0, white(), "CAPSULE")
            .expect("a font");
        assert!(letters.has("CAPSULE"));
        // The first font that is there writes what none of them has.
        assert!(fonts.letters(&definition, 3.0, white(), "カプセル").is_some());
        assert_eq!(fonts.known.borrow().len(), 2);
    }

    #[test]
    fn nothing_is_written_without_any_font() {
        let definition = definition("{ file = 'nothing.ttf' }, { file = 'window_shapes.glb' }");
        assert!(fonts().letters(&definition, 3.0, white(), "CAPSULE").is_none());
    }

    #[test]
    fn letters_are_as_large_as_asked() {
        let definition = definition("{ file = 'boogaloo.ttf', weight = 0.5 }");
        let style = style(&definition, &definition.fonts[0], 3.0, white());
        assert_eq!((style.height, style.weight, style.edge), (30.0, 1.5, 3.0));
        assert_eq!(style.colour, [u8::MAX; 3]);
    }
}
