// A garden's water (`pond.rs`): its surface, what is seen through it, the fish in it and the thread that
// falls into it, one of them at a time (SURFACE, BELOW, FISH, FALLS). One file for the picture and for the
// depths and shadows drawn before it, so that a fish and its shadow are always in the same place.

import bevy_pbr::render::{
    mesh_functions,
    mesh_view_bindings::view,
    view_transformations::position_world_to_clip,
};
import bevy_render::globals::Globals;

@if(PREPASS_PIPELINE)
import bevy_pbr::prepass::io::{Vertex, VertexOutput, decompress_vertex};
@if(PREPASS_PIPELINE && MOTION_VECTOR_PREPASS)
import bevy_pbr::render::pbr_prepass_functions::calculate_motion_vector;

@if(!PREPASS_PIPELINE)
import bevy_pbr::render::{
    forward_io::{Vertex, VertexOutput, decompress_vertex},
    mesh_view_bindings::{globals, light_probes, lights},
    mesh_view_types::DIRECTIONAL_LIGHT_FLAGS_SHADOWS_ENABLED_BIT,
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::{apply_pbr_lighting, main_pass_post_lighting_processing},
    pbr_types::pbr_input_new,
    shadows::fetch_directional_shadow,
    view_transformations::position_world_to_view,
};

@if(PREPASS_PIPELINE)
@group(0) @binding(1) var<uniform> globals: Globals;

