// What drifts and flies over the mire something awakens out of (`mire.rs`): banks of mist; fireflies,
// which are out until it bellows, and then not one; bubbles that swell on the water and burst; the
// gobs of mire each of its heaves throws up, and its hooves as they come down; and its breath as it
// bellows. One mesh of quads, each placed here from numbers of its own and the scene's clock, turned
// to whoever looks.
//
// A quad's position is three numbers of its own (0 to 1); its first texture coordinates which corner
// this is (0 or 1 each way); its second what kind it is of (`KIND_...`) and a fourth number of its
// own.

import bevy_pbr::render::{
    forward_io::{Vertex, decompress_vertex},
    view_transformations::position_world_to_clip,
    mesh_view_bindings::view,
};

struct Mire {
    // Where the foot of what awakens is in the world, and the clock in seconds.
    foot: vec4<f32>,
    // How far it reaches and how tall it is, how high the night stands, and when it bellows.
    size: vec4<f32>,
    // The night's middle (x, z) from that foot, and half how far it reaches (x, z).
    spread: vec4<f32>,
    // Half the board (x, z); how thick the night round it stands, and how much mist there is.
    board: vec4<f32>,
    // How far the water has come in and is swollen over what is to rise, how far up the moon is,
    // and how far it has turned (each 0 to 1).
    comes: vec4<f32>,
    // How many fireflies are out, how bright its throat burns, how far the water has drained, and
    // what is left of all of it (each 0 to 1).
    goes: vec4<f32>,
    // Where the moon is from the foot, and its radius.
    moon: vec4<f32>,
    // Its light, linear, and when what awakens starts to rise.
    pale: vec4<f32>,
    // The light in its throat, linear, and when its hooves come down.
    glow: vec4<f32>,
    // Where its maw is from the foot.
    maw: vec4<f32>,
    // When it heaves, from when it starts to rise.
    heaves: vec4<f32>,
    // What stands round it: where (x, z) from the foot, how tall (0 for none), and how much later
    // than the first it does what it does.
    young: array<vec4<f32>, 11>,
    // The floor of the board inside its border: its middle (x, z) from the foot, and half its size.
    floor: vec4<f32>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> mire: Mire;
@group(constants::MATERIAL_BIND_GROUP) @binding(1) var noise_texture: texture_3d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(2) var noise_sampler: sampler;

struct Mote {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
    // How much of it is seen, its kind, and a number of its own.
    @location(1) @interpolate(flat) seen: vec3<f32>,
    @location(2) @interpolate(flat) lit: vec3<f32>,
}

const TAU: f32 = 6.28318530718;
const KIND_MIST: f32 = 0.0;
const KIND_FLY: f32 = 1.0;
const KIND_BUBBLE: f32 = 2.0;
const KIND_GOB: f32 = 3.0;

// How far inside the board's border a place is (x, z from the foot): less than nought past it.
fn inside_border(p: vec2<f32>) -> f32 {
    let to_edge = mire.floor.zw - abs(p - mire.floor.xy);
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
    let t = mire.foot.w;
    let reach = mire.size.x;
    let tall = mire.size.y;
    let drains = mire.goes.z;
    let water = 0.0012 + reach * 0.075 * mire.comes.x * (1.0 - drains);
    let looks = normalize((view.world_position - mire.foot.xyz).xz + vec2<f32>(1e-5, 0.0));
    let light = mix(mire.pale.rgb, mire.glow.rgb * 0.62, mire.comes.w) * mire.comes.z;
    let burns = mire.glow.rgb * mire.goes.y;

    let a = TAU * own.x;
    var at = vec3<f32>(0.0);
    var goes = vec3<f32>(0.0);
    var size = 0.0;
    var seen = 0.0;
    var lit = vec3<f32>(0.0);
    if kind < KIND_MIST + 0.5 {
        // Low over the water, drifting; blown back as it bellows.
        let blown = smoothstep(0.0, 1.6, t - mire.size.w) * exp(-own.z * 2.0);
        let far = reach * (1.6 + 9.0 * own.z) * (1.0 + 0.7 * blown);
        let turned = a + t * (0.03 + 0.05 * own.y);
        at = vec3<f32>(cos(turned) * far, tall * (0.05 + 0.22 * who * who), sin(turned) * far);
        size = reach * (1.0 + 1.5 * own.y);
        let before = dot(vec2<f32>(cos(turned), sin(turned)), looks);
        seen = mire.board.w * (0.10 + 0.10 * sin(t * 0.6 + 40.0 * who)) * mix(1.0, 0.25, smoothstep(0.1, 0.8, before));
        lit = vec3<f32>(0.0012, 0.0022, 0.0016) + light * mix(0.060, 0.020, smoothstep(-0.9, 0.5, before)) + burns * 0.05 * exp(-far / (reach * 2.6));
    } else if kind < KIND_FLY + 0.5 {
        // They wander, and glow by turns.
        let far = reach * (1.5 + 6.5 * own.z);
        at = vec3<f32>(cos(a) * far, tall * (0.10 + 0.75 * own.y * own.y), sin(a) * far);
        let w = vec3<f32>(0.7 + who, 0.9 + own.x, 0.6 + own.y);
        at += reach * 0.55 * vec3<f32>(sin(t * w.x + 30.0 * own.y), 0.6 * sin(t * w.y + 40.0 * who), sin(t * w.z + 50.0 * own.x));
        size = 0.00048 + 0.00030 * who;
        let glows = smoothstep(0.1, 0.9, 0.5 + 0.5 * sin(t * (1.6 + 1.2 * who) + TAU * own.z));
        seen = glows * smoothstep(0.0, 0.25, mire.goes.x - 0.75 * who);
        lit = vec3<f32>(0.75, 1.25, 0.16);
    } else if kind < KIND_BUBBLE + 0.5 {
        // It swells, stands a moment, and is gone: more of them where what is to rise is under it.
        let k = fract(t * (0.35 + 0.5 * who) + own.z);
        let near = step(own.y, 0.45);
        let far = reach * mix(1.0 + 7.0 * own.y, 0.2 + 2.2 * own.y, near);
        at = vec3<f32>(cos(a) * far, water, sin(a) * far);
        let swells = smoothstep(0.0, 0.55, k);
        size = reach * (0.035 + 0.10 * who * who) * swells * (1.0 + 0.25 * smoothstep(0.86, 0.9, k));
        let out_now = mix(1.0, 1.0 - smoothstep(0.3, 0.9, t - mire.pale.w - mire.heaves.z), near);
        seen = step(k, 0.9) * smoothstep(0.6, 0.95, mire.comes.x) * (1.0 - smoothstep(0.0, 0.2, drains)) * out_now;
        lit = light;
    } else if kind < KIND_GOB + 0.5 {
        // Up and out, and down again.
        let stamped = step(0.62, who);
        let which = i32(own.z * 2.999);
        let heave = mire.pale.w + mire.heaves[which];
        let since = t - mix(heave, mire.glow.w, stamped) - 0.12 * fract(own.y * 9.7);
        let s = max(since, 0.0);
        let up = sqrt(tall) * (0.55 + 1.35 * fract(own.z * 7.3)) * mix(1.0, 1.15, stamped);
        let out_to = reach * mix(0.9, 3.4, own.y * own.y) * mix(1.0, 1.9, stamped);
        // Its hooves come down before it.
        let front = normalize(mire.maw.xz + vec2<f32>(0.0, 1e-4));
        let start = mix(vec2<f32>(0.0), front * reach * 0.55, stamped);
        let way = vec2<f32>(cos(a), sin(a));
        at = vec3<f32>(start.x, water, start.y) + vec3<f32>(way.x * (reach * 0.75 + out_to * s), up * s - 1.9 * s * s, way.y * (reach * 0.75 + out_to * s));
        goes = vec3<f32>(way.x * out_to, up - 3.8 * s, way.y * out_to) * 0.011;
        size = 0.0005 + 0.0016 * fract(who * 17.3) * fract(own.x * 5.1);
        seen = step(0.0, since) * step(water, at.y + 0.0004) * mire.goes.w * (1.0 - smoothstep(1.0, 1.4, s));
        lit = light;
    } else {
        // Out of its maw, spreading, slowed by the air, and up.
        let since = t - mire.size.w - 0.05 - 1.15 * who;
        let s = max(since, 0.0);
        let front = normalize(mire.maw.xz + vec2<f32>(0.0, 1e-4));
        let across = vec2<f32>(-front.y, front.x);
        let slowed = (1.0 - exp(-2.2 * s)) / 2.2;
        let far = tall * (2.2 + 2.6 * own.y) * slowed;
        let aside = (own.x - 0.5) * 0.9 * far;
        let level = front * (reach * 0.15 + far) + across * aside;
        at = mire.maw.xyz + vec3<f32>(level.x, (own.z - 0.4) * 0.55 * far + 0.010 * s * s, level.y);
        size = reach * (0.10 + 0.75 * slowed * (0.6 + own.z));
        let lives = clamp(s / (0.9 + 0.8 * own.y), 0.0, 1.0);
        seen = step(0.0, since) * smoothstep(0.0, 0.10, lives) * (1.0 - smoothstep(0.35, 1.0, lives)) * 0.24 * mire.goes.w;
        lit = light * 0.05 + burns * 0.30 * exp(-far / (tall * 0.35)) + vec3<f32>(0.0012, 0.0022, 0.0016);
    }

    // What drifts thins out toward the board's border; what flies up and falls again ends there.
    if kind < KIND_GOB + 0.5 {
        let drifts = select(0.0002, reach * 0.8, kind < KIND_MIST + 0.5);
        seen *= smoothstep(0.0, drifts, inside_border(at.xz));
    }
    let centre = mire.foot.xyz + at;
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
    out.seen = vec3<f32>(seen, kind, own.x);
    out.lit = lit;
    return out;
}

@fragment
fn fragment(in: Mote) -> @location(0) vec4<f32> {
    let r = length(in.uv);
    let kind = in.seen.y;
    if kind > KIND_GOB + 0.5 || kind < KIND_MIST + 0.5 {
        let ragged = textureSampleLevel(noise_texture, noise_sampler, vec3<f32>(in.uv * 0.30 + in.seen.z * 7.0, mire.foot.w * 0.04 + in.seen.z), 0.0).r;
        let shape = exp(-3.0 * r * r) * (1.0 - smoothstep(0.6, 1.0, r)) * smoothstep(0.25, 0.7, ragged + 0.2);
        let hides = shape * in.seen.x;
        return vec4<f32>(in.lit * hides, hides);
    }
    if kind < KIND_FLY + 0.5 {
        let shape = 1.0 - smoothstep(0.2, 1.0, r);
        return vec4<f32>(in.lit * shape * shape * in.seen.x, 0.0);
    }
    let edge = 1.0 - smoothstep(0.88, 1.0, r);
    if kind < KIND_BUBBLE + 0.5 {
        // A skin of the water, seen by its edge and by the moon on its crown.
        let rim = smoothstep(0.55, 0.95, r);
        let spot = 1.0 - smoothstep(0.05, 0.30, length(in.uv - vec2<f32>(-0.25, 0.55)));
        let hides = edge * in.seen.x * (0.55 + 0.4 * rim);
        return vec4<f32>((vec3<f32>(0.0012, 0.0026, 0.0014) + in.lit * (0.055 * rim + 0.55 * spot)) * hides, hides);
    }
    // Black, with the moon on one side of it.
    let spot = 1.0 - smoothstep(0.1, 0.65, length(in.uv - vec2<f32>(0.35, 0.35)));
    let hides = edge * in.seen.x;
    return vec4<f32>((vec3<f32>(0.0014, 0.0026, 0.0010) + in.lit * 0.30 * spot) * hides, hides);
}
