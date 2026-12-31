// A network that makes a part of a picture larger, layer after layer, then the colours it gives.

// The features of a pixel follow each other by groups of four, and those a layer gives by blocks of four groups.
const GROUPS: u32 = 4u;
// Rows, and columns, of the pixels a layer reads for each one it gives.
const SIDE: u32 = 3u;
const CHANNELS: u32 = 3u;
const ALPHA_BIT: u32 = 24u;
const ALPHA_BITS: u32 = 8u;
const MOST: f32 = 255.0;

// Pixels around one that tell what varies there.
const DETAIL_REACH: u32 = 2u;
// Shares of what varies somewhere that the network may lose: under the first one it has only made edges sharper, and
// from the second one it has replaced what a surface is made of.
const SHARPENED_SHARE: f32 = 0.1;
const REPLACED_SHARE: f32 = 0.35;
// Keeps the noise of a plain colour from being taken for something that varies.
const NEGLIGIBLE_VARIANCE: f32 = 0.0001;

// Pixels a curve goes through, on each axis, to give what is between the two in the middle.
const CURVE_PIXELS: u32 = 4u;
// Shares of these pixels for the powers of the position between the two in the middle.
const CURVE: mat4x4f = mat4x4f(
    vec4f(0.0, 1.0, 0.0, 0.0),
    vec4f(-0.5, 0.0, 0.5, 0.0),
    vec4f(1.0, -2.5, 2.0, -0.5),
    vec4f(-0.5, 1.5, -1.5, 0.5),
);

// Groups of features a layer reads for each pixel, and blocks of those it gives.
override INPUT_GROUPS: u32 = 1u;
override OUTPUT_BLOCKS: u32 = 1u;
// Pixels the network gives for each one it reads, and those that are kept of them, on each axis.
override SCALE: u32 = 2u;
override ENLARGEMENT: u32 = 2u;
// Pixels around one whose colours tell what the network has taken from it.
override CORRECTION_REACH: u32 = 1u;
// Whether the picture is the alpha of the one that is already painted.
override PAINTS_ALPHA: bool = false;

struct Area {
    // Width and height of the part of the picture, with what is around it.
    size: vec2u,
    // The pixels that are worked on.
    first: vec2u,
    end: vec2u,
    // Pixels between two rows of the painted picture.
    stride: u32,
}

struct Bend {
    bias: vec4f,
    slope: vec4f,
}

@group(0) @binding(0) var<storage, read> before: array<vec4f>;
@group(0) @binding(1) var<storage, read_write> after: array<vec4f>;
@group(0) @binding(2) var<storage, read> weights: array<mat4x4f>;
@group(0) @binding(3) var<storage, read> bends: array<Bend>;

@group(0) @binding(0) var<storage, read> features: array<vec4f>;
@group(0) @binding(1) var<storage, read_write> painted: array<u32>;
@group(0) @binding(2) var<storage, read> source: array<vec4f>;
@group(0) @binding(1) var<storage, read_write> lost: array<vec4f>;
@group(0) @binding(0) var<storage, read> losses: array<vec4f>;
@group(0) @binding(1) var<storage, read_write> corrections: array<vec4f>;
@group(0) @binding(3) var<storage, read> corrected: array<vec4f>;

@group(1) @binding(0) var<uniform> area: Area;

// What a group of features adds to each group of a block.
fn shares(first: u32, value: vec4f) -> mat4x4f {
    return mat4x4f(
        weights[first] * value,
        weights[first + 1u] * value,
        weights[first + 2u] * value,
        weights[first + 3u] * value,
    );
}

fn give(start: u32, block: u32, sums: mat4x4f) {
    for (var group = 0u; group < GROUPS; group++) {
        let position = block * GROUPS + group;
        let bend = bends[position];
        let sum = sums[group] + bend.bias;
        after[start + position] = select(sum * bend.slope, sum, sum > vec4f(0.0));
    }
}

// Each block has a variable of its own, as an array would be kept out of the registers.
@compute @workgroup_size(8, 8)
fn convolve(@builtin(global_invocation_id) id: vec3u) {
    let pixel = area.first + id.xy;
    if any(pixel >= area.end) {
        return;
    }
    var block_0 = mat4x4f();
    var block_1 = mat4x4f();
    var block_2 = mat4x4f();
    var block_3 = mat4x4f();
    var weight = 0u;
    for (var row = 0u; row < SIDE; row++) {
        for (var column = 0u; column < SIDE; column++) {
            let place = pixel + vec2u(column, row) - 1u;
            let start = (place.y * area.size.x + place.x) * INPUT_GROUPS;
            for (var group = 0u; group < INPUT_GROUPS; group++) {
                let value = before[start + group];
                block_0 += shares(weight, value);
                if OUTPUT_BLOCKS > 1u {
                    block_1 += shares(weight + GROUPS, value);
                }
                if OUTPUT_BLOCKS > 2u {
                    block_2 += shares(weight + 2u * GROUPS, value);
                }
                if OUTPUT_BLOCKS > 3u {
                    block_3 += shares(weight + 3u * GROUPS, value);
                }
                weight += OUTPUT_BLOCKS * GROUPS;
            }
        }
    }
    let start = (pixel.y * area.size.x + pixel.x) * OUTPUT_BLOCKS * GROUPS;
    give(start, 0u, block_0);
    if OUTPUT_BLOCKS > 1u {
        give(start, 1u, block_1);
    }
    if OUTPUT_BLOCKS > 2u {
        give(start, 2u, block_2);
    }
    if OUTPUT_BLOCKS > 3u {
        give(start, 3u, block_3);
    }
}

