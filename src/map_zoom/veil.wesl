// The mist a map drawn larger goes on into, along each edge of its window that it goes on past
// (`map_zoom/veil.rs`): thick at the slab's stone and gone a little way in from there, and lying deeper
// against the stone than out over the map. A pile of thin sheets, one over another, each of which darkens
// what is seen through it: from any side they are one bank. Blended premultiplied.
//
// And the void where there is no map: the whole of the window past the map's own edge, the lowest sheet of it
// hiding the stone under it and those over it drawn thin, so that one looks down into it.

import bevy_pbr::render::forward_io::VertexOutput;
import bevy_pbr::render::mesh_view_bindings::globals;

struct Veil {
    // The window's least x and z on the table, and its greatest.
    window: vec4<f32>,
    // How far the map goes on past each of those sides, least x, greatest x, least z, greatest z: 0 not at
    // all, 1 far enough for all of the mist.
    past: vec4<f32>,
    // How far within each side the map ends, in metres, in the same order: 0 where it does not.
    beyond: vec4<f32>,
    // How far in from the edge the mist reaches, in metres, or the void over the map's edge; how many sheets it
    // is made of, how fast it moves (0 still), and whether it is the void.
    shape: vec4<f32>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> veil: Veil;

// How dark it is behind all of its sheets, at the stone.
const THICK: f32 = 0.985;
const DEEP: vec3<f32> = vec3<f32>(0.010, 0.011, 0.018);
const PALE: vec3<f32> = vec3<f32>(0.115, 0.120, 0.160);

fn hash(p: vec3<f32>) -> f32 {
    let q = vec3<u32>(vec3<i32>(floor(p + 0.5)));
    var n = q.x * 1664525u + q.y * 2246822519u + q.z * 3266489917u + 1013904223u;
    n = (n ^ (n >> 15u)) * 2246822519u;
    n = (n ^ (n >> 13u)) * 3266489917u;
    n ^= n >> 16u;
    return f32(n >> 8u) / 16777215.0;
}

fn noise(p: vec3<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    let e = vec2<f32>(0.0, 1.0);
    let near = mix(mix(hash(i + e.xxx), hash(i + e.yxx), u.x), mix(hash(i + e.xyx), hash(i + e.yyx), u.x), u.y);
    let far = mix(mix(hash(i + e.xxy), hash(i + e.yxy), u.x), mix(hash(i + e.xyy), hash(i + e.yyy), u.x), u.y);
    return mix(near, far, u.z);
}

// The void: how much of it a sheet is at a place, and its paint there.
const ABYSS: vec3<f32> = vec3<f32>(0.0015, 0.0018, 0.0045);
const WISPS: vec3<f32> = vec3<f32>(0.092, 0.092, 0.158);
// How far within a side the map ends for the void to lap over its edge as far as it ever does, in metres.
const LAPS_FULL: f32 = 0.05;

fn void_at(p: vec2<f32>, up: f32, t: f32) -> vec4<f32> {
    let away = vec4<f32>(p.x - veil.window.x, veil.window.z - p.x, p.y - veil.window.y, veil.window.w - p.y);
    // How far past the map's edge it is, by the side it is furthest past.
    let is_bare = step(vec4<f32>(1e-6), veil.beyond);
    let by_side = mix(vec4<f32>(-1e3), veil.beyond - away, is_bare);
    let past = max(max(by_side.x, by_side.y), max(by_side.z, by_side.w));
    let widest = max(max(veil.beyond.x, veil.beyond.y), max(veil.beyond.z, veil.beyond.w));
    let laps = veil.shape.x * smoothstep(0.0, LAPS_FULL, widest) + 1e-5;
    if past < -laps {
        return vec4<f32>(0.0);
    }
    // Long slow streams of it, each sheet's a little further on than the one under it.
    let q = p * 21.0;
    let turn = vec2<f32>(noise(vec3<f32>(q * 0.55, t * 0.035)), noise(vec3<f32>(q * 0.55 + 37.0, t * 0.035 + 9.0)));
    let streams = noise(vec3<f32>(q + turn * 2.6 + vec2<f32>(t * 0.08, -t * 0.06), up * 1.7 - t * 0.03));
    let threads = noise(vec3<f32>(q * 2.7 + turn * 3.4, up * 2.6 + t * 0.05));
    let puffs = noise(vec3<f32>(q * 6.3 + turn * 4.0, up * 4.0 - t * 0.09));
    let billows = 0.50 * streams + 0.32 * threads + 0.18 * puffs;
    // Over the map's edge it is ragged, tongue by tongue, and lies closer to it the higher up.
    let tongue = smoothstep(0.26, 0.74, 0.5 * billows + 0.5 * noise(vec3<f32>(p * 58.0 + turn * 3.0, up + t * 0.07)));
    let over = laps * (1.0 - 0.45 * up) * (0.22 + 0.78 * tongue);
    let there = smoothstep(-over, 0.0, past);
    // It is banked against the map's edge, which it hides.
    let off = past / (laps * 0.42);
    let bank = exp(-off * off);
    // Its floor is all dark; what is over that is seen into.
    let thick = mix(1.0, max(0.07 + 0.42 * smoothstep(0.38, 0.70, billows), 0.46 * bank), step(0.01, up));
    let light = smoothstep(0.36, 0.74, billows) * (0.40 + 0.60 * up);
    let one = there * thick;
    return vec4<f32>(mix(ABYSS, WISPS, light * step(0.01, up)) * one, one);
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let p = in.world_position.xz;
    // How far up the pile this sheet is, 0 to 1.
    let up = in.uv.x;
    let t = globals.time * veil.shape.z;
    if veil.shape.w > 0.5 {
        return void_at(p, up, t);
    }
    let drift = vec3<f32>(p.x * 46.0 + t * 0.11, up * 1.3 - t * 0.05, p.y * 46.0 - t * 0.08);
    let billows = 0.64 * noise(drift) + 0.36 * noise(drift * 2.7 + 11.0);
    // Its rim is ragged, and higher up it keeps closer to the stone.
    let reach = veil.shape.x * (1.0 - 0.58 * up) * (0.72 + 0.56 * billows);
    let away = vec4<f32>(p.x - veil.window.x, veil.window.z - p.x, p.y - veil.window.y, veil.window.w - p.y);
    let in_from = clamp(away / reach, vec4<f32>(0.0), vec4<f32>(1.0));
    // Nothing is seen through it for the first of the way.
    let on = clamp((in_from - 0.16) / 0.84, vec4<f32>(0.0), vec4<f32>(1.0));
    let thin = on * on * (3.0 - 2.0 * on);
    let clear = 1.0 - veil.past * (1.0 - thin);
    let there = 1.0 - clear.x * clear.y * clear.z * clear.w;
    let all = clamp(there, 0.0, 1.0) * THICK;
    let one = 1.0 - pow(1.0 - all, 1.0 / veil.shape.y);
    let paint = mix(DEEP, PALE, smoothstep(0.34, 0.80, billows) * (0.35 + 0.65 * up));
    return vec4<f32>(paint * one, one);
}
