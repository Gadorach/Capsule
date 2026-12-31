use crate::material::{ColourSource, Material};
use crate::mesh::{CORNERS_PER_TRIANGLE, FaceCulling, Mesh};

/// The triangles of a surface, whose corners turn against the clock on the side that is seen.
///
/// Those without an area are left out, as they spoil the normals around them in some programs, unless there is no other one.
pub(in crate::interchange) fn seen_triangles(
    mesh: &Mesh,
) -> impl Iterator<Item = [u32; CORNERS_PER_TRIANGLE]> {
    let triangles = mesh.indices.as_chunks::<CORNERS_PER_TRIANGLE>().0;
    let has_area = triangles.iter().any(|triangle| mesh.has_area(triangle));
    let triangles = triangles
        .iter()
        .filter(move |triangle| !has_area || mesh.has_area(triangle));
    triangles.map(|&[first, second, third]| {
        // The corners of the engine turn clockwise.
        if mesh.culling == FaceCulling::Front {
            [first, second, third]
        } else {
            [first, third, second]
        }
    })
}

/// Whether a surface shows the colours of its corners.
pub(in crate::interchange) fn has_colours(material: Option<&Material>) -> bool {
    material.is_some_and(|look| {
        [look.colour_source, look.alpha_source]
            .iter()
            .any(|source| *source != ColourSource::Material)
    })
}
