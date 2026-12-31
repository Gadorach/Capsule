use std::collections::BTreeSet;
use std::sync::Arc;

use capsule_content::library::ModelError;
use capsule_model::edit::{MovementOwner, SurfaceEditError};
use capsule_model::material::{Material, TextureLayer};
use capsule_model::model::Model;
use capsule_model::texture::TextureImage;
use capsule_modelling::document::{DocumentTexture, ModelAssembly, ModelDocument, ModelPose};
use capsule_modelling::mesh::EditMesh;
use capsule_modelling::operation::OperationRefusal;
use capsule_modelling::outline::{ModelOutline, NodeSelection, OutlineNode, OutlineRow, surfaces_under};
use capsule_modelling::playback::Timeline;
use capsule_modelling::session::{EditFailure, EditMode, EditOperation, EditSession};
use capsule_modelling::sight::{MeshSight, PosedSurfaces, surface_edges};
use capsule_modelling::view::{Bounds, OrbitCamera};
use capsule_render::model::{ModelResource, ModelStore};
use tracing::warn;

use super::model_look::ModelLook;
use super::{Notice, ShownSurfaces, TextureShelf};
use crate::editor::EditorError;
use crate::model_editor::catalogue::{ModelEntry, ModelKind, ModelVariant};
use crate::model_editor::saving::ModelFile;
use crate::model_editor::{HeldKeys, ModelEditorView};

/// The model that is open, and what the player sees of it.
#[derive(Debug)]
pub struct OpenedModel {
    /// Its displayed name.
    pub name: String,
    /// Its file.
    pub file: ModelVariant,
    /// The model, with what has been done to it.
    pub session: EditSession,
    /// Which branches of its tree are open.
    pub outline: ModelOutline,
    /// The surfaces that are seen.
    pub shown: ShownSurfaces,
    /// Where the movement it plays is.
    pub timeline: Timeline,
    /// Where it is seen from.
    pub camera: OrbitCamera,
    /// Its images, as the interface shows them.
    pub textures: TextureShelf,
    /// Why the last thing the player asked could not be done, until the next one.
    pub notice: Option<Notice>,
    /// The file as it was read, and what has been written of what the player does.
    pub saving: ModelFile,
    /// The joint whose share of the vertices is looked at, with its part.
    looked_at: Option<(usize, u16)>,
    models: ModelStore,
    /// The materials as the graphics card has them.
    look: ModelLook,
    /// The surfaces as they are now.
    assembly: ModelAssembly,
    /// What the graphics card draws.
    resource: ModelResource,
    /// The surfaces that were seen when it was stored.
    stored: ShownSurfaces,
    /// The edges of each surface.
    edges: Vec<Vec<[u32; 2]>>,
    pose: ModelPose,
    places: PosedSurfaces,
    sight: MeshSight,
    /// What the geometry is seen as was made from.
    seen: Option<SeenGeometry>,
}

/// The geometry the player works on when it was last placed.
#[derive(Debug, Clone)]
struct SeenGeometry {
    part: usize,
    geometry: Arc<EditMesh>,
    shown: ShownSurfaces,
}

impl OpenedModel {
    /// Opens one of the files of a model, with what the player has already changed in it.
    ///
    /// # Errors
    /// Fails when the file cannot be read.
    pub fn open(
        view: &ModelEditorView,
        entry: &ModelEntry,
        position: usize,
    ) -> Result<Option<Self>, EditorError> {
        let ModelEditorView {
            library,
            models,
            mods,
            ..
        } = *view;
        let saving = ModelFile::read(library, entry, position, mods)?;
        let Some((variant, saving)) = entry.variants.get(position).zip(saving) else {
            return Ok(None);
        };
        let dyes = library.dyes_of(&variant.asset).map_err(ModelError::from)?;
        let document = saving.written().clone();
        let shown = ShownSurfaces::of_parts(&document, |part| entry.figure.shows(part));
        let name = match &variant.colour {
            Some(colour) if entry.variants.len() > 1 => format!("{} ({colour})", entry.name),
            _ => entry.name.clone(),
        };
        let mut outline = ModelOutline::default();
        outline.reveal(&document, OutlineNode::Joint { part: 0, joint: 0 });
        let mut opened = Self {
            name,
            file: variant.clone(),
            outline,
            timeline: Timeline::default(),
            camera: OrbitCamera::default(),
            textures: TextureShelf::default(),
            notice: None,
            saving,
            looked_at: None,
            models: models.clone(),
            look: ModelLook::new(dyes),
            assembly: ModelAssembly::default(),
            resource: models.store(&Model::default()),
            stored: ShownSurfaces::default(),
            edges: Vec::new(),
            pose: ModelPose::default(),
            places: PosedSurfaces::default(),
            sight: MeshSight::default(),
            seen: None,
            shown,
            session: EditSession::new(document, entry.figure.held.as_slice().into()),
        };
        opened.settle();
        if entry.kind == ModelKind::Stage
            && let Some(sky) = opened.part_around()
        {
            opened
                .shown
                .toggle(opened.session.document(), OutlineNode::Part(sky));
        }
        opened.frame(None, 1.0);
        Ok(Some(opened))
    }

