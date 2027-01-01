// The water a piece takes others down into, or comes up out of (`depths.rs`), over the area it is in: a
// `StandardMaterial` lit as Bevy lights one, raised in the vertex shader, its slope, foam and paint worked
// out here, per pixel. It is nearly black, and turns: arms of foam wind into the middle, and there is an
// eddy where each of the others goes under. And, before there is any water, the shadow of what passes under
// the area, on the ground itself.
//
// The mesh's first texture coordinates are where a point is on the surface, in metres from the middle; the
// second, where it is on the field (red: how far inside the area's outline it lies, as a share of the
// deepest).

import bevy_pbr::render::{
    mesh_functions,
    forward_io::{Vertex, VertexOutput, FragmentOutput, decompress_vertex},
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::{apply_pbr_lighting, main_pass_post_lighting_processing},
    view_transformations::position_world_to_clip,
};

const SPOTS: u32 = 14u;
const DRY: u32 = 4u;

struct Dark {
    // How far the flood has come, how wild it is, how far it bulges over what is about to break out of it
    // (0 to 1 each), and its clock in seconds.
    level: vec4<f32>,
    // How deep any point of the area lies from its outline, how far its farthest is from the middle, how
    // far out the piece reaches, and how high the still water stands (metres).
    size: vec4<f32>,
    // How hard it turns, how still and dark it lies (0 to 1 each), and how far out the swell has run
    // (metres) and how high it stands (0 to 1).
    moves: vec4<f32>,
    // How far round it has gone so far, in radians; the rest is not used.
    gone: vec4<f32>,
    // The shadow under it: where its middle is, how far it reaches (metres), and how much of it is seen.
    shade: vec4<f32>,
    // The water's paint, linear; and what is left of all of it.
    deep: vec4<f32>,
    // The light from under it, linear, and how much of it comes up.
    glow: vec4<f32>,
    // Where each of the others goes under or lands (metres), how hard the water turns there or was struck,
    // and how long since it closed over it or was struck (seconds, less than nought before).
    spots: array<vec4<f32>, SPOTS>,
    // What is built there and stays, which the water goes round: where its middle is and how far it reaches
    // (metres; none where that is nought).
    dry: array<vec4<f32>, DRY>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(100) var<uniform> dark: Dark;
@group(constants::MATERIAL_BIND_GROUP) @binding(101) var field_texture: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(102) var field_sampler: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(103) var noise_texture: texture_3d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(104) var noise_sampler: sampler;

const TAU: f32 = 6.28318530718;
const FOAM: vec3<f32> = vec3<f32>(0.44, 0.53, 0.53);

fn noise(p: vec3<f32>) -> f32 {
    return textureSampleLevel(noise_texture, noise_sampler, p, 0.0).r;
}

// The noise as small as `often` (its repeats a metre), laid over itself turned so that no repeat of it is
// seen, and gone to its mean where a pixel, `pixel` metres wide, is too wide to show it.
fn small(p: vec2<f32>, often: f32, t: f32, pixel: f32) -> f32 {
    let seen = 1.0 - smoothstep(0.04, 0.14, pixel * often);
    if seen <= 0.0 {
        return 0.5;
    }
    let a = vec2<f32>(p.x * 0.8 - p.y * 0.6, p.x * 0.6 + p.y * 0.8) * often;
    let b = vec2<f32>(p.x * 0.28 + p.y * 0.96, p.y * 0.28 - p.x * 0.96) * often * 0.71;
    let both = noise(vec3<f32>(a, t)) + noise(vec3<f32>(b + 0.37, t * 0.8 + 0.43)) - 1.0;
    return 0.5 + both * 0.62 * seen;
}

// How far inside the water a point is, in metres, `outline` being how far it is inside the area: and from
// the front of the flood, a ragged line that runs out from the middle as it comes.
fn inside(p: vec2<f32>, outline: f32) -> f32 {
    let ragged = (noise(vec3<f32>(p * 11.0, dark.level.w * 0.12)) - 0.5) * 0.035;
    let front = dark.level.x * (dark.size.y + 0.05) - 0.02;
    var d = min(outline, front - length(p) + ragged);
    for (var i = 0u; i < DRY; i++) {
        let built = dark.dry[i];
        if built.z > 0.0 {
            d = min(d, distance(p, built.xy) - built.z);
        }
    }
    return d;
}

fn outline_of(uv: vec2<f32>) -> f32 {
    return textureSampleLevel(field_texture, field_sampler, uv, 0.0).r * dark.size.x;
}

// How far the water has gone round at a place so far from the middle, in radians: faster the nearer, though
// never so much faster that what floats on it is drawn out to nothing.
fn wound(r: f32) -> f32 {
    let near = dark.size.z * 0.9 + 0.006;
    return dark.gone.x * (0.55 + 0.45 * near / (r + near));
}

// How near the crest of one of its arms a place is, from 0 to 1: two that wind in, neither as broad nor as
// whole as the other, and threads between them. All of it goes round as one.
fn arm(p: vec2<f32>, r: f32) -> f32 {
    let a = atan2(p.y, p.x) - dark.gone.x;
    let far = log(r / (dark.size.z + 0.004) + 0.35);
    let bends = a + 3.3 * far;
    // Drawn out along the arms: nowhere does it meet itself, for it is taken from a ring.
    let way = vec2<f32>(cos(bends), sin(bends));
    let broken = noise(vec3<f32>(way * 0.32 + 0.5, far * 0.45));
    let threads = noise(vec3<f32>(way * 1.15, far * 0.9 + 0.3));
    let arms = 0.5 + 0.5 * sin(2.0 * bends + 1.4 * (broken - 0.5) + 0.8 * sin(bends));
    return clamp(0.62 * arms * (0.45 + 1.1 * broken) + 0.72 * (threads - 0.18), 0.0, 1.0);
}

// The height of the water over the board at a point `d` inside it.
fn height(p: vec2<f32>, d: f32) -> f32 {
    let t = dark.level.w;
    let wild = dark.level.y;
    let turns = dark.moves.x;
    let calm = dark.moves.y;
    let still = dark.size.w;
    let reach = dark.size.z;
    let r = length(p);
    let bend = vec2<f32>(
        noise(vec3<f32>(p * 7.0, t * 0.11)) - 0.5,
        noise(vec3<f32>(p * 7.0 + 0.37, t * 0.11 + 0.5)) - 0.5,
    ) * 0.05;
    let q = p + bend;
    // A slow chop, that it is never quite without until it lies still.
    var h = 0.0;
    h += (1.0 - abs(sin(dot(q, vec2<f32>(0.86, 0.51)) * 95.0 - t * 4.1))) * 0.34;
    h += (1.0 - abs(sin(dot(q, vec2<f32>(-0.42, 0.91)) * 121.0 - t * 5.0 + 1.3))) * 0.26;
    h += (noise(vec3<f32>(q * 26.0, t * 0.5)) - 0.5) * 0.6;
    h *= mix(0.22, 1.0, wild) * (1.0 - calm);
    // The arms stand a little over the rest, and all of it falls away into the middle.
    let far = reach * 1.15 + 0.004;
    h += turns * 0.42 * (arm(p, r) - 0.4) * exp(-r / (far * 3.0)) * smoothstep(0.2 * far, far, r);
    let hole = turns * (1.0 - smoothstep(0.0, far, r));
    h += turns * 0.32 * exp(-pow((r - far * 1.35) / (far * 0.6), 2.0));
    // Each eddy, and the rings that run out where one went under or landed.
    for (var i = 0u; i < SPOTS; i++) {
        let spot = dark.spots[i];
        if spot.z <= 0.0 {
            continue;
        }
        let apart = distance(p, spot.xy);
        let own = 0.42 * reach + 0.004;
        let since = spot.w;
        let open = spot.z * (1.0 - smoothstep(-0.1, 0.35, since));
        h -= 0.75 * open * exp(-pow(apart / own, 2.0));
        h += 0.30 * open * exp(-pow((apart - 1.6 * own) / (0.5 * own), 2.0));
        if since > 0.0 && since < 1.4 {
            let front = 0.075 * since + 0.002;
            let ring = exp(-pow((apart - front) / 0.0045, 2.0)) - 0.4 * exp(-pow((apart - front + 0.008) / 0.005, 2.0));
            h += 0.75 * spot.z * ring * exp(-2.4 * since);
        }
    }
    // The swell, from the middle to the edge; and what bulges over what is coming.
    let front = (r - dark.moves.z) / 0.013;
    h += 1.25 * dark.moves.w * exp(-front * front);
    let bank = smoothstep(0.0, min(0.014, dark.size.x * 0.6), d);
    let bulge = dark.level.z * exp(-pow(r / (reach * 1.0 + 0.004), 2.0)) * 0.5 * reach;
    return bank * (still * max(0.55 * (1.0 - 0.85 * hole) + h * 0.8, 0.03) + bulge);
}

// How much of the shadow lies on a place: long, and not quite any one thing.
fn shadow(p: vec2<f32>) -> f32 {
    let apart = p - dark.shade.xy;
    let wide = dark.shade.z;
    // Along the way it comes, and across it.
    let along = vec2<f32>(0.86, 0.50);
    let q = vec2<f32>(dot(apart, along), dot(apart, vec2<f32>(-along.y, along.x)));
    let t = dark.level.w;
    // What it swims with, spread out behind it and beating.
    let spread = 0.62 + 0.30 * smoothstep(0.3, -1.0, q.x / wide) * (1.0 + 0.25 * sin(t * 4.0));
    let edge = (noise(vec3<f32>(p * 6.0, t * 0.25)) - 0.5) * 0.35;
    let r = length(vec2<f32>(q.x / wide, q.y / (wide * spread))) + edge;
    return (1.0 - smoothstep(0.55, 1.05, r)) * dark.shade.w;
}

@vertex
fn vertex(vertex_in: Vertex) -> VertexOutput {
    var out: VertexOutput;
    let vertex = decompress_vertex(vertex_in, vertex_in.instance_index);
    let world_from_local = mesh_functions::get_world_from_local(vertex_in.instance_index);
    var at = vertex.position;
    let d = inside(vertex.uv, outline_of(vertex.uv_b));
    at.y += select(0.0, height(vertex.uv, d), d > 0.0);
    out.world_position = mesh_functions::mesh_position_local_to_world(
        world_from_local,
        vec4<f32>(at, 1.0),
    );
    out.position = position_world_to_clip(out.world_position.xyz);
    out.world_normal = mesh_functions::mesh_normal_local_to_world(
        vec3<f32>(0.0, 1.0, 0.0),
        vertex_in.instance_index,
    );
    out.uv = vertex.uv;
    out.uv_b = vertex.uv_b;
@if(VERTEX_OUTPUT_INSTANCE_INDEX)
    out.instance_index = vertex_in.instance_index;
@if(VISIBILITY_RANGE_DITHER)
    out.visibility_range_dither = mesh_functions::get_visibility_range_dither_level(
        vertex_in.instance_index,
        world_from_local[3],
    );
    return out;
}

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    let p = in.uv;
    let t = dark.level.w;
    let wild = dark.level.y;
    let turns = dark.moves.x;
    let calm = dark.moves.y;
    let reach = dark.size.z;
    let left = dark.deep.w;
    let pixel = length(fwidth(p)) * 0.7;
    let outline = outline_of(in.uv_b);
    let d = inside(p, outline);
    let shaded = shadow(p) * smoothstep(0.0, 0.004, outline);
    if outline <= 0.0 || (d <= 0.0 && shaded <= 0.003) {
        discard;
    }
    var pbr_input = pbr_input_from_standard_material(in, is_front);
    if d <= 0.0 {
        // On the ground: the shadow alone.
        var dry: FragmentOutput;
        dry.color = main_pass_post_lighting_processing(pbr_input, vec4<f32>(vec3<f32>(0.0), 0.80 * shaded * left));
        return dry;
    }

