// The surface model of the original: lights are computed at the vertices, then texture layers
// change the base colour, the highlight or the final colour.

const MAXIMUM_LIGHTS = 8u;
const MAXIMUM_LAYERS = 4u;

struct Camera {
    view_projection: mat4x4f,
    view: mat4x4f,
    position: vec4f,
    fog_colour: vec4f,
    // Distance where the haze begins, and how much it thickens with each unit of distance.
    fog_range: vec4f,
    // Whether the edges of the textures that have holes are drawn again, finer than their pixels.
    redraws_edges: vec4u,
}

const LIGHT_DIRECTIONAL = 0u;

struct Light {
    colour: vec3f,
    kind: u32,
    // Place of the light, or direction towards it when it is directional.
    position: vec3f,
    has_specular: u32,
    // Direction the cone of the light points to.
    direction: vec4f,
    angle_attenuation: vec4f,
    distance_attenuation: vec4f,
}

struct Lighting {
    ambient: vec3f,
    count: u32,
    brightest: f32,
    shine: f32,
    lights: array<Light, MAXIMUM_LIGHTS>,
}

const COORDINATES_REFLECTION = 1u;
const TARGET_DIFFUSE = 0u;
const TARGET_SPECULAR = 1u;
const TARGET_FINAL = 2u;

const INPUT_TEXTURE = 1.0;
const INPUT_TEXTURE_ALPHA = 2.0;

struct Recolouring {
    // Two colours to mix, the share of the second one, and the colour the mix is added to.
    // The last number of each one tells where it comes from.
    inputs: array<vec4f, 4>,
    sign: f32,
    bias: f32,
    scale: f32,
    is_clamped: f32,
}

struct Layer {
    placement_x: vec4f,
    placement_y: vec4f,
    coordinates: u32,
    // `target` is a reserved word.
    destination: u32,
    colour: u32,
    alpha: u32,
    amount: f32,
    is_recoloured: u32,
    // Whether the texture has holes, as letters and signs have.
    has_holes: u32,
    recolouring: Recolouring,
}

const SOURCE_VERTEX = 1u;
const SOURCE_BOTH = 2u;

struct Material {
    diffuse: vec3f,
    alpha: f32,
    ambient: vec3f,
    shininess: f32,
    specular: vec3f,
    colour_source: u32,
    alpha_source: u32,
    is_lit: u32,
    has_specular: u32,
    layer_count: u32,
    comparisons: vec2u,
    references: vec2f,
    join: u32,
    layers: array<Layer, MAXIMUM_LAYERS>,
}

struct Instance {
    // Colour added to all of its colours.
    glow: vec3f,
    // Position of the first joint of its model.
    first_joint: u32,
    // Share of the fog that reaches it.
    haze: f32,
    // Whether some of its places go with the sides of the picture.
    has_sides: u32,
    // What its places on the picture are multiplied by, then what is added to them.
    scale: vec2f,
    shift: vec2f,
    // How far the places that go with the sides go towards them.
    room: vec2f,
    // The places under the first one go with the left side or with the bottom, those from the second one on with the
    // right side or with the top.
    lower: vec2f,
    upper: vec2f,
    // How far from the middle a place reaches the side.
    edge: vec2f,
    // Position of the only light that reaches it, or `EVERY_LIGHT`.
    only_light: u32,
}

const EVERY_LIGHT = 0xffffffffu;

@group(0) @binding(0) var<uniform> camera: Camera;
@group(0) @binding(1) var<uniform> lighting: Lighting;
@group(0) @binding(2) var<storage, read> joints: array<mat4x4f>;
@group(0) @binding(3) var<storage, read> instances: array<Instance>;

