use capsule_model::light::{LightKind, SceneLight};
use capsule_model::material::{AlphaTest, BlendMode, ColourSource, DepthTest, DrawTurn, Material};
use capsule_model::mesh::{FaceCulling, Vertex};
use capsule_model::scene::{Fitting, Framing};
use capsule_modelling::view::OrbitCamera;
use capsule_render::scene::{CameraView, Lighting, Scene, SceneInstance, TranslucentOrder};
use glam::{Affine3A, Vec3};

use super::Shading;
use crate::free_view::{BACKGROUND, camera_view};
use crate::model_editor::opened::OpenedModel;

/// Light that comes from everywhere, in the studio.
const STUDIO_AMBIENT: Vec3 = Vec3::splat(0.42);
/// Lights of the studio: where each one is from the camera, X to its right, Y up and Z behind it, and how strong it is.
const STUDIO_LIGHTS: [(Vec3, f32); 2] = [
    (Vec3::new(-0.45, 0.65, 0.75), 0.62),
    (Vec3::new(0.8, -0.1, 0.4), 0.16),
];
/// Colour of the surfaces that are drawn plain.
const PLAIN_GREY: Vec3 = Vec3::splat(0.76);

/// The model at the moment it has reached.
pub(super) fn model_scene<'a>(opened: &'a OpenedModel, camera: CameraView, shading: Shading) -> Scene<'a> {
    let instances = match shading {
        Shading::Wire => Vec::new(),
        Shading::Rendered | Shading::Solid => instances(opened, &camera, shading),
    };
    let model = &opened.document().base.model;
    let has_lights = shading == Shading::Rendered && !model.lights.is_empty();
    Scene {
        lighting: if has_lights {
            Lighting::new(&model.lights)
        } else {
            studio(&opened.camera)
        },
        camera,
        instances,
        translucent_order: TranslucentOrder::FarthestFirst,
        fog: None,
        background: Some(BACKGROUND),
        shade: None,
        is_negative: false,
    }
}

/// What is behind a model, without any model.
pub(super) fn empty_scene() -> Scene<'static> {
    let camera = OrbitCamera::default();
    Scene {
        camera: camera_view(&camera, Framing::default()),
        lighting: Lighting::default(),
        instances: Vec::new(),
        translucent_order: TranslucentOrder::FarthestFirst,
        fog: None,
        background: Some(BACKGROUND),
        shade: None,
        is_negative: false,
    }
}

/// Lights that follow the camera.
fn studio(camera: &OrbitCamera) -> Lighting {
    let turn = camera.rotation();
    let lights = STUDIO_LIGHTS.map(|(towards, strength)| SceneLight {
        colour: Vec3::splat(strength),
        kind: LightKind::Directional {
            towards: turn * towards.normalize(),
        },
        has_specular: false,
    });
    Lighting {
        ambient: STUDIO_AMBIENT,
        lights: lights.into(),
        ..Lighting::default()
    }
}

/// Every part of the model that is seen.
fn instances<'a>(opened: &'a OpenedModel, camera: &CameraView, shading: Shading) -> Vec<SceneInstance<'a>> {
    let document = opened.document();
    let (meshes, materials) = (&opened.assembly().meshes, opened.materials());
    let movement = opened.session.state().played().map(|(_, movement)| movement);
    let frame = opened.timeline.frame;
    let view = Affine3A::from_mat4(camera.view());
    let parts = document.parts.iter().zip(&opened.pose().parts).enumerate();
    let mut first_joint = 0;
    parts
        .map(|(position, (part, pose))| {
            let own = movement.filter(|movement| movement.owner.part() == position);
            let own = own.map(|movement| &movement.animation);
            let piece = part.piece(first_joint);
            let mut pose = pose.clone();
            piece.face_camera(&mut pose, &view);
            first_joint += part.joints.len();
            let changed = match shading {
                Shading::Rendered => {
                    own.map(|movement| movement.changed_materials(materials, frame).collect())
                }
                Shading::Solid | Shading::Wire => {
                    Some((0..materials.len()).map(|material| (material, plain())).collect())
                }
            };
            let vertices: Option<Vec<(usize, Vec<Vertex>)>> =
                own.map(|movement| movement.changed_vertices(meshes, frame));
            SceneInstance {
                model: opened.resource(),
                first_joint: piece.first_joint,
                joints: piece.skeleton.skin(&pose.joints).collect(),
                visible_joints: pose.visible,
                materials: changed.unwrap_or_default(),
                glow: Vec3::ZERO,
                only_light: None,
                is_in_fog: false,
                vertices: vertices.unwrap_or_default(),
                fitting: Fitting::default(),
            }
        })
        .collect()
}

/// A material that only shows shapes.
fn plain() -> Material {
    Material {
        diffuse: PLAIN_GREY,
        ambient: PLAIN_GREY,
        specular: Vec3::ZERO,
        alpha: 1.0,
        shininess: 1.0,
        colour_source: ColourSource::Material,
        alpha_source: ColourSource::Material,
        is_lit: true,
        has_specular: false,
        blend: BlendMode::Opaque,
        turn: DrawTurn::First,
        alpha_test: AlphaTest::default(),
        depth_test: DepthTest::default(),
        writes_depth: true,
        culling: Some(FaceCulling::None),
        layers: Vec::new(),
    }
}