    /// The model as it is now.
    pub const fn document(&self) -> &ModelDocument {
        self.session.document()
    }

    /// What the player has chosen last in its tree.
    pub const fn selected(&self) -> Option<OutlineNode> {
        self.session.state().nodes.active()
    }

    /// Whether the player works on the geometry of a part.
    pub fn is_shaping(&self) -> bool {
        self.session.state().mode != EditMode::Objects
    }

    /// Follows what the player has changed: the surfaces, the moment of the movement, and what is seen.
    pub fn settle(&mut self) {
        let played = self.session.state().played();
        let length = played.map_or(0.0, |(_, movement)| movement.animation.length);
        self.timeline.follow(length);
        self.session.go_to(self.timeline.frame);
        let has_changed = match self.follow() {
            Ok(has_changed) => has_changed,
            Err(error) => {
                let error = anyhow::Error::from(error);
                warn!(model = self.name, "the model cannot be drawn: {error:?}");
                false
            }
        };
        let document = self.session.document();
        let pose = self.session.state().pose();
        if has_changed || pose != self.pose {
            self.places = PosedSurfaces::new(document, &self.assembly.meshes, &pose);
            self.pose = pose;
        }
        let has_new_look = self.look.follow(document, &self.models, &mut self.resource);
        if has_changed || has_new_look || self.shown != self.stored {
            let meshes = self.assembly.meshes.iter().enumerate();
            let meshes = meshes.map(|(surface, mesh)| self.shown.shows(surface).then_some(mesh.as_ref()));
            self.resource = self
                .models
                .store_meshes(meshes, self.look.materials(), &self.resource);
            self.stored = self.shown.clone();
        }
        self.place_geometry();
    }

    /// Makes the surfaces that have changed again, and tells whether any has.
    fn follow(&mut self) -> Result<bool, SurfaceEditError> {
        let changed = self.assembly.follow(self.session.document())?;
        self.edges.resize(self.assembly.meshes.len(), Vec::new());
        for surface in &changed {
            self.edges[*surface] = surface_edges(&self.assembly.meshes[*surface]);
        }
        Ok(!changed.is_empty())
    }

    /// Places the geometry the player works on, once it has changed.
    fn place_geometry(&mut self) {
        let EditMode::Mesh(work) = &self.session.state().mode else {
            self.seen = None;
            return;
        };
        let part = self.document().parts.get(work.part);
        let Some(geometry) = part.and_then(|part| part.geometry.clone()) else {
            return;
        };
        let is_same = self.seen.as_ref().is_some_and(|seen| {
            seen.part == work.part && Arc::ptr_eq(&seen.geometry, &geometry) && seen.shown == self.shown
        });
        if !is_same {
            let part = work.part;
            let placement = self.session.state().placement(part);
            self.sight = MeshSight::new(&geometry, placement, |surface| self.shown.shows(surface));
            self.seen = Some(SeenGeometry {
                part,
                geometry,
                shown: self.shown.clone(),
            });
        }
    }

    /// Does something to the model, or remembers why it cannot be done, and tells whether it is done.
    pub fn operate(&mut self, operation: EditOperation) -> bool {
        let done = self.session.operate(operation);
        self.follow_result(done)
    }

    /// Does something whose values the player goes on changing, as a single thing until they are let go.
    pub fn go_on(&mut self, about: &'static str, operation: EditOperation) {
        let done = self.session.go_on(about, operation);
        self.follow_result(done);
    }

    /// Puts a picture of the player in the place of an image of the model.
    pub fn replace_image(&mut self, position: usize, image: TextureImage) {
        self.session.change("image", |state| {
            if let Some(texture) = state.document.textures.get_mut(position) {
                let image = image.in_place_of(&texture.image);
                Arc::make_mut(texture).image = image;
            }
        });
        self.session.end_change();
    }

