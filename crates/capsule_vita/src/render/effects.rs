//! Bake scene pieces in local space. All instances of the same surface can
//! share a draw even when their position, scale, glow and opacity differ.
use super::{Batch, Fighter, Frame, Object, Texture, Vertex};
use crate::visuals::{Piece, Visuals};
use capsule_content::{asset::AssetReference, library::ContentLibrary};
use capsule_model::{
    material::{BlendMode, ColourCombine, ColourSource, TextureCoordinates, TextureLayer},
    scene::{PieceMoment, SceneFile},
};
use glam::{Mat4, Vec2, Vec3};
use std::collections::{BTreeMap, VecDeque};

unsafe extern "C" {
    pub(super) fn effect_pass(mode: i32);
    #[cfg(target_os = "vita")]
    fn graphics_free() -> usize;
}

// Reserve the budget for shots and boosters first. Only decorative particles
// can be dropped; hit detection and the lifetime of every effect are unchanged.
const DECORATIVE_VERTICES: usize = 12_000;
const CACHED_MOMENTS: usize = 4;
const EFFECT_PASSES: std::ops::RangeInclusive<u8> = 0..=5;
// Keep scenes between bursts, but release fighters' private effects after
// their wave is over. Shared scenes and trail textures stay loaded.
const IDLE_FRAMES: u16 = 300;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum ReserveLoad {
    Demo,
    Battle,
    Briefing,
}

// Wait on a single CPU job while continuing to draw the VS screen. The
// worker owns no GL resources. Join before releasing its archive, including
// when the user closes the game. If a stack isn't available, load inline.
fn during_briefing<T: Send>(
    load: impl Fn() -> anyhow::Result<T> + Sync,
    running: &mut impl FnMut() -> bool,
) -> anyhow::Result<Option<T>> {
    std::thread::scope(|scope| {
        let Ok(job) = std::thread::Builder::new()
            .stack_size(2 << 20)
            .spawn_scoped(scope, &load)
        else {
            return running().then(&load).transpose();
        };
        loop {
            if !running() {
                let _ = job.join();
                return Ok(None);
            }
            if job.is_finished() {
                break;
            }
        }
        job.join()
            .map_err(|_| anyhow::anyhow!("Reserve loader failed"))?
            .map(Some)
    })
}

// A demo has no battle HUD. Allow two extra MiB for its first three rounds
// of replacements across the four squads, before sound and VS load.
#[cfg(any(target_os = "vita", test))]
fn reserve_heap_mb(demo: bool, index: usize) -> u32 {
    if demo && index < 12 { 62 } else { 64 }
}

// The loader may still be holding archive bytes for fighters beyond the
// upload cut-off. Give the nearest reserve first claim on that memory.
// Dropping an archive only costs a fresh disc read if we reach it later.
#[cfg(any(target_os = "vita", test))]
fn room_for_reserve(
    pending: &mut [crate::game::ReserveModel],
    minimum: u32,
    mut free_mb: impl FnMut() -> u32,
) -> bool {
    if free_mb() >= minimum {
        return true;
    }
    for model in pending.iter_mut().rev() {
        if let Some(bytes) = model.archive.take() {
            drop(bytes);
            if free_mb() >= minimum {
                return true;
            }
        }
    }
    false
}

/// vitaGL builds fixed-function shader variants lazily. Submit a clipped
/// quad with the same arrays and blend states as battle effects while the
/// loading screen is up. Restore the UI state before drawing the next frame.
pub(super) fn warm_up(texture: u32) {
    let mut quad = Batch::default();
    quad.quad([2., 2., 1., 1.], [0., 0., 1., 1.], [255; 4]);
    unsafe {
        super::begin_frame();
        super::transform(Mat4::IDENTITY.to_cols_array().as_ptr(), 1);
    }
    for mode in EFFECT_PASSES {
        unsafe { effect_pass(mode.into()) }
        for id in [0, texture] {
            quad.texture = id;
            quad.draw();
        }
    }
    unsafe { effect_pass(-1) }
    unsafe { super::silhouette(0.5, 1) }
    quad.draw();
    unsafe { super::silhouette(0., 0) }
}

#[derive(Default, Clone, Copy)]
pub struct Stats {
    pub draws: usize,
    pub vertices: usize,
    pub omitted: usize,
    pub us: u64,
}

