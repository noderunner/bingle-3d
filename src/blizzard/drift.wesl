// The snow that settles on the area a piece awakens in (`blizzard.rs`), and on nothing beside it: in
// streaks driven along the ground at first, which close up into white; and it goes as it came, from the
// piece out.

import bevy_pbr::render::{
    forward_io::VertexOutput,
    mesh_view_bindings::view,
};

struct Drift {
    // Where the foot of what awakens is in the world, and the clock in seconds.
    foot: vec4<f32>,
    // How far that reaches and how tall it is, how far the column of snow does, and how high that is.
    size: vec4<f32>,
    // How much snow flies, how much lies, how far it is torn open, and how bright the eyes burn.
    level: vec4<f32>,
    // Where its eyes are from its foot, and whether each is there (1).
    eyes: array<vec4<f32>, 2>,
    // Their light, linear.
    glow: vec4<f32>,
    // Where the first corner (x, z) of its area's distances is from its foot, and how far they reach.
    lies: vec4<f32>,
    // How deep in the area any place of it lies, how far from the foot the farthest is, and how high over
    // that the air is clear of what stands beside it, in metres.
    keeps: vec4<f32>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> drift: Drift;
@group(constants::MATERIAL_BIND_GROUP) @binding(1) var noise_texture: texture_3d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(2) var noise_sampler: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(3) var inside_texture: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(4) var inside_sampler: sampler;

// How far a place of the world (x, z) is inside the area it is all kept inside, in metres: 0 outside.
fn inside_area(place: vec2<f32>) -> f32 {
    let at = (place - drift.foot.xz - drift.lies.xy) / drift.lies.zw;
    return textureSampleLevel(inside_texture, inside_sampler, at, 0.0).r * drift.keeps.x;
}

fn noise(p: vec3<f32>) -> f32 {
    return textureSampleLevel(noise_texture, noise_sampler, p, 0.0).r;
}

const SHADE: vec3<f32> = vec3<f32>(0.050, 0.075, 0.120);
const WHITE: vec3<f32> = vec3<f32>(0.30, 0.38, 0.47);

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let within = inside_area(in.world_position.xz);
    let lies = drift.level.y;
    if within <= 0.0 || lies <= 0.0 {
        discard;
    }
    let t = drift.foot.w;
    let p = in.world_position.xz - drift.foot.xz;
    let r = length(p);
    // Wheeled round the foot, the more the nearer: the snow lies the way the wind went.
    let a = 1.6 * exp(-r / drift.size.z);
    let q = vec2<f32>(p.x * cos(a) - p.y * sin(a), p.x * sin(a) + p.y * cos(a));
    let great = noise(vec3<f32>(q * 9.0, 0.17));
    let streaks = noise(vec3<f32>(q.x * 16.0, q.y * 50.0, 0.61));
    let fine = noise(vec3<f32>(q * 71.0, 0.33));
    let deep = great * 0.55 + streaks * 0.30 + fine * 0.15;
    // Less of it at the outline, where the ground shows through first and last; and it is blown off round
    // the piece as that is let out.
    let bare = 0.22 * smoothstep(0.012, 0.0, within) + drift.level.z * 0.45 * smoothstep(drift.size.z * 1.6, 0.0, r);
    let covers = smoothstep(0.0, 0.16, deep - mix(0.92, 0.22, lies) - bare) * smoothstep(0.0, 0.0012, within);
    if covers <= 0.002 {
        discard;
    }
    // Drifts, lit from one side.
    let e = 0.0012;
    let slope = noise(vec3<f32>((q + vec2<f32>(e, e)) * 9.0, 0.17)) - great;
    var color = mix(SHADE, WHITE, clamp(0.45 + slope * 14.0 + 0.5 * (fine - 0.5), 0.0, 1.0));
    // What is driven over it, low down.
    let blown = noise(vec3<f32>(q.x * 12.0 - t * 1.1, q.y * 34.0, 0.05 * t));
    color += WHITE * 0.35 * smoothstep(0.55, 0.75, blown) * drift.level.x;
    // The eyes' light on it.
    let glows = drift.level.w * exp(-r / (drift.size.y * 0.42));
    color += drift.glow.rgb * 0.16 * glows * (0.5 + great);
    let seen = covers * 0.94;
    return vec4<f32>(color * seen, seen);
}
