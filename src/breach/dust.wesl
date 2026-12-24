// What flies where something bursts out of the ground (`breach.rs`): pebbles that hop on the trembling
// ground, clods thrown up out of it, and dust, which seeps out of the cracks and is then blown up and
// outward in a ring. One mesh of quads, each placed here from numbers of its own and the scene's clock,
// turned to whoever looks.
//
// A quad's position is three numbers of its own (0 to 1); its first texture coordinates which corner
// this is (0 or 1 each way); its second what kind it is of (`KIND_...`) and a fourth number of its own.

import bevy_pbr::render::{
    forward_io::{Vertex, decompress_vertex},
    view_transformations::position_world_to_clip,
    mesh_view_bindings::view,
};

struct Breach {
    // Where what bursts out comes up in the world, and the clock in seconds.
    foot: vec4<f32>,
    // How far it reaches and how tall it is, how far out the ground is torn open, and how far it is
    // broken at all (metres).
    size: vec4<f32>,
    // How hard the ground trembles, how far it has cracked, how far it is torn open and how far it has
    // closed again (0 to 1 each).
    now: vec4<f32>,
    // When it bursts out, how long the whole lasts, the light from under it now, and what is left of
    // all of it.
    when: vec4<f32>,
    // The earth's paint, the dust's, and the light from under it, linear.
    earth: vec4<f32>,
    dust: vec4<f32>,
    glow: vec4<f32>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> breach: Breach;
@group(constants::MATERIAL_BIND_GROUP) @binding(1) var noise_texture: texture_3d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(2) var noise_sampler: sampler;

struct Mote {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
    // How much of it is seen, its kind, a number of its own, and how old it is (0 to 1).
    @location(1) @interpolate(flat) seen: vec4<f32>,
    @location(2) @interpolate(flat) lit: vec3<f32>,
}

const TAU: f32 = 6.28318530718;
const KIND_PEBBLE: f32 = 0.0;
const KIND_CLOD: f32 = 1.0;
const KIND_DUST: f32 = 2.0;
// How fast what is thrown comes down again, in how far what bursts out reaches (`breach.rs`'s, in metres).
const FALLS: f32 = 0.9;

@vertex
fn vertex(vertex_in: Vertex) -> Mote {
    var out: Mote;
    let vertex = decompress_vertex(vertex_in, vertex_in.instance_index);
    let own = vertex.position;
    let kind = vertex.uv_b.x;
    let who = vertex.uv_b.y;
    let corner = vertex.uv * 2.0 - 1.0;
    let t = breach.foot.w;
    let reach = breach.size.x;
    let tall = breach.size.y;
    let torn = breach.size.z;
    let broken = breach.size.w;
    let shakes = breach.now.x;
    let since = t - breach.when.x;
    let left = breach.when.w;
    let a = TAU * own.x;
    let way = vec3<f32>(cos(a), 0.0, sin(a));

    // In metres from the foot.
    var at = vec3<f32>(0.0);
    var size = 0.0;
    var seen = 0.0;
    var age = 0.0;
    var lit = vec3<f32>(0.0);
    if kind < KIND_PEBBLE + 0.5 {
        // Each hops in its own time, the higher the harder the ground trembles, and creeps outward.
        let beat = 5.0 + 4.0 * who;
        let k = fract(t * beat + own.z);
        let r = broken * (0.08 + 0.95 * sqrt(own.y)) + 0.05 * reach * smoothstep(0.5, 3.0, t) * who;
        let hop = 4.0 * k * (1.0 - k) * reach * 0.11 * shakes * (0.3 + own.z);
        at = way * r + vec3<f32>(0.0, hop + 0.018 * reach, 0.0);
        // Blown away with the rest.
        let blown = max(since, 0.0);
        at += way * blown * reach * (1.6 + 2.0 * who) * exp(-1.2 * blown) + vec3<f32>(0.0, max(blown * 0.42 - 0.5 * FALLS * blown * blown, 0.0), 0.0) * (0.4 + who);
        size = reach * (0.013 + 0.022 * who * who);
        seen = smoothstep(0.10, 0.55, shakes + step(0.0, since)) * (1.0 - smoothstep(0.9, 1.6, since));
        lit = mix(breach.earth.rgb * 1.3, breach.dust.rgb, 0.25 + 0.6 * own.z);
    } else if kind < KIND_CLOD + 0.5 {
        // Up and out, and down again; where it lies it is lost.
        let begins = 0.10 * own.y * own.y;
        let s = max(since - begins, 0.0);
        let up = sqrt(2.0 * FALLS * tall * (0.12 + 1.15 * own.z * own.z));
        let out_to = torn * (0.25 + 0.65 * own.y) + s * reach * (0.5 + 2.6 * who);
        let high = up * s - 0.5 * FALLS * s * s;
        at = way * out_to + vec3<f32>(0.0, max(high, 0.0) + 0.01 * reach, 0.0);
        size = reach * (0.018 + 0.050 * who * who * own.y);
        let lands = 2.0 * up / FALLS;
        seen = step(0.0001, s) * (1.0 - smoothstep(lands + 0.25, lands + 0.8, s));
        lit = breach.earth.rgb * (0.55 + 1.1 * own.z);
    } else {
        // Two in five seep out of the cracks before; the others are blown out of the pit and roll away.
        if who < 0.4 {
            let every = 1.1 + 0.8 * own.y;
            let k = fract(t / every + own.z);
            let r = broken * (0.10 + 0.70 * fract(own.y * 7.3));
            at = way * r + vec3<f32>(0.0, reach * (0.04 + 0.34 * k), 0.0);
            size = reach * (0.10 + 0.26 * k);
            age = k;
            seen = 0.34 * breach.now.y * smoothstep(0.15, 0.7, shakes) * (1.0 - step(0.0, since)) * smoothstep(0.0, 0.2, k) * (1.0 - k);
        } else {
            let begins = 0.16 * own.y;
            let s = max(since - begins, 0.0);
            let lasts = 1.5 + 1.5 * own.z;
            let k = min(s / lasts, 1.0);
            // Those that rise with it, and those that roll out along the ground.
            let rises = step(0.72, who);
            let run = 1.0 - exp(-2.6 * s);
            let r = torn * mix(0.75, 0.30, rises) + run * reach * mix(0.95 + 0.75 * own.y, 0.45 * own.y, rises);
            let high = reach * mix(0.10 + 0.24 * run, 0.15 + (0.9 + 0.9 * own.z) * run, rises);
            at = way * r + vec3<f32>(0.0, high, 0.0);
            size = reach * mix(0.24, 0.20, rises) * (0.6 + 1.7 * run);
            age = k;
            seen = 0.62 * smoothstep(0.0, 0.08, s) * pow(1.0 - k, 1.4);
        }
        lit = breach.dust.rgb * (0.72 + 0.45 * own.z);
    }
    seen *= left;

    let centre = breach.foot.xyz + at;
    let apart = distance(view.world_position, centre);
    let to_eye = (view.world_position - centre) / apart;
    // Never smaller than can be drawn steadily; and nothing right before the eye.
    let least = apart * 0.0006;
    let drawn = max(size, least);
    seen *= clamp(size / least, 0.3, 1.0) * smoothstep(0.04, 0.12, apart);
    let side = normalize(cross(vec3<f32>(0.0, 1.0, 0.0), to_eye));
    let over = cross(to_eye, side);
    // Each turned its own way, and turning as it flies.
    let turn = TAU * own.z + select(0.0, 7.0 * who * max(since, 0.0), kind < KIND_CLOD + 0.5) + 0.5 * age;
    let c = cos(turn);
    let s = sin(turn);
    let flat = vec2<f32>(corner.x * c - corner.y * s, corner.x * s + corner.y * c);
    out.position = position_world_to_clip(centre + (side * flat.x + over * flat.y) * drawn);
    if seen <= 0.002 {
        out.position = vec4<f32>(0.0, 0.0, -1.0, 0.0);
    }
    out.uv = corner;
    out.seen = vec4<f32>(seen, kind, own.x, age);
    out.lit = lit;
    return out;
}

@fragment
fn fragment(in: Mote) -> @location(0) vec4<f32> {
    let kind = in.seen.y;
    if kind < KIND_CLOD + 0.5 {
        // A stone of a few flat sides, lit from above, its edge inked.
        let a = atan2(in.uv.y, in.uv.x) + 9.0 * in.seen.z;
        let edge = 0.78 + 0.13 * sin(3.0 * a) + 0.07 * sin(5.0 * a + 2.0);
        let r = length(in.uv) / edge;
        if r > 1.0 {
            discard;
        }
        let face = 0.62 + 0.38 * step(0.0, in.uv.y + 0.3 * in.uv.x);
        let inked = mix(1.0, 0.18, smoothstep(0.66, 0.80, r));
        return vec4<f32>(in.lit * face * inked, 1.0) * in.seen.x;
    }
    // Dust: a cloud with a torn edge, thinner as it ages.
    let r = length(in.uv);
    let torn = textureSampleLevel(noise_texture, noise_sampler, vec3<f32>(in.uv * 0.32 + in.seen.z * 7.0, 0.35 * in.seen.w + in.seen.z), 0.0).r;
    let body = 1.0 - smoothstep(0.30, 1.0, r + 0.75 * (torn - 0.5));
    let hides = body * smoothstep(0.20 + 0.35 * in.seen.w, 0.75, torn + 0.35 * body) * in.seen.x;
    let light = 0.80 + 0.35 * (in.uv.y * 0.5 + 0.5) + 0.25 * (torn - 0.5);
    return vec4<f32>(in.lit * light * hides, hides);
}
