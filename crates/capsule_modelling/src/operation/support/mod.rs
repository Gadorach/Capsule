//! What several operations need.

mod face_ring;
mod new_face;
mod normal_keeper;
mod vertex_splitting;

pub(super) use face_ring::{RimSide, rim_sides, side_face};
pub(super) use new_face::NewFace;
pub(super) use normal_keeper::{NormalKeeper, shape};
pub(crate) use vertex_splitting::split_off;