// One of the pixels that are kept, which is the average of those the network gives in its place.
fn enlarged(place: u32, corner: vec2u) -> vec3f {
    let first_group = place * OUTPUT_BLOCKS * GROUPS;
    let merged = SCALE / ENLARGEMENT;
    var sum = vec3f();
    for (var within = 0u; within < merged * merged; within++) {
        let given = corner * merged + vec2u(within % merged, within / merged);
        var colour = source[place].rgb;
        for (var channel = 0u; channel < CHANNELS; channel++) {
            let feature = (channel * SCALE + given.y) * SCALE + given.x;
            colour[channel] += features[first_group + feature / GROUPS][feature % GROUPS];
        }
        sum += saturate(colour);
    }
    return sum / f32(merged * merged);
}

// What the network has taken from the colour of each pixel.
@compute @workgroup_size(8, 8)
fn compare(@builtin(global_invocation_id) id: vec3u) {
    let pixel = area.first + id.xy;
    if any(pixel >= area.end) {
        return;
    }
    let place = pixel.y * area.size.x + pixel.x;
    var sum = vec3f();
    for (var part = 0u; part < ENLARGEMENT * ENLARGEMENT; part++) {
        sum += enlarged(place, vec2u(part % ENLARGEMENT, part / ENLARGEMENT));
    }
    let mean = sum / f32(ENLARGEMENT * ENLARGEMENT);
    lost[place] = vec4f(source[place].rgb - mean, 0.0);
}

// The share of a pixel in what is around another one, the nearest ones counting the most.
fn nearness(position: vec2u, reach: u32) -> f32 {
    let shares = f32(reach) + 1.0 - abs(vec2f(position) - f32(reach));
    return shares.x * shares.y;
}

// What the network has taken around a pixel.
fn lost_around(pixel: vec2u) -> vec3f {
    let side = 2u * CORRECTION_REACH + 1u;
    var sum = vec3f();
    var total = 0.0;
    for (var index = 0u; index < side * side; index++) {
        let position = vec2u(index % side, index / side);
        let share = nearness(position, CORRECTION_REACH);
        let around = pixel + position - CORRECTION_REACH;
        sum += losses[around.y * area.size.x + around.x].rgb * share;
        total += share;
    }
    return sum / total;
}

// The share of what varies around a pixel that the network has not kept.
fn lost_share(pixel: vec2u) -> f32 {
    let side = 2u * DETAIL_REACH + 1u;
    var colour_sum = vec3f();
    var square_sum = 0.0;
    var lost_sum = 0.0;
    var total = 0.0;
    for (var index = 0u; index < side * side; index++) {
        let position = vec2u(index % side, index / side);
        let share = nearness(position, DETAIL_REACH);
        let around = pixel + position - DETAIL_REACH;
        let place = around.y * area.size.x + around.x;
        let colour = source[place].rgb;
        let loss = losses[place].rgb;
        colour_sum += colour * share;
        square_sum += dot(colour, colour) * share;
        lost_sum += dot(loss, loss) * share;
        total += share;
    }
    let mean = colour_sum / total;
    let variance = max(square_sum / total - dot(mean, mean), 0.0);
    return sqrt(lost_sum / total / (variance + NEGLIGIBLE_VARIANCE));
}

// What is given back to each pixel: its colour as a whole where the network has drawn sharper edges, and all that it
// has lost where the network has drawn something else than what the surface is made of.
@compute @workgroup_size(8, 8)
fn correct(@builtin(global_invocation_id) id: vec3u) {
    let pixel = area.first + id.xy;
    if any(pixel >= area.end) {
        return;
    }
    let place = pixel.y * area.size.x + pixel.x;
    let replaced = smoothstep(SHARPENED_SHARE, REPLACED_SHARE, lost_share(pixel));
    corrections[place] = vec4f(mix(lost_around(pixel), losses[place].rgb, replaced), 0.0);
}

fn curve_shares(position: f32) -> vec4f {
    let square = position * position;
    return CURVE * vec4f(1.0, position, square, square * position);
}

// What is given back to one of the pixels that are kept.
fn correction(pixel: vec2u, corner: vec2u) -> vec3f {
    let position = vec2f(pixel) + (vec2f(corner) + 0.5) / f32(ENLARGEMENT) - 0.5;
    let first = vec2u(floor(position)) - 1u;
    let columns = curve_shares(fract(position.x));
    let rows = curve_shares(fract(position.y));
    var sum = vec3f();
    for (var row = 0u; row < CURVE_PIXELS; row++) {
        for (var column = 0u; column < CURVE_PIXELS; column++) {
            let place = (first.y + row) * area.size.x + first.x + column;
            sum += corrected[place].rgb * columns[column] * rows[row];
        }
    }
    return sum;
}

// The larger pixels, with what is given back to them.
@compute @workgroup_size(8, 8)
fn paint(@builtin(global_invocation_id) id: vec3u) {
    let pixel = area.first + id.xy;
    if any(pixel >= area.end) {
        return;
    }
    let place = pixel.y * area.size.x + pixel.x;
    for (var part = 0u; part < ENLARGEMENT * ENLARGEMENT; part++) {
        let corner = vec2u(part % ENLARGEMENT, part / ENLARGEMENT);
        let colour = saturate(enlarged(place, corner) + correction(pixel, corner));
        let at = id.xy * ENLARGEMENT + corner;
        let position = at.y * area.stride + at.x;
        if PAINTS_ALPHA {
            let alpha = u32(round(dot(colour, vec3f(1.0 / f32(CHANNELS))) * MOST));
            painted[position] = insertBits(painted[position], alpha, ALPHA_BIT, ALPHA_BITS);
        } else {
            painted[position] = pack4x8unorm(vec4f(colour, 1.0));
        }
    }
}
