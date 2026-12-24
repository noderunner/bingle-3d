// What is light and dust in a masque (`masque.rs`): the sparks that go up round what awakens as it
// grows; the dust in the light on it; the black stars of the other country; the smoke that comes up
// through the trap; the glow of each footlight; the scraps of cloth that are
// whirled up round it as the sign burns; the sign's own glow; and its eyes'. One mesh of quads, each
// placed here from numbers of its own and the scene's clock, turned to whoever looks.
//
// A quad's position is three numbers of its own (0 to 1); its first texture coordinates which corner
// this is (0 or 1 each way); its second what kind it is of (`KIND_...`) and a fourth number of its
// own: of a footlight, an eye and a black star, where in their row it stands (0 to 1).

import bevy_pbr::render::{
    forward_io::{Vertex, decompress_vertex},
    view_transformations::position_world_to_clip,
    mesh_view_bindings::view,
};

struct Masque {
    // Where the foot of what awakens is in the world, and the clock in seconds.
    foot: vec4<f32>,
    // How far it reaches and how tall it is, on the stage, and when the sign burns.
    size: vec4<f32>,
    // The way the stage is turned (x, z), how tall what awakens is by itself, and how much of the
    // boards is laid.
    front: vec4<f32>,
    // The opening the curtain hangs in: half how wide, how high, how far behind the foot; and how
    // far up the stage is.
    opening: vec4<f32>,
    // How far the curtain is parted, how far the trap is open, how much smoke there is, and what is
    // left of all of it.
    comes: vec4<f32>,
    // How bright the footlights are, the beams, the sign and the eyes.
    light: vec4<f32>,
    // The curtain's cloth, linear, and how bright the light is that what awakens grows in.
    cloth: vec4<f32>,
    // The sign's light, linear, and how far it reaches.
    sign: vec4<f32>,
    // Where the eyes of what awakens are from its foot (0 for the fourth: none).
    eyes: array<vec4<f32>, 2>,
    // Where the first corner (x, z) of its area's distances is from its foot, and how far they reach.
    lies: vec4<f32>,
    // How deep in the area any place of it lies, how far from the foot the farthest is, and how high over
    // that the air is clear of what stands beside it, in metres.
    keeps: vec4<f32>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> masque: Masque;
@group(constants::MATERIAL_BIND_GROUP) @binding(1) var noise_texture: texture_3d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(2) var noise_sampler: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(3) var inside_texture: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(4) var inside_sampler: sampler;

// How far a place of the world (x, z) is inside the area it is all kept inside, in metres: 0 outside.
fn inside_area(place: vec2<f32>) -> f32 {
    let at = (place - masque.foot.xz - masque.lies.xy) / masque.lies.zw;
    return textureSampleLevel(inside_texture, inside_sampler, at, 0.0).r * masque.keeps.x;
}

struct Mote {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
    // How much of it is seen, its kind, and a number of its own.
    @location(1) @interpolate(flat) seen: vec3<f32>,
    @location(2) @interpolate(flat) lit: vec3<f32>,
}

const TAU: f32 = 6.28318530718;
const KIND_SPARK: f32 = 0.0;
const KIND_DUST: f32 = 1.0;
const KIND_SMOKE: f32 = 2.0;
const KIND_FOOT: f32 = 3.0;
const KIND_SCRAP: f32 = 4.0;
const KIND_SIGN: f32 = 5.0;
const KIND_EYE: f32 = 6.0;
const KIND_STAR: f32 = 7.0;
// Where the footlights stand: how far before the foot, and how high their flames are, in heights of
// what awakens; and how many there are.
const FOOT_Z: f32 = 0.86;
const FOOT_Y: f32 = 0.115;
const FOOTLIGHTS: f32 = 9.0;

// A place of the stage's own frame (x to the right of whoever looks at it, z toward them), from the
// foot in the world's.
fn placed(at: vec3<f32>) -> vec3<f32> {
    let front = masque.front.xy;
    return vec3<f32>(front.y * at.x + front.x * at.z, at.y, -front.x * at.x + front.y * at.z);
}

// How much of what hangs in the air there (in the world) is drawn: all of it over what stands beside the
// area, and lower only what is inside it.
fn kept(place: vec3<f32>) -> f32 {
    let over = smoothstep(0.75, 1.0, (place.y - masque.foot.y) / masque.keeps.z);
    return max(over, smoothstep(0.0, 0.003, inside_area(place.xz)));
}

@vertex
fn vertex(vertex_in: Vertex) -> Mote {
    var out: Mote;
    let vertex = decompress_vertex(vertex_in, vertex_in.instance_index);
    let own = vertex.position;
    let kind = vertex.uv_b.x;
    let who = vertex.uv_b.y;
    let corner = vertex.uv * 2.0 - 1.0;
    let t = masque.foot.w;
    let reach = masque.size.x / masque.size.y;
    let tall = masque.size.y;
    let left = masque.comes.w;
    let wakes = masque.size.w;
    let since = t - wakes;
    let a = TAU * own.x;

    // Everything here is in heights of what awakens, on the stage.
    var at = vec3<f32>(0.0);
    var size = 0.0;
    var long = vec3<f32>(0.0);
    var seen = 0.0;
    var lit = vec3<f32>(0.0);
    if kind < KIND_SPARK + 0.5 {
        // Up round it as it grows, wheeling, in its own heights.
        let own_tall = masque.front.z / tall;
        let k = fract(own.y + t * (0.20 + 0.16 * own.z));
        let far = reach * 0.8 + own_tall * (0.10 + 0.26 * who) * (1.0 - 0.45 * k);
        let turned = a + 2.2 * k + 0.7 * t;
        at = vec3<f32>(cos(turned) * far, own_tall * (0.02 + 1.35 * k), sin(turned) * far);
        size = own_tall * (0.0060 + 0.0110 * own.z * own.z);
        seen = masque.cloth.w * smoothstep(0.0, 0.15, k) * (1.0 - smoothstep(0.55, 1.0, k)) * (0.6 + 0.4 * sin(t * 1.9 + 40.0 * own.x));
        lit = masque.sign.rgb * 2.4;
    } else if kind < KIND_DUST + 0.5 {
        // It drifts, and is seen where the light is.
        let side = select(-1.0, 1.0, who > 0.5);
        let k = own.y;
        let off = vec3<f32>(cos(a), 0.0, sin(a)) * 0.33 * sqrt(own.z);
        let fall = fract(k - 0.022 * t * (0.5 + own.z));
        at = mix(vec3<f32>(0.0), vec3<f32>(side * 1.1, 1.9, 0.85), fall) + off;
        at += 0.05 * vec3<f32>(sin(0.7 * t + 30.0 * own.z), sin(0.5 * t + 20.0 * own.x), cos(0.6 * t + 25.0 * own.y));
        size = 0.0030 + 0.0045 * fract(who * 13.0);
        seen = max(masque.light.y * 0.75, 0.6 * masque.light.z) * (0.35 + 0.65 * pow(0.5 + 0.5 * sin(t * 1.3 + 50.0 * own.x), 2.0));
        lit = mix(vec3<f32>(1.0, 0.86, 0.52), masque.sign.rgb * 1.4, masque.light.z) * 0.9;
    } else if kind < KIND_SMOKE + 0.5 {
        // Up out of the trap and over its edge, and along the boards.
        let k = fract(0.28 * t + own.z);
        let far = reach * 0.8 + 0.85 * k * (0.5 + 0.5 * own.y);
        at = vec3<f32>(cos(a) * far, 0.03 + 0.17 * sin(k * 3.1) * (0.4 + own.y), sin(a) * far);
        size = 0.09 + 0.20 * k;
        // Less of it before what is raised than behind.
        seen = masque.comes.z * smoothstep(0.0, 0.15, k) * (1.0 - smoothstep(0.45, 1.0, k)) * mix(0.30, 0.16, smoothstep(-0.2, 0.6, sin(a)));
        lit = vec3<f32>(0.060, 0.044, 0.026) + vec3<f32>(1.0, 0.56, 0.22) * masque.light.x * 0.045 + vec3<f32>(0.10, 0.075, 0.03) * masque.light.y;
    } else if kind < KIND_FOOT + 0.5 {
        let i = floor(who * FOOTLIGHTS);
        let x = (i / (FOOTLIGHTS - 1.0) - 0.5) * 2.0 * 0.80;
        // They catch from the middle out, and go out from the ends in.
        let order = abs(x) / 0.80;
        let on = smoothstep(0.35 * order, 0.35 * order + 0.45, masque.light.x);
        at = vec3<f32>(x, FOOT_Y - (1.0 - masque.opening.w) * 2.2, FOOT_Z);
        size = 0.150 * (0.94 + 0.06 * sin(t * 9.0 + i * 2.1));
        seen = on * 0.62 * left * step(0.5, masque.opening.w);
        lit = vec3<f32>(1.0, 0.40, 0.07);
    } else if kind < KIND_SCRAP + 0.5 {
        // Whirled up round it, slower and slower, and down.
        let s = max(since - 0.10 - 0.45 * who, 0.0);
        let slowed = (1.0 - exp(-0.9 * s)) / 0.9;
        let far = reach * 1.3 + (0.25 + 0.85 * own.y) * slowed;
        let turned = a + (3.8 - 1.8 * own.y) * slowed;
        let high = 0.10 + (1.1 + 0.9 * own.z) * slowed - 0.13 * s * s;
        at = vec3<f32>(cos(turned) * far, high, sin(turned) * far * 0.75 - 0.05);
        // They tumble: seen now flat, now edge on.
        size = (0.012 + 0.020 * own.z) * (0.25 + 0.75 * abs(sin(t * (2.5 + 3.0 * who) + 9.0 * own.x)));
        long = vec3<f32>(0.4 * cos(t * 2.0 + a), 1.0, 0.0) * (0.010 + 0.022 * own.y);
        seen = step(0.001, s) * smoothstep(0.0, 0.25, s) * smoothstep(0.0, 0.05, high) * (1.0 - smoothstep(2.3, 3.1, s)) * left;
        let from_sign = vec3<f32>(0.0, 1.04, -0.36) - at;
        lit = masque.cloth.rgb * (0.05 + masque.sign.rgb * masque.light.z * 1.5 / (0.35 + 2.0 * dot(from_sign, from_sign)));
    } else if kind < KIND_SIGN + 0.5 {
        at = vec3<f32>(0.0, 1.04, -0.39);
        size = 0.80;
        seen = masque.light.z;
        lit = masque.sign.rgb;
    } else if kind > KIND_EYE + 0.5 {
        // Black, over the towers, each at its own depth in that sky.
        at = vec3<f32>((who - 0.5) * 1.52, 0.62 + 0.74 * own.y, -0.66 - 0.24 * own.z);
        at.y -= (1.0 - masque.opening.w) * 2.2;
        size = 0.030 + 0.034 * own.x;
        seen = smoothstep(0.25 + 0.4 * own.y, 0.55 + 0.4 * own.y, masque.comes.x) * left;
        lit = vec3<f32>(1.0, 0.72, 0.26);
    } else {
        let eye = masque.eyes[i32(who * 2.0)];
        // Its own place, in the world's frame; a little before the face.
        let to_view = normalize(view.world_position - masque.foot.xyz - eye.xyz);
        let centre = masque.foot.xyz + eye.xyz + to_view * 0.02 * tall;
        let side = normalize(cross(vec3<f32>(0.0, 1.0, 0.0), to_view));
        let over = cross(to_view, side);
        let half = 0.085 * tall;
        out.position = position_world_to_clip(centre + (side * corner.x + over * corner.y) * half);
        out.uv = corner;
        out.seen = vec3<f32>(masque.light.w * eye.w, kind, own.x);
        out.lit = masque.sign.rgb;
        if masque.light.w * eye.w <= 0.002 {
            out.position = vec4<f32>(0.0, 0.0, -1.0, 0.0);
        }
        return out;
    }

    let centre = masque.foot.xyz + placed(at) * tall;
    if kind > KIND_DUST + 0.5 && kind < KIND_SMOKE + 0.5 {
        // It lies along the boards, no farther than they do.
        seen *= smoothstep(0.0, 0.5 * size * tall, inside_area(centre.xz));
    } else {
        seen *= kept(centre);
    }
    let apart = distance(view.world_position, centre);
    let to_eye = (view.world_position - centre) / apart;
    // Never smaller than can be drawn steadily; and nothing right before the eye.
    let least = apart * 0.0006;
    let drawn = max(size * tall, least);
    seen *= clamp(size * tall / least, 0.3, 1.0) * smoothstep(0.05, 0.14, apart);
    var side = normalize(cross(vec3<f32>(0.0, 1.0, 0.0), to_eye));
    var over = cross(to_eye, side);
    var stretch = drawn;
    let runs = placed(long) * tall;
    let flies = runs - to_eye * dot(runs, to_eye);
    if length(flies) > drawn * 0.5 {
        over = normalize(flies);
        side = normalize(cross(over, to_eye));
        stretch = length(flies) + drawn;
    }
    out.position = position_world_to_clip(centre + side * corner.x * drawn + over * corner.y * stretch);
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
    let t = masque.foot.w;
    if kind < KIND_DUST + 0.5 {
        let shape = 1.0 - smoothstep(0.2, 1.0, r);
        return vec4<f32>(in.lit * shape * in.seen.x, 0.0);
    }
    if kind < KIND_SMOKE + 0.5 {
        let ragged = textureSampleLevel(noise_texture, noise_sampler, vec3<f32>(in.uv * 0.30 + in.seen.z * 7.0, t * 0.05 + in.seen.z), 0.0).r;
        let hides = exp(-3.0 * r * r) * (1.0 - smoothstep(0.6, 1.0, r)) * smoothstep(0.25, 0.7, ragged + 0.2) * in.seen.x;
        return vec4<f32>(in.lit * hides, hides);
    }
    if kind < KIND_FOOT + 0.5 {
        // A gas flame, and the air about it.
        let q = in.uv * vec2<f32>(1.0, 1.0) - vec2<f32>(0.0, 0.05);
        let flame = exp(-pow(length(q * vec2<f32>(7.5, 4.2)), 2.0));
        let air = exp(-5.0 * r * r) * (1.0 - smoothstep(0.7, 1.0, r));
        return vec4<f32>((vec3<f32>(1.0, 0.62, 0.20) * flame * 1.7 + in.lit * air * 0.30) * in.seen.x, 0.0);
    }
    if kind < KIND_SCRAP + 0.5 {
        let ragged = textureSampleLevel(noise_texture, noise_sampler, vec3<f32>(in.uv * 0.4 + in.seen.z * 9.0, in.seen.z), 0.0).r;
        let hides = (1.0 - smoothstep(0.80, 0.90, max(abs(in.uv.x), abs(in.uv.y)) + 0.7 * (ragged - 0.5))) * in.seen.x;
        return vec4<f32>(in.lit * hides, hides);
    }
    if kind < KIND_SIGN + 0.5 {
        // The air burning round it, in slow rays.
        let a = atan2(in.uv.y, in.uv.x);
        let rays = 0.72 + 0.28 * sin(a * 9.0 + 0.5 * t + 1.6 * sin(a * 4.0 - 0.7 * t));
        let near = 0.30 * exp(-6.5 * r * r) + 0.34 * exp(-3.2 * r) * rays;
        return vec4<f32>(in.lit * near * (1.0 - smoothstep(0.55, 1.0, r)) * in.seen.x, 0.0);
    }
    if kind > KIND_EYE + 0.5 {
        // Black, and the light behind it round its edge.
        let hides = 1.0 - smoothstep(0.52, 0.60, r);
        let rim = exp(-pow((r - 0.60) / 0.13, 2.0)) * (1.0 - smoothstep(0.85, 1.0, r));
        return vec4<f32>(in.lit * rim * 0.16, hides) * in.seen.x;
    }
    // An eye: a slit that burns, and its glow.
    let slit = exp(-pow(length(in.uv * vec2<f32>(6.0, 14.0)), 2.0));
    let glow = exp(-9.0 * r * r) * (1.0 - smoothstep(0.6, 1.0, r));
    return vec4<f32>((mix(in.lit, vec3<f32>(1.0), 0.45) * slit * 2.2 + in.lit * glow * 0.42) * in.seen.x, 0.0);
}
