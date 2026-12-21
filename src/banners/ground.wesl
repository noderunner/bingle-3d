// The dark a banner's words stand on in a look's art (`banners/art.rs`): see-through, whole
// under the words and running out softly past their sides and under them, its edge drifting a
// little, as ink in water does. A little of the seat's light falls on it from the emblem.

import bevy_ui_render::ui_vertex_output::UiVertexOutput;
import bevy_render::globals::Globals;

struct Ground {
    // The ink, linear, and how much of what is behind it it hides where it is whole.
    ink: vec4<f32>,
    // The seat's light, linear, and how far it reaches from the emblem, in pixels.
    glow: vec4<f32>,
    // How far in from the sides and from the foot the ink runs out, in pixels; how far out it
    // has spread (0 to 1); how shown it is (0 to 1).
    shape: vec4<f32>,
}

@group(0) @binding(1) var<uniform> globals: Globals;
@group(1) @binding(0) var<uniform> ground: Ground;

fn hash(p: vec2<f32>) -> f32 {
    let q = fract(p * vec2<f32>(0.1031, 0.1030));
    let r = q + dot(q, q.yx + 33.33);
    return fract((r.x + r.y) * r.x);
}

fn noise(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    return mix(
        mix(hash(i), hash(i + vec2<f32>(1.0, 0.0)), u.x),
        mix(hash(i + vec2<f32>(0.0, 1.0)), hash(i + vec2<f32>(1.0, 1.0)), u.x),
        u.y,
    );
}

@fragment
fn fragment(in: UiVertexOutput) -> @location(0) vec4<f32> {
    let p = in.uv * in.size;
    let middle = in.size.x * 0.5;
    let t = globals.time;
    // How deep in the ink this is: nothing at its edge, 1 where it is whole. It spreads from the
    // middle as the banner comes.
    let half = middle * mix(0.25, 1.0, ground.shape.z);
    let q = p / ground.shape.x;
    let drift = vec2<f32>(t * 0.11, t * -0.08);
    let wander = (noise(q * 1.7 + drift) - 0.5) * 0.34;
    let from_side = clamp((half - abs(p.x - middle)) / ground.shape.x + wander, 0.0, 1.0);
    let from_foot = clamp((in.size.y - p.y) / ground.shape.y + wander, 0.0, 1.0);
    let depth = smoothstep(0.0, 1.0, from_side) * smoothstep(0.0, 1.0, from_foot);
    // Even to the eye: the interface is blended in linear light, where a cover rising evenly
    // looks like nothing and then like an edge.
    let whole = 1.0 - pow(1.0 - ground.ink.a, 1.0 / 2.2);
    let cover = 1.0 - pow(1.0 - whole * depth, 2.2);
    // Nothing right at the node's edges, whatever the drift.
    let edge = min(min(p.x, in.size.x - p.x), in.size.y - p.y);
    let clear = clamp(edge / (0.25 * ground.shape.y), 0.0, 1.0);
    let far = distance(p, vec2<f32>(middle, 0.0)) / max(ground.glow.w, 1.0);
    let lit = exp(-far * far * 1.6);
    return vec4<f32>(ground.ink.rgb + ground.glow.rgb * lit, cover * clear * ground.shape.w);
}
