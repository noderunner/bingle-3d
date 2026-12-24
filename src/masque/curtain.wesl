// The curtain of the stage a masque is played on (`masque.rs`): two halves and a valance over them, of
// one old cloth hung in folds, which part to its sides, the top of them first, and close again. It is
// tattered at its hem and eaten through, and what is behind it shows. Lit from under by the
// footlights, and through its folds by what is behind it.
//
// A vertex's first texture coordinates are how far along its half from its own edge and how far up it
// is; its second, which half (-1, 1; the valance 0).

import bevy_pbr::render::{
    forward_io::{Vertex, decompress_vertex},
    view_transformations::position_world_to_clip,
    mesh_view_bindings::view,
};

struct Masque {
    // Where the foot of what awakens is in the world, and the clock in seconds.
    foot: vec4<f32>,
    // How far it reaches and how tall it is, on the stage, and when the sign burns.
    size: vec4<f32>,
    // The way the stage is turned (x, z), how tall what awakens is by itself, and how much of the
    // boards is laid.
    front: vec4<f32>,
    // The opening the curtain hangs in: half how wide, how high, how far behind the foot; and how
    // far up the stage is.
    opening: vec4<f32>,
    // How far the curtain is parted, how far the trap is open, how much smoke there is, and what is
    // left of all of it.
    comes: vec4<f32>,
    // How bright the footlights are, the beams, the sign and the eyes.
    light: vec4<f32>,
    // The curtain's cloth, linear, and how bright the light is that what awakens grows in.
    cloth: vec4<f32>,
    // The sign's light, linear, and how far it reaches.
    sign: vec4<f32>,
    // Where the eyes of what awakens are from its foot (0 for the fourth: none).
    eyes: array<vec4<f32>, 2>,
    // Where the first corner (x, z) of its area's distances is from its foot, and how far they reach.
    lies: vec4<f32>,
    // How deep in the area any place of it lies, how far from the foot the farthest is, and how high over
    // that the air is clear of what stands beside it, in metres.
    keeps: vec4<f32>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> masque: Masque;
@group(constants::MATERIAL_BIND_GROUP) @binding(1) var noise_texture: texture_3d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(2) var noise_sampler: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(3) var inside_texture: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(4) var inside_sampler: sampler;

// How far a place of the world (x, z) is inside the area it is all kept inside, in metres: 0 outside.
fn inside_area(place: vec2<f32>) -> f32 {
    let at = (place - masque.foot.xz - masque.lies.xy) / masque.lies.zw;
    return textureSampleLevel(inside_texture, inside_sampler, at, 0.0).r * masque.keeps.x;
}

struct Cloth {
    @builtin(position) position: vec4<f32>,
    // Where on the cloth: along it (as it would lie flat) and up it, and which half.
    @location(0) lies: vec3<f32>,
    @location(1) normal: vec3<f32>,
    // Where it is on the stage, in heights of what awakens.
    @location(2) at: vec3<f32>,
}

const TAU: f32 = 6.28318530718;

fn noise(p: vec3<f32>) -> f32 {
    return textureSampleLevel(noise_texture, noise_sampler, p, 0.0).r;
}

// A place of the stage's own frame (x to the right of whoever looks at it, z toward them), from the
// foot in the world's.
fn placed(at: vec3<f32>) -> vec3<f32> {
    let front = masque.front.xy;
    return vec3<f32>(front.y * at.x + front.x * at.z, at.y, -front.x * at.x + front.y * at.z);
}

// Where a point of it hangs, in heights of what awakens.
fn hangs(u: f32, v: f32, side: f32) -> vec3<f32> {
    let t = masque.foot.w;
    let tall = masque.size.y;
    let half = masque.opening.x / tall;
    let high = masque.opening.y / tall;
    let behind = masque.opening.z / tall;
    if abs(side) < 0.5 {
        // The valance: swagged, before the rest.
        let x = (u - 0.5) * 2.0 * half * 1.06;
        let deep = 0.30 + 0.055 * cos(u * TAU * 3.0);
        let folds = 0.022 * sin(u * TAU * 21.0 + 2.0 * sin(u * 17.0)) * (0.35 + 0.65 * (1.0 - v));
        return vec3<f32>(x, high * 1.04 - deep * (1.0 - v), -behind + 0.055 + folds + 0.004 * sin(t * 0.9 + u * 20.0));
    }
    // It is drawn from its top, and what hangs under follows.
    let parted = clamp(masque.comes.x * 1.35 - 0.35 * (1.0 - v) * (1.0 - masque.comes.x) * 2.0, 0.0, 1.0);
    let moving = masque.comes.x * (1.0 - masque.comes.x) * 4.0;
    let span = mix(half * 1.07, half * 0.25, parted);
    // Held back by a cord two fifths up once it is parted.
    let waist = 1.0 - 0.42 * parted * exp(-pow((v - 0.40) / 0.16, 2.0));
    let along = u * span * waist;
    let phase = u * TAU * 11.0 + 1.6 * sin(u * 9.0 + side) + 0.5 * sin(v * 3.0 + side * 2.0);
    let deep = mix(0.020, 0.046, parted) * (0.55 + 0.45 * (1.0 - v)) * waist;
    let sways = 0.012 * sin(t * 1.1 + v * 3.0 + side) * (1.0 - v) + 0.05 * moving * (1.0 - v) * sin(t * 5.0 + u * 6.0 + v * 4.0);
    let x = side * (half * 1.05 - along) + sways * side;
    // Behind where the stage's arch stands; the middle of it, billowing.
    let breath = 0.030 * (1.0 - parted) * sin(v * 3.14159) * (0.5 + 0.5 * sin(t * 0.8 + u * 2.0));
    return vec3<f32>(x, v * high * 1.02 - 0.012, -behind + deep * sin(phase) + 0.012 * side * u + breath);
}

@vertex
fn vertex(vertex_in: Vertex) -> Cloth {
    var out: Cloth;
    let vertex = decompress_vertex(vertex_in, vertex_in.instance_index);
    let tall = masque.size.y;
    let u = vertex.uv.x;
    let v = vertex.uv.y;
    let side = vertex.uv_b.x;
    let at = hangs(u, v, side);
    let e = 0.004;
    let over_u = hangs(u + e, v, side) - at;
    let over_v = hangs(u, v + e, side) - at;
    var normal = normalize(cross(over_u, over_v));
    normal *= select(-1.0, 1.0, normal.z > 0.0);
    let sunk = vec3<f32>(at.x, at.y - (1.0 - masque.opening.w) * 2.2, at.z);
    out.position = position_world_to_clip(masque.foot.xyz + placed(sunk * tall));
    if masque.opening.w <= 0.001 {
        out.position = vec4<f32>(0.0, 0.0, -1.0, 0.0);
    }
    out.lies = vec3<f32>(u, v, side);
    out.normal = normal;
    out.at = at;
    return out;
}

@fragment
fn fragment(in: Cloth) -> @location(0) vec4<f32> {
    // Cut off at the area's outline, where the stage is too wide for it, up to where the air is clear.
    let hung = placed(in.at * masque.size.y);
    if hung.y < masque.keeps.z && inside_area(masque.foot.xz + hung.xz) <= 0.0 {
        discard;
    }
    let u = in.lies.x;
    let v = in.lies.y;
    let side = in.lies.z;
    let valance = abs(side) < 0.5;
    let left = masque.comes.w;
    // The cloth as it lies flat, about as wide as high.
    let flat = vec2<f32>(u * select(1.1, 2.6, valance) + side * 3.1, v * select(1.5, 0.35, valance));
    let great = noise(vec3<f32>(flat * 0.75, 0.21));
    let fine = noise(vec3<f32>(flat * 3.4, 0.63));
    let thread = noise(vec3<f32>(flat.x * 16.0, flat.y * 2.2, 0.4));
    // Its hem hangs in tatters: long ones, between rents; and moth and rot have been at it.
    let torn = noise(vec3<f32>(flat.x * 2.7, 0.1, 0.5)) * 0.6 + noise(vec3<f32>(flat.x * 8.0, 0.4, 0.8)) * 0.4;
    let hem = select(0.24 * smoothstep(0.40, 0.72, torn), 0.75 * smoothstep(0.36, 0.72, torn), valance);
    let holes = smoothstep(0.71, 0.73, great * 0.45 + fine * 0.55 + 0.10 * (1.0 - v));
    let ragged = v - hem + 0.05 * (thread - 0.5);
    if ragged < 0.0 || holes > 0.5 {
        discard;
    }
    let fray = smoothstep(0.045, 0.0, ragged) + smoothstep(0.66, 0.71, great * 0.45 + fine * 0.55 + 0.10 * (1.0 - v));

    let normal = normalize(in.normal);
    let gas = masque.light.x;
    let half = masque.opening.x / masque.size.y;
    // The footlights: from below and before it, all along; brightest a little way up it.
    let to_foot = normalize(vec3<f32>(-0.25 * in.at.x, 0.05 - in.at.y, 0.95));
    let falls = 1.35 / (0.75 + 1.5 * in.at.y * in.at.y);
    let lit = max(dot(normal, to_foot), 0.0);
    // Deep in a fold it is dark, whatever falls on it.
    let fold = smoothstep(0.15, 0.95, normal.z);
    var light = vec3<f32>(1.0, 0.60, 0.26) * gas * falls * lit * (0.25 + 0.75 * fold);
    // The sign burns before it: from the middle of the opening.
    let to_sign = vec3<f32>(0.0, 1.04, -0.30) - in.at;
    let near = 1.0 / (0.30 + 2.6 * dot(to_sign, to_sign));
    light += masque.sign.rgb * masque.light.z * near * (0.25 + 0.75 * max(dot(normal, normalize(to_sign)), 0.0)) * 1.1;
    // What is beyond it, through the cloth where it is thin.
    let thin = (1.0 - fold) * 0.4 + 0.6 * fray;
    light += vec3<f32>(0.70, 0.46, 0.14) * masque.comes.x * thin * 0.20;
    light += 0.012;
    // Its cloth: darker where it is damp, a woven border along its foot and its inner edge.
    var cloth = masque.cloth.rgb * mix(0.42, 1.15, smoothstep(0.30, 0.72, great)) * (0.78 + 0.44 * thread);
    let damp = smoothstep(0.42, 0.0, v + 0.25 * (great - 0.5)) * select(1.0, 0.0, valance);
    cloth = mix(cloth, cloth * vec3<f32>(0.30, 0.27, 0.26), 0.8 * damp);
    let band = select(smoothstep(0.900, 0.905, u) * smoothstep(0.955, 0.950, u), smoothstep(0.70, 0.71, v) * smoothstep(0.80, 0.79, v), valance);
    cloth = mix(cloth, vec3<f32>(0.46, 0.30, 0.055), 0.6 * band * step(0.42, fine));
    // Velvet: its edges turned from the eye are the lighter.
    let sheen = pow(1.0 - abs(normal.z), 2.0) * 0.35;
    var color = cloth * light * (1.0 + sheen);
    color *= 1.0 - 0.6 * smoothstep(0.03, 0.0, ragged);
    // Lost in the dark over it.
    color *= 1.0 - 0.45 * smoothstep(0.55, 1.45, in.at.y) * select(1.0, 0.4, valance);
    return vec4<f32>(color * left, 1.0);
}