@group(1) @binding(0) var<uniform> material: Material;
@group(1) @binding(1) var texture_0: texture_2d<f32>;
@group(1) @binding(2) var texture_1: texture_2d<f32>;
@group(1) @binding(3) var texture_2: texture_2d<f32>;
@group(1) @binding(4) var texture_3: texture_2d<f32>;
@group(1) @binding(5) var sampler_0: sampler;
@group(1) @binding(6) var sampler_1: sampler;
@group(1) @binding(7) var sampler_2: sampler;
@group(1) @binding(8) var sampler_3: sampler;

struct VertexInput {
    @location(0) position: vec3f,
    @location(1) normal: vec3f,
    @location(2) coordinates: vec2f,
    @location(3) colour: vec4f,
    @location(4) joints: vec4u,
    @location(5) weights: vec4f,
}

struct SurfacePoint {
    @builtin(position) position: vec4f,
    // Taken inside the surface: past its edge the picture would repeat, which draws lines between
    // the parts of a panel.
    @location(0) @interpolate(perspective, centroid) coordinates: vec2f,
    @location(1) reflection: vec2f,
    @location(2) colour: vec4f,
    @location(3) light: vec3f,
    @location(4) highlight: vec3f,
    @location(5) distance: f32,
    @location(6) @interpolate(flat) glow: vec3f,
    @location(7) @interpolate(flat) haze: f32,
}

struct Shine {
    light: vec3f,
    highlight: vec3f,
}

fn shine(position: vec3f, normal: vec3f, only_light: u32) -> Shine {
    let towards_camera = normalize(camera.position.xyz - position);
    var result = Shine(material.ambient * lighting.ambient, vec3f(0.0));
    for (var index = 0u; index < lighting.count; index++) {
        if only_light != EVERY_LIGHT && only_light != index {
            continue;
        }
        let light = lighting.lights[index];
        var towards_light = light.position;
        var strength = 1.0;
        if light.kind != LIGHT_DIRECTIONAL {
            let gap = light.position - position;
            let distance = max(length(gap), 0.0001);
            towards_light = gap / distance;
            let angle = max(dot(-towards_light, light.direction.xyz), 0.0);
            let numerator = dot(light.angle_attenuation.xyz, vec3f(1.0, angle, angle * angle));
            let denominator = dot(light.distance_attenuation.xyz, vec3f(1.0, distance, distance * distance));
            strength = max(numerator, 0.0) / max(denominator, 0.0001);
        }
        result.light += light.colour * strength * max(dot(normal, towards_light), 0.0);
        if light.has_specular != 0u && dot(normal, towards_light) > 0.0 {
            let middle = normalize(towards_light + towards_camera);
            let sharpness = max(material.shininess, 1.0);
            result.highlight += light.colour * strength * pow(max(dot(normal, middle), 0.0), sharpness);
        }
    }
    let light = clamp(result.light, vec3f(0.0), vec3f(lighting.brightest));
    return Shine(light, saturate(result.highlight * lighting.shine));
}

// Where a place goes on a picture whose shape is not the one of the original.
fn fit(place: vec4f, instance: u32) -> vec2f {
    let change = instances[instance];
    let fitted = place.xy * change.scale + change.shift * place.w;
    if change.has_sides == 0u {
        return fitted;
    }
    let side = vec2f(place.w);
    var low = place.xy - change.room * place.w;
    low = select(low, min(low, -side), place.xy <= -change.edge * place.w);
    var high = place.xy + change.room * place.w;
    high = select(high, max(high, side), place.xy >= change.edge * place.w);
    let sided = select(fitted, low, place.xy < change.lower * place.w);
    return select(sided, high, place.xy >= change.upper * place.w);
}

