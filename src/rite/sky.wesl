// The heart of a rite (`rite.rs`), over the middle of the map: a ball of nothing, black whatever is behind it,
// with a rim of light, matter wheeling round it in a ring that is seen from a little above, and light drawn in
// from all sides. It falls in on itself, burning brighter the smaller it is, and the light of that goes out
// from it once and dies down. One square turned to whoever looks.

import bevy_pbr::render::{
    forward_io::{Vertex, decompress_vertex},
    mesh_functions,
    view_transformations::position_world_to_clip,
    mesh_view_bindings::view,
};

struct Rites {
    // (`ground.wesl` says what each of these is.)
    now: vec4<f32>,
    sign: vec4<f32>,
    heart: vec4<f32>,
    goes: vec4<f32>,
    map: vec4<f32>,
    paint: vec4<f32>,
    pale: vec4<f32>,
    begins: array<vec4<f32>, 24>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> rite: Rites;
@group(constants::MATERIAL_BIND_GROUP) @binding(1) var noise_texture: texture_3d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(2) var noise_sampler: sampler;

const TAU: f32 = 6.28318530718;
// How far from the middle the square reaches, in the map's metres.
const REACHES: f32 = 0.115;

fn noise(p: vec3<f32>) -> f32 {
    return textureSampleLevel(noise_texture, noise_sampler, p, 0.0).r;
}

fn gauss(x: f32) -> f32 {
    return exp(-x * x);
}

struct Sky {
    @builtin(position) position: vec4<f32>,
    @location(0) at: vec2<f32>,
}

@vertex
fn vertex(vertex_in: Vertex) -> Sky {
    var out: Sky;
    let vertex = decompress_vertex(vertex_in, vertex_in.instance_index);
    let to_world = mesh_functions::get_world_from_local(vertex.instance_index);
    let large = length(to_world[1].xyz);
    let middle = (to_world * vec4<f32>(rite.heart.xyz, 1.0)).xyz;
    let to_eye = normalize(view.world_position - middle);
    let side = normalize(cross(vec3<f32>(0.0, 1.0, 0.0), to_eye));
    let over = cross(to_eye, side);
    let corner = (vertex.uv * 2.0 - 1.0) * REACHES;
    out.at = corner;
    out.position = position_world_to_clip(middle + (side * corner.x + over * corner.y) * large);
    let seen = rite.heart.w > 1e-5 || rite.goes.y > 0.002;
    if !seen {
        out.position = vec4<f32>(0.0, 0.0, -1.0, 0.0);
    }
    return out;
}

@fragment
fn fragment(in: Sky) -> @location(0) vec4<f32> {
    let p = in.at;
    let t = rite.now.x;
    let left = rite.now.y;
    let falls = rite.goes.x;
    let large = rite.heart.w;
    let paint = rite.paint.rgb;
    let pale = rite.pale.rgb;
    let r = length(p);
    let round = atan2(p.y, p.x);
    let ends = 1.0 - smoothstep(0.70, 1.0, r / REACHES);
    let pixel = max(length(fwidth(p)), 1e-5);

    var light = vec3<f32>(0.0);
    var dark = 0.0;
    // How much of it there is, whatever its size now.
    let is_there = smoothstep(0.0, 0.004, large) * left;
    if is_there > 0.0 {
        let body = 1.0 - smoothstep(large - pixel, large + pixel, r);
        let out = max(r - large, 0.0);
        let hot = 1.0 + 1.6 * falls;
        // The rim, its light uneven and going round.
        let uneven = 0.65 + 0.7 * noise(vec3<f32>(cos(round), sin(round), t * 0.35) * 0.55);
        light += pale * gauss((r - large * 1.03) / (0.0009 + large * 0.045)) * 1.9 * uneven * hot;
        light += paint * exp(-out / (0.0035 + large * 0.42)) * 0.85 * hot * (1.0 - body);
        // Light drawn in along lines from all sides.
        let rays = noise(vec3<f32>(cos(round) * 2.4, sin(round) * 2.4, r * 7.0 + t * 0.85));
        light += paint * pow(rays, 3.0) * exp(-out / 0.026) * 1.7 * (1.0 - body) * (1.0 - 0.6 * falls);
        // What wheels round it, seen from a little above: before it below, behind it above.
        let lean = 0.30;
        let q = vec2<f32>(p.x * cos(lean) + p.y * sin(lean), (-p.x * sin(lean) + p.y * cos(lean)) * 3.9);
        let e = length(q) / max(large, 1e-4);
        let spun = atan2(q.y, q.x) + t * 3.2 / max(e, 0.6) + 2.2 * e;
        let stuff = noise(vec3<f32>(cos(spun) * 0.75, sin(spun) * 0.75, e * 0.62)) * 0.75 + noise(vec3<f32>(cos(spun) * 2.1, sin(spun) * 2.1, e * 1.7)) * 0.5;
        let band = smoothstep(1.20, 1.45, e) * (1.0 - smoothstep(1.9, 3.1, e));
        let hidden = body * step(0.0, q.y);
        let wheel = band * pow(stuff, 1.7) * 2.6 * (1.0 - hidden) * hot;
        // The side that comes toward whoever looks is brighter.
        let comes = 1.0 + 0.5 * (-q.x / max(length(q), 1e-5));
        light *= 1.0 - 0.85 * band * (1.0 - hidden) * smoothstep(0.0, 0.3, stuff) * step(q.y, 0.0) * body;
        light += mix(paint, pale, smoothstep(2.6, 1.2, e) * 0.75) * wheel * comes;
        dark = max(body, band * (1.0 - hidden) * 0.35);
        light *= is_there;
        dark *= is_there;
    }
    // The light as it breaks: once, and wide.
    let breaks = rite.goes.y;
    light += (pale * exp(-r / 0.012) * 2.2 + paint * exp(-r / 0.034) * 0.75) * breaks;
    return vec4<f32>(light * ends, dark * ends);
}
