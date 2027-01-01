//! Disc scene pieces for the opening, desk and results. Bake each requested
//! material key once. Keep the root separate for spinning and moving actors.
use super::{Affine3A, Batch, Mat4, Texture, Vec3, effects, hud, opengl, transform, view};
use super::{Fighter, Model, Object};
use crate::game::Game;
use anyhow::{Context, Result};
use capsule_content::{asset::AssetReference, library::ContentLibrary};
use capsule_model::{
    light::{LightKind, SceneLight},
    material::{AlphaCombine, Material, TextureCoordinates},
    mesh::FaceCulling,
};
use capsule_model::{
    material::{ColourSource, TextureLayer},
    scene::{CameraMoment, SceneCamera, SceneFile},
};
use capsule_simulation::{
    battle::ShownBorg,
    unit::{AnimationFiles, UnitProfile},
};
use std::cell::RefCell;
use std::sync::Arc;

pub const ASPECT: f32 = 960. / 544.;
pub fn camera(c: CameraMoment) -> Mat4 {
    // The room is thousands of units across. Keep enough depth precision
    // for the thin surfaces of the lettering and desk props on Vita.
    opengl::perspective(c.field_of_view.to_radians(), ASPECT, c.near.max(96.), c.far)
        * Mat4::from_rotation_z(c.roll)
        * view::look_at_mat4(c.eye, c.focus, Vec3::Y)
}
pub fn scene(lib: &ContentLibrary, name: &str) -> Result<SceneFile> {
    let mut key = AssetReference::whole(name.to_owned().try_into()?);
    if name == "stff.pzz" {
        key.entry = Some(0);
    }
    lib.model::<SceneFile>(&key)
        .with_context(|| format!("Loading {name}"))
}

struct Part {
    place: Affine3A,
    looks: Vec<Vec<Layer>>,
    reflections: Vec<Mirror>,
}
struct Layer {
    pass: u8,
    cull: FaceCulling,
    write: bool,
    batch: Batch,
}

struct Mirror {
    batch: RefCell<Batch>,
    normals: Vec<Vec3>,
    colours: Vec<Vec3>,
    material: Material,
    cull: FaceCulling,
}

fn culling(cull: FaceCulling) -> i32 {
    match cull {
        FaceCulling::Back => 1,
        FaceCulling::Front => 2,
        FaceCulling::None => 0,
    }
}

fn colour(mat: &Material, vertex: Vec3) -> Vec3 {
    match mat.colour_source {
        ColourSource::Vertex => vertex,
        ColourSource::Material => mat.diffuse,
        ColourSource::Both => vertex * mat.diffuse,
    }
}

// Ambient multiplies the material's ambient channel; highlights are added
// separately from the diffuse colour. The highlight uses GX attenuation.
fn lit(lights: &[SceneLight], mat: &Material, n: Vec3, eye: Vec3, base: Vec3) -> Vec3 {
    if lights.is_empty() {
        return base;
    }
    let mut illumination = Vec3::ZERO;
    let mut shine = Vec3::ZERO;
    for light in lights {
        match light.kind {
            LightKind::Ambient => illumination += mat.ambient * light.colour,
            LightKind::Directional { towards } => {
                let dot = n.dot(towards).max(0.);
                illumination += dot * light.colour;
                if light.has_specular && mat.has_specular && dot > 0. {
                    let h = (eye + towards).normalize_or_zero();
                    let cosine = n.dot(h).clamp(0., 1.);
                    let square = cosine * cosine;
                    let denominator = square + mat.shininess * 0.5 * (1. - square);
                    if denominator > 0. {
                        shine += light.colour * (square / denominator);
                    }
                }
            }
            _ => {}
        }
    }
    let diffuse = if mat.is_lit {
        illumination.min(Vec3::ONE)
    } else {
        Vec3::ONE
    };
    (base * diffuse + shine.min(Vec3::ONE) * mat.specular).clamp(Vec3::ZERO, Vec3::ONE)
}

