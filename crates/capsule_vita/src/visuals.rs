//! Simulation-side placement of projectile geometry, jet flames and effects.
//! Snapshots store one asset key per scene, not one per particle.
use crate::game::appearance;
use capsule_content::{
    asset::{AssetReference, PictureReference},
    definition::{effect::PicturePart, trail::TrailDefinition},
};
use capsule_model::material::BlendMode;
use capsule_simulation::battle::{
    Battle, BattleUnit, EffectSight, ShownPiece, Viewer,
    jet::{FlamePoser, PosedFlame},
};
use glam::{Affine3A, Vec3, camera::rh::view};

pub struct Piece {
    pub source: usize,
    // A whole model uses its own origin; a piece uses its root joint.
    pub index: Option<usize>,
    pub transform: Affine3A,
    pub frame: f32,
    pub repeats: bool,
    pub opacity: f32,
    pub glow: Vec3,
    pub area: Option<PicturePart>,
}

impl Piece {
    fn new(source: usize, index: usize, transform: Affine3A) -> Self {
        Self {
            source,
            index: Some(index),
            transform,
            frame: 0.,
            repeats: false,
            opacity: 1.,
            glow: Vec3::ZERO,
            area: None,
        }
    }
}

pub struct Trail {
    pub places: std::ops::Range<usize>,
    pub picture: Option<usize>,
    pub blend: BlendMode,
    pub colour: [f32; 4],
}

#[derive(Default)]
pub struct Visuals {
    pub files: Vec<AssetReference>,
    pub pieces: Vec<Piece>,
    pub trails: Vec<Trail>,
    pub places: Vec<[Vec3; 2]>,
    pub decorative_from: usize,
    pub jets: usize,
    pub beams: usize,
}

#[derive(Default)]
struct Jets {
    position: Option<Vec3>,
    flames: Vec<PosedFlame>,
}

// These belong to consecutive ticks, independent of which frame the renderer consumes.
#[derive(Default)]
pub struct History {
    pub panel: crate::pipeline::panel::Panel,
    jets: Vec<Jets>,
    sights: Vec<EffectSight>,
}

#[cfg(any(target_os = "vita", feature = "preview"))]
#[derive(serde::Deserialize)]
pub(crate) struct Floor {
    floor: f32,
    corners: [[f32; 2]; 2],
    turn: f32,
}

#[cfg(any(target_os = "vita", feature = "preview"))]
impl Floor {
    // The opening moves from the carpet (tl00, piece 9) to the desk.
    // Their footprints overlap near the edge of the desk. Pick the highest
    // surface under the foot, allowing for the sole dipping during impact.
    pub(crate) const CARPET_TOP: f32 = -1528.;

    pub(crate) fn under(&self, p: Vec3) -> Option<f32> {
        let [[x0, z0], [x1, z1]] = self.corners;
        if p.y >= self.floor - 32. && (x0..=x1).contains(&p.x) && (z0..=z1).contains(&p.z) {
            Some(self.floor)
        } else if (-1852.66..=1799.46).contains(&p.x) && (1096.35..=4748.47).contains(&p.z) {
            Some(Self::CARPET_TOP)
        } else {
            None
        }
    }
}

