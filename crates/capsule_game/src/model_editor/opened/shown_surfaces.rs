use std::collections::BTreeSet;

use capsule_modelling::document::ModelDocument;
use capsule_modelling::outline::{OutlineNode, surfaces_under};

/// The surfaces that the player does not want to see.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ShownSurfaces {
    hidden: BTreeSet<usize>,
}

impl ShownSurfaces {
    /// Every surface but those of the parts that `shows` leaves out.
    pub fn of_parts(document: &ModelDocument, shows: impl Fn(usize) -> bool) -> Self {
        let surfaces = document.surfaces.iter().enumerate();
        let hidden = surfaces.filter(|(_, surface)| !shows(surface.part));
        Self {
            hidden: hidden.map(|(position, _)| position).collect(),
        }
    }

    /// Whether a surface is seen.
    pub fn shows(&self, surface: usize) -> bool {
        !self.hidden.contains(&surface)
    }

    /// Whether anything of a node is seen, or nothing when it has no surface.
    pub fn shows_node(&self, document: &ModelDocument, node: OutlineNode) -> Option<bool> {
        let surfaces = surfaces_under(document, node);
        (!surfaces.is_empty()).then(|| surfaces.iter().any(|surface| self.shows(*surface)))
    }

    /// Hides everything under a node, or shows it again.
    pub fn toggle(&mut self, document: &ModelDocument, node: OutlineNode) {
        let surfaces = surfaces_under(document, node);
        if surfaces.iter().any(|surface| self.shows(*surface)) {
            self.hidden.extend(surfaces);
        } else {
            for surface in &surfaces {
                self.hidden.remove(surface);
            }
        }
    }

    /// Hides everything but what is under a node.
    pub fn isolate(&mut self, document: &ModelDocument, node: OutlineNode) {
        let kept = surfaces_under(document, node);
        self.hidden = (0..document.surfaces.len())
            .filter(|surface| !kept.contains(surface))
            .collect();
    }

    /// Shows everything.
    pub fn show_all(&mut self) {
        self.hidden.clear();
    }
}
