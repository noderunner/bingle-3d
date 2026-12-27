// What flies about a gateway (`gateway.rs`): dust that is drawn in to it, drops its skin breaks into, globes
// that wheel about it and go into what awakens, globes that are left hanging when it has burst and burst in
// their turn, and the light about it. One mesh of quads, each placed here from numbers of its own and the
// scene's clock, turned to whoever looks; a globe is drawn on its quad as the ball it is.
//
// A quad's position is three numbers of its own (0 to 1); its first texture coordinates which corner this is
// (0 or 1 each way); its second what kind it is of (`KIND_...`) and a fourth number of its own.

import bevy_pbr::render::{
    forward_io::{Vertex, decompress_vertex},
    view_transformations::position_world_to_clip,
    mesh_view_bindings::view,
};

struct Gateway {
    // Where the foot of what awakens is in the world, and the clock in seconds.
    foot: vec4<f32>,
    // How far it reaches and how tall it is, how far the ball reaches when it is full, and how far the lock
    // does on the ground.
    size: vec4<f32>,
    // How high the key's tip is, how far it is turned, how much of it is seen, and how long it is.
    key: vec4<f32>,
    // How high the ball's middle is and how far it reaches now, how far its skin has gone, and how far the
    // globes in it have come (the last two 0 to 1).
    ball: vec4<f32>,
    // The light of the lines, the burst's light, how far what is on the ground has gone out again, and what
    // is left of all of it (each 0 to 1).
    goes: vec4<f32>,
    // When its skin bursts, when the key turns, when the gateway opens, and which way the rings' marks are in
    // line (radians).
    when: vec4<f32>,
    // The light of the lock, and the color of the sky in the ball, linear.
    light: vec4<f32>,
    sky: vec4<f32>,
    // Where the first corner (x, z) of the area's distances is from the foot, and how far they reach.
    lies: vec4<f32>,
    // How deep in the area any place is, how far its farthest corner is from the foot, and how high over
    // that the air is clear of what stands beside it.
    keeps: vec4<f32>,
    // Of each ring: how far it is turned and tilted, how high its middle is, and how far it reaches.
    rings: array<vec4<f32>, 5>,
    // And which way the axis lies it tilts about, half how wide it is, how much of it is there, and how much
    // is seen.
    ways: array<vec4<f32>, 5>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> gateway: Gateway;
@group(constants::MATERIAL_BIND_GROUP) @binding(1) var noise_texture: texture_3d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(2) var noise_sampler: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(3) var inside_texture: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(4) var inside_sampler: sampler;

const TAU: f32 = 6.28318530718;

fn noise(p: vec3<f32>) -> f32 {
    return textureSampleLevel(noise_texture, noise_sampler, p, 0.0).r;
}

// How far inside the area a place is (x, z from the foot), in metres: nothing outside it.
fn inside_area(p: vec2<f32>) -> f32 {
    let at = (p - gateway.lies.xy) / gateway.lies.zw;
    return textureSampleLevel(inside_texture, inside_sampler, at, 0.0).r * gateway.keeps.x;
}

// The colors of a film so thick, as of oil on dark water: rose, violet and teal.
fn film(thick: f32) -> vec3<f32> {
    return vec3<f32>(0.50, 0.30, 0.66) + vec3<f32>(0.44, 0.30, 0.30) * cos(TAU * (thick * vec3<f32>(1.0, 1.08, 0.74) + vec3<f32>(0.02, 0.46, 0.20)));
}

struct Mote {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
    // Where it is from the foot (its middle; of the light, each place of it), and what kind it is of.
    @location(1) at: vec4<f32>,
    // Its light, and how much of it is seen.
    @location(2) @interpolate(flat) lit: vec4<f32>,
    // Of a globe: how far it has burst, and two numbers of its own.
    @location(3) @interpolate(flat) own: vec3<f32>,
}

const KIND_DUST: f32 = 0.0;
const KIND_DROP: f32 = 1.0;
const KIND_WHEELS: f32 = 2.0;
const KIND_HANGS: f32 = 3.0;
const KIND_LIGHT: f32 = 4.0;
// How long the skin takes to go (`gateway::BURSTS`).
const BURSTS: f32 = 1.15;

// A way of its own, any as likely as any other.
fn any_way(a: f32, b: f32) -> vec3<f32> {
    let up = 1.0 - 2.0 * b;
    let r = sqrt(max(1.0 - up * up, 0.0));
    return vec3<f32>(cos(TAU * a) * r, up, sin(TAU * a) * r);
}

// When the skin's edge comes by there.
fn goes_at(up: f32) -> f32 {
    return gateway.when.x + BURSTS * (1.42 - up) / 2.84;
}

@vertex
fn vertex(vertex_in: Vertex) -> Mote {
    var out: Mote;
    let vertex = decompress_vertex(vertex_in, vertex_in.instance_index);
    let own = vertex.position;
    let kind = vertex.uv_b.x;
    let who = vertex.uv_b.y;
    let corner = vertex.uv * 2.0 - 1.0;
    let t = gateway.foot.w;
    let reach = gateway.size.x;
    let tall = gateway.size.y;
    let full = gateway.size.z;
    let left = gateway.goes.w;
    let middle = vec3<f32>(0.0, full * 0.89, 0.0);
    let light = gateway.light.rgb;
    let sky = gateway.sky.rgb;
    let bursts = gateway.when.x;
    let opens = gateway.when.z;

    var at = vec3<f32>(0.0);
    var goes = vec3<f32>(0.0);
    var size = 0.0;
    var seen = 0.0;
    var lit = vec3<f32>(0.0);
    var popped = 0.0;
    if kind < KIND_DUST + 0.5 {
        if own.x < 0.35 {
            // Up off the lock's lines.
            let k = fract(t * (0.16 + 0.12 * who) + own.z);
            let a = TAU * (own.x / 0.35) + 0.5 * k;
            let r = gateway.size.w * (0.25 + 0.75 * own.y);
            at = vec3<f32>(cos(a) * r, tall * 0.42 * k * (0.4 + who), sin(a) * r);
            size = 0.00028 + 0.00050 * who * who;
            seen = gateway.goes.x * smoothstep(0.0, 0.08, k) * (1.0 - smoothstep(0.5, 1.0, k)) * 0.9;
            lit = light * (0.7 + 1.1 * who);
        } else {
            // Drawn in to the ball from all about, round and round, faster and faster.
            let k = fract(t * (0.24 + 0.14 * who) + own.z);
            let far = mix(2.15, 0.92, k * k);
            let a = TAU * (own.x - 0.35) / 0.65 + 3.4 * k * k * k + 0.3 * t;
            let up = (own.y * 1.9 - 0.75) * mix(1.0, 0.45, k * k);
            let r = sqrt(max(far * far - up * up, 0.02));
            at = middle + vec3<f32>(cos(a) * r, up, sin(a) * r) * full;
            goes = vec3<f32>(-sin(a), 0.0, cos(a)) * full * 0.15 * k * k * k;
            size = 0.00030 + 0.00060 * who * who;
            seen = smoothstep(opens + 0.2, opens + 1.6, t) * (1.0 - smoothstep(bursts - 0.3, bursts + 0.1, t)) * smoothstep(0.0, 0.2, k) * (1.0 - smoothstep(0.93, 1.0, k));
            lit = mix(sky * 1.6, light, own.y * who) * (0.6 + 1.6 * k * k);
        }
    } else if kind < KIND_DROP + 0.5 {
        // Off the edge of the skin as it goes by, slowed, and up as it cools.
        let way = any_way(own.x, own.y);
        let since = t - goes_at(way.y) - 0.10 * own.z;
        let s = max(since, 0.0);
        let slowed = (1.0 - exp(-2.6 * s)) / 2.6;
        let fast = tall * (0.35 + 1.7 * who * own.z);
        let whirls = vec3<f32>(sin(t * 1.9 + 30.0 * own.z), 0.0, cos(t * 1.6 + 30.0 * own.y)) * 0.005 * s;
        at = middle + way * full + (way + vec3<f32>(0.0, 0.25, 0.0)) * fast * slowed + whirls + vec3<f32>(0.0, 0.008 * s * s, 0.0);
        goes = way * fast * exp(-2.6 * s) * 0.020;
        size = 0.00040 + 0.00085 * who * own.z;
        let lives = 0.9 + 1.9 * who;
        let cools = clamp(s / lives, 0.0, 1.0);
        seen = step(0.0, since) * (1.0 - smoothstep(0.45, 1.0, cools));
        lit = mix(light * 1.7 + film(own.x * 3.0 + who) * 0.35, sky * 1.4, smoothstep(0.08, 0.6, cools));
    } else if kind < KIND_WHEELS + 0.5 {
        // Out of the foot of the ball, round it among the rings, and into the piece once that is awake.
        let comes = smoothstep(0.0, 1.0, (t - opens - 1.2 - 0.9 * own.z) / 0.9);
        let ends = smoothstep(0.0, 1.0, (t - bursts - 0.35 - 0.8 * own.y) / 1.0);
        let a = TAU * own.x + t * (1.1 + 0.9 * who) * select(-1.0, 1.0, own.y > 0.35);
        let far = full * mix(0.9, 1.12 + 0.38 * own.z, comes) * (1.0 - 0.93 * ends);
        let up = (own.y - 0.42) * 1.5 * full + 0.06 * tall * sin(t * 1.3 + 20.0 * who);
        at = vec3<f32>(cos(a) * far, mix(middle.y * 0.4, max(middle.y + up, tall * 0.10), comes) * (1.0 - 0.15 * ends), sin(a) * far);
        size = tall * (0.018 + 0.040 * who * who) * comes * (1.0 - smoothstep(0.7, 1.0, ends));
        seen = step(0.0001, size);
    } else if kind < KIND_HANGS + 0.5 {
        // Where the skin was, out from there, slowed; it hangs, sways and rises, and bursts in its turn.
        let way = normalize(any_way(own.x, own.y * 0.86 + 0.02));
        let since = t - goes_at(way.y) - 0.05;
        let s = max(since, 0.0);
        let out_by = full * (1.02 + (0.25 + 0.85 * who) * (1.0 - exp(-1.5 * s)));
        let a = 0.10 * s * (own.z - 0.5) * 2.0;
        let round = vec3<f32>(way.x * cos(a) - way.z * sin(a), way.y, way.x * sin(a) + way.z * cos(a));
        at = middle + round * out_by + vec3<f32>(sin(t * 0.8 + 40.0 * own.z), 0.6 * sin(t * 1.1 + 25.0 * who), cos(t * 0.7 + 31.0 * own.x)) * tall * 0.020;
        at.y += tall * 0.018 * s * s * (0.4 + own.z);
        size = tall * (0.020 + 0.100 * own.z * own.z * own.z) * smoothstep(0.0, 0.5, s) * (1.0 + 0.06 * sin(t * 3.0 + 50.0 * who) * exp(-1.2 * s));
        at.y = max(at.y, size * 1.05);
        // The last of them as the rings go.
        popped = clamp((t - bursts - 1.7 - 2.5 * who) / 0.28, 0.0, 1.0);
        size *= 1.0 + 0.35 * popped;
        seen = step(0.0, since) * (1.0 - smoothstep(0.3, 1.0, popped));
        // Those right before the piece are smaller, so that they do not hide it.
        let looks = normalize((view.world_position - gateway.foot.xyz - middle));
        size *= 1.0 - 0.55 * smoothstep(0.55, 0.95, dot(round, looks));
    } else {
        // Through the middle of the ball, whoever looks: what shows of it past the edge.
        let burning = smoothstep(0.0, 0.5, gateway.ball.y / full);
        at = vec3<f32>(0.0, gateway.ball.x, 0.0);
        size = max(gateway.ball.y, full * 0.05) * 2.6;
        seen = burning * (1.0 - smoothstep(bursts + 0.4, bursts + 2.6, t));
        lit = sky * 0.75 + light * 0.12;
        popped = gateway.ball.z;
    }
    seen *= left;

    // Low down none is past the outline of the area.
    if kind < KIND_LIGHT - 0.5 {
        seen *= max(smoothstep(0.0, reach * 0.12, inside_area(at.xz)), smoothstep(gateway.keeps.z, gateway.keeps.z + reach * 0.3, at.y - size * step(1.5, kind)));
    }
    let centre = gateway.foot.xyz + at;
    let apart = distance(view.world_position, centre);
    let to_eye = (view.world_position - centre) / apart;
    // Never smaller than can be drawn steadily; and nothing right before the eye.
    let least = apart * 0.0006;
    let drawn = max(size, least);
    seen *= smoothstep(0.05, 0.14, apart);
    if kind < KIND_DROP + 0.5 {
        seen *= clamp(size / least, 0.3, 1.0);
    }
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
    let placed = side * corner.x * drawn + over * corner.y * long;
    out.position = position_world_to_clip(centre + placed);
    if seen <= 0.002 {
        out.position = vec4<f32>(0.0, 0.0, -1.0, 0.0);
    }
    out.at = vec4<f32>(at + placed * step(KIND_LIGHT - 0.5, kind), kind);
    out.uv = corner;
    out.lit = vec4<f32>(lit, seen);
    out.own = vec3<f32>(popped, own.x * 7.0 + who, own.z);
    return out;
}

@fragment
fn fragment(in: Mote) -> @location(0) vec4<f32> {
    let kind = in.at.w;
    let seen = in.lit.w;
    let t = gateway.foot.w;
    let far = length(in.uv);
    if kind < KIND_DROP + 0.5 {
        let shape = 1.0 - smoothstep(0.35, 1.0, far);
        return vec4<f32>(in.lit.rgb * shape * seen, 0.0);
    }
    if kind > KIND_LIGHT - 0.5 {
        // The ball's edge is at 1 here; the light reaches out from it, uneven as breath is.
        let b = far * 2.6;
        let around = atan2(in.uv.y, in.uv.x);
        let streams = noise(vec3<f32>(cos(around) * 0.35, sin(around) * 0.35, t * 0.05 - b * 0.10));
        let past = exp(-max(b - 0.95, 0.0) * (3.6 - 1.8 * streams)) * mix(smoothstep(0.96, 1.10, b), 0.5, in.own.x);
        // Gone before the ground, which would cut it off in a line.
        let ends = (1.0 - smoothstep(0.75, 1.0, far)) * smoothstep(0.0, gateway.size.z * 0.7, in.at.y);
        return vec4<f32>(in.lit.rgb * past * ends * seen * 0.62, 0.0);
    }
    if far >= 1.0 {
        discard;
    }
    // A globe: its skin, bright at its edges, a little of that sky in it, and a light on it high and low.
    let up = sqrt(1.0 - far * far);
    let m = vec3<f32>(in.uv, up);
    let edge = 1.0 - up;
    let whose = in.own.y;
    let runs = noise(vec3<f32>(m.x * 0.35 + whose * 0.31, m.y * 0.55 - t * 0.05, m.z * 0.3 + whose * 0.17));
    let skin = film(whose * 0.6 + runs * 1.9 + m.y * 0.55 + t * 0.06);
    let cloud = smoothstep(0.45, 0.85, noise(vec3<f32>(in.uv * (0.30 + 0.25 * edge) + whose, t * 0.03)));
    var color = skin * (0.06 + 1.05 * pow(edge, 1.7)) + gateway.sky.rgb * (cloud * 0.30 + pow(edge, 4.0) * 0.6);
    color += vec3<f32>(0.85, 0.90, 1.0) * (1.0 - smoothstep(0.08, 0.20, length((in.uv - vec2<f32>(-0.42, 0.50)) * vec2<f32>(1.0, 1.35)))) * 0.75;
    color += skin * (1.0 - smoothstep(0.05, 0.22, length((in.uv - vec2<f32>(0.46, -0.52)) * vec2<f32>(1.0, 1.3)))) * 0.45;
    // Burst: gone from its middle out, its edge the last of it.
    let popped = in.own.x;
    let bare = smoothstep(popped * 1.15 - 0.12, popped * 1.15 + 0.02, far + 0.02);
    let holds = select(1.0, bare, popped > 0.0);
    let ends = 1.0 - smoothstep(0.965, 1.0, far);
    let hides = (0.10 + 0.42 * edge) * holds * ends * seen;
    return vec4<f32>(color * holds * ends * seen * (1.0 + 0.8 * popped), hides);
}
