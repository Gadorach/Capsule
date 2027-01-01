use std::collections::BTreeMap;

use capsule_script::convert::{number, truth};
use glam::{EulerRot, Quat, Vec3};
use rhai::{Dynamic, Map};

/// Fields of a piece for the scripts.
const IS_HIDDEN: &str = "is_hidden";
const POSITION: &str = "position";
const TURN: &str = "turn";
const STRETCH: &str = "stretch";
const FRAME: &str = "frame";
const EXPECTED: &str =
    "tables by the name of the piece, with an is_hidden, a position, a turn, a stretch and a frame";

/// How a piece of a projectile looks besides its definition.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct PieceState {
    /// Whether it is not seen.
    pub(super) is_hidden: bool,
    /// Where it is in the world, whichever way the projectile goes, or nothing to be with it.
    pub(super) place: Option<Vec3>,
    /// Angles it has turned by around its own axes, in degrees.
    /// The one around Z comes first, then the one around X.
    pub(super) turn: Vec3,
    /// What its size is multiplied by along its own axes.
    pub(super) stretch: Vec3,
    /// Moment of its colours, or nothing for the one of its definition.
    pub(super) moment: Option<f32>,
}

impl Default for PieceState {
    fn default() -> Self {
        Self {
            is_hidden: false,
            place: None,
            turn: Vec3::ZERO,
            stretch: Vec3::ONE,
            moment: None,
        }
    }
}

impl PieceState {
    /// How it is turned.
    pub(super) fn rotation(&self) -> Quat {
        let turn = self.turn;
        Quat::from_euler(
            EulerRot::YXZ,
            turn.y.to_radians(),
            turn.x.to_radians(),
            turn.z.to_radians(),
        )
    }

    fn asked(value: Dynamic) -> Option<Self> {
        let asked: Map = value.try_cast()?;
        let vector = |field| match asked.get(field) {
            Some(value) => value.clone().try_cast::<Vec3>().map(Some),
            None => Some(None),
        };
        let usual = Self::default();
        Some(Self {
            is_hidden: asked.get(IS_HIDDEN).map_or(Ok(false), truth).ok()?,
            place: vector(POSITION)?,
            turn: vector(TURN)?.unwrap_or(usual.turn),
            stretch: vector(STRETCH)?.unwrap_or(usual.stretch),
            moment: asked.get(FRAME).map(number).transpose().ok()?,
        })
    }
}

/// How the pieces of a projectile look, by name, those it does not name being as their definitions say.
#[derive(Debug, Clone, PartialEq, Default)]
pub(super) struct PieceStates(BTreeMap<String, PieceState>);

impl PieceStates {
    /// Equivalent to assigning just the main piece's colour frame.
    pub(super) fn set_main_frame(&mut self, frame: f32) {
        let piece = PieceState {
            moment: Some(frame),
            ..Default::default()
        };
        if self.0.len() == 1
            && let Some(current) = self.0.get_mut("piece")
        {
            *current = piece;
        } else {
            self.0.clear();
            self.0.insert("piece".to_owned(), piece);
        }
    }

    /// What a script asks for.
    pub(super) fn asked(value: Dynamic) -> Result<Self, &'static str> {
        let asked: Map = value.try_cast().ok_or(EXPECTED)?;
        let states = asked
            .into_iter()
            .map(|(name, piece)| Some((name.to_string(), PieceState::asked(piece)?)));
        states.collect::<Option<_>>().map(Self).ok_or(EXPECTED)
    }

    /// How a piece looks on the way from how it was, `share` going from 0 to 1.
    pub(super) fn between(&self, previous: &Self, name: &str, share: f32) -> PieceState {
        let next = self.0.get(name).copied().unwrap_or_default();
        // What has just appeared was nowhere before.
        let Some(before) = previous.0.get(name).filter(|before| !before.is_hidden) else {
            return next;
        };
        PieceState {
            place: next.place.map(|place| {
                let before = before.place.unwrap_or(place);
                before.lerp(place, share)
            }),
            turn: before.turn.lerp(next.turn, share),
            stretch: before.stretch.lerp(next.stretch, share),
            moment: next.moment.map(|moment| {
                let before = before.moment.unwrap_or(moment);
                before + (moment - before) * share
            }),
            ..next
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn states(script: &str) -> Result<PieceStates, &'static str> {
        let mut engine = rhai::Engine::new();
        engine.register_fn("vector", |x: f32, y: f32, z: f32| Vec3::new(x, y, z));
        PieceStates::asked(engine.eval(script).expect("a valid script"))
    }

    #[test]
    fn a_piece_without_table_is_as_its_definition_says() {
        let asked =
            states("#{ mark: #{ position: vector(1.0, 2.0, 3.0), frame: 0.5 } }").expect("valid tables");
        let alone = PieceStates::default();
        assert_eq!(asked.between(&alone, "piece", 1.0), PieceState::default());
        let mark = asked.between(&alone, "mark", 0.0);
        assert_eq!(
            (mark.place, mark.moment),
            (Some(Vec3::new(1.0, 2.0, 3.0)), Some(0.5))
        );
    }

    #[test]
    fn a_piece_goes_from_one_tick_to_the_next_one_unless_it_was_hidden() {
        let turned = states("#{ piece: #{ turn: vector(0.0, 0.0, 20.0) } }").expect("valid tables");
        let hidden = states("#{ piece: #{ is_hidden: true } }").expect("valid tables");
        let turn = |previous| turned.between(previous, "piece", 0.5).turn.z;
        let still = states("#{ piece: #{} }").expect("valid tables");
        assert_eq!((turn(&still), turn(&hidden)), (10.0, 20.0));
        assert!(hidden.between(&turned, "piece", 0.5).is_hidden);
    }

    #[test]
    fn something_else_than_tables_is_refused() {
        assert_eq!(states("1"), Err(EXPECTED));
        assert_eq!(states("#{ piece: #{ turn: 1 } }"), Err(EXPECTED));
    }
}
