// Lines, points and sheets of plain colours over a scene.

struct Overlay {
    view_projection: mat4x4<f32>,
    // What the shapes are pulled towards, so that they do not sink in the surfaces they lie on: a place when its last
    // number is 1, or a direction when it is 0.
    pull: vec4<f32>,
    // Width and height of the picture in pixels, then the share of the distance the shapes are pulled by.
    size: vec4<f32>,
}

struct Shaded {
    @builtin(position) position: vec4<f32>,
    @location(0) colour: vec4<f32>,
    // Place on a disc whose edge is at 1, or its middle for the other shapes.
    @location(1) place: vec2<f32>,
}

@group(0) @binding(0) var<uniform> overlay: Overlay;

// Corners of the two triangles that make a rectangle.
const CORNERS: array<vec2<f32>, 6> = array<vec2<f32>, 6>(
    vec2<f32>(0.0, -1.0),
    vec2<f32>(1.0, -1.0),
    vec2<f32>(1.0, 1.0),
    vec2<f32>(0.0, -1.0),
    vec2<f32>(1.0, 1.0),
    vec2<f32>(0.0, 1.0),
);
// Least part of a line that stays in front of the camera.
const NEAREST: f32 = 0.0001;

fn seen(place: vec3<f32>) -> vec4<f32> {
    let towards = overlay.pull.xyz - place * overlay.pull.w;
    return overlay.view_projection * vec4<f32>(place + towards * overlay.size.z, 1.0);
}

@vertex
fn sheet(@location(0) place: vec3<f32>, @location(1) colour: vec4<f32>) -> Shaded {
    return Shaded(seen(place), colour, vec2<f32>(0.0));
}

@vertex
fn line(
    @builtin(vertex_index) index: u32,
    @location(0) start: vec3<f32>,
    @location(1) end: vec3<f32>,
    @location(2) start_colour: vec4<f32>,
    @location(3) end_colour: vec4<f32>,
    @location(4) width: f32,
) -> Shaded {
    let corner = CORNERS[index];
    var ends = array<vec4<f32>, 2>(seen(start), seen(end));
    // An end behind the camera comes back to where the line enters the view.
    let behind = vec2<bool>(ends[0].w < NEAREST, ends[1].w < NEAREST);
    if behind.x && behind.y {
        return Shaded(vec4<f32>(0.0, 0.0, -1.0, 1.0), start_colour, vec2<f32>(0.0));
    }
    let crossing = mix(ends[0], ends[1], (NEAREST - ends[0].w) / (ends[1].w - ends[0].w));
    if behind.x {
        ends[0] = crossing;
    }
    if behind.y {
        ends[1] = crossing;
    }
    let half = overlay.size.xy / 2.0;
    let from_pixel = ends[0].xy / ends[0].w * half;
    let to_pixel = ends[1].xy / ends[1].w * half;
    let along = to_pixel - from_pixel;
    let length = max(length(along), NEAREST);
    let across = vec2<f32>(-along.y, along.x) / length;
    var position = mix(ends[0], ends[1], corner.x);
    position += vec4<f32>(across * corner.y * width / 2.0 / half * position.w, 0.0, 0.0);
    return Shaded(position, mix(start_colour, end_colour, corner.x), vec2<f32>(0.0));
}

@vertex
fn point(
    @builtin(vertex_index) index: u32,
    @location(0) place: vec3<f32>,
    @location(1) size: f32,
    @location(2) colour: vec4<f32>,
) -> Shaded {
    let corner = CORNERS[index] * vec2<f32>(2.0, 1.0) - vec2<f32>(1.0, 0.0);
    var position = seen(place);
    position += vec4<f32>(corner * size / overlay.size.xy * position.w, 0.0, 0.0);
    return Shaded(position, colour, corner);
}

@fragment
fn fragment(shaded: Shaded) -> @location(0) vec4<f32> {
    let distance = length(shaded.place);
    let softness = max(fwidth(distance), NEAREST);
    let cover = 1.0 - smoothstep(1.0 - softness, 1.0, distance);
    return vec4<f32>(shaded.colour.rgb, shaded.colour.a * cover);
}
