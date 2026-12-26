// The blocks of a pyramid of light something awakens within (`pyramid.rs`): each rises out of the ground and
// locks into its course, a light running round it as it does; signs burn in some; they are clouded glass,
// seen through to what is within, and light from there falls on them; they crack, and burst, each into the
// shards its triangles are, which fly out turning, are slowed by the air, and go up as embers.
//
// A corner's position is where it is on a pyramid that reaches 1 to each side and is 1 high; its normal which
// way its wall faces, level; its first texture coordinates how far in from its block's side it is, as a share
// of how far its shard goes in, and how far that is; its second which course it is in (0 to 1) and how late in
// that it comes (0 to 1); its tangent the middle of its block and a number of the block's own; its color the
// middle of its shard and a number of the shard's own.

import bevy_pbr::render::{
    forward_io::{Vertex, decompress_vertex},
    view_transformations::position_world_to_clip,
    mesh_view_bindings::view,
};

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

struct Block {
    @builtin(position) position: vec4<f32>,
    // From the foot, and how much of it is seen.
    @location(0) at: vec4<f32>,
    @location(1) normal: vec3<f32>,
    // How far in from the block's side, and how far the shard goes in.
    @location(2) side: vec2<f32>,
    // Where on the wall it is from the block's middle, as the pyramid was made.
    @location(3) on: vec2<f32>,
    // Where on the pyramid it is, as it was made.
    @location(4) made: vec3<f32>,
    // A number of the block's own, one of the shard's, how long ago the block locked and how long ago the
    // shard flew (seconds, less than nothing before).
    @location(5) @interpolate(flat) own: vec4<f32>,
}

fn turned(p: vec3<f32>, about: vec3<f32>, by: f32) -> vec3<f32> {
    let c = cos(by);
    return p * c + cross(about, p) * sin(by) + about * dot(about, p) * (1.0 - c);
}

// A place of the pyramid as it stands: as large as it is, and turned as it is.
fn standing(p: vec3<f32>) -> vec3<f32> {
    let c = cos(pyramid.when.w);
    let s = sin(pyramid.when.w);
    let q = p * pyramid.size.zwz;
    return vec3<f32>(q.x * c - q.z * s, q.y, q.x * s + q.z * c);
}

