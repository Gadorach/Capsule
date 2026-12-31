use std::collections::HashMap;

use crate::DecodeError;
use crate::hsd::Archive;
use crate::interchange::SceneNames;
use crate::mesh::Mesh;
use crate::scene::{SceneFile, ScenePlaces, decode_archive};

/// A file of the game that is written here, in which what the scene is made of has a name.
#[derive(Debug, Clone, PartialEq, Default)]
pub(in crate::interchange) struct NamedArchive {
    pub(in crate::interchange) scene: SceneFile,
    pub(in crate::interchange) names: SceneNames,
    /// The name of each movement of each piece.
    pub(in crate::interchange) movements: Vec<Vec<String>>,
}

impl NamedArchive {
    /// Reads a file, or nothing when only its scene has a name.
    pub(in crate::interchange) fn read(content: &[u8]) -> Result<Option<Self>, DecodeError> {
        let Ok(archive) = Archive::whole(content) else {
            return Ok(None);
        };
        if archive.symbols().len() <= 1 {
            return Ok(None);
        }
        let (scene, places) = decode_archive(&archive)?;
        let mut names: HashMap<usize, &str> = HashMap::new();
        for symbol in archive.symbols() {
            names.entry(symbol.offset).or_insert(&symbol.name);
        }
        let mut read = Self::of(scene, &places, &names);
        read.join_polygons();
        Ok(Some(read))
    }

    /// Names a scene, `names` being those of the places of the file.
    fn of(scene: SceneFile, places: &ScenePlaces, names: &HashMap<usize, &str>) -> Self {
        let named = |place: &usize| {
            names
                .get(place)
                .map(|name| (*name).to_owned())
                .unwrap_or_default()
        };
        let all = |places: &[usize]| -> Vec<String> { places.iter().map(named).collect() };
        let placed = |places: &HashMap<usize, usize>, count: usize| {
            let mut all = vec![String::new(); count];
            for (place, position) in places {
                if let Some(name) = all.get_mut(*position) {
                    *name = named(place);
                }
            }
            all
        };
        let own = SceneNames {
            pieces: all(&places.pieces),
            joints: all(&places.joints),
            surfaces: all(&places.surfaces),
            materials: placed(&places.materials, scene.model.materials.len()),
            textures: placed(&places.images, scene.model.textures.len()),
        };
        Self {
            movements: places.movements.iter().map(|places| all(places)).collect(),
            names: own,
            scene,
        }
    }

    /// Makes the polygons of a surface one again, of which only the first one has a name.
    fn join_polygons(&mut self) {
        let meshes = std::mem::take(&mut self.scene.model.meshes);
        let names = std::mem::take(&mut self.names.surfaces);
        let mut kept: Vec<Mesh> = Vec::with_capacity(meshes.len());
        let mut positions = Vec::with_capacity(meshes.len());
        for (mesh, name) in meshes.into_iter().zip(names) {
            let is_more = |last: &&mut Mesh| {
                name.is_empty()
                    && (last.joint, last.material, last.culling) == (mesh.joint, mesh.material, mesh.culling)
            };
            let has_name = self.names.surfaces.last().is_some_and(|name| !name.is_empty());
            if let Some(last) = kept.last_mut().filter(is_more).filter(|_| has_name) {
                join(last, mesh);
            } else {
                kept.push(mesh);
                self.names.surfaces.push(name);
            }
            positions.push(kept.len() - 1);
        }
        self.scene.model.meshes = kept;
        let animations = self
            .scene
            .pieces
            .iter_mut()
            .flat_map(|piece| &mut piece.animations);
        for animation in animations {
            let shapes = std::mem::take(&mut animation.shapes).into_iter();
            let shapes = shapes.filter_map(|(mesh, track)| Some((*positions.get(mesh)?, track)));
            animation.shapes = shapes.collect();
        }
    }
}

/// Puts the triangles of a mesh after those of another one.
fn join(mesh: &mut Mesh, other: Mesh) {
    let first = u32::try_from(mesh.vertices.len()).unwrap_or(u32::MAX);
    mesh.vertices.extend(other.vertices);
    mesh.indices
        .extend(other.indices.into_iter().map(|corner| corner + first));
    for (form, places) in mesh.shapes.forms.iter_mut().zip(other.shapes.forms) {
        form.extend(places);
    }
}
