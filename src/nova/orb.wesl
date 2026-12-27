// The balls a piece awakens out of (`nova.rs`): a star, that boils and is torn apart from within; a dark one, which gives
// back nothing but a ring of the light that has gone round it; and what the two become, half of each, wound into
// one another as they whirl, which opens along its own spiral. Each is one from every side.

import bevy_pbr::render::{
    forward_io::{Vertex, decompress_vertex},
    view_transformations::position_world_to_clip,
    mesh_view_bindings::view,
};

struct Nova {
    // Where the foot of what awakens is in the world, and the clock in seconds.
    foot: vec4<f32>,
    // How far it reaches and how tall it is, how far off the area's farthest corner is, and how far out the galaxy
    // goes.
    size: vec4<f32>,
    // The clock of what moves, which stops where the scene is cut short; what is left of all of it; which act it is
    // (`BURST`, `COLLAPSE`, `BOTH`); and how much of the sky is there.
    now: vec4<f32>,
    // The light as it is laid bare, what burns in it, how far all of it has gone, and the light as it wakes.
    goes: vec4<f32>,
    // When it is laid bare, when it wakes, when all of it starts to go, and how far round it has whirled.
    when: vec4<f32>,
    // The star, the dark one and what they become: where each is from the foot, and how far it reaches.
    orbs: array<vec4<f32>, 3>,
    // Of each: how much of it is there, and how far it is torn.
    states: array<vec4<f32>, 3>,
    // How the two wheel: how far apart, from how high to how high, and which way round the star starts.
    orbit: vec4<f32>,
    // The way to whoever looks, from above them (1 long), and which of the three a ball is.
    axis: vec4<f32>,
    // Where its heart is from the foot.
    heart: vec4<f32>,
    // The two lights, linear.
    hot: vec4<f32>,
    cold: vec4<f32>,
    // Where its eyes are from the foot, and how brightly each shines.
    eyes: array<vec4<f32>, 18>,
    // Where the first corner (x, z) of the area's distances is from the foot, and how far they reach.
    lies: vec4<f32>,
    // How deep in the area any place is, how far its farthest corner is from the foot, and how high over
    // that the air is clear of what stands beside it.
    keeps: vec4<f32>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> nova: Nova;
@group(constants::MATERIAL_BIND_GROUP) @binding(1) var noise_texture: texture_3d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(2) var noise_sampler: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(3) var inside_texture: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(4) var inside_sampler: sampler;

const TAU: f32 = 6.28318530718;
const COLLAPSE: f32 = 1.0;
const BOTH: f32 = 2.0;

fn noise(p: vec3<f32>) -> f32 {
    return textureSampleLevel(noise_texture, noise_sampler, p, 0.0).r;
}

// How far inside the area a place is (x, z from the foot), in metres: nothing outside it.
fn inside_area(p: vec2<f32>) -> f32 {
    let at = (p - nova.lies.xy) / nova.lies.zw;
    return textureSampleLevel(inside_texture, inside_sampler, at, 0.0).r * nova.keeps.x;
}

struct Skin {
    @builtin(position) position: vec4<f32>,
    // Where on the ball it is (1 long).
    @location(0) own: vec3<f32>,
    // Where it is from the foot.
    @location(1) at: vec3<f32>,
}

@vertex
fn vertex(vertex_in: Vertex) -> Skin {
    var out: Skin;
    let vertex = decompress_vertex(vertex_in, vertex_in.instance_index);
    let n = vertex.position;
    let which = i32(nova.axis.w + 0.5);
    let orb = nova.orbs[which];
    let there = nova.states[which].x;
    let t = nova.foot.w;
    // A star boils; what draws all light in is as round as can be.
    let wave = sin(n.y * 5.2 + t * 4.1) * 0.5 + sin(n.x * 4.3 - t * 3.3 + n.z * 2.6) * 0.5 + sin(n.z * 6.1 + t * 3.7) * 0.4;
    let boils = select(0.022, 0.0, which == 1);
    let at = orb.xyz + n * orb.w * (1.0 + boils * wave);
    out.position = position_world_to_clip(nova.foot.xyz + at);
    if there <= 0.002 || orb.w <= 1e-5 {
        out.position = vec4<f32>(0.0, 0.0, -1.0, 0.0);
    }
    out.own = n;
    out.at = at;
    return out;
}

// The light of what is so hot (0 to 1): from a coal's, over the look's own, to white.
fn burning(heat: f32) -> vec3<f32> {
    let hot = nova.hot.rgb;
    let coal = hot * vec3<f32>(0.62, 0.14, 0.05);
    let warm = mix(coal * 0.16, hot * 1.15, smoothstep(0.12, 0.62, heat));
    return mix(warm, vec3<f32>(3.2, 2.3, 1.25), smoothstep(0.55, 1.10, heat));
}

// How hot the star's face is there: cells that well up, with bright seams between them, and dark places.
fn face(n: vec3<f32>, t: f32) -> f32 {
    let slow = noise(n * 0.30 + vec3<f32>(0.02 * t, 0.05 * t, 0.0));
    let bent = n * 0.62 + (slow - 0.5) * 0.55;
    let one = noise(bent + vec3<f32>(0.0, -0.09 * t, 0.06 * t));
    let two = noise(bent * 2.3 + vec3<f32>(0.13 * t, 0.0, -0.10 * t));
    let seams = pow(1.0 - abs(2.0 * one - 1.0), 5.0) * 0.62 + pow(1.0 - abs(2.0 * two - 1.0), 4.0) * 0.34;
    let dark = smoothstep(0.62, 0.78, slow);
    return clamp(0.26 + 0.75 * seams + 0.30 * (two - 0.5) - 0.38 * dark, 0.0, 1.2);
}

// The dark one's: nothing, and at its very edge what light has gone round it.
fn darkness(faces: f32) -> vec3<f32> {
    let edge = 1.0 - faces;
    return nova.cold.rgb * (0.9 * pow(edge, 7.0) + 0.10 * pow(edge, 2.5)) + vec3<f32>(0.8, 0.85, 1.0) * pow(edge, 16.0) * 1.8;
}

@fragment
fn fragment(in: Skin) -> @location(0) vec4<f32> {
    let which = i32(nova.axis.w + 0.5);
    let there = nova.states[which].x;
    let torn = nova.states[which].y;
    let t = nova.foot.w;
    let n = normalize(in.own);
    // Low down it keeps to its area, and higher to where nothing else stands.
    let clear = max(smoothstep(0.0, 0.0012, inside_area(in.at.xz)), smoothstep(nova.keeps.z, nova.keeps.z + nova.size.x * 0.25, in.at.y));
    if clear <= 0.003 {
        discard;
    }
    let sees = normalize(nova.foot.xyz + in.at - view.world_position);
    let faces = clamp(-dot(n, sees), 0.0, 1.0);
    var color: vec3<f32>;
    var seen = there;
    if which == 0 {
        let heat = face(n, t);
        // Brighter toward its edge, where more of its fire is looked through.
        color = burning(heat + 0.30 * pow(1.0 - faces, 2.0) * (1.0 - torn)) * (0.85 + 0.35 * pow(1.0 - faces, 3.0) * (1.0 - torn));
        if torn > 0.0 {
            // It is eaten through from within, and what is left of it is the hotter and the thinner.
            let rags = noise(n * 0.52 + vec3<f32>(0.0, 0.05 * t, 0.0)) * 0.62 + noise(n * 1.5 + 0.3) * 0.38;
            let still = rags - mix(0.20, 0.80, torn);
            if still <= 0.0 {
                discard;
            }
            color = mix(color, nova.hot.rgb * vec3<f32>(0.9, 0.35, 0.2), smoothstep(0.1, 0.7, torn));
            color += mix(vec3<f32>(1.7, 1.1, 0.5), nova.hot.rgb * 1.3, smoothstep(0.1, 0.6, torn)) * exp(-still / 0.030);
            seen *= smoothstep(0.0, 0.020, still) * mix(1.0, 0.10, smoothstep(0.10, 0.75, torn));
        }
    } else if which == 1 {
        color = darkness(faces);
    } else {
        // Looked at from its pole: how far from that a place is, and which way round.
        let pole = nova.axis.xyz;
        let side = normalize(cross(vec3<f32>(0.0, 1.0, 0.0), pole));
        let up = cross(pole, side);
        let off = acos(clamp(dot(n, pole), -1.0, 1.0)) / 3.14159265;
        let round = atan2(dot(n, up), dot(n, side));
        let whirled = nova.when.w;
        // Two arms, wound the tighter the nearer to the pole.
        let bent = (noise(n * 0.8 + 0.2) - 0.5) * 0.9;
        let phase = round - whirled + 2.5 * log(off + 0.07) + bent * 0.6;
        let arm = sin(phase);
        let bright = smoothstep(-0.10, 0.10, arm);
        // And in the thick of each a little of the other.
        let heat = face(n, t);
        let star = burning(heat + 0.25 * pow(1.0 - faces, 2.0));
        let veins = pow(1.0 - abs(2.0 * noise(vec3<f32>(n * 0.9 + vec3<f32>(0.0, 0.07 * t, 0.0))) - 1.0), 9.0);
        let dark = darkness(faces) + nova.cold.rgb * veins * 0.55;
        color = mix(dark, star, bright);
        // Where they meet, both burn.
        let seam = exp(-pow(arm / 0.13, 2.0));
        color += mix(nova.cold.rgb, vec3<f32>(1.2, 1.1, 1.3), 0.6) * seam * 1.1;
        if torn > 0.0 {
            // It opens from the pole out, along the arm it is wound by.
            let along = fract((phase + 1.6) / TAU);
            let rags = (noise(n * 1.3) - 0.5) * 0.10;
            let still = off * 0.90 + 0.20 * along + rags - 1.22 * torn;
            if still <= 0.0 {
                discard;
            }
            let burns = exp(-still / 0.030);
            color += (mix(nova.cold.rgb, nova.hot.rgb, bright) * 1.2 + 0.9) * burns * (1.0 - 0.5 * torn);
            seen *= smoothstep(0.0, 0.012, still);
        }
        color *= 1.0 + 0.5 * nova.goes.x;
    }
    seen *= clear;
    return vec4<f32>(color * seen, seen);
}