@vertex
fn vertex(vertex_in: Vertex) -> Block {
    var out: Block;
    let vertex = decompress_vertex(vertex_in, vertex_in.instance_index);
    var block = vec4<f32>(0.0);
    var shard = vec4<f32>(0.0);
@if(VERTEX_TANGENTS)
    block = vertex.tangent;
@if(VERTEX_COLORS)
    shard = vertex.color;
    let t = pyramid.foot.w;
    let half = pyramid.size.z;
    let high = pyramid.size.w;
    let made = vertex.position;
    let wall = vertex.normal;

    let place = standing(made);
    let middle = standing(block.xyz);
    let heart = standing(shard.xyz);
    let out_of = standing(wall) / half;
    // Square to its wall.
    var normal = normalize(out_of * high + vec3<f32>(0.0, half, 0.0));

    // It comes up out of the ground a way out from its wall, turning, and settles into its course.
    let starts = vertex.uv_b.x * 0.76 + vertex.uv_b.y * 0.12;
    let k = clamp((pyramid.comes.y - starts) / 0.12, 0.0, 1.0);
    let short = 1.0 - k;
    let comes = 1.0 - short * short * short;
    var at = middle + turned(place - middle, vec3<f32>(0.0, 1.0, 0.0), short * short * (1.4 + block.w)) * mix(0.35, 1.0, comes);
    at.y -= middle.y * short * short;
    at += out_of * half * (0.55 * short * short);
    normal = turned(normal, vec3<f32>(0.0, 1.0, 0.0), short * short * (1.4 + block.w));

    // Cracked, it strains outward.
    let strains = pyramid.comes.z * pyramid.comes.z;
    at += (out_of * 0.6 + vec3<f32>(0.0, 0.2, 0.0)) * half * 0.035 * strains * (shard.w - 0.2);

    // And it bursts, first by the eye.
    let from_eye = distance(heart, pyramid.eye.xyz) / high;
    let since = t - pyramid.when.x - 0.10 * from_eye - 0.10 * shard.w;
    let s = max(since, 0.0);
    let who = fract(shard.w * 37.7);
    let which = fract(shard.w * 91.3);
    let lives = 0.9 + 1.3 * who;
    let size = 1.0 - smoothstep(0.25, 1.0, s / lives);
    if since > 0.0 {
        let slowed = (1.0 - exp(-2.7 * s)) / 2.7;
        let up = vec3<f32>(0.0, 1.0, 0.0);
        let way = normalize(out_of * (0.8 + which) + up * (0.2 + 0.9 * who) + cross(out_of, up) * (shard.w - 0.5) * 1.6);
        let about = normalize(vec3<f32>(who - 0.5, shard.w - 0.4, which - 0.5) + vec3<f32>(0.01));
        let spins = (2.0 + 7.0 * which) * (1.0 - exp(-1.2 * s)) * 1.6;
        at = heart + turned(at - heart, about, spins) * size + way * pyramid.size.y * (0.9 + 1.9 * who) * slowed
            + up * 0.012 * s * s;
        normal = turned(normal, about, spins);
    }

    let world = pyramid.foot.xyz + at;
    out.position = position_world_to_clip(world);
    out.at = vec4<f32>(at, smoothstep(0.0, 0.35, k) * size * pyramid.goes.w);
    out.normal = normal;
    out.side = vertex.uv;
    let along = vec3<f32>(-wall.z, 0.0, wall.x);
    out.on = vec2<f32>(dot(made - block.xyz, along), made.y - block.y);
    out.made = made;
    out.own = vec4<f32>(block.w, shard.w, (pyramid.comes.y - starts - 0.12) * pyramid.when.y, since);
    if out.at.w <= 0.002 {
        out.position = vec4<f32>(0.0, 0.0, -1.0, 0.0);
    }
    return out;
}

fn chance(p: vec2<f32>) -> f32 {
    let q = fract(p * vec2<f32>(0.1031, 0.1030));
    let r = q + dot(q, q.yx + 33.33);
    return fract((r.x + r.y) * r.x);
}

