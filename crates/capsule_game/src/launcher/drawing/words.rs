use egui::Pos2;

use crate::launcher::look::{Lettering, LookColour};

/// Where words are beside their place.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    /// They begin there.
    After,
    /// They are around it.
    Around,
    /// They end there.
    Before,
}

/// Some words on a line.
#[derive(Debug, Clone, Copy)]
pub struct Words<'a> {
    /// The words.
    pub text: &'a str,
    /// The middle of the height of their capitals.
    pub place: Pos2,
    /// On which side of it they are.
    pub side: Side,
    /// Their letters.
    pub lettering: &'a Lettering,
    /// Their colour.
    pub colour: LookColour,
    /// Most width they take, being smaller when they are longer.
    pub most: f32,
}

/// Some words that are to be cut into lines.
#[derive(Debug, Clone, Copy)]
pub struct Paragraph<'a> {
    /// The words.
    pub text: &'a str,
    /// Their letters.
    pub lettering: &'a Lettering,
    /// Width of a line.
    pub width: f32,
    /// Most lines, the end being left out.
    pub rows: usize,
}
