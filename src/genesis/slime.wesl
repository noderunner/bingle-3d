// The first slime (`genesis.rs`): it wells up in spots that run together until it lies over the whole
// area, thick, slow and wet, up to its outline; blisters swell in it and burst; it climbs a little up
// whatever stands in it, trembles with each beat of the heart, and is thrown out in a ring as the heap is
// torn open. Light runs in it from the stones to its middle. At the last it is drawn in, and gone.
//
// It is raised here, in the vertex shader, which also says which way it faces.

import bevy_pbr::render::{
    forward_io::{Vertex, decompress_vertex},
    view_transformations::position_world_to_clip,
    mesh_view_bindings::view,
};

struct Genesis {
    // Where the foot of what awakens is in the world, and the clock in seconds.
    foot: vec4<f32>,
    // How far it reaches and how tall it is, when the heap is torn open, and when all is called back.
    size: vec4<f32>,
    // How far the slime has come and how far it has gone back, how hard the heart beats, and what is left
    // of all of it (each 0 to 1).
    comes: vec4<f32>,
    // How bright the signs burn, how bright it is in the egg, how much they look at whoever looks, and the
    // light it is first seen in (each 0 to 1).
    burns: vec4<f32>,
    // The colors of its flesh, of its eyes and the signs, and of the slime, linear.
    flesh: vec4<f32>,
    glow: vec4<f32>,
    slime: vec4<f32>,
    // Which way it is looked at from (x, z), and when the first stone comes and its signs begin.
    faces: vec4<f32>,
    // Where the first corner (x, z) of the area's distances is from the foot, and how far they reach.
    lies: vec4<f32>,
    // How deep in the area any place is, how far its farthest corner is from the foot, and how high over
    // that the air is clear of what stands beside it.
    keeps: vec4<f32>,
    // The stones: where the foot of each is, and how tall it is (0 for none); how it is turned; and how much
    // later than the first it comes, a number of its own, and how long ago one of the last beats was.
    stones: array<vec4<f32>, 7>,
    turns: array<vec4<f32>, 7>,
    lates: array<vec4<f32>, 7>,
    // The cells: where the middle of each is, and how far it reaches (0 for none).
    cells: array<vec4<f32>, 32>,
    // Which way it is about to divide, and how far that has come.
    ways: array<vec4<f32>, 32>,
    // Where its eye is from its middle, and how far open.
    eyes: array<vec4<f32>, 32>,
    // How flat it lies, how far it has gone back, and a number of its own.
    states: array<vec4<f32>, 32>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> genesis: Genesis;
@group(constants::MATERIAL_BIND_GROUP) @binding(1) var noise_texture: texture_3d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(2) var noise_sampler: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(3) var inside_texture: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(4) var inside_sampler: sampler;

const TAU: f32 = 6.28318530718;
const STONES: i32 = 7;
const CELLS: i32 = 32;

fn noise(p: vec3<f32>) -> f32 {
    return textureSampleLevel(noise_texture, noise_sampler, p, 0.0).r;
}

// How far inside the area a place is (x, z from the foot), in metres: nothing outside it.
fn inside_area(p: vec2<f32>) -> f32 {
    let at = (p - genesis.lies.xy) / genesis.lies.zw;
    return textureSampleLevel(inside_texture, inside_sampler, at, 0.0).r * genesis.keeps.x;
}

// Two numbers of a place's own (0 to 1).
fn chances(p: vec2<f32>) -> vec2<f32> {
    var q = fract(vec3<f32>(p.xyx) * vec3<f32>(0.1031, 0.1030, 0.0973));
    q += dot(q, q.yzx + 33.33);
    return fract((q.xx + q.yz) * q.zy);
}

struct Slime {
    @builtin(position) position: vec4<f32>,
    // Where it is from the foot of what awakens, and how thick it lies there against how thick it may.
    @location(0) at: vec4<f32>,
    // How it slopes (x, z), and how much of a blister this is.
    @location(1) slope: vec3<f32>,
}

// How far the slime has come there: nothing at its edge, more within.
fn over(p: vec2<f32>) -> f32 {
    let reach = genesis.size.x;
    let q = p / reach;
    let spots = noise(vec3<f32>(q * 0.105, 0.31)) * 0.62 + noise(vec3<f32>(q.yx * 0.31, 0.77)) * 0.38;
    // Spots of it, then all of it: sooner about the middle.
    let comes = genesis.comes.x * 1.60 - (1.0 - spots) * 1.30 + 0.16 * exp(-dot(q, q) * 0.2);
    // Drawn in from its outline.
    let far = genesis.keeps.y / reach * 1.12;
    let back = far * (1.0 - genesis.comes.y * 1.06) - length(q) * (1.0 + 0.7 * (spots - 0.5));
    let goes = select(1.0, back * 0.55, genesis.comes.y > 0.0);
    return min(comes, goes);
}

// A round shoulder: how high a thick wet thing stands so far in from its edge, both 0 to 1.
fn shoulder(k: f32) -> f32 {
    let x = 1.0 - clamp(k, 0.0, 1.0);
    return sqrt(max(1.0 - x * x, 0.0));
}

// The blisters: how high they stand there, and how much of one this is.
fn blisters(q: vec2<f32>) -> vec2<f32> {
    let t = genesis.foot.w;
    var high = 0.0;
    var skin = 0.0;
    let cell = floor(q / 0.85);
    for (var i = -1; i <= 1; i++) {
        for (var j = -1; j <= 1; j++) {
            let which = cell + vec2<f32>(f32(i), f32(j));
            let own = chances(which + 17.0);
            let more = chances(which * 1.7 + 71.0);
            let beats = t * mix(0.28, 0.62, own.x) + own.y * 7.0;
            let k = fract(beats);
            // Another place each time.
            let place = (which + 0.18 + 0.64 * chances(which * 3.1 + floor(beats) * 13.0)) * 0.85;
            let wide = mix(0.10, 0.34, more.x * more.x) * smoothstep(0.0, 0.55, k);
            let d = length(q - place);
            if k < 0.74 {
                let dome = sqrt(max(wide * wide - d * d, 0.0)) * 0.80;
                high = max(high, dome);
                skin = max(skin, smoothstep(0.0, 0.05, dome));
            } else {
                // Burst: a rim that runs out, and a dent.
                let since = (k - 0.74) / 0.26;
                let rim = (d - wide * (1.0 + 0.9 * since)) / 0.045;
                high += (1.0 - since) * (1.0 - since) * (0.055 * exp(-rim * rim) - 0.05 * smoothstep(wide, 0.0, d));
            }
        }
    }
    return vec2<f32>(high, skin);
}

// How high the slime stands there (x), and how much of a blister this is (y).
fn stands(p: vec2<f32>) -> vec2<f32> {
    let t = genesis.foot.w;
    let reach = genesis.size.x;
    let tall = genesis.size.y;
    let q = p / reach;
    let r = length(q);
    let come = over(p);
    if come <= 0.0 {
        return vec2<f32>(0.0);
    }
    let settled = smoothstep(0.1, 0.5, come);
    var h = 0.085 * shoulder(come / 0.22);
    // Never level.
    h += 0.115 * (noise(vec3<f32>(q * 0.16, 0.035 * t)) - 0.42) * settled;
    h += 0.045 * (noise(vec3<f32>(q.yx * 0.47, 0.06 * t + 0.4)) - 0.5) * settled;
    let boils = blisters(q);
    h += boils.x * settled * smoothstep(0.7, 1.3, r);
    // Each beat of the heart goes through it; and what the heap throws out as it is torn open.
    for (var i = 0; i < STONES; i++) {
        let since = genesis.lates[i].z;
        if since > 0.0 && since < 2.5 {
            let d = (r - 0.9 - 2.3 * since) / 0.30;
            h += 0.040 * exp(-1.3 * since - d * d) * cos(1.8 * d);
        }
    }
    let torn = t - genesis.size.z;
    if torn > 0.0 {
        let d = (r - 0.7 - 3.4 * torn) / 0.55;
        h += 0.30 * smoothstep(0.0, 0.1, torn) * exp(-1.1 * torn - d * d) * cos(1.7 * d);
    }
    // Heaped over its own stone, until it is born.
    let heaped = smoothstep(genesis.faces.z + 0.9, genesis.faces.z + 2.3, t) * (1.0 - smoothstep(0.0, 0.75, torn));
    h += 0.27 * heaped * smoothstep(1.55, 0.80, r);
    // Up whatever stands in it.
    var climbs = 0.0;
    for (var i = 0; i < CELLS; i++) {
        let one = genesis.cells[i];
        if one.w <= 0.0 {
            continue;
        }
        let low = one.w * genesis.states[i].x;
        let sunk = clamp(1.0 - one.y / max(low, 1e-5) * 0.75, 0.0, 1.0);
        let round = one.w * sqrt(max(1.0 - pow(min(one.y / max(low, 1e-5), 1.0), 2.0), 0.0));
        let gap = max(length(p - one.xz) - round, 0.0) / reach;
        climbs = max(climbs, sunk * min(one.w / reach, 0.6) * 0.55 * exp(-gap / 0.13));
    }
    for (var i = 0; i < STONES; i++) {
        let one = genesis.stones[i];
        if one.w <= 0.0 {
            continue;
        }
        let out = one.y / one.w;
        let turned = genesis.turns[i];
        let across = normalize(vec2<f32>(1.0 - 2.0 * (turned.y * turned.y + turned.z * turned.z), 2.0 * (turned.x * turned.z - turned.w * turned.y)));
        let gap = p - one.xz;
        let level = vec2<f32>(dot(gap, across), dot(gap, vec2<f32>(-across.y, across.x)));
        let beside = length(max(abs(level) - one.w * vec2<f32>(0.185, 0.064), vec2<f32>(0.0))) / reach;
        // Swollen over it before it breaks through, and as it goes.
        let comes = smoothstep(-1.10, -0.95, out);
        climbs = max(climbs, comes * mix(0.42, 0.20, smoothstep(-0.95, -0.5, out)) * exp(-beside / 0.16));
    }
    h += climbs;
    // It comes down to the board where its area ends.
    h *= shoulder(inside_area(p) / (reach * 0.22));
    return vec2<f32>(max(h, 0.0) * reach * genesis.comes.w, boils.y * settled);
}

@vertex
fn vertex(vertex_in: Vertex) -> Slime {
    var out: Slime;
    let vertex = decompress_vertex(vertex_in, vertex_in.instance_index);
    let p = vertex.position.xz;
    let reach = genesis.size.x;
    let here = stands(p);
    let e = reach * 0.035;
    let slope = vec2<f32>(stands(p + vec2<f32>(e, 0.0)).x - here.x, stands(p + vec2<f32>(0.0, e)).x - here.x) / e;
    let at = vec3<f32>(p.x, here.x + 0.0005, p.y);
    out.position = position_world_to_clip(genesis.foot.xyz + at);
    out.at = vec4<f32>(at, here.x / (reach * 0.2));
    out.slope = vec3<f32>(slope, here.y);
    return out;
}

// What the slime shows of what is over it: a grey sky with no sun, paler low down.
fn sky(way: vec3<f32>) -> vec3<f32> {
    let up = clamp(way.y, 0.0, 1.0);
    let pale = mix(vec3<f32>(0.30, 0.34, 0.27), vec3<f32>(0.050, 0.062, 0.052), smoothstep(0.0, 0.70, up));
    // A paler place in it, high behind whoever looks.
    let toward = normalize(vec3<f32>(genesis.faces.x + 0.5 * genesis.faces.y, 1.5, genesis.faces.y - 0.5 * genesis.faces.x));
    let near = max(dot(way, toward), 0.0);
    return pale + vec3<f32>(0.95, 1.0, 0.88) * (2.6 * pow(near, 120.0) + 0.42 * pow(near, 12.0));
}

@fragment
fn fragment(in: Slime) -> @location(0) vec4<f32> {
    let p = in.at.xz;
    let depth = inside_area(p);
    let ends = smoothstep(0.0003, 0.0012, depth);
    let come = over(p);
    let hides = smoothstep(0.0, 0.018, come) * ends * smoothstep(0.0, 0.25, genesis.comes.w);
    if hides <= 0.01 {
        discard;
    }
    let t = genesis.foot.w;
    let reach = genesis.size.x;
    let tall = genesis.size.y;
    let q = p / reach;
    let r = length(q);
    let eye = normalize(view.world_position - genesis.foot.xyz - in.at.xyz);

    // Which way it faces: as it was raised, and wrinkled.
    var slope = in.slope.xy;
    let small = vec3<f32>(q * 0.62, 0.05 * t);
    slope += 0.46 * vec2<f32>(noise(small) - 0.5, noise(small + vec3<f32>(0.37, 0.71, 0.2)) - 0.5);
    let tiny = vec3<f32>(q * 1.9, 0.09 * t);
    slope += 0.06 * vec2<f32>(noise(tiny) - 0.5, noise(tiny + vec3<f32>(0.53, 0.11, 0.6)) - 0.5);
    let normal = normalize(vec3<f32>(-slope.x, 1.0, -slope.y));

    // What it is: grey green, darker where it lies thick, in it threads and clots of something paler.
    let bent = q + 0.55 * vec2<f32>(noise(vec3<f32>(q * 0.23, 0.02 * t)) - 0.5, noise(vec3<f32>(q.yx * 0.23, 0.5)) - 0.5);
    let threads = 1.0 - abs(noise(vec3<f32>(bent * 0.40, 0.03 * t + 0.2)) - 0.5) * 9.0;
    let finer = 1.0 - abs(noise(vec3<f32>(bent.yx * 1.05, 0.04 * t + 0.6)) - 0.5) * 8.0;
    let web = smoothstep(0.15, 0.95, threads) * 0.65 + smoothstep(0.3, 1.0, finer) * 0.35;
    let clots = smoothstep(0.56, 0.72, noise(vec3<f32>(bent * 0.85, 0.9)));
    let thick = clamp(in.at.w, 0.0, 1.0);
    let slime = genesis.slime.rgb;
    var body = mix(slime * 1.05, slime * 0.42, thick);
    body = mix(body, slime * vec3<f32>(2.1, 2.0, 1.5), 0.50 * web);
    body = mix(body, genesis.flesh.rgb * vec3<f32>(0.34, 0.27, 0.24), 0.22 * clots);
    body = mix(body, slime * vec3<f32>(1.5, 1.5, 1.2), 0.45 * in.slope.z);

    // The light on it: the grey sky's, the egg's and the signs'.
    let toward = normalize(vec3<f32>(genesis.faces.x, 1.4, genesis.faces.y));
    let hush = 1.0 - 0.50 * genesis.burns.z;
    var light = vec3<f32>(0.22, 0.245, 0.215) * hush * (0.40 + 0.60 * max(dot(normal, toward), 0.0));
    let mirrored = reflect(-eye, normal);
    let glance = 0.045 + 0.955 * pow(1.0 - clamp(dot(normal, eye), 0.0, 1.0), 5.0);
    var shine = sky(mirrored) * (glance * 1.3 + 0.09) * hush;

    let warm = genesis.flesh.rgb * vec3<f32>(1.25, 0.85, 0.75) * genesis.burns.y * (0.70 + 1.10 * genesis.comes.z);
    let to_egg = vec3<f32>(0.0, tall * 0.34, 0.0) - in.at.xyz;
    let near_egg = 1.0 / (1.0 + dot(to_egg, to_egg) / (reach * reach * 0.8));
    light += warm * near_egg * 1.5 * (0.4 + 0.6 * max(dot(normal, normalize(to_egg)), 0.0));
    let past = length(cross(mirrored, to_egg)) / (tall * 0.34);
    shine += warm * step(0.0, dot(mirrored, to_egg)) * exp(-past * past * 1.3) * (glance + 0.05) * 1.6;

    let glow = genesis.glow.rgb * genesis.burns.x;
    var veins = 0.0;
    for (var i = 0; i < STONES; i++) {
        let one = genesis.stones[i];
        if one.w <= 0.0 {
            continue;
        }
        let up = clamp(1.0 + one.y / one.w, 0.0, 1.0);
        let to_sign = one.xyz + vec3<f32>(0.0, one.w * 0.62, 0.0) - in.at.xyz;
        let far = length(to_sign);
        let near = 1.0 / (1.0 + far * far / (one.w * one.w * 0.30));
        light += glow * up * near * 0.40 * (0.35 + 0.65 * max(dot(normal, to_sign / far), 0.0));
        // Its image: a tall streak.
        let ahead = dot(mirrored, to_sign);
        let miss = (mirrored * ahead - to_sign) / one.w;
        shine += glow * up * step(0.0, ahead) * exp(-dot(miss.xz, miss.xz) * 60.0 - miss.y * miss.y * 9.0) * (glance + 0.04) * 1.3;
        // And what runs from it to the middle.
        let foot = one.xz / reach;
        let long = length(foot);
        let way = foot / max(long, 1e-3);
        let along = dot(q, way);
        let own = genesis.lates[i].y;
        let winds = 0.42 * (noise(vec3<f32>(along * 0.11 + own, own * 3.0, 0.02 * t)) - 0.5) * 2.0 * smoothstep(long, long - 0.5, along)
            + 0.13 * (noise(vec3<f32>(along * 0.42, own * 5.0, 0.03 * t)) - 0.5);
        let aside = dot(q, vec2<f32>(-way.y, way.x)) - winds;
        let branch = aside - 0.22 * (noise(vec3<f32>(along * 0.21, own * 9.0, 0.4)) - 0.35) * smoothstep(long * 0.95, long * 0.4, along);
        let there = smoothstep(0.35, 0.8, along) * smoothstep(long + 0.05, long - 0.25, along);
        let runs = fract((along + t * 1.05) / 1.7 + own);
        let pulse = 0.22 + 0.78 * exp(-pow((runs - 0.5) / 0.13, 2.0));
        let line = exp(-aside * aside / 0.0011) + 0.55 * exp(-branch * branch / 0.0006) + 0.14 * exp(-aside * aside / 0.018);
        veins += line * there * pulse * up;
    }
    let calls = smoothstep(genesis.size.w - 0.2, genesis.size.w + 0.3, t);
    let torn = smoothstep(genesis.size.z + 0.1, genesis.size.z + 1.1, t) * (1.0 - calls);

    // First light: from over whoever looks.
    light += vec3<f32>(1.0, 0.92, 0.78) * genesis.burns.w * 0.30 * max(dot(normal, toward), 0.0);
    shine += vec3<f32>(1.0, 0.92, 0.78) * genesis.burns.w * 0.35 * pow(max(dot(mirrored, toward), 0.0), 60.0);

    // Dark close under whatever stands in it or lies on it.
    var shade = 1.0;
    for (var i = 0; i < CELLS; i++) {
        let one = genesis.cells[i];
        if one.w <= 0.0 {
            continue;
        }
        let gap = length(p - one.xz) / (one.w * 1.35);
        let high = clamp(one.y / (one.w * 2.2), 0.0, 1.0);
        shade *= 1.0 - 0.42 * (1.0 - high) * smoothstep(1.0, 0.55, gap) * smoothstep(-0.3, 0.4, one.y / one.w);
    }

    var color = body * light * shade + shine * mix(shade, 1.0, 0.4);
    color += glow * veins * (1.0 - 0.75 * torn) * 0.85;
    // Its edge, thin and wet.
    let lip = exp(-pow((come - 0.03) / 0.035, 2.0));
    color += slime * lip * 0.16;
    return vec4<f32>(color * hides, hides);
}
