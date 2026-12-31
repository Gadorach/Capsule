use super::decode::{JOINT_OBJECTS, OBJECT_MATERIAL, OBJECT_NEXT, OBJECT_POLYGONS, POLYGON_NEXT};
use crate::hsd::ArchiveWriter;

const OBJECT_SIZE: usize = 0x10;

/// Writes what shows some polygons with a material, and tells where it is.
pub(crate) fn encode_object(
    writer: &mut ArchiveWriter,
    material: Option<usize>,
    polygons: &[usize],
) -> usize {
    let first = writer.chain(polygons, POLYGON_NEXT);
    let object = writer.structure(OBJECT_SIZE);
    writer.point_to_any(object + OBJECT_MATERIAL, material);
    writer.point_to_any(object + OBJECT_POLYGONS, first);
    object
}

/// Makes a joint carry objects, in their order.
pub(crate) fn link_objects(writer: &mut ArchiveWriter, joint: usize, objects: &[usize]) {
    let first = writer.chain(objects, OBJECT_NEXT);
    writer.point_to_any(joint + JOINT_OBJECTS, first);
}
