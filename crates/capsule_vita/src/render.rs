//! Single-texture fixed function renderer shared by vitaGL and the SDL preview.
use crate::game::Match;
use crate::pipeline::{Fighter, Frame};
use ab_glyph::{Font, FontRef, PxScale, ScaleFont, point};
use capsule_content::asset::AssetReference;
use capsule_content::library::ContentLibrary;
use capsule_model::material::{
    AlphaCombine, BlendMode, ColourCombine, ColourSource, DrawTurn, Recolouring, TextureCoordinates,
    TextureLayer,
};
use capsule_model::model::Model;
use capsule_model::texture::TextureWrap;
use glam::{
    Affine3A, Mat4, Vec3,
    camera::rh::{proj::opengl, view},
};
use std::collections::{BTreeMap, HashMap};
mod effects;
mod faces;
pub(crate) use effects::Effects;
mod hud;
pub mod letters;
mod lighting;
pub mod results;
pub mod screen;
mod skin;
mod veil;
use skin::Skin;

pub type Colour = [u8; 4];
pub const WHITE: Colour = [245, 249, 255, 255];
pub const BLUE: Colour = [65, 225, 253, 255];
pub const GOLD: Colour = [255, 198, 68, 255];
pub const DARK: Colour = [11, 20, 35, 225];

#[repr(C)]
#[derive(Clone, Copy)]
struct Vertex {
    xyz: [f32; 3],
    uv: [f32; 2],
    colour: Colour,
}

// Preserve the original triangle order. Only identical rendered corners can
// share an index; animated fighters must also agree on all skinning inputs.
fn compact_vertices<K: Eq + std::hash::Hash>(
    vertices: &mut Vec<Vertex>,
    indices: &mut [u16],
    extra: impl Fn(u16) -> K,
    mut on_unique: impl FnMut(u16),
) {
    let mut corners = HashMap::with_capacity(vertices.len());
    let mut unique = Vec::new();
    for index in indices {
        let original = *index;
        let v = vertices[original as usize];
        let key = (
            v.xyz.map(f32::to_bits),
            v.uv.map(f32::to_bits),
            v.colour,
            extra(original),
        );
        *index = *corners.entry(key).or_insert_with(|| {
            // Each unique corner comes from a different valid u16 index.
            let next = unique.len() as u16;
            unique.push(v);
            on_unique(original);
            next
        });
    }
    *vertices = unique;
}

unsafe extern "C" {
    fn upload(w: i32, h: i32, data: *const u8) -> u32;
    fn release_texture(id: u32);
    fn movie_frame(id: u32, w: i32, h: i32, pixels: *const u8);
    fn begin_frame();
    fn transform(matrix: *const f32, depth: i32);
    fn negative_world();
    fn silhouette(opacity: f32, cull: i32);
    fn terrain_layer(mode: i32);
    fn terrain_wrap(texture: u32, u: i32, v: i32);
    fn terrain_mask(texture: u32, matrix: *const f32);
    fn triangles(texture: u32, vertices: *const Vertex, indices: *const u16, count: i32);
    fn upload_static(ids: *mut u32, vertices: *const Vertex, n: i32, indices: *const u16, count: i32) -> i32;
    fn release_static(ids: *mut u32);
    fn draw_static(texture: u32, ids: *const u32, count: i32);
    pub fn present();
}

struct Texture(u32);
impl Texture {
    fn new(w: u32, h: u32, pixels: &[u8]) -> Self {
        assert_eq!(pixels.len() as u64, u64::from(w) * u64::from(h) * 4);
        // GL copies the complete RGBA buffer before returning.
        Self(unsafe { upload(w as i32, h as i32, pixels.as_ptr()) })
    }
}
impl Drop for Texture {
    fn drop(&mut self) {
        unsafe { release_texture(self.0) }
    }
}

#[derive(Default)]
pub struct Movie {
    texture: Option<Texture>,
    size: [u32; 2],
    quad: Batch,
}
impl Movie {
    #[cfg(target_os = "vita")]
    pub fn hardware() -> (Self, u32) {
        let texture = Texture::new(8, 8, &[0; 8 * 8 * 4]);
        let id = texture.0;
        let mut movie = Self::default();
        movie.bind(texture, [640, 448]);
        (movie, id)
    }

    fn bind(&mut self, texture: Texture, size: [u32; 2]) {
        use capsule_model::scene::{Framing, ScreenPart};
        unsafe { terrain_wrap(texture.0, 1, 1) }
        self.quad = Batch {
            texture: texture.0,
            ..Default::default()
        };
        let [a, b] = Framing::new(ScreenPart::WHOLE, screen::ASPECT).seen_of_cover();
        self.quad
            .quad([0., 0., 960., 544.], [a.x, a.y, b.x - a.x, b.y - a.y], [255; 4]);
        self.texture = Some(texture);
        self.size = size;
    }
    pub fn update(&mut self, picture: &capsule_film::picture::FilmPicture) -> anyhow::Result<()> {
        let [w, h] = picture.size;
        anyhow::ensure!(
            (1..=1024).contains(&w)
                && (1..=1024).contains(&h)
                && picture.pixels.len() == (w * h * 4) as usize,
            "Invalid movie frame"
        );
        if let Some(texture) = &self.texture
            && self.size == picture.size
        {
            // The allocation and this upload have identical RGBA dimensions.
            unsafe { movie_frame(texture.0, w as i32, h as i32, picture.pixels.as_ptr()) }
        } else {
            self.bind(Texture::new(w, h, &picture.pixels), picture.size);
        }
        Ok(())
    }
    pub fn draw(&self) {
        let projection = opengl::orthographic(0., 960., 544., 0., -1., 1.);
        unsafe { transform(projection.to_cols_array().as_ptr(), 0) }
        self.quad.draw();
    }
}