pub(super) fn pass(blend: BlendMode) -> u8 {
    match blend {
        BlendMode::Opaque => 0,
        BlendMode::Additive => 2,
        BlendMode::Sum => 3,
        BlendMode::Exclusion => 4,
        BlendMode::Darken => 5,
        _ => 1,
    }
}

pub(super) struct Surface {
    pub(super) joint: usize,
    pub(super) pass: u8,
    pub(super) culling: capsule_model::mesh::FaceCulling,
    pub(super) writes_depth: bool,
    pub(super) texture: u32,
    pub(super) vertices: Vec<Vertex>,
    pub(super) indices: Vec<u16>,
}

#[derive(Default)]
pub(super) struct Shape {
    pub(super) surfaces: Vec<Surface>,
    radius: f32,
    vertices: usize,
}

struct Art {
    fighter: Option<Object>,
    idle: Option<u16>,
    scene: SceneFile,
    textures: Vec<Texture>,
    meshes: Vec<Vec<usize>>,
    // Most projectile pieces use one of two team colours indefinitely.
    shapes: BTreeMap<Option<usize>, VecDeque<(u32, Shape)>>,
}

impl Art {
    fn new(mut scene: SceneFile) -> Self {
        let mut meshes = vec![Vec::new(); scene.pieces.len()];
        for (i, m) in scene.model.meshes.iter().enumerate() {
            if let Some(indices) = meshes.get_mut(m.part) {
                indices.push(i);
            }
        }
        let textures = scene
            .model
            .textures
            .iter_mut()
            .map(|image| {
                let texture = Texture::new(image.width, image.height, &image.pixels);
                image.pixels = Vec::new();
                texture
            })
            .collect();
        Self {
            fighter: None,
            idle: Some(0),
            scene,
            textures,
            meshes,
            shapes: BTreeMap::new(),
        }
    }

    fn prepare_fighter(&mut self) -> (&mut Object, &capsule_model::model::Model) {
        let object = self
            .fighter
            .get_or_insert_with(|| Object::fighter(&self.scene.model, &self.textures));
        (object, &self.scene.model)
    }

    fn picture(&self, index: usize) -> Option<(u32, Vec2)> {
        let slot = self.scene.picture_position(index)?;
        Some((
            self.textures.get(slot)?.0,
            self.scene.model.textures.get(slot)?.counted_size(),
        ))
    }

    fn shape(&mut self, piece: &Piece) -> &Shape {
        let anim = piece
            .index
            .and_then(|i| self.scene.pieces.get(i))
            .and_then(|p| p.animations.first());
        let frame = match anim {
            None => 0.,
            Some(a) if piece.repeats && a.length > 0. => piece.frame % a.length,
            Some(_) => piece.frame,
        };
        let key = frame.to_bits();
        let variants = self.shapes.entry(piece.index).or_default();
        if let Some(i) = variants.iter().position(|(k, _)| *k == key) {
            return &variants[i].1;
        }
        if variants.len() >= CACHED_MOMENTS {
            variants.pop_front();
        }
        let shape = bake(
            &self.scene,
            &self.meshes,
            |layer| self.textures.get(layer.texture).map_or(0, |t| t.0),
            piece.index,
            frame,
        );
        variants.push_back((key, shape));
        &variants.back().unwrap().1
    }
}

pub(super) fn bake(
    scene: &SceneFile,
    meshes: &[Vec<usize>],
    texture_for: impl FnMut(&TextureLayer) -> u32,
    index: Option<usize>,
    frame: f32,
) -> Shape {
    bake_at(scene, meshes, texture_for, index, [frame; 3])
}

// A screen actor can hold the pose still while selecting an independent
// material key (look) and morph key (shape), e.g. the width of a bubble.
pub(super) fn bake_at(
    scene: &SceneFile,
    meshes: &[Vec<usize>],
    texture_for: impl FnMut(&TextureLayer) -> u32,
    index: Option<usize>,
    frames: [f32; 3],
) -> Shape {
    bake_pose(scene, meshes, texture_for, index, frames, None)
}

