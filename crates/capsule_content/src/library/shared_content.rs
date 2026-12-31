/// How the content is read for a game that several computers play, whose players may not have the same texts nor the same disc.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SharedContent {
    /// Edition of the game whose rules everybody has, what a disc only has by accident being left out.
    pub edition: String,
    /// Letters that every text counts for while it is written little by little.
    pub text_length: usize,
}
