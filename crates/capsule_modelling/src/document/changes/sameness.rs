use std::sync::Arc;

use crate::document::ModelDocument;

impl ModelDocument {
    /// Whether another state of the same model has nothing else.
    #[must_use]
    pub fn is_same(&self, other: &Self) -> bool {
        self.is_shared_with(other)
            || is_same(&self.surfaces, &other.surfaces)
                && is_same(&self.materials, &other.materials)
                && is_same(&self.textures, &other.textures)
                && is_same(&self.movements, &other.movements)
                && self.parts.len() == other.parts.len()
                && (0..self.parts.len()).all(|part| {
                    let [own, others] = [self, other].map(|document| &document.parts[part]);
                    Arc::ptr_eq(own, others)
                        || own.joints == others.joints && self.has_same_geometry(other, part)
                })
    }

    /// Whether another state of the same model shares everything with it, which is told at once.
    #[must_use]
    pub fn is_shared_with(&self, other: &Self) -> bool {
        is_shared(&self.parts, &other.parts)
            && is_shared(&self.surfaces, &other.surfaces)
            && is_shared(&self.materials, &other.materials)
            && is_shared(&self.textures, &other.textures)
            && is_shared(&self.movements, &other.movements)
    }

    /// Whether the geometry of a part is the same, which it also is when it has only been opened in one of them.
    fn has_same_geometry(&self, other: &Self, part: usize) -> bool {
        let [own, others] = [self, other].map(|document| document.parts[part].geometry.as_ref());
        match own.zip(others) {
            Some((own, other)) => Arc::ptr_eq(own, other),
            None => [self, other].into_iter().all(|document| {
                let mut surfaces = document.surfaces_of(part);
                surfaces.all(|(surface, _)| document.surface_edit(surface).is_none_or(|edit| edit.is_none()))
            }),
        }
    }
}

/// Whether two lists share all of what they have.
fn is_shared<T>(first: &[Arc<T>], second: &[Arc<T>]) -> bool {
    let mut both = first.iter().zip(second);
    first.len() == second.len() && both.all(|(first, second)| Arc::ptr_eq(first, second))
}

/// Whether two lists have the same things, those that they share not being looked at.
fn is_same<T: PartialEq>(first: &[Arc<T>], second: &[Arc<T>]) -> bool {
    let mut both = first.iter().zip(second);
    first.len() == second.len() && both.all(|(first, second)| Arc::ptr_eq(first, second) || first == second)
}
