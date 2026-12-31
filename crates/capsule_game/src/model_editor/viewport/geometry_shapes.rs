use capsule_modelling::mesh::element::VertexKey;
use capsule_modelling::mesh::selection::{MeshElement, MeshSelection, SelectionMode};
use capsule_modelling::sight::EdgeSight;
use capsule_render::overlay::{
    OverlayColour, OverlayCorner, OverlayDepth, OverlayLayer, OverlayLine, OverlayPoint,
};
use glam::Vec3;

use super::Viewport;
use super::overlay_colours::{ACTIVE, CUT, EDGE, SELECTED_FACE, VERTEX, WEIGHTS};
use crate::free_view::SELECTED_COLOUR;
use crate::model_editor::opened::OpenedModel;

const EDGE_WIDTH: f32 = 1.0;
const SELECTED_WIDTH: f32 = 2.0;
const VERTEX_SIZE: f32 = 4.5;
const SELECTED_VERTEX_SIZE: f32 = 6.0;
const CUT_WIDTH: f32 = 2.0;

/// The geometry the player works on, with what is selected in it.
pub(super) fn geometry_layers(opened: &OpenedModel, viewport: &Viewport) -> Vec<OverlayLayer> {
    let Some((work, mesh)) = opened.session.state().mesh() else {
        return Vec::new();
    };
    let selection = &work.selection;
    let depth = if viewport.sees_through {
        OverlayDepth::Seen
    } else {
        OverlayDepth::Hidden
    };
    let mut layer = OverlayLayer::new(depth);
    let sight = opened.sight();
    match opened.weighted_joint().filter(|_| viewport.options.shows_weights) {
        Some(joint) => {
            let faces = sight.faces.iter();
            let corners = faces.flat_map(|face| face.triangle_corners());
            let corners = corners.map(|(vertex, place)| OverlayCorner {
                place,
                colour: weight_colour(
                    mesh.vertices
                        .get(vertex)
                        .map_or(0.0, |vertex| vertex.weights.of_joint(joint)),
                ),
            });
            layer.sheets = corners.collect();
        }
        None => {
            let faces = sight
                .faces
                .iter()
                .filter(|face| selection.faces.contains(&face.face));
            let corners = faces.flat_map(|face| face.triangle_corners());
            let corners = corners.map(|(_, place)| OverlayCorner {
                place,
                colour: SELECTED_FACE,
            });
            layer.sheets = corners.collect();
        }
    }
    let (chosen, others): (Vec<&EdgeSight>, Vec<&EdgeSight>) = sight
        .edges
        .iter()
        .partition(|edge| selection.edges.contains(&edge.edge));
    let plain = others
        .into_iter()
        .map(|edge| OverlayLine::plain(edge.ends, EDGE, EDGE_WIDTH));
    layer.lines.extend(plain);
    let active = |element: MeshElement| selection.active == Some(element) && selection.has(element);
    layer.lines.extend(chosen.into_iter().map(|edge| {
        let is_active = active(MeshElement::Edge(edge.edge));
        OverlayLine::plain(
            edge.ends,
            if is_active { ACTIVE } else { SELECTED_COLOUR },
            SELECTED_WIDTH,
        )
    }));
    if selection.mode() == SelectionMode::Vertices {
        layer.points = points(opened, selection);
    }
    let mut above = OverlayLayer::new(OverlayDepth::Seen);
    let cut = viewport.cut_lines.iter();
    above
        .lines
        .extend(cut.map(|line| OverlayLine::plain(*line, CUT, CUT_WIDTH)));
    vec![layer, above]
}

/// The vertices, those that are selected coming last.
fn points(opened: &OpenedModel, selection: &MeshSelection) -> Vec<OverlayPoint> {
    let vertices = opened.sight().vertices.iter();
    let point = |vertex: &VertexKey, place: &Vec3| {
        let is_selected = selection.vertices.contains(vertex);
        let is_active = selection.active == Some(MeshElement::Vertex(*vertex));
        OverlayPoint {
            place: *place,
            size: if is_selected {
                SELECTED_VERTEX_SIZE
            } else {
                VERTEX_SIZE
            },
            colour: match (is_selected, is_active) {
                (true, true) => ACTIVE,
                (true, false) => SELECTED_COLOUR,
                (false, _) => VERTEX,
            },
        }
    };
    let mut points: Vec<_> = vertices.map(|(vertex, place)| point(vertex, place)).collect();
    points.sort_by(|first, second| first.size.total_cmp(&second.size));
    points
}

/// The colour of a share, from 0 to 1.
fn weight_colour(share: f32) -> OverlayColour {
    let last = WEIGHTS.len() - 1;
    let place = share.clamp(0.0, 1.0) * last as f32;
    let first = place as usize;
    let (OverlayColour(before), OverlayColour(after)) = (WEIGHTS[first], WEIGHTS[(first + 1).min(last)]);
    let part = place.fract();
    OverlayColour(std::array::from_fn(|level| {
        let [before, after] = [before, after].map(|colour| f32::from(colour[level]));
        (before + (after - before) * part) as u8
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_share_goes_from_cold_to_warm() {
        assert_eq!(weight_colour(0.0), WEIGHTS[0]);
        assert_eq!(weight_colour(0.5), WEIGHTS[2]);
        assert_eq!(weight_colour(1.0), WEIGHTS[4]);
        assert_eq!(weight_colour(7.0), WEIGHTS[4]);
    }
}
