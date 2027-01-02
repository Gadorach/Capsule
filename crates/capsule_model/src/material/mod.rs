//! Surface descriptions: colours, texture layers and blending.

mod alpha_test;
mod blend_mode;
mod colour_input;
mod colour_source;
mod combine;
mod decode;
mod depth_test;
mod draw_turn;
mod dye;
mod dyeable;
mod encode;
mod layer_target;
mod recolouring;
mod surface;
mod texture_coordinates;
mod texture_layer;
mod texture_placement;

pub use alpha_test::{AlphaTest, Comparison, Join};
pub use blend_mode::BlendMode;
pub use colour_input::ColourInput;
pub use colour_source::ColourSource;
pub use combine::{AlphaCombine, ColourCombine};
pub(crate) use decode::{ImageSharing, MaterialDecoder, TextureSource};
pub use depth_test::DepthTest;
pub use draw_turn::DrawTurn;
pub use dye::Dye;
pub use dyeable::Dyeable;
pub(crate) use encode::{WrittenLayer, encode_material};
pub use layer_target::LayerTarget;
pub use recolouring::Recolouring;
pub use surface::Material;
pub use texture_coordinates::TextureCoordinates;
pub use texture_layer::TextureLayer;
pub use texture_placement::TexturePlacement;
