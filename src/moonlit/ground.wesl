// The ground under the moon that something comes down with (`moonlit.rs`): it turns to that moon's own dust from its middle
// out, pocked with craters, lit from where the moon is; the shades of the cats run over it and draw together
// under them as they land, and that of the moon as it comes down; rings go out where they land, where it does, and
// from what awakens as its eyes light.

import bevy_pbr::render::forward_io::VertexOutput;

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

// Noise over the ground, cut through its cube askew, so that nothing of the cube's own grid shows in it.
fn over_ground(q: vec2<f32>, own: f32) -> f32 {
    return noise(vec3<f32>(dot(q, vec2<f32>(0.78, 0.37)), dot(q, vec2<f32>(-0.45, 0.71)), dot(q, vec2<f32>(0.43, -0.60)) + own));
}

// How long a cat is in the air (`moonlit.rs`).
const LEAP: f32 = 1.0;

// The craters of one size in the dust, so many to the metre: how the ground leans there (the way up it), and how
// far down in one it is (the third).
fn craters(p: vec2<f32>, many: f32, own: f32) -> vec3<f32> {
    let q = p * many;
    let first = floor(q - 0.5);
    var out = vec3<f32>(0.0);
    for (var i = 0; i < 4; i++) {
        let cell = first + vec2<f32>(f32(i & 1), f32((i >> 1u) & 1));
        let key = vec3<f32>(cell, own * 17.0);
        let lit = hash(key);
        let middle = cell + 0.25 + 0.5 * vec2<f32>(hash(key + vec3<f32>(0.0, 0.0, 5.0)), hash(key + vec3<f32>(0.0, 0.0, 9.0)));
        let far = 0.10 + 0.27 * lit * lit;
        let off = q - middle;
        let d = length(off) / far;
        if d < 1.4 {
            let slope = 1.9 * smoothstep(0.25, 0.75, d) * (1.0 - smoothstep(0.84, 0.95, d)) - 1.1 * smoothstep(0.90, 1.03, d) * (1.0 - smoothstep(1.05, 1.4, d));
            out += vec3<f32>(off / max(length(off), 1e-4) * slope, 1.0 - smoothstep(0.55, 0.92, d));
        }
    }
    return out;
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let p = in.world_position.xz - moonlit.foot.xz;
    // It ends at the area's outline, whose own line is left.
    let depth = inside_area(p);
    let ends = smoothstep(0.0003, 0.0014, depth);
    if ends <= 0.0 {
        discard;
    }
    let t = moonlit.foot.w;
    let moves = moonlit.now.x;
    let left = moonlit.now.y;
    let reach = moonlit.size.x;
    let tall = moonlit.size.y;
    let cat = moonlit.size.w;
    let r = length(p);
    let pale = moonlit.pale.rgb;

    // It spreads from under the moon out, and goes the same way.
    let farthest = max(moonlit.keeps.y, reach);
    let worn = over_ground(p * 9.0, 0.2) * 0.6 + over_ground(p * 23.0, 0.6) * 0.4;
    let came = smoothstep(0.0, 0.22, moonlit.now.z * 1.5 - r / farthest - 0.35 * worn);
    let there = came * ends;
    if there <= 0.003 {
        discard;
    }

    // The dust: craters of three sizes, ripples and grain, against how tall what awakens is.
    let q = p / tall;
    let one = craters(q, 1.7, 1.0);
    let two = craters(q, 4.1, 2.0);
    let three = craters(q, 9.7, 3.0);
    var leans = one.xy * 0.95 + two.xy * 0.75 + three.xy * 0.55;
    let fine = vec2<f32>(over_ground(q * 0.62, 0.1), over_ground(q * 0.62, 0.55)) - 0.5;
    let finer = vec2<f32>(over_ground(q.yx * 1.7, 0.3), over_ground(q.yx * 1.7, 0.8)) - 0.5;
    leans += fine * 1.1 + finer * 0.8;
    let sunk = one.z * 0.6 + two.z * 0.4 + three.z * 0.25;

    // Rings: each cat's as it lands, the moon's as it does, and the light's from what awakens.
    var kicked = 0.0;
    var shade = 0.0;
    for (var i = 0; i < 12; i++) {
        let one_cat = moonlit.cats[i];
        if one_cat.z <= 0.0 {
            continue;
        }
        let off = p - one_cat.xy;
        let d = length(off);
        let since = moves - one_cat.z - LEAP;
        if since > 0.0 && since < 1.2 {
            let ran = cat * (0.35 + 1.5 * (1.0 - exp(-2.6 * since)));
            let wave = gauss((d - ran) / (cat * 0.13)) * exp(-3.2 * since);
            kicked += wave * 0.75;
            leans += off / max(d, 1e-5) * wave * 1.2;
        }
        // Its shade: wide and faint while it is high, and close about it as it sits; none once it has gone.
        let air = clamp(-since / LEAP, 0.0, 1.0);
        let coming = smoothstep(1.0, 0.75, air);
        let going = smoothstep(0.0, 0.25, moves - one_cat.w);
        let wide = cat * mix(0.36, 1.10, air) * (1.0 + 1.6 * going);
        shade = max(shade, gauss(d / wide) * mix(0.80, 0.22, air) * coming * (1.0 - going));
    }
    // The moon's own shade, which draws together under it as it comes down.
    let low = 1.0 - smoothstep(0.0, moonlit.hung.y, moonlit.orb.y - moonlit.orb.w * 0.6);
    let under = low * smoothstep(0.35, 0.8, moonlit.orb.w / moonlit.hung.w);
    shade = max(shade, 0.72 * under * gauss(r / (moonlit.orb.w * 0.95)));
    // And what stands there once that has drawn back.
    let stands = 1.0 - smoothstep(0.45, 1.0, moonlit.orb.w / moonlit.hung.w);
    shade = max(shade, 0.70 * stands * gauss(r / (reach * 1.15)));
    let down = t - moonlit.gaze.w;
    if down > 0.0 {
        let ran = tall * (0.30 + 1.9 * (1.0 - exp(-1.5 * down)));
        let wave = gauss((r - ran) / (tall * (0.05 + 0.07 * down))) * exp(-1.6 * down);
        kicked += wave * 0.9;
        leans += p / max(r, 1e-5) * wave * 1.6;
    }

    // The moon's light on it, from where that is: brightest under it.
    let lamp = vec3<f32>(moonlit.orb.x, max(moonlit.orb.y, tall * 0.5), moonlit.orb.z);
    let to_it = lamp - vec3<f32>(p.x, 0.0, p.y);
    let far = length(to_it);
    let way = to_it / far;
    // The light runs along the ground more than it does, so that what stands in it shows.
    let slant = normalize(vec3<f32>(way.x * 1.5 + 0.30, max(way.y, 0.32), way.z * 1.5 - 0.22));
    let normal = normalize(vec3<f32>(-leans.x * 0.62, 1.0, -leans.y * 0.62));
    let falls = max(dot(normal, slant), 0.0);
    let near = 1.0 / (1.0 + pow(far / (tall * 1.9), 2.0));
    let shines = moonlit.now.w;
    let grain = 0.80 + 0.30 * (over_ground(q * 2.9, 0.3) - 0.5) + 0.45 * (worn - 0.5);
    let albedo = grain * (1.0 - 0.22 * sunk);
    // Its light is the eye's while that is open, most of all where it looks down.
    let looks = moonlit.eye.w * (0.38 + 0.55 * smoothstep(0.3, 1.0, moonlit.goes.x) * gauss(r / (tall * 0.95)));
    let light = mix(pale, moonlit.gaze.rgb * 1.15, looks);
    var color = light * albedo * (pow(falls, 1.35) * 0.80 * near + 0.030) * shines * (1.0 - shade);
    // Specks in it that catch the light, each now and then.
    let cell = floor(q * 46.0);
    let own = hash(vec3<f32>(cell, 3.0));
    let speck = fract(q * 46.0) - 0.5;
    let glints = step(0.965, own) * gauss(length(speck) / 0.20) * (0.5 + 0.5 * sin(t * (0.7 + own * 1.7) + own * 90.0));
    color += pale * glints * 0.55 * shines * near * (1.0 - shade);
    color += pale * kicked * (0.20 + 0.25 * worn) * shines * near * 1.6;

    // As its eyes light, a ring of that light runs out over the dust, and what it has passed glows a while.
    let since = t - moonlit.goes.w;
    if since > 0.0 {
        let ran = tall * 0.15 + (farthest * 1.15) * (1.0 - exp(-1.55 * since));
        let wide = tall * (0.022 + 0.05 * since);
        let fades = exp(-1.15 * since);
        let ring = gauss((r - ran) / wide) + 0.32 * gauss((r - ran * 0.80) / (wide * 0.8)) + 0.16 * gauss((r - ran * 0.62) / (wide * 0.7));
        let behind = smoothstep(ran, ran - tall * 0.9, r) * smoothstep(ran - tall * 1.9, ran - tall * 0.5, r);
        let runs = 0.55 + 0.75 * pow(1.0 - abs(2.0 * over_ground(q * 0.9, t * 0.11) - 1.0), 5.0);
        color += moonlit.gaze.rgb * (ring * 1.15 + behind * runs * 0.30) * fades * left * (0.7 + 0.5 * falls);
    }
    color += moonlit.gaze.rgb * 0.11 * moonlit.goes.z * gauss(r / (tall * 0.75)) * (0.4 + falls);

    let hides = there * 0.97;
    return vec4<f32>(color * there, hides);
}
