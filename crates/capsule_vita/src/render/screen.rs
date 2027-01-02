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
/// Move a whole layer with its horizontal anchor, preserving object shapes.
pub fn held(camera: Mat4, side: f32) -> Mat4 {
    Mat4::from_translation(Vec3::X * (side * (1. - (4. / 3.) / ASPECT))) * camera
}
mod motion;
pub use motion::Motion;
pub fn camera(c: CameraMoment) -> Mat4 {
    // The room is thousands of units across. Keep enough depth precision
    // for the thin surfaces of the lettering and desk props on Vita.
    room_camera(c, 96.)
}
pub fn action_camera(c: CameraMoment) -> Mat4 {
    // The landing camera passes within 84 units of G RED's visor. The
    // normal desk near plane would expose the inside of his helmet.
    room_camera(c, 32.)
}
fn room_camera(c: CameraMoment, minimum: f32) -> Mat4 {
    opengl::perspective(c.field_of_view.to_radians(), ASPECT, c.near.max(minimum), c.far)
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

/// Stock menus use the original piece numbers. Decode only pieces with
/// samples, leaving the others empty. Edits can refer to any mesh index.
pub fn menu_scene(
    lib: &ContentLibrary,
    name: &str,
    last: usize,
    frames: impl Fn(usize) -> usize,
) -> Result<SceneFile> {
    let ids = (0..=last).filter(|&id| frames(id) != 0).collect();
    let file = selected_scene(lib, name, &ids)?;
    checkpoint!(
        "Menu {name}: {} pieces, {} bytes",
        ids.len(),
        file.model.byte_count()
    );
    Ok(file)
}

pub(crate) fn selected_scene(
    lib: &ContentLibrary,
    name: &str,
    ids: &std::collections::BTreeSet<usize>,
) -> Result<SceneFile> {
    let key = AssetReference::whole(name.to_owned().try_into()?);
    if !crate::game::stock_model(lib, &key)? {
        return scene(lib, name);
    }
    SceneFile::archive_pieces(&lib.assets.read(&key)?, ids).with_context(|| format!("Loading {name}"))
}

// The first five room pieces are untextured effects with moving joints
// and opacity keys. Keep one set of vertices per surface for all frames.
struct Glow {
    joint: usize,
    material: Material,
    key: usize,
    alpha: Vec<f32>,
    batch: Batch,
}
pub struct Reveal {
    pieces: Vec<(capsule_model::scene::ScenePiece, Vec<Glow>)>,
}
impl Reveal {
    pub fn new(scene: &SceneFile) -> Self {
        let pieces = scene
            .pieces
            .iter()
            .take(5)
            .enumerate()
            .map(|(id, p)| {
                let layers = scene
                    .model
                    .meshes
                    .iter()
                    .filter(|m| m.part == id)
                    .filter_map(|m| {
                        let joint = m.joint.checked_sub(p.first_joint)?;
                        let material = scene.model.materials.get(m.material)?.clone();
                        if m.vertices.len() > 65535
                            || m.indices.iter().any(|&n| n as usize >= m.vertices.len())
                        {
                            return None;
                        }
                        let vertices = m
                            .vertices
                            .iter()
                            .map(|v| super::Vertex {
                                xyz: v.position.into(),
                                uv: [0.; 2],
                                colour: [255; 4],
                            })
                            .collect();
                        let indices = m.indices.iter().map(|&n| n as u16).collect();
                        let alpha = m.vertices.iter().map(|v| v.colour.w).collect();
                        Some(Glow {
                            joint,
                            material,
                            key: m.material,
                            alpha,
                            batch: Batch {
                                vertices,
                                indices,
                                ..Default::default()
                            },
                        })
                    })
                    .collect();
                (p.clone(), layers)
            })
            .collect();
        Self { pieces }
    }
    pub fn draw(&mut self, id: usize, tick: u32, anchor: Option<Affine3A>, moment: CameraMoment) {
        let Some((part, layers)) = self.pieces.get_mut(id) else {
            return;
        };
        let Some(animation) = part.animations.first() else {
            return;
        };
        let t = tick as f32;
        let mut pose = part.pose(&capsule_model::scene::PieceMoment {
            animation: Some((animation, t)),
            ..Default::default()
        });
        if let Some(anchor) = anchor {
            let root = anchor * pose.joints[0].inverse();
            for joint in &mut pose.joints {
                *joint = root * *joint;
            }
            let view = Affine3A::from_mat4(view::look_at_mat4(moment.eye, moment.focus, Vec3::Y));
            part.face_camera(&mut pose, &view);
        }
        let camera = camera(moment);
        let joints: Vec<_> = part
            .skeleton
            .skin(&pose.joints)
            .map(|j| camera * Mat4::from(j.skin))
            .collect();
        for layer in layers {
            if !pose.visible.get(layer.joint).copied().unwrap_or(false) {
                continue;
            }
            let sampled = animation
                .material(layer.key)
                .map(|m| m.sample(t, &layer.material));
            let mat = sampled.as_ref().unwrap_or(&layer.material);
            if mat.alpha <= 0. {
                continue;
            }
            let rgb = mat.diffuse.to_array().map(|f| (f * 255.) as u8);
            for (v, alpha) in layer.batch.vertices.iter_mut().zip(&layer.alpha) {
                v.colour = [rgb[0], rgb[1], rgb[2], (alpha * mat.alpha * 255.) as u8];
            }
            unsafe {
                transform(joints[layer.joint].to_cols_array().as_ptr(), 0);
                effect_pass(effects::pass(mat.blend).into());
            }
            layer.batch.draw();
        }
        unsafe { effect_pass(-1) }
    }
}

struct Part {
    place: Affine3A,
    looks: Vec<Vec<Layer>>,
    reflections: Vec<Mirror>,
}
struct Layer {
    joint: usize,
    pass: u8,
    cull: FaceCulling,
    write: bool,
    batch: Batch,
}

/// The force selector moves rigid surfaces independently while their
/// material colours stay fixed. Bake the geometry once at tick zero.
pub struct Backdrop {
    piece: usize,
    frames: Vec<Vec<Affine3A>>,
}

impl Backdrop {
    pub fn prepare(file: &SceneFile, piece: usize, ticks: usize) -> Option<Self> {
        if ticks == 0 {
            return None;
        }
        let part = file.pieces.get(piece)?;
        let animation = part.animations.first()?;
        // Edited scenes with blended vertices or changing topology need
        // the ordinary per-frame bake.
        if !animation.shapes.is_empty()
            || !animation.visibility.is_empty()
            || file.model.meshes.iter().filter(|m| m.part == piece).any(|m| {
                m.vertices
                    .iter()
                    .any(|v| v.joints[0] as usize != m.joint || v.weights[0] != 1.)
            })
        {
            return None;
        }
        let pose = |tick: usize| {
            part.pose(&capsule_model::scene::PieceMoment {
                animation: Some((animation, tick as f32)),
                ..Default::default()
            })
            .joints
        };
        let first = pose(0);
        let root = *first.first()?;
        // bake_at strips the root and applies the initial skin. Undo the
        // first pose before applying the new one, preserving the bind pose.
        let from_first: Vec<_> = first.iter().map(|m| m.inverse() * root).collect();
        if from_first.iter().any(|m| !m.is_finite()) {
            return None;
        }
        let frames = (0..ticks)
            .map(|t| {
                let mut joints = pose(t);
                for (joint, from) in joints.iter_mut().zip(&from_first) {
                    *joint *= *from;
                }
                joints
            })
            .collect();
        Some(Self { piece, frames })
    }

    fn joints(&self, tick: u32) -> &[Affine3A] {
        &self.frames[tick as usize % self.frames.len()]
    }

    pub fn draw(&self, art: &Pieces, tick: u32, camera: Mat4) {
        self.draw_look(art, tick, camera, 0);
    }

    pub fn draw_look(&self, art: &Pieces, tick: u32, camera: Mat4, look: usize) {
        let joints = self.joints(tick);
        let Some(layers) = art.parts.get(self.piece).and_then(|p| p.looks.get(look)) else {
            return;
        };
        // The opaque drum and back plate occur halfway through the file.
        // Draw them first, then the translucent wash and additive grid.
        for opaque in [true, false] {
            for layer in layers.iter().filter(|l| (l.pass == 0) == opaque) {
                let Some(joint) = joints.get(layer.joint) else {
                    continue;
                };
                let matrix = camera * Mat4::from(*joint);
                unsafe {
                    transform(matrix.to_cols_array().as_ptr(), 1);
                    effect_pass(layer.pass.into());
                    scene_pass(culling(layer.cull), i32::from(layer.write));
                }
                layer.batch.draw();
            }
        }
        unsafe {
            effect_pass(-1);
            scene_pass(-1, 1);
        }
        clear_depth();
    }
}

struct Mirror {
    batch: RefCell<Batch>,
    normals: Vec<Vec3>,
    colours: Vec<Vec3>,
    material: Material,
    cull: FaceCulling,
}

pub(super) fn culling(cull: FaceCulling) -> i32 {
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
    shade(lights, mat, n, eye, base, false)
}

fn shade(lights: &[SceneLight], mat: &Material, n: Vec3, eye: Vec3, base: Vec3, flat: bool) -> Vec3 {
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
                    if flat {
                        // scene.wgsl: the fixed front camera sees each
                        // vertex of the wide menu frame at a different angle.
                        shine += light.colour * cosine.powf(mat.shininess.max(1.));
                    } else {
                        let square = cosine * cosine;
                        let denominator = square + mat.shininess * 0.5 * (1. - square);
                        if denominator > 0. {
                            shine += light.colour * (square / denominator);
                        }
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
    pending: Vec<(u32, u32, Vec<u8>, [i32; 2])>,
    parts: Vec<Part>,
    pub camera: Option<SceneCamera>,
    lights: Vec<SceneLight>,
}
impl Pieces {
    pub fn miniatures(lib: &ContentLibrary, selected: &std::collections::BTreeSet<usize>) -> Result<Self> {
        let mut pieces = Self::prepare_miniatures(lib, selected)?;
        pieces.upload();
        Ok(pieces)
    }
    pub fn prepare_miniatures(
        lib: &ContentLibrary,
        selected: &std::collections::BTreeSet<usize>,
    ) -> Result<Self> {
        crate::game::check_memory()?;
        let file = selected_scene(lib, "unitall_mdl.arc", selected)?;
        checkpoint!(
            "Squad miniatures: {} pictures, {} bytes",
            selected.len(),
            file.model.byte_count()
        );
        Ok(Self::prepare(file, |i| usize::from(selected.contains(&i))))
    }

    pub fn has_miniature(&self, id: usize) -> bool {
        self.parts.get(id).is_some_and(|p| !p.looks.is_empty())
    }

    // Both sets come from the same unitall archive. The display thread has
    // already resolved their texture indices to GL names. Move the matching
    // geometry and its owning textures together, without rebinding either.
    pub fn add_miniatures(&mut self, mut extra: Self) {
        debug_assert!(self.pending.is_empty() && extra.pending.is_empty());
        debug_assert_eq!(self.parts.len(), extra.parts.len());
        for (part, new) in self.parts.iter_mut().zip(extra.parts) {
            if !new.looks.is_empty() {
                debug_assert!(part.looks.is_empty());
                *part = new;
            }
        }
        self._textures.append(&mut extra._textures);
    }

    /// After VS, release opposing squads without dropping textures shared
    /// with a local miniature. Piece numbers still index the original archive.
    pub(super) fn keep_miniatures(mut self, selected: &std::collections::BTreeSet<usize>) -> Self {
        let mut used = std::collections::BTreeSet::new();
        for (id, part) in self.parts.iter_mut().enumerate() {
            if selected.contains(&id) {
                used.extend(part.looks.iter().flatten().map(|l| l.batch.texture));
                used.extend(part.reflections.iter().map(|m| m.batch.borrow().texture));
            } else {
                part.looks.clear();
                part.reflections.clear();
            }
        }
        self._textures.retain(|texture| used.contains(&texture.0));
        self
    }

    /// The shell varies with its colour and the miniature faces the camera.
    pub fn prepare_crystal(lib: &ContentLibrary, id: &str, colour: usize) -> Result<Self> {
        let number = if id == "pl0204" {
            "020d"
        } else {
            id.strip_prefix("pl").context("Crystal borg")?
        };
        let file = scene(lib, &format!("it{number}_mdl.arz"))?;
        Ok(Self::sampled(
            file,
            |i| if i == colour { 5 } else { usize::from(i == 6) },
            |_, n| [0., n as f32, 0.],
        ))
    }
    pub fn radius(&self, id: usize) -> f32 {
        self.parts
            .get(id)
            .and_then(|p| p.looks.first())
            .into_iter()
            .flatten()
            .flat_map(|layer| &layer.batch.vertices)
            .map(|v| Vec3::from(v.xyz).length_squared())
            .fold(0., f32::max)
            .sqrt()
    }

    #[cfg(test)]
    pub(crate) fn distinct_looks(&self, id: usize) -> usize {
        self.parts[id]
            .looks
            .iter()
            .map(|layers| {
                layers
                    .iter()
                    .flat_map(|l| &l.batch.vertices)
                    .map(|v| (v.uv.map(f32::to_bits), v.colour))
                    .collect::<Vec<_>>()
            })
            .collect::<std::collections::BTreeSet<_>>()
            .len()
    }
    pub fn new(scene: SceneFile, frames: impl Fn(usize) -> usize) -> Self {
        let mut pieces = Self::prepare(scene, frames);
        pieces.upload();
        pieces
    }
    // Model and texture conversion can run in a loader. Only upload needs
    // the display thread's GL context.
    pub fn prepare(scene: SceneFile, frames: impl Fn(usize) -> usize) -> Self {
        Self::sampled(scene, frames, |_, n| [n as f32; 3])
    }
    pub fn sampled(
        scene: SceneFile,
        frames: impl Fn(usize) -> usize,
        moments: impl Fn(usize, usize) -> [f32; 3],
    ) -> Self {
        Self::sampled_lit(scene, frames, moments, &[], &[])
    }

    /// Some menu pieces animate the diffuse and ambient material colours.
    /// Light those samples before baking the vertex colour for each look.
    pub fn sampled_lit(
        mut scene: SceneFile,
        frames: impl Fn(usize) -> usize,
        moments: impl Fn(usize, usize) -> [f32; 3],
        relight: &[usize],
        front: &[usize],
    ) -> Self {
        let mut meshes = vec![Vec::new(); scene.pieces.len()];
        let mut mirrors = meshes.clone();
        let eye = scene
            .camera
            .as_ref()
            .map_or(Vec3::ZERO, |c| c.moment(0, 449.).eye);
        let lights = std::mem::take(&mut scene.model.lights);
        let mut animated = Vec::new();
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
                if (relight.contains(&m.part) || front.contains(&m.part))
                    && mat.colour_source == ColourSource::Material
                    && let Some(track) = scene.pieces[m.part]
                        .animations
                        .first()
                        .and_then(|a| a.material(m.material))
                {
                    animated.push((m.part, i, towards, mat.clone(), track.clone()));
                    continue;
                }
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
        let images = std::mem::take(&mut scene.model.textures);
        let mut textures = Vec::new();
        let mut keys = Vec::new();
        let mut upload = |l: &TextureLayer| {
            let Some(t) = images.get(l.texture) else {
                return 0;
            };
            // HSD materials often share the same atlas through distinct slots.
            let opaque = l.alpha == AlphaCombine::Keep;
            for &(slot, eq, solid, wrap, id) in &keys {
                let old: &capsule_model::texture::TextureImage = &images[slot];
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
            let id = textures.len() as u32 + 1;
            let [u, v] = l.wrap.map(|mode| match mode {
                super::TextureWrap::Repeat => 0,
                super::TextureWrap::Clamp => 1,
                super::TextureWrap::Mirror => 2,
            });
            keys.push((l.texture, l.recolouring, opaque, l.wrap, id));
            textures.push((t.width, t.height, pixels, [u, v]));
            id
        };
        let parts = (0..scene.pieces.len())
            .map(|i| {
                let looks = (0..frames(i))
                    .map(|n| {
                        let moment = moments(i, n);
                        for &(part, mesh, eye, ref base, ref track) in &animated {
                            if part != i {
                                continue;
                            }
                            let mat = track.sample(moment[1], base);
                            let flat = front.contains(&i);
                            for v in &mut scene.model.meshes[mesh].vertices {
                                let towards = if flat {
                                    (-v.position).normalize_or_zero()
                                } else {
                                    eye
                                };
                                let rgb = shade(
                                    &lights,
                                    &mat,
                                    v.normal.normalize_or_zero(),
                                    towards,
                                    mat.diffuse,
                                    flat,
                                );
                                v.colour = rgb.extend(v.colour.w);
                            }
                        }
                        let shape = effects::bake_at(&scene, &meshes, &mut upload, Some(i), moment);
                        shape
                            .surfaces
                            .into_iter()
                            .map(|s| {
                                let batch = Batch {
                                    texture: s.texture,
                                    vertices: s.vertices,
                                    indices: s.indices,
                                    ..Default::default()
                                };
                                Layer {
                                    joint: s.joint,
                                    pass: s.pass,
                                    cull: s.culling,
                                    write: s.writes_depth,
                                    batch,
                                }
                            })
                            .collect()
                    })
                    .collect();
                let place = scene.pieces[i].place();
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
            _textures: Vec::new(),
            pending: textures,
            camera: scene.camera,
            lights,
        }
    }
    /// Fit an unrotated menu piece before uploading it. Opening a frame at
    /// its seam keeps the two end caps and any lettering at their native size.
    pub fn reach(&mut self, id: usize, origin: Vec3, camera: Mat4, seam: Option<f32>) {
        use capsule_model::scene::{Filling, Fitting};
        use glam::Vec2;
        let change = Fitting {
            filling: Filling::Reaching,
            seam,
            ..Default::default()
        }
        .change(Vec2::new(ASPECT * 0.75, 1.));
        let Some(part) = self.parts.get_mut(id) else {
            return;
        };
        let fit = |batch: &mut Batch| {
            for v in &mut batch.vertices {
                let point = origin + Vec3::from(v.xyz);
                let p = camera.project_point3(point).truncate();
                // For this perspective camera w = -z. Only X changes, so
                // the same fitted vertices work at every row height.
                v.xyz[0] += (change.apply(p).x - p.x) * -point.z / camera.x_axis.x;
            }
        };
        for layer in part.looks.iter_mut().flatten() {
            fit(&mut layer.batch);
        }
        for mirror in &mut part.reflections {
            fit(mirror.batch.get_mut());
        }
    }
    pub fn upload(&mut self) {
        for (w, h, pixels, [u, v]) in self.pending.drain(..) {
            let texture = Texture::new(w, h, &pixels);
            unsafe { super::terrain_wrap(texture.0, u, v) }
            self._textures.push(texture);
        }
        let bind = |batch: &mut Batch| {
            if batch.texture > 0 {
                batch.texture = self._textures[batch.texture as usize - 1].0;
            }
        };
        for part in &mut self.parts {
            for layer in part.looks.iter_mut().flatten() {
                bind(&mut layer.batch);
                if layer.batch.vertices.len() > 64 {
                    layer.batch.make_static();
                }
            }
            for mirror in &mut part.reflections {
                bind(mirror.batch.get_mut());
            }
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
        self.draw_except(id, look, placement, camera, depth, &[])
    }
    pub fn paint(
        &self,
        id: usize,
        look: usize,
        placement: Affine3A,
        camera: Mat4,
        depth: bool,
        rgba: [f32; 4],
    ) {
        unsafe { scene_colour(rgba.as_ptr()) }
        self.draw(id, look, placement, camera, depth);
        unsafe { scene_colour(std::ptr::null()) }
    }
    pub fn draw_except(
        &self,
        id: usize,
        look: usize,
        placement: Affine3A,
        camera: Mat4,
        depth: bool,
        omit: &[usize],
    ) {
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
            if omit.contains(&layer.joint) {
                continue;
            }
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
    pub fn shade(&self, id: usize, placement: Affine3A, camera: Mat4) {
        unsafe { super::terrain_layer(4) }
        self.draw(id, 0, placement, camera, false);
        unsafe { super::terrain_layer(0) }
    }
    pub fn decal(&self, id: usize, camera: Mat4) {
        let Some(layers) = self.parts.get(id).and_then(|p| p.looks.first()) else {
            return;
        };
        // Use a small, fixed depth separation in clip space. A slope-based
        // polygon offset can pull long, nearly edge-on room shadows through
        // furniture during the low landing shots.
        let bias = Mat4::from_translation(Vec3::NEG_Z * (1. / 131072.));
        let matrix = bias * camera * Mat4::from(self.place(id));
        unsafe { transform(matrix.to_cols_array().as_ptr(), 1) }
        for layer in layers {
            unsafe {
                scene_pass(culling(layer.cull), 0);
                super::terrain_layer(4);
            }
            layer.batch.draw();
        }
        unsafe {
            super::terrain_layer(0);
            scene_pass(-1, 1);
        }
    }
    pub fn shadow(&self, id: usize, look: usize, place: Affine3A, camera: Mat4) {
        let Some(layers) = self.parts.get(id).and_then(|p| p.looks.get(look)) else {
            return;
        };
        let matrix = camera * Mat4::from(place);
        unsafe {
            transform(matrix.to_cols_array().as_ptr(), 1);
            map_shadow(1);
        }
        for layer in layers {
            layer.batch.draw();
        }
        unsafe {
            map_shadow(0);
        }
    }

    // The pre-battle rays share a small mesh. Submit all visible copies
    // together instead of switching the transform for each one.
    pub fn copies(&self, id: usize, places: &[Affine3A], camera: Mat4) {
        let Some(layers) = self.parts.get(id).and_then(|p| p.looks.first()) else {
            return;
        };
        unsafe { transform(camera.to_cols_array().as_ptr(), 0) }
        for layer in layers {
            let source = &layer.batch;
            if source.vertices.is_empty() {
                continue;
            }
            let mut batch = Batch {
                texture: source.texture,
                ..Default::default()
            };
            if layer.pass >= 2 {
                unsafe { effect_pass(layer.pass.into()) }
            }
            for &p in places {
                if batch.vertices.len() + source.vertices.len() > 65535 {
                    break;
                }
                let start = batch.vertices.len() as u16;
                batch
                    .vertices
                    .extend(source.vertices.iter().map(|v| super::Vertex {
                        xyz: p.transform_point3(v.xyz.into()).into(),
                        ..*v
                    }));
                batch.indices.extend(source.indices.iter().map(|i| start + *i));
            }
            batch.draw();
            if layer.pass >= 2 {
                unsafe { effect_pass(-1) }
            }
        }
    }
}

unsafe extern "C" {
    fn map_shadow(enabled: i32);
    fn scene_colour(rgba: *const f32);
    fn clear_panel_depth();
    fn effect_pass(mode: i32);
    pub(super) fn scene_pass(cull: i32, write: i32);
    fn warp_white(enabled: i32);
}

pub fn clear_depth() {
    unsafe { clear_panel_depth() }
}

/// The same two attack symbols as the battle HUD, for the borg data sheet.
pub struct AttackButtons {
    _texture: Texture,
    icons: [Batch; 2],
}

pub struct SelectorButtons {
    _texture: Texture,
    icons: [Batch; 3],
}
impl SelectorButtons {
    pub fn new() -> Self {
        let texture = Texture::new(256, 64, &hud::button_strip(true));
        let icons = [2, 1, 3].map(|symbol| {
            let mut batch = Batch {
                texture: texture.0,
                ..Default::default()
            };
            for tile in [0, symbol] {
                batch.quad(
                    [-5.7, 5.7, 11.4, -11.4],
                    [tile as f32 * 0.25, 0., 0.25, 1.],
                    [255; 4],
                );
            }
            batch
        });
        Self {
            _texture: texture,
            icons,
        }
    }
    pub fn draw(&self, index: usize, place: Affine3A, camera: Mat4) {
        let matrix = camera * Mat4::from(place);
        unsafe { transform(matrix.to_cols_array().as_ptr(), 0) }
        self.icons[index].draw();
    }
}
impl AttackButtons {
    pub fn new() -> Self {
        let texture = Texture::new(256, 64, &hud::buttons());
        let icons = std::array::from_fn(|i| {
            let mut batch = Batch {
                texture: texture.0,
                ..Default::default()
            };
            for tile in [0, i + 1] {
                batch.quad(
                    [-82., 82., 164., -164.],
                    [tile as f32 * 0.25, 0., 0.25, 1.],
                    [255; 4],
                );
            }
            batch
        });
        Self {
            _texture: texture,
            icons,
        }
    }
    pub fn draw(&self, special: bool, place: Affine3A, camera: Mat4) {
        let matrix = camera * Mat4::from(place);
        unsafe { transform(matrix.to_cols_array().as_ptr(), 0) }
        self.icons[usize::from(special)].draw();
    }
}

pub struct Figure {
    pub borg: ShownBorg,
    object: Object,
    model: Model,
    pose: Fighter,
    label: Option<Texture>,
}

// Kept separate from Figure so workers only deal with native memory.
pub struct FigureData {
    borg: ShownBorg,
    object: Object,
    model: Model,
    label: Option<capsule_model::texture::TextureImage>,
}

impl FigureData {
    pub fn load(game: &Game, name: &str, opening: bool) -> Result<Self> {
        Self::prepare(game, name, opening, None, !opening)
    }
    pub fn for_preview(game: &Game, name: &str, colour: Option<&str>) -> Result<Self> {
        Self::prepare(game, name, false, colour, true)
    }
    pub fn reward(game: &Game, name: &str, colour: &str) -> Result<Self> {
        Self::prepare(game, name, false, Some(colour), false)
    }
    fn prepare(
        game: &Game,
        name: &str,
        opening: bool,
        variant: Option<&str>,
        show_label: bool,
    ) -> Result<Self> {
        let id = name.parse()?;
        let mut definition = game.index.borg(&id)?;
        let label = definition
            .name_pictures
            .get("sheet")
            .filter(|_| show_label && !game.index.entries[&id].name.is_ascii())
            .and_then(|picture| game.library.model::<SceneFile>(picture).ok())
            .and_then(|scene| scene.model.textures.into_iter().next());
        let colour = variant.unwrap_or(&definition.default_colour).to_owned();
        let asset = definition.appearances.get(&colour).context("Missing model")?;
        let model = crate::game::fighter_model(&game.library, asset)?;
        // A displayed borg never runs the combat action graph. Preserve
        // ancillary clips referenced by routines, but skip attack sequences.
        definition.sequences.retain(|name, _| {
            name == "idle" || opening && name.starts_with("opening_") || !opening && name == "victory"
        });
        let mut files = AnimationFiles::new(&game.library.assets);
        let profile = UnitProfile::load(&mut files, id, definition, model.skeleton.clone())?;
        let borg = ShownBorg::new(game.rules.clone(), Arc::new(profile), &colour, "idle")?;
        // One-based indices are replaced with actual handles on upload.
        let mut object = Object::fighter_data(&model, |i| i as u32 + 1);
        object.skin = object
            .batches
            .iter_mut()
            .map(|b| {
                let mesh = &model.meshes[b.mesh];
                let layers = &model.materials[mesh.material].layers;
                if !opening && layers.len() == 1 && layers[0].coordinates == TextureCoordinates::Reflection {
                    super::Skin::reflected(b, mesh)
                } else {
                    super::Skin::for_display(b, mesh, model.skeleton.joints.len())
                }
            })
            .collect();
        Ok(Self {
            borg,
            model,
            object,
            label,
        })
    }
    pub fn upload(mut self) -> FigureUpload {
        let images = std::mem::take(&mut self.model.textures).into_iter();
        FigureUpload {
            data: self,
            images,
            next: 0,
        }
    }
}

pub struct FigureUpload {
    data: FigureData,
    images: std::vec::IntoIter<capsule_model::texture::TextureImage>,
    next: usize,
}
impl FigureUpload {
    pub fn step(&mut self) -> bool {
        let object = &mut self.data.object;
        let mut bytes = 0;
        for image in self.images.by_ref().take(3) {
            bytes += image.pixels.len();
            object
                ._textures
                .push(Texture::new(image.width, image.height, &image.pixels));
            if bytes >= 128 * 1024 {
                return false;
            }
        }
        if !self.images.as_slice().is_empty() {
            return false;
        }
        let stop = (self.next + 8).min(object.batches.len());
        for i in self.next..stop {
            let batch = &mut object.batches[i];
            if batch.texture != 0 {
                batch.texture = object
                    ._textures
                    .get(batch.texture as usize - 1)
                    .map_or(0, |t| t.0);
            }
            if batch.part == 0 && object.skin[i].joint().is_some() {
                batch.make_static();
            }
        }
        self.next = stop;
        stop == object.batches.len()
    }
    pub fn finish(mut self) -> Figure {
        while !self.step() {}
        let FigureData {
            borg,
            model,
            object,
            label,
        } = self.data;
        Figure {
            borg,
            model,
            object,
            label: label.map(|t| Texture::new(t.width, t.height, &t.pixels)),
            pose: Fighter {
                appearance: None,
                joints: Vec::new(),
                held: Vec::new(),
                copies: Vec::new(),
            },
        }
    }
}
impl Figure {
    pub fn draw(&mut self, camera: Mat4, place: Affine3A) {
        self.pose
            .set_pose(&self.borg.placed(place), &self.borg.pose().held_parts);
        unsafe { transform(camera.to_cols_array().as_ptr(), 1) }
        let mut stats = Default::default();
        if self
            .object
            .draw_unit(&self.model, &self.pose, camera, &mut stats, false)
        {
            self.object
                .draw_unit(&self.model, &self.pose, camera, &mut stats, true);
        }
    }
    pub fn warp(&mut self, camera: Mat4, place: Affine3A) {
        unsafe { warp_white(1) }
        self.draw(camera, place);
        unsafe { warp_white(0) }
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
    picture(lib, "titles.tpl")
}

fn vitagl_image() -> Result<capsule_model::texture::TextureImage> {
    use capsule_model::source::{Decode, SourceFile};
    Ok(capsule_model::texture::TextureImage::decode(&SourceFile::alone(
        include_bytes!("../../../../vita/vitagl.png"),
    ))?)
}

/// The mark is already sampled at display resolution, with transparent
/// padding on every side. Keep the quad on pixel boundaries during fades.
pub fn vitagl_logo() -> Result<impl FnMut(u8) + use<>> {
    let image = vitagl_image()?;
    let texture = Texture::new(image.width, image.height, &image.pixels);
    let mut batch = Batch {
        texture: texture.0,
        ..Default::default()
    };
    let (w, h) = (image.width as f32, image.height as f32);
    batch.quad(
        [(960. - w) * 0.5, (544. - h) * 0.5, w, h],
        [0., 0., 1., 1.],
        [255; 4],
    );
    let projection = opengl::orthographic(0., 960., 544., 0., -1., 1.);
    Ok(move |opacity| {
        let _keep = &texture;
        for v in &mut batch.vertices {
            v.colour[3] = opacity;
        }
        unsafe {
            transform(projection.to_cols_array().as_ptr(), 0);
            effect_pass(1);
        }
        batch.draw();
        unsafe { effect_pass(-1) }
    })
}

/// The title demonstration has a small picture anchored to the lower
/// left corner of the viewport, in the original 640 by 480 coordinates.
pub fn demo_logo(
    lib: &ContentLibrary,
    name: &str,
    area: [f32; 4],
    place: [f32; 3],
    size: [f32; 2],
) -> Result<impl Fn() + use<>> {
    let file = scene(lib, name)?;
    let image = file.model.textures.first().context("Missing demo logo")?;
    let texture = Texture::new(image.width, image.height, &image.pixels);
    let mut batch = Batch {
        texture: texture.0,
        ..Default::default()
    };
    let unit = 544. / 480.;
    let (w, h) = (image.width as f32, image.height as f32);
    batch.quad(
        [place[0] * unit, -place[1] * unit, size[0] * unit, size[1] * unit],
        [area[0] / w, area[1] / h, area[2] / w, area[3] / h],
        [255; 4],
    );
    Ok(move || {
        let _keep = &texture;
        let projection = opengl::orthographic(0., 960., 544., 0., -1., 1.);
        unsafe { transform(projection.to_cols_array().as_ptr(), 0) }
        batch.draw();
    })
}

/// Fit the entire 4:3 picture including the lettering at the edges.
pub fn picture(lib: &ContentLibrary, name: &str) -> Result<impl Fn() + use<>> {
    let file = scene(lib, name)?;
    let image = file.model.textures.first().context("Missing picture")?;
    let texture = Texture::new(image.width, image.height, &image.pixels);
    let mut batch = Batch {
        texture: texture.0,
        ..Default::default()
    };
    let (width, height) = (544. * 4. / 3., 544.);
    batch.quad(
        [(960. - width) * 0.5, (544. - height) * 0.5, width, height],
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
    #[ignore = "requires CAPSULE_DISC and CAPSULE_CACHE"]
    fn selector_backdrop_runs_all_120_poses_with_one_mesh_per_surface() -> Result<()> {
        use std::path::Path;
        let disc = std::env::var_os("CAPSULE_DISC").context("disc")?;
        let cache = std::env::var_os("CAPSULE_CACHE").context("cache")?;
        let (lib, _) = crate::cache::load(crate::paths(disc.into(), "../../content"), Path::new(&cache))?;
        let file = selected_scene(&lib, "vsel01_mdl.arc", &[98].into_iter().collect())?;
        let back = Backdrop::prepare(&file, 98, 120).context("Rigid selector background")?;
        let part = &file.pieces[98];
        let pose = |tick| {
            part.pose(&capsule_model::scene::PieceMoment {
                animation: Some((&part.animations[0], tick as f32)),
                ..Default::default()
            })
        };
        let start = pose(0);
        for tick in 0..120 {
            let joints = back.joints(tick);
            assert_ne!(joints, back.joints(tick + 1));
            let target = pose(tick);
            for (i, joint) in joints.iter().enumerate() {
                let world = *joint * start.joints[0].inverse() * start.joints[i];
                assert!(world.abs_diff_eq(target.joints[i], 0.001));
            }
        }
        assert_eq!(back.joints(0), back.joints(120));
        let art = Pieces::sampled(file, |i| usize::from(i == 98), |_, _| [0., 3., 0.]);
        let layers = &art.parts[98].looks[0];
        assert_eq!(layers.len(), 14);
        assert_eq!(layers.iter().filter(|l| l.pass == 0).count(), 2);
        assert_eq!(layers.iter().filter(|l| l.pass == 2).count(), 11);
        Ok(())
    }

    #[test]
    fn startup_mark_is_black_with_transparent_antialiased_edges() -> Result<()> {
        let image = vitagl_image()?;
        assert_eq!([image.width, image.height], [456, 208]);
        let mut alpha = [false; 256];
        for (i, px) in image.pixels.chunks_exact(4).enumerate() {
            assert_eq!(px[..3], [0; 3]);
            alpha[px[3] as usize] = true;
            if matches!(i % 456, 0 | 455) || matches!(i / 456, 0 | 207) {
                assert_eq!(px[3], 0);
            }
        }
        assert!(alpha[0] && alpha[255] && alpha.iter().filter(|&&present| present).count() > 100);
        Ok(())
    }
    #[test]
    #[ignore = "requires CAPSULE_DISC and CAPSULE_CACHE"]
    fn collection_figures_and_victories() -> Result<()> {
        let disc = std::env::var_os("CAPSULE_DISC").context("disc")?;
        let cache = std::env::var_os("CAPSULE_CACHE").context("cache")?;
        let game = Game::load(
            crate::paths(disc.into(), "../../content"),
            std::path::Path::new(&cache),
        )?;
        let mut tested = 0;
        for row in &game.table("borg_list")?.rows {
            let id = row["borg"].as_str().context("Borg number")?;
            if !game.roster.iter().any(|n| n.as_str() == id) {
                continue;
            }
            let mut data = FigureData::load(&game, id, false).with_context(|| format!("Sheet {id}"))?;
            let definition = &data.borg.unit().profile().borg;
            let poses = definition.sequences.contains_key("victory");
            let stats = &definition.sheet;
            assert!(stats.size.is_finite() && stats.size > 0., "{id}");
            assert!(stats.attacks.iter().all(|&m| (-1..=26).contains(&m)), "{id}");
            data.borg.advance(Affine3A::IDENTITY)?;
            if poses {
                data.borg.play("victory").with_context(|| format!("Pose {id}"))?;
                for _ in 0..60 {
                    data.borg
                        .advance(Affine3A::IDENTITY)
                        .with_context(|| format!("Victory {id}"))?;
                }
                data.borg.play("idle")?;
            }
            tested += 1;
        }
        assert_eq!(tested, 206);
        Ok(())
    }
    #[test]
    #[ignore = "requires CAPSULE_DISC and CAPSULE_CACHE"]
    fn collection_art() -> Result<()> {
        let disc = std::env::var_os("CAPSULE_DISC").context("disc")?;
        let cache = std::env::var_os("CAPSULE_CACHE").context("cache")?;
        let (lib, index) = crate::cache::load(
            crate::paths(disc.into(), "../../content"),
            std::path::Path::new(&cache),
        )?;
        let def = index.borg(&"pl0615".parse()?)?;
        for colour in ["gold", "silver", "crystal"] {
            let model = lib.model::<Model>(&def.appearances[colour])?;
            let object = Object::fighter_data(&model, |i| i as u32 + 1);
            let metallic = object.batches.iter().filter(|b| b.texture > 0);
            assert!(
                metallic.map(|b| b.vertices.len()).sum::<usize>() > 5000,
                "{colour}"
            );
        }
        for (file, count) in [("d002_mdl.arc", 53), ("d001_mdl.arc", 44)] {
            let f = scene(&lib, file)?;
            assert!(f.pieces.len() >= count);
            assert!(f.pieces.iter().all(|p| p.place().is_finite()));
        }
        let text: capsule_model::text::TextFile = lib.assets.decode(
            &capsule_content::asset::AssetReference::whole("sh_msg.mdt".to_owned().try_into()?),
        )?;
        assert!(text.groups[0].len() >= 206 && text.groups[1].len() >= 206 * 5);
        Ok(())
    }
    #[test]
    #[ignore = "requires CAPSULE_DISC and CAPSULE_CACHE"]
    fn campaign_map_art() -> Result<()> {
        let disc = std::env::var_os("CAPSULE_DISC").context("disc")?;
        let cache = std::env::var_os("CAPSULE_CACHE").context("cache")?;
        let (lib, _) = crate::cache::load(
            crate::paths(disc.into(), "../../content"),
            std::path::Path::new(&cache),
        )?;
        let choice = scene(&lib, "vsel01_mdl.arc")?;
        for i in [6, 7, 8, 9, 24, 38, 39, 98, 107, 108, 109, 110, 145] {
            assert!(choice.surface_of(i).is_some());
        }
        assert!(choice.pieces[98].animations[0].length >= 120.);
        for i in 0..=22 {
            let file = scene(&lib, &format!("sts{i:02x}_mdl.arz"))?;
            assert!(file.surface_of(0).is_some(), "Arena or objective {i}");
        }
        for i in 1..=13 {
            let file = scene(&lib, &format!("stc{i:02x}_mdl.arz"))?;
            assert!(file.surface_of(0).is_some(), "Companion {i}");
        }
        let records = scene(&lib, "story03_mdl.arc")?;
        assert!(records.pieces[42].animations[0].length >= 35.);
        assert!(records.surface_of(43).is_some());
        let scene = scene(&lib, "story00_mdl.arc")?;
        for id in [
            2, 3, 7, 8, 12, 13, 14, 15, 16, 31, 46, 47, 48, 54, 55, 58, 59, 64, 65, 67, 68, 69, 70, 71, 107,
            101, 102, 103, 104, 105, 106, 111, 124, 157, 162, 163, 165,
        ] {
            assert!(scene.pieces[id].place().is_finite());
            assert!(scene.surface_of(id).is_some());
        }
        let shadow = &scene.model.materials[scene.surface_of(107).unwrap().material];
        assert_eq!(shadow.blend, capsule_model::material::BlendMode::Darken);
        assert_eq!(shadow.depth_test, capsule_model::material::DepthTest::Behind);
        for i in [46, 47, 58, 101] {
            assert!(scene.pieces[i].animations[0].joints.contains_key(&0));
        }
        for i in [58, 101] {
            let piece = &scene.pieces[i];
            // The Japanese bind pose can be open. Both editions play the
            // opening animation from frame zero, independently of that pose.
            let height = |frame| {
                let pose = piece.pose(&capsule_model::scene::PieceMoment {
                    animation: Some((&piece.animations[0], frame)),
                    ..Default::default()
                });
                pose.joints[0].matrix3.y_axis.length()
            };
            assert!(
                height(20.) > 0.9 && height(0.) < height(20.),
                "Board {i}: {} -> {}",
                height(0.),
                height(20.)
            );
        }
        Ok(())
    }
    #[test]
    #[ignore = "requires CAPSULE_DISC and CAPSULE_CACHE"]
    fn battle_and_reward_assets() -> Result<()> {
        let disc = std::env::var_os("CAPSULE_DISC").context("disc")?;
        let cache = std::env::var_os("CAPSULE_CACHE").context("cache")?;
        let (lib, _) = crate::cache::load(
            crate::paths(disc.into(), "../../content"),
            std::path::Path::new(&cache),
        )?;
        assert_eq!(lib.jingles.len(), 5);
        for entry in 0..8 {
            let f =
                lib.model::<SceneFile>(&AssetReference::inside("gets.pzz".to_owned().try_into()?, entry))?;
            if entry != 7 {
                let camera = f.camera.context("Reward camera")?;
                assert!(camera.animations[0].length > 660.);
                for t in [0., 539., 606., 660.] {
                    assert!(super::camera(camera.moment(0, t)).is_finite());
                }
            }
        }
        let f = scene(&lib, "brif00_mdl.arc")?;
        assert!(f.pieces.len() >= 27);
        assert!(f.pieces[26].animations[0].length >= 13.);
        for (id, pass) in [(14, 5), (16, 4), (17, 4), (18, 0)] {
            let mesh = f.surface_of(id).context("Missing VS layer")?;
            assert_eq!(effects::pass(f.model.materials[mesh.material].blend), pass);
        }
        let item = scene(&lib, "it0006_mdl.arz")?;
        let mesh = item.surface_of(6).context("Borg inside crystal")?;
        assert!(item.model.materials[mesh.material].writes_depth);
        let mut meshes = vec![vec![]; item.pieces.len()];
        meshes[6].push(item.model.meshes.iter().position(|m| m.part == 6).unwrap());
        let baked = effects::bake(&item, &meshes, |l| l.texture as u32, Some(6), 0.);
        assert_eq!(baked.surfaces.len(), 1);
        let tex = &item.model.textures[baked.surfaces[0].texture as usize];
        assert!(tex.pixels.chunks_exact(4).any(|v| v[3] > 0));
        Ok(())
    }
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
