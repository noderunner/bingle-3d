// What wells up out of the rock round a piece that sleeps under it (`slumber.rs`): black, wet and without a
// shape of its own, it stands up out of a pool, runs down itself and grows again, and opens eyes where it
// likes. It leans in to what awakens, is blown flat by its breath, and bows. One mesh of a sheet for each, whose
// shape is worked out here.
//
// A corner is how far round its sheet it is and how far up (0 to 1 each), and which of them it is of.

import bevy_pbr::render::{
    forward_io::{Vertex, decompress_vertex},
    view_transformations::position_world_to_clip,
    mesh_types::MESH_FLAGS_SHADOW_RECEIVER_BIT,
    mesh_view_bindings::view,
    pbr_functions::apply_pbr_lighting,
    pbr_types::pbr_input_new,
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

struct Skin {
    @builtin(position) position: vec4<f32>,
    @location(0) at: vec3<f32>,
    @location(1) normal: vec3<f32>,
    // How far round it is and how far up, and which it is of.
    @location(2) own: vec3<f32>,
}

// How far up its sheet the pool it stands in ends.
const POOL: f32 = 0.26;

fn hash(n: f32, k: f32) -> f32 {
    return fract(sin(n * 91.345 + k * 47.853) * 43758.547);
}

// Where the skin of the `which`th is, so far round it and so far up, from the foot of what awakens.
fn skin(which: i32, round: f32, up: f32) -> vec3<f32> {
    let spot = slumber.spots[which];
    let is = slumber.oozes[which];
    let one = f32(which);
    let t = slumber.foot.w;
    let grown = is.x;
    let thick = spot.z * (0.45 + 0.55 * grown);
    let high = spot.w * grown * is.z;
    let a = TAU * round;
    let out_way = vec2<f32>(cos(a), sin(a));
    // Its pool, lobed and creeping; its body, thinner in the middle; its head, which closes over it.
    var r = 0.0;
    var y = 0.0;
    var spine = 0.0;
    if up < POOL {
        let q = up / POOL;
        let lobes = noise(vec3<f32>(out_way * 0.30 + one * 0.37, t * 0.020)) - 0.45;
        r = mix(1.75 + 1.7 * lobes, 0.80, pow(q, 0.62)) * (0.15 + 0.85 * smoothstep(0.0, 0.4, grown));
        y = 0.14 * q * q + 0.012 * sin(3.14159 * min(q * 2.0, 1.0));
    } else {
        let p = (up - POOL) / (1.0 - POOL);
        spine = p;
        // Its height is even along its body, and its head is round.
        let neck = 0.80 - 0.34 * smoothstep(0.0, 0.50, p) + 0.20 * smoothstep(0.45, 0.76, p);
        r = neck * sqrt(max(1.0 - pow(smoothstep(0.70, 1.0, p), 2.0), 0.0));
        y = 0.14 + 0.86 * (p + 0.10 * sin(3.14159 * p));
        // What runs down it.
        let runs = noise(vec3<f32>(out_way.x * 0.45 + one * 0.21, p * 0.55 + t * 0.085, out_way.y * 0.45));
        let slow = noise(vec3<f32>(out_way.x * 0.20, p * 0.30 - t * 0.04, out_way.y * 0.20 + one * 0.43));
        r *= 1.0 + (0.85 * (runs - 0.45) + 0.55 * (slow - 0.45)) * (1.0 - 0.45 * smoothstep(0.75, 1.0, p));
    }
    // It leans in or away, and sways; bent far over it comes down lower.
    let to_it = -spot.xy / max(length(spot.xy), 1e-5);
    let aside = vec2<f32>(-to_it.y, to_it.x);
    let bent = is.y + 0.06 * sin(t * (0.9 + 0.5 * hash(one, 1.0)) + one * 2.1);
    let sways = 0.11 * sin(t * (0.7 + 0.4 * hash(one, 2.0)) + one * 1.3);
    let curve = spine * spine * (1.25 - 0.25 * spine);
    let over = (to_it * bent + aside * sways) * curve * high;
    let sinks = 1.0 - 0.42 * min(bent * bent, 1.0) * curve;
    let at = spot.xy + out_way * r * thick + over;
    return vec3<f32>(at.x, y * high * sinks + 0.0012 * grown - 0.004 * (1.0 - smoothstep(0.0, 0.06, up)), at.y);
}

@vertex
fn vertex(vertex_in: Vertex) -> Skin {
    var out: Skin;
    let vertex = decompress_vertex(vertex_in, vertex_in.instance_index);
    let which = i32(vertex.position.z + 0.5);
    let round = vertex.position.x;
    let up = vertex.position.y;
    let at = skin(which, round, up);
    let step_up = select(0.012, -0.012, up > 0.5);
    let along = skin(which, round + 0.012, up) - skin(which, round - 0.012, up);
    let climbs = (skin(which, round, up + step_up) - at) * sign(step_up);
    var normal = cross(climbs, along);
    if up > 0.985 || length(normal) < 1e-12 {
        let is = slumber.oozes[which];
        let to_it = -slumber.spots[which].xy / max(length(slumber.spots[which].xy), 1e-5);
        normal = vec3<f32>(to_it.x * is.y, 1.0, to_it.y * is.y);
    }
    out.normal = normalize(normal);
    out.position = position_world_to_clip(slumber.foot.xyz + at);
    if slumber.oozes[which].x < 0.004 || slumber.spots[which].z < 1e-5 {
        out.position = vec4<f32>(0.0, 0.0, -1.0, 0.0);
    }
    out.at = at;
    out.own = vec3<f32>(round, up, f32(which));
    return out;
}

@fragment
fn fragment(in: Skin) -> @location(0) vec4<f32> {
    let at = in.at;
    let t = slumber.foot.w;
    let which = i32(in.own.z + 0.5);
    let one = in.own.z;
    let spot = slumber.spots[which];
    let is = slumber.oozes[which];
    // It keeps to the area.
    let there = max(smoothstep(0.0002, 0.0015, inside_area(at.xz)), smoothstep(slumber.keeps.z, slumber.keeps.z + 0.01, at.y));
    if there < 0.02 {
        discard;
    }
    let light = slumber.light.rgb;
    let ripples = vec3<f32>(noise(at * 26.0 + vec3<f32>(0.0, t * 0.10, one)), noise(at * 26.0 + vec3<f32>(0.4, t * 0.10, one)), noise(at * 26.0 + vec3<f32>(0.8, t * 0.10, one))) - 0.5;
    let normal = normalize(normalize(in.normal) + ripples * 0.45);
    let world = slumber.foot.xyz + at;
    let eye = normalize(view.world_position - world);
    var input = pbr_input_new();
    input.flags = MESH_FLAGS_SHADOW_RECEIVER_BIT;
    input.frag_coord = in.position;
    input.world_position = vec4<f32>(world, 1.0);
    input.world_normal = normalize(in.normal);
    input.N = normal;
    input.V = eye;
    input.material.base_color = vec4<f32>(0.006, 0.0055, 0.008, 1.0);
    input.material.perceptual_roughness = 0.16;
    input.material.reflectance = vec3<f32>(0.42);
    var color = apply_pbr_lighting(input).rgb * vec3<f32>(0.62, 0.72, 0.95);
    // What it shines with: the burning ground below, the cold light above, and what awakens beside it.
    let back = reflect(-eye, normal);
    let edge = pow(1.0 - clamp(dot(normal, eye), 0.0, 1.0), 3.0);
    let from_below = smoothstep(0.15, -0.75, back.y);
    let from_above = smoothstep(0.55, 0.95, back.y);
    let to_it = normalize(vec3<f32>(0.0, slumber.size.y * 0.5, 0.0) - at);
    let beside = pow(clamp(dot(back, to_it), 0.0, 1.0), 6.0);
    let glow = slumber.goes.x;
    color += light * (0.13 * glow * from_below * (0.25 + edge) + 0.30 * slumber.goes.y * beside);
    color += vec3<f32>(0.40, 0.52, 0.72) * (0.13 * from_above + 0.18 * edge * smoothstep(-0.2, 0.5, back.y) * smoothstep(0.02, 0.16, at.y / max(spot.w, 1e-4))) * (0.35 + 0.65 * is.x) * (1.0 - 0.8 * slumber.now.w);
    // Its eyes: three, each with a lid of its own, which open where they like about its head.
    let head = (in.own.y - POOL) / (1.0 - POOL);
    for (var i = 0; i < 3; i++) {
        let n = f32(i);
        let own = one * 3.0 + n;
        let round = fract((n + 0.30 * hash(own, 3.0)) / 3.0 + 0.17 * one + 0.012 * sin(t * 0.6 + own * 2.0));
        let up = 0.70 + 0.13 * hash(own, 4.0) + 0.010 * sin(t * 0.8 + own);
        let size = 0.75 + 0.55 * hash(own, 5.0);
        var p = vec2<f32>(fract(in.own.x - round + 0.5) - 0.5, head - up);
        p = p * vec2<f32>(TAU * 0.62 * spot.z, spot.w * 0.92) / (spot.z * 0.40 * size);
        let blinks = 1.0 - smoothstep(0.93, 0.97, sin(t * (0.55 + 0.4 * hash(own, 6.0)) + own * 5.0));
        let open = is.w * blinks;
        let lid = (1.0 - p.x * p.x) * 0.62 * open;
        let within = smoothstep(0.0, 0.14, lid - abs(p.y)) * step(abs(p.x), 1.0);
        let slit = 1.0 - smoothstep(0.05, 0.15, abs(p.x) + 0.10 * p.y * p.y);
        let ball = slumber.gaze.rgb * (1.25 - 0.75 * length(p)) * (0.85 + 0.35 * noise(vec3<f32>(p * 0.6, own)));
        color = mix(color, ball * (1.0 - 0.95 * slit) * 1.35, within);
        // And a dim light about each.
        color += slumber.gaze.rgb * 0.05 * exp(-dot(p, p) * 0.9) * open * (1.0 - within);
    }
    let seen = there * smoothstep(0.0, 0.03, is.x);
    return vec4<f32>(color * seen, seen);
}