    /// Makes a material show a picture of the player over its other images.
    pub fn add_image(&mut self, material: usize, name: Option<String>, image: TextureImage) {
        self.session.change("image", |state| {
            let document = &mut state.document;
            if let Some(material) = document.materials.get_mut(material) {
                let layer = TextureLayer::showing(document.textures.len());
                Arc::make_mut(material).material.layers.push(layer);
                document.textures.push(Arc::new(DocumentTexture { name, image }));
            }
        });
        self.session.end_change();
    }

    /// Remembers why something cannot be done, and tells whether it is done.
    pub fn follow_result(&mut self, done: Result<(), EditFailure>) -> bool {
        self.notice = done.err().map(Notice::Refused);
        self.notice.is_none()
    }

    /// Remembers that something needs a selection that is not there.
    pub fn refuse_nothing(&mut self) {
        self.notice = Some(Notice::Refused(OperationRefusal::NothingSelected.into()));
    }

    /// The part the player works on, or the one of what is chosen last in the tree, or the first one that is seen.
    pub fn chosen_part(&self) -> usize {
        if let Some((work, _)) = self.session.state().mesh() {
            return work.part;
        }
        let part_of = |node: OutlineNode| node.part(self.document());
        let first = || (0..self.document().surfaces.len()).find(|surface| self.sees(*surface));
        let chosen = self.selected().and_then(part_of);
        let chosen = chosen.or_else(|| part_of(OutlineNode::Surface(first()?)));
        chosen.unwrap_or_default()
    }

    /// The surface of new faces: the one chosen last in the tree, or the first one of the part.
    pub fn surface_for_faces(&self) -> usize {
        let part = self.chosen_part();
        let surfaces: Vec<_> = self
            .document()
            .surfaces_of(part)
            .map(|(surface, _)| surface)
            .collect();
        let chosen = self.selected().and_then(|node| self.surfaces_of(node).next());
        let chosen = chosen.filter(|surface| surfaces.contains(surface));
        let seen = || {
            surfaces
                .iter()
                .copied()
                .find(|surface| self.shown.shows(*surface))
        };
        chosen
            .or_else(seen)
            .or_else(|| surfaces.first().copied())
            .unwrap_or_default()
    }

    /// The joint chosen last in the tree, or the one that carries the surface chosen last, with its part.
    pub fn chosen_joint(&self) -> (usize, usize) {
        let part = self.chosen_part();
        if let Some(OutlineNode::Joint { part, joint }) = self.selected() {
            return (part, joint);
        }
        let surface = self.document().surfaces.get(self.surface_for_faces());
        let surface = surface.filter(|surface| surface.part == part && !surface.is_removed);
        (part, surface.map_or(0, |surface| surface.joint))
    }

    /// Plays a movement from its start, or goes back to the rest.
    pub fn play(&mut self, movement: Option<usize>) {
        self.session.play(movement);
        self.start_movement();
        self.timeline.is_playing = movement.is_some();
    }

    /// Goes to the start of the movement that has just been chosen.
    pub fn start_movement(&mut self) {
        let played = self.session.state().played();
        let length = played.map_or(0.0, |(_, movement)| movement.animation.length);
        self.timeline.take(length);
        self.timeline.is_playing = false;
        self.session.go_to(0.0);
    }

    /// Stops the movement at a whole frame, where keys can be put.
    pub fn hold_movement(&mut self) {
        self.timeline.stop();
        self.session.go_to(self.timeline.frame);
    }

    /// Chooses keys of the first movement of a part, with what they change, and shows this part alone.
    pub fn hold(&mut self, keys: HeldKeys) {
        let HeldKeys {
            part,
            property,
            frames,
        } = keys;
        let owner = MovementOwner::Part { part, index: 0 };
        let mut movements = self.document().movements.iter();
        let movement = movements.position(|movement| movement.owner == owner);
        self.session.leave();
        self.session.play(movement);
        self.start_movement();
        self.timeline.go_to(frames[1]);
        self.session.go_to(self.timeline.frame);
        let whole = OutlineNode::Part(part);
        self.shown.isolate(self.session.document(), whole);
        self.select(Some(whole), false);
        let chosen = self.session.state().keys_like(property, frames);
        let owners: BTreeSet<_> = chosen.keys.iter().map(|key| key.track.property.owner()).collect();
        for (position, owner) in owners.into_iter().enumerate() {
            let node = OutlineNode::of_key_owner(owner, self.session.document(), part);
            self.select(node, position > 0);
        }
        self.session.choose_keys(chosen);
        self.settle();
        self.frame(Some(whole), 1.0);
    }

    /// Shows the whole of what is under a node, or of everything that is seen.
    pub fn frame(&mut self, node: Option<OutlineNode>, aspect_ratio: f32) {
        if let Some(bounds) = self.bounds(node).or_else(|| self.bounds(None)) {
            self.camera.frame(&bounds, aspect_ratio);
        }
    }