struct StaticGeometry {
    ids: [u32; 2],
    count: i32,
}

impl Drop for StaticGeometry {
    fn drop(&mut self) {
        unsafe { release_static(self.ids.as_mut_ptr()) }
    }
}

// A colourless fighter surface still writes depth in the opaque pass.
// This value is also used by effect_pass in platform.c.
const DEPTH_ONLY: i32 = -2;

#[derive(Default)]
struct Batch {
    gpu: Option<StaticGeometry>,
    vertices: Vec<Vertex>,
    indices: Vec<u16>,
    texture: u32,
    part: usize,
    mesh: usize,
    layer: i32,
    mask: Option<Box<(u32, Mat4)>>,
}

impl Batch {
    fn draw_layer(&self, current: &mut i32) {
        if self.layer != *current {
            unsafe { terrain_layer(self.layer) }
            *current = self.layer;
        }
        if let Some((id, matrix)) = self.mask.as_deref() {
            unsafe { terrain_mask(*id, matrix.to_cols_array().as_ptr()) }
            self.draw();
            unsafe { terrain_mask(0, std::ptr::null()) }
        } else {
            self.draw();
        }
    }
    fn make_static(&mut self) {
        if self.indices.is_empty() {
            return;
        }
        let mut ids = [0; 2];
        let count = self.indices.len() as i32;
        // Both input arrays are copied into GL buffers before the call returns.
        if unsafe {
            upload_static(
                ids.as_mut_ptr(),
                self.vertices.as_ptr(),
                self.vertices.len() as i32,
                self.indices.as_ptr(),
                count,
            )
        } != 0
        {
            self.gpu = Some(StaticGeometry { ids, count });
            self.vertices = Vec::new();
            self.indices = Vec::new();
        }
    }
    fn quad(&mut self, rect: [f32; 4], uv: [f32; 4], colour: Colour) {
        let [x, y, w, h] = rect;
        let [u, v, du, dv] = uv;
        let first = self.vertices.len() as u16;
        for (a, b) in [(0., 0.), (1., 0.), (1., 1.), (0., 1.)] {
            self.vertices.push(Vertex {
                xyz: [x + w * a, y + h * b, 0.],
                uv: [u + du * a, v + dv * b],
                colour,
            });
        }
        self.indices.extend([0, 1, 2, 0, 2, 3].map(|i| first + i));
    }
    fn draw(&self) {
        if let Some(gpu) = &self.gpu {
            unsafe { draw_static(self.texture, gpu.ids.as_ptr(), gpu.count) }
            return;
        }
        if self.indices.is_empty() {
            return;
        }
        // Only validated mesh indices or quad indices generated above reach GL.
        unsafe {
            triangles(
                self.texture,
                self.vertices.as_ptr(),
                self.indices.as_ptr(),
                self.indices.len() as i32,
            );
        }
    }
}

struct Object {
    joints: Vec<Affine3A>,
    bounds: Vec<skin::Bounds>,
    opaque: usize,
    batches: Vec<Batch>,
    skin: Vec<Skin>,
    roots: BTreeMap<usize, Affine3A>,
    _textures: Vec<Texture>,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum TerrainImage {
    Colour,
    IgnoreAlpha,
    Mask,
}

impl TerrainImage {
    fn colour(alpha: AlphaCombine) -> Self {
        if alpha == AlphaCombine::Keep {
            Self::IgnoreAlpha
        } else {
            Self::Colour
        }
    }

    fn pixels(self, rgba: &[u8], equation: Option<Recolouring>) -> std::borrow::Cow<'_, [u8]> {
        use std::borrow::Cow;
        let mut pixels = Cow::Borrowed(rgba);
        // The original alpha can select a colour even on an opaque face.
        // Apply the disc equation before preparing the GL alpha channel.
        if let Some(eq) = equation {
            hud::recolour(pixels.to_mut(), eq);
        }
        match self {
            Self::Colour => (),
            Self::IgnoreAlpha if rgba.chunks_exact(4).all(|p| p[3] == 255) => (),
            Self::IgnoreAlpha => pixels.to_mut().chunks_exact_mut(4).for_each(|p| p[3] = 255),
            Self::Mask => pixels.to_mut().chunks_exact_mut(4).for_each(|p| p[..3].fill(255)),
        }
        pixels
    }
}

#[cfg(test)]
#[test]
fn scenery_keeps_material_alpha_without_erasing_a_shared_detail_mask() {
    let source = [48, 96, 128, 0, 23, 127, 8, 200];
    let solid = TerrainImage::colour(AlphaCombine::Keep).pixels(&source, None);
    assert_eq!(&*solid, &[48, 96, 128, 255, 23, 127, 8, 255]);
    let detail = TerrainImage::colour(AlphaCombine::Multiply).pixels(&source, None);
    assert_eq!(&*detail, &source);
    assert_eq!(
        &*TerrainImage::Mask.pixels(&source, None),
        &[255, 255, 255, 0, 255, 255, 255, 200]
    );
    use capsule_model::material::ColourInput::*;
    let colour = Recolouring {
        inputs: [Constant, Texture, TextureAlpha, Zero],
        constant: Vec3::new(0.25, 0.5, 1.),
        registers: [Vec3::ZERO; 2],
        sign: 1.,
        bias: 0.,
        scale: 1.,
        is_clamped: true,
    };
    let coloured = TerrainImage::IgnoreAlpha.pixels(&source, Some(colour));
    assert_eq!(&coloured[..4], &[64, 128, 255, 255]);
}