pub struct Pieces {
    _textures: Vec<Texture>,
    parts: Vec<Part>,
    pub camera: Option<SceneCamera>,
    lights: Vec<SceneLight>,
}
impl Pieces {
    pub fn new(mut scene: SceneFile, frames: impl Fn(usize) -> usize) -> Self {
        let mut meshes = vec![Vec::new(); scene.pieces.len()];
        let mut mirrors = meshes.clone();
        let eye = scene
            .camera
            .as_ref()
            .map_or(Vec3::ZERO, |c| c.moment(0, 449.).eye);
        let lights = std::mem::take(&mut scene.model.lights);
        let reflection = |mat: &Material| {
            mat.layers
                .first()
                .is_some_and(|l| l.coordinates == TextureCoordinates::Reflection)
        };
        for (i, m) in scene.model.meshes.iter_mut().enumerate() {
            let Some(list) = meshes.get_mut(m.part) else {
                continue;
            };
            let mat = &scene.model.materials[m.material];
            if reflection(mat)
                && m.vertices.len() <= 65535
                && m.indices.iter().all(|&n| (n as usize) < m.vertices.len())
            {
                mirrors[m.part].push(i);
                continue;
            }
            list.push(i);
            if mat.is_lit || mat.has_specular {
                let origin: Vec3 = scene.pieces[m.part].place().translation.into();
                let towards = (eye - origin).normalize_or_zero();
                for v in &mut m.vertices {
                    let rgb = lit(
                        &lights,
                        mat,
                        v.normal.normalize_or_zero(),
                        towards,
                        colour(mat, v.colour.truncate()),
                    );
                    v.colour = rgb.extend(v.colour.w);
                }
            }
        }
        for m in &mut scene.model.materials {
            if !reflection(m) && (m.is_lit || m.has_specular) {
                m.colour_source = ColourSource::Vertex;
            }
        }
        let mut textures = Vec::new();
        let mut keys = Vec::new();
        let mut upload = |l: &TextureLayer| {
            let Some(t) = scene.model.textures.get(l.texture) else {
                return 0;
            };
            // HSD materials often share the same atlas through distinct slots.
            let opaque = l.alpha == AlphaCombine::Keep;
            for &(slot, eq, solid, wrap, id) in &keys {
                let old: &capsule_model::texture::TextureImage = &scene.model.textures[slot];
                if eq == l.recolouring
                    && solid == opaque
                    && wrap == l.wrap
                    && (slot == l.texture
                        || (old.width == t.width && old.height == t.height && old.pixels == t.pixels))
                {
                    return id;
                }
            }
            let mut pixels = t.pixels.clone();
            if let Some(eq) = l.recolouring {
                hud::recolour(&mut pixels, eq);
            }
            if opaque {
                for px in pixels.chunks_exact_mut(4) {
                    px[3] = 255;
                }
            }
            let texture = Texture::new(t.width, t.height, &pixels);
            let id = texture.0;
            let [u, v] = l.wrap.map(|mode| match mode {
                super::TextureWrap::Repeat => 0,
                super::TextureWrap::Clamp => 1,
                super::TextureWrap::Mirror => 2,
            });
            unsafe { super::terrain_wrap(id, u, v) }
            keys.push((l.texture, l.recolouring, opaque, l.wrap, id));
            textures.push(texture);
            id
        };
        let parts = scene
            .pieces
            .iter()
            .enumerate()
            .map(|(i, p)| {
                let looks = (0..frames(i))
                    .map(|n| {
                        let shape = effects::bake(&scene, &meshes, &mut upload, Some(i), n as f32);
                        shape
                            .surfaces
                            .into_iter()
                            .map(|s| {
                                let mut batch = Batch {
                                    texture: s.texture,
                                    vertices: s.vertices,
                                    indices: s.indices,
                                    ..Default::default()
                                };
                                if batch.vertices.len() > 64 {
                                    batch.make_static();
                                }
                                Layer {
                                    pass: s.pass,
                                    cull: s.culling,
                                    write: s.writes_depth,
                                    batch,
                                }
                            })
                            .collect()
                    })
                    .collect();
                let place = p.place();
                let inverse = place.inverse();
                let reflections = mirrors[i]
                    .iter()
                    .map(|&index| {
                        let m = &scene.model.meshes[index];
                        let mat = &scene.model.materials[m.material];
                        let vertices = m
                            .vertices
                            .iter()
                            .map(|v| super::Vertex {
                                xyz: inverse.transform_point3(v.position).into(),
                                uv: [0.; 2],
                                colour: [255; 4],
                            })
                            .collect();
                        let batch = Batch {
                            vertices,
                            indices: m.indices.iter().map(|&n| n as u16).collect(),
                            texture: upload(&mat.layers[0]),
                            ..Default::default()
                        };
                        Mirror {
                            batch: RefCell::new(batch),
                            material: mat.clone(),
                            cull: mat.culling.unwrap_or(m.culling),
                            normals: m
                                .vertices
                                .iter()
                                .map(|v| inverse.transform_vector3(v.normal).normalize_or_zero())
                                .collect(),
                            colours: m
                                .vertices
                                .iter()
                                .map(|v| colour(mat, v.colour.truncate()))
                                .collect(),
                        }
                    })
                    .collect();
                Part {
                    place,
                    looks,
                    reflections,
                }
            })
            .collect();
        Self {
            parts,
            _textures: textures,
            camera: scene.camera,
            lights,
        }
    }
    pub fn view(&self, frame: f32) -> Result<CameraMoment> {
        Ok(self
            .camera
            .as_ref()
            .context("Missing title camera")?
            .moment(0, frame))
    }
    pub fn place(&self, id: usize) -> Affine3A {
        self.parts.get(id).map_or(Affine3A::IDENTITY, |p| p.place)
    }
    pub fn draw(&self, id: usize, look: usize, placement: Affine3A, camera: Mat4, depth: bool) {
        let Some(part) = self.parts.get(id) else { return };
        let Some(batches) = part.looks.get(look) else {
            return;
        };
        let matrix = camera * Mat4::from(placement);
        unsafe { transform(matrix.to_cols_array().as_ptr(), i32::from(depth)) }
        if !part.reflections.is_empty() {
            let right = camera.row(0).truncate().normalize_or_zero();
            let up = camera.row(1).truncate().normalize_or_zero();
            let eye = camera.inverse().project_point3(Vec3::new(0., 0., -1.));
            let view = (eye - Vec3::from(placement.translation)).normalize_or_zero();
            for m in &part.reflections {
                let mut batch = m.batch.borrow_mut();
                for ((v, n), base) in batch.vertices.iter_mut().zip(&m.normals).zip(&m.colours) {
                    let n = placement.transform_vector3(*n).normalize_or_zero();
                    v.uv = [0.5 + 0.5 * n.dot(right), 0.5 - 0.5 * n.dot(up)];
                    v.colour = lit(&self.lights, &m.material, n, view, *base)
                        .extend(m.material.alpha)
                        .to_array()
                        .map(|v| (255. * v + 0.5) as u8);
                }
                if depth {
                    unsafe { scene_pass(culling(m.cull), i32::from(m.material.writes_depth)) }
                }
                batch.draw();
            }
        }
        for layer in batches {
            if layer.pass >= 2 {
                unsafe { effect_pass(i32::from(layer.pass)) }
            }
            if depth {
                unsafe { scene_pass(culling(layer.cull), i32::from(layer.write)) }
            }
            layer.batch.draw();
            if layer.pass >= 2 {
                unsafe { effect_pass(-1) }
            }
        }
        if depth {
            unsafe { scene_pass(-1, 1) }
        }
    }
    pub fn show(&self, id: usize, camera: Mat4) {
        self.draw(id, 0, self.place(id), camera, true);
    }
}