impl Visuals {
    #[cfg(any(target_os = "vita", feature = "preview"))]
    pub(crate) fn opening_shadows(
        &mut self,
        unit: &BattleUnit,
        rules: &capsule_content::definition::shadow::ShadowRules,
        floor: &Floor,
    ) {
        let Some(file) = &rules.picture else { return };
        let pose = unit.pose();
        let borg = &unit.profile().borg;
        let bulk = borg.body.bulk;
        let local = pose.placement.inverse();
        let turn = Affine3A::from_rotation_y(floor.turn.to_radians())
            * Affine3A::from_rotation_x(-std::f32::consts::FRAC_PI_2);
        for shadow in &borg.shadows {
            let Some(shape) = rules.shapes.get(&shadow.shape) else {
                continue;
            };
            let p: Vec3 = (local * pose.joint(Some(shadow.joint))).translation.into();
            let Some(surface) = floor.under(p) else { continue };
            let height = (p.y - surface) / (rules.height * bulk);
            let opacity = rules.opacity * (1. - height * height);
            if opacity <= 0. {
                continue;
            }
            let scale = shadow.size * bulk;
            let [left, bottom] = shape.low;
            let [right, top] = shape.high;
            let [w, h] = shape.part.size.map(|n| n as f32);
            let transform = Affine3A::from_translation(p.with_y(surface + rules.lift * bulk))
                * turn
                * Affine3A::from_translation(Vec3::new(left + right, top + bottom, 0.) * (0.5 * scale))
                * Affine3A::from_scale(Vec3::new(
                    (right - left) * scale / w,
                    (top - bottom) * scale / h,
                    1.,
                ));
            let mut piece = Piece::new(self.source(file), 0, transform);
            piece.area = Some(shape.part);
            piece.opacity = opacity;
            self.pieces.push(piece);
        }
    }
    pub(crate) fn opening_figure(
        &mut self,
        unit: &BattleUnit,
        place: Affine3A,
        tick: usize,
        ribbon: &mut Vec<[Vec3; 2]>,
        spark: Option<(usize, Vec3)>,
    ) {
        let transform = place * unit.pose().placement.inverse();
        let flames = FlamePoser {
            unit,
            before: &[],
            movement: Vec3::ZERO,
            tick,
        };
        for flame in flames.flames() {
            let piece = self.picture(&flame.picture, transform * flame.placement);
            self.pieces.push(piece);
        }
        if let Some((age, origin)) = spark
            && age < 25
        {
            let size = if age < 5 {
                1. + age as f32 * 0.05
            } else {
                1.25 + (age - 5) as f32 * 0.0125
            };
            let name = "efct00_mdl.arc".to_owned().try_into().expect("effect archive");
            let source = self.source(&AssetReference::whole(name));
            let mut piece = Piece::new(
                source,
                5,
                Affine3A::from_translation(origin) * Affine3A::from_scale(Vec3::splat(size)),
            );
            piece.opacity = ((25 - age) as f32 / 20.).min(1.);
            self.pieces.push(piece);
        }
        if unit.state().body.sequence.mark == 2
            && let Some(def) = unit.profile().borg.trails.get("trail_126")
        {
            let joint = transform * unit.pose().joint(Some(def.joint));
            ribbon.push(def.ends.map(|p| joint.transform_point3(Vec3::from(p))));
            if ribbon.len() > def.length {
                ribbon.remove(0);
            }
            if ribbon.len() >= 2 {
                let start = self.places.len();
                self.places.extend(ribbon.iter().rev().copied());
                let mut colour = def.colour;
                colour[3] *= def.opacity;
                self.trails.push(Trail {
                    places: start..self.places.len(),
                    picture: def.picture,
                    blend: def.blend.into(),
                    colour,
                });
            }
        } else {
            ribbon.clear();
        }
    }
    fn source(&mut self, file: &AssetReference) -> usize {
        if let Some(i) = self.files.iter().position(|key| key == file) {
            return i;
        }
        self.files.push(file.clone());
        self.files.len() - 1
    }

    fn picture(&mut self, picture: &PictureReference, placement: Affine3A) -> Piece {
        Piece::new(self.source(&picture.scene), picture.piece, placement)
    }

    fn projectile(
        &mut self,
        shown: ShownPiece<'_>,
        owner: Option<&AssetReference>,
        eye: Vec3,
        team: usize,
        glow: Vec3,
    ) {
        let Some(file) = shown.piece.scene.as_ref().or(owner) else {
            return;
        };
        let mut piece = Piece::new(self.source(file), shown.index, shown.seen_from(eye));
        piece.frame = shown.moment.unwrap_or_else(|| shown.piece.moment(team)) + shown.played;
        piece.repeats = shown.piece.frame_rate > 0.;
        piece.opacity = shown.opacity;
        piece.glow = glow;
        self.pieces.push(piece);
    }

    fn trail(
        &mut self,
        battle: &Battle,
        owner: Option<&BattleUnit>,
        base: Affine3A,
        def: &TrailDefinition,
        places: Vec<[Vec3; 2]>,
    ) {
        if places.len() < 2 {
            return;
        }
        let rules = &battle.rules().definition().trails;
        let tint = owner.and_then(|u| rules.tints.get(u.spawn().colour.as_str()));
        let team = owner.map_or(0, |u| u.spawn().team);
        let mut colour = tint.map_or_else(|| def.colour_of(team), |t| t.colour);
        colour[3] *= def.opacity;
        let start = self.places.len();
        if def.follows_unit {
            self.places.extend(
                places
                    .into_iter()
                    .map(|row| row.map(|p| base.transform_point3(p))),
            );
        } else {
            self.places.extend(places);
        }
        self.trails.push(Trail {
            places: start..self.places.len(),
            picture: def.picture,
            blend: tint.map_or(def.blend, |t| t.blend).into(),
            colour,
        });
    }