impl Object {
    fn new(model: &mut Model) -> Self {
        let mut object = Self::assemble(model, |_| 0, lighting::Kind::Scenery);
        // Wrapping belongs to the GL texture. Shared image data can have
        // independent samplers on different stage surfaces or alpha masks.
        let mut textures = BTreeMap::new();
        let mut equations = Vec::new();
        let mut upload = |layer: &TextureLayer, usage: TerrainImage| {
            let tex = model.textures.get(layer.texture)?;
            let [u, v] = layer.wrap.map(|mode| match mode {
                TextureWrap::Repeat => 0,
                TextureWrap::Clamp => 1,
                TextureWrap::Mirror => 2,
            });
            // GL_MODULATE multiplies alpha even when the material tells
            // Capsule to keep it. The stair risers share an image with
            // transparent details, so only fix the upload for that use.
            let equation = layer.recolouring.filter(|_| usage != TerrainImage::Mask);
            let key = equation.map(|eq| {
                equations
                    .iter()
                    .position(|known| *known == eq)
                    .unwrap_or_else(|| {
                        equations.push(eq);
                        equations.len() - 1
                    })
            });
            let texture = textures
                .entry((layer.texture, u, v, usage, key))
                .or_insert_with(|| {
                    let pixels = usage.pixels(&tex.pixels, equation);
                    let texture = Texture::new(tex.width, tex.height, &pixels);
                    unsafe { terrain_wrap(texture.0, u, v) }
                    texture
                });
            Some(texture.0)
        };
        for batch in &mut object.batches {
            let mat = &model.materials[model.meshes[batch.mesh].material];
            if mat.turn == DrawTurn::Last && !mat.writes_depth {
                batch.layer = match mat.blend {
                    BlendMode::Multiply => 2,
                    BlendMode::MultiplyAlpha => 3,
                    _ => 1,
                };
            }
            let mut layers = mat
                .layers
                .iter()
                .filter(|l| l.coordinates == TextureCoordinates::Surface);
            let Some(colour) = layers.next() else { continue };
            batch.texture = upload(colour, TerrainImage::colour(colour.alpha)).unwrap_or(0);
            let Some(mask) = layers.find(|l| {
                l.colour == ColourCombine::Keep && l.alpha == AlphaCombine::Blend && l.amount == 1.
            }) else {
                continue;
            };
            let uv = mask.placement * colour.placement.inverse();
            if !uv.is_finite() {
                continue;
            }
            let Some(id) = upload(mask, TerrainImage::Mask) else {
                continue;
            };
            let [x, y, t] = [uv.matrix2.x_axis, uv.matrix2.y_axis, uv.translation];
            let matrix = Mat4::from_cols(
                x.extend(0.).extend(0.),
                y.extend(0.).extend(0.),
                glam::Vec4::Z,
                t.extend(0.).extend(1.),
            );
            batch.mask = Some(Box::new((id, matrix)));
        }
        model.textures.clear();
        object._textures = textures.into_values().collect();
        object
    }

    fn fighter_data(model: &Model, texture_id: impl Fn(usize) -> u32) -> Self {
        let mut object = Self::assemble(model, &texture_id, lighting::Kind::Fighter);
        object.reflections(model, texture_id);
        // Keep the authored order within each pass. Dark Knight's coloured
        // blade surrounds an additive core. Neither may occlude the other.
        for batch in &mut object.batches {
            let mat = &model.materials[model.meshes[batch.mesh].material];
            if mat.blend == BlendMode::Unseen {
                batch.layer = DEPTH_ONLY;
            } else if !mat.writes_depth
                && matches!(mat.blend, BlendMode::Alpha | BlendMode::Additive | BlendMode::Sum)
            {
                batch.layer = i32::from(effects::pass(mat.blend));
            }
        }
        object.batches.sort_by_key(|b| b.layer > 0);
        object.opaque = object.batches.partition_point(|b| b.layer <= 0);
        object
    }

    fn assemble(model: &Model, texture_id: impl Fn(usize) -> u32, kind: lighting::Kind) -> Self {
        let mut batches = Vec::new();
        for (index, mesh) in model.meshes.iter().enumerate() {
            let Some(mat) = model.materials.get(mesh.material) else {
                continue;
            };
            if kind == lighting::Kind::Fighter && mat.blend == BlendMode::Unseen && !mat.writes_depth {
                continue;
            }
            let surface = kind.surface(mat);
            let layer = surface.layer;
            let texture = layer.map_or(0, |l| texture_id(l.texture));
            if mesh
                .indices
                .iter()
                .any(|&i| i as usize >= mesh.vertices.len() || i > u16::MAX as u32)
            {
                continue;
            }
            let vertices = mesh
                .vertices
                .iter()
                .map(|v| {
                    let uv = layer.map_or(v.coordinates, |l| l.placement.transform_point2(v.coordinates));
                    let base = surface.multiplier(v.colour.truncate(), v.normal.y);
                    let alpha = match mat.alpha_source {
                        ColourSource::Material => mat.alpha,
                        ColourSource::Vertex => v.colour.w,
                        ColourSource::Both => mat.alpha * v.colour.w,
                    };
                    Vertex {
                        xyz: v.position.into(),
                        uv: uv.into(),
                        colour: base.extend(alpha).to_array().map(|x| (x * 255.) as u8),
                    }
                })
                .collect();
            let indices = mesh.indices.iter().map(|&i| i as u16).collect();
            batches.push(Batch {
                gpu: None,
                mesh: index,
                part: mesh.part,
                texture,
                vertices,
                indices,
                layer: 0,
                mask: None,
            });
        }
        let roots = model
            .skeleton
            .joints
            .iter()
            .filter(|j| j.parent.is_none())
            .map(|j| (j.part, j.inverse_bind))
            .collect();
        Self {
            joints: Vec::new(),
            bounds: Vec::new(),
            opaque: batches.len(),
            batches,
            skin: Vec::new(),
            roots,
            _textures: Vec::new(),
        }
    }