    // The slope of the water, and of the ripples too small for the mesh, which are carried round with it.
    let e = 0.0009;
    let h = height(p, d);
    let hx = height(p + vec2<f32>(e, 0.0), d);
    let hz = height(p + vec2<f32>(0.0, e), d);
    let r = length(p);
    let far = reach * 1.15 + 0.004;
    let w = wound(r);
    let c = cos(-w);
    let s = sin(-w);
    // Where this water was before it was carried round, and drawn out along its way.
    let q = vec2<f32>(p.x * c - p.y * s, p.x * s + p.y * c);
    let fine = vec2<f32>(
        small(q, 85.0, t * 0.7, pixel) - 0.5,
        small(q + 0.41, 85.0, t * 0.7 + 0.3, pixel) - 0.5,
    ) * (1.0 - 0.85 * calm);
    let slope = vec2<f32>(hx - h, hz - h) / e;
    let local = normalize(vec3<f32>(-slope.x - fine.x * 0.7, 1.0, -slope.y - fine.y * 0.7));
    pbr_input.N = mesh_functions::mesh_normal_local_to_world(local, in.instance_index);
    pbr_input.world_normal = pbr_input.N;

    // Foam: in long threads on the arms, along the shore, round each eddy, on the swell, and where it is
    // wild.
    let lace = clamp(small(q + fine * 0.0015, 34.0, t * 0.12, pixel) + (small(q, 9.0, t * 0.10, pixel) - 0.5) * 0.7, 0.0, 1.0);
    let grain = small(q, 120.0, t * 0.3, pixel);
    let winds = arm(p, r);
    let thread = smoothstep(0.56, 0.86, winds + (lace - 0.5) * 0.50) * exp(-r / (far * 3.2)) * smoothstep(0.25 * far, 0.9 * far, r);
    let lift = (h - 0.0) / dark.size.w;
    let crest = smoothstep(0.9, 1.7, lift + (lace - 0.5) * 1.1) * wild;
    let shore = 1.0 - smoothstep(0.001, 0.007, d + (lace - 0.5) * 0.010);
    let front = (r - dark.moves.z) / 0.011;
    let swell = dark.moves.w * exp(-front * front);
    let boil = dark.level.z * smoothstep(reach * 1.45, reach * 0.35, r + (lace - 0.5) * 0.06);
    var eddies = 0.0;
    for (var i = 0u; i < SPOTS; i++) {
        let spot = dark.spots[i];
        if spot.z <= 0.0 {
            continue;
        }
        let to = p - spot.xy;
        let apart = length(to);
        let own = 0.42 * reach + 0.004;
        let since = spot.w;
        let open = spot.z * (1.0 - smoothstep(0.0, 0.5, since));
        let a = atan2(to.y, to.x);
        let curl = 0.5 + 0.5 * sin(2.0 * a - t * 9.0 + 5.0 * log(apart / own + 0.3));
        eddies += open * smoothstep(0.45, 0.95, curl + (lace - 0.5) * 0.6) * exp(-pow(apart / (1.9 * own), 2.0));
        // Where it closed, a patch of froth that thins out.
        let closed = smoothstep(-0.1, 0.1, since) * exp(-1.8 * max(since, 0.0)) * spot.z;
        eddies += 1.3 * closed * (1.0 - smoothstep(own * 0.6, own * 1.9 + 0.012 * max(since, 0.0), apart));
    }
    var foam = clamp(thread * turns * 0.85 + crest * 0.6 + shore * 0.55 * (1.0 - calm) + swell * 0.75 + boil * 0.62 + min(eddies * 0.55, 0.7), 0.0, 1.0);
    foam *= smoothstep(0.30, 0.80, lace * 0.62 + grain * 0.36 + foam * 0.30);
    foam *= 1.0 - 0.9 * calm;

