use std::num::NonZeroUsize;
use std::sync::Arc;

use capsule_content::definition::PortraitLight;
use capsule_content::library::ContentLibrary;
use capsule_model::light::{LightKind, SceneLight};
use capsule_model::model::Model;
use capsule_model::scene::{Fitting, SceneFile};
use capsule_model::skeleton::HeldPart;
use capsule_render::device::{GraphicsDevice, GraphicsError, Picture, PictureTarget};
use capsule_render::model::ModelResource;
use capsule_render::renderer::{DrawTarget, PixelFormat, SceneRenderer};
use capsule_render::scene::{Lighting, Scene, SceneInstance, TranslucentOrder};
use capsule_screen::shelf::SceneShelf;
use capsule_simulation::battle::ShownBorg;
use capsule_simulation::unit::UnitPose;
use glam::{Affine3A, Mat3A, Vec3, Vec3A};
use wgpu::CommandEncoderDescriptor;

use super::{PortraitError, PortraitFrame, PortraitOrder, PortraitSubject, portrait_picture};
use crate::battle::{FigurePiece, PosedFigure, visible_parts};

/// Samples for each pixel.
const SAMPLES: u32 = 4;
/// Memory the borgs that are kept may take, in bytes: a few of them, as each one usually poses once.
const KEPT_SIZE: NonZeroUsize = NonZeroUsize::new(16 << 20).unwrap();

/// Draws the borgs that pose.
#[derive(Debug)]
pub struct PortraitPainter {
    graphics: GraphicsDevice,
    renderer: SceneRenderer,
    shelf: SceneShelf,
}

impl PortraitPainter {
    /// Prepares the graphics card.
    pub fn new(graphics: GraphicsDevice, library: Arc<ContentLibrary>) -> Self {
        let format = PixelFormat {
            colour: PictureTarget::FORMAT,
            samples: SAMPLES,
        };
        Self {
            renderer: SceneRenderer::new(&graphics, format),
            graphics,
            shelf: SceneShelf::keeping(library, KEPT_SIZE),
        }
    }

    /// The surface that takes the place of an icon, or nothing when a mod has already replaced its picture.
    pub fn paint(&mut self, order: &PortraitOrder) -> Result<Option<Model>, PortraitError> {
        let (icons, piece, subject) = (&order.scene, order.icon.piece, &order.subject);
        let position = icons.picture_position(piece).ok_or(PortraitError::NoSurface)?;
        let library = self.shelf.library();
        if !library.is_picture_of_disc(&order.icon.scene, position)? {
            return Ok(None);
        }
        let icon = icons.flat_area(piece).ok_or(PortraitError::NoSurface)?;
        let frame = PortraitFrame::new(&subject.pose, icon.with_margin(subject.margin), subject.density)?;
        let (_, body, mut borg) = self.shelf.borg(&subject.borg)?;
        let [left, ahead] = subject.pose.speed;
        for tick in 1..=subject.pose.tick {
            let place = Vec3::new(left, 0.0, ahead) * tick as f32;
            borg.advance(Affine3A::from_translation(place))?;
        }
        let stored = self.renderer.models().store(&body.model);
        let pieces = posed_pieces(&body, &borg, subject, &frame)?;
        let [over_black, over_white] = [Vec3::ZERO, Vec3::ONE].map(|background| {
            let instances = pieces.iter().map(|piece| instance(&body, &stored, piece));
            self.draw(
                Scene {
                    camera: frame.camera,
                    lighting: lighting(&subject.light),
                    instances: instances.collect(),
                    translucent_order: TranslucentOrder::default(),
                    fog: None,
                    background: Some(background),
                    shade: None,
                    is_negative: false,
                },
                frame.size.into(),
            )
        });
        let picture = portrait_picture(&over_black?, &over_white?, &frame);
        let covered = icons.covered_piece(piece, picture, frame.area);
        covered.map(Some).ok_or(PortraitError::NoSurface)
    }

