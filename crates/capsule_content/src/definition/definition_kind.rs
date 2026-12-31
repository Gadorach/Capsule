use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Serialize};
use thiserror::Error;

/// A family of definitions, stored in a folder of its own.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
#[non_exhaustive]
pub enum DefinitionKind {
    /// A robot the player can control.
    Borg,
    /// What the borgs have at the levels that no battle gives them.
    StrayLevels,
    /// A place to fight in.
    Stage,
    /// What a borg is weak or resistant to.
    Affinity,
    /// Something a unit does until a condition makes it do something else.
    Action,
    /// The rules of a battle.
    Rules,
    /// How the camera follows a unit.
    Camera,
    /// Ways the camera shows for a moment what a unit does.
    CameraShots,
    /// A change of the lights of a battle that does not last.
    LightFade,
    /// A colour added to a unit, which changes with time.
    Glow,
    /// Colours of a model that become others.
    Dye,
    /// Pictures of a file that others take the place of.
    Repaint,
    /// Pictures of the borgs, made from their models, that take the place of their icons.
    Portrait,
    /// Pieces that a screen shows otherwise than its script tells.
    Retouch,
    /// How names are written when the game has no picture of them.
    Lettering,
    /// How the machine plays a unit.
    Mind,
    /// What a projectile does besides flying.
    Behaviour,
    /// What a borg does besides its actions.
    Routine,
    /// A spot of colour, such as a glow or a shadow.
    Effect,
    /// Texts of the interface.
    Text,
    /// A screen of the game, such as the title or a menu.
    Screen,
    /// Functions several screens share.
    Script,
    /// A battle of the campaign.
    Mission,
    /// A scene of the campaign that needs no battle.
    Event,
    /// Someone who leads borgs.
    Commander,
    /// Borgs one of which is drawn.
    Group,
    /// Colours of the letters.
    Palette,
    /// Values only the scripts understand.
    Table,
    /// A piece of music.
    Music,
    /// Pieces of music that a screen plays instead of those its script asks for.
    Soundtrack,
    /// A recorded piece that plays once over the music.
    Jingle,
    /// The voice of someone.
    Voice,
    /// A short sound.
    Sound,
    /// A film.
    Film,
    /// Something that stands on a stage and can be broken.
    Obstacle,
    /// Something the game has in itself without letting the player reach it.
    Addition,
    /// The picture of the game.
    Picture,
    /// What others see of the game while it runs.
    Presence,
    /// Where the players of several computers find each other.
    Service,
    /// How the editor shows other definitions.
    Form,
}

/// No kind of definitions has this name.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[error("`{name}` is not a kind of definition")]
pub struct UnknownDefinitionKind {
    /// The name.
    pub name: String,
}

impl DefinitionKind {
    /// Every kind.
    pub const ALL: [Self; 40] = [
        Self::Borg,
        Self::StrayLevels,
        Self::Stage,
        Self::Affinity,
        Self::Action,
        Self::Rules,
        Self::Camera,
        Self::CameraShots,
        Self::LightFade,
        Self::Glow,
        Self::Dye,
        Self::Repaint,
        Self::Portrait,
        Self::Retouch,
        Self::Lettering,
        Self::Mind,
        Self::Behaviour,
        Self::Routine,
        Self::Effect,
        Self::Text,
        Self::Screen,
        Self::Script,
        Self::Mission,
        Self::Event,
        Self::Commander,
        Self::Group,
        Self::Palette,
        Self::Table,
        Self::Music,
        Self::Soundtrack,
        Self::Jingle,
        Self::Voice,
        Self::Sound,
        Self::Film,
        Self::Obstacle,
        Self::Addition,
        Self::Picture,
        Self::Presence,
        Self::Service,
        Self::Form,
    ];

    /// Folder that holds the definitions of this kind.
    #[must_use]
    pub const fn folder(self) -> &'static str {
        match self {
            Self::Borg => "borgs",
            Self::StrayLevels => "stray_levels",
            Self::Stage => "stages",
            Self::Affinity => "affinities",
            Self::Action => "actions",
            Self::Rules => "rules",
            Self::Camera => "cameras",
            Self::CameraShots => "camera_shots",
            Self::LightFade => "light_fades",
            Self::Glow => "glows",
            Self::Dye => "dyes",
            Self::Repaint => "repaints",
            Self::Portrait => "portraits",
            Self::Retouch => "retouches",
            Self::Lettering => "letterings",
            Self::Mind => "minds",
            Self::Behaviour => "behaviours",
            Self::Routine => "routines",
            Self::Effect => "effects",
            Self::Text => "texts",
            Self::Screen => "screens",
            Self::Script => "scripts",
            Self::Mission => "missions",
            Self::Event => "events",
            Self::Commander => "commanders",
            Self::Group => "groups",
            Self::Palette => "palettes",
            Self::Table => "tables",
            Self::Music => "musics",
            Self::Soundtrack => "soundtracks",
            Self::Jingle => "jingles",
            Self::Voice => "voices",
            Self::Sound => "sounds",
            Self::Film => "films",
            Self::Obstacle => "obstacles",
            Self::Addition => "additions",
            Self::Picture => "pictures",
            Self::Presence => "presences",
            Self::Service => "services",
            Self::Form => "forms",
        }
    }
}

impl FromStr for DefinitionKind {
    type Err = UnknownDefinitionKind;

    fn from_str(name: &str) -> Result<Self, UnknownDefinitionKind> {
        let kind = Self::ALL.into_iter().find(|kind| kind.folder() == name);
        kind.ok_or_else(|| UnknownDefinitionKind {
            name: name.to_owned(),
        })
    }
}

impl TryFrom<String> for DefinitionKind {
    type Error = UnknownDefinitionKind;

    fn try_from(name: String) -> Result<Self, UnknownDefinitionKind> {
        name.parse()
    }
}

impl From<DefinitionKind> for String {
    fn from(kind: DefinitionKind) -> Self {
        kind.folder().to_owned()
    }
}

impl fmt::Display for DefinitionKind {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.folder())
    }
}
