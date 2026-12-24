// The eyes that open in the dark as something awakens in it (`umbra.rs`): pale ones, in pairs,
// that hang in the smoke about it, look about, blink, and look at it; and the great one, of three
// lobes, that opens over it and burns, then sinks into its own. One mesh of quads, each placed here and turned to whoever
// looks.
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

struct Lid {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
    // How far open it is, its kind, and two numbers of its own.
    @location(1) @interpolate(flat) seen: vec4<f32>,
    // Which way it looks, across it.
    @location(2) @interpolate(flat) looks: vec2<f32>,
}

const TAU: f32 = 6.28318530718;
const KIND_WATCHES: f32 = 0.0;
const PALE: vec3<f32> = vec3<f32>(0.90, 0.74, 0.28);

fn noise(p: vec3<f32>) -> f32 {
    return textureSampleLevel(noise_texture, noise_sampler, p, 0.0).r;
}

// How far inside the area a place is (x, z from the foot), in metres: nothing outside it.
fn inside_area(p: vec2<f32>) -> f32 {
    let at = (p - umbra.lies.xy) / umbra.lies.zw;
    return textureSampleLevel(inside_texture, inside_sampler, at, 0.0).r * umbra.keeps.x;
}

@vertex
fn vertex(vertex_in: Vertex) -> Lid {
    var out: Lid;
    let vertex = decompress_vertex(vertex_in, vertex_in.instance_index);
    let own = vertex.position;
    let who = vertex.uv_b.y;
    let kind = vertex.uv_b.x;
    let corner = vertex.uv * 2.0 - 1.0;
    let t = umbra.foot.w;
    let foot = umbra.foot.xyz;
    let reach = umbra.size.x;
    let tall = umbra.size.y;
    let left = umbra.goes.w;
    let looker = view.world_position - foot;

    if kind > KIND_WATCHES + 0.5 {
        // The great eye: its quad has room for its fire round it.
        let at = umbra.eye.xyz;
        let to_eye = normalize(looker - at);
        let side = normalize(cross(vec3<f32>(0.0, 1.0, 0.0), to_eye));
        let up = cross(to_eye, side);
        let size = umbra.eye.w * 2.2;
        let world = foot + at + (side * corner.x + up * corner.y) * size;
        out.position = position_world_to_clip(world);
        // As it sinks it is before the piece, though where it is lies within that.
        let nearer = position_world_to_clip(world + to_eye * reach * 2.2 * smoothstep(0.05, 0.5, umbra.rim.w));
        out.position.z = nearer.z / nearer.w * out.position.w;
        if umbra.fire.w <= 0.001 {
            out.position = vec4<f32>(0.0, 0.0, -1.0, 0.0);
        }
        out.uv = corner * 2.2;
        out.seen = vec4<f32>(umbra.goes.y, kind, own.xy);
        // Looked at from over it, it is seen through: what it is over stands under it then.
        out.looks = vec2<f32>(mix(0.25, 1.0, smoothstep(0.93, 0.72, to_eye.y * (1.0 - umbra.rim.w))), 0.0);
        return out;
    }

    // All round, in the smoke, and going round with it; over what stands beside the area where they are
    // not in that.
    let a = TAU * own.x + 0.05 * t * (0.4 + who);
    let far = reach * (1.5 + 2.1 * sqrt(own.z));
    var at = vec3<f32>(cos(a) * far, tall * (0.22 + 1.5 * own.y), sin(a) * far);
    at.y += reach * 0.10 * sin(t * (0.5 + 0.5 * who) + TAU * own.z);
    let high = umbra.keeps.z + reach * 0.3;
    if at.y < high && inside_area(at.xz) < reach * 0.25 {
        at.y = high + tall * 0.7 * own.y;
    }
    let world_at = foot + at;
    let apart = distance(view.world_position, world_at);
    let to_eye = (view.world_position - world_at) / apart;
    let side = normalize(cross(vec3<f32>(0.0, 1.0, 0.0), to_eye));
    let up = cross(to_eye, side);
    // Each opens when it will, and blinks; all are open wide as the great one is; and one after
    // another they close as the dark goes.
    let opens = 1.5 + 3.4 * own.z * who + 1.2 * own.y;
    let blinks = 1.0 - smoothstep(0.965, 0.985, sin(t * (0.9 + 0.8 * who) + 40.0 * own.x)) * (1.0 - umbra.goes.y);
    let wide = mix(0.62 + 0.2 * who, 1.0, umbra.goes.y);
    // They all shut, one after another and quickly, just before it opens, and then open with it.
    let hush = umbra.size.w - 0.62 + 0.30 * who;
    let hushed = smoothstep(hush, hush + 0.13, t) * (1.0 - smoothstep(0.35, 0.75, umbra.goes.y));
    let shuts = 0.55 * who;
    let open = smoothstep(opens, opens + 0.35, t) * blinks * wide * (1.0 - hushed) * (1.0 - smoothstep(shuts, shuts + 0.12, umbra.goes.z)) * left;
    // None before what awakens, nor before whoever looks.
    let to_piece = vec3<f32>(0.0, tall * 0.5, 0.0) - looker;
    let whole = length(to_piece);
    let along = dot(at - looker, to_piece / whole);
    let aside = length(at - looker - to_piece / whole * along);
    let before = (1.0 - smoothstep(whole - reach * 0.2, whole + reach * 0.5, along)) * (1.0 - smoothstep(tall * 0.55, tall * 0.85, aside));
    let hidden = (1.0 - before) * smoothstep(0.05, 0.14, apart);
    let size = max(reach, tall * 0.4) * (0.13 + 0.17 * who * who);
    let tilt = (own.y - 0.5) * 0.5;
    let q = vec2<f32>(corner.x * cos(tilt) - corner.y * 0.62 * sin(tilt), corner.x * sin(tilt) + corner.y * 0.62 * cos(tilt));
    out.position = position_world_to_clip(world_at + (side * q.x + up * q.y) * size * 1.7);
    let seen = open * hidden;
    if seen <= 0.004 {
        out.position = vec4<f32>(0.0, 0.0, -1.0, 0.0);
    }
    out.uv = vec2<f32>(corner.x, corner.y * 0.62) * 1.7;
    out.seen = vec4<f32>(open, kind, hidden, who);
    // It looks about, by starts; and once something rises, at that.
    let glance = floor(t * (0.7 + 0.5 * own.y) + 9.0 * who);
    let about = vec2<f32>(sin(glance * 12.9 + who * 40.0), 0.5 * sin(glance * 7.3 + own.x * 40.0));
    let to_it = vec3<f32>(0.0, tall * 0.7, 0.0) - at;
    let at_it = normalize(vec2<f32>(dot(to_it, side), dot(to_it, up)));
    out.looks = mix(about, at_it, smoothstep(0.1, 0.5, umbra.comes.z));
    return out;
}

