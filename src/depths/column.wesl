// The column of water something breaks up out of (`depths.rs`): a pipe of a grid about the middle, thrown up
// as it bursts, opening like a crown, torn into sheets and strings as it thins, and falling back. Black where
// it is thick, foam at its lip and along its tears.
//
// A point's first texture coordinates are how far round the pipe it is and how far up (0 to 1).

import bevy_pbr::render::{
    forward_io::{Vertex, decompress_vertex},
    view_transformations::position_world_to_clip,
    mesh_view_bindings::view,
};

const SPOTS: u32 = 14u;

struct Depths {
    // Where the middle is in the world, and the clock in seconds.
    foot: vec4<f32>,
    // How far the piece reaches and how tall it is, how high the water stands (metres), and how many
    // `spots` there are.
    size: vec4<f32>,
    // When it bursts, when the water starts to drain, how light the room is, and what is left of all of it.
    when: vec4<f32>,
    // The water's paint and the light from under it, linear.
    deep: vec4<f32>,
    glow: vec4<f32>,
    spots: array<vec4<f32>, SPOTS>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> depths: Depths;
@group(constants::MATERIAL_BIND_GROUP) @binding(1) var noise_texture: texture_3d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(2) var noise_sampler: sampler;

struct Sheet {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) world: vec3<f32>,
    @location(2) out: vec3<f32>,
}

const TAU: f32 = 6.28318530718;
const FOAM: vec3<f32> = vec3<f32>(0.44, 0.53, 0.53);
const LASTS: f32 = 1.55;

fn noise(p: vec3<f32>) -> f32 {
    return textureSampleLevel(noise_texture, noise_sampler, p, 0.0).r;
}

// The same all the way round.
fn round(u: f32, wide: f32) -> vec2<f32> {
    return vec2<f32>(cos(TAU * u), sin(TAU * u)) * wide;
}

fn place(u: f32, v: f32, s: f32) -> vec3<f32> {
    let reach = depths.size.x;
    let tall = depths.size.y;
    // Up at once, and down as anything falls; each part of its lip as high as it was thrown.
    let lip = 0.78 + 0.50 * noise(vec3<f32>(round(u, 0.20), 0.2)) + 0.16 * (noise(vec3<f32>(round(u, 0.8), 0.7)) - 0.5);
    let rises = 1.0 - pow(1.0 - clamp(s / 0.34, 0.0, 1.0), 2.6);
    let falls = max(s - 0.30, 0.0);
    let high = max(tall * 1.12 * lip * rises - 0.30 * falls * falls * (0.8 + 0.5 * lip), 0.0);
    let opens = 0.12 + 0.75 * smoothstep(0.0, 0.5, s) + 0.55 * max(s - 0.3, 0.0);
    // Narrow at its waist, and leaning out at its lip.
    let wide = reach * (0.40 + 0.34 * smoothstep(0.0, 0.35, s) + 0.26 * max(s - 0.35, 0.0) + opens * 0.60 * v * v);
    let ripples = 1.0 + 0.34 * (noise(vec3<f32>(round(u, 0.42), v * 0.55 - s * 1.3)) - 0.5) * (0.4 + 0.9 * v);
    let way = vec2<f32>(cos(TAU * u), sin(TAU * u));
    return vec3<f32>(way.x * wide * ripples, high * v + 0.3 * depths.size.z, way.y * wide * ripples);
}

@vertex
fn vertex(vertex_in: Vertex) -> Sheet {
    var out: Sheet;
    let vertex = decompress_vertex(vertex_in, vertex_in.instance_index);
    let s = depths.foot.w - depths.when.x;
    let uv = vertex.uv;
    let at = place(uv.x, uv.y, max(s, 0.0));
    let round_a_little = place(uv.x + 0.006, uv.y, max(s, 0.0)) - at;
    let up_a_little = place(uv.x, uv.y + 0.02, max(s, 0.0)) - at;
    out.uv = uv;
    out.world = depths.foot.xyz + at;
    out.out = normalize(cross(up_a_little, round_a_little) + vec3<f32>(0.0, 1e-9, 0.0));
    out.position = position_world_to_clip(out.world);
    if s <= 0.0 || s >= LASTS || depths.when.w <= 0.0 {
        out.position = vec4<f32>(0.0, 0.0, -1.0, 0.0);
    }
    return out;
}

@fragment
fn fragment(in: Sheet) -> @location(0) vec4<f32> {
    let s = depths.foot.w - depths.when.x;
    let v = in.uv.y;
    // Drawn out upward as it is thrown, and running down as it falls.
    let runs = v * 0.55 - 1.25 * s + 0.75 * s * s;
    let coarse = noise(vec3<f32>(round(in.uv.x, 0.50), runs * 1.3));
    // Bent by what they run down, so that they are no row of stripes.
    let bent = in.uv.x + 0.05 * (coarse - 0.5);
    let strings = noise(vec3<f32>(round(bent, 1.7), runs * 1.9 + 0.4));
    let drops = noise(vec3<f32>(round(bent, 4.1), runs * 5.2 + 0.1));
    let body = 0.56 * coarse + 0.28 * strings + 0.16 * drops;
    // It thins as it goes: torn first at its lip, and last of all where it stands in the water.
    let thins = smoothstep(0.10, 1.25, s) * 0.62 + 0.20 * v * smoothstep(0.05, 0.5, s) + 0.30 * smoothstep(0.72, 1.0, v + 0.2 * (strings - 0.5));
    let whole = body - thins + 0.10;
    let hides = smoothstep(0.14, 0.24, whole);
    if hides <= 0.01 {
        discard;
    }
    let eye = normalize(view.world_position - in.world);
    var n = normalize(in.out);
    n = select(n, -n, dot(n, eye) < 0.0);
    n = normalize(n + 0.75 * vec3<f32>(coarse - 0.5, 0.0, strings - 0.5));
    // Lit from above; its edges shine as any water's do.
    let above = 0.5 + 0.5 * n.y;
    let edge = pow(1.0 - clamp(dot(n, eye), 0.0, 1.0), 3.0);
    let shines = pow(clamp(dot(n, normalize(eye + vec3<f32>(0.25, 0.9, 0.2))), 0.0, 1.0), 42.0);
    var color = depths.deep.rgb * (0.45 + 1.2 * above * coarse) + FOAM * (0.07 * edge + 0.55 * shines);
    // The light it came with, low in it.
    color += depths.glow.rgb * 0.55 * exp(-3.4 * v) * (1.0 - smoothstep(0.15, 0.9, s));
    // Foam at the lip and along every tear.
    let torn = 1.0 - smoothstep(0.01, 0.13, whole - 0.14);
    let lip = smoothstep(0.80, 1.0, v + 0.45 * (strings - 0.5));
    let foam = clamp(max(torn * 0.8, lip * 0.9) * smoothstep(0.34, 0.66, 0.5 * strings + 0.5 * drops + 0.15 * lip), 0.0, 1.0);
    color = mix(color, FOAM * (0.45 + 0.45 * above), foam);
    let lasts = 1.0 - smoothstep(LASTS - 0.35, LASTS, s);
    let covers = hides * mix(0.90, 0.80, foam) * lasts * depths.when.w;
    return vec4<f32>(color * depths.when.z * covers, covers);
}
