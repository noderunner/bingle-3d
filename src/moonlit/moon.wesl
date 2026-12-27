// The moon that something comes down with as it awakens (`moonlit.rs`): a ball that hangs in the air, so that it
// is one from every side, lit from where the sun is, its craters standing out where the light runs along it. Its face
// is run through by rings where a cat springs out of it; it opens, and is an eye, as deep as a cat's, slit up and
// down, with a line of black round it drawn out at its corner; and in the end it is as flat as the disc that what awakens bears behind its head.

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

// A number of a cell's own, 0 to 1, in whole numbers, so that it is the same from every side of the cell.
fn hash(p: vec3<f32>) -> f32 {
    let q = vec3<u32>(vec3<i32>(floor(p + 0.5)));
    var n = q.x * 1664525u + q.y * 2246822519u + q.z * 3266489917u + 1013904223u;
    n = (n ^ (n >> 15u)) * 2246822519u;
    n = (n ^ (n >> 13u)) * 3266489917u;
    n ^= n >> 16u;
    return f32(n >> 8u) / 16777215.0;
}

fn gauss(x: f32) -> f32 {
    return exp(-x * x);
}

struct Ball {
    @builtin(position) position: vec4<f32>,
    // Which place of the ball it is (1 from its middle), and where that is from the foot.
    @location(0) own: vec3<f32>,
    @location(1) at: vec3<f32>,
}

// A way of the ball's, flattened as the moon is.
fn flattened(p: vec3<f32>, by: f32) -> vec3<f32> {
    let way = moonlit.flat_way.xyz;
    return p + way * dot(p, way) * (by - 1.0);
}

@vertex
fn vertex(vertex_in: Vertex) -> Ball {
    var out: Ball;
    let vertex = decompress_vertex(vertex_in, vertex_in.instance_index);
    out.own = vertex.position;
    out.at = moonlit.orb.xyz + flattened(vertex.position, moonlit.flat_way.w) * moonlit.orb.w;
    out.position = position_world_to_clip(moonlit.foot.xyz + out.at);
    if moonlit.sun.w <= 0.0 {
        out.position = vec4<f32>(0.0, 0.0, -1.0, 0.0);
    }
    return out;
}

// The craters of one size in its face, so many to its radius: how the ground leans there (the way up it), and how
// bright it is, for what was thrown out of the young ones.
fn craters(p: vec3<f32>, many: f32, own: f32, deep: f32) -> vec4<f32> {
    let q = p * many;
    let first = floor(q - 0.5);
    var leans = vec3<f32>(0.0);
    var bright = 0.0;
    for (var i = 0; i < 8; i++) {
        let cell = first + vec3<f32>(f32(i & 1), f32((i >> 1u) & 1), f32((i >> 2u) & 1));
        let key = cell + vec3<f32>(own * 31.0, own * 57.0, own * 13.0);
        let lit = hash(key);
        let middle = cell + 0.25 + 0.5 * vec3<f32>(hash(key + 101.0), hash(key + 211.0), hash(key + 307.0));
        let far = 0.13 + 0.24 * lit * lit;
        let off = q - middle;
        let d = length(off) / far;
        if d < 1.35 {
            // Down into it, flat at the bottom; up over its rim, and down again outside.
            let slope = 1.9 * smoothstep(0.30, 0.78, d) * (1.0 - smoothstep(0.84, 0.94, d)) - 1.15 * smoothstep(0.90, 1.02, d) * (1.0 - smoothstep(1.04, 1.35, d));
            leans += off / max(length(off), 1e-4) * slope * deep;
            bright += 0.30 * smoothstep(0.62, 0.9, lit) * (1.0 - smoothstep(0.0, 1.35, d)) - 0.10 * (1.0 - smoothstep(0.6, 0.85, d));
        }
    }
    return vec4<f32>(leans, bright);
}

