use gltf::accessor::{DataType, Dimensions};
use gltf::animation::Property;
use gltf::buffer::View;
use gltf::json::validation::Checked;
use gltf::{Accessor, Document, Primitive, Semantic};

use crate::DecodeError;

/// What the numbers of an accessor must be for a use.
struct Shape {
    dimensions: &'static [Dimensions],
    numbers: &'static [DataType],
}

const VECTOR: Shape = Shape {
    dimensions: &[Dimensions::Vec3],
    numbers: &[DataType::F32],
};
const COORDINATES: Shape = Shape {
    dimensions: &[Dimensions::Vec2],
    numbers: &[DataType::U8, DataType::U16, DataType::F32],
};
const COLOUR: Shape = Shape {
    dimensions: &[Dimensions::Vec3, Dimensions::Vec4],
    numbers: &[DataType::U8, DataType::U16, DataType::F32],
};
const JOINTS: Shape = Shape {
    dimensions: &[Dimensions::Vec4],
    numbers: &[DataType::U8, DataType::U16],
};
const WEIGHTS: Shape = Shape {
    dimensions: &[Dimensions::Vec4],
    numbers: &[DataType::U8, DataType::U16, DataType::F32],
};
const ORDER: Shape = Shape {
    dimensions: &[Dimensions::Scalar],
    numbers: &[DataType::U8, DataType::U16, DataType::U32],
};
const MATRIX: Shape = Shape {
    dimensions: &[Dimensions::Mat4],
    numbers: &[DataType::F32],
};
const MOMENT: Shape = Shape {
    dimensions: &[Dimensions::Scalar],
    numbers: &[DataType::F32],
};
const TURN: Shape = Shape {
    dimensions: &[Dimensions::Vec4],
    numbers: SIGNED_OR_NOT,
};
const SHARE: Shape = Shape {
    dimensions: &[Dimensions::Scalar],
    numbers: SIGNED_OR_NOT,
};
const SIGNED_OR_NOT: &[DataType] = &[
    DataType::I8,
    DataType::U8,
    DataType::I16,
    DataType::U16,
    DataType::F32,
];

/// Checks a file, and what the reading of its numbers and of its pictures takes for granted.
pub(super) fn checked(document: Document) -> Result<Document, DecodeError> {
    let json = document.into_json();
    // The rules of the format are checked by looking the places of the points up.
    let primitives = json.meshes.iter().flat_map(|mesh| &mesh.primitives);
    for index in primitives.flat_map(|primitive| primitive.attributes.values()) {
        if index.value() >= json.accessors.len() {
            return Err(DecodeError::WrongNumbers {
                accessor: index.value(),
            });
        }
    }
    let document = Document::from_json(json)?;
    check_document(&document)?;
    Ok(document)
}

fn check_document(document: &Document) -> Result<(), DecodeError> {
    for image in &document.as_json().images {
        if image.buffer_view.is_some() && image.mime_type.is_none() {
            return Err(DecodeError::UnknownPictureFormat);
        }
        if image.buffer_view.is_none() && image.uri.is_none() {
            return Err(DecodeError::UnnamedNeighbour);
        }
    }
    for (index, animation) in document.as_json().animations.iter().enumerate() {
        let targets = animation.channels.iter().map(|channel| &channel.target);
        for target in targets {
            let is_known = matches!(target.path, Checked::Valid(_));
            if !is_known || target.node.value() >= document.nodes().len() {
                return Err(DecodeError::UnknownTarget { animation: index });
            }
        }
    }
    for view in document.views() {
        let end = view.offset().checked_add(view.length());
        if end.is_none_or(|end| end > view.buffer().length()) {
            return Err(DecodeError::MissingData { view: view.index() });
        }
    }
    let primitives = document.meshes().flat_map(|mesh| mesh.primitives());
    for primitive in primitives {
        check_primitive(&primitive)?;
    }
    for accessor in document.skins().filter_map(|skin| skin.inverse_bind_matrices()) {
        check_accessor(&accessor, &MATRIX)?;
    }
    for channel in document.animations().flat_map(|animation| animation.channels()) {
        let sampler = channel.sampler();
        check_accessor(&sampler.input(), &MOMENT)?;
        let shape = match channel.target().property() {
            Property::Translation | Property::Scale => VECTOR,
            Property::Rotation => TURN,
            Property::MorphTargetWeights => SHARE,
        };
        check_accessor(&sampler.output(), &shape)?;
    }
    Ok(())
}

fn check_primitive(primitive: &Primitive) -> Result<(), DecodeError> {
    for (semantic, accessor) in primitive.attributes() {
        let shape = match semantic {
            Semantic::Positions | Semantic::Normals => VECTOR,
            Semantic::TexCoords(_) => COORDINATES,
            Semantic::Colors(_) => COLOUR,
            Semantic::Joints(_) => JOINTS,
            Semantic::Weights(_) => WEIGHTS,
            // Nothing reads the others.
            _ => continue,
        };
        check_accessor(&accessor, &shape)?;
    }
    primitive
        .indices()
        .map_or(Ok(()), |accessor| check_accessor(&accessor, &ORDER))
}

fn check_accessor(accessor: &Accessor, shape: &Shape) -> Result<(), DecodeError> {
    let size = accessor.size();
    let is_inside = |view: &View, offset: usize, count: usize, size: usize| {
        let stride = view.stride().unwrap_or(size);
        let last = count.checked_sub(1).and_then(|last| last.checked_mul(stride));
        let end = last.and_then(|last| last.checked_add(offset)?.checked_add(size));
        stride >= size && end.is_some_and(|end| end <= view.length())
    };
    let is_whole = accessor
        .view()
        .is_none_or(|view| is_inside(&view, accessor.offset(), accessor.count(), size));
    let is_changed_inside = accessor.sparse().is_none_or(|sparse| {
        let (indices, values) = (sparse.indices(), sparse.values());
        is_inside(
            &indices.view(),
            indices.offset(),
            sparse.count(),
            indices.index_type().size(),
        ) && is_inside(&values.view(), values.offset(), sparse.count(), size)
    });
    if is_whole
        && is_changed_inside
        && shape.dimensions.contains(&accessor.dimensions())
        && shape.numbers.contains(&accessor.data_type())
    {
        Ok(())
    } else {
        Err(DecodeError::WrongNumbers {
            accessor: accessor.index(),
        })
    }
}
