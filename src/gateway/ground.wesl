// The ground a gateway opens on (`gateway.rs`): it goes dark, and a lock is drawn on it in lines of light:
// rounds, a star of seven points through them, the spokes between, and a keyhole in the middle; within the
// lock the ground itself goes, and there are stars under it; as the ball bursts a wave of colors runs out;
// and the lines go out again from the outline in.

import bevy_pbr::render::forward_io::VertexOutput;
import bevy_pbr::render::mesh_view_bindings::view;

struct Gateway {
    // Where the foot of what awakens is in the world, and the clock in seconds.
    foot: vec4<f32>,
    // How far it reaches and how tall it is, how far the ball reaches when it is full, and how far the lock
    // does on the ground.
    size: vec4<f32>,
    // How high the key's tip is, how far it is turned, how much of it is seen, and how long it is.
    key: vec4<f32>,
    // How high the ball's middle is and how far it reaches now, how far its skin has gone, and how far the
    // globes in it have come (the last two 0 to 1).
    ball: vec4<f32>,
    // The light of the lines, the burst's light, how far what is on the ground has gone out again, and what
    // is left of all of it (each 0 to 1).
    goes: vec4<f32>,
    // When its skin bursts, when the key turns, when the gateway opens, and which way the rings' marks are in
    // line (radians).
    when: vec4<f32>,
    // The light of the lock, and the color of the sky in the ball, linear.
    light: vec4<f32>,
    sky: vec4<f32>,
    // Where the first corner (x, z) of the area's distances is from the foot, and how far they reach.
    lies: vec4<f32>,
    // How deep in the area any place is, how far its farthest corner is from the foot, and how high over
    // that the air is clear of what stands beside it.
    keeps: vec4<f32>,
    // Of each ring: how far it is turned and tilted, how high its middle is, and how far it reaches.
    rings: array<vec4<f32>, 5>,
    // And which way the axis lies it tilts about, half how wide it is, how much of it is there, and how much
    // is seen.
    ways: array<vec4<f32>, 5>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> gateway: Gateway;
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
    let at = (p - gateway.lies.xy) / gateway.lies.zw;
    return textureSampleLevel(inside_texture, inside_sampler, at, 0.0).r * gateway.keeps.x;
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

// The colors of a film so thick, as of oil on dark water: rose, violet and teal.
fn film(thick: f32) -> vec3<f32> {
    return vec3<f32>(0.50, 0.30, 0.66) + vec3<f32>(0.44, 0.30, 0.30) * cos(TAU * (thick * vec3<f32>(1.0, 1.08, 0.74) + vec3<f32>(0.02, 0.46, 0.20)));
}

fn gauss(x: f32) -> f32 {
    return exp(-x * x);
}

// The stars under the ground at one depth.
fn stars(p: vec2<f32>, many: f32, own: f32) -> f32 {
    let q = p * many;
    let cell = vec3<f32>(floor(q), own);
    let lit = hash(cell);
    let at = 0.25 + 0.5 * vec2<f32>(hash(cell + vec3<f32>(0.0, 0.0, 7.0)), hash(cell + vec3<f32>(0.0, 0.0, 13.0)));
    let pixel = length(fwidth(q));
    let r = 0.05 + 0.05 * lit;
    let seen = max(r, pixel * 0.6);
    return step(0.70, lit) * (1.0 - smoothstep(seen * 0.3, seen * 1.2, length(fract(q) - at))) * min(1.0, r * r / (seen * seen));
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let p = in.world_position.xz - gateway.foot.xz;
    // It ends at the area's outline, whose own line is left.
    let depth = inside_area(p);
    let ends = smoothstep(0.0003, 0.0012, depth);
    if ends <= 0.0 {
        discard;
    }
    let t = gateway.foot.w;
    let left = gateway.goes.w;
    let seal = gateway.size.w;
    let tall = gateway.size.y;
    let light = gateway.light.rgb;
    let sky = gateway.sky.rgb;
    let r = length(p);
    let a = atan2(p.y, p.x) - gateway.when.w;
    // How near the outline it is, against how deep in the area any place is: 1 on it.
    let k = 1.0 - clamp(depth / max(gateway.keeps.x * 0.9, 1e-3), 0.0, 1.0);

    // It is there from the middle out, and goes from the outline in.
    let came = smoothstep(0.0, 0.35, smoothstep(0.0, 1.9, t) * 1.5 - 0.15 - r / max(gateway.keeps.y, seal) - 0.12 * noise(vec3<f32>(p * 9.0, 0.2)));
    let goes = mix(1.35, -0.4, gateway.goes.z);
    let stays = 1.0 - smoothstep(0.0, 0.18, k - goes);
    let there = came * stays * ends * left;

    // The rounds between the rings, each drawn round in its turn.
    var lines = 0.0;
    for (var i = 0; i < 6; i++) {
        let round = seal * (0.28 + 0.16 * f32(i));
        let drawn = smoothstep(0.0, 1.0, (t - 0.2 - 0.15 * f32(i)) / 1.2);
        let along = abs(fract(a / TAU + 0.21 * f32(i)) - 0.5) * 2.0;
        lines += (gauss((r - round) / 0.00030) + 0.22 * gauss((r - round) / 0.0013)) * step(along, drawn) * select(0.55, 1.0, i == 5);
    }
    // A star of seven points, each joined to the third from it.
    let turn = -0.05 * t;
    for (var i = 0; i < 7; i++) {
        let one = TAU * f32(i) / 7.0 + turn;
        let other = one + TAU * 3.0 / 7.0;
        let from_there = vec2<f32>(cos(one), sin(one)) * seal * 0.92;
        let to_there = vec2<f32>(cos(other), sin(other)) * seal * 0.92;
        let way = to_there - from_there;
        let f = clamp(dot(p - from_there, way) / dot(way, way), 0.0, 1.0);
        let drawn = smoothstep(0.0, 1.0, (t - 0.7 - 0.10 * f32(i)) / 0.9);
        let off = length(p - from_there - way * f);
        lines += (gauss(off / 0.00026) + 0.20 * gauss(off / 0.0011)) * step(f, drawn) * 0.8;
    }
    // Spokes, short and long, about the outmost round, and out from it to the outline.
    let many = 84.0;
    let spoke = abs(fract(a / TAU * many + 0.5) - 0.5) / many * TAU * r;
    let which = floor(a / TAU * many + 0.5);
    let sixth = abs(fract(which / 6.0 + 0.01) - 0.01) < 0.05;
    let reaches = seal * select(1.13, 1.22, sixth);
    let ticks = gauss(spoke / 0.00026) * smoothstep(seal * 1.085, seal * 1.09, r) * (1.0 - smoothstep(reaches - 0.0004, reaches, r)) * smoothstep(1.2, 1.9, t);
    let rays = gauss(spoke / 0.0005) * select(0.0, 1.0, sixth) * smoothstep(seal * 1.25, seal * 1.35, r) * exp(-(r - seal * 1.25) / (seal * 0.7)) * smoothstep(1.4, 2.2, t);
    // The area's own outline.
    let rim = gauss((depth - 0.0013) / 0.0006) + 0.35 * gauss((depth - 0.0013) / 0.0020);
    let running = gauss((t - 1.4) / 0.6);

    // The ground within the lock goes: stars at three depths under it.
    let falls = smoothstep(gateway.when.y + 0.2, gateway.when.y + 1.6, t) * (1.0 - smoothstep(0.90, 1.02, r / (seal * 1.0)));
    let sees = normalize(in.world_position.xyz - view.world_position);
    let run = sees.xz / max(-sees.y, 0.25);
    var under = vec3<f32>(0.0);
    for (var i = 1; i < 4; i++) {
        let deep = tall * 0.35 * f32(i);
        let q = p + run * deep;
        let cloud = smoothstep(0.45, 0.85, noise(vec3<f32>(q * 5.5 / f32(i) + 0.3 * f32(i), 0.015 * t)));
        under += (mix(sky, film(cloud * 1.3 + 0.2 * f32(i)), 0.35) * cloud * cloud * 0.16 + vec3<f32>(0.9, 0.9, 1.0) * stars(q, 210.0 / f32(i), f32(i)) * 0.8) / f32(i);
    }

    // The keyhole: a round and a slot under it, dark, with light coming up in it as the key turns.
    let q = vec2<f32>(p.x * cos(gateway.when.w) + p.y * sin(gateway.when.w), p.y * cos(gateway.when.w) - p.x * sin(gateway.when.w));
    let size = seal * 0.13;
    let slot = max(abs(q.y) - size * (0.22 + 0.22 * q.x / (size * 1.9)), max(-q.x, q.x - size * 1.9));
    let hole = min(length(q) - size * 0.62, slot);
    let opened = smoothstep(gateway.when.y + 0.1, gateway.when.y + 0.8, t);
    let bright = (gauss(hole / 0.0004) + 0.4 * gauss(max(hole, 0.0) / 0.0018)) * smoothstep(0.4, 1.0, t);
    let in_hole = 1.0 - smoothstep(-0.0003, 0.0003, hole);

    let breathes = 0.72 + 0.28 * sin(r / seal * 6.0 - t * 2.4);
    let burns = gateway.goes.x * (1.0 + 0.9 * opened);
    var color = light * (lines * breathes * 0.85 + ticks * 0.7 + rays * 0.45) * burns * (1.0 - 0.45 * k);
    color += light * (rim * (0.30 + 0.5 * running)) * gateway.goes.x;
    color += light * bright * burns + (light * 1.4 + sky) * in_hole * opened * 1.2;
    color += under * falls;
    // The ball's own light on the ground about it.
    let ball = gateway.ball.y;
    let glow = exp(-max(r - ball * 0.4, 0.0) / (gateway.size.z * 0.42)) * smoothstep(0.0, 0.3, ball / gateway.size.z) * (1.0 - smoothstep(0.2, 1.0, gateway.ball.z));
    let caustics = pow(1.0 - abs(2.0 * noise(vec3<f32>(p * 13.0, t * 0.10)) - 1.0), 7.0);
    color += (sky * (0.16 + 0.9 * caustics) + film(r * 26.0 - t * 0.4) * 0.10 * caustics) * glow * 0.75;

    // The wave as it bursts, of every color, slowing.
    let since = t - gateway.when.x - 0.45;
    if since > 0.0 {
        let ran = gateway.size.z * (0.45 + 2.3 * (1.0 - exp(-1.3 * since)));
        let wide = 0.0013 + 0.0030 * since;
        let wave = gauss((r - ran) / wide) * exp(-1.1 * since);
        let after = smoothstep(ran, ran - gateway.size.z * 1.2, r) * smoothstep(ran - gateway.size.z * 1.4, ran, r) * exp(-1.3 * since);
        color += (light * 1.5 + film((r - ran) / wide * 0.25 + 0.1) * 0.6) * wave + (sky * 0.8 + film(r * 24.0 - since) * 0.4) * caustics * after * 1.1;
    }

    // Dark over it all, a little worn, and darker where the ground is gone.
    let worn = noise(vec3<f32>(p * 14.0, 0.3)) * 0.6 + noise(vec3<f32>(p.yx * 47.0, 0.7)) * 0.4;
    let hides = there * mix(0.90 + 0.07 * worn, 0.985, max(falls, in_hole));
    let dark = mix(vec3<f32>(0.0034, 0.0026, 0.0062) * (0.5 + worn), vec3<f32>(0.0010, 0.0008, 0.0028), falls);
    if hides <= 0.002 {
        discard;
    }
    return vec4<f32>(dark * hides + color * there, hides);
}
