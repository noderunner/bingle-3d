// The ground something awakens on within a pyramid of light (`pyramid.rs`): it goes dark, lines of light run
// in over it from the area's outline along the joints of great paving stones, square to the pyramid; signs
// come up in a few of them; the beam of the eye passes over it; as the walls burst a square wave runs out;
// and the lines go out again from the outline in.

import bevy_pbr::render::forward_io::VertexOutput;

struct Pyramid {
    // Where the foot of what awakens is in the world, and the clock in seconds.
    foot: vec4<f32>,
    // How far it reaches and how tall it is, and how far the pyramid reaches to each side at its foot and
    // how high it is.
    size: vec4<f32>,
    // How far in the lines have run over the ground, how much of the pyramid stands, how far cracked it is,
    // and how far what is on the ground has gone out again (each 0 to 1).
    comes: vec4<f32>,
    // The light within, how far open the eye is, how bright its beam, and what is left of all of it (each
    // 0 to 1).
    goes: vec4<f32>,
    // When it bursts, how long the blocks take to lock, how bright the burst is now, and how far the pyramid
    // is turned (radians).
    when: vec4<f32>,
    // The way it looks (1 long).
    way: vec4<f32>,
    // Where its eye is from the foot.
    eye: vec4<f32>,
    // The light of the stones and that of the eye, linear.
    stone: vec4<f32>,
    gaze: vec4<f32>,
    // Where the first corner (x, z) of the area's distances is from the foot, and how far they reach.
    lies: vec4<f32>,
    // How deep in the area any place is, how far its farthest corner is from the foot, and how high over
    // that the air is clear of what stands beside it.
    keeps: vec4<f32>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> pyramid: Pyramid;
@group(constants::MATERIAL_BIND_GROUP) @binding(1) var noise_texture: texture_3d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(2) var noise_sampler: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(3) var inside_texture: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(4) var inside_sampler: sampler;

fn noise(p: vec3<f32>) -> f32 {
    return textureSampleLevel(noise_texture, noise_sampler, p, 0.0).r;
}

// How far inside the area a place is (x, z from the foot), in metres: nothing outside it.
fn inside_area(p: vec2<f32>) -> f32 {
    let at = (p - pyramid.lies.xy) / pyramid.lies.zw;
    return textureSampleLevel(inside_texture, inside_sampler, at, 0.0).r * pyramid.keeps.x;
}

fn chance(p: vec2<f32>) -> f32 {
    let q = fract(p * vec2<f32>(0.1031, 0.1030));
    let r = q + dot(q, q.yx + 33.33);
    return fract((r.x + r.y) * r.x);
}

fn gauss(x: f32) -> f32 {
    return exp(-x * x);
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let p = in.world_position.xz - pyramid.foot.xz;
    // It ends at the area's outline, whose own line is left.
    let depth = inside_area(p);
    let ends = smoothstep(0.0003, 0.0012, depth);
    if ends <= 0.0 {
        discard;
    }
    let t = pyramid.foot.w;
    let half = pyramid.size.z;
    let left = pyramid.goes.w;
    // The pyramid's own two ways over the ground.
    let turn = pyramid.when.w;
    let q = vec2<f32>(p.x * cos(turn) + p.y * sin(turn), p.y * cos(turn) - p.x * sin(turn));
    let square = max(abs(q.x), abs(q.y));
    // How near the outline it is, against how deep in the area any place is: 1 on it.
    let k = 1.0 - clamp(depth / max(pyramid.keeps.x * 0.9, 1e-3), 0.0, 1.0);

    // Paving: stones in rows, their joints apart from one row to the next.
    let size = half * 0.30;
    let row = floor(q.y / size);
    let along = q.x / size + 0.5 * (row - 2.0 * floor(row / 2.0)) + 0.25 * chance(vec2<f32>(row, 3.0));
    let stone = vec2<f32>(floor(along), row);
    let within = vec2<f32>(fract(along), fract(q.y / size));
    let joint = min(min(within.x, 1.0 - within.x), min(within.y, 1.0 - within.y)) * size;
    let own = chance(stone + vec2<f32>(17.0, 61.0));

    // The lines run in from the outline, some joints before others, and go out the same way.
    let front = mix(1.25, -0.5, pyramid.comes.x);
    let came = smoothstep(0.0, 0.12, k + (own - 0.5) * 0.35 - front);
    let goes = mix(1.35, -0.4, pyramid.comes.w);
    let stays = 1.0 - smoothstep(0.0, 0.16, k + (own - 0.5) * 0.35 - goes);
    let there = came * stays * ends * left;
    // Brightest where they are running, and then a slow swell from the middle out.
    let running = gauss((k + (own - 0.5) * 0.35 - front - 0.10) / 0.12) * (1.0 - smoothstep(0.9, 1.0, pyramid.comes.x));
    let swell = 0.5 + 0.5 * sin(square / half * 5.0 - t * 2.2);

    let line = gauss(joint / 0.00028) + 0.30 * gauss(joint / 0.0011);
    // The pyramid's own foot, and the lines from its corners in.
    let foot = gauss((square - half) / 0.0006) + 0.35 * gauss((square - half) / 0.0024);
    let corners = gauss((abs(q.x) - abs(q.y)) / 0.0007) * step(square, half);
    // And the area's outline.
    let rim = gauss((depth - 0.0013) / 0.0006) + 0.35 * gauss((depth - 0.0013) / 0.0020);

    // A sign in a few of the stones: strokes on a grid of five, the same to the left and the right.
    let grid = vec2<f32>(abs(within.x - 0.5) * 2.0, within.y) * vec2<f32>(3.6, 7.0) - vec2<f32>(0.0, 1.0);
    let cell = floor(grid);
    var sign = 0.0;
    if own > 0.66 && cell.x < 2.5 && cell.y >= 0.0 && cell.y < 5.0 {
        let on = step(0.52, chance(cell * vec2<f32>(3.0, 7.0) + stone * 13.0));
        let f = abs(fract(grid) - 0.5);
        sign = on * (1.0 - smoothstep(0.30, 0.44, max(f.x, f.y)));
    }

    var light = pyramid.stone.rgb * (line * (0.20 + 0.32 * swell) + sign * (0.05 + 0.30 * swell * swell)) * (1.0 - 0.5 * k);
    light += pyramid.stone.rgb * (running * (line * 1.3 + 0.05) + rim * (0.35 + 0.5 * running));
    light += pyramid.stone.rgb * (foot + corners * 0.35) * smoothstep(0.0, 0.25, pyramid.comes.y) * (1.0 - smoothstep(0.0, 1.0, t - pyramid.when.x)) * 0.8;

    // Where the beam of the eye falls.
    let from_eye = normalize(vec3<f32>(p.x, 0.0, p.y) - pyramid.eye.xyz);
    let level = normalize(pyramid.way.xz);
    let aims = dot(normalize(from_eye.xz + vec2<f32>(1e-5)), level);
    light += pyramid.gaze.rgb * pyramid.goes.z * pow(max(aims, 0.0), 60.0) * smoothstep(0.2, 1.0, length(p) / half) * 0.16;

    // The wave as it bursts: square, as the pyramid was, and slowing.
    let since = t - pyramid.when.x - 0.05;
    if since > 0.0 {
        let ran = half * (0.85 + 2.6 * (1.0 - exp(-1.5 * since)));
        let wave = gauss((square - ran) / (0.0025 + 0.006 * since)) * exp(-1.3 * since);
        let after = smoothstep(ran, ran - half * 0.8, square) * exp(-1.6 * since);
        light += pyramid.stone.rgb * (wave * (0.9 + 1.2 * line) + after * (0.10 + 0.6 * line + 0.8 * sign));
    }

    // Dark stone under it all, a little worn.
    let worn = noise(vec3<f32>(p * 14.0, 0.3)) * 0.6 + noise(vec3<f32>(p.yx * 47.0, 0.7)) * 0.4;
    let hides = there * (0.80 + 0.12 * worn);
    let dark = vec3<f32>(0.0016, 0.0034, 0.0022) * (0.5 + worn);
    if hides <= 0.002 {
        discard;
    }
    return vec4<f32>(dark * hides + light * there, hides);
}
