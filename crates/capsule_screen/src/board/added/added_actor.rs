use std::mem;
use std::sync::Arc;

use capsule_content::definition::common::LocalisedText;
use capsule_content::definition::contents::{AddedPiece, ShownThing};
use capsule_model::scene::SceneFile;
use capsule_simulation::battle::ShownBorg;
use glam::{Vec2, Vec3};

use super::ContentsError;
use crate::board::{Actor, ModelSource, OwnFitting, Shared};
use crate::shelf::{BorgOnShow, SceneShelf, ShelfError};

/// Frames a movement goes on by at each tick.
const MOVEMENT_SPEED: f32 = 1.0;

/// A piece of the contents of a screen, on the screen.
#[derive(Debug, Clone)]
pub struct AddedActor {
    /// What it is.
    pub(super) piece: AddedPiece,
    /// What shows it.
    pub(super) actor: Shared<Actor>,
    /// Where it has been put along with the piece it follows, if it has been.
    along: Option<Vec3>,
}

impl AddedActor {
    /// Makes what shows a piece of a name.
    ///
    /// # Errors
    /// Fails when what it shows does not exist or cannot be read.
    pub(super) fn new(name: &str, piece: &AddedPiece, shelf: &SceneShelf) -> Result<Self, ContentsError> {
        let mut actor = made(name, &piece.shows, shelf)?;
        place(&mut actor, piece);
        Ok(Self {
            piece: piece.clone(),
            actor: Shared::new(actor),
            along: None,
        })
    }

    /// What it is.
    #[must_use]
    pub const fn piece(&self) -> &AddedPiece {
        &self.piece
    }

    /// What shows it.
    #[must_use]
    pub const fn actor(&self) -> &Shared<Actor> {
        &self.actor
    }

    /// Becomes another piece that shows the same thing, where its movement is.
    pub(super) fn change(&mut self, piece: &AddedPiece) {
        place(&mut self.actor.lock(), piece);
        self.piece = piece.clone();
        self.along = None;
    }

    /// Goes along with the piece it follows, whose place is `origin`, unless it is there already.
    ///
    /// It is where it is told to be when it follows nothing.
    pub(super) fn go_along(&mut self, origin: Option<Vec3>) {
        let told = self.piece.place.map(Vec3::from);
        let along = origin.map(|origin| origin + told.unwrap_or_default());
        if mem::replace(&mut self.along, along) != along {
            self.actor.lock().translation = along.or(told);
        }
    }
}

/// What shows something, as its file has it.
fn made(name: &str, shows: &ShownThing, shelf: &SceneShelf) -> Result<Actor, ContentsError> {
    let failure = |source: ShelfError| ContentsError::Piece {
        piece: name.to_owned(),
        source: Box::new(source),
    };
    let written = |words: &LocalisedText| {
        let languages = shelf.library().languages.iter().map(String::as_str);
        words.in_languages(languages).unwrap_or_default().to_owned()
    };
    let (source, scene, piece, borg): (ModelSource, Arc<SceneFile>, usize, Option<ShownBorg>) = match shows {
        ShownThing::Piece(asked) => {
            let scene = shelf.scene(&asked.scene).map_err(failure)?;
            if asked.piece >= scene.pieces.len() {
                return Err(ContentsError::MissingPiece {
                    piece: name.to_owned(),
                    asked: Box::new(asked.clone()),
                    count: scene.pieces.len(),
                });
            }
            (asked.scene.clone().into(), scene, asked.piece, None)
        }
        ShownThing::Picture(asset) => {
            let (source, scene) = shelf.picture(asset).map_err(failure)?;
            (source, scene, 0, None)
        }
        ShownThing::Text { style, words } => {
            let (source, scene) = shelf.lettering(style, &written(words)).map_err(failure)?;
            (source, scene, 0, None)
        }
        ShownThing::Ring(ring) => {
            let made = shelf.ring(&ring.style, &written(&ring.words), ring.shape());
            let (source, scene) = made.map_err(failure)?;
            (source, scene, 0, None)
        }
        ShownThing::Borg {
            borg,
            colour,
            movement,
            rules,
        } => {
            let borg = BorgOnShow {
                borg: borg.clone(),
                colour: colour.clone(),
                movement: movement.clone(),
                movement_of: None,
                rules: rules.clone(),
            };
            let (source, scene, shown) = shelf.borg(&borg).map_err(failure)?;
            (source, scene, 0, Some(shown))
        }
    };
    let mut actor = Actor::new(source, scene, piece);
    actor.borg = borg.map(Shared::new);
    Ok(actor)
}

/// Puts what shows a piece where the piece is told to be, with its look.
fn place(actor: &mut Actor, piece: &AddedPiece) {
    actor.translation = piece.place.map(Vec3::from);
    actor.rotation = piece.turn.map(Vec3::from);
    actor.scale = piece.size.map(Vec3::from);
    actor.colour = piece.colour.into();
    actor.opacity = piece.opacity;
    actor.is_visible = !piece.is_hidden;
    if actor.animation != piece.movement {
        actor.animation = piece.movement;
        actor.frame = 0.0;
        actor.speed = piece.movement.map_or(0.0, |_| MOVEMENT_SPEED);
        actor.repeats = piece.movement.is_some();
    }
    actor.fitting = OwnFitting {
        filling: piece.fit,
        hold: piece.hold.map(Vec2::from),
        ..OwnFitting::AS_ITS_LAYER
    };
}