unsafe extern "C" {
    fn clear_panel_depth();
    fn effect_pass(mode: i32);
    fn scene_pass(cull: i32, write: i32);
}

pub struct Figure {
    pub borg: ShownBorg,
    object: Object,
    model: Model,
    pose: Fighter,
    label: Option<Texture>,
}

impl Figure {
    pub fn load(game: &Game, name: &str) -> Result<Self> {
        let id = name.parse()?;
        let definition = game.index.borg(&id)?;
        let label = definition
            .name_pictures
            .get("sheet")
            .filter(|_| !game.index.entries[&id].name.is_ascii())
            .and_then(|picture| game.library.model::<SceneFile>(picture).ok())
            .and_then(|scene| scene.model.textures.into_iter().next())
            .map(|t| Texture::new(t.width, t.height, &t.pixels));
        let colour = definition.default_colour.clone();
        let asset = definition.appearances.get(&colour).context("Missing model")?;
        let mut model = game.library.model::<Model>(asset)?;
        let mut files = AnimationFiles::new(&game.library.assets);
        let profile = UnitProfile::load(&mut files, id, definition, model.skeleton.clone())?;
        let borg = ShownBorg::new(game.rules.clone(), Arc::new(profile), &colour, "idle")?;
        let textures: Vec<_> = model
            .textures
            .drain(..)
            .map(|t| Texture::new(t.width, t.height, &t.pixels))
            .collect();
        let mut object = Object::fighter(&model, &textures);
        object._textures = textures;
        Ok(Self {
            borg,
            model,
            object,
            label,
            pose: Fighter {
                appearance: None,
                joints: Vec::new(),
                held: Vec::new(),
            },
        })
    }
    pub fn draw(&mut self, camera: Mat4, place: Affine3A) {
        self.pose.joints.clear();
        self.pose
            .joints
            .extend_from_slice(self.borg.placed(place).joints());
        self.pose.held.clone_from(&self.borg.pose().held_parts);
        unsafe { transform(camera.to_cols_array().as_ptr(), 1) }
        self.object
            .draw_unit(&self.model, &self.pose, camera, &mut Default::default());
    }
    pub fn draw_label(&self) {
        if let Some(label) = &self.label {
            let mut batch = Batch {
                texture: label.0,
                ..Default::default()
            };
            batch.quad([79., 30., 252., 48.], [0., 0., 1., 1.], [255; 4]);
            let projection = opengl::orthographic(0., 960., 544., 0., -1., 1.);
            unsafe { transform(projection.to_cols_array().as_ptr(), 0) }
            batch.draw();
        }
    }
    pub fn preview(&mut self, camera: Mat4) {
        // The desk and preview use different projection matrices. Discard
        // only the desk depth so it cannot hide the foreground fighter.
        unsafe { clear_panel_depth() }
        self.draw(camera, Affine3A::IDENTITY);
        self.draw_label();
    }
}

