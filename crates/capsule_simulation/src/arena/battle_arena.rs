use std::fmt::{self, Formatter};
use std::sync::Arc;

use capsule_content::asset::{AssetReference, AssetSource};
use capsule_content::definition::{StageDefinition, StageReturns};
use capsule_model::collision::{CollisionMesh, CollisionTriangle};
use capsule_model::model::Model;
use capsule_model::scene::SceneFile;
use capsule_model::skeleton::Joint;
use glam::{Vec2, Vec3, Vec3Swizzles};

use super::{
    ArenaError, ArenaMargins, ArenaSurfaces, Crossing, FloorPoint, FloorSearch, Obstruction, StageSide,
    StandingDecor, StandingSolid, Surface,
};
use crate::angle::Heading;
use crate::contact::ConvexVolume;

/// What units collide with, and where they come back.
#[derive(Clone, PartialEq)]
pub struct Arena {
    pub(super) surfaces: Arc<ArenaSurfaces>,
    returns: StageReturns,
    /// What decorates the stage.
    decor: Arc<[StandingDecor]>,
    /// What stands on the stage for now.
    standing: Vec<StandingSolid>,
}

impl fmt::Debug for Arena {
    /// Writes no part of it: what stands on the stage only depends on the obstacles, and the rest never changes.
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.debug_struct("Arena").finish_non_exhaustive()
    }
}

impl Arena {
    /// An arena made of surfaces, where units come back anywhere.
    #[must_use]
    pub fn new(surfaces: ArenaSurfaces) -> Self {
        Self {
            surfaces: Arc::new(surfaces),
            returns: StageReturns::default(),
            decor: Arc::default(),
            standing: Vec::new(),
        }
    }

    /// Loads the collisions of a stage, `margins` telling how far from its limits things can go.
    ///
    /// # Errors
    /// Fails when a file is missing or damaged.
    pub fn load(
        assets: &AssetSource,
        stage: &StageDefinition,
        margins: ArenaMargins,
    ) -> Result<Self, ArenaError> {
        Self::load_with_model(assets, stage, margins, None)
    }

    /// Reuse the unedited rendering model's root joints for destructible
    /// decor. Floor, wall and ceiling collision still use the disc meshes.
    ///
    /// # Errors
    /// Fails if a required collision asset is missing or damaged.
    pub fn load_with_model(
        assets: &AssetSource,
        stage: &StageDefinition,
        margins: ArenaMargins,
        model: Option<&Model>,
    ) -> Result<Self, ArenaError> {
        let load = |asset: &AssetReference| assets.decode(asset);
        let load_optional =
            |asset: &Option<AssetReference>| asset.as_ref().map_or(Ok(CollisionMesh::default()), load);
        let has_strikable_decor = stage.decor.iter().any(|decor| !decor.strikable.is_empty());
        let decor = if let Some(model) = model {
            stage
                .decor
                .iter()
                .filter(|d| !d.strikable.is_empty())
                .filter_map(|d| {
                    let root = model
                        .skeleton
                        .joints
                        .iter()
                        .find(|j| j.part == d.piece && j.parent.is_none())?;
                    StandingDecor::at(d, Joint::transform(root.translation, root.rotation, root.scale))
                })
                .collect()
        } else if has_strikable_decor {
            let model: SceneFile = assets.decode(&stage.model)?;
            let decor = stage.decor.iter();
            decor
                .filter_map(|decor| StandingDecor::new(decor, &model))
                .collect()
        } else {
            Arc::default()
        };
        Ok(Self {
            surfaces: Arc::new(ArenaSurfaces {
                floor: load(&stage.floor)?,
                walls: load_optional(&stage.walls)?,
                ceiling: load_optional(&stage.ceiling)?,
                bounds: stage.bounds,
                margins,
            }),
            returns: stage.returns.clone(),
            decor,
            standing: Vec::new(),
        })
    }

