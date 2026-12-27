// What is thrown up and what drifts in the first slime's air (`genesis.rs`): bubbles that come up off it and
// burst, gobs of it thrown up by the stones and by the heap as that is torn open, and specks of light that
// rise off the signs and the slime, and at the last are drawn in to what awoke. One mesh of quads, each placed
// here from numbers of its own and the scene's clock, turned to whoever looks.
//
// A quad's position is three numbers of its own (0 to 1); its first texture coordinates which corner this is
// (0 or 1 each way); its second what kind it is of (`KIND_...`) and a fourth number of its own.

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

struct Mote {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
    // Its light, and how much of it is seen.
    @location(1) @interpolate(flat) lit: vec4<f32>,
    // What kind it is of, two numbers of its own, and how far a bubble has burst.
    @location(2) @interpolate(flat) own: vec4<f32>,
}

const KIND_BUBBLE: f32 = 0.0;
const KIND_GOB: f32 = 1.0;
const KIND_SPECK: f32 = 2.0;

@vertex
fn vertex(vertex_in: Vertex) -> Mote {
    var out: Mote;
    let vertex = decompress_vertex(vertex_in, vertex_in.instance_index);
    let own = vertex.position;
    let kind = vertex.uv_b.x;
    let who = vertex.uv_b.y;
    let corner = vertex.uv * 2.0 - 1.0;
    let t = genesis.foot.w;
    let reach = genesis.size.x;
    let tall = genesis.size.y;
    let far = genesis.keeps.y;
    let flesh = genesis.flesh.rgb;
    let glow = genesis.glow.rgb;
    let slime = genesis.slime.rgb;

    var at = vec3<f32>(0.0);
    var goes = vec3<f32>(0.0);
    var size = 0.0;
    var seen = 0.0;
    var lit = vec3<f32>(0.0);
    var popped = 0.0;
    let a = TAU * own.x;
    if kind < KIND_BUBBLE + 0.5 {
        // Up off the slime, slowly, swaying.
        let beats = t * (0.20 + 0.16 * who) + own.z;
        let k = fract(beats);
        let again = chances(vec2<f32>(own.x * 311.0, floor(beats)));
        let b = TAU * again.x;
        let r = reach * 0.9 + (min(far, reach * 5.0) - reach * 0.9) * sqrt(again.y);
        size = reach * (0.030 + 0.085 * own.y * own.y) * smoothstep(0.0, 0.25, k);
        let up = max(k - 0.22, 0.0);
        at = vec3<f32>(cos(b) * r, size * 0.6 + reach * 0.09 + tall * 0.85 * up * (0.4 + who), sin(b) * r);
        at += vec3<f32>(sin(t * 1.4 + 30.0 * who), 0.0, cos(t * 1.2 + 20.0 * own.y)) * reach * 0.10 * up;
        popped = clamp((k - 0.90) / 0.10, 0.0, 1.0);
        size *= 1.0 + 0.4 * popped;
        seen = smoothstep(0.55, 0.95, genesis.comes.x) * (1.0 - smoothstep(0.0, 0.25, genesis.comes.y)) * smoothstep(0.02, 0.12, k) * (1.0 - popped);
        lit = slime;
    } else if kind < KIND_GOB + 0.5 {
        var start = vec3<f32>(0.0);
        var fast = vec3<f32>(0.0);
        var began = 0.0;
        if own.y < 0.42 {
            // Off a stone as it comes up through it.
            let i = i32(own.z * 6.999);
            let one = genesis.stones[i];
            began = genesis.faces.z + genesis.lates[i].x + 0.10 + 0.55 * who * who;
            start = vec3<f32>(one.x, reach * 0.12, one.z) + vec3<f32>(cos(a), 0.0, sin(a)) * one.w * 0.14;
            fast = vec3<f32>(cos(a), 0.0, sin(a)) * tall * (0.4 + 1.1 * who) + vec3<f32>(0.0, tall * (2.0 + 2.4 * own.x), 0.0);
            size = tall * (0.005 + 0.012 * who * who) * step(0.0001, one.w);
            lit = slime * 0.9;
        } else {
            // Out of the heap.
            began = genesis.size.z + 0.02 + 0.20 * who;
            let up = own.z;
            let way = vec3<f32>(cos(a) * sqrt(1.0 - up * up * 0.8), 0.25 + up, sin(a) * sqrt(1.0 - up * up * 0.8));
            start = vec3<f32>(0.0, tall * 0.45, 0.0) + way * tall * vec3<f32>(0.26, 0.30, 0.26);
            fast = way * tall * (1.2 + 3.0 * who * fract(own.x * 17.0));
            size = tall * (0.0045 + 0.0135 * fract(own.x * 41.0) * who);
            lit = mix(flesh * vec3<f32>(0.62, 0.30, 0.32), slime * 0.9, step(0.62, fract(own.x * 23.0)));
        }
        let s = t - began;
        let falls = tall * 7.5;
        at = start + fast * max(s, 0.0) - vec3<f32>(0.0, falls * 0.5 * s * s, 0.0);
        goes = (fast - vec3<f32>(0.0, falls * s, 0.0)) * 0.018;
        seen = step(0.0, s) * smoothstep(0.0, reach * 0.05, at.y - reach * 0.06);
    } else {
        // A speck of light: up off the slime; at the last down and in.
        let k = fract(t * (0.10 + 0.10 * who) + own.z);
        let b = a + 0.5 * k + 0.05 * t;
        let r = reach * (0.8 + 3.2 * own.y);
        at = vec3<f32>(cos(b) * r, reach * 0.1 + tall * (0.15 + 1.5 * who) * k, sin(b) * r);
        at += vec3<f32>(sin(t * 0.9 + 40.0 * who), 0.0, cos(t * 0.8 + 31.0 * own.y)) * reach * 0.12;
        let calls = clamp((t - genesis.size.w - 0.35 * own.x) / 1.3, 0.0, 1.0);
        let drawn_in = calls * calls;
        at = mix(at, vec3<f32>(0.0, tall * 0.55, 0.0), drawn_in);
        size = tall * (0.0035 + 0.0060 * who * who);
        seen = max(genesis.burns.x, genesis.burns.w * 0.6) * smoothstep(0.0, 0.12, k) * (1.0 - smoothstep(0.65, 1.0, k)) * (1.0 - smoothstep(0.80, 1.0, calls));
        lit = mix(glow, flesh * 1.3, step(0.6, fract(own.x * 13.0))) * (0.5 + 0.9 * who);
    }
    seen *= genesis.comes.w;

    // Low down none is past the outline of the area.
    seen *= max(smoothstep(0.0, reach * 0.10, inside_area(at.xz)), smoothstep(genesis.keeps.z, genesis.keeps.z + reach * 0.3, at.y - size));
    let centre = genesis.foot.xyz + at;
    let apart = distance(view.world_position, centre);
    let to_eye = (view.world_position - centre) / apart;
    // Never smaller than can be drawn steadily; and nothing right before the eye.
    let least = apart * 0.0007;
    let drawn = max(size, least);
    seen *= smoothstep(0.05, 0.14, apart);
    if kind > KIND_BUBBLE + 0.5 {
        seen *= clamp(size / least, 0.3, 1.0);
    }
    var side = normalize(cross(vec3<f32>(0.0, 1.0, 0.0), to_eye));
    var over = cross(to_eye, side);
    var long = drawn;
    let flies = goes - to_eye * dot(goes, to_eye);
    if length(flies) > drawn * 0.3 {
        over = normalize(flies);
        side = normalize(cross(over, to_eye));
        long = drawn + min(length(flies) * 0.5, drawn * 0.9);
    }
    out.position = position_world_to_clip(centre + side * corner.x * drawn + over * corner.y * long);
    if seen <= 0.002 {
        out.position = vec4<f32>(0.0, 0.0, -1.0, 0.0);
    }
    out.uv = corner;
    out.lit = vec4<f32>(lit, seen);
    out.own = vec4<f32>(kind, own.x, who, popped);
    return out;
}

