use capsule_content::asset::{AssetReference, ChangedFiles};
use capsule_content::definition::StageDefinition;
use capsule_model::light::{Fog, SceneLight};
use capsule_model::material::DrawTurn;
use capsule_model::mesh::FaceCulling;
use capsule_model::scene::ScenePiece;
use capsule_render::scene::SceneInstance;
use capsule_simulation::contact::ConvexVolume;
use glam::{Affine3A, Vec3};

use super::{SolidPiece, Veil};
use crate::battle::loaded_scene::LoadedScene;
use crate::battle::piece_look::PieceLook;
use crate::battle::piece_veil::PieceVeil;
use crate::battle::{BattleViewError, ModelLoader};

/// The pieces of a stage keep their size.
const SCALE: f32 = 1.0;
/// How far under the floor the sheet a camera sees from below is.
const UNDERSIDE_DEPTH: f32 = 1.0;

/// The stage of a battle, as the cameras see it.
#[derive(Debug)]
pub struct StageView {
    model: AssetReference,
    scene: LoadedScene,
    /// Where each piece is.
    places: Vec<Affine3A>,
    /// The pieces that are shown, or nothing when they all are.
    shown: Vec<usize>,
    sky: Option<usize>,
    ground: Option<usize>,
    solids: Vec<SolidPiece>,
}

impl StageView {
    /// Loads a stage.
    ///
    /// # Errors
    /// Fails when its model is missing or damaged.
    pub fn load(loader: &ModelLoader, stage: &StageDefinition) -> Result<Self, BattleViewError> {
        let scene = loader.load_scene(&stage.model)?;
        let places = places(&scene);
        let solids = stage.decor.iter().filter_map(|decor| {
            let place = places.get(decor.piece)?;
            let volumes = decor.volumes.iter();
            Some(SolidPiece {
                piece: decor.piece,
                volumes: volumes
                    .map(|volume| ConvexVolume::new(volume, place, SCALE))
                    .collect(),
            })
        });
        Ok(Self {
            model: stage.model.clone(),
            solids: solids.collect(),
            sky: stage.sky,
            ground: stage.ground,
            shown: stage.pieces.clone(),
            places,
            scene,
        })
    }

    /// Loads its model again when its file has changed, what it is made of for the units staying as it is.
    ///
    /// # Errors
    /// Fails when it cannot be read.
    pub fn renew(&mut self, loader: &ModelLoader, changed: &ChangedFiles) -> Result<(), BattleViewError> {
        if changed.has(&self.model) {
            self.scene = loader.load_scene(&self.model)?;
            self.places = places(&self.scene);
        }
        Ok(())
    }

    /// What lights the battle.
    pub fn lights(&self) -> &[SceneLight] {
        &self.scene.scene.model.lights
    }

    /// The fog, if there is any.
    pub const fn fog(&self) -> Option<Fog> {
        self.scene.scene.model.fog
    }

    /// The pieces that can hide a unit.
    pub fn solids(&self) -> &[SolidPiece] {
        &self.solids
    }

    /// Everything a camera at `eye` sees of it, `opacity` being what is left of the shape of the pieces it sees through.
    ///
    /// The ground is left out for a camera under it, which sees its underside.
    pub fn instances<'a>(
        &'a self,
        eye: Vec3,
        veil: &'a Veil,
        opacity: f32,
    ) -> impl Iterator<Item = SceneInstance<'a>> + 'a {
        let pieces = self.places.iter().enumerate();
        let pieces = pieces.filter(|(piece, _)| self.shown.is_empty() || self.shown.contains(piece));
        let pieces = pieces.filter(|(piece, _)| !veil.is_under_floor() || self.ground != Some(*piece));
        pieces.filter_map(move |(piece, &place)| {
            let is_sky = self.sky == Some(piece);
            let placement = if is_sky {
                Affine3A {
                    translation: eye.into(),
                    ..place
                }
            } else {
                place
            };
            let veiled = veil.pieces().iter().find(|veiled| veiled.piece == piece);
            let look = PieceLook {
                is_in_fog: !is_sky,
                veil: veiled.map_or(PieceVeil::Nothing, |veiled| PieceVeil::Silhouette {
                    opacity,
                    culling: Some(veiled.culling()),
                }),
                ..PieceLook::at(placement)
            };
            self.scene.piece(piece, &look)
        })
    }

    /// The ground for a camera under it: a dark sheet, which darkens everything opaque above it.
    pub fn underside(&self, veil: &Veil, opacity: f32) -> Option<SceneInstance<'_>> {
        let ground = self.ground.filter(|_| veil.is_under_floor())?;
        let mut placement = *self.places.get(ground)?;
        placement.translation.y -= UNDERSIDE_DEPTH;
        let look = PieceLook {
            veil: PieceVeil::Silhouette {
                opacity,
                culling: Some(FaceCulling::None),
            },
            ..PieceLook::at(placement)
        };
        let mut underside = self.scene.piece(ground, &look)?;
        // What stands on the ground is not part of the sheet.
        if let Some((_, others)) = underside.visible_joints.split_first_mut() {
            others.fill(false);
        }
        for (_, material) in &mut underside.materials {
            material.turn = DrawTurn::First;
        }
        Some(underside)
    }
}

/// Where each piece of a stage is.
fn places(scene: &LoadedScene) -> Vec<Affine3A> {
    scene.scene.pieces.iter().map(ScenePiece::place).collect()
}