// Pale eyes: a pair of almonds, each a slit in a disc of light.
fn watching(in: Lid) -> vec4<f32> {
    let open = in.seen.x;
    var color = vec3<f32>(0.0);
    var hides = 0.0;
    let turned = umbra.fire.w;
    let lit = mix(PALE, umbra.fire.rgb * vec3<f32>(1.0, 0.75, 0.6), smoothstep(0.1, 0.9, turned + umbra.goes.z * 2.0 * umbra.goes.y));
    for (var i = -1.0; i < 1.5; i += 2.0) {
        var q = in.uv - vec2<f32>(0.62 * i, 0.0);
        // Its outer corner is the higher.
        q = vec2<f32>(q.x * i, q.y - 0.10 * q.x * i);
        let high = 0.27 * open * (1.0 - pow(q.x / 0.46, 2.0));
        let inside = smoothstep(-0.02, 0.05, high - abs(q.y)) * step(abs(q.x), 0.46);
        let ball = q - vec2<f32>(in.looks.x * i * 0.15, in.looks.y * 0.07);
        let r = length(ball);
        let slit = smoothstep(0.050, 0.020, abs(ball.x) / (1.0 - min(pow(ball.y / 0.27, 2.0), 0.96)) );
        let glow = mix(1.6, 0.30, smoothstep(0.03, 0.42, r));
        color += lit * inside * glow * (1.0 - 0.97 * slit);
        hides = max(hides, inside);
        // What light it throws in the dark round it.
        color += lit * 0.045 * open * exp(-7.0 * dot(q, q)) * (1.0 - inside);
    }
    return vec4<f32>(color, hides) * in.seen.z;
}

