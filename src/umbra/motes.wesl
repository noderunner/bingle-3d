// What drifts in the dark as something awakens in it (`umbra.rs`): smoke that lies on the board
// and pours up round what rises; motes drawn in to it from all round; and the embers the great
// eye throws out as it opens, which rise, turning, and burn out. One mesh of quads, each placed
// here from numbers of its own and the scene's clock, turned to whoever looks.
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

struct Mote {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
    // How much of it is seen, how much of that hides what is behind it, and its kind.
    @location(1) @interpolate(flat) seen: vec3<f32>,
    @location(2) @interpolate(flat) lit: vec3<f32>,
}

const TAU: f32 = 6.28318530718;
const KIND_SMOKE: f32 = 0.0;
const KIND_DRAWN: f32 = 1.0;

// How far inside the board's border a place is (x, z from the foot): less than nought past it.
fn inside_border(p: vec2<f32>) -> f32 {
    let to_edge = umbra.floor.zw - abs(p - umbra.floor.xy);
    return min(to_edge.x, to_edge.y);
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
    let drains = umbra.goes.z;
    let burns = umbra.fire.w;
    let looks = normalize((view.world_position - umbra.foot.xyz).xz + vec2<f32>(1e-5, 0.0));

    let a = TAU * own.x;
    var at = vec3<f32>(0.0);
    var goes = vec3<f32>(0.0);
    var size = 0.0;
    var seen = 0.0;
    var hides = 0.0;
    var lit = vec3<f32>(0.0);
    if kind < KIND_SMOKE + 0.5 {
        // Low, turning round the pool, and drawn into it at the last.
        let far = reach * (0.8 + 5.0 * own.z * own.z) * (1.0 - 0.75 * drains);
        let turned = a + t * (0.10 + 0.12 * own.y) + 2.4 * drains * drains;
        let rises = fract(who + t * (0.05 + 0.06 * own.y));
        at = vec3<f32>(cos(turned) * far, tall * (0.04 + 0.55 * rises * (1.0 - own.z)), sin(turned) * far);
        size = reach * (0.45 + 0.75 * own.y) * (0.7 + 0.8 * rises);
        seen = umbra.board.w * sin(3.14159 * rises) * 0.34;
        // Thin before what awakens.
        seen *= mix(1.0, 0.35, smoothstep(0.0, 0.8, dot(vec2<f32>(cos(turned), sin(turned)), looks)));
        hides = 1.0;
        let near = exp(-far / (reach * 2.2));
        lit = vec3<f32>(0.0022, 0.0022, 0.0058) + umbra.rim.rgb * umbra.goes.x * 0.030 * near + umbra.fire.rgb * burns * 0.050 * near;
    } else if kind < KIND_DRAWN + 0.5 {
        // In from all round, the faster the nearer.
        let k = fract(t * (0.16 + 0.12 * who) + own.z);
        let left_of = 1.0 - k * k;
        let far = reach * (0.35 + 7.0 * left_of * (0.35 + 0.65 * own.y));
        let turned = a + 2.6 * k * k;
        let high = tall * mix(0.15 + 1.5 * fract(own.y * 7.7), 0.62, k * k);
        at = vec3<f32>(cos(turned) * far, high, sin(turned) * far);
        goes = -vec3<f32>(cos(turned + 0.7), 0.0, sin(turned + 0.7)) * k * 0.0045;
        size = 0.00022 + 0.00034 * who * who;
        seen = 0.7 * umbra.board.w * smoothstep(0.0, 0.25, k) * (1.0 - smoothstep(0.9, 1.0, k));
        lit = mix(umbra.rim.rgb * 1.1, umbra.fire.rgb * 1.5, smoothstep(0.0, 0.6, burns));
    } else {
        // Out of the great eye, slowed by the air, then up on its heat.
        let since = t - umbra.size.w - 0.12 - 0.5 * who * who;
        let s = max(since, 0.0);
        let slowed = (1.0 - exp(-2.6 * s)) / 2.6;
        let fast = tall * (1.4 + 4.6 * own.z);
        let up = own.y * 1.7 - 0.55;
        let way = normalize(vec3<f32>(cos(a), up, sin(a)));
        let whirls = vec3<f32>(sin(t * 2.1 + 30.0 * own.z), 0.0, cos(t * 1.8 + 30.0 * own.y)) * 0.007 * s;
        let behind = vec3<f32>(-looks.x * reach * 1.5, tall * 1.06, -looks.y * reach * 1.5);
        at = behind + way * fast * slowed + whirls + vec3<f32>(0.0, 0.016 * s * s, 0.0);
        at.y = max(at.y, 0.002);
        goes = way * fast * exp(-2.6 * s) * 0.016 + vec3<f32>(0.0, 0.0006, 0.0);
        size = 0.00026 + 0.00055 * who * own.y;
        let lives = 1.3 + 1.9 * own.x;
        let cools = clamp(s / lives, 0.0, 1.0);
        seen = step(0.0, since) * (1.0 - smoothstep(0.55, 1.0, cools)) * umbra.goes.w;
        lit = mix(vec3<f32>(3.2, 2.1, 0.9), umbra.fire.rgb * vec3<f32>(1.3, 0.6, 0.4), smoothstep(0.0, 0.5, cools));
    }

    if kind < KIND_SMOKE + 0.5 {
        seen *= smoothstep(0.0, reach * 0.8, inside_border(at.xz));
    }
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
    out.seen = vec3<f32>(seen, hides, kind);
    out.lit = lit;
    return out;
}

@fragment
fn fragment(in: Mote) -> @location(0) vec4<f32> {
    let r = length(in.uv);
    if in.seen.z < KIND_SMOKE + 0.5 {
        let ragged = textureSampleLevel(noise_texture, noise_sampler, vec3<f32>(in.uv * 0.35, umbra.foot.w * 0.05 + in.seen.x), 0.0).r;
        let shape = exp(-3.0 * r * r) * (1.0 - smoothstep(0.6, 1.0, r)) * smoothstep(0.25, 0.7, ragged + 0.25);
        let hides = shape * in.seen.x;
        return vec4<f32>(in.lit * hides, hides);
    }
    let shape = 1.0 - smoothstep(0.35, 1.0, r);
    return vec4<f32>(in.lit * shape * in.seen.x, 0.0);
}
