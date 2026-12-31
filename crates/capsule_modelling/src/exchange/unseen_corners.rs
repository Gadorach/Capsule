use std::collections::BTreeSet;

use glam::Vec3;

use super::place_grid::PlaceGrid;
use crate::mesh::EditMesh;
use crate::mesh::element::{EditVertex, VertexKey};
use crate::mesh::exchange::WeldReach;

/// The corners of the triangles that show nothing, among the vertices that a modelling program gives back.
#[derive(Debug)]
pub(super) struct UnseenCorners {
    reach: WeldReach,
    /// The vertices that come from the file of the model, and where they are.
    kept: (Vec<VertexKey>, PlaceGrid),
    /// The vertices that the program got, and where they were.
    sent: (Vec<EditVertex>, PlaceGrid),
    /// The vertices that are put back.
    returned: Vec<VertexKey>,
}

impl UnseenCorners {
    /// Looks among the vertices of a geometry that come from the file of the model.
    pub(super) fn new(
        geometry: &EditMesh,
        kept: BTreeSet<VertexKey>,
        sent: Vec<EditVertex>,
        reach: WeldReach,
    ) -> Self {
        let place = |key: &VertexKey| geometry.vertices.get(*key).map(|vertex| vertex.position);
        let kept: Vec<_> = kept.into_iter().filter(|key| place(key).is_some()).collect();
        let places = PlaceGrid::new(reach.0, kept.iter().filter_map(place));
        let sent_places = PlaceGrid::new(reach.0, sent.iter().map(|vertex| vertex.position));
        Self {
            reach,
            kept: (kept, places),
            sent: (sent, sent_places),
            returned: Vec::new(),
        }
    }

    /// The vertex that a corner of the file is, unless the program has moved it or taken it away.
    pub(super) fn vertex(&mut self, geometry: &mut EditMesh, corner: EditVertex) -> Option<VertexKey> {
        let near: Vec<_> = at(&self.kept, corner.position).collect();
        let mut same = near.iter().chain(&self.returned).copied();
        let same = same.find(|key| self.reach.welds(&geometry.vertices[*key], &corner));
        if same.is_some() {
            return same;
        }
        if at(&self.sent, corner.position).any(|sent| self.reach.welds(&sent, &corner)) {
            // Other joints move what is still there.
            return near.first().copied();
        }
        // The programs have never had the corners that no other triangle shows.
        let vertex = geometry.vertices.insert(corner);
        self.returned.push(vertex);
        Some(vertex)
    }
}

/// What is at a place in a list whose places are known.
fn at<T: Copy>((list, places): &(Vec<T>, PlaceGrid), place: Vec3) -> impl Iterator<Item = T> {
    places
        .at(place)
        .filter_map(|position| list.get(position as usize).copied())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mesh::element::VertexWeights;

    #[test]
    fn a_corner_is_put_back_unless_the_program_has_moved_it() {
        let vertex = |x: f32, joint: u16| EditVertex {
            position: Vec3::X * x,
            weights: VertexWeights::whole(joint),
        };
        let mut geometry = EditMesh::default();
        let kept = [vertex(0.0, 0), vertex(1.0, 5)].map(|own| geometry.vertices.insert(own));
        let sent = [vertex(0.0, 0), vertex(1.0, 0), vertex(2.0, 0)];
        let mut corners = UnseenCorners::new(&geometry, kept.into(), sent.into(), WeldReach(0.1));
        let mut found = |own: EditVertex| corners.vertex(&mut geometry, own);
        assert_eq!(found(vertex(0.01, 0)), Some(kept[0]));
        assert_eq!(found(vertex(1.0, 0)), Some(kept[1]));
        assert_eq!(found(vertex(2.0, 0)), None);
        let unknown = found(vertex(3.0, 0));
        assert!(unknown.is_some_and(|key| !kept.contains(&key)));
        assert_eq!(found(vertex(3.0, 0)), unknown);
        assert_ne!(found(vertex(3.0, 1)), unknown);
        assert_eq!(geometry.vertices.len(), 4);
    }
}