pub(super) fn bake_pose(
    scene: &SceneFile,
    meshes: &[Vec<usize>],
    mut texture_for: impl FnMut(&TextureLayer) -> u32,
    index: Option<usize>,
    [frame, look, morph]: [f32; 3],
    posed: Option<&capsule_model::scene::PiecePose>,
) -> Shape {
    let model = &scene.model;
    let mut shape = Shape::default();
    let piece = index.and_then(|i| scene.pieces.get(i));
    if index.is_some() && piece.is_none() {
        return shape;
    }
    let animation = piece.and_then(|p| p.animations.first());
    let mut joints = Vec::new();
    let mut visible: &[bool] = &[];
    let sampled;
    let mut first = 0;
    if let Some(part) = piece {
        first = part.first_joint;
        let pose = if let Some(pose) = posed {
            pose
        } else {
            sampled = part.pose(&PieceMoment {
                animation: animation.map(|a| (a, frame)),
                ..Default::default()
            });
            &sampled
        };
        let Some(root) = pose.joints.first() else {
            return shape;
        };
        let inverse = root.inverse();
        if !inverse.is_finite() {
            return shape;
        }
        visible = &pose.visible;
        joints.extend(part.skeleton.skin(&pose.joints).map(|j| inverse * j.skin));
    }
    let changed = animation
        .map(|a| a.changed_vertices(&model.meshes, morph))
        .unwrap_or_default();
    let mut add = |i: usize| {
        let mesh = &model.meshes[i];
        if mesh.indices.is_empty()
            || mesh
                .indices
                .iter()
                .any(|&v| v as usize >= mesh.vertices.len() || v >= 65535)
        {
            return;
        }
        if piece.is_some()
            && !visible
                .get(mesh.joint.wrapping_sub(first))
                .copied()
                .unwrap_or(false)
        {
            return;
        }
        let Some(base) = model.materials.get(mesh.material) else {
            return;
        };
        let sampled = animation
            .and_then(|a| a.material(mesh.material))
            .map(|a| a.sample(look, base));
        let mat = sampled.as_ref().unwrap_or(base);
        if mat.blend == BlendMode::Unseen {
            return;
        }
        let layer = mat
            .layers
            .iter()
            .find(|l| l.coordinates == TextureCoordinates::Surface);
        let texture = layer.map_or(0, &mut texture_for);
        let source = changed
            .iter()
            .find(|(m, _)| *m == i)
            .map_or(mesh.vertices.as_slice(), |(_, v)| v.as_slice());
        if source.len() != mesh.vertices.len() || source.len() > 65535 {
            return;
        }
        let mut vertices: Vec<Vertex> = source
            .iter()
            .map(|v| {
                let mut position = v.position;
                if piece.is_some() {
                    position = Vec3::ZERO;
                    for (&joint, &weight) in v.joints.iter().zip(&v.weights) {
                        if weight != 0.
                            && let Some(place) = joints.get((joint as usize).wrapping_sub(first))
                        {
                            position += place.transform_point3(v.position) * weight;
                        }
                    }
                }
                shape.radius = shape.radius.max(position.length());
                let mut rgb = match mat.colour_source {
                    ColourSource::Material => mat.diffuse,
                    ColourSource::Vertex => v.colour.truncate(),
                    ColourSource::Both => mat.diffuse * v.colour.truncate(),
                };
                if layer.is_some_and(|l| l.colour == ColourCombine::Replace) {
                    rgb = Vec3::ONE;
                }
                let alpha = match mat.alpha_source {
                    ColourSource::Material => mat.alpha,
                    ColourSource::Vertex => v.colour.w,
                    ColourSource::Both => mat.alpha * v.colour.w,
                };
                let uv = layer.map_or(v.coordinates, |l| l.placement.transform_point2(v.coordinates));
                Vertex {
                    xyz: position.into(),
                    uv: uv.into(),
                    colour: rgb.extend(alpha).to_array().map(|x| (255. * x) as u8),
                }
            })
            .collect();
        let mut indices: Vec<u16> = mesh.indices.iter().map(|&n| n as u16).collect();
        // The pose and material are now baked into this cached frame. Share
        // corners before charging the decorative budget for each instance.
        if posed.is_none() && vertices.len() > 4 {
            super::compact_vertices(&mut vertices, &mut indices, |_| (), |_| {});
        }
        shape.vertices += vertices.len();
        shape.surfaces.push(Surface {
            joint: mesh.joint.wrapping_sub(first),
            pass: pass(mat.blend),
            culling: mat.culling.unwrap_or(mesh.culling),
            writes_depth: mat.writes_depth,
            texture,
            vertices,
            indices,
        });
    };
    if let Some(part) = index {
        for &i in &meshes[part] {
            add(i);
        }
    } else {
        for i in 0..model.meshes.len() {
            add(i);
        }
    }
    shape
}