    // Metallic appearances can consist almost entirely of reflection maps.
    // Bake a front view for battle's rigid GPU buffers. The inspection screen
    // updates these coordinates as the player turns the model.
    fn reflections(&mut self, model: &Model, texture_id: impl Fn(usize) -> u32) {
        for batch in &mut self.batches {
            let mesh = &model.meshes[batch.mesh];
            let Some(layer) = model.materials[mesh.material].layers.first() else {
                continue;
            };
            if batch.texture != 0 || layer.coordinates != TextureCoordinates::Reflection {
                continue;
            }
            batch.texture = texture_id(layer.texture);
            for (dst, src) in batch.vertices.iter_mut().zip(&mesh.vertices) {
                let n = src.normal.normalize_or_zero();
                dst.uv = [0.5 + 0.5 * n.x, 0.5 - 0.5 * n.y];
                for channel in &mut dst.colour[..3] {
                    *channel =
                        (*channel as f32 + (255. - *channel as f32) * layer.amount.clamp(0., 1.)) as u8;
                }
            }
        }
    }
    fn fighter(model: &Model, textures: &[Texture]) -> Self {
        let mut object = Self::prepare_fighter(model);
        object.upload_fighter(model, textures);
        object
    }

    // Like menu figures, these batches have one-based local texture
    // numbers until the display thread binds real handles.
    fn prepare_fighter(model: &Model) -> Self {
        let mut object =
            Self::fighter_data(model, |i| if i < model.textures.len() { i as u32 + 1 } else { 0 });
        object.bounds = skin::Bounds::for_fighter(model);
        object.skin = object
            .batches
            .iter_mut()
            .map(|batch| Skin::for_display(batch, &model.meshes[batch.mesh], model.skeleton.joints.len()))
            .collect();
        object
    }

    fn upload_fighter(&mut self, model: &Model, textures: &[Texture]) {
        for (batch, skin) in self.batches.iter_mut().zip(&mut self.skin) {
            if batch.texture != 0 {
                batch.texture = textures[batch.texture as usize - 1].0;
            }
            skin.upload_body(batch, &model.meshes[batch.mesh]);
        }
    }

    fn piece(&self, part: usize, placement: Affine3A, camera: Mat4) -> bool {
        let Some(root) = self.roots.get(&part) else {
            return false;
        };
        let matrix = camera * Mat4::from(placement * *root);
        unsafe { transform(matrix.to_cols_array().as_ptr(), 1) }
        let mut drawn = false;
        for batch in self.batches.iter().filter(|b| b.part == part) {
            batch.draw();
            drawn = true;
        }
        drawn
    }

    fn draw_unit(
        &mut self,
        model: &Model,
        pose: &Fighter,
        camera: Mat4,
        stats: &mut FighterStats,
        late: bool,
    ) -> bool {
        self.joints.clear();
        self.joints
            .extend(model.skeleton.skin(&pose.joints).map(|j| j.skin));
        if !late && pose.copies.is_empty() && skin::Bounds::outside(&self.bounds, &self.joints, camera) {
            stats.culled += 1;
            return false;
        }
        let visible = |part: usize| part == 0 || pose.held.contains(&part);
        let range = if late {
            self.opaque..self.batches.len()
        } else {
            0..self.opaque
        };
        self.draw_parts(model, camera, stats, range.clone(), visible);
        for copy in &pose.copies {
            let Some(joints) = self
                .joints
                .get_mut(copy.first_joint..)
                .and_then(|tail| tail.get_mut(..copy.joints.len()))
            else {
                continue;
            };
            for (joint, skin) in joints
                .iter_mut()
                .zip(model.skeleton.skin_from(copy.first_joint, &copy.joints))
            {
                *joint = skin.skin;
            }
            self.draw_parts(model, camera, stats, range.clone(), |part| part == copy.part);
            for (joint, skin) in self.joints[copy.first_joint..][..copy.joints.len()]
                .iter_mut()
                .zip(
                    model
                        .skeleton
                        .skin_from(copy.first_joint, &pose.joints[copy.first_joint..]),
                )
            {
                *joint = skin.skin;
            }
        }
        !late
            && self.batches[self.opaque..]
                .iter()
                .any(|b| visible(b.part) || pose.copies.iter().any(|c| c.part == b.part))
    }

    fn draw_parts(
        &mut self,
        model: &Model,
        camera: Mat4,
        stats: &mut FighterStats,
        range: std::ops::Range<usize>,
        visible: impl Fn(usize) -> bool,
    ) {
        let joints = &self.joints;
        let mut current = None;
        let mut pass = None;
        for (batch, skin) in self.batches[range.clone()].iter_mut().zip(&mut self.skin[range]) {
            if !visible(batch.part) {
                continue;
            }
            let next = skin.joint();
            if current != next {
                let matrix = match next {
                    Some(id) => {
                        let Some(joint) = joints.get(id as usize) else {
                            continue;
                        };
                        camera * Mat4::from(*joint)
                    }
                    None => camera,
                };
                unsafe { transform(matrix.to_cols_array().as_ptr(), 1) }
                current = next;
            }
            if next.is_some() {
                skin.upload_held(batch);
                stats.rigid_draws += 1;
            } else {
                stats.cpu_vertices += batch.vertices.len();
                skin.update(&mut batch.vertices, &model.meshes[batch.mesh], joints, &camera);
            }
            if batch.layer != 0 {
                let mesh = &model.meshes[batch.mesh];
                let cull = screen::culling(model.materials[mesh.material].culling.unwrap_or(mesh.culling));
                if pass != Some((batch.layer, cull)) {
                    unsafe {
                        effects::effect_pass(batch.layer);
                        screen::scene_pass(cull, i32::from(batch.layer == DEPTH_ONLY));
                    }
                    pass = Some((batch.layer, cull));
                }
            } else if pass.take().is_some() {
                // An ordinary opaque mesh can follow a depth mask.
                unsafe {
                    effects::effect_pass(-1);
                    screen::scene_pass(-1, 1);
                }
            }
            batch.draw();
        }
        if pass.is_some() {
            unsafe {
                effects::effect_pass(-1);
                screen::scene_pass(-1, 1);
            }
        }
        if current.is_some() {
            unsafe { transform(camera.to_cols_array().as_ptr(), 1) }
        }
    }
}

