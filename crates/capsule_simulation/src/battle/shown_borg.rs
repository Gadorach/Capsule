use std::collections::BTreeMap;
use std::sync::Arc;

use capsule_model::scene::PieceAnimation;
use capsule_model::skeleton::Pose;
use glam::{Affine3A, Vec3, Vec3Swizzles};

use super::{BattleError, BattleRules, BattleUnit, Ground, UnitOrders, UnitSpawn};
use crate::angle::Heading;
use crate::arena::{Arena, ArenaSurfaces};
use crate::unit::{PartSurface, UnitId, UnitPose, UnitProfile};

/// A borg that is only looked at: a unit alone on a floor without end, which only plays what it is asked for.
///
/// What it holds and all that its routines do is what a battle would show.
#[derive(Debug)]
pub struct ShownBorg {
    rules: Arc<BattleRules>,
    arena: Arena,
    unit: BattleUnit,
    /// The movement of its own that each part of its model can play, by the number of the part.
    movements: BTreeMap<usize, PieceAnimation>,
    /// The parts that play theirs.
    surfaces: Vec<PartSurface>,
}

impl ShownBorg {
    /// A borg of a colour that plays the clip or the sequence of a name.
    ///
    /// # Errors
    /// Fails when nothing tells what the borg has in this colour, or when a script fails.
    pub fn new(
        rules: Arc<BattleRules>,
        profile: Arc<UnitProfile>,
        colour: &str,
        movement: &str,
    ) -> Result<Self, BattleError> {
        let spawn = UnitSpawn {
            profile,
            colour: colour.to_owned(),
            level: 0,
            team: 0,
            mind: None,
            stand_in: None,
            orders: UnitOrders::default(),
            commander: None,
            manner: 0,
            is_first: false,
            is_free: false,
            position: Vec3::ZERO,
            facing: Heading::default(),
            arrival: None,
        };
        let arena = Arena::new(ArenaSurfaces::level(rules.definition().into()));
        let unit = BattleUnit::shown(&rules, &arena, spawn, movement)?;
        let mut borg = Self {
            arena,
            rules,
            unit,
            movements: BTreeMap::new(),
            surfaces: Vec::new(),
        };
        borg.follow_surfaces();
        Ok(borg)
    }

    /// The same borg, whose model keeps these movements for its parts.
    #[must_use]
    pub fn with_movements(mut self, movements: BTreeMap<usize, PieceAnimation>) -> Self {
        self.movements = movements;
        self.follow_surfaces();
        self
    }

    /// Plays the clip or the sequence of a name, whose first frame it shows at once.
    ///
    /// # Errors
    /// Fails when a script fails.
    pub fn play(&mut self, movement: &str) -> Result<(), BattleError> {
        self.unit.show(&self.rules, &self.arena, movement)?;
        self.follow_surfaces();
        Ok(())
    }

    /// Lets a tick pass, `place` being where the first joint of its model is now, which what hangs from it feels.
    ///
    /// Only its size, its turn on the ground and its place there count, the floor always being under its feet.
    ///
    /// # Errors
    /// Fails when a script fails.
    pub fn advance(&mut self, place: Affine3A) -> Result<(), BattleError> {
        let (size, _, position) = place.to_scale_rotation_translation();
        if size.x != 0.0 {
            let own_size = self.pose().placement.matrix3.x_axis.length();
            let position = (position * own_size / size.x).with_y(0.0);
            let ahead = Vec3::from(place.matrix3.z_axis).xz();
            self.unit.stand(position, Heading::of(ahead));
        }
        let ground = Ground {
            arena: &self.arena,
            carriers: &[],
            unit: UnitId(0),
        };
        self.unit.advance(&self.rules, &ground, &BTreeMap::new(), None)?;
        self.follow_surfaces();
        Ok(())
    }

    /// The unit.
    #[must_use]
    pub const fn unit(&self) -> &BattleUnit {
        &self.unit
    }

    /// Everything it shows, where a battle would put it.
    #[must_use]
    pub const fn pose(&self) -> &UnitPose {
        self.unit.pose()
    }

    /// Its joints when `place` is what puts its model somewhere.
    #[must_use]
    pub fn placed(&self, place: Affine3A) -> Pose {
        let pose = self.pose();
        pose.pose.clone().placed(place * pose.placement.inverse())
    }

    /// The movement of its own that each part of its model can play, by the number of the part.
    #[must_use]
    pub const fn movements(&self) -> &BTreeMap<usize, PieceAnimation> {
        &self.movements
    }

    /// How far its parts are in these movements.
    #[must_use]
    pub fn surfaces(&self) -> &[PartSurface] {
        &self.surfaces
    }

    fn follow_surfaces(&mut self) {
        self.surfaces = PartSurface::all_after(&self.surfaces, self.unit.pose(), &self.movements);
    }
}