    pub fn capture(&mut self, battle: &Battle, eye: Vec3, focus: Vec3, tick: u64, history: &mut History) {
        self.files.clear();
        self.pieces.clear();
        self.places.clear();
        self.trails.clear();
        self.jets = 0;
        self.beams = 0;
        for shot in battle.projectiles() {
            let Some(def) = shot.definition() else { continue };
            let owner = battle.unit(shot.owner);
            let own = owner.and_then(appearance);
            let glow = shot.glow(1.);
            if let Some(model) = &def.model {
                let mut piece = Piece::new(self.source(model), 0, shot.placement_between(1.));
                piece.index = None;
                self.pieces.push(piece);
            }
            if def.piece.is_some() || !def.other_pieces.is_empty() || def.runners.is_some() {
                for shown in shot.pieces(1.) {
                    self.projectile(shown, own, eye, shot.team(), glow);
                }
            }
            if let Some((beam, placement)) = shot.beam(1.) {
                let mut piece = self.picture(&beam.picture, placement);
                piece.frame = shot.team() as f32;
                piece.opacity = shot.opacity(1.);
                piece.glow = glow;
                self.pieces.push(piece);
                self.beams += 1;
            }
            if let Some((link, stretches)) = shot.link(1.) {
                for shown in shot.link_ends(1.) {
                    self.projectile(shown, own, eye, shot.team(), glow);
                }
                for placement in stretches {
                    let mut piece = self.picture(&link.picture, placement);
                    piece.frame = shot.team() as f32;
                    piece.glow = glow;
                    self.pieces.push(piece);
                }
            }
            if def.jet.is_some() {
                for (flame, placement) in shot.flames(1.) {
                    let piece = self.picture(&flame.picture, placement);
                    self.pieces.push(piece);
                    self.jets += 1;
                }
            }
            for (trail, places) in shot.trails(1.) {
                self.trail(battle, owner, Affine3A::IDENTITY, trail, places);
            }
        }
        for (id, unit) in battle.units() {
            let state = unit.state();
            if history.jets.len() <= id.index() {
                history.jets.resize_with(id.index() + 1, Jets::default);
            }
            let last = &mut history.jets[id.index()];
            if state.is_gone || state.body.is_hidden || state.is_carried {
                last.position = None;
                last.flames.clear();
                continue;
            }
            let movement = last
                .position
                .replace(state.position)
                .map_or(Vec3::ZERO, |p| state.position - p);
            if state.body.jets.is_empty() {
                last.flames.clear();
            } else {
                last.flames = FlamePoser {
                    unit,
                    before: &last.flames,
                    movement,
                    tick: tick as usize,
                }
                .flames();
                for flame in &last.flames {
                    let piece = self.picture(&flame.picture, flame.placement);
                    self.pieces.push(piece);
                    self.jets += 1;
                }
            }
            for (trail, places) in unit.trails(1.) {
                let base = unit.pose().pose.in_slot(0).unwrap_or(Affine3A::IDENTITY);
                self.trail(battle, Some(unit), base, trail, places);
            }
        }
        self.decorative_from = self.pieces.len();
        for after in battle.afterglows() {
            let own = battle.unit(after.owner).and_then(appearance);
            for shown in after.pieces(1.) {
                self.projectile(shown, own, eye, after.team, Vec3::ZERO);
            }
        }
        let viewer = Viewer {
            eye,
            height: view::look_at_mat4(eye, focus, Vec3::Y).row(1).truncate(),
        };
        for effect in battle.effects() {
            let def = effect.definition();
            let Some(file) = def
                .scene
                .as_ref()
                .or_else(|| battle.unit(effect.maker).and_then(appearance))
            else {
                continue;
            };
            history.sights.clear();
            effect.append_sights(viewer, 1., &mut history.sights);
            if history.sights.is_empty() {
                continue;
            }
            let source = self.source(file);
            for sight in &history.sights {
                if sight.opacity <= 0. {
                    continue;
                }
                let mut piece = Piece::new(source, sight.piece, sight.placement);
                piece.area = def.part;
                piece.opacity = sight.opacity;
                piece.frame = sight.frame;
                self.pieces.push(piece);
            }
        }
    }
}
