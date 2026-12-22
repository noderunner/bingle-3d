// A material that burns (`flame.rs`): a flame's mesh, drawn as a cel is inked, in two paints: its
// dark body, and the light licking up it and along its edge. No light falls on it and it casts no
// shadow: it is light.
//
// The mesh says where on the flame a vertex is, in its first texture coordinates: `y` how high
// (0 where it is rooted, 1 at the tip of the tallest tongue) and `x` the way round it (0 to 1).
// Its second, where it has them, say which tongue a vertex is of (`x`, each its own number
// from 0 to 1) and how far up that tongue it is (`y`). A mesh with neither is drawn still.
//
// How strong it burns is the mesh's tag (`flame.rs`, `Burning`): none burns full, 1 is only a
// wisp of smoke, grey, thin and broken into puffs as it rises, and from 2 up a flame as strong
// as the tag is over 2, in thousandths, the weaker the dimmer.
//
// It moves in the vertex shader: each tongue leans one way and another at a pace of its own,
// more the higher up it, its tip stretching and sinking, and a ripple running up its skin. All
// of it in proportion to how high the vertex stands over the model's foot, so a flame drawn at
// any size burns the same.

import bevy_pbr::render::{
    mesh_functions,
    forward_io::{Vertex, decompress_vertex},
    view_transformations::position_world_to_clip,
    mesh_view_bindings::{globals, view},
};