    fn draw(&mut self, scene: Scene, size: [u32; 2]) -> Result<Picture, GraphicsError> {
        let picture = PictureTarget::new(&self.graphics, size);
        let pixels = picture.view();
        let mut encoder = self
            .graphics
            .device
            .create_command_encoder(&CommandEncoderDescriptor {
                label: Some("portrait"),
            });
        let target = DrawTarget::new(&pixels, size).alone(true);
        self.renderer.draw(&self.graphics, &mut encoder, target, &scene);
        self.graphics.queue.submit([encoder.finish()]);
        picture.read(&self.graphics)
    }
}

/// The body of a borg that poses and what it holds twice, the place the camera looks at being the origin.
fn posed_pieces(
    body: &SceneFile,
    borg: &ShownBorg,
    subject: &PortraitSubject,
    frame: &PortraitFrame,
) -> Result<Vec<FigurePiece>, PortraitError> {
    let (model, wanted) = (&body.model, &subject.pose);
    let turn = camera_turn(wanted.turn);
    let place = Affine3A {
        matrix3: turn,
        translation: turn * -Vec3A::from(wanted.focus),
    };
    let shown = borg.pose();
    let mut placed = borg.placed(place);
    for (name, part) in &wanted.placed {
        let there = Affine3A {
            matrix3: camera_turn(part.turn),
            translation: part.place.into(),
        };
        placed.place_part(&model.skeleton, held_part(shown, name)?, there);
    }
    let hidden = wanted.hidden.iter().map(|name| held_part(shown, name));
    let hidden: Vec<_> = hidden.collect::<Result<_, _>>()?;
    placed.remove_copies(&hidden);
    let is_seen = |part: &usize| !hidden.contains(&HeldPart { part: *part, copy: 0 });
    let held_parts: Vec<_> = shown.held_parts.iter().copied().filter(is_seen).collect();
    let view = Affine3A::from_mat4(frame.camera.view());
    for &held in &shown.facing_parts {
        placed.face_camera(&model.skeleton, held, &view);
    }
    let figure = PosedFigure {
        model,
        movements: borg.movements(),
        pose: &placed,
        visible_parts: &visible_parts(model.part_count, &held_parts),
        surfaces: borg.surfaces(),
        veiled_parts: &shown.veiled_parts,
        opacity: borg.unit().state().opacity,
    };
    let mut pieces: Vec<_> = figure.pieces().collect();
    if let Some(body) = pieces.first_mut() {
        let hidden = wanted.hidden_joints.iter();
        for joint in hidden.filter_map(|&slot| model.skeleton.joint_in(slot)) {
            if let Some(visible) = body.visible_joints.get_mut(joint) {
                *visible = false;
            }
        }
    }
    Ok(pieces)
}

/// The part of a borg that a pose changes, by its name.
fn held_part(shown: &UnitPose, name: &str) -> Result<HeldPart, PortraitError> {
    let held = shown.named_parts.get(name).copied();
    held.ok_or_else(|| PortraitError::NotHeld {
        part: name.to_owned(),
    })
}

/// Turns around the axes of the camera, in degrees, the one around Y coming first and the one around Z last.
fn camera_turn(turn: [f32; 3]) -> Mat3A {
    let [pitch, yaw, roll] = turn.map(f32::to_radians);
    Mat3A::from_rotation_z(roll) * Mat3A::from_rotation_x(pitch) * Mat3A::from_rotation_y(yaw)
}

fn instance<'a>(body: &SceneFile, stored: &'a ModelResource, piece: &FigurePiece) -> SceneInstance<'a> {
    let joints = body.model.skeleton.skin_from(piece.first_joint, &piece.joints);
    SceneInstance {
        model: stored,
        first_joint: piece.first_joint,
        joints: joints.collect(),
        visible_joints: piece.visible_joints.clone(),
        materials: piece.materials.clone(),
        glow: Vec3::ZERO,
        only_light: None,
        is_in_fog: false,
        vertices: piece.vertices.clone(),
        fitting: Fitting::default(),
    }
}

fn lighting(light: &PortraitLight) -> Lighting {
    Lighting {
        ambient: light.ambient.into(),
        lights: vec![SceneLight {
            colour: light.colour.into(),
            kind: LightKind::Directional {
                towards: Vec3::from(light.towards).normalize_or(Vec3::Z),
            },
            has_specular: true,
        }],
        brightest: light.brightest,
        shine: light.shine,
    }
}