#[derive(Default)]
struct Groups {
    batches: BTreeMap<(u8, u32), Vec<Batch>>,
    stats: Stats,
}

impl Groups {
    fn begin(&mut self) {
        self.stats = Stats::default();
        for batch in self.batches.values_mut().flatten() {
            batch.vertices.clear();
            batch.indices.clear();
        }
    }

    fn reserve(&mut self, mode: u8, texture: u32, count: usize) -> &mut Batch {
        self.stats.vertices += count;
        let buffers = self.batches.entry((mode, texture)).or_default();
        let slot = buffers
            .iter()
            .position(|b| b.vertices.len() + count <= u16::MAX as usize)
            .unwrap_or_else(|| {
                buffers.push(Batch {
                    texture,
                    ..Default::default()
                });
                buffers.len() - 1
            });
        &mut buffers[slot]
    }

    fn instance(&mut self, shape: &Shape, piece: &Piece) {
        for surface in &shape.surfaces {
            let mode = if surface.pass == 0 && piece.opacity < 1. {
                1
            } else {
                surface.pass
            };
            let batch = self.reserve(mode, surface.texture, surface.vertices.len());
            let start = batch.vertices.len() as u16;
            let opacity = piece.opacity.clamp(0., 1.);
            let glow = piece.glow.to_array().map(|c| (255. * c) as u8);
            if opacity == 1.0 && glow == [0; 3] {
                batch.vertices.extend(surface.vertices.iter().map(|&v| Vertex {
                    xyz: piece.transform.transform_point3(v.xyz.into()).into(),
                    ..v
                }));
            } else {
                batch.vertices.extend(surface.vertices.iter().map(|&v| {
                    let mut colour = v.colour;
                    for k in 0..3 {
                        colour[k] = colour[k].saturating_add(glow[k]);
                        // Sum, exclusion and darken use the source RGB
                        // directly. Zero opacity must leave the scene intact.
                        if mode >= 3 {
                            colour[k] = (colour[k] as f32 * opacity) as u8;
                        }
                    }
                    colour[3] = (colour[3] as f32 * opacity) as u8;
                    Vertex {
                        xyz: piece.transform.transform_point3(v.xyz.into()).into(),
                        colour,
                        ..v
                    }
                }));
            }
            batch.indices.extend(surface.indices.iter().map(|i| start + *i));
        }
    }

    fn flush(&mut self, camera: Mat4) {
        // The UI pass resets the projection; restore depth writes here for
        // the next clear. No GL calls take place on the simulation workers.
        unsafe { super::transform(camera.to_cols_array().as_ptr(), 1) }
        let mut current = None;
        for (&(mode, _), buffers) in &self.batches {
            for batch in buffers.iter().filter(|b| !b.indices.is_empty()) {
                if current != Some(mode) {
                    unsafe { effect_pass(mode.into()) }
                    current = Some(mode);
                }
                batch.draw();
                self.stats.draws += 1;
            }
        }
        if current.is_some() {
            unsafe { effect_pass(-1) }
        }
    }
}

pub(crate) struct Effects {
    scenes: BTreeMap<AssetReference, Art>,
    ribbons: Vec<(u32, Vec<[Vec2; 2]>)>,
    groups: Groups,
    pub(super) loads: usize,
}

impl Effects {
    pub(crate) fn prepare_opening(
        lib: &ContentLibrary,
        rules: &capsule_simulation::battle::BattleRules,
    ) -> anyhow::Result<BTreeMap<AssetReference, SceneFile>> {
        let mut files = BTreeMap::new();
        let shared = lib.effects.values().filter_map(|fx| fx.scene.as_ref());
        let trails = rules
            .definition()
            .trails
            .pictures
            .iter()
            .map(|r| &r.picture.scene);
        for key in shared.chain(trails) {
            if !files.contains_key(key) {
                files.insert(key.clone(), lib.model::<SceneFile>(key)?);
            }
        }
        Ok(files)
    }