struct Pond {
    middle: vec4<f32>,
    level: vec4<f32>,
    takes: vec4<f32>,
    murk: vec4<f32>,
    roof: vec4<f32>,
    swim: array<vec4<f32>, 2>,
    more: vec4<f32>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(100) var<uniform> pond: Pond;
@group(constants::MATERIAL_BIND_GROUP) @binding(101) var ripples_texture: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(102) var ripples_sampler: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(103) var picture: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(104) var picture_sampler: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(105) var sky: texture_cube<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(106) var sky_sampler: sampler;

const TURN: f32 = 6.2831853;
// How much nearer the surface what is under it seems: water bends the light so.
const SEEMS: f32 = 0.75;
// The picture's horizon, a share of the way to its edge (`water.py`).
const RIM: f32 = 0.92;
const FISH: u32 = 16u;

fn hash(n: f32) -> f32 {
    return fract(sin(n * 12.9898 + 4.1414) * 43758.5453);
}

// --- Where a fish is ---

// Its round: a loop about the middle of one of the pool's, never twice quite the same.
fn round(k: f32, u: f32) -> vec2<f32> {
    let e = pond.swim[u32(k) % max(u32(pond.murk.w), 1u)];
    let a = hash(k + 0.3) * TURN;
    let b = hash(k + 7.1) * TURN;
    let wide = 0.52 + 0.44 * hash(k + 3.7);
    let p = vec2<f32>(
        0.76 * cos(u + a) + 0.24 * cos(2.31 * u + b),
        0.76 * sin(u + a) + 0.24 * sin(1.73 * u - b),
    );
    return e.xy + p * e.zw * wide;
}

// How far along it a fish is: it drives itself on and glides by turns. Half of them go the other way.
fn gone(k: f32, t: f32) -> f32 {
    let way = select(-1.0, 1.0, hash(k + 1.9) > 0.42);
    let pace = 0.050 + 0.028 * hash(k + 5.3);
    return way * (pace * t + 0.30 * sin(t * 0.17 + k * 2.1) + 0.05 * sin(t * 0.61 + k));
}

fn depth_of(k: f32, t: f32) -> f32 {
    return 0.075 + 0.085 * hash(k + 9.7) + 0.025 * sin(t * 0.13 + k * 1.7);
}

struct Swum {
    at: vec3<f32>,
    normal: vec3<f32>,
}

// Where a point of a fish is: `along` it from tail (0) to nose (1), `across` and `above` its middle in
// lengths of it, on a fish `long` metres.
fn swum(k: f32, long: f32, along: f32, across: f32, above: f32, fin: f32, normal: vec3<f32>, t: f32) -> Swum {
    let u = gone(k, t);
    let e = 0.02;
    let speed = max(length(round(k, u + e) - round(k, u - e)) / (2.0 * e), 0.3);
    let way = sign(gone(k, t + 0.5) - gone(k, t - 0.5) + 1e-6);
    // Its body lies along the way it has come.
    let v = u - way * (1.0 - along) * long / speed;
    let p = round(k, v);
    let ahead = normalize(round(k, v + way * e) - round(k, v - way * e));
    let left = vec2<f32>(ahead.y, -ahead.x);
    // And its tail drives it: a wave that grows down its length.
    let beat = t * (4.2 + 1.6 * hash(k + 2.2)) + k * 1.3 + 0.8 * sin(t * 0.61 + k);
    let back = max(1.0 - along, 0.0);
    let swing = 0.075 * pow(back, 1.6) * sin(beat - back * 4.2) * long;
    let turned = 0.45 * pow(back, 0.8) * cos(beat - back * 4.2) * 0.35;
    // The fins at its breast row a little.
    let rows = fin * step(0.55, along) * 0.035 * sin(t * 2.3 + k * 4.0) * abs(across) * 5.0 * long;
    let side = across * long + swing;
    let y = pond.level.x - (depth_of(k, t) - above * long - rows) * SEEMS;
    let forward = normalize(ahead + left * turned);
    let sideways = vec2<f32>(forward.y, -forward.x);
    var out: Swum;
    let flat_at = p + left * side;
    out.at = vec3<f32>(flat_at.x, y, flat_at.y);
    let n = forward * normal.x - sideways * normal.z;
    out.normal = normalize(vec3<f32>(n.x, normal.y, n.y));
    return out;
}

// --- Where every point is ---

struct Placed {
    at: vec3<f32>,
    normal: vec3<f32>,
}

fn placed(still: vec3<f32>, normal: vec3<f32>, uv: vec2<f32>, uv_b: vec2<f32>, color: vec4<f32>, t: f32) -> Placed {
    var out: Placed;
    out.at = still;
    out.normal = normal;
@if(BELOW) {
    // What is under the water seems nearer; what stands out of it is where it is.
    out.at.y = select(still.y, pond.level.x + (still.y - pond.level.x) * SEEMS, still.y < pond.level.x);
}
@if(FISH) {
    // The file's v runs downwards, as a picture's does.
    let swims = swum(floor(uv_b.x * 16.0), 1.0 - uv_b.y, uv.x, (0.5 - uv.y) * 0.4, (color.r - 0.5) * 0.4, color.g, normal, t);
    out.at = swims.at;
    out.normal = swims.normal;
}
@if(FALLS) {
    let k = floor(uv_b.x * 32.0 + 0.5);
    let lands = vec3<f32>(pond.more.z, pond.level.x, pond.more.w);
    if k < 0.5 {
        // The thread: it swells and thins as it runs, and wavers the more the further it has fallen.
        let fallen = clamp((still.y - pond.level.x) / 0.255, 0.0, 1.0);
        let runs = sqrt(1.0 - fallen) * 9.0 - t * 11.0;
        out.at += normal * (0.0011 * sin(runs * 3.1) + 0.0008 * sin(runs * 7.3 + 1.0)) * (1.15 - fallen);
        let away = 1.0 - fallen;
        out.at += vec3<f32>(sin(t * 9.0 + fallen * 6.0), 0.0, cos(t * 7.3 + fallen * 5.0)) * 0.0016 * away * away;
    } else {
        // A drop: thrown up where the thread lands, again and again, never the same way twice.
        let lasts = 0.26 + 0.20 * hash(k);
        let turns = t / lasts + hash(k + 0.7);
        let throw_ = floor(turns) % 997.0 + k * 31.0;
        let age = fract(turns) * lasts;
        let a = hash(throw_) * TURN;
        let out_ = 0.05 + 0.26 * hash(throw_ + 1.3);
        let up = 0.45 + 0.75 * hash(throw_ + 2.9);
        let y = up * age - 4.9 * age * age;
        // Under the surface once it has come down.
        out.at += vec3<f32>(cos(a) * out_ * age, select(-0.05, y, y > 0.0), sin(a) * out_ * age);
    }
}
    return out;
}

@vertex
fn vertex(vertex_in: Vertex) -> VertexOutput {
    var out: VertexOutput;
    let vertex = decompress_vertex(vertex_in, vertex_in.instance_index);
    let world_from_local = mesh_functions::get_world_from_local(vertex_in.instance_index);
    let still = mesh_functions::mesh_position_local_to_world(world_from_local, vec4<f32>(vertex.position, 1.0));
    var normal = vec3<f32>(0.0, 1.0, 0.0);
    var uv = vec2<f32>(0.0);
    var uv_b = vec2<f32>(0.0);
    var color = vec4<f32>(1.0);
@if(VERTEX_NORMALS && (!PREPASS_PIPELINE || NORMAL_PREPASS_OR_DEFERRED_PREPASS))
    normal = mesh_functions::mesh_normal_local_to_world(vertex.normal, vertex_in.instance_index);
@if(VERTEX_UVS_A)
    uv = vertex.uv;
@if(VERTEX_UVS_B)
    uv_b = vertex.uv_b;
@if(VERTEX_COLORS)
    color = vertex.color;

    let now = placed(still.xyz, normal, uv, uv_b, color, globals.time);
    out.world_position = vec4<f32>(now.at, 1.0);
    out.position = position_world_to_clip(now.at);

@if(PREPASS_PIPELINE && UNCLIPPED_DEPTH_ORTHO_EMULATION) {
    out.unclipped_depth = out.position.z;
    out.position.z = min(out.position.z, 1.0);
}
@if(PREPASS_PIPELINE && MOTION_VECTOR_PREPASS)
    out.previous_world_position =
        vec4<f32>(placed(still.xyz, normal, uv, uv_b, color, globals.time - globals.delta_time).at, 1.0);

@if(VERTEX_NORMALS && (!PREPASS_PIPELINE || NORMAL_PREPASS_OR_DEFERRED_PREPASS))
    out.world_normal = now.normal;
@if(VERTEX_TANGENTS && (!PREPASS_PIPELINE || NORMAL_PREPASS_OR_DEFERRED_PREPASS))
    out.world_tangent = mesh_functions::mesh_tangent_local_to_world(
        world_from_local,
        vertex.tangent,
        vertex_in.instance_index,
    );
@if(VERTEX_UVS_A)
    out.uv = uv;
@if(VERTEX_UVS_B)
    out.uv_b = uv_b;
@if(VERTEX_COLORS)
    out.color = color;
@if(VERTEX_OUTPUT_INSTANCE_INDEX)
    out.instance_index = vertex_in.instance_index;
@if(VISIBILITY_RANGE_DITHER)
    out.visibility_range_dither = mesh_functions::get_visibility_range_dither_level(
        vertex_in.instance_index,
        world_from_local[3],
    );
    return out;
}

// --- The picture ---

@if(!PREPASS_PIPELINE) {

// How bright a value of 1 in the sky's cubemaps is in the picture.
fn unit() -> f32 {
    return light_probes.intensity_for_view * view.exposure;
}

struct Sun {
    toward: vec3<f32>,
    light: vec3<f32>,
}

// The sun, and how much of it comes to a point.
fn sun(at: vec3<f32>, normal: vec3<f32>, frag_coord: vec2<f32>) -> Sun {
    var out: Sun;
    out.toward = vec3<f32>(0.0, 1.0, 0.0);
    out.light = vec3<f32>(0.0);
    if lights.n_directional_lights == 0u {
        return out;
    }
    let light = &lights.directional_lights[0];
    out.toward = (*light).direction_to_light;
    var shadow = 1.0;
    if ((*light).flags & DIRECTIONAL_LIGHT_FLAGS_SHADOWS_ENABLED_BIT) != 0u {
        shadow = fetch_directional_shadow(0u, vec4<f32>(at, 1.0), normal, position_world_to_view(at).z, frag_coord);
    }
    out.light = (*light).color.rgb * view.exposure * shadow;
    return out;
}

// How far in under the roof a point is, in metres (0 outside it).
fn under(p: vec2<f32>) -> f32 {
    let inside = min(p - pond.roof.xy, pond.roof.zw - p);
    return max(min(inside.x, inside.y), 0.0) * pond.more.y;
}

// How the water slopes at a point (x, z): ripples of two sizes that cross, in some places more than in others.
fn slope(p: vec2<f32>, t: f32) -> vec2<f32> {
    let q = p / pond.level.z;
    let a = textureSample(ripples_texture, ripples_sampler, q + t * vec2<f32>(0.021, 0.013)).xy * 2.0 - 1.0;
    let b = textureSample(ripples_texture, ripples_sampler, vec2<f32>(q.y, -q.x) * 0.47 + t * vec2<f32>(-0.011, 0.014)).xy * 2.0 - 1.0;
    let air = textureSample(ripples_texture, ripples_sampler, p * 0.043 + t * vec2<f32>(0.0045, -0.003)).x;
    let breath = mix(0.35, 1.45, smoothstep(0.30, 0.70, air));
    return (a + vec2<f32>(-b.y, b.x) * 1.2) * 1.9 * pond.level.y * breath;
}

// A ring that has gone out from a point for `age` seconds: how it slopes there.
fn ring(away: vec2<f32>, age: f32, high: f32) -> vec2<f32> {
    let r = length(away);
    let behind = r - age * 0.24;
    let wide = 0.045 + age * 0.020;
    let wave = cos(behind * TURN / (0.055 + age * 0.012)) * exp(-(behind * behind) / (wide * wide));
    return away / max(r, 1e-3) * wave * high / (1.0 + age * 1.5);
}

// The rings on it: where the thread comes down, without end; and in a pool with fish, here and there, where one
// has touched the surface.
fn rings(p: vec2<f32>, t: f32) -> vec2<f32> {
    let away = p - pond.more.zw;
    let r = length(away);
    var out = away / max(r, 1e-3) * cos(r * 210.0 - t * 24.0 + 0.8 * sin(t * 5.0)) * 0.50 * exp(-r * 8.0);
    if pond.murk.w > 0.5 {
        for (var i = 0; i < 4; i++) {
            let k = f32(i);
            let lasts = 5.0 + 1.7 * k;
            let turns = t / lasts + k * 0.37;
            let which = floor(turns) % 811.0 + k * 53.0;
            let age = fract(turns) * lasts;
            // Where that fish was then.
            let fish = floor(hash(which) * f32(FISH));
            let when = t - age;
            let u = gone(fish, when);
            out += ring(p - round(fish, u), age, 0.16) * smoothstep(5.0, 3.0, age);
        }
    }
    return out;
}

// What stands or hangs in a direction from the pond's middle, and how far off it is.
fn given(d: vec3<f32>, blur: f32) -> vec4<f32> {
    let e = normalize(vec3<f32>(d.x, max(d.y, -0.08), d.z));
    let uv = e.xz / (1.0 + e.y) * RIM * 0.5 + 0.5;
    let out = textureSampleLevel(picture, picture_sampler, uv, blur);
    return vec4<f32>(out.rgb * pond.level.w, out.a * pond.middle.w);
}

// What is seen from a point on the water along a ray that has left it: the roof, or what the picture has where
// that ray meets it, or the sky.
fn reflected(at: vec3<f32>, ray: vec3<f32>, blur: f32) -> vec3<f32> {
    // The picture was taken from the middle: how far the ray goes is found by looking there, and looking again.
    var d = ray;
    for (var i = 0; i < 2; i++) {
        let far = given(d, 1.0).w;
        let c = at - pond.middle.xyz;
        // Where the ray is that far from the middle.
        let b = dot(c, ray);
        let s = -b + sqrt(max(b * b - dot(c, c) + far * far, 0.0));
        d = normalize(c + ray * s);
    }
    let seen = given(d, blur);
    // Cube maps are left-handed.
    let above = textureSampleLevel(sky, sky_sampler, ray * vec3<f32>(1.0, 1.0, -1.0), 0.0).rgb;
    var color = mix(seen.rgb, above, smoothstep(0.90, 0.985, seen.w / pond.middle.w));

    // The roof, a slab: its underside dark, its side as it is lit.
    if pond.more.y > 0.5 {
        let low = vec3<f32>(pond.roof.x, pond.more.x, pond.roof.y);
        let high = vec3<f32>(pond.roof.z, pond.more.x + 0.16, pond.roof.w);
        let inverse = 1.0 / (ray + vec3<f32>(1e-5));
        let a = (low - at) * inverse;
        let b = (high - at) * inverse;
        let near = min(a, b);
        let enter = max(near.x, max(near.y, near.z));
        let leave = min(max(a.x, b.x), min(max(a.y, b.y), max(a.z, b.z)));
        let beneath = near.y >= max(near.x, near.z);
        let hit = at + ray * enter;
        let planks = 0.8 + 0.2 * step(0.06, fract(hit.z * 7.0));
        let dim = 0.35 + 0.65 * exp(-under(hit.xz) * 1.6);
        let wood = select(vec3<f32>(0.150, 0.080, 0.044), vec3<f32>(0.046, 0.030, 0.020) * planks * dim, beneath);
        color = select(color, wood, enter > 0.0 && enter < leave);
    }
    return color * unit();
}

// The web of light the ripples throw on what is `deep` metres down: 1 is as bright as without them.
fn web(p: vec2<f32>, deep: f32, t: f32) -> f32 {
    let q = p / pond.level.z * 0.62;
    let a = textureSample(ripples_texture, ripples_sampler, q + t * vec2<f32>(0.017, 0.010)).z * 4.0;
    let b = textureSample(ripples_texture, ripples_sampler, vec2<f32>(-q.y, q.x) * 1.21 + t * vec2<f32>(-0.012, 0.016)).z * 4.0;
    return mix(1.0, min(a, b) * 1.75 + 0.22, smoothstep(0.0, 0.14, deep));
}
}

@if(!PREPASS_PIPELINE && SURFACE) {
@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let t = globals.time;
    let at = in.world_position.xyz;
    let toward = view.world_position.xyz - at;
    let far = length(toward);
    let v = toward / far;
    let from_above = select(-1.0, 1.0, v.y > 0.0);

    let leans = slope(at.xz, t) + rings(at.xz, t);
    // Far off and flat, less of each ripple is seen than of the next one's back.
    let n = normalize(vec3<f32>(-leans.x, 1.0, -leans.y));
    let facing = clamp(dot(n, v) * from_above, 0.0, 1.0);
    var ray = reflect(-v, n);
    ray = normalize(vec3<f32>(ray.x, max(abs(ray.y), 0.015), ray.z));

    let gives = 0.02 + 0.98 * pow(1.0 - facing, 5.0);
    let blur = clamp(log2(max(length(fwidth(ray)) * 330.0, 1.0)), 0.0, 5.0);
    var light = reflected(at, ray, blur) * gives;

    // The sun itself, in the ripples that tip it to the eye.
    let s = sun(at, vec3<f32>(0.0, 1.0, 0.0), in.position.xy);
    let near = max(dot(ray, s.toward), 0.0);
    light += s.light * gives * (pow(near, 900.0) * 34.0 + pow(near, 120.0) * 1.2);

    // A pool that has no bed of its own has a body.
    let body = (1.0 - exp(-pond.takes.xyz * 0.13)) * pond.takes.w;
    let thick = max(body.x, max(body.y, body.z));
    // Its ripples gather the light in lines, as they would on a bed.
    let lines = max(1.0 + dot(leans, vec2<f32>(0.8, -0.6)) * 3.2, 0.25);
    light += pond.murk.rgb * (unit() + s.light * 0.12) * lines * thick * (1.0 - gives);

    // As much of what is behind it is hidden as it gives back, and all of it where it blazes.
    let hides = clamp(gives + thick * (1.0 - gives) + max(light.r, max(light.g, light.b)) * 0.08, 0.02, 1.0);
    var pbr_input = pbr_input_new();
    pbr_input.frag_coord = in.position;
    pbr_input.world_position = in.world_position;
    return main_pass_post_lighting_processing(pbr_input, vec4<f32>(light / hides, hides));
}
}

