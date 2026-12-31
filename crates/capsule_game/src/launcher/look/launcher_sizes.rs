use capsule_content::definition::common::DefinitionId;
use serde::Deserialize;

use super::Lettering;

/// The sizes of what comes before the game.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LauncherSizes {
    /// Least width and height of the window, whose units the other sizes are in.
    pub least: [f32; 2],
    /// Screen of the game that is behind the pages.
    pub room: DefinitionId,
    /// Seconds it takes to come.
    pub appearance: f32,
    /// Ticks the page takes to go away before the game comes.
    pub departure: u32,
    /// The name of the game.
    pub logo: LogoSizes,
    /// Under every page.
    pub footer: FooterSizes,
    /// The buttons of the first page.
    pub home: HomeSizes,
    /// Any button.
    pub button: ButtonSizes,
    /// Why a disc is refused.
    pub refusal: RefusalSizes,
    /// The next version.
    pub update: UpdateSizes,
    /// The mods.
    pub mods: ModsSizes,
    /// While the disc is read.
    pub waiting: WaitingSizes,
}

impl LauncherSizes {
    /// How all its words are written.
    pub fn letterings(&self) -> [&Lettering; 14] {
        [
            &self.footer.word,
            &self.home.first.word,
            &self.home.other.word,
            &self.refusal.word,
            &self.refusal.detail,
            &self.update.button.word,
            &self.update.word,
            &self.update.note,
            &self.mods.title,
            &self.mods.word,
            &self.mods.note,
            &self.mods.choice,
            &self.mods.button.word,
            &self.waiting.word,
        ]
    }
}

/// The name of the game.
#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LogoSizes {
    /// Least width and height of the picture of the game, whose units the place of the logo is in.
    pub picture: [f32; 2],
    /// Where it is in a wide window.
    pub wide: WideLogo,
    /// Where it is in a high window.
    pub high: HighLogo,
    /// Room between it and the buttons.
    pub gap: f32,
}

/// Where the name of the game is in a wide window.
#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WideLogo {
    /// Its left side.
    pub left: f32,
    /// Its top.
    pub top: f32,
    /// Its width.
    pub width: f32,
}

/// Where the name of the game is in a high window, in the middle of its width.
#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HighLogo {
    /// Its width.
    pub width: f32,
    /// Its middle, as a share of the height of the window.
    pub middle: f32,
    /// How much over it it is.
    pub over: f32,
}

/// Under every page.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FooterSizes {
    /// Its height.
    pub height: f32,
    /// Room on its sides.
    pub margin: f32,
    /// What it tells.
    pub word: Lettering,
}

/// The buttons of the first page.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HomeSizes {
    /// Room between the buttons and the sides of the window.
    pub margin: f32,
    /// Width of a button.
    pub width: f32,
    /// Room between two buttons.
    pub gap: f32,
    /// The first button.
    pub first: ButtonWords,
    /// Each of the others.
    pub other: ButtonWords,
}

/// A button that is as wide as those around it.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ButtonWords {
    /// Its height.
    pub height: f32,
    /// What it tells.
    pub word: Lettering,
}

/// A button that has a width of its own.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WideButton {
    /// Its width.
    pub width: f32,
    /// Its height.
    pub height: f32,
    /// What it tells.
    pub word: Lettering,
}

/// Any button.
#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ButtonSizes {
    /// How much it stands out.
    pub depth: f32,
    /// Width of the line around it.
    pub outline: f32,
}

/// Why a disc is refused.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RefusalSizes {
    /// Room under it.
    pub gap: f32,
    /// Room between it and its words.
    pub inside: f32,
    /// How round its corners are.
    pub round: f32,
    /// How much it stands out.
    pub depth: f32,
    /// The reason.
    pub word: Lettering,
    /// What it is about.
    pub detail: Lettering,
    /// Most lines of what it is about.
    pub rows: usize,
    /// Height of one of them, as a share of the one of its letters.
    pub line: f32,
}

/// The next version.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UpdateSizes {
    /// Room over it.
    pub gap: f32,
    /// Its height.
    pub height: f32,
    /// Room between it and what it has.
    pub inside: f32,
    /// Its button.
    pub button: ButtonWords,
    /// Its number.
    pub word: Lettering,
    /// How large it is, or how far it is.
    pub note: Lettering,
    /// What fills while it comes.
    pub bar: ProgressSizes,
}

/// What fills while something comes.
#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProgressSizes {
    /// Its height.
    pub height: f32,
}

/// The mods.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ModsSizes {
    /// Seconds the gears take to come over the room for them.
    pub cover: f32,
    /// The name of the page.
    pub title: Lettering,
    /// The name of a mod.
    pub word: Lettering,
    /// Its version.
    pub note: Lettering,
    /// Whether it is on.
    pub choice: Lettering,
    /// The button that goes back.
    pub button: WideButton,
}

/// While the disc is read.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WaitingSizes {
    /// Radius of what turns.
    pub size: f32,
    /// Degrees it turns by at each tick.
    pub turn: f32,
    /// Room under it.
    pub gap: f32,
    /// What it tells.
    pub word: Lettering,
}
