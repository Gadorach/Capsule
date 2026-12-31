// Flat pictures, whose corners are given on the screen.

@group(0) @binding(0) var image: texture_2d<f32>;
@group(0) @binding(1) var image_sampler: sampler;

struct PictureInput {
    // Upper left corner, then lower right corner.
    @location(0) corners: vec4f,
    @location(1) part: vec4f,
    @location(2) colour: vec4f,
}

struct PicturePoint {
    @builtin(position) position: vec4f,
    @location(0) coordinates: vec2f,
    @location(1) colour: vec4f,
}

@vertex
fn vertex(input: PictureInput, @builtin(vertex_index) corner: u32) -> PicturePoint {
    let place = vec2f(f32(corner & 1u), f32(corner >> 1u));
    var point: PicturePoint;
    point.position = vec4f(mix(input.corners.xy, input.corners.zw, place), 0.0, 1.0);
    point.coordinates = mix(input.part.xy, input.part.zw, place);
    point.colour = input.colour;
    return point;
}

@fragment
fn fragment(point: PicturePoint) -> @location(0) vec4f {
    return textureSample(image, image_sampler, point.coordinates) * point.colour;
}
