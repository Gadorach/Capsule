//! Simulation-side placement of projectile geometry, jet flames and effects.
//! Snapshots store one asset key per scene, not one per particle.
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
    jets: Vec<Jets>,
    sights: Vec<EffectSight>,
}

fn appearance(unit: &BattleUnit) -> Option<&AssetReference> {
    let borg = &unit.profile().borg;
    borg.appearances
        .get(&unit.spawn().colour)
        .or_else(|| borg.appearances.get(&borg.default_colour))
}

impl Visuals {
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
