// A flat colour over the whole picture.

struct ShadePoint {
    @builtin(position) position: vec4f,
    @location(0) colour: vec4f,
}

@vertex
fn vertex(@location(0) colour: vec4f, @builtin(vertex_index) corner: u32) -> ShadePoint {
    // One triangle whose middle covers everything.
    let place = vec2f(f32(corner & 1u), f32(corner >> 1u)) * 4.0 - 1.0;
    var point: ShadePoint;
    point.position = vec4f(place, 0.0, 1.0);
    point.colour = colour;
    return point;
}

@fragment
fn fragment(point: ShadePoint) -> @location(0) vec4f {
    return point.colour;
}