#[derive(Default, Clone, Copy)]
pub struct FighterStats {
    pub culled: usize,
    pub us: u64,
    pub rigid_draws: usize,
    pub cpu_vertices: usize,
}

pub(crate) struct Terrain {
    stage: Object,
    veil: veil::Veil,
}
pub struct World {
    pub(crate) terrain: Terrain,
    props: BTreeMap<AssetReference, Object>,
    obstacles: Vec<(AssetReference, usize, Option<usize>)>,
    effects: effects::Effects,
    transparent: Vec<usize>,
    hud: Option<hud::Hud>,
    faces: faces::Faces,
    pub hud_us: u64,
    pub stats: effects::Stats,
    pub fighters: FighterStats,
}

impl Terrain {
    pub(crate) fn briefing(
        start: &mut crate::game::Deployment,
        lib: &ContentLibrary,
    ) -> anyhow::Result<Self> {
        let stage = &lib.stages[&start.plan.stage];
        let model = match start.terrain.replace(Model::default()) {
            Some(model) => model,
            None => crate::game::terrain_model(lib, &stage.model, &stage.pieces)?,
        };
        Self::upload(stage, model, &start.battle)
    }

    fn upload(
        definition: &capsule_content::definition::StageDefinition,
        mut model: Model,
        battle: &capsule_simulation::battle::Battle,
    ) -> anyhow::Result<Self> {
        let veil = veil::Veil::new(definition, &model, battle);
        crate::game::check_memory()?;
        let mut stage = Object::new(&mut model);
        for batch in &mut stage.batches {
            batch.make_static();
        }
        checkpoint!(
            "Stage GPU buffers: {}/{}",
            stage.batches.iter().filter(|b| b.gpu.is_some()).count(),
            stage.batches.len()
        );
        Ok(Self { stage, veil })
    }

    // The introduction reuses the uploaded terrain. Draw no sky, fighters,
    // obstacles or camera veil, and leave the battle's camera untouched.
    pub fn overview(&self, camera: Mat4, sky: usize) {
        unsafe { transform(camera.to_cols_array().as_ptr(), 1) }
        let mut layer = 0;
        for b in self.stage.batches.iter().filter(|b| b.part != sky) {
            b.draw_layer(&mut layer);
        }
        if layer != 0 {
            unsafe { terrain_layer(0) }
        }
    }
}
impl World {
    pub fn new(scene: &mut Match, lib: &ContentLibrary) -> anyhow::Result<Self> {
        let mut world = Self::spectator(scene, lib)?;
        world.preload_squads(scene, lib, false, || true)?;
        world.hud = Some(hud::Hud::bake(&mut hud::Hud::read(lib)?, || Ok(()))?);
        Ok(world)
    }
    pub fn preload_squads(
        &mut self,
        scene: &mut Match,
        lib: &ContentLibrary,
        demo: bool,
        running: impl FnMut() -> bool,
    ) -> anyhow::Result<()> {
        self.effects.preload(
            lib,
            std::mem::take(&mut scene.reserve_models),
            if demo {
                effects::ReserveLoad::Demo
            } else {
                effects::ReserveLoad::Battle
            },
            running,
            crate::diagnostics::log,
        )
    }
    pub fn reserve_icons(scene: &Match) -> std::collections::BTreeSet<usize> {
        let Some(id) = scene.player().filter(|&id| scene.battle.chosen(id).is_some()) else {
            return Default::default();
        };
        scene
            .battle
            .unit(id)
            .map(|unit| unit.spawn())
            .into_iter()
            .chain(scene.battle.waiting(id))
            .filter_map(|spawn| spawn.profile.borg.icon.as_ref().map(|pic| pic.piece))
            .collect()
    }

    pub fn prepare_names(
        &mut self,
        scene: &Match,
        lib: &ContentLibrary,
        mission: Option<&capsule_content::definition::battle::BattlePlan>,
        force: Option<&str>,
    ) -> Option<letters::Letters> {
        self.hud
            .as_mut()?
            .load_names(lib, &scene.battle, mission, force)
            .unwrap_or_else(|e| {
                checkpoint!("Battle lettering unavailable: {e:#}");
                None
            })
    }

    pub fn prepare_reserves(
        &mut self,
        scene: &Match,
        lib: &ContentLibrary,
        intro: Option<screen::Pieces>,
    ) -> anyhow::Result<()> {
        let Some(hud) = self.hud.as_mut() else {
            return Ok(());
        };
        let icons = Self::reserve_icons(scene);
        if !icons.is_empty() {
            // Reuse the VS texture upload. Mission Test skips the VS screen.
            hud.reserves = Some(match intro {
                Some(upload) => upload.keep_miniatures(&icons),
                None => screen::Pieces::miniatures(lib, &icons)?,
            });
        }
        Ok(())
    }

