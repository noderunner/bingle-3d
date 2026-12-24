// What is in the air over an abyss something awakens out of (`abyss.rs`): the dust that wheels in and
// falls, drawn out along its way; the embers that are thrown up where it breaks through; the two
// waves that run out from it as it wakes; and the glow of its eyes. One mesh of quads, each placed
// here from numbers of its own and the scene's clock, turned to whoever looks but for the waves, which
// lie level.
//
// A quad's position is three numbers of its own (0 to 1); its first texture coordinates which corner
// this is (0 or 1 each way); its second what kind it is of (`KIND_...`) and a fourth number of its
// own: of a wave and an eye, where in their row it stands (0 to 1).

import bevy_pbr::render::{
    forward_io::{Vertex, decompress_vertex},
    view_transformations::position_world_to_clip,
    mesh_view_bindings::view,
};

struct Abyss {
    // Where the foot of what awakens is in the world, and the clock in seconds.
    foot: vec4<f32>,
    // How far it reaches and how tall it is, how high the sky stands, and when it wakes.
    size: vec4<f32>,
    // The sky's middle (x, z) from that foot, and half how far it reaches (x, z).
    spread: vec4<f32>,
    // How far out the board has fallen away, how far it has closed again, how thick the sky stands,
    // and what is left of all of it (each 0 to 1).
    comes: vec4<f32>,
    // How brightly what falls in glows, how far it has wheeled round (radians), how what awakens
    // stirs it, and how bright its eyes burn.
    goes: vec4<f32>,
    // How bright the eyes far down are, how near they have come, how long after the first wave the
    // second runs out, and how many eyes there are.
    deep: vec4<f32>,
    // The light of what falls in, near and far off, and of its eyes, linear.
    hot: vec4<f32>,
    cold: vec4<f32>,
    gaze: vec4<f32>,
    // Where its eyes are from its foot, as it stands there.
    eyes: array<vec4<f32>, 3>,
    // Where the first corner (x, z) of its area's distances is from its foot, and how far they reach.
    lies: vec4<f32>,
    // How deep in the area any place of it lies (0: it is not kept inside its area), and how far from
    // the foot the farthest is, in metres.
    keeps: vec4<f32>,
    // The floor of the board inside its border: its middle (x, z) from the foot, and half its size.
    floor: vec4<f32>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> abyss: Abyss;
@group(constants::MATERIAL_BIND_GROUP) @binding(1) var noise_texture: texture_3d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(2) var noise_sampler: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(3) var inside_texture: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(4) var inside_sampler: sampler;

// How far a place of the world (x, z) is inside the area it is all kept inside, in metres: 0 outside.
fn inside_area(place: vec2<f32>) -> f32 {
    if abyss.keeps.x <= 0.0 {
        return 1.0;
    }
    let at = (place - abyss.foot.xz - abyss.lies.xy) / abyss.lies.zw;
    return textureSampleLevel(inside_texture, inside_sampler, at, 0.0).r * abyss.keeps.x;
}

struct Mote {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
    // How much of it is seen, its kind, and a number of its own.
    @location(1) @interpolate(flat) seen: vec3<f32>,
    @location(2) @interpolate(flat) lit: vec3<f32>,
    // Where it is in the world (x, z).
    @location(3) place: vec2<f32>,
}

const TAU: f32 = 6.28318530718;
const KIND_DUST: f32 = 0.0;
const KIND_EMBER: f32 = 1.0;
const KIND_WAVE: f32 = 2.0;
const KIND_EYE: f32 = 3.0;
const FAST: f32 = 2.6;

// How far inside the board's border a place is (x, z from the foot): less than nought past it.
fn inside_border(p: vec2<f32>) -> f32 {
    let to_edge = abyss.floor.zw - abs(p - abyss.floor.xy);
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
    let t = abyss.foot.w;
    let tall = abyss.size.y;
    let reach = abyss.size.x / tall;
    let closes = abyss.comes.y;
    let left = abyss.comes.w;
    let since = t - abyss.size.w;
    let turn = abyss.goes.y;
    let across = max(reach * 1.30, 0.40);
    let a = TAU * own.x;
    let ember = abyss.hot.rgb * vec3<f32>(0.95, 0.34, 0.16);

    // Everything here is in heights of what awakens, from its foot.
    var at = vec3<f32>(0.0);
    var goes = vec3<f32>(0.0);
    var size = 0.0;
    var seen = 0.0;
    var lit = vec3<f32>(0.0);
    if kind < KIND_DUST + 0.5 {
        // In, and round the faster the nearer; over the edge at the last.
        let k = fract(own.z + turn * (0.055 + 0.05 * who));
        // From far out; from no farther than there is any of its area, for one kept inside it.
        let from = select(6.5, clamp(1.1 * abyss.keeps.y / tall / across, 1.3, 6.5), abyss.keeps.x > 0.0);
        var r = across * mix(from, 0.55, pow(k, 0.62));
        // Each wave carries it out as it passes, and it falls back.
        let passed = since - r / FAST;
        r += step(0.0, passed) * 0.55 * passed * exp(-2.6 * passed) * 2.7;
        r *= 1.0 - 0.9 * closes * closes;
        let wound = log(r / across);
        let round = a - 1.9 * wound - turn * 1.0;
        let falls = smoothstep(1.15, 0.55, r / across);
        let y = (0.05 + 0.55 * own.y * own.y) * smoothstep(0.5, 4.0, r / across) + 0.03 + 0.10 * own.y - 0.16 * falls;
        at = vec3<f32>(cos(round) * r, y, sin(round) * r);
        // Its way: round, and in.
        let long = (0.014 + 0.060 * exp(-0.6 * r / across)) * (0.5 + who);
        goes = vec3<f32>(sin(round) - 0.35 * cos(round), 0.0, -cos(round) - 0.35 * sin(round)) * long;
        size = 0.0038 + 0.0050 * fract(own.y * 13.0);
        let hot = exp(-0.9 * max(r / across - 0.7, 0.0));
        lit = mix(mix(abyss.cold.rgb, vec3<f32>(0.8, 0.85, 1.0), 0.5), mix(ember, abyss.hot.rgb, hot), smoothstep(0.1, 0.6, hot)) * (0.5 + 0.9 * hot);
        seen = smoothstep(0.0, 0.12, k) * (1.0 - smoothstep(0.93, 1.0, k)) * smoothstep(0.35, 0.95, abyss.comes.x) * (0.35 + 0.65 * abyss.goes.x) * (1.0 - smoothstep(0.7, 1.0, closes)) * left;
    } else if kind < KIND_EMBER + 0.5 {
        // Up out of what it breaks through, and round, and down again.
        let every = 1.5 + 0.9 * who;
        let k = fract(t / every + own.z);
        let s = k * every;
        let out_to = reach * (0.75 + 0.5 * own.y) + (0.10 + 0.40 * own.y) * s;
        let round = a - 1.7 * s;
        let up = (0.55 + 1.10 * fract(who * 7.7)) * s - 0.62 * s * s;
        at = vec3<f32>(cos(round) * out_to, up, sin(round) * out_to);
        goes = vec3<f32>(sin(round) * out_to * 1.7, 0.55 + 1.10 * fract(who * 7.7) - 1.24 * s, -cos(round) * out_to * 1.7) * 0.020;
        size = 0.0042 + 0.0060 * own.y * own.y;
        // Those that began while it was breaking through.
        seen = abyss.goes.z * step(0.0, up) * smoothstep(0.0, 0.08, k) * (1.0 - smoothstep(0.55, 1.0, k));
        lit = mix(ember, abyss.hot.rgb, own.y) * 1.5;
    } else if kind < KIND_WAVE + 0.5 {
        let second = step(0.5, who);
        let s = since - second * abyss.deep.z;
        let far = FAST * max(s, 0.0) + 0.05;
        // Level, as high as its breast, the second lower; drawn as a ring on a flat face.
        let high = mix(0.50, 0.30, second);
        let half = far * 1.25;
        let centre = abyss.foot.xyz + vec3<f32>(corner.x * half, high, corner.y * half) * tall;
        out.position = position_world_to_clip(centre);
        out.place = centre.xz;
        let strong = step(0.0, s) * smoothstep(0.0, 0.10, s) * exp(-1.9 * s) * (1.0 - smoothstep(1.4, 2.0, s)) * left * mix(1.0, 0.7, second);
        out.uv = corner * 1.25;
        out.seen = vec3<f32>(strong, kind, far);
        out.lit = mix(abyss.hot.rgb * vec3<f32>(0.95, 0.50, 0.28), abyss.hot.rgb, 0.5);
        if strong <= 0.002 {
            out.position = vec4<f32>(0.0, 0.0, -1.0, 0.0);
        }
        return out;
    } else {
        let eye = abyss.eyes[i32(who * 3.0)];
        let to_view = normalize(view.world_position - abyss.foot.xyz - eye.xyz);
        at = (eye.xyz + to_view * 0.045 * tall) / tall;
        size = 0.17 * (1.0 + 0.04 * sin(t * 6.0 + 9.0 * who));
        seen = abyss.goes.w * eye.w;
        lit = abyss.gaze.rgb;
    }

    let centre = abyss.foot.xyz + at * tall;
    let apart = distance(view.world_position, centre);
    let to_eye = (view.world_position - centre) / apart;
    // Never smaller than can be drawn steadily; and nothing right before the eye.
    let least = apart * 0.0006;
    let drawn = max(size * tall, least);
    seen *= clamp(size * tall / least, 0.3, 1.0) * smoothstep(0.05, 0.14, apart);
    var side = normalize(cross(vec3<f32>(0.0, 1.0, 0.0), to_eye));
    var over = cross(to_eye, side);
    var long = drawn;
    // What flies is drawn out along its way.
    let runs = goes * tall;
    let flies = runs - to_eye * dot(runs, to_eye);
    if length(flies) > drawn * 0.5 {
        over = normalize(flies);
        side = normalize(cross(over, to_eye));
        long = drawn + length(flies);
    }
    let placed = centre + side * corner.x * drawn + over * corner.y * long;
    out.position = position_world_to_clip(placed);
    out.place = placed.xz;
    if seen <= 0.002 {
        out.position = vec4<f32>(0.0, 0.0, -1.0, 0.0);
    }
    out.uv = corner;
    out.seen = vec3<f32>(seen, kind, own.x);
    out.lit = lit;
    return out;
}

@fragment
fn fragment(in: Mote) -> @location(0) vec4<f32> {
    let r = length(in.uv);
    let kind = in.seen.y;
    // Its own eyes are its own wherever it leans; the rest is kept inside its area, and the board's
    // border.
    if kind < KIND_WAVE + 0.5 && (inside_area(in.place) < 0.0002 || inside_border(in.place - abyss.foot.xz) < 0.0) {
        discard;
    }
    if kind < KIND_EMBER + 0.5 {
        let shape = 1.0 - smoothstep(0.1, 1.0, r);
        return vec4<f32>(in.lit * shape * shape * in.seen.x, 0.0);
    }
    if kind < KIND_WAVE + 0.5 {
        // A ring, sharp before and trailing off behind it, thin all the way round.
        let width = 0.020 + 0.022 / max(in.seen.z, 0.2);
        let ahead = smoothstep(0.018, 0.0, r - 1.0);
        let behind = exp(-max(1.0 - r, 0.0) / width);
        let a = atan2(in.uv.y, in.uv.x);
        let torn = textureSampleLevel(noise_texture, noise_sampler, vec3<f32>(cos(a) * 0.9, sin(a) * 0.9, r * 0.8), 0.0).r;
        return vec4<f32>(in.lit * ahead * behind * (0.10 + 1.6 * torn * torn) * 0.8 * in.seen.x, 0.0);
    }
    let core = exp(-pow(r * 5.5, 2.0));
    let glow = exp(-6.0 * r * r) * (1.0 - smoothstep(0.6, 1.0, r));
    return vec4<f32>((mix(in.lit, vec3<f32>(1.0), 0.4) * core * 0.9 + in.lit * glow * 0.55) * in.seen.x, 0.0);
}
