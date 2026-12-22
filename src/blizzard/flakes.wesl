// The snow driven through the air in a blizzard (`blizzard.rs`): one mesh of quads, each placed
// here from numbers of its own and the scene's clock, drawn out along the way it flies.
//
// A quad's position is three numbers of its own (0 to 1); its first texture coordinates which
// corner this is (0 or 1 each way); its second its kind (there is one) and a fourth number.

import bevy_pbr::render::{
    mesh_functions,
    forward_io::{Vertex, decompress_vertex},
    view_transformations::position_world_to_clip,
    mesh_view_bindings::view,
};

struct Flakes {
    // The clock in seconds, how much snow is driven (0 to 1), and how high it is in the air.
    now: vec4<f32>,
    // Its middle (x, z) from the foot of what awakens, and half how far it reaches (x, z).
    spread: vec4<f32>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> flakes: Flakes;

struct Flake {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) @interpolate(flat) seen: f32,
}

const TAU: f32 = 6.28318530718;
const LIGHT: vec3<f32> = vec3<f32>(0.80, 0.90, 1.0);
const WIND: vec2<f32> = vec2<f32>(0.951, 0.309);

@vertex
fn vertex(vertex_in: Vertex) -> Flake {
    var out: Flake;
    let vertex = decompress_vertex(vertex_in, vertex_in.instance_index);
    let world_from_local = mesh_functions::get_world_from_local(vertex_in.instance_index);
    let own = vertex.position;
    let who = vertex.uv_b.y;
    let corner = vertex.uv * 2.0 - 1.0;
    let t = flakes.now.x;
    let high = flakes.now.z;

    // On the wind, each at its own pace, falling and heaving as it goes.
    let pace = 0.55 + 0.75 * own.y;
    let flown = t * pace;
    let falls = 0.06 + 0.09 * who;
    let half = flakes.spread.zw;
    let x = fract(own.x + flown * WIND.x / (2.0 * half.x));
    let z = fract(own.z + flown * WIND.y / (2.0 * half.y));
    let y = fract(who * 7.31 - t * falls / high);
    let turn = TAU * own.x + t * (2.0 + 2.5 * who);
    let at = vec3<f32>(
        flakes.spread.x + (x * 2.0 - 1.0) * half.x,
        y * high + 0.012 * sin(turn),
        flakes.spread.y + (z * 2.0 - 1.0) * half.y,
    );
    let flies = vec3<f32>(WIND.x * pace, 0.012 * cos(turn) * (2.0 + 2.5 * who) - falls, WIND.y * pace);

    let centre = mesh_functions::mesh_position_local_to_world(world_from_local, vec4<f32>(at, 1.0)).xyz;
    let apart = distance(view.world_position, centre);
    let to_eye = (view.world_position - centre) / apart;
    // Nothing right before the eye, nor at the edges of the storm.
    let edge = max(abs(x * 2.0 - 1.0), abs(z * 2.0 - 1.0));
    var seen = step(own.z * 0.98 + 0.01, flakes.now.y) * smoothstep(0.05, 0.16, apart);
    seen *= (1.0 - smoothstep(0.80, 1.0, edge)) * (1.0 - smoothstep(0.7, 1.0, y));
    let least = apart * 0.0006;
    let size = 0.00055 + 0.0008 * who * who;
    let wide = max(size, least);
    seen *= clamp(size / least, 0.3, 1.0);
    // Drawn out by how far it flies while an eye takes it in.
    let long = wide + length(flies) * 0.011;
    let side = normalize(cross(flies, to_eye));
    let world = centre + side * corner.x * wide + normalize(flies) * corner.y * long;
    out.position = position_world_to_clip(world);
    if seen <= 0.002 {
        out.position = vec4<f32>(0.0, 0.0, -1.0, 0.0);
    }
    out.uv = corner;
    out.seen = seen;
    return out;
}

@fragment
fn fragment(in: Flake) -> @location(0) vec4<f32> {
    let shape = (1.0 - in.uv.x * in.uv.x) * smoothstep(1.0, 0.1, abs(in.uv.y));
    let hides = shape * in.seen * 0.62;
    return vec4<f32>(LIGHT * hides, hides);
}
