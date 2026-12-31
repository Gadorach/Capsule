use std::borrow::Cow;

use gltf::Glb;
use gltf::binary::Header;
use gltf::json::accessor::{Accessor, ComponentType, GenericComponentType, Type};
use gltf::json::buffer::{Buffer, Target, View};
use gltf::json::validation::Checked::Valid;
use gltf::json::validation::USize64;
use gltf::json::{Extras, Index, Root, Value, serialize};

use super::NumberUse;
use crate::interchange::ExportError;

/// Numbers start at a multiple of this position in the data.
const ALIGNMENT: usize = 4;
/// The program the files say they come from.
const GENERATOR: &str = "Capsule";
/// Version of the glTF files in one piece.
const VERSION: u32 = 2;

/// A glTF file that is being made, with its data.
#[derive(Debug, Default)]
pub(in crate::interchange) struct GltfBuilder {
    pub(super) root: Root,
    /// Position of each joint of the scene among those that its piece binds its surfaces to.
    pub(super) places: Vec<u16>,
    data: Vec<u8>,
}

impl GltfBuilder {
    /// Adds a part of the data.
    pub(super) fn view(&mut self, content: &[u8], target: Option<Target>) -> Index<View> {
        let start = self.data.len().next_multiple_of(ALIGNMENT);
        self.data.resize(start, 0);
        self.data.extend_from_slice(content);
        self.root.push(View {
            buffer: Index::new(0),
            byte_length: USize64::from(content.len()),
            byte_offset: Some(USize64::from(start)),
            byte_stride: None,
            name: None,
            target: target.map(Valid),
            extensions: None,
            extras: Extras::default(),
        })
    }

    /// Adds rows of numbers.
    pub(super) fn numbers<const COUNT: usize>(
        &mut self,
        rows: &[[f32; COUNT]],
        purpose: NumberUse,
    ) -> Index<Accessor> {
        let numbers = rows.as_flattened().iter();
        let content: Vec<u8> = numbers.flat_map(|number| number.to_le_bytes()).collect();
        let limit = |join: fn(f32, f32) -> f32| {
            let rows = rows.iter().copied();
            let limit = rows.reduce(|limit, row| std::array::from_fn(|axis| join(limit[axis], row[axis])));
            limit
                .filter(|_| purpose.has_limits())
                .map(|limit| Value::from(limit.to_vec()))
        };
        let (min, max) = (limit(f32::min), limit(f32::max));
        let view = self.view(&content, purpose.target());
        self.root.push(Accessor {
            min,
            max,
            ..accessor(view, rows.len(), ComponentType::F32, row_type(COUNT))
        })
    }

    /// Adds, for each corner of a surface, the joints that move it.
    pub(super) fn joints<const COUNT: usize>(&mut self, rows: &[[u16; COUNT]]) -> Index<Accessor> {
        let numbers = rows.as_flattened().iter();
        let content: Vec<u8> = numbers.flat_map(|number| number.to_le_bytes()).collect();
        let view = self.view(&content, Some(Target::ArrayBuffer));
        self.root
            .push(accessor(view, rows.len(), ComponentType::U16, row_type(COUNT)))
    }

    /// Adds the corners of triangles.
    pub(super) fn corners(&mut self, corners: &[u32]) -> Index<Accessor> {
        let content: Vec<u8> = corners.iter().flat_map(|corner| corner.to_le_bytes()).collect();
        let view = self.view(&content, Some(Target::ElementArrayBuffer));
        self.root
            .push(accessor(view, corners.len(), ComponentType::U32, Type::Scalar))
    }

    /// Remembers that the file uses an extension of the format.
    pub(super) fn use_extension(&mut self, name: &str) {
        let used = &mut self.root.extensions_used;
        if !used.iter().any(|known| known == name) {
            used.push(name.to_owned());
        }
    }

    /// The file, in one piece.
    pub(in crate::interchange) fn finish(self) -> Result<Vec<u8>, ExportError> {
        let Self { mut root, data, .. } = self;
        root.asset.generator = Some(GENERATOR.to_owned());
        if !data.is_empty() {
            root.push(Buffer {
                byte_length: USize64::from(data.len()),
                name: None,
                uri: None,
                extensions: None,
                extras: Extras::default(),
            });
        }
        let file = Glb {
            header: Header {
                magic: *b"glTF",
                version: VERSION,
                // The length is counted again as the file is written.
                length: 0,
            },
            json: Cow::Owned(serialize::to_vec(&root)?),
            bin: (!data.is_empty()).then_some(Cow::Owned(data)),
        };
        Ok(file.to_vec()?)
    }
}

/// A list of numbers without its limits.
fn accessor(view: Index<View>, count: usize, component: ComponentType, row: Type) -> Accessor {
    Accessor {
        buffer_view: Some(view),
        byte_offset: None,
        count: USize64(count as u64),
        component_type: Valid(GenericComponentType(component)),
        extensions: None,
        extras: Extras::default(),
        type_: Valid(row),
        min: None,
        max: None,
        name: None,
        normalized: false,
        sparse: None,
    }
}

/// What rows of some numbers are called.
const fn row_type(count: usize) -> Type {
    match count {
        1 => Type::Scalar,
        2 => Type::Vec2,
        3 => Type::Vec3,
        4 => Type::Vec4,
        _ => Type::Mat4,
    }
}

#[cfg(test)]
mod tests {
    use gltf::Gltf;

    use super::*;

    #[test]
    fn the_limits_of_the_places_are_written() {
        let mut builder = GltfBuilder::default();
        builder.view(&[1], None);
        builder.numbers(&[[1.0, 5.0], [3.0, -2.0]], NumberUse::Place);
        builder.numbers(&[[4.0]], NumberUse::Value);
        let accessors = &builder.root.accessors;
        assert_eq!(accessors[0].min, Some(Value::from(vec![1.0, -2.0])));
        assert_eq!(accessors[0].max, Some(Value::from(vec![3.0, 5.0])));
        assert_eq!(accessors[1].min, None);
        assert_eq!(builder.root.buffer_views[1].byte_offset, Some(USize64(4)));
        let file = builder.finish().expect("a file");
        assert!(Gltf::from_slice(&file).is_ok());
    }
}