    /// Where the units that come back can stand.
    #[must_use]
    pub const fn returns(&self) -> &StageReturns {
        &self.returns
    }

    /// Where a unit that comes back at `place` stands, `margin` away from the sides of the stage it would be beyond.
    #[must_use]
    pub fn brought_back(&self, place: Vec2, margin: f32) -> Vec2 {
        let [lowest, highest] =
            [self.surfaces.bounds.minimum, self.surfaces.bounds.maximum].map(|limit| Vec3::from(limit).xz());
        let place = Vec2::select(place.cmplt(lowest), lowest + margin, place);
        let place = Vec2::select(place.cmpgt(highest), highest - margin, place);
        match self.returns.area {
            Some(area) => place.clamp(area.minimum.into(), area.maximum.into()),
            None => place,
        }
    }

    /// What decorates the stage and can be hit.
    pub(crate) fn decor(&self) -> &[StandingDecor] {
        &self.decor
    }

    /// What stands on the stage.
    pub(crate) fn standing(&self) -> &[StandingSolid] {
        &self.standing
    }

    /// Changes what stands on the stage.
    pub(crate) fn set_standing(&mut self, standing: Vec<StandingSolid>) {
        self.standing = standing;
    }

    /// The highest thing below the height `top` that a unit can stand on, or else the lowest floor above.
    #[must_use]
    pub fn ground_at(&self, x: f32, z: f32, top: f32) -> FloorPoint {
        let floor = self.floor_at(x, z, top);
        match self.platform_below(x, z, top) {
            Some(height) if height > floor.height || floor.height > top => FloorPoint {
                height,
                normal: Vec3::Y,
            },
            _ => floor,
        }
    }

    /// Height of the highest platform below the height `top`, if there is any.
    pub(crate) fn platform_below(&self, x: f32, z: f32, top: f32) -> Option<f32> {
        let tops = self.standing.iter().filter_map(|solid| solid.top_at(x, z));
        tops.filter(|&height| height <= top).max_by(f32::total_cmp)
    }

    /// Height of the highest platform that holds feet that were at some height a tick ago.
    pub(crate) fn platform_under(&self, x: f32, z: f32, feet: f32) -> Option<f32> {
        let platforms = self.standing.iter().flat_map(|solid| &solid.platforms);
        platforms
            .filter_map(|platform| platform.height_under(x, z, feet))
            .max_by(f32::total_cmp)
    }

    /// Whether something that stands on the stage is between two places.
    pub(crate) fn has_solid_between(&self, start: Vec3, end: Vec3) -> bool {
        let line = ConvexVolume::segment(start, end);
        let mut volumes = self.standing.iter().flat_map(|solid| &solid.volumes);
        volumes.any(|volume| volume.contact(&line).is_some())
    }

    /// The highest point of the floor below the height `top`, or else the lowest one above.
    #[must_use]
    pub fn floor_at(&self, x: f32, z: f32, top: f32) -> FloorPoint {
        self.highest_floor(x, z, |height| height <= top)
    }

    /// The floor that holds a body or that it falls to.
    ///
    /// It is the highest one it can reach under the ceiling over its feet, or else the lowest one.
    pub(crate) fn floor_for(&self, search: FloorSearch) -> FloorPoint {
        let FloorSearch {
            place,
            reach,
            feet,
            descent,
        } = search;
        let ceiling = self.ceiling_at(place.x, place.z, feet);
        let top = (place.y + descent + reach).min(ceiling);
        self.highest_floor(place.x, place.z, |height| height < top)
    }