struct Flame {
    // Its body, linear: the dark of it.
    body: vec4<f32>,
    // Its light, linear: what licks up it and edges it. May be brighter than white.
    hot: vec4<f32>,
    // How fast it burns (x, 1 as it is drawn), how far it leans (y, 1 as it is drawn), and
    // whether it is a place's fire (z, 0 or 1): light, not ink (`airy`).
    motion: vec4<f32>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> flame: Flame;

const TAU: f32 = 6.28318530718;
// Smoke's two greys, linear: its body, and its edge where light catches it.
const SMOKE_BODY: vec3<f32> = vec3<f32>(0.09, 0.088, 0.1);
const SMOKE_LIGHT: vec3<f32> = vec3<f32>(0.34, 0.33, 0.37);

// What the vertex shader hands on: Bevy's own, less what a flame does not use, and how it burns.
struct Burnt {
    @builtin(position) position: vec4<f32>,
    @location(0) world_position: vec4<f32>,
    // Nothing (all nought) where the mesh has no normals.
    @location(1) world_normal: vec3<f32>,
    @location(2) uv: vec2<f32>,
    @location(3) uv_b: vec2<f32>,
    // How strong it burns (x, 0 to 1), and whether it is smoke (y, 0 or 1).
    @location(4) @interpolate(flat) burns: vec2<f32>,
}

// How strong a mesh burns, and whether it is smoke, by its tag.
fn burning(instance_index: u32) -> vec2<f32> {
    let tag = mesh_functions::get_tag(instance_index);
    if tag == 0u {
        return vec2<f32>(1.0, 0.0);
    }
    if tag == 1u {
        return vec2<f32>(0.0, 1.0);
    }
    return vec2<f32>(min(f32(tag - 2u) / 1000.0, 1.0), 0.0);
}

@vertex
fn vertex(vertex_in: Vertex) -> Burnt {
    var out: Burnt;
    var vertex = decompress_vertex(vertex_in, vertex_in.instance_index);
    let burns = burning(vertex_in.instance_index);
    let smoke = burns.y;

    // How high on the flame, which tongue, and how far up it.
    var high = 0.0;
    var who = 0.0;
@if(VERTEX_UVS_A)
    high = clamp(vertex.uv.y, 0.0, 1.0);
@if(VERTEX_UVS_A)
    who = vertex.uv.x;
    var up = high;
@if(VERTEX_UVS_B)
    who = vertex.uv_b.x;
@if(VERTEX_UVS_B)
    up = clamp(vertex.uv_b.y, 0.0, 1.0);

    // Smoke drifts slower than a flame flickers, and sways wider, being drawn thinner.
    let t = globals.time * flame.motion.x * mix(1.0, 0.35, smoke);
    let phase = who * 41.0;
    // As much as the vertex stands over the model's foot, so it is the same at any size.
    let reach = max(vertex.position.y, 0.0) * flame.motion.y * mix(1.0, 2.6, smoke);
    let lean = up * up;
    // Smoke curls as it rises.
    vertex.position.x += sin(high * 7.0 - t * 1.6 + phase) * high * reach * 0.12 * smoke;
    vertex.position.z += cos(high * 5.0 - t * 1.3 + phase) * high * reach * 0.12 * smoke;
    let sway = vec2<f32>(
        sin(t * 3.1 + phase) * 0.62 + sin(t * 5.7 + phase * 1.7 + high * 5.0) * 0.38,
        cos(t * 2.6 + phase * 1.3) * 0.62 + sin(t * 4.9 + phase * 2.1 + high * 4.0) * 0.38,
    );
    vertex.position.x += sway.x * lean * reach * 0.2;
    vertex.position.z += sway.y * lean * reach * 0.2;
    // The tip stretching and sinking.
    vertex.position.y += (sin(t * 6.3 + phase * 2.3) * 0.5 + sin(t * 9.1 + phase) * 0.5)
        * lean * up * reach * 0.13;
@if(VERTEX_NORMALS)
    vertex.position += normalize(vertex.normal)
        * sin(high * 15.0 - t * 7.0 + phase)
        * smoothstep(0.03, 0.35, up) * (1.0 - up * 0.6) * reach * 0.045;

    let world_from_local = mesh_functions::get_world_from_local(vertex_in.instance_index);
    out.world_normal = vec3<f32>(0.0);
@if(VERTEX_NORMALS)
    out.world_normal = mesh_functions::mesh_normal_local_to_world(
        vertex.normal,
        vertex_in.instance_index
    );
    out.world_position = mesh_functions::mesh_position_local_to_world(
        world_from_local,
        vec4<f32>(vertex.position, 1.0)
    );
    out.position = position_world_to_clip(out.world_position.xyz);
    out.uv = vec2<f32>(0.0, 0.5);
@if(VERTEX_UVS_A)
    out.uv = vertex.uv;
    out.uv_b = vec2<f32>(0.0);
@if(VERTEX_UVS_B)
    out.uv_b = vertex.uv_b;
    out.burns = burns;
    return out;
}

// A step from 0 to 1 at `edge`, softened over a pixel or so, as a cel's ink meets its paint.
fn inked(x: f32, edge: f32) -> f32 {
    let soft = max(fwidth(x), 1e-4);
    return clamp((x - edge) / soft + 0.5, 0.0, 1.0);
}

// Noise that is the same at the same place: a lattice of random numbers, smoothed between.
fn speckle(p: vec3<f32>) -> f32 {
    let q = fract(p * vec3<f32>(0.1031, 0.1030, 0.0973));
    let r = q + dot(q, q.yxz + 33.33);
    return fract((r.x + r.y) * r.z);
}

fn cloud(p: vec3<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let s = f * f * (3.0 - 2.0 * f);
    let a = mix(speckle(i), speckle(i + vec3<f32>(1.0, 0.0, 0.0)), s.x);
    let b = mix(speckle(i + vec3<f32>(0.0, 1.0, 0.0)), speckle(i + vec3<f32>(1.0, 1.0, 0.0)), s.x);
    let c = mix(speckle(i + vec3<f32>(0.0, 0.0, 1.0)), speckle(i + vec3<f32>(1.0, 0.0, 1.0)), s.x);
    let d = mix(speckle(i + vec3<f32>(0.0, 1.0, 1.0)), speckle(i + vec3<f32>(1.0, 1.0, 1.0)), s.x);
    return mix(mix(a, b, s.y), mix(c, d, s.y), s.z);
}

// A place's fire: burning gas, seen through, brightest where there is most of it to look
// through. Its light low down and in the thick of it, and the color of its body where it thins
// and goes out. Laid over what is behind it (premultiplied), hiding only a little of that.
fn airy(in: Burnt, t: f32) -> vec4<f32> {
    let up = clamp(in.uv_b.y, 0.0, 1.0);
    var through = 1.0;
    if dot(in.world_normal, in.world_normal) > 0.0 {
        through = abs(dot(normalize(in.world_normal), normalize(view.world_position - in.world_position.xyz)));
    }
    // Torn as it rises: noise drawn out upward and carried up, faster in the finer.
    let p = in.world_position.xyz * vec3<f32>(11.0, 5.0, 11.0) + in.uv_b.x * 31.0;
    let torn = cloud(p - vec3<f32>(0.0, t * 4.2, 0.0)) * 0.62
        + cloud(p * 2.3 - vec3<f32>(0.0, t * 9.5, 0.0)) * 0.38;
    let whole = pow(smoothstep(0.02, 1.0, through), 1.25) * smoothstep(0.0, 0.10, up);
    let thick = whole * clamp(1.15 - up * 1.05 + (torn - 0.5) * 2.4, 0.0, 1.0);
    let heat = thick * (1.18 - up * 0.80) + (torn - 0.5) * 0.45;

    let out_of = flame.body.rgb * 7.0;
    var color = mix(out_of, flame.hot.rgb, smoothstep(0.10, 0.52, heat));
    // White at its heart.
    color += vec3<f32>(dot(flame.hot.rgb, vec3<f32>(0.34))) * smoothstep(0.62, 1.10, heat);
    let burns = mix(0.4, 1.0, in.burns.x);
    return vec4<f32>(color * thick * 0.66 * burns, thick * 0.26);
}

@fragment
fn fragment(in: Burnt) -> @location(0) vec4<f32> {
    let strength = in.burns.x;
    let smoke = in.burns.y;
    let t = globals.time * flame.motion.x * mix(1.0, 0.35, smoke);
    let high = clamp(in.uv.y, 0.0, 1.0);
    let round = in.uv.x;
    let who = in.uv_b.x;

    // Smoke in puffs, rising, fewer and smaller the higher up, and gone at its top.
    if smoke > 0.5 {
        let puff = sin(high * 13.0 - t * 2.4 + who * 9.0 + round * 2.0) * 0.5 + 0.5;
        if puff < high * 1.1 - 0.1 {
            discard;
        }
    }

    if flame.motion.z > 0.5 && smoke < 0.5 {
        return airy(in, t);
    }

    // How edge-on this is seen: a flame is lightest along its outline.
    var rim = 0.0;
    if dot(in.world_normal, in.world_normal) > 0.0 {
        rim = 1.0 - abs(dot(normalize(in.world_normal), normalize(view.world_position - in.world_position.xyz)));
    }

    // Licks of light climbing it, slanting one way and the other, each tongue's its own.
    let a = round * TAU + who * 17.0;
    let licks = sin(a * 3.0 + high * 11.0 - t * 5.0) * 0.55
        + sin(a * 5.0 - high * 17.0 + t * 3.4 + 1.3) * 0.45;
    // Hottest at its edge and where a lick is, cooler up the middle of it; a weak flame has
    // less light in it, and that less bright.
    let heat = rim * 1.25 + licks * 0.3 + (1.0 - high) * 0.1 - (1.0 - strength) * 0.3;
    let hot = flame.hot.rgb * mix(0.45, 1.0, strength);

    // Three paints: the body, the body half way to its light, and the light; smoke's in greys.
    let body = mix(flame.body.rgb, SMOKE_BODY, smoke);
    let light = mix(hot, SMOKE_LIGHT, smoke);
    let ember = mix(body, light, 0.3);
    var color = mix(body, ember, inked(heat, 0.5));
    color = mix(color, light, inked(heat, 0.92));
    return vec4<f32>(color, 1.0);
}
