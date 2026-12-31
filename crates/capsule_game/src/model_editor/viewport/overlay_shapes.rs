use std::collections::BTreeSet;

use capsule_modelling::outline::OutlineNode;
use capsule_render::overlay::{OverlayColour, OverlayDepth, OverlayLayer, OverlayLine, OverlayPoint};
use glam::Vec3;

use super::geometry_shapes::geometry_layers;
use super::overlay_colours::{BONE, JOINT, WIRE, WIRE_OVER};
use super::{Shading, Viewport, ViewportOptions};
use crate::free_view::{SELECTED_COLOUR, floor};
use crate::model_editor::opened::OpenedModel;

const THIN: f32 = 1.0;
const SELECTED_WIDTH: f32 = 1.8;
const BONE_WIDTH: f32 = 3.0;
const SELECTED_BONE_WIDTH: f32 = 5.0;
const JOINT_SIZE: f32 = 7.0;
const SELECTED_JOINT_SIZE: f32 = 11.0;

/// What is drawn over the model: the floor, its edges, what is selected and its bones.
pub(super) fn overlay_layers(opened: &OpenedModel, viewport: &Viewport) -> Vec<OverlayLayer> {
    let options = &viewport.options;
    let mut layers = Vec::new();
    if options.shows_floor {
        layers.push(floor(&opened.camera));
    }
    layers.push(wires(opened, options));
    layers.extend(geometry_layers(opened, viewport));
    if options.shows_bones || opened.session.state().is_on_joints() {
        layers.push(bones(opened, options.shows_bones));
    }
    layers.extend(viewport.gesture.clone());
    layers.retain(|layer| !layer.is_empty());
    layers
}

/// The edges of the surfaces that are seen, those that are selected coming last.
fn wires(opened: &OpenedModel, options: &ViewportOptions) -> OverlayLayer {
    let is_wire = options.shading == Shading::Wire;
    let mut layer = OverlayLayer::new(if is_wire {
        OverlayDepth::Seen
    } else {
        OverlayDepth::Hidden
    });
    let shaped = opened.session.state().mesh().map(|(work, _)| work.part);
    let nodes = opened.session.state().nodes.iter();
    let nodes = nodes.filter(|node| {
        shaped.is_none()
            && matches!(
                node,
                OutlineNode::Part(_) | OutlineNode::Surface(_) | OutlineNode::Material { .. }
            )
    });
    let selected: BTreeSet<usize> = nodes.flat_map(|node| opened.surfaces_of(node)).collect();
    // The geometry the player works on draws its own edges.
    let is_shaped = |surface: &usize| {
        let part = opened
            .document()
            .surfaces
            .get(*surface)
            .map(|surface| surface.part);
        shaped.is_some() && part == shaped
    };
    let surfaces = (0..opened.edges().len()).filter(|surface| !is_shaped(surface));
    let seen: Vec<_> = surfaces.filter(|surface| opened.sees(*surface)).collect();
    let plain = if is_wire { WIRE } else { WIRE_OVER };
    if is_wire || options.shows_wire {
        for surface in seen.iter().filter(|surface| !selected.contains(surface)) {
            layer.lines.extend(edges(opened, *surface, plain, THIN));
        }
    }
    for surface in seen.iter().filter(|surface| selected.contains(surface)) {
        layer
            .lines
            .extend(edges(opened, *surface, SELECTED_COLOUR, SELECTED_WIDTH));
    }
    layer
}

/// The edges of a surface.
fn edges(
    opened: &OpenedModel,
    surface: usize,
    colour: OverlayColour,
    width: f32,
) -> impl Iterator<Item = OverlayLine> {
    let places = opened.places().places.get(surface).map_or(&[][..], Vec::as_slice);
    let edges = opened.edges().get(surface).map_or(&[][..], Vec::as_slice);
    edges.iter().filter_map(move |[start, end]| {
        let ends = [*places.get(*start as usize)?, *places.get(*end as usize)?];
        Some(OverlayLine::plain(ends, colour, width))
    })
}

/// The bones of the parts that are seen, or only of those that have a selected joint.
fn bones(opened: &OpenedModel, shows_all: bool) -> OverlayLayer {
    let mut layer = OverlayLayer::new(OverlayDepth::Seen);
    let nodes = &opened.session.state().nodes;
    let is_chosen = |part: usize, joint: usize| nodes.has(OutlineNode::Joint { part, joint });
    let parts = opened.document().parts.iter().zip(&opened.pose().parts);
    for (position, (part, pose)) in parts.enumerate() {
        let node = OutlineNode::Part(position);
        let is_seen = shows_all && opened.shown.shows_node(opened.document(), node) == Some(true);
        if !is_seen && nodes.joints().all(|(part, _)| part != position) {
            continue;
        }
        let place = |joint: usize| pose.joints.get(joint).map(|joint| Vec3::from(joint.translation));
        let joints = part.joints.iter().enumerate();
        for (index, joint) in joints.filter(|(_, joint)| !joint.is_removed) {
            let Some(end) = place(index) else {
                continue;
            };
            let is_selected = is_chosen(position, index);
            if let Some(start) = joint.joint.parent.and_then(place) {
                let starts_selected = joint
                    .joint
                    .parent
                    .is_some_and(|parent| is_chosen(position, parent));
                layer.lines.push(OverlayLine {
                    ends: [start, end],
                    colours: if starts_selected {
                        [SELECTED_COLOUR; 2]
                    } else {
                        BONE
                    },
                    width: if starts_selected {
                        SELECTED_BONE_WIDTH
                    } else {
                        BONE_WIDTH
                    },
                });
            }
            layer.points.push(OverlayPoint {
                place: end,
                size: if is_selected {
                    SELECTED_JOINT_SIZE
                } else {
                    JOINT_SIZE
                },
                colour: if is_selected { SELECTED_COLOUR } else { JOINT },
            });
        }
    }
    layer
}