    /// The highest point of the floor whose height is low enough, or else the lowest one.
    fn highest_floor(&self, x: f32, z: f32, is_low: impl Fn(f32) -> bool) -> FloorPoint {
        let mut below: Option<FloorPoint> = None;
        let mut above: Option<FloorPoint> = None;
        for triangle in self.surfaces.floor.triangles_near(x, z) {
            let Some(height) = triangle.height_at(x, z) else {
                continue;
            };
            let point = FloorPoint {
                height,
                normal: triangle.normal,
            };
            if is_low(height) {
                if below.is_none_or(|best| height > best.height) {
                    below = Some(point);
                }
            } else if above.is_none_or(|best| height < best.height) {
                above = Some(point);
            }
        }
        below.or(above).unwrap_or(FloorPoint {
            height: self.surfaces.bounds.minimum[1],
            normal: Vec3::Y,
        })
    }

    /// The lowest ceiling above the height `bottom`, among those of the stage, the walls that hang over and its top.
    #[must_use]
    pub fn ceiling_at(&self, x: f32, z: f32, bottom: f32) -> f32 {
        let ArenaSurfaces {
            walls,
            ceiling,
            margins,
            ..
        } = &*self.surfaces;
        let hanging = walls.triangles_near(x, z);
        let hanging = hanging.filter(|wall| wall.normal.y <= margins.hanging_wall);
        ceiling
            .heights_at(x, z)
            .chain(hanging.filter_map(|wall| wall.height_at(x, z)))
            .filter(|&height| height > bottom)
            .fold(self.top(), f32::min)
    }

    /// Height of the upper limit of the stage.
    #[must_use]
    pub fn top(&self) -> f32 {
        self.surfaces.bounds.maximum[1]
    }

    /// Whether a place is inside the limits of the stage, however high it is.
    #[must_use]
    pub fn is_inside(&self, position: Vec3) -> bool {
        let [minimum_x, _, minimum_z] = self.surfaces.bounds.minimum;
        let [maximum_x, _, maximum_z] = self.surfaces.bounds.maximum;
        (minimum_x..=maximum_x).contains(&position.x) && (minimum_z..=maximum_z).contains(&position.z)
    }

    /// Whether a place is inside the limits of the stage or at most `margin` beyond them, however high it is.
    #[must_use]
    pub fn is_near(&self, position: Vec3, margin: f32) -> bool {
        let [minimum_x, _, minimum_z] = self.surfaces.bounds.minimum;
        let [maximum_x, _, maximum_z] = self.surfaces.bounds.maximum;
        (minimum_x - margin..=maximum_x + margin).contains(&position.x)
            && (minimum_z - margin..=maximum_z + margin).contains(&position.z)
    }

    /// Whether a place is inside the limits of the stage, but lower than its lowest floor.
    #[must_use]
    pub fn is_under(&self, position: Vec3) -> bool {
        self.is_inside(position) && position.y < self.floor_at(position.x, position.z, f32::MIN).height
    }

    /// The nearest point inside the limits of the stage.
    #[must_use]
    pub fn inside(&self, position: Vec3) -> Vec3 {
        let [lowest, highest] = self.sides();
        let inside = position.xz().clamp(lowest, highest);
        Vec3::new(inside.x, position.y, inside.y)
    }

    /// Where the sides of the stage send back something that goes in a direction, if it is beyond one of them.
    #[must_use]
    pub fn rebound(&self, position: Vec3, heading: Heading) -> Option<Heading> {
        let [lowest, highest] = self.sides();
        let place = position.xz();
        let (below, above) = (place.cmplt(lowest), place.cmpgt(highest));
        if !(below | above).any() {
            return None;
        }
        let way = heading.vector().xz();
        let leaves = below & way.cmplt(Vec2::ZERO) | above & way.cmpgt(Vec2::ZERO);
        Some(Heading::of(Vec2::select(leaves, -way, way)))
    }