    pub(crate) fn shared(
        lib: &ContentLibrary,
        rules: &capsule_simulation::battle::BattleRules,
        prepared: BTreeMap<AssetReference, SceneFile>,
    ) -> anyhow::Result<Self> {
        let mut effects = Self {
            scenes: prepared
                .into_iter()
                .map(|(key, file)| (key, Art::new(file)))
                .collect(),
            ribbons: Vec::new(),
            groups: Groups::default(),
            loads: 0,
        };
        // Decode the shared effect archive once while the loading screen is
        // visible. All of the standard impacts, jets and beams reuse it.
        for asset in lib.effects.values().filter_map(|fx| fx.scene.as_ref()) {
            effects.load(lib, asset)?;
        }
        for ribbon in &rules.definition().trails.pictures {
            let picture = &ribbon.picture;
            effects.load(lib, &picture.scene)?;
            let (texture, size) = effects.scenes[&picture.scene]
                .picture(picture.piece)
                .unwrap_or((0, Vec2::ONE));
            effects.ribbons.push((
                texture,
                ribbon
                    .rows
                    .iter()
                    .map(|row| row.map(|p| Vec2::from(p) / size))
                    .collect(),
            ));
        }
        for art in effects.scenes.values_mut() {
            art.idle = None;
        }
        checkpoint!("Preloaded {} effect scenes", effects.scenes.len());
        Ok(effects)
    }

    pub fn new(
        lib: &ContentLibrary,
        scene: &mut crate::game::Match,
        prepared: BTreeMap<AssetReference, SceneFile>,
        mut refresh: impl FnMut() -> anyhow::Result<()>,
    ) -> anyhow::Result<Self> {
        let mut effects = Self::shared(lib, scene.battle.rules(), prepared)?;
        // Keep the decoded scene and its uploaded textures in one place.
        // Loading a private shot during combat used to decode this file again.
        for (key, file) in std::mem::take(&mut scene.models) {
            refresh()?;
            let art = effects.scenes.entry(key).or_insert_with(|| Art::new(file));
            // Prepared waves may enter minutes later. The idle timer only
            // applies to additional appearances loaded during the fight.
            art.idle = None;
            art.prepare_fighter();
        }
        Ok(effects)
    }

