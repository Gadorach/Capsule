//! The slices of a picture, each one being some macroblocks that follow each other.

mod motion_vector;
mod prediction;
mod slice_decoder;

pub(super) use slice_decoder::{SliceDecoder, SliceSource};