    /// The side of the stage a place is the nearest to.
    #[must_use]
    pub fn nearest_side(&self, position: Vec3) -> StageSide {
        let [lowest, highest] = [self.surfaces.bounds.minimum, self.surfaces.bounds.maximum]
            .map(|limit| position - Vec3::from(limit));
        let across_z = if lowest.z < -highest.z {
            StageSide {
                inwards: Vec3::Z,
                distance: lowest.z,
            }
        } else {
            StageSide {
                inwards: Vec3::NEG_Z,
                distance: -highest.z,
            }
        };
        let across_x = if lowest.x < -highest.x {
            StageSide {
                inwards: Vec3::X,
                distance: lowest.x,
            }
        } else {
            StageSide {
                inwards: Vec3::NEG_X,
                distance: -highest.x,
            }
        };
        if across_x.distance <= across_z.distance {
            across_x
        } else {
            across_z
        }
    }

    /// The lowest and the highest places units can stand at.
    fn sides(&self) -> [Vec2; 2] {
        let margin = Vec2::splat(self.surfaces.margins.units);
        let [lowest, highest] =
            [self.surfaces.bounds.minimum, self.surfaces.bounds.maximum].map(|limit| Vec3::from(limit).xz());
        [lowest + margin, highest - margin]
    }

    /// What stops something that goes straight from `start` to `end`, if anything does.
    #[must_use]
    pub fn obstruction(&self, start: Vec3, end: Vec3) -> Option<Obstruction> {
        if self.outside_shot_limits(end) {
            return Some(Obstruction::Limits);
        }
        self.crossing(start, end).map(Obstruction::Stage)
    }

    /// Still shots and shots that cross walls only test the end point.
    pub(crate) fn outside_shot_limits(&self, end: Vec3) -> bool {
        let ArenaMargins {
            shots, lowest_shot, ..
        } = self.surfaces.margins;
        let bounds = &self.surfaces.bounds;
        let minimum = (Vec3::from(bounds.minimum) - shots).with_y(lowest_shot);
        let maximum = Vec3::from(bounds.maximum) + shots;
        !(end.cmpge(minimum).all() && end.cmple(maximum).all())
    }

    /// Where a straight line first goes through the stage, if it does.
    #[must_use]
    pub fn crossing(&self, start: Vec3, end: Vec3) -> Option<Crossing> {
        let surfaces = [
            (Surface::Ceiling, &self.surfaces.ceiling),
            (Surface::Wall, &self.surfaces.walls),
            (Surface::Floor, &self.surfaces.floor),
        ];
        surfaces
            .into_iter()
            .filter_map(|(surface, mesh)| Some((surface, first_crossing(mesh, start, end)?)))
            .min_by(|(_, (first, _)), (_, (second, _))| first.total_cmp(second))
            .map(|(surface, (share, normal))| Crossing {
                surface,
                place: start.lerp(end, share),
                normal,
            })
    }

    /// The end of a straight line from a place inside the limits of the stage, cut where it leaves them.
    #[must_use]
    pub fn cut(&self, start: Vec3, end: Vec3) -> Vec3 {
        let bounds = &self.surfaces.bounds;
        let [lowest, highest] = [bounds.minimum, bounds.maximum].map(Vec3::from);
        let way = end - start;
        let left = Vec3::select(way.cmplt(Vec3::ZERO), lowest, highest) - start;
        let share = [(left.x, way.x), (left.z, way.z)]
            .into_iter()
            .filter(|&(_, way)| way != 0.0)
            .map(|(left, way)| left / way)
            .fold(1.0, f32::min);
        let cut = start + way * share.max(0.0);
        cut.clamp(lowest, highest).with_y(cut.y)
    }

    /// Where a straight line first goes through a wall, if it does.
    #[must_use]
    pub fn wall_between(&self, start: Vec3, end: Vec3) -> Option<Vec3> {
        first_crossing(&self.surfaces.walls, start, end).map(|(share, _)| start.lerp(end, share))
    }
}

/// Share of the way from `start` to `end` before it goes through a mesh, and direction the mesh faces there.
fn first_crossing(mesh: &CollisionMesh, start: Vec3, end: Vec3) -> Option<(f32, Vec3)> {
    let middle = start.midpoint(end);
    let reach = (end - start).xz().abs().max_element() / 2.0;
    mesh.triangles_around(middle.x, middle.z, reach)
        .filter_map(|triangle| Some((crossing(triangle, start, end)?, triangle.normal)))
        .min_by(|(first, _), (second, _)| first.total_cmp(second))
}

