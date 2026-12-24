// What is under the ground something bursts out of (`breach.rs`): a sheet over the board and under the
// plates the ground is broken into, seen where they part. Each pixel's line of sight is followed on
// down until it meets the side of a shaft, so it is as deep as it looks from wherever it is looked at:
// earth in layers, darker the deeper, and a cold light far down as what is coming comes near.

import bevy_pbr::render::{
    forward_io::VertexOutput,
    mesh_view_bindings::view,
};

struct Breach {
    // Where what bursts out comes up in the world, and the clock in seconds.
    foot: vec4<f32>,
    // How far it reaches and how tall it is, how far out the ground is torn open, and how far it is
    // broken at all (metres).
    size: vec4<f32>,
    // How hard the ground trembles, how far it has cracked, how far it is torn open and how far it has
    // closed again (0 to 1 each).
    now: vec4<f32>,
    // When it bursts out, how long the whole lasts, the light from under it now, and what is left of
    // all of it.
    when: vec4<f32>,
    // The earth's paint, the dust's, and the light from under it, linear.
    earth: vec4<f32>,
    dust: vec4<f32>,
    glow: vec4<f32>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> breach: Breach;
@group(constants::MATERIAL_BIND_GROUP) @binding(1) var noise_texture: texture_3d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(2) var noise_sampler: sampler;

const STEPS: i32 = 22;
// How deep the shaft goes, in how far what bursts out reaches.
const DEEP: f32 = 2.6;

fn noise(p: vec3<f32>) -> f32 {
    return textureSampleLevel(noise_texture, noise_sampler, p, 0.0).r;
}

// How far across the shaft is, so far down: narrower, and broken into ledges.
fn side(round: vec2<f32>, down: f32, across: f32) -> f32 {
    let ledges = noise(vec3<f32>(round * 0.55, floor(down * 5.0) * 0.17));
    let crumbs = noise(vec3<f32>(round * 1.9, down * 0.9));
    return across * (1.0 - 0.13 * down) + 0.30 * (ledges - 0.5) + 0.12 * (crumbs - 0.5);
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let cracks = breach.now.y;
    if cracks <= 0.0 {
        discard;
    }
    let reach = breach.size.x;
    // Everything here is in how far what bursts out reaches, from its foot.
    let p = (in.world_position.xyz - breach.foot.xyz) / reach;
    let eye = (view.world_position - breach.foot.xyz) / reach;
    let along = normalize(p - eye);
    let torn = breach.now.z * (1.0 - breach.now.w);
    // Before it is torn open, what is seen between the plates is only the dark, close under them.
    let across = mix(breach.size.w, breach.size.z * 1.10, torn) / reach;
    var at = vec3<f32>(p.x, 0.0, p.z);
    var met = 0.0;
    for (var i = 0; i < STEPS; i++) {
        let r = max(length(at.xz), 1e-4);
        let gap = side(at.xz / r, -at.y, across) - r;
        if gap < 0.006 || at.y < -DEEP {
            met = select(1.0, 0.0, at.y < -DEEP);
            break;
        }
        at += along * max(gap * 0.62, 0.02);
    }
    let down = clamp(-at.y / DEEP, 0.0, 1.0);
    let r = max(length(at.xz), 1e-4);
    let round = at.xz / r;
    // Earth in layers, inked where one lies on another.
    let bent = -at.y * 5.0 + 1.6 * (noise(vec3<f32>(round * 0.6, 0.3)) - 0.5);
    let layer = floor(bent);
    let shade = 0.55 + 0.60 * fract(sin(layer * 91.7) * 437.5);
    let line = smoothstep(0.0, 0.10, fract(bent)) * smoothstep(1.0, 0.94, fract(bent));
    let grain = noise(vec3<f32>(round * 2.6, at.y * 1.7));
    let stones = smoothstep(0.62, 0.66, noise(vec3<f32>(round * 3.7, at.y * 2.9 + 0.4)));
    var color = breach.earth.rgb * shade * mix(0.35, 1.0, line) * (0.75 + 0.5 * grain) * (1.0 + 0.9 * stones);
    color *= met * exp(-3.2 * down) * mix(0.35, 1.0, torn);
    // The light far down in it.
    let near = exp(-2.2 * length(p.xz) / max(across, 1e-3));
    color += breach.glow.rgb * breach.when.z * (0.10 * near + 0.45 * smoothstep(0.25, 1.0, down) * (0.4 + 0.6 * grain));
    // Up to the edge of what is broken, where the last plates have not moved.
    let edge = 1.0 - smoothstep(0.90, 0.97, length(p.xz) * reach / breach.size.w);
    let hides = edge * smoothstep(0.0, 0.06, cracks) * breach.when.w;
    return vec4<f32>(color * hides, hides);
}
