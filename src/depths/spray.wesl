// What flies where something breaks up out of the water, or goes under it (`depths.rs`): the drops the
// column throws up and out, the mist that is blown out with them, what runs off the piece once it is out,
// and what is thrown up where each of the others goes under or lands. One mesh of quads, each placed here
// from numbers of its own and the scene's clock.
//
// A quad's position is three numbers of its own (0 to 1); its first texture coordinates which corner this is
// (0 or 1 each way); its second what kind it is of (`KIND_...`) and a fourth number of its own.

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
    // Where each of the others goes under or lands (metres), how hard, and how long since.
    spots: array<vec4<f32>, SPOTS>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> depths: Depths;
@group(constants::MATERIAL_BIND_GROUP) @binding(1) var noise_texture: texture_3d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(2) var noise_sampler: sampler;

struct Drop {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
    // How much of it is seen, its kind, a number of its own, and how old it is (0 to 1).
    @location(1) @interpolate(flat) seen: vec4<f32>,
}

const TAU: f32 = 6.28318530718;
const KIND_THROWN: f32 = 0.0;
const KIND_MIST: f32 = 1.0;
const KIND_RUNS: f32 = 2.0;
const KIND_SPLASH: f32 = 3.0;
const FOAM: vec3<f32> = vec3<f32>(0.66, 0.78, 0.78);
// How fast what is thrown comes down again: slower than it would, so that so small a thing seems large.
const FALLS: f32 = 0.9;

@vertex
fn vertex(vertex_in: Vertex) -> Drop {
    var out: Drop;
    let vertex = decompress_vertex(vertex_in, vertex_in.instance_index);
    let own = vertex.position;
    let kind = vertex.uv_b.x;
    let who = vertex.uv_b.y;
    let corner = vertex.uv * 2.0 - 1.0;
    let reach = depths.size.x;
    let tall = depths.size.y;
    let water = depths.size.z * 0.5;
    let since = depths.foot.w - depths.when.x;
    let a = TAU * own.x;
    let way = vec3<f32>(cos(a), 0.0, sin(a));

    var at = vec3<f32>(0.0);
    // How it moves, for a drop to be drawn out along it.
    var goes = vec3<f32>(0.0);
    var size = 0.0;
    var seen = 0.0;
    var age = 0.0;
    if kind < KIND_THROWN + 0.5 {
        let begins = 0.22 * own.y * own.y;
        let s = max(since - begins, 0.0);
        let up = sqrt(2.0 * FALLS * tall * (0.25 + 1.35 * own.z));
        let level = reach * (0.5 + 2.1 * who * who);
        at = way * (reach * (0.25 + 0.35 * own.y) + level * s) + vec3<f32>(0.0, water + up * s - 0.5 * FALLS * s * s, 0.0);
        goes = way * level + vec3<f32>(0.0, up - FALLS * s, 0.0);
        size = reach * (0.012 + 0.030 * who * who * own.y);
        let lands = 2.0 * up / FALLS;
        age = min(s / lands, 1.0);
        seen = step(0.0001, s) * (1.0 - smoothstep(0.92, 1.0, s / lands));
    } else if kind < KIND_MIST + 0.5 {
        let begins = 0.18 * own.y;
        let s = max(since - begins, 0.0);
        let lasts = 1.3 + 1.3 * own.z;
        age = min(s / lasts, 1.0);
        let run = 1.0 - exp(-2.4 * s);
        let rises = step(0.55, who);
        at = way * (reach * (0.35 + run * mix(1.15 + 0.6 * own.y, 0.55 * own.y, rises))) + vec3<f32>(0.0, reach * mix(0.12 + 0.22 * run, 0.25 + (0.8 + 1.2 * own.z) * run, rises), 0.0);
        size = reach * (0.22 + 0.42 * run) * (0.7 + 0.6 * own.z);
        seen = 0.30 * smoothstep(0.0, 0.10, s) * pow(1.0 - age, 1.5);
    } else if kind < KIND_RUNS + 0.5 {
        // Down off its shoulders and its wings, thinner and thinner.
        let s = since - 0.28;
        let every = 0.34 + 0.22 * own.y;
        let k = fract(s / every + own.z);
        let start = tall * (0.35 + 0.55 * fract(own.y * 7.3));
        let fell = k * every;
        let high = start - 1.6 * fell * fell * 2.0;
        at = way * reach * (0.18 + 0.75 * fract(own.z * 5.1)) + vec3<f32>(0.0, max(high, water), 0.0);
        goes = vec3<f32>(0.0, -2.0 * 3.2 * fell - 0.05, 0.0);
        size = reach * (0.007 + 0.012 * who);
        age = k;
        let thins = 1.0 - smoothstep(0.2, 2.2, s);
        seen = step(0.0, s) * step(who, thins) * step(water, high) * smoothstep(0.0, 0.1, k);
    } else {
        // Each of the places has as many of them, and says itself when it is struck.
        let which = u32(floor(own.x * 0.99999 * f32(SPOTS)));
        let spot = depths.spots[which];
        let b = TAU * fract(own.x * f32(SPOTS) + 0.37 * own.y);
        let away = vec3<f32>(cos(b), 0.0, sin(b));
        // A little before it closes over one that goes under, as that thrashes.
        let s = spot.w + 0.12 * own.y;
        let up = 0.16 + 0.17 * own.z;
        let level = 0.020 + 0.060 * who;
        let t = max(s, 0.0);
        at = vec3<f32>(spot.x, water, spot.y) + away * (0.10 * reach + level * t) + vec3<f32>(0.0, up * t - 0.5 * FALLS * t * t, 0.0);
        goes = away * level + vec3<f32>(0.0, up - FALLS * t, 0.0);
        size = reach * (0.010 + 0.018 * who * own.y) * spot.z;
        let lands = 2.0 * up / FALLS;
        age = min(t / lands, 1.0);
        seen = step(0.5, spot.z) * step(0.0001, s) * (1.0 - smoothstep(0.92, 1.0, t / lands)) * step(f32(which) + 0.5, depths.size.w);
    }
    seen *= depths.when.w;

    let centre = depths.foot.xyz + at;
    let apart = distance(view.world_position, centre);
    let to_eye = (view.world_position - centre) / apart;
    // Never smaller than can be drawn steadily; and nothing right before the eye.
    let least = apart * 0.0006;
    let drawn = max(size, least);
    seen *= clamp(size / least, 0.3, 1.0) * smoothstep(0.04, 0.12, apart);
    var side = normalize(cross(vec3<f32>(0.0, 1.0, 0.0), to_eye));
    var over = cross(to_eye, side);
    var long = 1.0;
    let speed = length(goes);
    if speed > 0.001 {
        // Drawn out along its way, as fast as it goes.
        let along = goes - to_eye * dot(goes, to_eye);
        if length(along) > 0.0005 {
            over = normalize(along);
            side = normalize(cross(over, to_eye));
            long = 1.0 + 5.0 * min(length(along), 0.6);
        }
    }
    out.position = position_world_to_clip(centre + (side * corner.x + over * corner.y * long) * drawn);
    if seen <= 0.002 {
        out.position = vec4<f32>(0.0, 0.0, -1.0, 0.0);
    }
    out.uv = corner;
    out.seen = vec4<f32>(seen, kind, own.x, age);
    return out;
}