/// Share of the way from `start` to `end` before it goes through a piece, from either side.
fn crossing(piece: &CollisionTriangle, start: Vec3, end: Vec3) -> Option<f32> {
    let (before, after) = (piece.distance(start), piece.distance(end));
    if (before >= 0.0) == (after >= 0.0) {
        return None;
    }
    let share = before / (before - after);
    piece.contains(start.lerp(end, share)).then_some(share)
}

#[cfg(test)]
mod tests {
    use capsule_content::definition::ReturnArea;
    use capsule_content::definition::borg::combat::{Shape, Volume};
    use glam::Affine3A;

    use super::*;
    use crate::arena::StandingPlatform;
    use crate::arena::test_arena::{room, two_floors, wall};

    #[test]
    fn still_shots_keep_the_same_limits_on_and_off_the_stage() {
        let arena = two_floors();
        for end in [Vec3::ZERO, Vec3::Y * 50., Vec3::X * 10000., Vec3::Y * -10000.] {
            assert_eq!(
                arena.outside_shot_limits(end),
                arena.obstruction(end, end) == Some(Obstruction::Limits)
            );
        }
    }

    #[test]
    fn what_is_between_two_floors_is_not_under_the_stage() {
        let arena = two_floors();
        assert!(!arena.is_under(Vec3::new(0.0, 50.0, 0.0)));
        assert!(arena.is_under(Vec3::new(0.0, -1.0, 0.0)));
        assert!(!arena.is_under(Vec3::new(0.0, -1.0, 900.0)));
    }

    #[test]
    fn a_line_is_cut_where_it_leaves_the_stage() {
        let (room, start) = (room(), Vec3::new(100.0, 10.0, 0.0));
        let cut = |end| room.cut(start, end);
        assert_eq!(cut(Vec3::new(900.0, 90.0, 80.0)), Vec3::new(500.0, 50.0, 40.0));
        assert_eq!(
            cut(Vec3::new(100.0, 90.0, -2000.0)),
            Vec3::new(100.0, 30.0, -500.0)
        );
        assert_eq!(cut(Vec3::new(200.0, -900.0, 0.0)), Vec3::new(200.0, -900.0, 0.0));
    }

    #[test]
    fn the_nearest_side_faces_the_inside_of_the_stage() {
        let room = room();
        let side = |x, z| {
            let StageSide { inwards, distance } = room.nearest_side(Vec3::new(x, 10.0, z));
            (inwards, distance)
        };
        assert_eq!(side(470.0, 0.0), (Vec3::NEG_X, 30.0));
        assert_eq!(side(-480.0, 100.0), (Vec3::X, 20.0));
        assert_eq!(side(100.0, 450.0), (Vec3::NEG_Z, 50.0));
        assert_eq!(side(0.0, -499.0), (Vec3::Z, 1.0));
    }

    #[test]
    fn the_sides_of_the_stage_send_back_what_goes_beyond_them() {
        let room = room();
        let rebound = |x: f32, z: f32, degrees: f32| {
            let rebound = room.rebound(Vec3::new(x, 0.0, z), Heading::from_degrees(degrees));
            rebound.map(|heading| heading.degrees().round())
        };
        assert_eq!(rebound(400.0, 0.0, 60.0), None);
        assert_eq!(rebound(501.0, 0.0, 60.0), Some(-60.0));
        assert_eq!(rebound(-501.0, 0.0, -120.0), Some(120.0));
        assert_eq!(rebound(0.0, 501.0, 30.0), Some(150.0));
        assert_eq!(rebound(501.0, 501.0, 45.0), Some(-135.0));
        assert_eq!(rebound(501.0, 0.0, -60.0), Some(-60.0));
    }

