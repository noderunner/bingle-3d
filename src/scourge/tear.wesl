// A tear in the air (`scourge.rs`): a ragged gash, light along its edges, on somewhere else: clouds that rush out of a
// throat, stars, and at the end of it something that burns, brighter and brighter. The air about it has cracked as
// glass does. One quad, turned to whoever looks: it is as wide from every side.

import bevy_pbr::render::{
    forward_io::{Vertex, decompress_vertex},
    view_transformations::position_world_to_clip,
    mesh_view_bindings::view,
};

struct Scourge {
    // (`ground.wesl` says what each of these is.)
    foot: vec4<f32>,
    size: vec4<f32>,
    now: vec4<f32>,
    goes: vec4<f32>,
    wave: vec4<f32>,
    tear: vec4<f32>,
    lands: vec4<f32>,
    hue: vec4<f32>,
    pale: vec4<f32>,
    path: array<vec4<f32>, 32>,
    lies: vec4<f32>,
    keeps: vec4<f32>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> scourge: Scourge;
@group(constants::MATERIAL_BIND_GROUP) @binding(1) var noise_texture: texture_3d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(2) var noise_sampler: sampler;

// How far out the quad goes, against half how tall the tear is; and how far aside that leans (radians).
const WIDE: f32 = 2.7;
const LEANS: f32 = 0.42;
const TAU: f32 = 6.28318530718;
// How many cracks run out of it.
const CRACKS: i32 = 15;

struct Tear {
    @builtin(position) position: vec4<f32>,
    // Where on it this is, in halves of how tall it is.
    @location(0) at: vec2<f32>,
}

fn noise(p: vec3<f32>) -> f32 {
    return textureSampleLevel(noise_texture, noise_sampler, p, 0.0).r;
}

fn turned(p: vec2<f32>, a: f32) -> vec2<f32> {
    let c = cos(a);
    let s = sin(a);
    return vec2<f32>(p.x * c - p.y * s, p.x * s + p.y * c);
}

// Two numbers of a cell's own, 0 to 1.
fn chances(cell: vec2<f32>) -> vec2<f32> {
    let q = vec2<u32>(vec2<i32>(floor(cell + 0.5)));
    var n = q.x * 1664525u + q.y * 2246822519u + 1013904223u;
    n = (n ^ (n >> 15u)) * 2246822519u;
    n = (n ^ (n >> 13u)) * 3266489917u;
    n ^= n >> 16u;
    let m = (n ^ (n >> 14u)) * 2654435761u;
    return vec2<f32>(f32(n >> 8u), f32((m ^ (m >> 15u)) >> 8u)) / 16777215.0;
}

// How bright the cracks in the air are at a place this far out from the tear's edge and this way round it (in turns):
// so many of them, each of its own length, kinked, thinner and thinner, and some forked; and whether it lies between
// two that a sliver of the air has come away between.
fn cracks(out_: f32, round: f32, spread: f32, pixel: f32) -> vec2<f32> {
    var line = 0.0;
    var sliver = 0.0;
    for (var i = 0; i < CRACKS; i++) {
        let which = f32(i);
        let own = chances(vec2<f32>(which, 17.0));
        let more = chances(vec2<f32>(which, 53.0));
        let long = (0.30 + 1.25 * own.x * own.x) * spread;
        if out_ >= long {
            continue;
        }
        let k = out_ / long;
        // It turns aside at each kink, and goes straight between them.
        let leg = out_ * (3.4 + 2.0 * more.x);
        let first = chances(vec2<f32>(which, floor(leg) + 101.0)).x;
        let next = chances(vec2<f32>(which, floor(leg) + 102.0)).x;
        let kinked = (mix(first, next, fract(leg)) - 0.5) * 0.36 * smoothstep(0.0, 0.25, out_);
        let at = (which + 0.5 + 0.55 * (own.y - 0.5)) / f32(CRACKS);
        // How far aside of it this is.
        let off = (fract(round - at + 0.5) - 0.5) * TAU * (out_ + 0.30) - kinked;
        let wide = 0.017 * (1.0 - k) + 0.003 + pixel;
        line += (1.0 - smoothstep(wide * 0.3, wide, abs(off))) * (1.0 - 0.6 * k) + 0.20 * exp(-abs(off) / 0.030) * (1.0 - k);
        // A fork from halfway out.
        let since = out_ - long * (0.25 + 0.35 * more.y);
        if since > 0.0 {
            let forks = off - since * select(-0.75, 0.75, more.x > 0.5);
            line += (1.0 - smoothstep(wide * 0.2, wide * 0.75, abs(forks))) * (1.0 - k) * 0.8;
            sliver += step(0.0, forks * -sign(forks - off)) * step(abs(forks) + abs(off), since * 0.7501) * (1.0 - k);
        }
    }
    return vec2<f32>(line, sliver);
}

@vertex
fn vertex(vertex_in: Vertex) -> Tear {
    var out: Tear;
    let vertex = decompress_vertex(vertex_in, vertex_in.instance_index);
    let corner = vertex.uv * 2.0 - 1.0;
    let middle = scourge.foot.xyz + scourge.tear.xyz;
    let to_eye = normalize(view.world_position - middle);
    let aside = select(vec3<f32>(0.0, 1.0, 0.0), vec3<f32>(0.0, 0.0, -1.0), abs(to_eye.y) > 0.98);
    let side = normalize(cross(aside, to_eye));
    let over = cross(to_eye, side);
    let wide = scourge.size.x * WIDE;
    out.position = position_world_to_clip(middle + (side * corner.x + over * corner.y) * wide);
    if scourge.now.w <= 0.001 && scourge.now.z <= 0.001 {
        out.position = vec4<f32>(0.0, 0.0, -1.0, 0.0);
    }
    out.at = corner * WIDE;
    return out;
}

// What is seen through it.
fn beyond(p: vec2<f32>, t: f32, burns: f32) -> vec3<f32> {
    let hue = scourge.hue.rgb;
    let pale = scourge.pale.rgb;
    let far = mix(hue, vec3<f32>(0.10, 0.08, 0.95), 0.6);
    var light = vec3<f32>(0.004, 0.002, 0.012);
    // Clouds down a throat, each layer of them coming nearer, the farther in the smaller.
    for (var i = 0; i < 6; i++) {
        let k = fract(f32(i) / 6.0 + t * 0.30);
        let near = pow(k, 1.6);
        let q = turned(p * mix(5.5, 0.9, near), f32(i) * 1.9 + t * 0.35 + (1.0 - near) * 2.2);
        let n = noise(vec3<f32>(q * 0.30 + f32(i) * 0.37, f32(i) * 0.21 + t * 0.05));
        let cloud = smoothstep(0.50, 0.82, n);
        let thread = pow(1.0 - abs(2.0 * n - 1.0), 14.0);
        let there = smoothstep(0.0, 0.25, k) * (1.0 - smoothstep(0.70, 1.0, k));
        light += mix(far, hue, near) * (cloud * 0.20 + thread * 0.42) * there * smoothstep(0.05, 0.6, length(p) + near * 0.3);
    }
    // Stars.
    let s = p * 9.0;
    let own = chances(floor(s));
    let star = (1.0 - smoothstep(0.05, 0.16, length(fract(s) - 0.25 - 0.5 * chances(floor(s) + 9.0)))) * step(0.72, own.x);
    light += vec3<f32>(1.0, 0.95, 1.1) * star * 1.5 * (0.6 + 0.4 * sin(t * 3.0 + own.y * 40.0));
    // What burns at the end of it, boiling.
    let boils = noise(vec3<f32>(p * 0.9, t * 0.45)) - 0.5;
    let heart = length(p * vec2<f32>(1.5, 0.95)) * (1.0 + 0.55 * boils);
    let grown = mix(0.07, 0.30, burns);
    light += pale * exp(-pow(heart / grown, 2.0)) * (0.5 + 2.8 * burns);
    light += hue * exp(-heart / (grown * 0.95)) * (0.35 + 0.9 * burns);
    return light;
}

@fragment
fn fragment(in: Tear) -> @location(0) vec4<f32> {
    let hue = scourge.hue.rgb;
    let pale = scourge.pale.rgb;
    let t = scourge.foot.w;
    let left = scourge.now.y;
    let open = scourge.now.z;
    let cracked = scourge.now.w;
    let burns = scourge.goes.x;
    let far = length(in.at);
    if far >= WIDE {
        discard;
    }
    let p = turned(in.at, LEANS);
    let pixel = max(length(fwidth(p)) * 0.7, 1e-4);

    // The gash: how long it is, how wide there, and where the middle of it is.
    let tall = 0.30 + 0.70 * smoothstep(0.0, 0.55, open);
    let y = p.y / tall;
    let jags = (noise(vec3<f32>(p.y * 0.55, 0.13, 0.5)) - 0.5) * 0.44 + (noise(vec3<f32>(p.y * 1.9, 0.57, 0.2)) - 0.5) * 0.15;
    let shivers = (noise(vec3<f32>(p.y * 1.1, 0.8, t * 0.9)) - 0.5) * 0.05;
    let middle = (jags + shivers) * (0.35 + 0.65 * open);
    let tapers = pow(max(1.0 - abs(y), 0.0), 0.85) * (1.0 + 0.55 * abs(y));
    let side = select(0.31, 0.77, p.x > middle);
    let teeth = 0.62 + 0.95 * noise(vec3<f32>(p.y * 1.35, side, 0.3 + t * 0.03));
    let half = 0.40 * pow(open, 1.2) * tapers * teeth + 0.008 * tapers * smoothstep(0.0, 0.05, open);
    let across = abs(p.x - middle) - half;
    let beside = max(abs(p.y) - tall, 0.0);
    let away = select(across, length(vec2<f32>(max(abs(p.x - middle), 0.0), beside)), beside > 0.0);
    let there = smoothstep(0.0, 0.06, open) * left;

    let within = (1.0 - smoothstep(-pixel, pixel, away)) * there;
    var light = vec3<f32>(0.0);
    var hides = 0.0;
    if within > 0.0 {
        light = beyond(p - vec2<f32>(middle * 0.5, 0.0), t, burns) * within;
        hides = within;
    }

    let outside = max(away, 0.0);
    let ends = 1.0 - smoothstep(WIDE * 0.62, WIDE * 0.98, far);
    // The edge it was torn along, and tongues of what is behind it that lick out over that.
    let licks = noise(vec3<f32>(p * 0.9, t * 0.75)) * 0.6 + noise(vec3<f32>(p * 2.1 + 3.0, t * 1.3)) * 0.4;
    let hot = 0.55 + 0.75 * burns;
    light += pale * exp(-abs(away) / 0.016) * 1.9 * there * hot;
    light += hue * exp(-outside / (0.035 + 0.24 * licks * licks)) * 0.95 * there * hot * (1.0 - within);
    light += hue * exp(-outside / 0.55) * (0.07 + 0.26 * burns) * there * ends;

    // The air, cracked as glass is, all round it.
    if cracked > 0.01 {
        let beyond_end = vec2<f32>(p.x - middle, p.y - clamp(p.y, -tall, tall) * 0.72);
        let round = atan2(beyond_end.y, beyond_end.x) / TAU + 0.5;
        let glass = cracks(outside, round, cracked * 1.15, pixel);
        let has = smoothstep(0.0, 0.02, outside) * ends * left;
        // Light runs out along them.
        let runs = 0.55 + 0.75 * noise(vec3<f32>(round * 2.0, outside * 0.9 - t * 0.8, 0.1));
        light += (pale * 0.75 + hue * 0.6) * glass.x * runs * has * (0.55 + 0.75 * burns);
        light += hue * glass.y * 0.16 * has;
        hides = max(hides, glass.y * 0.25 * has);
    }
    // It drinks the light about it.
    hides = max(hides, 0.80 * exp(-outside * 2.2) * there * ends);

    return vec4<f32>(light * left, clamp(hides, 0.0, 1.0));
}
