//! Writes scenes as binary FBX files.

mod binary;
mod fbx_builder;
mod fbx_object;
mod header;
mod materials;
mod movements;
mod nodes;
mod properties;
mod surfaces;
mod welded_surface;

use binary::binary_file;
pub(super) use fbx_builder::FbxBuilder;
use fbx_object::FbxObject;
use properties::PropertyValue;
use welded_surface::WeldedSurface;
