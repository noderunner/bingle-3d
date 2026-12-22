// A sea that floods an area of the board (`sea.rs`): a `StandardMaterial` lit as Bevy lights one,
// so the room, the sky and the lightning shine on it, its waves raised in the vertex shader and
// their slope, foam and depth of color worked out here, per pixel.
//
// The mesh's first texture coordinates are where a point is on the surface, in metres from the
// middle the sea wells up from; the second, where it is on the field (red: how far inside the
// area's outline it lies, as a share of the deepest). The water wells up from the middle out to
// the outline, and drains back the same way: `level.x` says how far it has come.

import bevy_pbr::render::{
    mesh_functions,
    forward_io::{Vertex, VertexOutput, FragmentOutput, decompress_vertex},
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::{apply_pbr_lighting, main_pass_post_lighting_processing},
    view_transformations::position_world_to_clip,
};

struct Sea {
    // How far the flood has come (0 to 1), how wild it is (0 to 1), how far it domes up over
    // what rises (0 to 1), and its clock in seconds.
    level: vec4<f32>,
    // How deep any point of the area lies from its outline, how far its farthest is from the
    // middle, how far out what rises reaches, and how high the still water stands (metres).
    size: vec4<f32>,
    // The water's color, linear; and how much light comes up from under it.
    deep: vec4<f32>,
    // That light, linear; and the flash of the lightning.
    glow: vec4<f32>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(100) var<uniform> sea: Sea;
@group(constants::MATERIAL_BIND_GROUP) @binding(101) var field_texture: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(102) var field_sampler: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(103) var noise_texture: texture_3d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(104) var noise_sampler: sampler;

const TAU: f32 = 6.28318530718;
const FOAM: vec3<f32> = vec3<f32>(0.72, 0.82, 0.82);

fn noise(p: vec3<f32>) -> f32 {
    return textureSampleLevel(noise_texture, noise_sampler, p, 0.0).r;
}

// The noise as small as `often` (its repeats a metre), turned and laid over itself so that no
// repeat of it is seen, and gone to its mean where a pixel, `pixel` metres wide, is too wide to
// show it: from high over the table, only the great shapes are left.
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

// How far inside the water a point is, in metres: from the area's outline, and from the front
// of the flood, a ragged line that runs out from the middle as it comes.
fn inside(p: vec2<f32>, uv: vec2<f32>) -> f32 {
    let from_outline = textureSampleLevel(field_texture, field_sampler, uv, 0.0).r * sea.size.x;
    let ragged = (noise(vec3<f32>(p * 11.0, sea.level.w * 0.12)) - 0.5) * 0.035;
    let front = sea.level.x * (sea.size.y + 0.05) - 0.02;
    return min(from_outline, front - length(p) + ragged);
}

// The height of the water over the board at a point `d` inside it.
fn height(p: vec2<f32>, d: f32) -> f32 {
    let t = sea.level.w;
    let wild = sea.level.y;
    let r = length(p);
    // Bent, so no crest runs straight.
    let bend = vec2<f32>(
        noise(vec3<f32>(p * 7.0, t * 0.11)) - 0.5,
        noise(vec3<f32>(p * 7.0 + 0.37, t * 0.11 + 0.5)) - 0.5,
    ) * 0.05;
    let q = p + bend;
    // Crests that peak and troughs that are broad: four trains of waves across one another.
    var h = 0.0;
    h += (1.0 - abs(sin(dot(q, vec2<f32>(0.86, 0.51)) * 95.0 - t * 5.1))) * 0.36;
    h += (1.0 - abs(sin(dot(q, vec2<f32>(-0.42, 0.91)) * 121.0 - t * 6.0 + 1.3))) * 0.27;
    h += (1.0 - abs(sin(dot(q, vec2<f32>(0.3, -0.95)) * 168.0 - t * 7.4 + 4.1))) * 0.2;
    h += (noise(vec3<f32>(q * 26.0, t * 0.6)) - 0.5) * 0.7;
    // Rings thrown out by what rises.
    let ring = sin(r * 150.0 - t * 11.0) * exp(-r / (sea.size.z * 1.4 + 0.02));
    h += ring * 0.45 * sea.level.z;
    let chop = h * mix(0.25, 1.0, wild);
    let dome = sea.level.z * exp(-pow(r / (sea.size.z * 1.05 + 0.004), 2.0)) * 1.25;
    // Down to the board at its edge.
    let shore = min(0.014, sea.size.x * 0.6);
    let bank = smoothstep(0.0, shore, d);
    return bank * sea.size.w * (0.55 + chop * 0.85 + dome);
}

@vertex
fn vertex(vertex_in: Vertex) -> VertexOutput {
    var out: VertexOutput;
    let vertex = decompress_vertex(vertex_in, vertex_in.instance_index);
    let world_from_local = mesh_functions::get_world_from_local(vertex_in.instance_index);
    var at = vertex.position;
    at.y += height(vertex.uv, inside(vertex.uv, vertex.uv_b));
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
    let t = sea.level.w;
    let wild = sea.level.y;
    let pixel = length(fwidth(p)) * 0.7;
    let d = inside(p, in.uv_b);
    if d <= 0.0 {
        discard;
    }
    var pbr_input = pbr_input_from_standard_material(in, is_front);

    // The slope of the waves, and of the ripples too small for the mesh.
    let e = 0.0009;
    let h = height(p, d);
    let hx = height(p + vec2<f32>(e, 0.0), d);
    let hz = height(p + vec2<f32>(0.0, e), d);
    let fine = vec2<f32>(
        small(p, 85.0, t * 0.9, pixel) - 0.5,
        small(p + 0.41, 85.0, t * 0.9 + 0.3, pixel) - 0.5,
    );
    let slope = vec2<f32>(hx - h, hz - h) / e;
    let local = normalize(vec3<f32>(-slope.x - fine.x * 0.8, 1.0, -slope.y - fine.y * 0.8));
    pbr_input.N = mesh_functions::mesh_normal_local_to_world(local, in.instance_index);
    pbr_input.world_normal = pbr_input.N;

    // Foam: on the crests, torn into lace; along the shore and the flood's front; and boiling
    // round what rises.
    let broad = small(p, 9.0, t * 0.16, pixel);
    let lace = clamp(small(p + fine * 0.0015, 34.0, t * 0.22, pixel) + (broad - 0.5) * 0.7, 0.0, 1.0);
    let grain = small(p, 120.0, t * 0.5, pixel);
    let lift = h / sea.size.w;
    let r = length(p);
    let crest = smoothstep(0.9, 1.75, lift + (lace - 0.5) * 1.1);
    let shore = 1.0 - smoothstep(0.001, 0.009, d + (lace - 0.5) * 0.010);
    let boil = sea.level.z * smoothstep(sea.size.z * 1.9, sea.size.z * 0.7, r + (lace - 0.5) * 0.05);
    var foam = clamp(crest * mix(0.35, 1.0, wild) + shore * 0.9 + boil * 0.7, 0.0, 1.0);
    foam *= smoothstep(0.22, 0.75, lace * 0.55 + grain * 0.35 + foam * 0.45);

    // Dark in the troughs, clearer where a crest is thin.
    let thin = smoothstep(0.55, 1.5, lift);
    let water = sea.deep.rgb * mix(0.45, 2.6, thin * thin);
    pbr_input.material.base_color = vec4<f32>(mix(water, FOAM, foam), 1.0);
    pbr_input.material.perceptual_roughness = mix(0.12, 0.8, foam);
    pbr_input.material.metallic = 0.0;

    var out: FragmentOutput;
    out.color = apply_pbr_lighting(pbr_input);
    // What is coming shines up through it, broken by the waves.
    let caustic = pow(small(p, 30.0, t * 0.5 + 0.7, pixel), 2.0) * 2.2;
    let under = exp(-pow(r / (sea.size.z * 1.5 + 0.004), 2.0)) * (0.35 + caustic) * (1.0 - foam * 0.7);
    var color = out.color.rgb + sea.glow.rgb * under * sea.deep.w;
    // Foam is as white under a storm as under a lamp.
    color += FOAM * vec3<f32>(0.75, 0.95, 1.0) * foam * (0.09 + sea.glow.w * 0.25);
    let covers = smoothstep(0.0, 0.0022, d) * mix(0.93, 1.0, foam);
    out.color = main_pass_post_lighting_processing(pbr_input, vec4<f32>(color, covers));
    return out;
}