pub fn logos(lib: &ContentLibrary) -> Result<impl Fn() + use<>> {
    let file = scene(lib, "titles.tpl")?;
    let image = file.model.textures.first().context("Opening logos")?;
    let texture = Texture::new(image.width, image.height, &image.pixels);
    let mut batch = Batch {
        texture: texture.0,
        ..Default::default()
    };
    let width = 544. * 4. / 3.;
    batch.quad(
        [(960. - width) * 0.5, 0., width, 544.],
        [0., 0., 1., 1.],
        [255; 4],
    );
    Ok(move || {
        let _keep = &texture;
        let projection = opengl::orthographic(0., 960., 544., 0., -1., 1.);
        unsafe { transform(projection.to_cols_array().as_ptr(), 0) }
        batch.draw();
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn highlights_can_light_channels_absent_from_the_gear_paint() {
        let lights = [SceneLight {
            kind: LightKind::Directional { towards: Vec3::Z },
            colour: Vec3::splat(0.5),
            has_specular: true,
        }];
        let mat = Material {
            has_specular: true,
            specular: Vec3::ONE,
            ..Default::default()
        };
        assert_eq!(
            lit(&lights, &mat, Vec3::Z, Vec3::Z, Vec3::X),
            Vec3::new(1., 0.5, 0.5)
        );
        assert_eq!(lit(&lights, &mat, -Vec3::Z, Vec3::Z, Vec3::X), Vec3::ZERO);
    }
}