    #[cfg(any(vita_debugger, feature = "preview"))]
    pub fn bake_panel(&mut self, panel: &mut capsule_model::scene::SceneFile) -> anyhow::Result<()> {
        self.hud = Some(hud::Hud::bake(panel, || Ok(()))?);
        Ok(())
    }

    /// A watched title battle uses the same stage and effects, without the
    /// player's instruments and their texture allocations.
    pub fn spectator(scene: &mut Match, lib: &ContentLibrary) -> anyhow::Result<Self> {
        let terrain = Terrain::upload(
            &lib.stages[&scene.stage_id],
            std::mem::take(&mut scene.stage),
            &scene.battle,
        )?;
        Self::with_terrain(scene, lib, terrain, BTreeMap::new(), |_| Ok(()))
    }

    pub(crate) fn with_terrain(
        scene: &mut Match,
        lib: &ContentLibrary,
        terrain: Terrain,
        prepared: BTreeMap<AssetReference, capsule_model::scene::SceneFile>,
        mut refresh: impl FnMut(&Terrain) -> anyhow::Result<()>,
    ) -> anyhow::Result<Self> {
        let props = std::mem::take(&mut scene.props)
            .into_iter()
            .map(|(key, mut model)| (key, Object::new(&mut model)))
            .collect();
        let obstacles = scene
            .battle
            .obstacles()
            .iter()
            .map(|o| {
                let def = o.definition();
                (def.scene.clone(), def.piece, def.base)
            })
            .collect();
        let effects = effects::Effects::new(lib, scene, prepared, || refresh(&terrain))?;
        Ok(Self {
            terrain,
            props,
            obstacles,
            effects,
            transparent: Vec::new(),
            hud: None,
            faces: Default::default(),
            hud_us: 0,
            stats: Default::default(),
            fighters: Default::default(),
        })
    }

