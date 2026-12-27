// What is in the air as something comes down with the moon (`moonlit.rs`): dust that hangs in its light, what trails
// after each cat as it leaps out of it and as it leaps back into the one that what awakens bears, what is kicked up
// where one lands and where the moon does, sparks as its eyes light, and the light about the moon and in every
// eye. One mesh of quads, each placed here from numbers of its own and the scene's clock, turned to whoever looks.
//
// A quad's position is three numbers of its own (0 to 1); its first texture coordinates which corner this is
// (0 or 1 each way); its second what kind it is of (`KIND_...`) and a fourth number, its own or which of its kind it is.

import bevy_pbr::render::{
    forward_io::{Vertex, decompress_vertex},
    view_transformations::position_world_to_clip,
    mesh_view_bindings::view,
};

struct Moonlit {
    // Where the foot of what awakens is in the world, and the clock in seconds.
    foot: vec4<f32>,
    // How far it reaches and how tall it is, how far off the area's farthest corner is, and how tall a cat is as it
    // sits.
    size: vec4<f32>,
    // The clock of what moves, which stops where the scene is cut short; what is left of all of it; how far the
    // ground has turned to dust; and how much light the moon gives (the last three 0 to 1).
    now: vec4<f32>,
    // Where the moon is from the foot, and how far it reaches.
    orb: vec4<f32>,
    // The way it is flattened (1 long), and how thick it is that way against how wide.
    flat_way: vec4<f32>,
    // The way the sun on it comes from (1 long), and how much of the moon is there (0 to 1).
    sun: vec4<f32>,
    // The way its eye looks (1 long), and how far that is open (0 to 1).
    eye: vec4<f32>,
    // How wide the slit in it is, the light as what awakens does, that of its eyes (each 0 to 1), and when it
    // awakens.
    goes: vec4<f32>,
    // Where the moon it bears is from the foot, and how far that reaches.
    borne: vec4<f32>,
    // Where the moon hung, and how far it reached.
    hung: vec4<f32>,
    // The moon's light, linear; and that of the eyes, and when the moon is down.
    pale: vec4<f32>,
    gaze: vec4<f32>,
    // Where its eyes are from the foot (0 for the fourth: none).
    eyes: array<vec4<f32>, 2>,
    // Where the first corner (x, z) of the area's distances is from the foot, and how far they reach.
    lies: vec4<f32>,
    // How deep in the area any place is, how far its farthest corner is from the foot, and how high over
    // that the air is clear of what stands beside it.
    keeps: vec4<f32>,
    // Of each cat: where it sits (x, z), when it springs out of the moon (nought: no cat), and when it goes.
    cats: array<vec4<f32>, 12>,
    // And where in the moon it springs from, and when it is out through its face.
    outs: array<vec4<f32>, 12>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> moonlit: Moonlit;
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
    let at = (p - moonlit.lies.xy) / moonlit.lies.zw;
    return textureSampleLevel(inside_texture, inside_sampler, at, 0.0).r * moonlit.keeps.x;
}

const KIND_GLITTER: f32 = 0.0;
const KIND_COMING: f32 = 1.0;
const KIND_GOING: f32 = 2.0;
const KIND_KICKED: f32 = 3.0;
const KIND_ROLLED: f32 = 4.0;
const KIND_SPARK: f32 = 5.0;
const KIND_SHINE: f32 = 6.0;
// How many there are to each cat of what trails after it and of what it kicks up (`moonlit.rs`).
const COMING: f32 = 50.0;
const GOING: f32 = 40.0;
const KICKED: f32 = 9.0;
// How long a cat is on its way down and up again, how far each throws it up, and when the first goes.
const LEAP: f32 = 1.0;
const HOP: f32 = 0.8;
const UP: f32 = 0.24;
const OVER: f32 = 3.0;
const LEAVES: f32 = 10.6;
// When the first of them bows, by its clip.
const BOWS: f32 = 9.2;

struct Mote {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
    // Where it is from the foot, and what kind it is of.
    @location(1) at: vec4<f32>,
    // Its light or its color, and how much of it is seen.
    @location(2) @interpolate(flat) lit: vec4<f32>,
    // How old it is (0 to 1), a number of its own, and how far out the moon ends in a light about it (0 to 1).
    @location(3) @interpolate(flat) own: vec3<f32>,
}

// Where something is that springs from one place to another, `k` of the way (`moonlit::arc`).
fn arc(from_there: vec3<f32>, to: vec3<f32>, up: f32, k: f32) -> vec3<f32> {
    let y = from_there.y + up * k - (from_there.y + up - to.y) * k * k;
    let level = mix(from_there.xz, to.xz, k);
    return vec3<f32>(level.x, y, level.y);
}