@fragment
fn fragment(in: Block) -> @location(0) vec4<f32> {
    let reach = pyramid.size.x;
    // Low down none is past the outline of the area.
    let keeps = max(
        smoothstep(0.0, 0.0035, inside_area(in.at.xz)),
        smoothstep(pyramid.keeps.z, pyramid.keeps.z + reach * 0.2, in.at.y)
    );
    let seen = in.at.w * keeps;
    if seen <= 0.002 {
        discard;
    }
    let t = pyramid.foot.w;
    let to_eye = normalize(view.world_position - (pyramid.foot.xyz + in.at.xyz));
    let normal = normalize(in.normal);
    let facing = abs(dot(normal, to_eye));
    let rim = pow(1.0 - facing, 2.0);
    let stone = pyramid.stone.rgb;
    let white = vec3<f32>(dot(stone, vec3<f32>(0.4)));
    let flies = smoothstep(0.0, 0.12, in.own.w);

    // The joints: light in them, brighter as a block locks and then a slow swell going up the walls.
    let off = in.side.x * in.side.y;
    let soft = max(fwidth(off), 1e-4);
    let thin = 1.0 - smoothstep(0.004, 0.004 + soft * 1.5, off);
    let wide = exp(-off * 32.0);
    let locks = exp(-max(in.own.z, 0.0) * 3.2) * step(0.0, in.own.z + 0.05);
    let swell = pow(0.5 + 0.5 * sin(in.made.y * 7.0 - t * 2.4), 3.0);
    var light = (stone + white * 0.35 * swell) * (thin * (0.16 + 0.62 * swell) + wide * (0.035 + 0.12 * swell)) * (1.0 - 0.6 * flies);
    light += (stone + white * 0.5) * locks * (thin * 1.1 + wide * 0.45 + 0.04);

    // Clouded glass: lighter at its edges, the light within caught in the clouds of it.
    let clouds = noise(in.made * vec3<f32>(1.1, 1.6, 1.1) + vec3<f32>(0.0, -t * 0.03, in.own.x));
    let fine = noise(in.made * 4.3 + in.own.x);
    let glows = pyramid.goes.x;
    // Banded as malachite is, each block cut from the stone another way.
    let grain = in.made.y * (9.0 + 5.0 * in.own.x) + in.on.x * (in.own.x - 0.5) * 22.0 + clouds * 5.0 + in.own.x * 40.0;
    let bands = smoothstep(-0.15, 0.35, sin(grain * 2.0) * 0.6 + sin(grain * 5.3) * 0.4);
    // It clears as the eye within opens.
    let clears = pyramid.goes.y;
    light += stone * (0.012 + 0.030 * bands + 0.07 * clouds * clouds * glows + rim * (0.05 + 0.12 * glows) + 0.03 * fine * in.own.x) * (1.0 - 0.35 * clears);

    // A sign in one of three, lit as the swell goes by.
    if in.own.x > 0.64 && flies < 0.5 {
        let grid = vec2<f32>(abs(in.on.x) * 38.0, in.on.y * 62.0 + 2.5);
        let cell = floor(grid);
        if cell.x < 2.5 && cell.y >= 0.0 && cell.y < 5.0 {
            let on = step(0.5, chance(cell * vec2<f32>(3.0, 7.0) + in.own.x * 911.0));
            let f = abs(fract(grid) - 0.5);
            let drawn = on * (1.0 - smoothstep(0.28, 0.46, max(f.x, f.y)));
            light += (stone + white * 0.3) * drawn * (0.10 + 0.70 * swell) * step(0.0, in.own.z);
        }
    }

    // What the eye sees is lit by it: where the beam crosses a wall, and round the eye itself.
    let from_eye = in.at.xyz - pyramid.eye.xyz;
    let away = length(from_eye);
    let aims = max(dot(from_eye / max(away, 1e-4), pyramid.way.xyz), 0.0);
    let beam = pyramid.goes.z * (1.0 - flies);
    light += pyramid.gaze.rgb * beam * (pow(aims, 70.0) * (0.55 + 0.6 * clouds) + pow(aims, 9.0) * 0.08);
    light += pyramid.gaze.rgb * pyramid.goes.y * exp(-away / (pyramid.size.y * 0.22)) * 0.16;

    // Cracks, running out from where it looks, the light within in them.
    let cracked = pyramid.comes.z;
    if cracked > 0.0 {
        let n = abs(noise(in.made * 1.7 + 0.21) - 0.5) * 2.0;
        let m = abs(noise(in.made * 3.9 + 0.57) - 0.5) * 2.0;
        let lines = pow(max(1.0 - n, 0.0), 24.0) + 0.6 * pow(max(1.0 - m, 0.0), 20.0);
        let ran = smoothstep(0.0, 0.25, cracked * 1.6 - away / (pyramid.size.w * 0.85));
        light += (stone * 1.2 + white) * lines * ran * (0.8 + 0.8 * cracked) * (1.0 - 0.85 * flies);
        // Every shard comes loose from the next.
        let loose = smoothstep(0.55, 1.0, cracked) * (1.0 - flies);
        light += stone * loose * (0.04 + 0.10 * in.own.y);
    }

    // Flying it burns: bright, then an ember.
    if in.own.w > 0.0 {
        let hot = exp(-in.own.w * 2.6);
        light += (stone * 1.1 + white * 0.9) * hot * (0.35 + 0.5 * thin);
        light += stone * 0.16 * (1.0 - hot) * (0.5 + 0.5 * in.own.y);
        // It glitters as it turns: now an edge of dark glass, now all of the light in it.
        light *= 0.30 + 0.35 * facing + 1.9 * pow(facing, 14.0);
    }
    let hides = clamp(mix(0.64, 0.17, clears) + 0.14 * bands * (1.0 - 0.6 * clears) + 0.20 * rim, 0.0, 0.85) * mix(1.0, 0.75, flies);
    let glass = stone * vec3<f32>(0.010, 0.020, 0.016) * (0.6 + 0.8 * bands);
    return vec4<f32>((light + glass * hides) * seen, hides * seen);
}