@if(!PREPASS_PIPELINE && (BELOW || FISH)) {
@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> @location(0) vec4<f32> {
    let t = globals.time;
    let at = in.world_position.xyz;
    let deep = max(pond.level.x - at.y, 0.0) / SEEMS;
    let toward = normalize(view.world_position.xyz - at);

    var bent = in;
@if(BELOW) {
    // What the ripples over it do to what is seen: it swims a little.
    let over = at.xz + toward.xz / max(toward.y, 0.25) * deep;
    bent.uv += slope(over, t) * deep * 0.55;
}
    var pbr_input = pbr_input_from_standard_material(bent, is_front);
    // Under water nothing shines; and a stone is dark a little way up from it, where it is wet.
    let wet = smoothstep(0.0, 0.01, deep);
    pbr_input.material.reflectance *= 1.0 - wet;
@if(BELOW) {
    let damp = 1.0 - smoothstep(0.0, 0.035, at.y - pond.level.x - 0.006 * sin(at.x * 41.0) * sin(at.z * 37.0));
    pbr_input.material.base_color = vec4<f32>(pbr_input.material.base_color.rgb * mix(1.0, 0.62, damp), 1.0);
}

@if(FISH) {
    let k = floor(in.uv_b.x * 16.0);
    let along = in.uv.x;
    let across = (0.5 - in.uv.y) * 2.0;
    let place = vec2<f32>(along * 0.21 + hash(k) * 3.0, across * 0.17 + hash(k + 1.0) * 5.0);
    let blot = textureSampleLevel(ripples_texture, ripples_sampler, place, 2.0).xy;
    let above = smoothstep(0.42, 0.58, in.color.r);
    let red = smoothstep(0.50, 0.545, blot.x + 0.05 * (above - 0.5)) * above;
    let black = smoothstep(0.60, 0.64, blot.y) * above;
    let kind = u32(k) % 6u;
    var skin = mix(vec3<f32>(0.84, 0.80, 0.74), vec3<f32>(0.80, 0.115, 0.022), red);
    if kind == 2u {
        // White, red and black.
        skin = mix(skin, vec3<f32>(0.022, 0.022, 0.026), black);
    } else if kind == 3u {
        // Gold all over.
        skin = mix(vec3<f32>(0.86, 0.50, 0.10), vec3<f32>(0.88, 0.34, 0.04), red);
    } else if kind == 5u {
        // Nearly all red.
        skin = mix(vec3<f32>(0.78, 0.125, 0.03), vec3<f32>(0.86, 0.80, 0.72), red * 0.85);
    }
    // Its scales, faint; its eyes; and its fins, thin.
    let scales = sin(along * 105.0) * sin(across * 62.0 + step(0.0, sin(along * 105.0)) * 1.5);
    skin *= 1.0 + 0.10 * scales * (1.0 - in.color.g) * smoothstep(0.9, 0.7, along);
    let eye = length(vec2<f32>((along - 0.925) * 1.0, abs(across) * 0.2 - 0.036));
    skin = mix(skin, vec3<f32>(0.01), smoothstep(0.013, 0.009, eye) * (1.0 - in.color.g));
    skin = mix(skin, skin * vec3<f32>(0.80, 0.76, 0.74), in.color.g);
    pbr_input.material.base_color = vec4<f32>(skin, 1.0);
}

    // The sun comes down bent by the ripples: brighter in a web of lines, and less of it the deeper.
    let s = sun(at, pbr_input.N, in.position.xy);
    let slant = s.toward.xz / max(s.toward.y, 0.3) * 0.62 * deep;
    let lit = clamp(max(s.light.r, s.light.g) / max(lights.directional_lights[0].color.r * view.exposure, 1e-6), 0.0, 1.0);
    let gathered = mix(1.0, web(at.xz + slant, deep, t), lit);
    // Under the roof hardly any of the sky's light comes.
    let dim = mix(1.0, 0.14 + 0.86 * exp(-under(at.xz) * 2.4), wet);
    var color = apply_pbr_lighting(pbr_input);
    color = vec4<f32>(color.rgb * gathered * mix(dim, 1.0, lit), 1.0);

    // What the water takes on the light's way down and up again, and what floats in it gives instead.
    let up = sqrt(1.0 - (1.0 - toward.y * toward.y) / 1.777);
    let through = exp(-pond.takes.xyz * deep * (1.0 / up + 1.2));
    let murk = pond.murk.rgb * (unit() * dim + s.light * 0.045 * mix(1.0, gathered, 0.35));
    color = vec4<f32>(color.rgb * through + murk * (1.0 - through), 1.0);
    return main_pass_post_lighting_processing(pbr_input, color);
}
}

