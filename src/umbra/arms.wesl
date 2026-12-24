// Arms of shadow (`umbra.rs`): those that crawl in over the board from its edges, and those that
// stand up out of the pool round what awakens, long behind it and short before it, so that they
// crown it and never hide it from whoever looks. One mesh of tubes, bent here.
//
// A vertex's position is how far along its arm it is, how far round (0 to 1), and a number of the
// arm's own; its first texture coordinates two more of those; its second which kind the arm is
// (`KIND_...`) and where it comes among its kind (0 to 1).

import bevy_pbr::render::{
    mesh_functions,
    forward_io::{Vertex, decompress_vertex},
    view_transformations::position_world_to_clip,
    mesh_view_bindings::view,
};

struct Umbra {
    // Where the foot of what awakens is in the world, and the clock in seconds.
    foot: vec4<f32>,
    // How far it reaches and how tall it is, how high the dark stands, and when the great eye
    // opens.
    size: vec4<f32>,
    // The dark's middle (x, z) from that foot, and half how far it reaches (x, z).
    spread: vec4<f32>,
    // Half the board (x, z); how thick the dark round it is, and how much smoke there is.
    board: vec4<f32>,
    // How far the shadow has crept in, how wide the pool is, how far the crown of arms has stood
    // up, and how far the crawling ones have come (each 0 to 1).
    comes: vec4<f32>,
    // The cold light, how far open the great eye is, how far the dark has drained, and what is
    // left of all of it (each 0 to 1).
    goes: vec4<f32>,
    // Where the great eye is from the foot, and how far its lobes reach.
    eye: vec4<f32>,
    // Its light, linear, and how bright it burns.
    fire: vec4<f32>,
    // The light along the shadow's edges, linear, and how far the great eye has sunk.
    rim: vec4<f32>,
    // The floor of the board inside its border: its middle (x, z) from the foot, and half its size.
    floor: vec4<f32>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> umbra: Umbra;
@group(constants::MATERIAL_BIND_GROUP) @binding(1) var noise_texture: texture_3d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(2) var noise_sampler: sampler;

struct Skin {
    @builtin(position) position: vec4<f32>,
    // Where it is from the foot of what awakens, and how far along its arm.
    @location(0) at: vec4<f32>,
    @location(1) normal: vec3<f32>,
    // How far round it is, how thick the arm is there, and a number of the arm's own.
    @location(2) round: vec3<f32>,
}

const TAU: f32 = 6.28318530718;
const KIND_CRAWLS: f32 = 0.0;
const STEPS: i32 = 12;
const NIGHT: vec3<f32> = vec3<f32>(0.0030, 0.0030, 0.0085);

// How far inside the board's border a place is (x, z from the foot): less than nought past it.
fn inside_border(p: vec2<f32>) -> f32 {
    let to_edge = umbra.floor.zw - abs(p - umbra.floor.xy);
    return min(to_edge.x, to_edge.y);
}

struct Arm {
    own: vec3<f32>,
    kind: f32,
    place: f32,
}

fn eased(a: f32, b: f32, x: f32) -> f32 {
    return smoothstep(a, b, x);
}

// How far an arm has come, 0 to 1.
fn grown(arm: Arm) -> f32 {
    let drains = umbra.goes.z;
    if arm.kind < KIND_CRAWLS + 0.5 {
        let starts = 0.30 * arm.own.z;
        let goes = 0.35 * arm.own.y;
        return eased(starts, starts + 0.70, umbra.comes.w) * (1.0 - eased(goes, goes + 0.5, drains));
    }
    let starts = 0.45 * arm.own.z;
    let goes = 0.10 + 0.35 * arm.own.y;
    return eased(starts, starts + 0.55, umbra.comes.z) * (1.0 - eased(goes, goes + 0.45, drains));
}

// How much an arm that stands up is before what awakens, as it is looked at: 1 right before it.
fn before(arm: Arm) -> f32 {
    let a = TAU * arm.place;
    let looks = normalize((view.world_position - umbra.foot.xyz).xz + vec2<f32>(1e-5, 0.0));
    return smoothstep(-0.25, 0.55, dot(vec2<f32>(cos(a), sin(a)), looks));
}

// How thick an arm is so far along.
fn thick(arm: Arm, k: f32) -> f32 {
    let reach = umbra.size.x;
    if arm.kind < KIND_CRAWLS + 0.5 {
        return (0.0030 + 0.0050 * arm.own.y) * pow(max(1.0 - k, 0.0), 0.75) + 0.00025 * step(k, 0.995);
    }
    let front = before(arm);
    return reach * (0.085 + 0.095 * arm.own.y) * mix(1.0, 0.75, front) * pow(max(1.0 - k, 0.0), 0.85) + 0.0002 * step(k, 0.995);
}

// Where an arm's middle line is so far along, from the foot.
fn line(arm: Arm, along: f32) -> vec3<f32> {
    let t = umbra.foot.w;
    let reach = umbra.size.x;
    let tall = umbra.size.y;
    let awake = umbra.goes.y;
    let come = grown(arm);
    let phase = TAU * arm.own.x;
    if arm.kind < KIND_CRAWLS + 0.5 {
        // In from the edge, low, feeling its way.
        let a = TAU * arm.place;
        let way = vec2<f32>(cos(a), sin(a));
        let half = umbra.board.xy * 1.08 + 0.012;
        let edge = min(half.x / max(abs(way.x), 1e-3), half.y / max(abs(way.y), 1e-3));
        let root = umbra.spread.xy + way * edge;
        let far = max(length(root) - reach * 1.4, 0.02);
        let long = far * (0.55 + 0.45 * arm.own.z) * come;
        let heads = atan2(-root.y, -root.x) + (arm.own.x - 0.5) * 0.5;
        let rate = 0.9 + 0.9 * arm.own.y;
        var at = root;
        let step_length = long * along / f32(STEPS);
        for (var i = 0; i < STEPS; i++) {
            let s = along * (f32(i) + 0.5) / f32(STEPS);
            let bends = 0.95 * sin(s * 8.5 - t * rate + phase) * smoothstep(0.0, 0.25, s) + 1.3 * s * s * s * sin(t * rate * 1.3 + phase * 2.0);
            let h = heads + bends;
            at += vec2<f32>(cos(h), sin(h)) * step_length;
        }
        // It humps itself along, and lifts its end to look about.
        let humps = max(sin(along * 13.0 - t * 2.1 + phase), 0.0) * 0.011 * sin(along * 3.14159);
        let lifts = smoothstep(0.72, 1.0, along) * (0.012 + 0.020 * arm.own.y) * (0.6 + 0.4 * sin(t * 1.7 + phase)) * come;
        return vec3<f32>(at.x, thick(arm, along) * 0.55 + (humps + lifts) * come, at.y);
    }
    // Up out of the pool, out, and curling over.
    let a = TAU * arm.place;
    let way = vec3<f32>(cos(a), 0.0, sin(a));
    let side = vec3<f32>(-sin(a), 0.0, cos(a));
    let front = before(arm);
    let long = tall * mix(1.05 + 0.85 * arm.own.y, 0.26 + 0.20 * arm.own.y, front) * come;
    let rate = 1.0 + 0.9 * arm.own.z;
    let wild = 1.0 + 0.5 * awake;
    let curls = select(-1.0, 1.0, arm.own.x > 0.42);
    // Flinched back as the great eye opens, then out again.
    let since = max(t - umbra.size.w, 0.0);
    let flinch = 0.55 * smoothstep(0.0, 0.18, since) * exp(-2.4 * since);
    var at = way * reach * (0.80 + 0.55 * arm.own.z) * mix(1.0, 1.15, front) - vec3<f32>(0.0, 0.006, 0.0);
    let step_length = long * along / f32(STEPS);
    for (var i = 0; i < STEPS; i++) {
        let s = along * (f32(i) + 0.5) / f32(STEPS);
        let leans = mix(0.16, 0.85, front) + (0.30 + flinch) * s
            + curls * 2.7 * s * s * s * (0.75 + 0.25 * sin(t * rate * 0.8 + phase))
            + 0.28 * wild * sin(s * 5.5 - t * rate * 1.5 + phase) * smoothstep(0.0, 0.3, s);
        let sways = 0.42 * wild * sin(s * 4.6 - t * rate * 1.2 + phase * 1.7) * smoothstep(0.0, 0.35, s);
        at += normalize(vec3<f32>(0.0, cos(leans), 0.0) + way * sin(leans) + side * sways) * step_length;
    }
    return at;
}

@vertex
fn vertex(vertex_in: Vertex) -> Skin {
    var out: Skin;
    let vertex = decompress_vertex(vertex_in, vertex_in.instance_index);
    let world_from_local = mesh_functions::get_world_from_local(vertex_in.instance_index);
    var arm: Arm;
    arm.own = vec3<f32>(vertex.position.z, vertex.uv);
    arm.kind = vertex.uv_b.x;
    arm.place = vertex.uv_b.y;
    let k = vertex.position.x;
    let around = TAU * vertex.position.y;
    let come = grown(arm) * umbra.goes.w;
    let middle = line(arm, k);
    let next = line(arm, k + 0.012);
    let heads = normalize(next - middle + vec3<f32>(0.0, 1e-6, 0.0));
    // What is square to the arm: from a line it never runs along.
    let a = TAU * arm.place;
    let aside = select(vec3<f32>(-sin(a), 0.0, cos(a)), vec3<f32>(0.0, 1.0, 0.0), arm.kind < KIND_CRAWLS + 0.5);
    let u = normalize(cross(heads, aside));
    let v = cross(heads, u);
    let normal = u * cos(around) + v * sin(around);
    let r = thick(arm, k) * smoothstep(0.0, 0.12, come);
    let at = middle + normal * r;
    let world = mesh_functions::mesh_position_local_to_world(world_from_local, vec4<f32>(at, 1.0)).xyz;
    out.position = position_world_to_clip(world);
    if come <= 0.004 {
        out.position = vec4<f32>(0.0, 0.0, -1.0, 0.0);
    }
    out.at = vec4<f32>(at, k);
    out.normal = normal;
    out.round = vec3<f32>(vertex.position.y, r, arm.own.x);
    return out;
}

@fragment
fn fragment(in: Skin) -> @location(0) vec4<f32> {
    if inside_border(in.at.xz) < 0.0 {
        discard;
    }
    let t = umbra.foot.w;
    let left = umbra.goes.w;
    let eye = normalize(view.world_position - umbra.foot.xyz - in.at.xyz);
    // A wet hide, ringed and pitted.
    let rough = textureSampleLevel(noise_texture, noise_sampler, vec3<f32>(in.round.x * 2.0, in.at.w * 9.0, in.round.z), 0.0).r - 0.5;
    let rings = sin(in.at.w * 170.0 + rough * 5.0);
    let smooth_normal = normalize(in.normal);
    let normal = normalize(smooth_normal + vec3<f32>(0.0, 0.16 * rings, 0.0) + 0.55 * rough * vec3<f32>(eye.z, 0.4, -eye.x));
    let faces = clamp(dot(normal, eye), 0.0, 1.0);
    let edge = pow(1.0 - faces, 3.6);
    let cold = 0.22 + 0.85 * umbra.goes.x;
    let above = 0.55 + 0.45 * normal.y;
    var color = NIGHT * (0.7 + 0.5 * above) + umbra.rim.rgb * edge * cold * 0.55 * above;
    let shines = pow(max(dot(normal, normalize(eye + vec3<f32>(0.0, 1.0, 0.0))), 0.0), 60.0);
    color += umbra.rim.rgb * shines * 0.34 * cold;
    // The great eye's fire, on what is turned to it and round the edges of what is before it.
    let burns = umbra.fire.w;
    if burns > 0.0 {
        let to_fire = umbra.eye.xyz - in.at.xyz;
        let far = length(to_fire) / umbra.size.y;
        let falls = 1.0 / (0.35 + far * far * 1.6);
        let lit = clamp(dot(normal, normalize(to_fire)) * 0.8 + 0.2, 0.0, 1.0);
        let bright = pow(max(dot(normal, normalize(eye + normalize(to_fire))), 0.0), 34.0);
        color += umbra.fire.rgb * burns * falls * (lit * (0.045 + 0.62 * edge) + 0.40 * bright);
    }
    return vec4<f32>(color * left, left);
}