    /// A room with a disc at the height 100, in the middle.
    fn furnished_room(rise: f32) -> Arena {
        let disc = Volume {
            joint: None,
            centre: [0.0, 90.0, 0.0],
            shape: Shape::Cylinder {
                half_height: 10.0,
                radius: 50.0,
            },
        };
        let mut room = room();
        room.set_standing(vec![StandingSolid {
            platforms: vec![StandingPlatform::new(&disc, &Affine3A::IDENTITY, 1.0).risen(rise)],
            ..StandingSolid::default()
        }]);
        room
    }

    #[test]
    fn the_ground_is_the_highest_thing_under_a_place() {
        let room = furnished_room(0.0);
        assert_eq!(room.ground_at(0.0, 0.0, f32::MAX).height, 100.0);
        assert_eq!(room.ground_at(0.0, 0.0, 99.0).height, 0.0);
        assert_eq!(room.ground_at(60.0, 0.0, f32::MAX).height, 0.0);
    }

    #[test]
    fn a_platform_only_holds_the_feet_that_were_over_it() {
        let still = furnished_room(0.0);
        assert_eq!(still.platform_under(0.0, 0.0, 100.0), Some(100.0));
        assert_eq!(still.platform_under(0.0, 0.0, 95.0), None);
        assert_eq!(furnished_room(8.0).platform_under(0.0, 0.0, 95.0), Some(100.0));
    }

    #[test]
    fn units_come_back_inside_the_stage() {
        let mut room = room();
        let back = |room: &Arena, x: f32, z: f32| room.brought_back(Vec2::new(x, z), 50.0).to_array();
        assert_eq!(back(&room, 490.0, -20.0), [490.0, -20.0]);
        assert_eq!(back(&room, 501.0, -600.0), [450.0, -450.0]);
        room.returns.area = Some(ReturnArea {
            minimum: [-100.0, -80.0],
            maximum: [100.0, 100.0],
        });
        assert_eq!(back(&room, 501.0, -600.0), [100.0, -80.0]);
    }

    #[test]
    fn a_line_goes_through_the_nearest_part_of_the_stage() {
        let room = room();
        let start = Vec3::new(20.0, 50.0, 0.0);
        let through = |end| room.crossing(start, end);
        let wall = Crossing {
            surface: Surface::Wall,
            place: Vec3::new(0.0, 50.0, 0.0),
            normal: Vec3::X,
        };
        assert_eq!(through(Vec3::new(-20.0, 50.0, 0.0)), Some(wall));
        let floor = through(Vec3::new(20.0, -50.0, 0.0)).expect("a floor");
        assert_eq!(floor.surface, Surface::Floor);
        let ceiling = through(Vec3::new(20.0, 250.0, 0.0)).expect("a ceiling");
        assert_eq!(ceiling.surface, Surface::Ceiling);
        assert_eq!(through(Vec3::new(40.0, 60.0, 0.0)), None);
    }

    #[test]
    fn only_walls_are_between_two_places() {
        let room = room();
        let start = Vec3::new(20.0, 50.0, 0.0);
        let behind = Vec3::new(-20.0, 50.0, 0.0);
        assert_eq!(room.wall_between(start, behind), Some(Vec3::new(0.0, 50.0, 0.0)));
        assert_eq!(room.wall_between(start, Vec3::new(20.0, -50.0, 0.0)), None);
    }

    #[test]
    fn a_wall_stops_a_shot_from_both_sides() {
        let (front, back) = (Vec3::new(20.0, 50.0, 0.0), Vec3::new(-20.0, 50.0, 0.0));
        assert_eq!(crossing(&wall(), front, back), Some(0.5));
        assert_eq!(crossing(&wall(), back, front), Some(0.5));
        assert!(crossing(&wall(), front, Vec3::X).is_none());
        assert!(crossing(&wall(), front + Vec3::Y * 300.0, back + Vec3::Y * 300.0).is_none());
    }
}
