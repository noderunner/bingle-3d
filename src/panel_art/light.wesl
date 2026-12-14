// The light round something of a look's own panels (`panel_art.rs`): a seat's plaque on the
// status board, a tile of the action bar. A line of light along its edge, a halo spilling out
// of it, and two brighter stretches running round it (the seat on impulse, a tile chosen); or,
// for the winner, the whole edge lit and shimmering, a crown of light. It is drawn over a node
// as large as what it goes round and `edge.x` more on every side, so the halo has room. Its
// light is added to what is under it (`RunningLight::specialize`).

import bevy_ui_render::ui_vertex_output::UiVertexOutput;
import bevy_render::globals::Globals;

struct Light {
    // The light's color, linear: the seat's paint made light.
    color: vec4<f32>,
    // How far the edge lies in from the node's, its corners' radius, the line's width and the
    // halo's reach, all in logical pixels times the node's scale.
    edge: vec4<f32>,
    // How many times a second the light goes round; how long a stretch's tail is (a share of
    // the way round); 0 for the light that runs, 1 for the crown; how strong it is (0 to 1,
    // as it fades in and out).
    motion: vec4<f32>,
}

@group(0) @binding(1) var<uniform> globals: Globals;
@group(1) @binding(0) var<uniform> light: Light;

const TAU: f32 = 6.28318530718;

// How far a point is from a box with round corners, its middle at the origin: below nothing
// inside it.
fn round_box(p: vec2<f32>, half: vec2<f32>, radius: f32) -> f32 {
    let r = min(radius, min(half.x, half.y));
    let q = abs(p) - half + vec2<f32>(r);
    return length(max(q, vec2<f32>(0.0))) + min(max(q.x, q.y), 0.0) - r;
}

// How far round the box's edge the point nearest this one lies, from its top left corner
// going clockwise, as a share of the way round: even along every side, whatever its shape.
fn round_edge(p: vec2<f32>, half: vec2<f32>) -> f32 {
    let whole = 4.0 * (half.x + half.y);
    let dx = abs(p.x) - half.x;
    let dy = abs(p.y) - half.y;
    var s = 0.0;
    if (dy >= dx) {
        // The top or the bottom side (y grows downwards).
        let x = clamp(p.x, -half.x, half.x);
        if (p.y < 0.0) {
            s = x + half.x;
        } else {
            s = 2.0 * half.x + 2.0 * half.y + (half.x - x);
        }
    } else {
        let y = clamp(p.y, -half.y, half.y);
        if (p.x > 0.0) {
            s = 2.0 * half.x + (y + half.y);
        } else {
            s = 4.0 * half.x + 2.0 * half.y + (half.y - y);
        }
    }
    return s / whole;
}

@fragment
fn fragment(in: UiVertexOutput) -> @location(0) vec4<f32> {
    let p = (in.uv - vec2<f32>(0.5)) * in.size;
    let half = in.size * 0.5 - vec2<f32>(light.edge.x);
    let d = round_box(p, half, light.edge.y);
    let t = globals.time;
    // The line along the edge, and a halo, wider outside than in, gone before the node's edge
    // (`edge.x` out) so that nothing of it shows as a box.
    let line = exp(-pow(d / max(light.edge.z, 0.01), 2.0));
    let reach = select(light.edge.w * 0.45, light.edge.w, d > 0.0);
    let fade = 1.0 - smoothstep(light.edge.x * 0.45, light.edge.x * 0.95, d);
    let halo = exp(-abs(d) / max(reach, 0.01)) * 0.5 * fade;
    let round = round_edge(p, half);
    var lit = 0.0;
    if (light.motion.z < 0.5) {
        // Two stretches of light running round, over an edge always faintly lit: each rises
        // softly ahead of its head and fades away along its tail behind it, gone before the
        // other's, so nowhere along the edge does the light step.
        var run = 0.0;
        for (var k = 0; k < 2; k = k + 1) {
            let head = fract(t * light.motion.x + f32(k) * 0.5);
            // How far round from the head, as a share of the way: behind it (its tail) above
            // nothing, ahead of it below.
            let s = fract(head - round + 0.5) - 0.5;
            let tail = exp(-max(s, 0.0) / max(light.motion.y, 0.001))
                * (1.0 - smoothstep(0.25, 0.5, s));
            let rise = exp(-pow(min(s, 0.0) / 0.04, 2.0));
            run = run + select(rise, tail, s >= 0.0);
        }
        lit = 0.3 + 0.95 * min(run, 1.2);
    } else {
        // A crown: the whole edge lit, shimmering as the light plays along it.
        let shimmer = 0.5 + 0.5 * sin(t * 2.6 + round * TAU * 7.0);
        let slow = 0.5 + 0.5 * sin(t * 1.1 - round * TAU * 2.0);
        lit = 0.75 + 0.35 * shimmer * slow;
    }
    let i = (line * 1.25 + halo) * lit * light.motion.w;
    return vec4<f32>(light.color.rgb * i, clamp(i, 0.0, 1.0));
}