@fragment
fn fragment(in: Drop) -> @location(0) vec4<f32> {
    let light = depths.when.z;
    let r = length(in.uv);
    if in.seen.y > KIND_MIST - 0.5 && in.seen.y < KIND_MIST + 0.5 {
        let torn = textureSampleLevel(noise_texture, noise_sampler, vec3<f32>(in.uv * 0.30 + in.seen.z * 7.0, 0.35 * in.seen.w + in.seen.z), 0.0).r;
        let body = 1.0 - smoothstep(0.25, 1.0, r + 0.7 * (torn - 0.5));
        let hides = body * smoothstep(0.20 + 0.30 * in.seen.w, 0.75, torn + 0.35 * body) * in.seen.x;
        return vec4<f32>(mix(FOAM, depths.deep.rgb * 3.0, 0.45) * light * hides, hides);
    }
    if r > 1.0 {
        discard;
    }
    // A drop: dark within, as the water is, its edge and one point of it bright.
    let edge = smoothstep(0.35, 0.95, r);
    let point = 1.0 - smoothstep(0.10, 0.30, distance(in.uv, vec2<f32>(-0.25, 0.35)));
    let color = mix(depths.deep.rgb * 2.2 + FOAM * 0.10, FOAM * 0.75, max(0.75 * edge, point));
    let hides = (1.0 - smoothstep(0.85, 1.0, r)) * in.seen.x * 0.92;
    return vec4<f32>(color * light * hides, hides);
}