    pub(crate) fn finish_briefing(
        &mut self,
        scene: &mut Match,
        lib: &ContentLibrary,
        mut refresh: impl FnMut(&Terrain, &'static str) -> anyhow::Result<()>,
    ) -> anyhow::Result<()> {
        // The music loader can be in a long card read at the last reserve.
        // Timestamp there but drain the diagnostic writes during HUD work.
        let log = (!scene.reserve_models.is_empty()).then(crate::diagnostics::BattleLog::start);
        // Edited panels can still expand to 16 MiB or more. Start early
        // only when allocations cannot crowd out the 64 MiB reserve gate.
        #[cfg(target_os = "vita")]
        let overlap = crate::diagnostics::heap_mb() >= 96;
        #[cfg(not(target_os = "vita"))]
        let overlap = true;
        let mut panel = std::thread::scope(|scope| -> anyhow::Result<_> {
            let read = || {
                std::thread::Builder::new()
                    .stack_size(2 << 20)
                    .spawn_scoped(scope, || hud::Hud::read(lib))
            };
            let early = overlap.then(read);
            let mut result = Ok(());
            self.effects.preload(
                lib,
                std::mem::take(&mut scene.reserve_models),
                effects::ReserveLoad::Briefing,
                || {
                    result = refresh(&self.terrain, "reserves");
                    result.is_ok()
                },
                |message| {
                    if let Some(log) = &log {
                        log.record(message);
                    }
                },
            )?;
            result?;
            let Ok(worker) = early.unwrap_or_else(read) else {
                return hud::Hud::read(lib);
            };
            while !worker.is_finished() {
                refresh(&self.terrain, "panel read")?;
            }
            worker
                .join()
                .map_err(|_| anyhow::anyhow!("Battle panel loader failed"))?
        })?;
        self.hud = Some(hud::Hud::bake(&mut panel, || {
            refresh(&self.terrain, "panel upload")
        })?);
        Ok(())
    }

    pub fn load_visible(&mut self, frame: &Frame, lib: &ContentLibrary) -> anyhow::Result<()> {
        self.effects.load_visible(lib, frame)
    }

    pub fn scene_loads(&self) -> usize {
        self.effects.loads
    }

    pub fn draw(&mut self, scene: &Frame) {
        self.draw_view(scene, true);
    }

    pub fn pause(&mut self, tick: u32, port: usize, choice: usize, accepted: Option<u32>) {
        if let Some(panel) = &mut self.hud {
            panel.pause(tick, port, choice, accepted);
        }
    }

    pub fn draw_view(&mut self, scene: &Frame, hud: bool) {
        let eye = scene.eye;
        let fov = if hud { 49f32 } else { 41f32 };
        let camera = opengl::perspective(fov.to_radians(), 960. / 544., 8., 100000.)
            * view::look_at_mat4(eye, scene.focus, Vec3::Y);
        unsafe { transform(camera.to_cols_array().as_ptr(), 1) }
        let Terrain { stage, veil } = &mut self.terrain;
        veil.update(scene);
        for batch in &stage.batches {
            if batch.layer == 0 && veil.stage(batch.part).is_none() {
                batch.draw();
            }
        }
        for &(index, placement, _) in &scene.obstacles {
            let (asset, piece, _) = &self.obstacles[index];
            if let Some(object) = self.props.get(asset) {
                if veil.obstacle(index).is_none() {
                    object.piece(*piece, placement, camera);
                }
            }
        }
        unsafe { transform(camera.to_cols_array().as_ptr(), 1) }
        let mut layer = 0;
        for batch in &stage.batches {
            if batch.layer != 0 && veil.stage(batch.part).is_none() {
                batch.draw_layer(&mut layer);
            }
        }
        for &(index, _, base_place) in &scene.obstacles {
            let (asset, _, base) = &self.obstacles[index];
            if let Some((piece, place)) = base.zip(base_place)
                && let Some(object) = self.props.get(asset)
            {
                if layer != 1 {
                    unsafe { terrain_layer(1) }
                    layer = 1;
                }
                object.piece(piece, place, camera);
            }
        }
        if layer != 0 {
            unsafe {
                terrain_layer(0);
                transform(camera.to_cols_array().as_ptr(), 1)
            }
        }
        let start = crate::diagnostics::micros();
        self.fighters = FighterStats::default();
        self.transparent.clear();
        for (i, unit) in scene.units.iter().enumerate() {
            if self.effects.draw_unit(unit, camera, &mut self.fighters, false) {
                self.transparent.push(i);
            }
        }
        for &i in &self.transparent {
            self.effects
                .draw_unit(&scene.units[i], camera, &mut self.fighters, true);
        }
        self.fighters.us = crate::diagnostics::micros() - start;
        let start = crate::diagnostics::micros();
        self.stats = self.effects.draw(&scene.visuals, camera);
        self.stats.us = crate::diagnostics::micros() - start;
        // Draw the black surfaces over the world with depth testing still
        // active, so fighters in front keep their colour. The HUD comes last.
        if veil.active {
            unsafe { transform(camera.to_cols_array().as_ptr(), 1) }
            for batch in &stage.batches {
                if let Some(cull) = veil.stage(batch.part) {
                    unsafe { silhouette(0.5, cull) }
                    batch.draw();
                }
            }
            for &(index, placement, _) in &scene.obstacles {
                if let Some((opacity, cull)) = veil.obstacle(index) {
                    let (asset, piece, _) = &self.obstacles[index];
                    if let Some(object) = self.props.get(asset) {
                        unsafe { silhouette(opacity, cull) }
                        object.piece(*piece, placement, camera);
                    }
                }
            }
            unsafe { silhouette(0., 0) }
        }
        // Desktop's Cover::Negative includes the caster and effects. The
        // HUD, commander portraits and demo logo remain in normal colour.
        if scene.negative {
            unsafe { negative_world() }
        }
        let start = crate::diagnostics::micros();
        if hud && let Some(panel) = &mut self.hud {
            panel.draw(scene, camera);
            self.faces.draw(&scene.faces);
            self.faces.draw_burst(&scene.portraits);
        }
        self.hud_us = crate::diagnostics::micros() - start;
    }
}

pub struct Ui {
    pub frames: u64,
    // One transition's decoded CPU data, consumed before the GL upload.
    pub(crate) next_menu: Option<(&'static str, capsule_model::scene::SceneFile)>,
    atlas: Texture,
    advances: [f32; 128],
    tv_font: bool,
    batch: Batch,
}

impl Ui {
    pub fn new() -> Self {
        let font = FontRef::try_from_slice(include_bytes!("../../../content/assets/boogaloo.ttf")).unwrap();
        let font = font.as_scaled(PxScale::from(44.));
        let mut pixels = vec![255u8; 1024 * 512 * 4];
        for p in pixels.chunks_exact_mut(4) {
            p[3] = 0;
        }
        let mut advances = [0.; 128];
        for c in 32..127 {
            let mut glyph = font.scaled_glyph(c as u8 as char);
            advances[c] = font.h_advance(glyph.id);
            glyph.position = point((c % 16 * 64 + 4) as f32, (c / 16 * 64 + 44) as f32);
            if let Some(outline) = font.outline_glyph(glyph) {
                let min = outline.px_bounds().min;
                outline.draw(|x, y, a| {
                    let index = (y as usize + min.y as usize) * 1024 + x as usize + min.x as usize;
                    pixels[index * 4 + 3] = (255. * a) as u8;
                });
            }
        }
        // The first cell is a solid white texel for untextured UI rectangles.
        pixels[3] = 255;
        // The font starts at ASCII 32. Keep the HUD's cap, Cross, Circle,
        // Triangle and Square in unused cells 1..=5 of the same atlas.
        let menu = hud::button_strip(true);
        let battle = hud::buttons();
        for y in 0..64 {
            let src = y * 256 * 4;
            let dst = (y * 1024 + 64) * 4;
            pixels[dst..dst + 1024].copy_from_slice(&menu[src..src + 1024]);
            pixels[dst + 1024..dst + 1280].copy_from_slice(&battle[src + 256..src + 512]);
        }
        let tv = include_bytes!(concat!(env!("OUT_DIR"), "/tv.a8"));
        for (code, cell) in tv.chunks_exact(64).enumerate() {
            for (i, &alpha) in cell.iter().enumerate() {
                let at = (64 + i / 8) * 1024 + code * 8 + i % 8;
                pixels[at * 4 + 3] = alpha;
            }
        }
        Self {
            frames: 0,
            next_menu: None,
            atlas: Texture::new(1024, 512, &pixels),
            advances,
            tv_font: tv.iter().any(|&v| v != 0),
            batch: Batch::default(),
        }
    }
    pub fn begin(&mut self) {
        self.frames = self.frames.wrapping_add(1);
        unsafe { begin_frame() }
        self.batch.vertices.clear();
        self.batch.indices.clear();
        self.batch.texture = self.atlas.0;
    }

