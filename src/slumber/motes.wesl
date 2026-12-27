// What is in the air about a piece that wakes under the rock (`slumber.rs`): sparks up out of the cracks, steam
// out of them as the heap breathes out, all there is drawn in to its mouth as it yawns, its breath as it lets
// that go, dust that rolls out before it, and the light of its eyes and in its mouth. One mesh of quads, each
// placed here from numbers of its own and the scene's clock, turned to whoever looks.
//
// A quad's position is three numbers of its own (0 to 1); its first texture coordinates which corner this is
// (0 or 1 each way); its second what kind it is of (`KIND_...`) and a fourth number of its own.

import bevy_pbr::render::{
    forward_io::{Vertex, decompress_vertex},
    view_transformations::position_world_to_clip,
    mesh_view_bindings::view,
};

struct Slumber {
    // Where the foot of what awakens is in the world, and the clock in seconds.
    foot: vec4<f32>,
    // How far it reaches and how tall it is, how far out the columns go, and how high its seat carries it now.
    size: vec4<f32>,
    // The clock of what moves, which stops where the scene is cut short; what is left of all of it; how full of
    // breath the heap is; and how hard what awakens draws its breath (the last three 0 to 1).
    now: vec4<f32>,
    // The light in the cracks, the light as it breathes out, how far its eyes are open (each 0 to 1), and when
    // it lets its breath out.
    goes: vec4<f32>,
    // The way its mouth is from its middle (x, z).
    ahead: vec4<f32>,
    // The light in the cracks, and that of the eyes, linear.
    light: vec4<f32>,
    gaze: vec4<f32>,
    // Where its mouth is from the foot.
    mouth: vec4<f32>,
    // Where its eyes are (0 for the fourth: none).
    eyes: array<vec4<f32>, 2>,
    // Where the first corner (x, z) of the area's distances is from the foot, and how far they reach.
    lies: vec4<f32>,
    // How deep in the area any place is, how far its farthest corner is from the foot, and how high over
    // that the air is clear of what stands beside it.
    keeps: vec4<f32>,
    // Of each that stands round it: where (x, z), how thick and how tall it is.
    spots: array<vec4<f32>, 6>,
    // And how much of it is there, how far it leans in, how it is drawn out, and how far its eyes are open.
    oozes: array<vec4<f32>, 6>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> slumber: Slumber;
@group(constants::MATERIAL_BIND_GROUP) @binding(1) var noise_texture: texture_3d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(2) var noise_sampler: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(3) var inside_texture: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(4) var inside_sampler: sampler;

const TAU: f32 = 6.28318530718;

fn noise(p: vec3<f32>) -> f32 {
    return textureSampleLevel(noise_texture, noise_sampler, p, 0.0).r;
}

// How far inside the area a place is (x, z from the foot), in metres: nothing outside it.
fn inside_area(p: vec2<f32>) -> f32 {
    let at = (p - slumber.lies.xy) / slumber.lies.zw;
    return textureSampleLevel(inside_texture, inside_sampler, at, 0.0).r * slumber.keeps.x;
}

const KIND_SPARK: f32 = 0.0;
const KIND_STEAM: f32 = 1.0;
const KIND_DRAWN: f32 = 2.0;
const KIND_BREATH: f32 = 3.0;
const KIND_DUST: f32 = 4.0;
const KIND_LIGHT: f32 = 5.0;
// When the heap has breathed in, how long it takes to breathe out, when it opens, and when what is in it
// draws breath and lets it out (`slumber.rs`).
const FULL: vec2<f32> = vec2<f32>(2.86, 4.21);
const BREATH: f32 = 0.66;
const OPENS: f32 = 4.7;
const YAWNS: f32 = 7.0;
const WAKES: f32 = 8.8;

struct Mote {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
    // Where it is from the foot, and what kind it is of.
    @location(1) at: vec4<f32>,
    // Its light or its color, and how much of it is seen.
    @location(2) @interpolate(flat) lit: vec4<f32>,
    // How old it is (0 to 1), and two numbers of its own.
    @location(3) @interpolate(flat) own: vec3<f32>,
}

// Where something is that is drawn from there to its mouth, once it has gone `k` of the way (0 to 1): slowly
// at first, round and round and faster and faster.
fn drawn_in(from_there: vec3<f32>, k: f32, turns: f32, up: f32, wide: vec2<f32>) -> vec3<f32> {
    // Each to a place of its own across it, and on down: all to one, they would be a star before it.
    let across = vec3<f32>(-slumber.ahead.y, 0.0, slumber.ahead.x) * wide.x + vec3<f32>(0.0, wide.y, 0.0);
    let mouth = slumber.mouth.xyz + across * slumber.size.y * 0.085;
    let gone = k * k * (1.6 - 0.6 * k);
    var way = from_there - mouth;
    let a = turns * gone * (1.0 - 0.35 * gone);
    way = vec3<f32>(way.x * cos(a) - way.z * sin(a), way.y, way.x * sin(a) + way.z * cos(a));
    // It comes to it from before it, not through its head.
    let before = vec3<f32>(slumber.ahead.x, 0.12, slumber.ahead.y) * slumber.size.y * 0.55 * sin(3.14159 * gone) * (0.5 + 0.5 * gone);
    return mouth + way * (1.0 - gone) + before + vec3<f32>(0.0, up * sin(3.14159 * gone), 0.0);
}

@vertex
fn vertex(vertex_in: Vertex) -> Mote {
    var out: Mote;
    let vertex = decompress_vertex(vertex_in, vertex_in.instance_index);
    let own = vertex.position;
    let kind = vertex.uv_b.x;
    let who = vertex.uv_b.y;
    let corner = vertex.uv * 2.0 - 1.0;
    let t = slumber.foot.w;
    let moves = slumber.now.x;
    let left = slumber.now.y;
    let reach = slumber.size.x;
    let tall = slumber.size.y;
    let out_to = slumber.size.z;
    let light = slumber.light.rgb;
    let ahead = vec3<f32>(slumber.ahead.x, 0.0, slumber.ahead.y);
    let wakes = slumber.goes.w;

    var at = vec3<f32>(0.0);
    var goes = vec3<f32>(0.0);
    var size = 0.0;
    var seen = 0.0;
    var lit = vec3<f32>(0.0);
    var old = 0.0;
    var solid = 0.0;
    if kind < KIND_SPARK + 0.5 {
        // Up off the burning ground, winding.
        let k = fract(t * (0.15 + 0.15 * who) + own.z);
        let a = TAU * own.x + 0.9 * k + 0.4 * sin(t * 0.7 + 20.0 * own.y);
        let r = out_to * 0.80 * sqrt(own.y);
        at = vec3<f32>(cos(a) * r, tall * (0.10 + 1.0 * k * (0.35 + 0.65 * who)), sin(a) * r);
        size = 0.00026 + 0.00050 * who * who;
        seen = slumber.goes.x * smoothstep(0.0, 0.1, k) * (1.0 - smoothstep(0.45, 1.0, k)) * smoothstep(0.02, 0.2, own.y);
        lit = mix(light * 2.2, light * vec3<f32>(1.3, 0.6, 0.4), k) * (0.6 + 0.9 * who);
    } else if kind < KIND_STEAM + 0.5 {
        // Out of the cracks of the heap as it breathes out, each time others; and a little as it opens.
        let which = own.z * 3.0;
        var starts = FULL.x;
        if which > 2.0 {
            starts = OPENS + 0.10;
        } else if which > 1.0 {
            starts = FULL.y;
        }
        starts += 0.42 * who;
        let s = max(moves - starts, 0.0) + max(t - moves, 0.0) * step(starts, moves);
        let lives = 1.5 + 0.9 * own.y;
        old = clamp(s / lives, 0.0, 1.0);
        let a = TAU * own.x + 0.35 * s;
        let r = reach * (0.35 + 1.25 * own.y);
        let slowed = (1.0 - exp(-1.9 * s)) / 1.9;
        let dome = 1.0 - pow(r / (reach * 1.85), 2.0);
        at = vec3<f32>(cos(a), 0.0, sin(a)) * (r + tall * 0.42 * slowed) + vec3<f32>(0.0, tall * (0.42 * max(dome, 0.05) + 0.62 * slowed + 0.05 * s), 0.0);
        size = tall * (0.045 + 0.20 * sqrt(old)) * (0.7 + 0.6 * who);
        seen = step(0.0001, s) * smoothstep(0.0, 0.10, old) * pow(1.0 - old, 1.5) * 0.42 * left * (1.0 - 0.8 * slumber.now.w);
        // Lit from under it while it is young, and by nothing much once it is up.
        lit = mix(light * 0.42, vec3<f32>(0.030, 0.036, 0.046), smoothstep(0.0, 0.55, old));
        solid = 1.0;
    } else if kind < KIND_DRAWN + 0.5 {
        // From the cracks, the air and the edges of all of it, in to its mouth.
        let speed = 0.55 + 0.45 * who;
        let starts = YAWNS + 0.10 + 1.45 * own.z;
        let k = clamp((moves - starts) * speed / 0.78, 0.0, 1.0);
        let a = TAU * own.x;
        let r = out_to * (0.42 + 0.60 * sqrt(own.y));
        let first = vec3<f32>(cos(a) * r, tall * (0.02 + 0.95 * who * who * step(0.45, own.y)), sin(a) * r);
        let turns = 1.5 + 1.3 * own.y;
        let arcs = tall * 0.16 * (who - 0.3);
        let wide = vec2<f32>(cos(a * 5.0), sin(a * 5.0)) * sqrt(fract(who * 13.0));
        at = drawn_in(first, k, turns, arcs, wide);
        goes = at - drawn_in(first, max(k - 0.05, 0.0), turns, arcs, wide);
        size = mix(0.00050 + 0.00090 * who * own.y, 0.00042, k);
        let there = step(starts, moves) * smoothstep(0.0, 0.12, k) * (1.0 - smoothstep(0.80, 0.97, k))
            // It stops all at once: the breath is held.
            * (1.0 - smoothstep(WAKES - 0.22, WAKES - 0.04, moves));
        seen = there * left * smoothstep(1.0, 0.82, r / out_to * 0.9);
        lit = mix(light * 1.5, light * vec3<f32>(1.6, 1.5, 1.2) + vec3<f32>(0.25, 0.22, 0.16), k) * (0.65 + 1.5 * k);
        // Some of it is only dust.
        lit = mix(lit, vec3<f32>(0.20, 0.22, 0.26) * (0.4 + k), step(0.70, fract(own.x * 37.0)));
    } else if kind < KIND_BREATH + 0.5 {
        // Out of its mouth, in a cone that slows and curls up.
        let starts = wakes + 0.02 + 0.95 * own.x * own.x;
        let s = max(t - starts, 0.0);
        let lives = 1.2 + 1.0 * who;
        old = clamp(s / lives, 0.0, 1.0);
        let slowed = (1.0 - exp(-2.3 * s)) / 2.3;
        let round = TAU * own.y;
        let side = vec3<f32>(-ahead.z, 0.0, ahead.x);
        let open = 0.42 * sqrt(own.z);
        let way = normalize(ahead + (side * cos(round) + vec3<f32>(0.0, 1.0, 0.0) * (sin(round) * 0.50 - 0.42)) * open);
        at = slumber.mouth.xyz + ahead * tall * 0.05 + way * tall * (4.6 - 1.9 * own.x) * slowed + vec3<f32>(0.0, tall * 0.10 * s * s, 0.0);
        at.y = max(at.y, tall * 0.10);
        size = tall * (0.035 + 0.27 * sqrt(old)) * (0.65 + 0.6 * who);
        seen = step(0.0001, s) * smoothstep(0.0, 0.07, old) * pow(1.0 - old, 1.4) * 0.27 * left;
        lit = mix(light * 0.62 + vec3<f32>(0.10, 0.07, 0.04), vec3<f32>(0.050, 0.052, 0.058), smoothstep(0.0, 0.32, old));
        solid = 1.0;
    } else if kind < KIND_DUST + 0.5 {
        // Rolls out over the stones, from its feet to where they end: some as the heap opens, more before its
        // breath.
        let first = step(own.z, 0.36);
        let starts = mix(wakes + 0.05, OPENS + 0.12, first) + 0.22 * who;
        let s = select(max(t - starts, 0.0), max(moves - starts, 0.0) + max(t - moves, 0.0) * step(starts, moves), first > 0.5);
        let lives = 1.4 + 0.8 * own.y;
        old = clamp(s / lives, 0.0, 1.0);
        let a = TAU * own.x;
        let slowed = 1.0 - exp(-1.7 * s);
        let r = mix(reach * 0.75, out_to * mix(1.02, 0.72, first), slowed) * (0.80 + 0.25 * own.y);
        size = tall * (0.04 + 0.13 * sqrt(old)) * (0.7 + 0.7 * who);
        at = vec3<f32>(cos(a) * r, size * 0.75 + tall * (0.05 + 0.10 * old * own.y), sin(a) * r);
        seen = step(0.0001, s) * smoothstep(0.0, 0.10, old) * pow(1.0 - old, 1.3) * mix(0.46, 0.34, first) * left;
        lit = mix(light * 0.20 + vec3<f32>(0.05, 0.045, 0.04), vec3<f32>(0.042, 0.040, 0.041), smoothstep(0.0, 0.5, old));
        solid = 1.0;
    } else {
        let which = i32(who * 3.0);
        if which < 2 {
            let eye = slumber.eyes[which];
            at = eye.xyz + ahead * tall * 0.012;
            size = tall * 0.17;
            seen = eye.w * slumber.goes.z * left;
            lit = slumber.gaze.rgb * 0.62;
        } else {
            at = slumber.mouth.xyz + ahead * tall * 0.03;
            size = tall * (0.20 + 0.20 * slumber.goes.y);
            seen = max(slumber.now.w * 0.75, slumber.goes.y) * left;
            lit = light * 0.60;
        }
    }

    // Low down none is past the outline of the area.
    if kind < KIND_LIGHT - 0.5 {
        let soft = mix(reach * 0.10, size * 1.1, solid);
        seen *= max(smoothstep(0.0, soft, inside_area(at.xz)), smoothstep(slumber.keeps.z, slumber.keeps.z + reach * 0.3, at.y - size * solid));
    }
    let centre = slumber.foot.xyz + at;
    let apart = distance(view.world_position, centre);
    let to_eye = (view.world_position - centre) / apart;
    // Never smaller than can be drawn steadily; and nothing right before the eye.
    let least = apart * 0.0006;
    let drawn = max(size, least);
    seen *= smoothstep(0.05, 0.14, apart) * mix(clamp(size / least, 0.3, 1.0), 1.0, solid);
    var side = normalize(cross(vec3<f32>(0.0, 1.0, 0.0), to_eye));
    var over = cross(to_eye, side);
    var long = drawn;
    // What flies is drawn out along its way.
    let flies = goes - to_eye * dot(goes, to_eye);
    if length(flies) > drawn * 0.5 {
        over = normalize(flies);
        side = normalize(cross(over, to_eye));
        long = drawn + length(flies) * 0.75;
    }
    let placed = side * corner.x * drawn + over * corner.y * long;
    out.position = position_world_to_clip(centre + placed);
    if seen <= 0.002 {
        out.position = vec4<f32>(0.0, 0.0, -1.0, 0.0);
    }
    out.at = vec4<f32>(at + placed, kind);
    out.uv = corner;
    out.lit = vec4<f32>(lit, seen);
    out.own = vec3<f32>(old, own.x * 7.0 + who, own.z);
    return out;
}

@fragment
fn fragment(in: Mote) -> @location(0) vec4<f32> {
    let kind = in.at.w;
    let seen = in.lit.w;
    let far = length(in.uv);
    if far >= 1.0 {
        discard;
    }
    if kind < KIND_SPARK + 0.5 || (kind > KIND_STEAM + 0.5 && kind < KIND_DRAWN + 0.5) {
        let shape = 1.0 - smoothstep(0.30, 1.0, far);
        return vec4<f32>(in.lit.rgb * shape * seen, 0.0);
    }
    if kind > KIND_LIGHT - 0.5 {
        // Bright in its middle, and gone well before its edge.
        let shape = exp(-far * far * 22.0) * 0.9 + 0.24 * exp(-far * 4.5);
        return vec4<f32>(in.lit.rgb * shape * (1.0 - smoothstep(0.6, 1.0, far)) * seen, 0.0);
    }
    // A puff: rags that turn slowly, eaten away as it grows old; soft where it meets the ground.
    let whose = in.own.y;
    let a = whose * 5.0 + in.own.x * 1.1;
    let p = vec2<f32>(in.uv.x * cos(a) - in.uv.y * sin(a), in.uv.x * sin(a) + in.uv.y * cos(a));
    let rags = noise(vec3<f32>(p * 0.24 + whose, whose * 0.7 + in.own.x * 0.22)) * 0.65 + noise(vec3<f32>(p * 0.62 - whose, in.own.x * 0.30)) * 0.35;
    let body = smoothstep(0.30 + 0.22 * in.own.x, 0.72, rags + 0.40 * (1.0 - far)) * (1.0 - smoothstep(0.55, 1.0, far));
    let hides = body * seen * smoothstep(0.0, slumber.size.y * 0.07, in.at.y);
    // The side of it toward the light is the brighter.
    let lights = 0.75 + 0.55 * rags;
    return vec4<f32>(in.lit.rgb * lights * hides, hides);
}
