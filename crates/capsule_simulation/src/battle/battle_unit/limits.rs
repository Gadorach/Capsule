use capsule_content::definition::WedgeDefinition;
use capsule_content::definition::borg::combat::Volume;
use glam::Vec3;

use super::BattleUnit;
use crate::arena::{Arena, FloorSearch, StageSphere};
use crate::battle::stage_limits::KeptBody;
use crate::contact::ConvexVolume;
use crate::unit::{UnitPose, UnitState};

/// What the stage and what stands on it do to a unit.
impl BattleUnit {
    /// Whether the obstacles and the other bodies keep it out.
    pub(in crate::battle) fn is_solid(&self) -> bool {
        self.is_there() && !self.state().layers().any(|layer| layer.is_passing)
    }

    /// Whether the walls and the ceilings keep it in the stage.
    pub(in crate::battle) fn is_walled(&self) -> bool {
        self.is_there() && !self.state().layers().any(|layer| layer.passes_walls)
    }

    /// Whether it has a body of its own on the stage.
    fn is_there(&self) -> bool {
        !self.state().is_gone && !self.state().is_carried
    }

    /// What the obstacles keep out.
    ///
    /// A sphere that goes lower than the one at its feet is left out.
    pub(in crate::battle) fn wall_volumes(&self) -> Vec<ConvexVolume> {
        let volumes = self.kept_out().map(|volume| self.placed(volume, &self.pose));
        volumes.filter(|volume| !self.is_low(volume)).collect()
    }

    /// The spheres that the walls and the ceilings keep out.
    pub(in crate::battle) fn stage_spheres(&self) -> Vec<StageSphere> {
        let last_pose = if self.is_still {
            &self.pose
        } else {
            &self.previous_pose
        };
        let spheres = self.kept_out().filter_map(|volume| {
            let now = self.placed(volume, &self.pose);
            let (centre, radius) = now.sphere().filter(|_| !self.is_low(&now))?;
            let (last, _) = self.placed(volume, last_pose).sphere()?;
            Some(StageSphere { last, centre, radius })
        });
        spheres.collect()
    }

    /// Moves the unit as the walls and the ceilings push it.
    pub(in crate::battle) fn lean_on_stage(&mut self, movement: Vec3) {
        self.push(movement);
        self.scope.unit_mut().crowding += movement;
    }

    /// Puts the unit back on what it stands on when something has pushed it, and tells how far that raises it.
    ///
    /// It stands on something else than the stage at the height `perch`, if it does.
    pub(in crate::battle) fn raise(&mut self, arena: &Arena, perch: Option<f32>) -> f32 {
        if !self.is_displaced {
            return 0.0;
        }
        let UnitState {
            position: place,
            feet_lift: lift,
            ..
        } = *self.state();
        let body = self.body();
        let last_feet = self.last_feet();
        let search = FloorSearch {
            place,
            reach: body.height,
            feet: last_feet,
            descent: (last_feet - lift - place.y).max(0.0),
        };
        let floor = || {
            let footing = body.footing();
            let platform = footing
                .and_then(|footing| Some(arena.platform_under(place.x, place.z, last_feet)? + footing));
            let floor = arena.floor_for(search).height;
            platform.map_or(floor, |platform| platform.max(floor)) - lift
        };
        let rise = (perch.unwrap_or_else(floor) - place.y).max(0.0);
        self.push(Vec3::Y * rise);
        rise
    }

    /// The ceiling over the place where its feet were a tick ago.
    pub(in crate::battle) fn ceiling(&self, arena: &Arena) -> f32 {
        let place = self.state().position;
        arena.ceiling_at(place.x, place.z, self.last_feet())
    }

    /// Makes the unit smaller, keeping a share of its size: nothing counts as having pushed it then.
    pub(in crate::battle) fn shrink(&mut self, share: f32) {
        if share >= 1.0 {
            return;
        }
        let state = self.scope.unit_mut();
        state.size *= share;
        state.crowding = Vec3::ZERO;
        std::sync::Arc::make_mut(&mut self.pose).resize(state.position, share);
    }

    /// Keeps the unit between the sides of the stage, and notes what this one has done to it in this tick.
    pub(in crate::battle) fn end_movement(&mut self, arena: &Arena, body: &KeptBody, wedge: WedgeDefinition) {
        if self.state().is_carried {
            return;
        }
        let state = self.scope.unit_mut();
        state.touches_wall = body.touches_wall;
        state.touches_ceiling = body.touches_ceiling;
        let lift = state.crowding.normalize_or_zero().y;
        state.is_wedged = body.wall_pushes >= wedge.pushes && lift >= wedge.lift;
        let place = state.position;
        if let Some(rebound) = arena.rebound(place, state.heading) {
            state.rebound = Some(rebound);
            self.push(arena.inside(place) - place);
            self.raise(arena, None);
        }
        if !self.is_held && !self.is_still {
            let movement = self.movement();
            self.scope.unit_mut().last_movement = movement;
        }
        self.is_displaced = false;
    }

    /// Where it has gone until now in this tick, whatever has moved it.
    pub(in crate::battle) fn movement(&self) -> Vec3 {
        self.state().position - self.previous_place
    }

    /// Where it went in the tick before, whatever moved it.
    pub(in crate::battle) fn last_movement(&self) -> Vec3 {
        self.previous_place - self.earlier_place
    }

    /// How high its feet were a tick ago, or are while it stands still.
    pub(super) fn last_feet(&self) -> f32 {
        if self.is_still {
            self.state().feet().y
        } else {
            self.previous_feet
        }
    }

    /// The parts of its body, and those of what it does, that the walls, the ceilings and the obstacles keep out.
    fn kept_out(&self) -> impl Iterator<Item = &Volume> {
        let solids = self.solids().filter(|solid| solid.is_kept_out);
        let body = self.profile().borg.wall_volumes.iter();
        body.chain(solids.map(|solid| &solid.volume))
    }

    fn placed(&self, volume: &Volume, pose: &UnitPose) -> ConvexVolume {
        ConvexVolume::new(volume, &pose.volume_axes(volume.joint), self.state().size)
    }

    /// Whether a sphere of its body goes lower than the one at its feet.
    fn is_low(&self, volume: &ConvexVolume) -> bool {
        let sole = self
            .body()
            .foothold()
            .map(|foothold| self.state().feet().y - foothold);
        let bottom = volume.sphere().map(|(centre, radius)| centre.y - radius);
        bottom.zip(sole).is_some_and(|(bottom, sole)| bottom < sole)
    }
}