@vertex
fn vertex(input: VertexInput, @builtin(instance_index) instance: u32) -> SurfacePoint {
    let first = instances[instance].first_joint;
    let skin = joints[first + input.joints.x] * input.weights.x
        + joints[first + input.joints.y] * input.weights.y
        + joints[first + input.joints.z] * input.weights.z
        + joints[first + input.joints.w] * input.weights.w;
    let position = skin * vec4f(input.position, 1.0);
    let turned = (skin * vec4f(input.normal, 0.0)).xyz;
    let normal = turned / max(length(turned), 0.0001);
    let seen_normal = (camera.view * vec4f(normal, 0.0)).xyz;

    var output: SurfacePoint;
    let place = camera.view_projection * position;
    output.position = vec4f(fit(place, instance), place.zw);
    output.coordinates = input.coordinates;
    output.distance = -(camera.view * position).z;
    output.reflection = vec2f(0.5 + 0.5 * seen_normal.x, 0.5 - 0.5 * seen_normal.y);
    output.colour = input.colour;
    output.glow = instances[instance].glow;
    output.haze = instances[instance].haze;
    output.light = vec3f(1.0);
    output.highlight = vec3f(0.0);
    if material.is_lit != 0u {
        output.light = shine(position.xyz, normal, instances[instance].only_light).light;
    }
    if material.has_specular != 0u {
        output.highlight = shine(position.xyz, normal, instances[instance].only_light).highlight;
    }
    return output;
}

fn placed(layer: Layer, input: SurfacePoint) -> vec2f {
    let coordinates = select(input.coordinates, input.reflection, layer.coordinates == COORDINATES_REFLECTION);
    let place = vec3f(coordinates, 1.0);
    return vec2f(dot(layer.placement_x.xyz, place), dot(layer.placement_y.xyz, place));
}

fn recolouring_input(value: vec4f, texel: vec4f) -> vec3f {
    if value.w == INPUT_TEXTURE {
        return texel.rgb;
    }
    return select(value.rgb, vec3f(texel.a), value.w == INPUT_TEXTURE_ALPHA);
}

fn recoloured(texel: vec4f, layer: Layer) -> vec4f {
    if layer.is_recoloured == 0u {
        return texel;
    }
    let change = layer.recolouring;
    let first = recolouring_input(change.inputs[0], texel);
    let second = recolouring_input(change.inputs[1], texel);
    let share = recolouring_input(change.inputs[2], texel);
    let start = recolouring_input(change.inputs[3], texel);
    let colour = (start + mix(first, second, share) * change.sign + change.bias) * change.scale;
    return vec4f(select(colour, saturate(colour), change.is_clamped != 0.0), texel.a);
}

fn combined_colour(below: vec3f, texel: vec4f, layer: Layer) -> vec3f {
    switch layer.colour {
        case 1u: { return mix(below, texel.rgb, texel.a); }
        case 2u: { return mix(below, texel.rgb, texel.rgb); }
        case 3u: { return mix(below, texel.rgb, layer.amount); }
        case 4u: { return below * texel.rgb; }
        case 5u: { return texel.rgb; }
        case 6u: { return below + texel.rgb; }
        case 7u: { return below - texel.rgb; }
        default: { return below; }
    }
}

fn combined_alpha(below: f32, texel: f32, layer: Layer) -> f32 {
    switch layer.alpha {
        case 1u: { return mix(below, texel, texel); }
        case 2u: { return mix(below, texel, layer.amount); }
        case 3u: { return below * texel; }
        case 4u: { return texel; }
        case 5u: { return below + texel; }
        case 6u: { return below - texel; }
        default: { return below; }
    }
}

fn passes(comparison: u32, alpha: f32, reference: f32) -> bool {
    switch comparison {
        case 0u: { return false; }
        case 1u: { return alpha < reference; }
        case 2u: { return alpha == reference; }
        case 3u: { return alpha <= reference; }
        case 4u: { return alpha > reference; }
        case 5u: { return alpha != reference; }
        case 6u: { return alpha >= reference; }
        default: { return true; }
    }
}

fn is_visible(alpha: f32) -> bool {
    // The original compares alphas of 8 bits.
    let rounded = round(alpha * 255.0) / 255.0;
    let first = passes(material.comparisons.x, rounded, material.references.x);
    let second = passes(material.comparisons.y, rounded, material.references.y);
    switch material.join {
        case 1u: { return first || second; }
        case 2u: { return first != second; }
        case 3u: { return first == second; }
        default: { return first && second; }
    }
}

