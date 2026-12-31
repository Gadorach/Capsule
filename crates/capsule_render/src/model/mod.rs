//! Models stored in the graphics card.

mod draw_call;
mod gpu_vertex;
mod material_binder;
mod material_uniform;
mod mip_chain;
mod model_resource;
mod model_store;
mod sampler_set;
mod stored_material;
mod stored_picture;
mod texture_resource;

pub(crate) use draw_call::DrawCall;
pub(crate) use gpu_vertex::GpuVertex;
use material_binder::MaterialBinder;
pub(crate) use material_uniform::{MAXIMUM_LAYERS, MaterialUniform};
use mip_chain::smaller_versions;
pub use model_resource::ModelResource;
pub use model_store::ModelStore;
use sampler_set::SamplerSet;
pub(crate) use stored_material::StoredMaterial;
pub(crate) use stored_picture::StoredPicture;
pub(crate) use texture_resource::store_texture;
use texture_resource::store_texture_with_room;