@if(!PREPASS_PIPELINE && FALLS) {
@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let t = globals.time;
    let at = in.world_position.xyz;
    let v = normalize(view.world_position.xyz - at);
    var n = normalize(in.world_normal);
    // What runs down it: streaks that hurry past.
    let fallen = clamp((at.y - pond.level.x) / 0.255, 0.0, 1.0);
    let runs = sqrt(1.0 - fallen) * 9.0 - t * 11.0;
    n = normalize(n + vec3<f32>(0.0, 0.35 * sin(runs * 3.1) + 0.25 * sin(runs * 8.7), 0.0));
    let facing = abs(dot(n, v));
    let gives = 0.04 + 0.96 * pow(1.0 - facing, 4.0);
    let ray = reflect(-v, n);
    // Through its middle one sees what is behind, upside down; at its edges the sky.
    let through = refract(-v, n, 0.75);
    let up = vec3<f32>(0.0, 0.6, 0.0);
    var light = reflected(at, normalize(ray + up * 0.4), 3.0) * gives
        + reflected(at, normalize(through + up), 4.0) * 0.30;
    let s = sun(at, n, in.position.xy);
    light += s.light * (pow(max(dot(ray, s.toward), 0.0), 40.0) * 2.4 + 0.035) + vec3<f32>(0.040, 0.046, 0.050) * unit();
    let hides = clamp(0.22 + gives, 0.0, 1.0);
    var pbr_input = pbr_input_new();
    pbr_input.frag_coord = in.position;
    pbr_input.world_position = in.world_position;
    return main_pass_post_lighting_processing(pbr_input, vec4<f32>(light / hides, hides));
}
}

// --- The depths, and the shadows ---

@if(PREPASS_PIPELINE && PREPASS_FRAGMENT) {
struct Before {
@if(NORMAL_PREPASS)
    @location(0) normal: vec4<f32>,
@if(MOTION_VECTOR_PREPASS)
    @location(1) motion_vector: vec2<f32>,
@if(UNCLIPPED_DEPTH_ORTHO_EMULATION)
    @builtin(frag_depth) frag_depth: f32,
}

@fragment
fn fragment(in: VertexOutput) -> Before {
    var out: Before;
@if(NORMAL_PREPASS)
    out.normal = vec4<f32>(normalize(in.world_normal) * 0.5 + vec3<f32>(0.5), 1.0);
@if(UNCLIPPED_DEPTH_ORTHO_EMULATION)
    out.frag_depth = in.unclipped_depth;
@if(MOTION_VECTOR_PREPASS)
    out.motion_vector = calculate_motion_vector(in.world_position, in.previous_world_position);
    return out;
}
}