@fragment
fn fragment(in: Ball) -> @location(0) vec4<f32> {
    // Low down it keeps to its area, and higher to where nothing else stands.
    let clear = max(smoothstep(0.0, 0.0012, inside_area(in.at.xz)), smoothstep(moonlit.keeps.z, moonlit.keeps.z + moonlit.size.x * 0.25, in.at.y));
    let there = moonlit.sun.w * clear;
    if there <= 0.02 {
        discard;
    }
    let n = normalize(in.own);
    // Which way its skin faces, flattened as it is.
    let skin = normalize(flattened(n, 1.0 / moonlit.flat_way.w));
    let sees = normalize(view.world_position - moonlit.foot.xyz - in.at);
    let t = moonlit.now.x;
    // It turns, slowly.
    let a = 0.11 * t + 0.9;
    let p = vec3<f32>(n.x * cos(a) - n.z * sin(a), n.y, n.x * sin(a) + n.z * cos(a));

    // Its seas, dark and smooth, and its craters, fewer in those.
    let far_and_wide = noise(p * 0.21 + 0.13) * 0.62 + noise(p * 0.55 + 0.41) * 0.38;
    let seas = smoothstep(0.44, 0.56, far_and_wide);
    let grain = noise(p * 2.6 + 0.7) * 0.6 + noise(p * 6.1 + 0.2) * 0.4;
    let small = clamp(moonlit.orb.w / moonlit.hung.w, 0.0, 1.0);
    let one = craters(p, 2.1, 1.0, 0.85);
    let two = craters(p, 4.7, 2.0, 0.75);
    let three = craters(p, 10.5, 3.0, 0.62 * smoothstep(0.25, 0.6, small));
    let pocked = mix(0.45, 1.0, seas);
    var leans = (one.xyz + two.xyz * pocked + three.xyz * pocked) * 0.62;
    leans += (vec3<f32>(noise(p * 5.0), noise(p * 5.0 + 0.31), noise(p * 5.0 + 0.67)) - 0.5) * 0.55;
    // Back from as it is turned to as it stands.
    leans = vec3<f32>(leans.x * cos(a) + leans.z * sin(a), leans.y, -leans.x * sin(a) + leans.z * cos(a));

    // The rings in its face where a cat springs out through it.
    var rung = 0.0;
    for (var i = 0; i < 12; i++) {
        let outs = moonlit.outs[i];
        let since = t - outs.w + 0.04;
        if moonlit.cats[i].z > 0.0 && since > 0.0 && since < 1.5 {
            let way = normalize(outs.xyz - moonlit.hung.xyz);
            let from_there = n - way;
            let off = 2.0 * asin(clamp(length(from_there) * 0.5, 0.0, 1.0));
            let ran = 0.10 + 0.95 * since;
            let fades = exp(-2.6 * since) * exp(-off * 1.1);
            let waves = sin((off - ran) * 26.0) * gauss((off - ran + 0.12) / 0.20) * fades;
            leans += from_there / max(length(from_there), 1e-4) * waves * 1.3;
            rung += fades * (gauss((off - ran) / 0.055) * 0.55 + 0.9 * gauss(off / 0.20) * exp(-3.0 * since));
        }
    }
    let leaning = leans - skin * dot(leans, skin);
    let bumped = normalize(skin - leaning * 0.55);

    let pale = moonlit.pale.rgb;
    let faces = clamp(dot(skin, sees), 0.0, 1.0);
    // The sun on it: the line between its day and its night is worn by what stands there.
    let level = dot(skin, moonlit.sun.xyz);
    let falls = clamp(dot(bumped, moonlit.sun.xyz), 0.0, 1.0);
    let day = smoothstep(-0.06, 0.16, level) * pow(falls, 0.72);
    let albedo = mix(0.40, 0.92, seas) * (0.80 + 0.40 * grain) + one.w + 0.7 * two.w * pocked;
    var color = pale * albedo * (day * 1.12 + 0.012);
    // The one it bears shines by itself, and so does all of it a little once it is full.
    let own_light = mix(0.10 * moonlit.now.w, 0.62, 1.0 - smoothstep(0.24, 0.45, small));
    color += pale * albedo * own_light * (0.6 + 0.4 * faces);
    color += pale * rung * 0.85;
    // A line of light along its edge.
    let rim = pow(1.0 - faces, 3.5);
    color += pale * rim * 0.30 * smoothstep(-0.35, 0.5, level);

    // Its eye.
    let open = moonlit.eye.w;
    let look = moonlit.eye.xyz;
    let ahead = dot(n, look);
    if open > 0.0 && ahead > 0.0 {
        let side = normalize(cross(vec3<f32>(0.0, 1.0, 0.0), look));
        let over = cross(look, side);
        // Where on the eye it is, across and up.
        let at = vec2<f32>(dot(n, side), dot(n, over));
        // The lids: they part to the shape of an almond, one corner a little higher.
        let across = at.x / 0.80;
        let tilted = at.y - 0.10 * across * open;
        let lid = open * 0.66 * (1.0 - across * across);
        let within = select(-1.0, lid - abs(tilted), abs(across) < 1.0);
        let pixel = max(fwidth(tilted), 0.002);
        let opened = smoothstep(-pixel, pixel, within);
        // The line round it, drawn out from its outer corner, and one that runs down from under it and curls.
        let drawn = smoothstep(0.35, 1.0, open);
        let off = max(-within, 0.0);
        let round_it = select(off, length(vec2<f32>(max(abs(at.x) - 0.80, 0.0), tilted)), abs(across) >= 1.0);
        let out_to = clamp(at.x, 0.62, mix(0.62, 0.97, drawn));
        let tail = length(at - vec2<f32>(out_to, 0.10 * out_to / 0.80 + 0.35 * (out_to - 0.70) * (out_to - 0.62))) - 0.052 * (1.0 - 0.75 * (out_to - 0.62) / 0.35);
        // From the lid itself, wherever that is, and shorter as it is wider.
        let hangs = -0.66 * open * (1.0 - 0.30 * 0.30 / 0.64) - 0.04;
        let run = clamp((hangs - at.y) / 0.34, 0.0, drawn);
        let tear = length(at - vec2<f32>(-0.24 - 0.20 * run * run, hangs - 0.34 * run)) - 0.060 * (1.0 - 0.80 * run);
        let ink = max(1.0 - smoothstep(0.052, 0.052 + 2.0 * pixel + 0.012, round_it), max(1.0 - smoothstep(0.0, 2.0 * pixel + 0.010, tail), (1.0 - smoothstep(0.0, 2.0 * pixel + 0.010, tear)) * step(0.02, run)));
        color = mix(color, vec3<f32>(0.004, 0.005, 0.010), ink * smoothstep(0.0, 0.3, open) * 0.96);
        // And its light on the ground of it beyond that.
        color += moonlit.gaze.rgb * exp(-off * 7.0) * 0.16 * open * (1.0 - ink) * (1.0 - opened);
        if opened > 0.0 {
            // What is in it lies deeper than its skin: seen from aside it is drawn aside.
            let bent = sees - look * dot(sees, look);
            let deep = at - vec2<f32>(dot(bent, side), dot(bent, over)) * 0.20;
            let r = length(deep);
            // Fibres, from the slit out; and rings of a darker green.
            let turns = deep / max(r, 1e-4);
            let fibres = noise(vec3<f32>(turns * 1.15, r * 0.35 + 0.1)) * 0.6 + noise(vec3<f32>(turns * 2.9 + 0.4, r * 0.55)) * 0.4;
            let gold = vec3<f32>(1.0, 0.72, 0.16);
            let green = moonlit.gaze.rgb;
            let iris = mix(gold * 1.15, green, smoothstep(0.16, 0.44, r + 0.35 * (fibres - 0.5)));
            var inside = iris * (0.34 + 1.15 * smoothstep(0.32, 0.72, fibres)) * (1.0 - 0.72 * smoothstep(0.42, 0.86, r));
            inside += green * 0.35 * gauss((r - 0.50) / 0.06) * fibres;
            // The slit, which widens to a round.
            let wide = moonlit.goes.x;
            let high = mix(0.58, 0.46, wide);
            let up = clamp(deep.y / high, -1.0, 1.0);
            let half = mix(0.055, 0.40, wide) * sqrt(max(1.0 - up * up, 0.0)) * mix(sqrt(max(1.0 - up * up, 0.0)), 1.0, wide);
            let soft = max(fwidth(deep.x) * 1.5, 0.012);
            let slit = 1.0 - smoothstep(half - soft, half + soft, abs(deep.x));
            inside += gold * 0.55 * gauss((abs(deep.x) - half) / 0.05) * smoothstep(1.0, 0.6, abs(up));
            // And in it, very far down, a little light.
            let behind = green * 0.05 * gauss(length(deep - vec2<f32>(0.0, 0.05)) / 0.16);
            inside = mix(inside, behind, slit);
            // The shade of the lids, and the wet of it.
            inside *= smoothstep(0.0, 0.16, within) * 0.75 + 0.25;
            let glint = normalize(moonlit.sun.xyz + vec3<f32>(0.0, 0.55, 0.0));
            let shines = pow(clamp(dot(reflect(-sees, n), glint), 0.0, 1.0), 90.0);
            inside += vec3<f32>(1.0, 1.0, 0.95) * shines * 0.9;
            color = mix(color, inside, opened);
        }
    }

    return vec4<f32>(color * there, there);
}
