// An engine at work (`engine.rs`): a column of plasma in a flask, coils round it, a globe over it, small
// lamps on it, and the light it throws on the ground, all in one mesh, in the look's light and its metal.
// Nothing lights it and it casts no shadow.
//
// The mesh says what a corner is of in its second texture coordinates: `x` what (0.0 the column, 0.2 a
// coil, 0.4 the globe, 0.6 the glass, 0.8 a lamp, 1.0 the light on the ground) and `y` where on that: how
// far up the column or the glass, which coil, how far up the globe, which lamp (a number of its own from 0
// to 1), how far out over the ground. Its first say where on the whole engine it is: `x` the way round it
// (0 to 1), `y` how high (0 the flask's floor, 1 the globe's top). Its triangles are drawn in their own
// order, what is seen through last.

import bevy_pbr::render::{
    mesh_functions,
    forward_io::{Vertex, decompress_vertex},
    view_transformations::position_world_to_clip,
    mesh_view_bindings::{globals, view},
};

struct Engine {
    body: vec4<f32>,
    hot: vec4<f32>,
    // How long from one pulse to the next, how long it takes to the globe, how long that takes to flare,
    // and how soon it dies down.
    beat: vec4<f32>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> engine: Engine;

const TAU: f32 = 6.28318530718;

struct Lit {
    @builtin(position) position: vec4<f32>,
    @location(0) world_position: vec4<f32>,
    @location(1) world_normal: vec3<f32>,
    @location(2) uv: vec2<f32>,
    @location(3) uv_b: vec2<f32>,
}

@vertex
fn vertex(vertex_in: Vertex) -> Lit {
    var out: Lit;
    var vertex = decompress_vertex(vertex_in, vertex_in.instance_index);
    let world_from_local = mesh_functions::get_world_from_local(vertex_in.instance_index);
    out.world_normal = vec3<f32>(0.0, 1.0, 0.0);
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
    out.uv = vec2<f32>(0.0);
    out.uv_b = vec2<f32>(0.0);
@if(VERTEX_UVS_A)
    out.uv = vertex.uv;
@if(VERTEX_UVS_B)
    out.uv_b = vertex.uv_b;
    return out;
}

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

// How bright the globe is (`engine::globe`, the same sums).
fn globe_light() -> f32 {
    let period = engine.beat.x;
    let flare = engine.beat.z;
    let dies = engine.beat.w;
    let since = globals.time % period - engine.beat.y;
    let past = select(since, since + period, since < 0.0);
    let left = exp(-max(past - flare, 0.0) / dies);
    let up = smoothstep(0.0, flare, past);
    let before = exp(-(period - flare) / dies);
    return before + max(left - before, 0.0) * up;
}

// How much of a pulse is so high up the engine now: brightest at its head, and a tail under it that
// fades as the globe takes it in.
fn pulse(high: f32) -> f32 {
    let since = globals.time % engine.beat.x;
    let along = since / engine.beat.y;
    let head = along * along * (3.0 - 2.0 * min(along, 1.0)) * 1.05 - 0.05;
    let ahead = high - head;
    let shape = select(exp(ahead * 3.2), exp(-ahead * ahead * 260.0), ahead > 0.0);
    let fades = 1.0 - smoothstep(engine.beat.y * 0.9, engine.beat.y + engine.beat.w * 1.4, since);
    return shape * fades * smoothstep(0.0, 0.25, since);
}

// A line drawn at every whole number of `x`, so many of them wide, as wide on the screen at the least.
fn lines(x: f32, wide: f32) -> f32 {
    let soft = max(fwidth(x), 1e-4);
    let off = abs(fract(x + 0.5) - 0.5);
    // Too fine to be told apart from here, it is as light all over as they are together.
    let drawn = 1.0 - smoothstep(wide * 0.5, wide * 0.5 + soft * 1.2, off);
    return mix(drawn, wide, smoothstep(0.35, 0.8, soft));
}

@fragment
fn fragment(in: Lit) -> @location(0) vec4<f32> {
    let t = globals.time;
    let what = in.uv_b.x;
    let high = clamp(in.uv.y, 0.0, 1.0);
    let round = in.uv.x;
    let normal = normalize(in.world_normal);
    let to_eye = normalize(view.world_position - in.world_position.xyz);
    let facing = clamp(dot(normal, to_eye), 0.0, 1.0);
    let hot = engine.hot.rgb;
    let white = vec3<f32>(dot(hot, vec3<f32>(0.4)));
    let globe = globe_light();

    // The column: gas that streams up, twisted into strands, white at its heart as a pulse goes by.
    if what < 0.1 {
        let a = round * TAU;
        let p = vec3<f32>(cos(a) * 1.7, high * 9.0 - t * 2.4, sin(a) * 1.7);
        let gas = cloud(p) * 0.62 + cloud(p * 2.3 + vec3<f32>(3.1, -t * 2.2, 1.7)) * 0.38;
        let strand = sin(a * 2.0 + high * 16.0 - t * 3.6 + gas * 4.0) * 0.5 + 0.5;
        let beat = pulse(high);
        let heat = 0.34 + gas * 0.5 + strand * strand * 0.35 + beat * 1.5;
        let heart = smoothstep(0.35, 1.0, facing);
        let color = hot * heat * (0.55 + 0.6 * heart)
            + white * heart * (smoothstep(0.75, 1.5, heat) * 0.8 + beat * 0.7);
        return vec4<f32>(color, 0.92);
    }
    // A coil: dark metal, its edge caught by the light within, lit as the pulse goes through it.
    if what < 0.3 {
        let beat = pulse(high);
        let sky = 0.35 + 0.65 * (normal.y * 0.5 + 0.5);
        let edge = pow(1.0 - facing, 2.0);
        let color = engine.body.rgb * sky * 0.8 + hot * (0.10 + 0.35 * edge + beat * 1.35)
            + white * beat * beat * 0.7;
        return vec4<f32>(color, 1.0);
    }
    // The globe: a net of light over a ball of it, turning slowly.
    if what < 0.5 {
        let up = in.uv_b.y;
        let across = round * 12.0 + t * 0.14;
        // The lines that run up it meet at its top: fewer of them are drawn there.
        let near_top = smoothstep(0.0, 0.10, min(up, 1.0 - up));
        let net = max(lines(across, 0.10) * near_top, lines(up * 7.0, 0.09));
        let rim = pow(1.0 - facing, 2.2);
        let p = in.world_normal * 2.6 + vec3<f32>(0.0, -t * 0.5, t * 0.17);
        let within = cloud(p) * 0.6 + cloud(p * 2.1) * 0.4;
        let ball = 0.16 + within * 0.32 + globe * (0.55 + 0.35 * facing);
        let color = hot * (ball + rim * (0.5 + 0.6 * globe) + net * (0.75 + 1.6 * globe))
            + white * (net * (0.12 + 0.7 * globe) + globe * globe * facing * facing * 0.45);
        return vec4<f32>(color, 0.72);
    }
    // The glass: hardly there but at its edge, the light within caught in it.
    if what < 0.7 {
        let rim = pow(1.0 - facing, 3.0);
        let shine = pow(max(dot(normal, normalize(to_eye + vec3<f32>(-0.45, 0.85, 0.35))), 0.0), 90.0);
        let glass = mix(engine.body.rgb, vec3<f32>(0.75, 0.82, 0.9), 0.5);
        let color = glass * rim * 0.42 + vec3<f32>(0.8) * shine
            + hot * (0.03 + rim * (0.18 + 0.75 * pulse(high)));
        return vec4<f32>(color, 0.03 + rim * 0.22 + shine * 0.5);
    }
    // A lamp: on for a while, off for a while, each at a pace of its own, none faster than once a second.
    if what < 0.9 {
        let who = in.uv_b.y;
        let turn = sin(t * TAU / (2.1 + 3.4 * fract(who * 7.3)) + who * 37.0);
        let on = smoothstep(-0.25, 0.25, turn);
        let amber = vec3<f32>(1.0, 0.46, 0.08);
        let green = vec3<f32>(0.2, 1.0, 0.38);
        let color = mix(amber, green, step(0.55, fract(who * 3.7)));
        return vec4<f32>(color * mix(0.12, 1.7, on) * (0.6 + 0.4 * facing), 1.0);
    }
    // Its light on the ground: brighter as the globe is, a ring going out from it as that flares.
    let far = in.uv_b.y;
    let since = (globals.time % engine.beat.x) - engine.beat.y;
    let past = select(since, since + engine.beat.x, since < 0.0);
    let ring = exp(-pow((far - past * 0.55) * 11.0, 2.0)) * (1.0 - smoothstep(0.2, 1.7, past));
    let fall = (1.0 - far) * (1.0 - far);
    let color = hot * (fall * (0.16 + 0.55 * globe) + ring * (1.0 - far) * 0.35);
    return vec4<f32>(color, 0.0);
}
