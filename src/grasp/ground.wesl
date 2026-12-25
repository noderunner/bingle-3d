// The area under a figure held in the hand, where it may be put down (`grasp.rs`): the area's own top drawn
// again, in the paint of whoever holds it. Light spreads over it from under the figure as the hand comes over
// it, and rings run out from there, slower and fainter as they go; so an area is seen to be the one the figure
// would stand in, and where in it the hand is. Blended premultiplied: what is printed there stays readable.

import bevy_pbr::render::forward_io::VertexOutput;
import bevy_pbr::render::mesh_view_bindings::globals;

struct Ground {
    // The light, linear.
    paint: vec4<f32>,
    // Where the figure is over the table (x, z), how far the light has come (0 to 1), and how strong it is
    // (0 to 1).
    under: vec4<f32>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> ground: Ground;

// How far apart the rings are, in metres, how many come in a second, and how far off all of it is faint.
const APART: f32 = 0.034;
const RUNS: f32 = 0.7;
const FAINT: f32 = 0.11;
// How far the light comes, and how soft its front is.
const REACH: f32 = 0.42;
const FRONT: f32 = 0.05;

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    // Its top only: the sides of one that stands higher are only there for a click to land on.
    if in.world_normal.y < 0.5 {
        discard;
    }
    let off = distance(in.world_position.xz, ground.under.xy);
    let come = ground.under.z * (REACH + FRONT);
    let there = 1.0 - smoothstep(come - FRONT, come, off);
    let far = exp(-off / FAINT);

    // Each ring is sharp ahead and trails off behind.
    let f = fract(off / APART - globals.time * RUNS);
    let ring = smoothstep(0.72, 0.97, f) * (1.0 - smoothstep(0.97, 1.0, f));
    // A pool of light just under the figure.
    let pool = exp(-off * off / 0.00045);

    let breath = 0.9 + 0.1 * sin(globals.time * 3.0);
    let light = (0.20 * breath + 0.16 * far + 0.75 * ring * far + 0.55 * pool) * there * ground.under.w;
    let covers = clamp(light * 0.55, 0.0, 0.6);
    return vec4<f32>(ground.paint.rgb * light, covers);
}
