use std::ops::Range;

use bytemuck::Pod;
use capsule_model::scene::Framing;
use wgpu::{Device, RenderPass};

use super::overlay_pipelines::{OverlayPipelines, ShapeKind};
use super::overlay_uniform::OverlayUniform;
use crate::memory::{DataPart, DrawingData, SentData};
use crate::overlay::{OverlayDepth, OverlayLayer};
use crate::scene::CameraView;

const FRAME_GROUP: u32 = 0;
/// Corners of the rectangle that shows a line or a point.
const RECTANGLE_CORNERS: u32 = 6;

/// Shapes of the same kind that are drawn together.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct ShapeDraw {
    kind: ShapeKind,
    depth: OverlayDepth,
    shapes: DataPart,
    count: u32,
}

/// Where the shapes of an overlay are in the data of a drawing.
#[derive(Debug)]
pub(crate) struct OverlayDraws {
    uniform: DataPart,
    draws: Vec<ShapeDraw>,
}

impl OverlayDraws {
    /// Adds the shapes to the data of the drawing, seen on a part of a picture of `size` pixels.
    pub(crate) fn gather(
        data: &mut DrawingData,
        layers: &[OverlayLayer],
        camera: &CameraView,
        framing: Framing,
        size: [f32; 2],
    ) -> Self {
        let uniform = data.add(&[OverlayUniform::new(camera, framing, size)]);
        let mut draws = Vec::new();
        for layer in layers {
            let depth = layer.depth;
            draws.extend(shape_draw(data, ShapeKind::Sheet, depth, &layer.sheets));
            draws.extend(shape_draw(data, ShapeKind::Line, depth, &layer.lines));
            draws.extend(shape_draw(data, ShapeKind::Point, depth, &layer.points));
        }
        Self { uniform, draws }
    }

    /// Draws the shapes once their data is sent.
    pub(crate) fn draw(
        &self,
        device: &Device,
        pass: &mut RenderPass,
        pipelines: &OverlayPipelines,
        sent: &SentData,
    ) {
        if self.draws.is_empty() {
            return;
        }
        pass.set_bind_group(
            FRAME_GROUP,
            &pipelines.bind(device, sent.binding(self.uniform)),
            &[],
        );
        for draw in &self.draws {
            pass.set_pipeline(pipelines.get(draw.kind, draw.depth));
            pass.set_vertex_buffer(0, sent.slice(draw.shapes));
            let (corners, instances) = draw.ranges();
            pass.draw(corners, instances);
        }
    }
}

impl ShapeDraw {
    /// The vertices and the instances that show the shapes.
    const fn ranges(&self) -> (Range<u32>, Range<u32>) {
        match self.kind {
            ShapeKind::Sheet => (0..self.count, 0..1),
            ShapeKind::Line | ShapeKind::Point => (0..RECTANGLE_CORNERS, 0..self.count),
        }
    }
}

fn shape_draw<T: Pod>(
    data: &mut DrawingData,
    kind: ShapeKind,
    depth: OverlayDepth,
    shapes: &[T],
) -> Option<ShapeDraw> {
    let count = u32::try_from(shapes.len()).ok().filter(|count| *count > 0)?;
    Some(ShapeDraw {
        kind,
        depth,
        shapes: data.add(shapes),
        count,
    })
}

#[cfg(test)]
mod tests {
    use glam::Vec3;

    use super::*;
    use crate::overlay::{OverlayColour, OverlayCorner, OverlayLine};
    use crate::scene::{Lens, LensShape};

    const CAMERA: CameraView = CameraView {
        eye: Vec3::Z,
        focus: Vec3::ZERO,
        roll: 0.0,
        lens: Lens {
            shape: LensShape::Perspective { field_of_view: 40.0 },
            near: 0.1,
            far: 10.0,
        },
    };

    #[test]
    fn only_the_shapes_there_are_get_drawn() {
        let corner = OverlayCorner {
            place: Vec3::ZERO,
            colour: OverlayColour::WHITE,
        };
        let layers = [
            OverlayLayer::new(OverlayDepth::Seen),
            OverlayLayer {
                sheets: vec![corner; 3],
                lines: vec![OverlayLine::plain([Vec3::ZERO, Vec3::X], OverlayColour::WHITE, 1.0); 2],
                ..OverlayLayer::default()
            },
        ];
        let mut data = DrawingData::default();
        let overlay = OverlayDraws::gather(&mut data, &layers, &CAMERA, Framing::default(), [4.0, 3.0]);
        let ranges: Vec<_> = overlay.draws.iter().map(ShapeDraw::ranges).collect();
        assert_eq!(ranges, [(0..3, 0..1), (0..6, 0..2)]);
        assert!(
            overlay
                .draws
                .iter()
                .all(|draw| draw.depth == OverlayDepth::Hidden)
        );
    }
}