@fragment
fn fragment(in: Mote) -> @location(0) vec4<f32> {
    let kind = in.own.x;
    let seen = in.lit.w;
    let far = length(in.uv);
    if far >= 1.0 {
        discard;
    }
    if kind > KIND_SPECK - 0.5 {
        let shape = pow(1.0 - far, 1.8);
        return vec4<f32>(in.lit.rgb * shape * seen, 0.0);
    }
    let up = sqrt(1.0 - far * far);
    let ends = 1.0 - smoothstep(0.90, 1.0, far);
    if kind > KIND_GOB - 0.5 {
        // Wet, and lit from over it.
        let lit = 0.30 + 0.45 * clamp(in.uv.y * 0.5 + up * 0.6, 0.0, 1.0);
        let shine = 1.0 - smoothstep(0.10, 0.26, length(in.uv - vec2<f32>(-0.30, 0.42)));
        let color = in.lit.rgb * lit * (0.8 + 0.8 * genesis.burns.w) + vec3<f32>(0.75, 0.80, 0.72) * shine * 0.45;
        return vec4<f32>(color * ends * seen, ends * seen);
    }
    // A bubble: a thin skin, seen at its edges, a light on it.
    let edge = 1.0 - up;
    let film = vec3<f32>(0.42, 0.50, 0.36) + vec3<f32>(0.16, 0.12, 0.16) * cos(TAU * (in.uv.y * 0.6 + in.own.y * 3.0 + vec3<f32>(0.0, 0.35, 0.65)));
    var color = film * (0.05 + 0.60 * pow(edge, 1.6));
    color += vec3<f32>(0.90, 1.0, 0.90) * (1.0 - smoothstep(0.08, 0.20, length((in.uv - vec2<f32>(-0.42, 0.50)) * vec2<f32>(1.0, 1.35)))) * 0.65;
    color += genesis.glow.rgb * genesis.burns.x * (1.0 - smoothstep(0.05, 0.25, length((in.uv - vec2<f32>(0.46, -0.52)) * vec2<f32>(1.0, 1.3)))) * 0.35;
    let hides = (0.06 + 0.30 * edge) * ends * seen;
    return vec4<f32>(color * ends * seen, hides);
}