    /// Shows the whole of what is selected.
    pub fn frame_selected(&mut self, aspect_ratio: f32) {
        let selected = self.session.state().mesh().and_then(|(work, _)| {
            let vertices = work.selection.vertices.iter();
            Bounds::of(vertices.filter_map(|vertex| self.sight.vertices.get(vertex).copied()))
        });
        match selected {
            Some(bounds) => self.camera.frame(&bounds, aspect_ratio),
            None => self.frame(self.selected(), aspect_ratio),
        }
    }

    /// Selects something alone, or with the rest, and shows it in the tree.
    pub fn select(&mut self, node: Option<OutlineNode>, is_added: bool) {
        let mut nodes = self.session.state().nodes.clone();
        match node {
            Some(node) if is_added => nodes.toggle(node),
            Some(node) => nodes = NodeSelection::only(node),
            None if is_added => {}
            None => nodes = NodeSelection::default(),
        }
        self.session.choose(nodes);
        if let Some(node) = node {
            self.outline.reveal(self.session.document(), node);
        }
    }

    /// Selects something with the rest, and what is between it and what was selected last in the lines of the tree.
    pub fn select_to(&mut self, node: OutlineNode, rows: &[OutlineRow]) {
        let mut nodes = self.session.state().nodes.clone();
        nodes.reach(rows, node);
        self.session.choose(nodes);
    }

    /// What the graphics card draws.
    pub const fn resource(&self) -> &ModelResource {
        &self.resource
    }

    /// The materials as they are now.
    pub fn materials(&self) -> &[Material] {
        self.look.materials()
    }

    /// The joint whose share of the vertices is looked at, by its position in the part the player works on.
    ///
    /// It is the one that is chosen in the tree until the player looks at another one.
    pub fn weighted_joint(&self) -> Option<u16> {
        let part = self.chosen_part();
        let chosen = match self.selected() {
            Some(OutlineNode::Joint { part: own, joint }) if own == part => u16::try_from(joint).ok(),
            _ => None,
        };
        let looked_at = self.looked_at.filter(|(own, _)| *own == part);
        looked_at.map(|(_, joint)| joint).or(chosen)
    }

    /// Looks at the share a joint has of the vertices.
    pub fn look_at_weights(&mut self, joint: Option<u16>) {
        self.looked_at = joint.map(|joint| (self.chosen_part(), joint));
    }

    /// The surfaces as they are now.
    pub const fn assembly(&self) -> &ModelAssembly {
        &self.assembly
    }

    /// The joints at the moment of the movement.
    pub const fn pose(&self) -> &ModelPose {
        &self.pose
    }

    /// The places of the vertices at the moment of the movement.
    pub const fn places(&self) -> &PosedSurfaces {
        &self.places
    }

    /// The geometry the player works on, as it is placed in the model.
    pub const fn sight(&self) -> &MeshSight {
        &self.sight
    }

    /// The edges of each surface.
    pub fn edges(&self) -> &[Vec<[u32; 2]>] {
        &self.edges
    }

    /// Whether a surface is seen at the moment of the movement.
    pub fn sees(&self, surface: usize) -> bool {
        let joint = self.document().surfaces.get(surface).and_then(|surface| {
            let part = self.pose.parts.get(surface.part)?;
            part.visible.get(surface.joint)
        });
        self.shown.shows(surface) && joint == Some(&true)
    }

    /// The surfaces a node has.
    pub fn surfaces_of(&self, node: OutlineNode) -> impl Iterator<Item = usize> + use<> {
        surfaces_under(self.document(), node).into_iter()
    }

    /// The part that is around all the others, such as the sky of a stage.
    fn part_around(&self) -> Option<usize> {
        let parts = 0..self.document().parts.len();
        let bounds = parts.filter_map(|part| Some((part, self.bounds(Some(OutlineNode::Part(part)))?)));
        let bounds: Vec<_> = bounds.collect();
        let is_around = |(part, around): &&(usize, Bounds)| {
            bounds
                .iter()
                .all(|(other, inside)| other == part || around.contains(inside))
        };
        let around = bounds.iter().filter(|_| bounds.len() > 1).find(is_around);
        around.map(|(part, _)| *part)
    }

    /// The box around what is under a node, or around everything that is seen.
    fn bounds(&self, node: Option<OutlineNode>) -> Option<Bounds> {
        let Some(node) = node else {
            return self.places.bounds(|surface| self.sees(surface));
        };
        let surfaces = surfaces_under(self.document(), node);
        self.places.bounds(|surface| surfaces.contains(&surface))
    }
}
