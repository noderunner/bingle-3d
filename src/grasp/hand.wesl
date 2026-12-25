// The hand that takes hold of figures (`grasp.rs`): a hand of something like smoked glass. Seen square on it
// is nearly clear, so that what it holds is seen through it; edge on it is bright in the paint of whoever's
// hand it is. It has no light of the scene's on it, only one of its own from over the player's shoulder, by
// which its fingers are told from one another. Blended premultiplied.

import bevy_pbr::render::forward_io::VertexOutput;
import bevy_pbr::render::mesh_view_bindings::{globals, view};

struct Hand {
    // The light at its edges, and what its middle is of, linear.
    rim: vec4<f32>,
    body: vec4<f32>,
    // How far it is there at all (0 to 1), how much its middle covers what is behind it (0 to 1), and how far
    // it is closed on something (0 to 1).
    now: vec4<f32>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> hand: Hand;

// Where its own light comes from.
const LIGHT: vec3<f32> = vec3<f32>(-0.35, 0.86, 0.37);

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let normal = normalize(in.world_normal);
    let eye = normalize(view.world_position.xyz - in.world_position.xyz);
    let edge = pow(1.0 - clamp(dot(normal, eye), 0.0, 1.0), 2.4);
    let lit = 0.35 + 0.65 * clamp(dot(normal, LIGHT), 0.0, 1.0);
    // A glint, as on something smooth.
    let glint = pow(clamp(dot(normal, normalize(eye + LIGHT)), 0.0, 1.0), 90.0);
    // It breathes, a little, and holds its breath while it holds something.
    let breath = 1.0 + 0.10 * sin(globals.time * 2.1) * (1.0 - hand.now.z);

    // Up the arm there is less and less of it (`skeleton::bound`).
    let there = hand.now.x * in.uv.x;
    let covers = mix(hand.now.y, 0.92, edge) * there;
    let body = hand.body.rgb * lit;
    let rim = hand.rim.rgb * breath * (0.75 + 0.25 * lit);
    let color = mix(body, rim, edge) * covers + vec3<f32>(glint * 0.12 * there);
    return vec4<f32>(color, covers);
}