    // Darker the nearer the middle, where it goes down farther than the light does.
    let thin = smoothstep(0.55, 1.5, lift);
    let down = turns * exp(-pow(r / (far * 0.9), 2.0));
    var water = dark.deep.rgb * mix(0.35, 2.0, thin * thin) * (1.0 - 0.9 * down) * (1.0 - 0.6 * calm);
    water *= 1.0 - 0.85 * shaded;
    pbr_input.material.base_color = vec4<f32>(mix(water, FOAM, foam), 1.0);
    // Flat as a mirror at last, but one in the dark.
    pbr_input.material.perceptual_roughness = mix(mix(0.14, 0.30, calm), 0.8, foam);
    pbr_input.material.metallic = 0.0;

    var out: FragmentOutput;
    out.color = apply_pbr_lighting(pbr_input);
    // What is under it shines up through it, broken by the water.
    let caustic = pow(small(p, 30.0, t * 0.5 + 0.7, pixel), 2.0) * 2.2;
    let under = exp(-pow(r / (reach * 1.05 + 0.003), 2.0)) * (0.12 + caustic) * (1.0 - foam * 0.8);
    var color = out.color.rgb * (1.0 - 0.45 * calm) + dark.glow.rgb * under * dark.glow.w * 0.34;
    color += FOAM * foam * 0.035;
    let wet = smoothstep(0.0, 0.0022, d) * mix(0.95, 1.0, foam);
    let covers = max(wet, 0.80 * shaded) * left;
    out.color = main_pass_post_lighting_processing(pbr_input, vec4<f32>(color, covers));
    return out;
}