// How far within a lobe of the great eye a place is: 0 at its edge, 1 along its middle.
fn lobe(l: vec2<f32>, open: f32) -> f32 {
    let along = (l.y - 0.52) / 0.46;
    let wide = 0.305 * open * (1.0 - along * along) * (1.0 + 0.22 * along);
    if abs(along) >= 1.0 || wide <= 1e-4 {
        return -1.0;
    }
    return 1.0 - abs(l.x) / wide;
}

fn burning(in: Lid) -> vec4<f32> {
    let t = umbra.foot.w;
    let open = in.seen.x;
    let burns = umbra.fire.w;
    let q = in.uv;
    let r = length(q);
    let out = q / max(r, 1e-4);
    let fire = umbra.fire.rgb;
    let hot = vec3<f32>(1.0, 0.86, 0.52);
    // The air over it shakes.
    let shakes = (vec2<f32>(noise(vec3<f32>(q * 0.45, 0.32 * t)), noise(vec3<f32>(q * 0.45 + 0.5, 0.32 * t))) - 0.5) * 0.10;
    let warped = q + shakes * (0.4 + r);
    var within = -1.0;
    var heat = 0.0;
    var pupil = 0.0;
    var near = 9.0;
    for (var i = 0; i < 3; i++) {
        let a = TAU * (f32(i) / 3.0 + 0.25);
        let axis = vec2<f32>(cos(a), sin(a));
        let l = vec2<f32>(dot(warped, vec2<f32>(axis.y, -axis.x)), dot(warped, axis));
        let inside = lobe(l, open);
        if inside > within {
            within = inside;
            // Fire runs out along it from the middle of all three.
            let licks = noise(vec3<f32>(l.x * 1.7, l.y * 0.75 - 0.42 * t, f32(i) * 0.31));
            let fine = noise(vec3<f32>(l.x * 4.6, l.y * 1.9 - 0.95 * t, f32(i) * 0.31 + 0.5));
            heat = smoothstep(0.0, 0.55, inside + (licks - 0.5) * 0.7) * (0.55 + 0.9 * fine);
        }
        let deep = (l.y - 0.52) / 0.34;
        let slit = 0.055 * (0.55 + 0.45 * open) * (1.0 - deep * deep);
        if abs(deep) < 1.0 {
            pupil = max(pupil, smoothstep(slit + 0.018, slit - 0.012, abs(l.x)) * smoothstep(0.55, 0.95, open));
        }
        // How far off the nearest lobe's middle line is, for the fire that stands round it.
        let on = clamp(l.y, 0.08, 0.98);
        near = min(near, length(l - vec2<f32>(0.0, on)));
    }
    let edge = smoothstep(0.0, 0.10, within);
    // Red at its lids, then the fire's own color, then all but white by the pupil.
    var core = mix(fire * vec3<f32>(0.55, 0.12, 0.06), fire * vec3<f32>(1.25, 1.05, 0.9), smoothstep(0.05, 0.70, heat));
    core = mix(core, hot * 2.3, smoothstep(0.80, 1.40, heat));
    var color = core * edge * (1.0 - pupil);
    // Flames that stand off its edges, and the light in the smoke.
    let tongues = noise(vec3<f32>(out * 0.95, r * 0.62 - 0.36 * t)) * 0.6 + noise(vec3<f32>(out * 2.4, r * 1.3 - 0.75 * t)) * 0.4;
    let stands = max(near - 0.13 * open, 0.0);
    let flames = smoothstep(0.34, 0.72, tongues) * exp(-stands * 5.2) * (1.0 - edge) * open;
    color += mix(fire * vec3<f32>(0.9, 0.34, 0.2), fire * 1.5, smoothstep(0.5, 0.75, tongues)) * flames * 0.95;
    color += fire * 0.24 * exp(-r * 1.9) * (1.0 - edge) * open;
    // The three meet in a point of white.
    color += hot * 1.8 * exp(-pow(r / 0.060, 2.0)) * open;
    let fades = 1.0 - smoothstep(1.55, 2.15, r);
    let hides = clamp(edge * 0.96 + flames * 0.25, 0.0, 1.0);
    return vec4<f32>(color * burns, hides * smoothstep(0.0, 0.3, burns)) * fades * in.looks.x;
}

@fragment
fn fragment(in: Lid) -> @location(0) vec4<f32> {
    if in.seen.y > KIND_WATCHES + 0.5 {
        return burning(in);
    }
    return watching(in);
}
