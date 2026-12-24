// What drifts in the dark as something awakens in it (`umbra.rs`): motes drawn in to it from all round;
// and the embers the great eye throws out as it opens, which rise, turning, and burn out. One mesh of
// quads, each placed here from numbers of its own and the scene's clock, turned to whoever looks.
//
// A quad's position is three numbers of its own (0 to 1); its first texture coordinates which
// corner this is (0 or 1 each way); its second what kind it is of (`KIND_...`) and a fourth
// number of its own.

import bevy_pbr::render::{
    forward_io::{Vertex, decompress_vertex},
    view_transformations::position_world_to_clip,
    mesh_view_bindings::view,
};

struct Umbra {
    // Where the foot of what awakens is in the world, and the clock in seconds.
    foot: vec4<f32>,
    // How far it reaches and how tall it is, how much smoke there is about it, and when the great eye
    // opens.
    size: vec4<f32>,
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
    // Where the first corner (x, z) of the area's distances is from the foot, and how far they reach.
    lies: vec4<f32>,
    // How deep in the area any place is, how far its farthest corner is from the foot, and how high over
    // that the air is clear of what stands beside it.
    keeps: vec4<f32>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> umbra: Umbra;
@group(constants::MATERIAL_BIND_GROUP) @binding(1) var noise_texture: texture_3d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(2) var noise_sampler: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(3) var inside_texture: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(4) var inside_sampler: sampler;

struct Mote {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
    // How much of it is seen.
    @location(1) @interpolate(flat) seen: f32,
    @location(2) @interpolate(flat) lit: vec3<f32>,
}

const TAU: f32 = 6.28318530718;
const KIND_DRAWN: f32 = 0.0;

// How far inside the area a place is (x, z from the foot), in metres: nothing outside it.
fn inside_area(p: vec2<f32>) -> f32 {
    let at = (p - umbra.lies.xy) / umbra.lies.zw;
    return textureSampleLevel(inside_texture, inside_sampler, at, 0.0).r * umbra.keeps.x;
}

@vertex
fn vertex(vertex_in: Vertex) -> Mote {
    var out: Mote;
    let vertex = decompress_vertex(vertex_in, vertex_in.instance_index);
    let own = vertex.position;
    let kind = vertex.uv_b.x;
    let who = vertex.uv_b.y;
    let corner = vertex.uv * 2.0 - 1.0;
    let t = umbra.foot.w;
    let reach = umbra.size.x;
    let tall = umbra.size.y;
    let burns = umbra.fire.w;

    let a = TAU * own.x;
    var at = vec3<f32>(0.0);
    var goes = vec3<f32>(0.0);
    var size = 0.0;
    var seen = 0.0;
    var lit = vec3<f32>(0.0);
    if kind < KIND_DRAWN + 0.5 {
        // In from all round, the faster the nearer.
        let k = fract(t * (0.16 + 0.12 * who) + own.z);
        let left_of = 1.0 - k * k;
        let far = reach * (0.35 + 3.4 * left_of * (0.35 + 0.65 * own.y));
        let turned = a + 2.6 * k * k;
        let high = tall * mix(0.15 + 1.5 * fract(own.y * 7.7), 0.62, k * k);
        at = vec3<f32>(cos(turned) * far, high, sin(turned) * far);
        goes = -vec3<f32>(cos(turned + 0.7), 0.0, sin(turned + 0.7)) * k * 0.0045;
        size = 0.00022 + 0.00034 * who * who;
        seen = 0.7 * umbra.size.z * smoothstep(0.0, 0.25, k) * (1.0 - smoothstep(0.9, 1.0, k));
        lit = mix(umbra.rim.rgb * 1.1, umbra.fire.rgb * 1.5, smoothstep(0.0, 0.6, burns));
    } else {
        // Out of the great eye, slowed by the air, then up on its heat.
        let since = t - umbra.size.w - 0.12 - 0.5 * who * who;
        let s = max(since, 0.0);
        let slowed = (1.0 - exp(-2.6 * s)) / 2.6;
        let fast = tall * (1.2 + 3.2 * own.z);
        let up = own.y * 1.7 - 0.55;
        let way = normalize(vec3<f32>(cos(a), up, sin(a)));
        let whirls = vec3<f32>(sin(t * 2.1 + 30.0 * own.z), 0.0, cos(t * 1.8 + 30.0 * own.y)) * 0.007 * s;
        at = vec3<f32>(0.0, tall * 1.42, 0.0) + way * fast * slowed + whirls + vec3<f32>(0.0, 0.016 * s * s, 0.0);
        goes = way * fast * exp(-2.6 * s) * 0.016 + vec3<f32>(0.0, 0.0006, 0.0);
        size = 0.00026 + 0.00055 * who * own.y;
        let lives = 1.3 + 1.9 * own.x;
        let cools = clamp(s / lives, 0.0, 1.0);
        seen = step(0.0, since) * (1.0 - smoothstep(0.55, 1.0, cools)) * umbra.goes.w;
        lit = mix(vec3<f32>(3.2, 2.1, 0.9), umbra.fire.rgb * vec3<f32>(1.3, 0.6, 0.4), smoothstep(0.0, 0.5, cools));
    }

    // Low down none is past the outline of the area.
    seen *= max(smoothstep(0.0, reach * 0.15, inside_area(at.xz)), smoothstep(umbra.keeps.z, umbra.keeps.z + reach * 0.3, at.y));
    let centre = umbra.foot.xyz + at;
    let apart = distance(view.world_position, centre);
    let to_eye = (view.world_position - centre) / apart;
    // Never smaller than can be drawn steadily; and nothing right before the eye.
    let least = apart * 0.0006;
    let drawn = max(size, least);
    seen *= clamp(size / least, 0.3, 1.0) * smoothstep(0.05, 0.14, apart);
    var side = normalize(cross(vec3<f32>(0.0, 1.0, 0.0), to_eye));
    var over = cross(to_eye, side);
    var long = drawn;
    // What flies is drawn out along its way.
    let flies = goes - to_eye * dot(goes, to_eye);
    if length(flies) > drawn * 0.5 {
        over = normalize(flies);
        side = normalize(cross(over, to_eye));
        long = drawn + length(flies);
    }
    out.position = position_world_to_clip(centre + side * corner.x * drawn + over * corner.y * long);
    if seen <= 0.002 {
        out.position = vec4<f32>(0.0, 0.0, -1.0, 0.0);
    }
    out.uv = corner;
    out.seen = seen;
    out.lit = lit;
    return out;
}

@fragment
fn fragment(in: Mote) -> @location(0) vec4<f32> {
    let r = length(in.uv);
    let shape = 1.0 - smoothstep(0.35, 1.0, r);
    return vec4<f32>(in.lit * shape * in.seen, 0.0);
}
