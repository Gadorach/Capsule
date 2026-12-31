use serde::Deserialize;

use super::LookColour;

/// What is taken of the look of the menus on the whole window.
#[derive(Debug, Clone, Deserialize)]
pub struct WindowLook {
    /// Positions of the shapes in their file.
    pub shapes: ShapePlaces,
    /// The colours.
    pub colours: LookColours,
    /// What is over a page.
    pub header: HeaderLook,
    /// The gears behind the pages.
    pub backdrop: Vec<BackdropLook>,
    /// What the lines of a page are on.
    pub panel: PanelLook,
    /// A line.
    pub line: LineLook,
    /// What shows the chosen line.
    pub bar: BarLook,
}

/// Positions of the shapes in their file.
#[derive(Debug, Clone, Copy, Deserialize)]
pub struct ShapePlaces {
    /// A gear.
    pub gear: usize,
    /// The cross of a screw.
    pub cross: usize,
}

/// The colours, by the names that the table gives them.
#[derive(Debug, Clone, Copy, Deserialize)]
pub struct LookColours {
    pub back: LookColour,
    pub deep: LookColour,
    pub gear: LookColour,
    pub rule: LookColour,
    pub edge: LookColour,
    pub panel: LookColour,
    pub well: LookColour,
    pub bar: LookColour,
    pub sun: LookColour,
    pub orange: LookColour,
    pub leaf: LookColour,
    pub moss: LookColour,
    pub ink: LookColour,
    pub light: LookColour,
    pub dim: LookColour,
    pub faint: LookColour,
    pub steel: LookColour,
    pub paper: LookColour,
}

/// What is over a page.
#[derive(Debug, Clone, Copy, Deserialize)]
pub struct HeaderLook {
    /// Its height.
    pub height: f32,
    /// Room on its sides.
    pub margin: f32,
    /// What turns there.
    pub emblem: EmblemLook,
    /// The name of the page.
    pub title: TitleLook,
}

/// What turns beside the name of a page.
#[derive(Debug, Clone, Copy, Deserialize)]
pub struct EmblemLook {
    /// Its radius.
    pub size: f32,
    /// Degrees it turns by at each tick, around the three axes.
    pub turn: [f32; 3],
}

/// The name of a page.
#[derive(Debug, Clone, Copy, Deserialize)]
pub struct TitleLook {
    /// How far from the emblem's side it begins.
    pub side: f32,
}

/// A gear behind the pages.
#[derive(Debug, Clone, Copy, Deserialize)]
pub struct BackdropLook {
    /// Corner of the window, `1` being the right and the top.
    pub corner: [f32; 2],
    /// Its place from there, going up.
    pub place: [f32; 2],
    /// Its radius.
    pub size: f32,
    /// First angles around the three axes, in degrees.
    pub lean: [f32; 3],
    /// Degrees it turns by at each tick.
    pub turn: [f32; 3],
}

/// What the lines of a page are on.
#[derive(Debug, Clone, Copy, Deserialize)]
pub struct PanelLook {
    /// Its width.
    pub width: f32,
    /// Room around it.
    pub margin: f32,
    /// Room between it and its lines.
    pub inside: f32,
    /// How round its corners are.
    pub round: f32,
    /// Width of the line around it.
    pub edge: f32,
    /// Radius of the screws of its corners.
    pub screw: f32,
    /// How the crosses of the screws are turned, in degrees.
    pub leaning: f32,
    /// Height of a line.
    pub step: f32,
    /// The least it has when there are many.
    pub least_step: f32,
    /// Room of a list that goes on, on its right.
    pub rail: f32,
}

/// A line.
#[derive(Debug, Clone, Copy, Deserialize)]
pub struct LineLook {
    /// How far its name is from the side of the panel.
    pub side: f32,
    /// What is after its name.
    pub note: NoteLook,
    /// Width of what is chosen.
    pub room: f32,
    /// Height of what is chosen.
    pub height: f32,
    /// How far what is chosen is from the side of the panel.
    pub end: f32,
    /// Room around the chosen one of two choices.
    pub inside: f32,
}

/// What is after the name of a line.
#[derive(Debug, Clone, Copy, Deserialize)]
pub struct NoteLook {
    /// Room before it.
    pub gap: f32,
}

/// What shows the chosen line.
#[derive(Debug, Clone, Copy, Deserialize)]
pub struct BarLook {
    /// Room on its sides.
    pub margin: f32,
    /// Room between it and the next line.
    pub gap: f32,
    /// Its screw.
    pub screw: BarScrewLook,
}

/// The screw of what shows the chosen line.
#[derive(Debug, Clone, Copy, Deserialize)]
pub struct BarScrewLook {
    /// Its radius.
    pub size: f32,
    /// How far from the side of the panel it is.
    pub side: f32,
    /// Degrees it turns by at each tick.
    pub turn: f32,
}
