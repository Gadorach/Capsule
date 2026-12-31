// Shows a picture on one of another size, each pixel mixing the nearest ones.

@group(0) @binding(0) var picture: texture_2d<f32>;
@group(0) @binding(1) var smooth_sampler: sampler;

struct Corner {
    @builtin(position) position: vec4f,
    @location(0) place: vec2f,
}

// A triangle that covers the whole picture, from the number of its corner.
@vertex
fn cover(@builtin(vertex_index) corner: u32) -> Corner {
    let place = vec2f(f32((corner << 1u) & 2u), f32(corner & 2u));
    return Corner(vec4f(place.x * 2.0 - 1.0, 1.0 - place.y * 2.0, 0.0, 1.0), place);
}

@fragment
fn stretch(corner: Corner) -> @location(0) vec4f {
    return textureSampleLevel(picture, smooth_sampler, corner.place, 0.0);
}
