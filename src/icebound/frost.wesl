// What flies over the ice a piece awakens out of (`icebound.rs`): the flakes thrown up as it bursts, and
// the glitter in the air. One mesh of quads, each placed here from numbers of its own and the
// scene's clock, turned to the eye.
//
// A quad's position is three numbers of its own (0 to 1); its first texture coordinates which
// corner this is (0 or 1 each way); its second what kind it is of (`KIND_...`) and a fourth
// number of its own.

import bevy_pbr::render::{
    mesh_functions,
    forward_io::{Vertex, decompress_vertex},
    view_transformations::position_world_to_clip,
    mesh_view_bindings::view,
};

struct Cold {
    // The clock in seconds, how much mist lies, how bright the light in the ice is, and how much
    // of all of it is left (0 once it is cut short).
    now: vec4<f32>,
    // How far the piece reaches, how tall it is, and how far the area's farthest corner is.
    size: vec4<f32>,
    // When it bursts, when what is left thaws, when all of it is over, and how fast things fall.
    when: vec4<f32>,
    // Where the first corner (x, z) of its area's distances is from its foot, and how far they reach.
    lies: vec4<f32>,
    // How deep in the area any place of it lies, how far from the foot the farthest is, and how high over
    // that the air is clear of what stands beside it, in metres.
    keeps: vec4<f32>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> cold: Cold;
@group(constants::MATERIAL_BIND_GROUP) @binding(3) var inside_texture: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(4) var inside_sampler: sampler;

// How much of what flies there (from the foot) is drawn: all of it over what stands beside the area, and
// lower only what is inside it.
fn kept(at: vec3<f32>) -> f32 {
    let lies = (at.xz - cold.lies.xy) / cold.lies.zw;
    let within = textureSampleLevel(inside_texture, inside_sampler, lies, 0.0).r * cold.keeps.x;
    return max(smoothstep(0.75, 1.0, at.y / cold.keeps.z), smoothstep(0.0, 0.003, within));
}

struct Speck {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
    // How much of it is seen.
    @location(1) @interpolate(flat) seen: f32,
}

const TAU: f32 = 6.28318530718;
const KIND_FLAKE: f32 = 0.0;
const WHITE: vec3<f32> = vec3<f32>(0.88, 0.95, 1.0);

@vertex
fn vertex(vertex_in: Vertex) -> Speck {
    var out: Speck;
    let vertex = decompress_vertex(vertex_in, vertex_in.instance_index);
    let world_from_local = mesh_functions::get_world_from_local(vertex_in.instance_index);
    let own = vertex.position;
    let kind = vertex.uv_b.x;
    let who = vertex.uv_b.y;
    let corner = vertex.uv * 2.0 - 1.0;
    let t = cold.now.x;
    let reach = cold.size.x;
    let tall = cold.size.y;
    let bursts = cold.when.x;

    let a = TAU * own.x;
    let way = vec3<f32>(cos(a), 0.0, sin(a));
    var at = vec3<f32>(0.0);
    var size = 0.0;
    var seen = 0.0;
    if kind < KIND_FLAKE + 0.5 {
        let since = t - bursts - 0.05 * who;
        let fast = sqrt(2.0 * cold.when.w * tall);
        let up = fast * (0.5 + 0.9 * own.y);
        let side = fast * (0.10 + 0.60 * own.z);
        // Light things: the air stops them, and they sink.
        let slowed = (1.0 - exp(-2.2 * max(since, 0.0))) / 2.2;
        at = way * (0.4 * reach + side * slowed) + vec3<f32>(0.0, tall * 0.3 + up * slowed - 0.055 * max(since, 0.0) * max(since, 0.0), 0.0);
        size = 0.0004 + 0.0008 * who * who;
        seen = step(0.0, since) * step(0.0, at.y) * (1.0 - smoothstep(0.9 + who, 1.7 + who, since)) * 0.85;
    } else {
        // Glitter: each turns to the light now and then.
        let far = reach * (0.3 + 2.4 * own.z);
        let drifts = a + 0.16 * t * (own.y - 0.35);
        at = vec3<f32>(cos(drifts) * far, tall * (0.1 + 1.5 * fract(own.y + 0.035 * t * (who - 0.7))), sin(drifts) * far);
        size = 0.00045 + 0.0003 * who;
        let turns = pow(max(sin(t * (1.6 + 1.5 * who) + 40.0 * own.x), 0.0), 10.0);
        seen = cold.now.y * turns * 0.8;
    }
    seen *= cold.now.w * kept(at);

    let centre = mesh_functions::mesh_position_local_to_world(world_from_local, vec4<f32>(at, 1.0)).xyz;
    let apart = distance(view.world_position, centre);
    let to_eye = (view.world_position - centre) / apart;
    // Never smaller than can be drawn steadily; and nothing right before the eye.
    let least = apart * 0.0006;
    let drawn = max(size, least);
    seen *= clamp(size / least, 0.3, 1.0) * smoothstep(0.05, 0.14, apart);
    let side = normalize(cross(vec3<f32>(0.0, 1.0, 0.0), to_eye));
    let over = cross(to_eye, side);
    out.position = position_world_to_clip(centre + (side * corner.x + over * corner.y) * drawn);
    if seen <= 0.002 {
        out.position = vec4<f32>(0.0, 0.0, -1.0, 0.0);
    }
    out.uv = corner;
    out.seen = seen;
    return out;
}

@fragment
fn fragment(in: Speck) -> @location(0) vec4<f32> {
    let r = length(in.uv);
    let hides = (1.0 - smoothstep(0.55, 1.0, r)) * in.seen;
    return vec4<f32>(WHITE * hides, hides);
}