    pub(super) fn preload(
        &mut self,
        lib: &ContentLibrary,
        mut reserves: Vec<crate::game::ReserveModel>,
        mode: ReserveLoad,
        mut running: impl FnMut() -> bool,
        log: impl Fn(std::fmt::Arguments<'_>),
    ) -> anyhow::Result<()> {
        if !reserves.is_empty() {
            let mut bytes = 0;
            let mut count = 0;
            let mut reused = 0;
            let scheduled = reserves.len();
            #[cfg(vita_debugger)]
            let (mut decode_us, mut geometry_us, mut upload_us) = (0, 0, 0);
            #[cfg(vita_debugger)]
            let mut peak = (0, [0; 3]);
            #[cfg(vita_debugger)]
            let mut staged = 0;
            for index in 0..scheduled {
                if mode != ReserveLoad::Briefing && !running() {
                    break;
                }
                #[cfg(target_os = "vita")]
                if !room_for_reserve(
                    &mut reserves[index..],
                    reserve_heap_mb(mode == ReserveLoad::Demo, index),
                    crate::diagnostics::heap_mb,
                ) {
                    break;
                }
                let crate::game::ReserveModel { key, archive } = &mut reserves[index];
                let data = archive.take();
                reused += usize::from(data.is_some());
                let budget = 40 * 1024 * 1024 - bytes;
                #[cfg(target_os = "vita")]
                let budget = budget.min(unsafe { graphics_free() }.saturating_sub(20 * 1024 * 1024));
                // No lookahead: finish and account for this fighter before
                // testing the heap for the next one. Keep low-memory, demo
                // and non-VS uploads on the existing serial path.
                let threaded = mode == ReserveLoad::Briefing;
                #[cfg(target_os = "vita")]
                let threaded = threaded && crate::diagnostics::heap_mb() >= 68;
                let load = || -> anyhow::Result<_> {
                    let start = crate::diagnostics::micros();
                    let file = if let Some(data) = &data {
                        SceneFile::archive_shared_images(data)?
                    } else {
                        crate::game::fighter_scene(lib, key)?
                    };
                    let decoded = crate::diagnostics::micros();
                    let size = file.model.textures.iter().map(|t| t.pixels.len()).sum::<usize>();
                    let object = (threaded && size <= budget).then(|| Object::prepare_fighter(&file.model));
                    let prepared = crate::diagnostics::micros();
                    Ok((file, object, size, decoded - start, prepared - decoded))
                };
                let (file, object, size, _read, _geometry) = if threaded {
                    let Some(next) = during_briefing(load, &mut running)? else {
                        break;
                    };
                    next
                } else {
                    if mode == ReserveLoad::Briefing && !running() {
                        break;
                    }
                    load()?
                };
                drop(data);
                #[cfg(vita_debugger)]
                {
                    decode_us += _read;
                    geometry_us += _geometry;
                }
                if size > budget {
                    continue;
                }
                // Leave space for geometry, the HUD, VS and later effects.
                #[cfg(target_os = "vita")]
                if unsafe { graphics_free() } < size + 20 * 1024 * 1024 {
                    continue;
                }
                #[cfg(vita_debugger)]
                let start = crate::diagnostics::micros();
                let mut art = Art::new(file);
                art.idle = None;
                if let Some(mut object) = object {
                    #[cfg(vita_debugger)]
                    {
                        staged += 1;
                    }
                    object.upload_fighter(&art.scene.model, &art.textures);
                    art.fighter = Some(object);
                } else {
                    art.prepare_fighter();
                }
                self.scenes.insert(key.clone(), art);
                #[cfg(vita_debugger)]
                {
                    let upload = crate::diagnostics::micros() - start;
                    upload_us += upload;
                    if _read + _geometry + upload > peak.1.iter().sum::<u64>() {
                        peak = (index, [_read, _geometry, upload]);
                    }
                }
                bytes += size;
                count += 1;
            }
            log(format_args!(
                "Reserve GPU uploads: {count}/{scheduled} ({} KiB), reused {reused} archives",
                bytes / 1024
            ));
            #[cfg(vita_debugger)]
            log(format_args!(
                "Reserve preparation: read_decode_us={decode_us} upload_us={upload_us} free_vram_kib={} geometry_us={geometry_us} staged={staged} slowest={} us={:?}",
                unsafe { graphics_free() } / 1024,
                peak.0,
                peak.1
            ));
        }
        Ok(())
    }

    fn load(&mut self, lib: &ContentLibrary, key: &AssetReference) -> anyhow::Result<()> {
        if let Some(art) = self.scenes.get_mut(key) {
            if let Some(idle) = &mut art.idle {
                *idle = 0;
            }
        } else {
            crate::game::check_memory()?;
            self.scenes
                .insert(key.clone(), Art::new(crate::game::fighter_scene(lib, key)?));
            self.loads += 1;
        }
        Ok(())
    }

    pub fn load_visible(&mut self, lib: &ContentLibrary, frame: &Frame) -> anyhow::Result<()> {
        self.loads = 0;
        let visuals = &frame.visuals;
        self.scenes.retain(|key, art| {
            let Some(idle) = &mut art.idle else { return true };
            if *idle < IDLE_FRAMES {
                *idle += 1;
                return true;
            }
            if visuals.files.contains(key) || frame.units.iter().any(|u| u.appearance.as_ref() == Some(key)) {
                return true;
            }
            for texture in &art.textures {
                if texture.0 != 0 {
                    for mode in EFFECT_PASSES {
                        self.groups.batches.remove(&(mode, texture.0));
                    }
                }
            }
            false
        });
        for (index, unit) in frame.units.iter().enumerate() {
            let key = unit
                .appearance
                .as_ref()
                .ok_or_else(|| anyhow::anyhow!("No appearance for visible fighter {index}"))?;
            self.load(lib, key)?;
        }
        for key in &visuals.files {
            self.load(lib, key)?;
        }
        Ok(())
    }

    pub fn draw_unit(
        &mut self,
        unit: &Fighter,
        camera: Mat4,
        stats: &mut super::FighterStats,
        late: bool,
    ) -> bool {
        if let Some(art) = unit.appearance.as_ref().and_then(|key| self.scenes.get_mut(key)) {
            let (object, model) = art.prepare_fighter();
            return object.draw_unit(model, unit, camera, stats, late);
        }
        false
    }

    pub fn draw(&mut self, visuals: &Visuals, camera: Mat4) -> Stats {
        let out = &mut self.groups;
        out.begin();
        let mut remaining = DECORATIVE_VERTICES;
        // Conservative clipping in homogeneous space, including long beams.
        let planes = [
            camera.row(3) + camera.row(0),
            camera.row(3) - camera.row(0),
            camera.row(3) + camera.row(1),
            camera.row(3) - camera.row(1),
            camera.row(3) + camera.row(2),
        ]
        .map(|p| p / p.truncate().length());
        for (n, piece) in visuals.pieces.iter().enumerate() {
            if piece.opacity <= 0. || !piece.transform.is_finite() {
                continue;
            }
            let Some(scene) = self.scenes.get_mut(&visuals.files[piece.source]) else {
                continue;
            };
            if let Some(area) = piece.area {
                if n >= visuals.decorative_from {
                    if remaining < 4 {
                        out.stats.omitted += 1;
                        continue;
                    }
                    remaining -= 4;
                }
                let Some((texture, grid)) = scene.picture(0) else {
                    continue;
                };
                let size = Vec2::from(area.size.map(|v| v as f32));
                let uv = Vec2::from(area.corner.map(|v| v as f32)) / grid;
                let step = size / grid;
                let batch = out.reserve(1, texture, 4);
                let start = batch.vertices.len();
                batch.quad(
                    [-size.x * 0.5, size.y * 0.5, size.x, -size.y],
                    [uv.x, uv.y, step.x, step.y],
                    [255, 255, 255, (255. * piece.opacity) as u8],
                );
                for v in &mut batch.vertices[start..] {
                    v.xyz = piece.transform.transform_point3(v.xyz.into()).into();
                }
                continue;
            }
            let shape = scene.shape(piece);
            let axes = piece.transform.matrix3;
            let radius = shape.radius
                * (axes.x_axis.length_squared()
                    + axes.y_axis.length_squared()
                    + axes.z_axis.length_squared())
                .sqrt();
            let centre = Vec3::from(piece.transform.translation).extend(1.);
            if planes.iter().any(|p| p.dot(centre) < -radius) {
                continue;
            }
            if n >= visuals.decorative_from {
                if shape.vertices > remaining {
                    out.stats.omitted += 1;
                    continue;
                }
                remaining -= shape.vertices;
            }
            out.instance(shape, piece);
        }
        for trail in &visuals.trails {
            let places = &visuals.places[trail.places.clone()];
            if places.len() < 2 || places.len() > 32767 {
                continue;
            }
            let texture = trail.picture.and_then(|i| self.ribbons.get(i));
            let batch = out.reserve(pass(trail.blend), texture.map_or(0, |t| t.0), places.len() * 2);
            let colour = trail.colour.map(|c| (c * 255.) as u8);
            for (i, points) in places.iter().enumerate() {
                let first = batch.vertices.len() as u16;
                let row = texture
                    .and_then(|(_, rows)| rows.get(i * rows.len().saturating_sub(1) / (places.len() - 1)));
                for (side, point) in points.iter().enumerate() {
                    let uv = row.map_or(Vec2::ZERO, |r| r[side]);
                    batch.vertices.push(Vertex {
                        xyz: (*point).into(),
                        uv: uv.into(),
                        colour,
                    });
                }
                if i > 0 {
                    batch
                        .indices
                        .extend([first - 2, first - 1, first, first - 1, first + 1, first]);
                }
            }
        }
        out.flush(camera);
        out.stats
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use capsule_model::{scene::PictureAnchor, texture::TextureImage};
    use glam::Affine3A;

    #[test]
    fn reserve_loader_finishes_before_cancellation_returns() -> anyhow::Result<()> {
        use std::sync::atomic::{AtomicBool, Ordering};
        let done = AtomicBool::new(false);
        let result = during_briefing(
            || {
                done.store(true, Ordering::Release);
                Ok(5)
            },
            &mut || false,
        )?;
        assert_eq!(result, None);
        assert!(done.load(Ordering::Acquire));
        assert_eq!(during_briefing(|| Ok(5), &mut || true)?, Some(5));
        assert!(during_briefing::<()>(|| anyhow::bail!("bad archive"), &mut || true).is_err());
        Ok(())
    }

    #[test]
    #[ignore = "requires CAPSULE_DISC and CAPSULE_CACHE"]
    fn reserve_geometry_is_ready_before_any_gl_call() -> anyhow::Result<()> {
        use anyhow::Context;
        let disc = std::env::var_os("CAPSULE_DISC").context("disc")?;
        let cache = std::env::var_os("CAPSULE_CACHE").context("cache")?;
        let game = crate::game::Game::load(
            crate::paths(disc.into(), "../../content"),
            std::path::Path::new(&cache),
        )?;
        let mut choice = game.defaults();
        choice.challenge = Some((0, 0));
        let scene = game.start(choice, 65_339_132)?;
        assert!(!scene.reserve_models.is_empty());
        for reserve in scene.reserve_models {
            let file = crate::game::fighter_scene(&game.library, &reserve.key)?;
            let object = during_briefing(|| Ok(Object::prepare_fighter(&file.model)), &mut || true)?.unwrap();
            assert!(!object.batches.is_empty());
            assert!(object._textures.is_empty());
            assert_eq!(object.batches.len(), object.skin.len());
            for (batch, skin) in object.batches.iter().zip(&object.skin) {
                assert!(batch.gpu.is_none() && batch.texture as usize <= file.model.textures.len());
                assert!(batch.indices.iter().all(|&i| (i as usize) < batch.vertices.len()));
                if let Some(id) = skin.joint() {
                    assert!((id as usize) < file.model.skeleton.joints.len());
                }
            }
        }
        Ok(())
    }

    #[test]
    fn release_distant_archives_first_and_never_cross_the_heap_limit() {
        let mut queue = [0, 1, 2].map(|i| crate::game::ReserveModel {
            key: AssetReference::inside("pl080c.pzz".to_owned().try_into().unwrap(), i),
            archive: Some(vec![i as u8]),
        });
        assert!(room_for_reserve(&mut queue, 62, || 62));
        assert!(queue.iter().all(|m| m.archive.is_some()));
        let mut free = [61, 61, 62].into_iter();
        assert!(room_for_reserve(&mut queue, 62, || free.next().unwrap()));
        assert_eq!(queue[0].archive.as_deref(), Some([0].as_slice()));
        assert!(queue[1..].iter().all(|m| m.archive.is_none()));
        assert!(!room_for_reserve(&mut queue, 62, || 61));
        assert!(queue.iter().all(|m| m.archive.is_none()));
        assert_eq!(queue[0].key.entry, Some(0));
    }

    #[test]
    fn only_the_first_twelve_demo_appearances_get_extra_headroom() {
        for index in 0..16 {
            assert_eq!(reserve_heap_mb(true, index), if index < 12 { 62 } else { 64 });
            assert_eq!(reserve_heap_mb(false, index), 64);
        }
    }

    #[test]
    fn baked_effects_count_only_distinct_corners() {
        let mut scene = SceneFile::from_picture(TextureImage::white(), 1., PictureAnchor::Middle);
        let mesh = &mut scene.model.meshes[0];
        mesh.vertices.push(mesh.vertices[0]);
        mesh.vertices.push(mesh.vertices[2]);
        mesh.indices = vec![0, 1, 2, 4, 5, 3];
        let shape = bake(&scene, &[vec![0]], |_| 0, Some(0), 0.);
        assert_eq!(shape.vertices, 4);
        assert_eq!(shape.surfaces[0].indices, [0, 1, 2, 0, 2, 3]);
    }

    #[test]
    fn instances_share_a_draw_and_keep_their_transforms_and_opacity() {
        let scene = SceneFile::from_picture(TextureImage::white(), 1., PictureAnchor::Middle);
        let shape = bake(&scene, &[vec![0]], |_| 0, Some(0), 0.);
        assert_eq!(shape.vertices, 4);
        let mut groups = Groups::default();
        let mut piece = Piece {
            source: 0,
            index: Some(0),
            transform: Affine3A::IDENTITY,
            frame: 0.,
            repeats: false,
            opacity: 0.5,
            glow: Vec3::ZERO,
            area: None,
        };
        groups.instance(&shape, &piece);
        piece.transform = Affine3A::from_translation(Vec3::X * 7.);
        groups.instance(&shape, &piece);
        let batch = &groups.batches[&(1, 0)][0];
        assert_eq!(batch.vertices.len(), 8);
        assert_eq!(batch.vertices[4].xyz[0] - batch.vertices[0].xyz[0], 7.);
        assert_eq!(batch.vertices[0].colour[3], 127);
        assert_eq!(&batch.indices[6..], &[4, 5, 6, 4, 6, 7]);
        groups.begin();
        assert!(groups.batches[&(1, 0)][0].indices.is_empty());
    }

    #[test]
    fn batches_split_before_an_index_would_wrap() {
        let mut groups = Groups::default();
        let first = groups.reserve(2, 1, 65534);
        first.vertices.resize(
            65534,
            Vertex {
                xyz: [0.; 3],
                uv: [0.; 2],
                colour: [0; 4],
            },
        );
        assert!(groups.reserve(2, 1, 4).vertices.is_empty());
        assert_eq!(groups.batches[&(2, 1)].len(), 2);
    }
}