    pub fn warm_up_effects(&self) {
        effects::warm_up(self.atlas.0);
    }
    // TV labels share the original widgets' tilted plane, including while
    // the camera is moving. Submit the local coordinates before other UI.
    pub fn tv_word(&mut self, matrix: Mat4, x: f32, y: f32, height: f32, word: &str, colour: Colour) {
        debug_assert!(self.batch.vertices.is_empty());
        if self.tv_font {
            let step = height / 7.;
            for (i, ch) in word.bytes().enumerate() {
                self.batch.quad(
                    [x + i as f32 * step * 6., y - height * 0.5, step * 5., height],
                    [ch as f32 * 8. / 1024., 64. / 512., 5. / 1024., 7. / 512.],
                    colour,
                );
            }
        } else {
            self.text(x, y - height * 0.84, height * 1.5, word, colour);
        }
        self.submit_tv(matrix);
    }
    pub fn submit_tv(&mut self, matrix: Mat4) {
        unsafe { transform(matrix.to_cols_array().as_ptr(), 0) }
        self.batch.draw();
        self.batch.vertices.clear();
        self.batch.indices.clear();
    }
    pub fn rect(&mut self, rect: [f32; 4], colour: Colour) {
        self.batch.quad(rect, [0.5 / 1024., 0.5 / 512., 0., 0.], colour);
    }
    pub fn button_cap(&mut self, x: f32, y: f32, ink: usize, size: f32) {
        for tile in [1, ink] {
            self.batch.quad(
                [x - size * 0.5, y - size * 0.5, size, size],
                [tile as f32 / 16., 0., 1. / 16., 1. / 8.],
                [255; 4],
            );
        }
    }
    pub fn gradient(&mut self, top: Colour, bottom: Colour) {
        self.rect([0., 0., 960., 544.], top);
        for v in self.batch.vertices.last_chunk_mut::<2>().unwrap() {
            v.colour = bottom;
        }
    }
    pub fn rounded(&mut self, [x, y, w, h]: [f32; 4], radius: f32, colour: Colour) {
        let r = radius.min(w.min(h) * 0.5);
        let first = self.batch.vertices.len() as u16;
        // A convex fan using the same white atlas texel as rect. Each
        // corner starts at the end of the previous straight edge.
        for (cx, cy, sx, sy) in [
            (x + w - r, y + r, 1., -1.),
            (x + w - r, y + h - r, 1., 1.),
            (x + r, y + h - r, -1., 1.),
            (x + r, y + r, -1., -1.),
        ] {
            for (mut a, mut b) in [(0., 1.), (0.383, 0.924), (0.707, 0.707), (0.924, 0.383), (1., 0.)] {
                if sx == sy {
                    std::mem::swap(&mut a, &mut b);
                }
                let i = self.batch.vertices.len() as u16;
                self.batch.vertices.push(Vertex {
                    xyz: [cx + sx * r * a, cy + sy * r * b, 0.],
                    uv: [0.5 / 1024., 0.5 / 512.],
                    colour,
                });
                if i >= first + 2 {
                    self.batch.indices.extend([first, i - 1, i]);
                }
            }
        }
    }
    pub fn line(&mut self, start: glam::Vec2, end: glam::Vec2, width: f32, colour: Colour) {
        let along = (end - start).normalize_or_zero() * (width * 0.5);
        let side = along.perp();
        self.rect([0.; 4], colour);
        for (vertex, point) in self
            .batch
            .vertices
            .last_chunk_mut::<4>()
            .unwrap()
            .iter_mut()
            .zip([
                start - along - side,
                end + along - side,
                end + along + side,
                start - along + side,
            ])
        {
            vertex.xyz = [point.x, point.y, 0.];
        }
    }
    pub fn centred(&mut self, x: f32, y: f32, size: f32, text: &str, colour: Colour) {
        let width = text
            .chars()
            .take(96)
            .map(|c| self.advances[if c.is_ascii() { c as usize } else { 63 }])
            .sum::<f32>()
            * size
            / 44.;
        self.text(x - width * 0.5, y, size, text, colour);
    }
    pub fn text(&mut self, mut x: f32, y: f32, size: f32, text: &str, colour: Colour) {
        let scale = size / 44.;
        for ch in text.chars().take(96) {
            let id = if ch.is_ascii_graphic() || ch == ' ' {
                ch as usize
            } else {
                63
            };
            self.batch.quad(
                [x - 4. * scale, y - 7. * scale, 64. * scale, 64. * scale],
                [(id % 16) as f32 / 16., (id / 16) as f32 / 8., 1. / 16., 1. / 8.],
                colour,
            );
            x += self.advances[id] * scale;
        }
    }
    pub fn flush(&self) {
        let ortho = opengl::orthographic(0., 960., 544., 0., -1., 1.);
        unsafe { transform(ortho.to_cols_array().as_ptr(), 0) }
        self.batch.draw();
    }
    pub fn overlay(&mut self, colour: Colour) {
        self.rect([0., 0., 960., 544.], colour);
        self.submit();
    }
    pub fn submit(&mut self) {
        self.flush();
        self.batch.vertices.clear();
        self.batch.indices.clear();
    }
    // A fade covers the text as well as the 3D layers. Flush any queued
    // labels first, then allow the low-alpha tail through the mask test.
    pub fn veil(&mut self, colour: Colour) {
        self.submit();
        unsafe { effects::effect_pass(1) }
        self.overlay(colour);
        unsafe { effects::effect_pass(-1) }
    }
    pub fn finish(&self) {
        self.flush();
        unsafe { present() }
    }
    pub fn message(&mut self, heading: &str, detail: &str) {
        self.begin();
        self.text(60., 150., 58., heading, BLUE);
        let chars: Vec<_> = detail.chars().take(240).collect();
        for (row, line) in chars.chunks(60).enumerate() {
            self.text(
                64.,
                235. + row as f32 * 34.,
                27.,
                &line.iter().collect::<String>(),
                WHITE,
            );
        }
        self.finish();
    }
}
