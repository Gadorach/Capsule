//! Single-texture fixed function renderer shared by vitaGL and the SDL preview.
use crate::game::Match;
use crate::pipeline::{Fighter, Frame};
use ab_glyph::{Font, FontRef, PxScale, ScaleFont, point};
use capsule_content::asset::AssetReference;
use capsule_content::definition::common::DefinitionId;
use capsule_content::library::ContentLibrary;
use capsule_model::material::{ColourCombine, ColourSource, TextureCoordinates};
use capsule_model::model::Model;
use glam::{
    Affine3A, Mat4, Vec2, Vec3,
    camera::rh::{proj::opengl, view},
};
use std::collections::BTreeMap;

pub type Colour = [u8; 4];
pub const WHITE: Colour = [245, 249, 255, 255];
pub const BLUE: Colour = [65, 225, 253, 255];
pub const GOLD: Colour = [255, 198, 68, 255];
pub const RED: Colour = [255, 91, 87, 255];
pub const DARK: Colour = [11, 20, 35, 225];

#[repr(C)]
#[derive(Clone, Copy)]
struct Vertex {
    xyz: [f32; 3],
    uv: [f32; 2],
    colour: Colour,
}

unsafe extern "C" {
    fn upload(w: i32, h: i32, data: *const u8) -> u32;
    fn release_texture(id: u32);
    fn begin_frame();
    fn transform(matrix: *const f32, depth: i32);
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

struct StaticGeometry {
    ids: [u32; 2],
    count: i32,
}

impl Drop for StaticGeometry {
    fn drop(&mut self) {
        unsafe { release_static(self.ids.as_mut_ptr()) }
    }
}

#[derive(Default)]
struct Batch {
    gpu: Option<StaticGeometry>,
    vertices: Vec<Vertex>,
    indices: Vec<u16>,
    texture: u32,
    part: usize,
    mesh: usize,
}

impl Batch {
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
    batches: Vec<Batch>,
    roots: BTreeMap<usize, Affine3A>,
    _textures: Vec<Texture>,
}

impl Object {
    fn new(model: &mut Model) -> Self {
        let textures: Vec<_> = model
            .textures
            .drain(..)
            .map(|t| Texture::new(t.width, t.height, &t.pixels))
            .collect();
        let mut batches = Vec::new();
        for (index, mesh) in model.meshes.iter().enumerate() {
            let Some(mat) = model.materials.get(mesh.material) else {
                continue;
            };
            let layer = mat
                .layers
                .iter()
                .find(|l| l.coordinates == TextureCoordinates::Surface);
            let texture = layer.and_then(|l| textures.get(l.texture)).map_or(0, |t| t.0);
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
                    let mut base = match mat.colour_source {
                        ColourSource::Material => mat.diffuse,
                        ColourSource::Vertex => v.colour.truncate(),
                        ColourSource::Both => mat.diffuse * v.colour.truncate(),
                    };
                    if layer.is_some_and(|l| l.colour == ColourCombine::Replace) {
                        base = Vec3::ONE;
                    }
                    if mat.is_lit {
                        base *= 0.78 + 0.22 * v.normal.y;
                    }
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
            batches,
            roots,
            _textures: textures,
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

    fn draw_unit(&mut self, model: &Model, pose: &Fighter) {
        self.joints.clear();
        self.joints
            .extend(model.skeleton.skin(&pose.joints).map(|j| j.skin));
        let joints = &self.joints;
        for batch in &mut self.batches {
            if batch.part != 0 && !pose.held.contains(&batch.part) {
                continue;
            }
            let mesh = &model.meshes[batch.mesh];
            for (out, v) in batch.vertices.iter_mut().zip(&mesh.vertices) {
                if v.weights[0] == 1.
                    && let Some(joint) = joints.get(v.joints[0] as usize)
                {
                    out.xyz = joint.transform_point3(v.position).into();
                    continue;
                }
                let mut world = Vec3::ZERO;
                for (&id, &weight) in v.joints.iter().zip(&v.weights) {
                    if weight != 0.
                        && let Some(joint) = joints.get(id as usize)
                    {
                        world += joint.transform_point3(v.position) * weight;
                    }
                }
                out.xyz = world.into();
            }
            batch.draw();
        }
    }
}

pub struct World {
    stage: Object,
    units: BTreeMap<DefinitionId, (Object, Model)>,
    props: BTreeMap<AssetReference, Object>,
    obstacles: Vec<(AssetReference, usize, Option<usize>)>,
}

impl World {
    pub fn new(scene: &mut Match) -> Self {
        let mut stage = Object::new(&mut scene.stage);
        for batch in &mut stage.batches {
            batch.make_static();
        }
        checkpoint!(
            "Stage GPU buffers: {}/{}",
            stage.batches.iter().filter(|b| b.gpu.is_some()).count(),
            stage.batches.len()
        );
        scene.stage = Model::default();
        let units = std::mem::take(&mut scene.models)
            .into_iter()
            .map(|(key, mut model)| (key, (Object::new(&mut model), model)))
            .collect();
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
        Self {
            stage,
            units,
            props,
            obstacles,
        }
    }

    pub fn load_visible(&mut self, frame: &Frame, lib: &ContentLibrary) -> anyhow::Result<()> {
        self.units
            .retain(|key, _| frame.units.iter().any(|u| &u.profile.id == key));
        for unit in &frame.units {
            let id = &unit.profile.id;
            if !self.units.contains_key(id) {
                crate::game::check_memory()?;
                let borg = &unit.profile.borg;
                let asset = borg
                    .appearances
                    .get(&borg.default_colour)
                    .ok_or_else(|| anyhow::anyhow!("No model for {id}"))?;
                let mut model = lib.model::<Model>(asset)?;
                self.units.insert(id.clone(), (Object::new(&mut model), model));
            }
        }
        let models = frame
            .shots
            .iter()
            .filter_map(|shot| shot.model.as_ref().map(|(key, _)| key));
        let pieces = frame.pieces.iter().filter_map(|p| p.scene.as_ref());
        for asset in models.chain(pieces) {
            if !self.props.contains_key(asset) {
                crate::game::check_memory()?;
                let mut model = lib.model::<Model>(asset)?;
                self.props.insert(asset.clone(), Object::new(&mut model));
            }
        }
        Ok(())
    }

    pub fn draw(&mut self, scene: &Frame, ui: &mut Ui) {
        let eye = scene.eye;
        let camera = opengl::perspective(49f32.to_radians(), 960. / 544., 8., 100000.)
            * view::look_at_mat4(eye, scene.focus, Vec3::Y);
        unsafe { transform(camera.to_cols_array().as_ptr(), 1) }
        for batch in &self.stage.batches {
            batch.draw();
        }
        let project = |position: Vec3| {
            let clip = camera * position.extend(1.);
            let p = clip.truncate() / clip.w;
            (clip.w > 0. && p.x.abs() < 1. && p.y.abs() < 1.)
                .then_some(Vec2::new((1. + p.x) * 480., (1. - p.y) * 272.))
        };
        for &(index, placement, base_place) in &scene.obstacles {
            let (asset, piece, base) = &self.obstacles[index];
            if let Some(object) = self.props.get(asset) {
                object.piece(*piece, placement, camera);
                if let Some((base, place)) = base.zip(base_place) {
                    object.piece(base, place, camera);
                }
            }
        }
        unsafe { transform(camera.to_cols_array().as_ptr(), 1) }
        for unit in &scene.units {
            if let Some((object, model)) = self.units.get_mut(&unit.profile.id) {
                object.draw_unit(model, unit);
            }
            let fraction = (unit.health / unit.maximum.max(1.)).clamp(0., 1.);
            if unit.player {
                ui.rect([20., 458., 284., 66.], DARK);
                ui.text(
                    32.,
                    460.,
                    28.,
                    &format!("{}   HP {}", name(unit), unit.health.ceil()),
                    WHITE,
                );
                ui.rect([32., 490., 260. * fraction, 11.], BLUE);
                ui.rect([32., 507., 260. * scene.burst, 6.], GOLD);
            } else if let Some(p) = project(unit.marker) {
                ui.rect([p.x - 37., p.y - 1., 74., 8.], DARK);
                ui.rect(
                    [p.x - 36., p.y, 72. * fraction, 6.],
                    if unit.friendly { BLUE } else { RED },
                );
            }
        }
        for shot in &scene.shots {
            let mut drawn = false;
            if let Some((key, placement)) = &shot.model
                && let Some(object) = self.props.get(key)
            {
                let matrix = camera * Mat4::from(*placement);
                unsafe { transform(matrix.to_cols_array().as_ptr(), 1) }
                for batch in &object.batches {
                    batch.draw();
                    drawn = true;
                }
            }
            for piece in &scene.pieces[shot.pieces.clone()] {
                if let Some(asset) = &piece.scene {
                    if let Some(object) = self.props.get(asset) {
                        drawn |= object.piece(piece.index, piece.transform, camera);
                    }
                } else if let Some((object, _)) = self.units.get(&shot.owner) {
                    drawn |= object.piece(piece.index, piece.transform, camera);
                }
            }
            if !drawn && let Some(p) = project(shot.position) {
                ui.rect(
                    [p.x - 5., p.y - 5., 10., 10.],
                    if shot.friendly { BLUE } else { RED },
                );
                ui.rect([p.x - 2., p.y - 2., 4., 4.], WHITE);
            }
        }
        if let Some(target) = scene.target.and_then(project) {
            for s in [-1., 1.] {
                ui.rect([target.x + s * 23. - 1., target.y - 11., 3., 22.], GOLD);
                ui.rect([target.x - 11., target.y + s * 23. - 1., 22., 3.], GOLD);
            }
        }
        if let Some(clock) = scene.clock {
            ui.text(460., 12., 36., &clock.div_ceil(60).to_string(), WHITE);
        }
    }
}

fn name(unit: &Fighter) -> &str {
    unit.profile
        .borg
        .name
        .in_languages(["en"])
        .unwrap_or(unit.profile.id.as_str())
}

pub struct Ui {
    atlas: Texture,
    advances: [f32; 128],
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
        Self {
            atlas: Texture::new(1024, 512, &pixels),
            advances,
            batch: Batch::default(),
        }
    }
    pub fn begin(&mut self) {
        unsafe { begin_frame() }
        self.batch.vertices.clear();
        self.batch.indices.clear();
        self.batch.texture = self.atlas.0;
    }
    pub fn rect(&mut self, rect: [f32; 4], colour: Colour) {
        self.batch.quad(rect, [0.5 / 1024., 0.5 / 512., 0., 0.], colour);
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
