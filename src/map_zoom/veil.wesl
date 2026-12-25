// The mist a map drawn larger goes on into, along each edge of its window that it goes on past
// (`map_zoom/veil.rs`): thick at the slab's stone and gone a little way in from there, and lying deeper
// against the stone than out over the map. A pile of thin sheets, one over another, each of which darkens
// what is seen through it: from any side they are one bank. Blended premultiplied.

import bevy_pbr::render::forward_io::VertexOutput;
import bevy_pbr::render::mesh_view_bindings::globals;

struct Veil {
    // The window's least x and z on the table, and its greatest.
    window: vec4<f32>,
    // How far the map goes on past each of those sides, least x, greatest x, least z, greatest z: 0 not at
    // all, 1 far enough for all of the mist.
    past: vec4<f32>,
    // How far in from the edge the mist reaches, in metres, how many sheets it is made of, and how fast it
    // moves (0 still).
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

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let p = in.world_position.xz;
    // How far up the pile this sheet is, 0 to 1.
    let up = in.uv.x;
    let t = globals.time * veil.shape.z;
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