// How far around a place the direction of an edge is looked for, in pixels of the texture.
const EDGE_AROUND = 0.75;
// How far on each side of a place the change of colour is measured, in pixels of the texture.
const EDGE_REACH = 0.5;
// How far a place goes towards its side of an edge each time, in pixels of the texture.
const EDGE_MOVE = 0.5;
// How far a place is from an edge, in halves of a pixel of the texture, for how uneven the change is around it.
const EDGE_SPREAD = 6.0;
// How different two sides are when there is hardly an edge between them, and when there surely is one.
const FAINT_EDGE = 0.03;
const CLEAR_EDGE = 0.12;

fn colour_at(image: texture_2d<f32>, image_sampler: sampler, place: vec2f, size: vec2f) -> vec4f {
    return textureSampleLevel(image, image_sampler, place / size, 0.0);
}

// The colour at a place of a texture, given in its pixels, as a smooth curve that passes near them gives it.
fn softened(image: texture_2d<f32>, image_sampler: sampler, place: vec2f, size: vec2f) -> vec4f {
    let corner = floor(place - 0.5);
    let share = place - 0.5 - corner;
    let rest = 1.0 - share;
    let first = rest * rest * rest / 6.0;
    let second = (4.0 + share * share * (3.0 * share - 6.0)) / 6.0;
    let last = share * share * share / 6.0;
    let before = first + second;
    let after = 1.0 - before;
    let low = corner - 0.5 + second / before;
    let high = corner + 1.5 + last / after;
    return before.y * (before.x * colour_at(image, image_sampler, low, size)
            + after.x * colour_at(image, image_sampler, vec2f(high.x, low.y), size))
        + after.y * (before.x * colour_at(image, image_sampler, vec2f(low.x, high.y), size)
            + after.x * colour_at(image, image_sampler, high, size));
}

// The direction in which the colours change the most around a place.
fn steepest(image: texture_2d<f32>, image_sampler: sampler, place: vec2f, size: vec2f) -> vec2f {
    let falling = colour_at(image, image_sampler, place + EDGE_AROUND, size) - colour_at(image, image_sampler, place - EDGE_AROUND, size);
    let slant = vec2f(EDGE_AROUND, -EDGE_AROUND);
    let rising = colour_at(image, image_sampler, place + slant, size) - colour_at(image, image_sampler, place - slant, size);
    let across = falling + rising;
    let along = falling - rising;
    let angle = 0.5 * atan2(dot(across, along), 0.5 * (dot(across, across) - dot(along, along)));
    return vec2f(cos(angle), sin(angle));
}

// On which side of an edge a place is along a direction: from minus one to one, and zero where there is no edge.
fn side_of_edge(image: texture_2d<f32>, image_sampler: sampler, place: vec2f, size: vec2f, direction: vec2f, step: f32) -> f32 {
    let one = softened(image, image_sampler, place - direction * EDGE_REACH, size);
    let other = softened(image, image_sampler, place + direction * EDGE_REACH, size);
    let middle = softened(image, image_sampler, place, size);
    let difference = other - one;
    let strength = dot(difference, difference);
    let unevenness = dot(middle - one, difference) / max(strength, 0.0001) - 0.5;
    return clamp(unevenness * EDGE_SPREAD / step, -1.0, 1.0) * smoothstep(FAINT_EDGE, CLEAR_EDGE, sqrt(strength));
}

