use super::{ExchangeCorner, ExchangeJoints, SurfaceBinding};

/// Triangles that share a material.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ExchangeSurface {
    /// Its name, if it has any.
    pub(crate) name: Option<String>,
    /// Its material, or nothing when the file gives it none.
    pub(crate) material: Option<usize>,
    /// Its corners.
    pub(crate) corners: Vec<ExchangeCorner>,
    /// Corners of the triangles, counter-clockwise seen from the front.
    pub(crate) indices: Vec<u32>,
    /// What moves it, the first one being what holds it.
    pub(crate) bindings: Vec<SurfaceBinding>,
    /// Whether the corners have a colour of their own.
    pub(crate) is_coloured: bool,
}

impl ExchangeSurface {
    /// Whether what holds it is a joint, without which it is not in the scene.
    pub(super) fn is_held(&self, joints: &ExchangeJoints) -> bool {
        let holder = self.bindings.first();
        holder.is_some_and(|holder| joints.place(holder.node).is_some())
    }
}