@vertex
fn vertex(vertex_in: Vertex) -> Mote {
    var out: Mote;
    let vertex = decompress_vertex(vertex_in, vertex_in.instance_index);
    let own = vertex.position;
    let kind = vertex.uv_b.x;
    let who = vertex.uv_b.y;
    let corner = vertex.uv * 2.0 - 1.0;
    let t = moonlit.foot.w;
    let moves = moonlit.now.x;
    let left = moonlit.now.y;
    let shines = moonlit.now.w;
    let reach = moonlit.size.x;
    let tall = moonlit.size.y;
    let farthest = max(moonlit.size.z, reach);
    let cat = moonlit.size.w;
    let pale = moonlit.pale.rgb;
    let gaze = moonlit.gaze.rgb;
    let any_way = vec3<f32>(own.x, own.y, own.z) * 2.0 - 1.0;

    var at = vec3<f32>(0.0);
    var size = 0.0;
    var seen = 0.0;
    var lit = vec3<f32>(0.0);
    var old = 0.0;
    var solid = 0.0;
    var ends = 0.0;
    var kept = 1.0;
    if kind < KIND_GLITTER + 0.5 {
        // Hangs in the light, and drifts up; what there is of it over the ground is most under the moon.
        let k = fract(t * (0.020 + 0.030 * who) + own.z);
        let a = TAU * own.x + 0.25 * sin(t * 0.31 + 17.0 * own.y);
        let r = farthest * 0.92 * mix(own.y, sqrt(own.y), 0.4);
        at = vec3<f32>(cos(a) * r, moonlit.hung.y * 1.15 * k, sin(a) * r);
        size = tall * (0.0022 + 0.0052 * who * who);
        let twinkles = 0.55 + 0.45 * sin(t * (0.8 + 1.7 * who) + 40.0 * own.x);
        seen = shines * smoothstep(0.0, 0.1, k) * (1.0 - smoothstep(0.7, 1.0, k)) * twinkles;
        lit = pale * (0.55 + 1.1 * who * who);
    } else if kind < KIND_COMING + 0.5 {
        // Left behind along a cat's way out of the moon, and sinks from there.
        let n = who * COMING * 12.0 - 0.5;
        let which = i32(floor(n / COMING + 0.001));
        let k = (n - f32(which) * COMING + own.x) / COMING;
        let one = moonlit.cats[which];
        let outs = moonlit.outs[which];
        let shed = max(one.z + k * LEAP, outs.w + 0.02);
        let s = moves - shed;
        let lives = 0.7 + 0.8 * own.y;
        old = clamp(s / lives, 0.0, 1.0);
        let way = arc(outs.xyz, vec3<f32>(one.x, 0.0, one.y), tall * UP, (shed - one.z) / LEAP);
        at = way + any_way.yzx * cat * (0.16 + 0.20 * old) + vec3<f32>(0.0, cat * (0.55 - 0.5 * old * old), 0.0);
        size = tall * (0.0042 + 0.0125 * own.z * own.z) * (1.0 - 0.6 * old);
        seen = step(0.5, one.z) * step(0.0, s) * smoothstep(0.0, 0.05, s) * pow(1.0 - old, 1.6) * left * (1.0 - smoothstep(0.93, 1.0, k));
        lit = pale * (1.3 + 2.0 * own.z);
    } else if kind < KIND_GOING + 0.5 {
        // And along its way back, drawn on after it.
        let n = who * GOING * 12.0 - 0.5;
        let which = i32(floor(n / GOING + 0.001));
        let k = (n - f32(which) * GOING + own.x) / GOING;
        let one = moonlit.cats[which];
        let shed = one.w + k * HOP;
        let s = moves - shed;
        let lives = 0.35 + 0.55 * own.y;
        old = clamp(s / lives, 0.0, 1.0);
        let goes = clamp(k + 0.35 * old * old, 0.0, 1.0);
        let way = arc(vec3<f32>(one.x, 0.0, one.y), moonlit.borne.xyz, tall * OVER, goes);
        let wide = cat * mix(0.24, 0.05, goes);
        at = way + any_way.zxy * wide + vec3<f32>(0.0, cat * 0.4 * (1.0 - goes), 0.0);
        size = tall * (0.0042 + 0.0110 * own.z * own.z) * (1.0 - 0.5 * old);
        seen = step(0.5, one.z) * step(0.0, s) * smoothstep(0.0, 0.04, s) * pow(1.0 - old, 1.4) * left;
        lit = mix(gaze, pale, smoothstep(0.1, 0.9, goes)) * (1.2 + 1.9 * own.z);
    } else if kind < KIND_KICKED + 0.5 {
        let n = who * KICKED * 12.0 - 0.5;
        let which = i32(floor(n / KICKED + 0.001));
        let one = moonlit.cats[which];
        // As it lands, and as it springs.
        let again = step(one.w, t);
        let s = select(t - one.z - LEAP, t - one.w, again > 0.5) - 0.02;
        old = clamp(s / (0.7 + 0.5 * own.y), 0.0, 1.0);
        let a = TAU * (n - f32(which) * KICKED + own.x * 0.8) / KICKED;
        let slowed = 1.0 - exp(-3.2 * max(s, 0.0));
        let r = cat * (0.18 + (0.55 + 0.5 * own.z) * slowed);
        size = cat * (0.10 + 0.26 * sqrt(old)) * (0.7 + 0.6 * own.y);
        at = vec3<f32>(one.x + cos(a) * r, size * 0.6 + cat * 0.18 * slowed * own.y, one.y + sin(a) * r);
        // One that had not landed when all of it was cut short does not.
        let did = step(select(one.z + LEAP, one.w, again > 0.5), moves);
        seen = step(0.5, one.z) * did * step(0.0, s) * smoothstep(0.0, 0.10, old) * pow(1.0 - old, 1.6) * 0.40 * left;
        lit = pale * 0.24 * shines;
        solid = 1.0;
    } else if kind < KIND_ROLLED + 0.5 {
        // Rolls out from under the moon as it comes down; some of it a little before.
        let starts = moonlit.gaze.w - 0.22 + 0.34 * who;
        let s = max(t - starts, 0.0);
        old = clamp(s / (1.5 + 0.9 * own.y), 0.0, 1.0);
        let a = TAU * own.x;
        let slowed = 1.0 - exp(-1.5 * s);
        let r = tall * (0.32 + (0.65 + 0.75 * own.z) * slowed);
        size = tall * (0.045 + 0.14 * sqrt(old)) * (0.7 + 0.7 * who);
        at = vec3<f32>(cos(a) * r, size * 0.65 + tall * 0.12 * old * own.y, sin(a) * r);
        seen = step(0.0001, s) * smoothstep(0.0, 0.12, old) * pow(1.0 - old, 1.5) * 0.42 * left;
        lit = pale * 0.20 * max(shines, 0.2);
        solid = 1.0;
    } else if kind < KIND_SPARK + 0.5 {
        // Up round what awakens, wheeling, as its eyes light.
        let s = max(t - moonlit.goes.w - 0.25 * who, 0.0);
        old = clamp(s / (1.3 + 1.1 * own.z), 0.0, 1.0);
        let a = TAU * own.x + 2.4 * (1.0 - exp(-0.9 * s));
        let slowed = 1.0 - exp(-1.5 * s);
        let r = reach * (0.75 + (0.5 + 1.5 * own.y) * slowed);
        at = vec3<f32>(cos(a) * r, tall * (0.03 + (0.25 + 1.05 * own.z) * slowed), sin(a) * r);
        size = tall * (0.0045 + 0.0105 * who * who);
        seen = step(0.0001, s) * smoothstep(0.0, 0.08, old) * pow(1.0 - old, 1.5) * left;
        lit = mix(gaze, vec3<f32>(1.0, 0.78, 0.30), step(0.6, own.y)) * (1.2 + 1.6 * who);
    } else {
        let which = i32(who * 16.0);
        if which < 12 {
            // The eyes of a cat, seen by whoever it looks toward.
            let one = moonlit.cats[which];
            let inward = -normalize(one.xy + vec2<f32>(1e-6, 0.0));
            // Down with its head as it bows.
            let bows = smoothstep(BOWS, BOWS + 0.45, moves - (one.w - LEAVES));
            let ahead = cat * mix(0.24, 0.58, bows);
            at = vec3<f32>(one.x + inward.x * ahead, cat * mix(0.72, 0.24, bows), one.y + inward.y * ahead);
            size = cat * 0.36;
            seen = step(0.5, one.z) * moonlit.goes.y * (1.0 - 0.6 * bows);
            lit = gaze * 0.42;
        } else if which == 12 {
            // About the moon: behind it, so that it is seen round it alone.
            at = moonlit.orb.xyz;
            let small = 1.0 - smoothstep(0.24, 0.8, moonlit.orb.w / moonlit.hung.w);
            size = moonlit.orb.w * mix(2.6, 6.5, small);
            ends = moonlit.orb.w / size;
            seen = shines;
            lit = pale * mix(0.26, 0.50 + 0.45 * moonlit.goes.y, small);
            old = small;
            kept = 0.0;
        } else if which < 15 {
            let eye = moonlit.eyes[which - 13];
            at = eye.xyz + moonlit.flat_way.xyz * tall * 0.010;
            size = tall * 0.052;
            seen = eye.w * (0.35 * moonlit.goes.z + 0.65 * moonlit.goes.y);
            lit = mix(gaze, pale, 0.18) * 0.85;
            kept = 0.0;
        } else {
            // The moon it bears, as it takes them in.
            at = moonlit.borne.xyz;
            size = moonlit.borne.w * 5.0;
            seen = smoothstep(LEAVES + 0.45, LEAVES + 0.95, moves) * (1.0 - smoothstep(LEAVES + 1.25, LEAVES + 2.0, moves)) * left;
            lit = mix(pale, gaze, 0.25) * 0.55;
            kept = 0.0;
        }
    }

    // Low down none is past the outline of the area.
    if kept > 0.5 {
        let soft = mix(reach * 0.10, size * 1.1, solid);
        seen *= max(smoothstep(0.0, soft, inside_area(at.xz)), smoothstep(moonlit.keeps.z, moonlit.keeps.z + reach * 0.3, at.y - size * solid));
    }
    let centre = moonlit.foot.xyz + at;
    let apart = distance(view.world_position, centre);
    let to_eye = (view.world_position - centre) / apart;
    // Never smaller than can be drawn steadily; and nothing right before the eye.
    let least = apart * 0.0006;
    let drawn = max(size, least);
    seen *= smoothstep(0.05, 0.14, apart) * mix(clamp(size / least, 0.3, 1.0), 1.0, solid);
    let side = normalize(cross(vec3<f32>(0.0, 1.0, 0.0), to_eye));
    let over = cross(to_eye, side);
    let placed = (side * corner.x + over * corner.y) * drawn;
    out.position = position_world_to_clip(centre + placed);
    if seen <= 0.002 {
        out.position = vec4<f32>(0.0, 0.0, -1.0, 0.0);
    }
    out.at = vec4<f32>(at + placed, kind);
    out.uv = corner;
    out.lit = vec4<f32>(lit, seen);
    out.own = vec3<f32>(old, own.x * 7.0 + own.y, ends);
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
    if in.own.z > 0.0 {
        // About the moon: from its edge out, thinner and thinner, a faint ring in it.
        let off = max(far - in.own.z * 0.96, 0.0) / (1.0 - in.own.z * 0.96);
        var shape = 0.75 * exp(-off * 7.0) + 0.25 * exp(-off * 2.6) + 0.05 * exp(-pow((off - 0.55) / 0.07, 2.0));
        // Once it is the one that what awakens bears, in rays, which turn.
        let way = in.uv / max(far, 1e-4);
        let turned = 0.05 * moonlit.foot.w;
        let slow = vec2<f32>(way.x * cos(turned) - way.y * sin(turned), way.x * sin(turned) + way.y * cos(turned));
        let fast = vec2<f32>(way.x * cos(turned) + way.y * sin(turned), way.y * cos(turned) - way.x * sin(turned));
        let rays = smoothstep(0.42, 0.72, noise(vec3<f32>(slow * 0.42, 0.3))) * 0.7 + smoothstep(0.45, 0.70, noise(vec3<f32>(fast * 0.95, 0.7))) * 0.5;
        shape = mix(shape, shape * 0.55 + rays * exp(-off * 3.4) * 0.50, in.own.x);
        return vec4<f32>(in.lit.rgb * shape * (1.0 - smoothstep(0.65, 1.0, off)) * seen, 0.0);
    }
    if kind > KIND_SHINE - 0.5 {
        // Bright in its middle, and gone well before its edge.
        let shape = exp(-far * far * 22.0) * 0.9 + 0.24 * exp(-far * 4.5);
        return vec4<f32>(in.lit.rgb * shape * (1.0 - smoothstep(0.6, 1.0, far)) * seen, 0.0);
    }
    if kind < KIND_KICKED - 0.5 || kind > KIND_ROLLED + 0.5 {
        let shape = 1.0 - smoothstep(0.25, 1.0, far);
        return vec4<f32>(in.lit.rgb * shape * seen, 0.0);
    }
    // A puff: rags that turn slowly, eaten away as it grows old; soft where it meets the ground.
    let whose = in.own.y;
    let a = whose * 5.0 + in.own.x * 0.9;
    let p = vec2<f32>(in.uv.x * cos(a) - in.uv.y * sin(a), in.uv.x * sin(a) + in.uv.y * cos(a));
    let rags = noise(vec3<f32>(p * 0.24 + whose, whose * 0.7 + in.own.x * 0.20)) * 0.65 + noise(vec3<f32>(p * 0.62 - whose, in.own.x * 0.28)) * 0.35;
    let body = smoothstep(0.30 + 0.22 * in.own.x, 0.72, rags + 0.40 * (1.0 - far)) * (1.0 - smoothstep(0.55, 1.0, far));
    let hides = body * seen * smoothstep(0.0, moonlit.size.y * 0.05, in.at.y);
    let lights = 0.70 + 0.60 * rags;
    return vec4<f32>(in.lit.rgb * lights * hides, hides);
}