// The colour of a texture. Where a pixel of the picture is finer than one of the texture and the edges are drawn again,
// it is taken further from the edge, on the side the place is on, which leaves nothing between the two sides.
// The textures without holes show what surfaces are made of, where such edges would look cut out.
fn texel(image: texture_2d<f32>, image_sampler: sampler, coordinates: vec2f, has_holes: u32) -> vec4f {
    let seen = textureSample(image, image_sampler, coordinates);
    let size = vec2f(textureDimensions(image));
    let step = max(length(dpdx(coordinates) * size), length(dpdy(coordinates) * size));
    // A texture of one pixel has no edge, which is the case of the layers a material does not use.
    if camera.redraws_edges.x == 0u || has_holes == 0u || step >= 1.0 || max(size.x, size.y) <= 1.0 {
        return seen;
    }
    let place = coordinates * size;
    let direction = steepest(image, image_sampler, place, size);
    let side = side_of_edge(image, image_sampler, place, size, direction, step);
    if side == 0.0 {
        return seen;
    }
    // The second move stops in the middle of a thin line, where the colours change the other way.
    let towards = direction * sign(side) * EDGE_MOVE;
    let further = saturate(side_of_edge(image, image_sampler, place + towards, size, direction * sign(side), step));
    return colour_at(image, image_sampler, place + towards * abs(side) * (1.0 + further), size);
}

@fragment
fn fragment(input: SurfacePoint) -> @location(0) vec4f {
    let texels = array<vec4f, MAXIMUM_LAYERS>(
        recoloured(texel(texture_0, sampler_0, placed(material.layers[0], input), material.layers[0].has_holes), material.layers[0]),
        recoloured(texel(texture_1, sampler_1, placed(material.layers[1], input), material.layers[1].has_holes), material.layers[1]),
        recoloured(texel(texture_2, sampler_2, placed(material.layers[2], input), material.layers[2].has_holes), material.layers[2]),
        recoloured(texel(texture_3, sampler_3, placed(material.layers[3], input), material.layers[3].has_holes), material.layers[3]),
    );

    var diffuse = select(material.diffuse, vec3f(1.0), material.colour_source == SOURCE_VERTEX);
    var alpha = select(material.alpha, 1.0, material.alpha_source == SOURCE_VERTEX);
    var specular = material.specular;
    let has_vertex_colour = material.colour_source == SOURCE_VERTEX || material.colour_source == SOURCE_BOTH;
    let has_vertex_alpha = material.alpha_source == SOURCE_VERTEX || material.alpha_source == SOURCE_BOTH;
    let vertex_colour = select(vec3f(1.0), input.colour.rgb, has_vertex_colour);
    let vertex_alpha = select(1.0, input.colour.a, has_vertex_alpha);
    // The colour of the vertices is part of the light on a lit surface, and of the base colour on others, where it is
    // added to the one of the material.
    if material.is_lit == 0u {
        diffuse = select(vertex_colour * diffuse, saturate(vertex_colour + diffuse), material.colour_source == SOURCE_BOTH);
        alpha *= vertex_alpha;
    }

    for (var index = 0u; index < material.layer_count; index++) {
        let layer = material.layers[index];
        if layer.destination == TARGET_DIFFUSE {
            diffuse = combined_colour(diffuse, texels[index], layer);
            alpha = combined_alpha(alpha, texels[index].a, layer);
        } else if layer.destination == TARGET_SPECULAR {
            specular = combined_colour(specular, texels[index], layer);
        }
    }
    diffuse = saturate(diffuse);
    alpha = saturate(alpha);
    if material.is_lit != 0u {
        diffuse *= vertex_colour * input.light;
        alpha *= vertex_alpha;
    }
    var colour = saturate(diffuse + saturate(specular) * input.highlight);
    for (var index = 0u; index < material.layer_count; index++) {
        let layer = material.layers[index];
        if layer.destination == TARGET_FINAL {
            colour = combined_colour(colour, texels[index], layer);
            alpha = combined_alpha(alpha, texels[index].a, layer);
        }
    }
    if !is_visible(alpha) {
        discard;
    }
    colour = saturate(colour + input.glow);
    let haze = input.haze * saturate((input.distance - camera.fog_range.x) * camera.fog_range.y);
    return vec4f(mix(colour, camera.fog_colour.rgb, haze), alpha);
}
