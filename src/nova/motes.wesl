// What is in the air as something awakens out of a star (`nova.rs`): a sky of stars; what a dark one draws in; what is flung
// out as a bright one bursts; the galaxy the two become, and its gas; what each of them draws after it as they wheel;
// and the light about each, about the piece's heart and in every eye. One mesh of quads, each placed here from
// numbers of its own and the scene's clock.
//
// A quad's position is three numbers of its own (0 to 1); its first texture coordinates which corner this is
// (0 or 1 each way); its second what kind it is of (`KIND_...`) and a fourth number, its own or which of its kind it is.

import bevy_pbr::render::{
    forward_io::{Vertex, decompress_vertex},
    view_transformations::position_world_to_clip,
    mesh_view_bindings::view,
};

struct Nova {
    // Where the foot of what awakens is in the world, and the clock in seconds.
    foot: vec4<f32>,
    // How far it reaches and how tall it is, how far off the area's farthest corner is, and how far out the galaxy
    // goes.
    size: vec4<f32>,
    // The clock of what moves, which stops where the scene is cut short; what is left of all of it; which act it is
    // (`BURST`, `COLLAPSE`, `BOTH`); and how much of the sky is there.
    now: vec4<f32>,
    // The light as it is laid bare, what burns in it, how far all of it has gone, and the light as it wakes.
    goes: vec4<f32>,
    // When it is laid bare, when it wakes, when all of it starts to go, and how far round it has whirled.
    when: vec4<f32>,
    // The star, the dark one and what they become: where each is from the foot, and how far it reaches.
    orbs: array<vec4<f32>, 3>,
    // Of each: how much of it is there, and how far it is torn.
    states: array<vec4<f32>, 3>,
    // How the two wheel: how far apart, from how high to how high, and which way round the star starts.
    orbit: vec4<f32>,
    // The way to whoever looks, from above them (1 long), and which of the three a ball is.
    axis: vec4<f32>,
    // Where its heart is from the foot.
    heart: vec4<f32>,
    // The two lights, linear.
    hot: vec4<f32>,
    cold: vec4<f32>,
    // Where its eyes are from the foot, and how brightly each shines.
    eyes: array<vec4<f32>, 18>,
    // Where the first corner (x, z) of the area's distances is from the foot, and how far they reach.
    lies: vec4<f32>,
    // How deep in the area any place is, how far its farthest corner is from the foot, and how high over
    // that the air is clear of what stands beside it.
    keeps: vec4<f32>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> nova: Nova;
@group(constants::MATERIAL_BIND_GROUP) @binding(1) var noise_texture: texture_3d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(2) var noise_sampler: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(3) var inside_texture: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(4) var inside_sampler: sampler;

const TAU: f32 = 6.28318530718;
const COLLAPSE: f32 = 1.0;
const BOTH: f32 = 2.0;

fn noise(p: vec3<f32>) -> f32 {
    return textureSampleLevel(noise_texture, noise_sampler, p, 0.0).r;
}

// How far inside the area a place is (x, z from the foot), in metres: nothing outside it.
fn inside_area(p: vec2<f32>) -> f32 {
    let at = (p - nova.lies.xy) / nova.lies.zw;
    return textureSampleLevel(inside_texture, inside_sampler, at, 0.0).r * nova.keeps.x;
}

const PI: f32 = 3.14159265359;
const KIND_HEAVEN: f32 = 0.0;
const KIND_DRAWN: f32 = 1.0;
const KIND_FLUNG: f32 = 2.0;
const KIND_ARMS: f32 = 3.0;
// The smoke of a star that burst, or the sheets a galaxy is laid of.
const KIND_GAS: f32 = 4.0;
const KIND_TRAIL: f32 = 5.0;
const KIND_SHINE: f32 = 6.0;
// How far out the sheets go, against where the galaxy's last stars are.
const GALAXY: f32 = 1.12;
// How many pieces a trail is made of, how long ago its end was (seconds), and how many lights there are.
const TRAIL: f32 = 56.0;
const LASTS: f32 = 1.25;
const LIGHTS: f32 = 24.0;
// Which of the lights is which, after the eyes.
const EYES: i32 = 18;
const STAR: i32 = 18;
const RING: i32 = 19;
const DISC: i32 = 20;
const ONE: i32 = 21;
const HEART: i32 = 22;
const BLAZE: i32 = 23;
// How the two wheel (`nova::wheel`).
const WHEELS: f32 = 0.4;
const MEETS: f32 = 6.2;
const SLOW: f32 = 0.4;
const FAST: f32 = 2.85;
const LEANS: f32 = 0.15;
const LEANT: f32 = 0.6;

struct Mote {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
    // Where it is from the foot, and what kind it is of.
    @location(1) at: vec4<f32>,
    // Its light, and how much of it is seen.
    @location(2) @interpolate(flat) lit: vec4<f32>,
    // How old it is (0 to 1), a number of its own, how far out the ball ends in a light about it (0 to 1), and which
    // light it is.
    @location(3) @interpolate(flat) own: vec4<f32>,
    // How far along a trail it is (0 to 1).
    @location(4) along: f32,
}

// Where the star (`side` 0) or the dark one (1) was at a moment (`Lay::wheeling`).
fn wheeling(side: f32, t: f32) -> vec3<f32> {
    let u = clamp((t - WHEELS) / (MEETS - WHEELS), 0.0, 1.0);
    let more = u * u * u;
    let went = TAU * (SLOW * u + FAST * more) + PI * side;
    let a = nova.orbit.w + went;
    let lean = LEANS * nova.size.y * sin(went + LEANT) * (1.0 - u);
    let r = nova.orbit.x * (1.0 - more);
    return vec3<f32>(cos(a) * r, mix(nova.orbit.y, nova.orbit.z, u * u) + lean, sin(a) * r);
}

// What falls toward a middle, `k` of the way there: from the edge of the area, wound the tighter the nearer.
fn falling(k: f32, own: vec3<f32>, middle: vec3<f32>, wide: f32) -> vec3<f32> {
    let goes = k * k;
    let r = wide * (0.55 + 0.50 * own.x) * (1.0 - goes);
    let a = TAU * own.x * 13.0 + 1.9 * goes / (0.30 + (1.0 - goes));
    let low = nova.size.y * (0.02 + 0.95 * own.y * own.y);
    return vec3<f32>(middle.x * goes + cos(a) * r, mix(low, middle.y, smoothstep(0.0, 1.0, goes)), middle.z * goes + sin(a) * r);
}

// How far round (radians) the arm of the star's light is, so far out (1 at the galaxy's edge): the farther out the later.
fn winds(far: f32, laid: f32, called: f32) -> f32 {
    return nova.when.w - 1.9 * log(far + 0.10) - 0.20 * laid * far + 4.5 * called * called;
}

// A place on the galaxy's own plane: through what burns in the piece, and leaning toward whoever looks, so that its
// face is seen from low down.
fn disc(place: vec2<f32>) -> vec3<f32> {
    let toward = normalize(nova.axis.xz);
    let leans = 0.24;
    return vec3<f32>(place.x, nova.heart.y - dot(place, toward) * leans, place.y);
}

@vertex
fn vertex(vertex_in: Vertex) -> Mote {
    var out: Mote;
    let vertex = decompress_vertex(vertex_in, vertex_in.instance_index);
    let own = vertex.position;
    let kind = vertex.uv_b.x;
    let who = vertex.uv_b.y;
    let corner = vertex.uv * 2.0 - 1.0;
    let t = nova.foot.w;
    let moves = nova.now.x;
    let left = nova.now.y;
    let act = nova.now.z;
    let reach = nova.size.x;
    let tall = nova.size.y;
    let farthest = max(nova.size.z, reach);
    let hot = nova.hot.rgb;
    let cold = nova.cold.rgb;
    let white = vec3<f32>(1.0, 0.92, 0.82);
    let bursts = nova.when.x;
    let closes = nova.when.z;
    let laid = max(t - bursts, 0.0);
    let middle = vec3<f32>(0.0, nova.orbit.z, 0.0);

    var at = vec3<f32>(0.0);
    // The way it is drawn out, and how far.
    var drawn_out = vec3<f32>(0.0);
    var size = 0.0;
    var seen = 0.0;
    var lit = vec3<f32>(0.0);
    var old = 0.0;
    var ends = 0.0;
    var which = 0.0;
    var along = 0.0;
    var kept = 1.0;
    // The plane a disc lies in; nought for all that is turned to whoever looks.
    var plane = 0.0;
    if kind < KIND_HEAVEN + 0.5 {
        // Hung in the air all round and over it; called in at the last.
        let a = TAU * own.x + 0.018 * t;
        let up = own.y * own.y * 0.95 + 0.03;
        let far = tall * (1.05 + 1.35 * own.z);
        let level = sqrt(max(1.0 - up * up, 0.0));
        let there = vec3<f32>(cos(a) * level * far, up * far * 1.05, sin(a) * level * far);
        let since = max(t - closes - 0.7 * who, 0.0);
        let k = clamp(since / 0.75, 0.0, 1.0);
        at = mix(there, nova.heart.xyz, k * k * k);
        drawn_out = (nova.heart.xyz - there) * 0.30 * k * k * (1.0 - k);
        let twinkles = 0.62 + 0.38 * sin(t * (0.9 + 2.6 * who) + 40.0 * own.x);
        size = tall * (0.0030 + 0.0085 * who * who * who);
        // They come out one after another, the brightest first.
        let comes = smoothstep(0.0, 0.25, nova.now.w * 1.25 - (1.0 - who));
        // As it wakes, all of them do.
        let calls = nova.goes.w * 0.9;
        seen = max(comes * (1.0 - k), 0.0) * twinkles * left * (1.0 + calls);
        lit = mix(mix(cold, vec3<f32>(0.85, 0.92, 1.15), 0.65), hot, step(0.80, own.y)) * (0.9 + 1.5 * who * who);
    } else if kind < KIND_DRAWN + 0.5 {
        if act < 1.5 {
            // In from the edge of the area, down into the dark one.
            let rate = 0.50 + 0.45 * own.y + 0.16 * moves;
            let k = fract(moves * rate * 0.8 + own.z * 7.0 + who);
            let into = nova.orbs[1].xyz;
            at = falling(k, own, into, farthest);
            let before = falling(max(k - 0.035, 0.0), own, into, farthest);
            drawn_out = (before - at) * (0.6 + 1.6 * k);
            let begins = smoothstep(0.0, 0.9, moves - 0.5 * (1.0 - own.x));
            let over = 1.0 - smoothstep(0.55, 0.95, nova.states[1].y);
            size = tall * (0.0040 + 0.0085 * who * who) * (1.0 - 0.45 * k);
            seen = begins * over * smoothstep(0.0, 0.12, k) * (1.0 - smoothstep(0.93, 1.0, k)) * left;
            lit = mix(cold, vec3<f32>(0.85, 0.92, 1.25), k * k) * (0.7 + 1.9 * k * k + 0.8 * who * who);
        } else {
            // Off the star, and round into the dark one: the more of it the nearer they are.
            let k = fract(t * (0.75 + 0.35 * own.y) + own.z * 5.0);
            let first = wheeling(0.0, moves - 0.16 * k);
            let last = wheeling(1.0, moves);
            let ahead = normalize(wheeling(1.0, moves + 0.02) - wheeling(1.0, moves - 0.02) + vec3<f32>(1e-6, 0.0, 0.0));
            let apart = distance(first, last);
            let any_way = own.zxy * 2.0 - 1.0;
            let bows = sin(PI * k);
            at = mix(first, last, k * k * (3.0 - 2.0 * k)) - ahead * apart * 0.24 * bows + any_way * tall * (0.055 * (1.0 - k) + 0.012);
            drawn_out = (last - first) * 0.075 * bows;
            let feeds = smoothstep(2.0, 4.6, moves) * nova.states[1].x * nova.states[0].x;
            size = tall * (0.0035 + 0.0060 * who * who) * (1.0 - 0.4 * k);
            seen = feeds * smoothstep(0.0, 0.08, k) * (1.0 - smoothstep(0.88, 1.0, k)) * left;
            lit = mix(mix(white, hot, 0.5), cold * 1.2, smoothstep(0.45, 0.95, k)) * (1.0 + 1.3 * who);
        }
    } else if kind < KIND_FLUNG + 0.5 {
        if act > 0.5 && act < 1.5 {
            // It has swallowed enough: what is breathed out of it drifts up.
            let s = max(t - nova.when.y - 0.9 * who, 0.0);
            old = clamp(s / (1.1 + 0.9 * own.z), 0.0, 1.0);
            let a = TAU * own.x + 1.3 * s;
            let r = reach * (0.10 + (0.45 + 0.95 * own.y) * (1.0 - exp(-1.9 * s)));
            at = nova.heart.xyz + vec3<f32>(cos(a) * r, tall * (0.10 + 0.75 * own.z) * (1.0 - exp(-1.5 * s)), sin(a) * r);
            size = tall * (0.0060 + 0.0120 * own.y * own.y);
            seen = step(0.0001, s) * smoothstep(0.0, 0.10, old) * pow(1.0 - old, 1.2) * left;
            lit = mix(hot * 1.6, cold * 1.4, smoothstep(0.15, 0.75, old)) * (1.3 + 1.4 * own.z);
        } else {
            // Out every way but down, slower and slower, from a white heat to a coal's.
            let s = max(t - bursts - 0.16 * who, 0.0);
            old = clamp(s / (1.0 + 1.5 * own.z * own.z), 0.0, 1.0);
            let a = TAU * own.x;
            let up = mix(-0.12, 1.0, pow(own.y, 1.25));
            let level = sqrt(max(1.0 - up * up, 0.0));
            let way = vec3<f32>(cos(a) * level, up, sin(a) * level);
            let goes = tall * select(0.75 + 2.1 * who * who, 0.6 + 1.5 * who, act > 1.5);
            let slowed = 1.0 - exp(-2.1 * s);
            at = middle + way * (tall * 0.22 + goes * slowed) - vec3<f32>(0.0, tall * 0.10 * s * s, 0.0);
            at.y = max(at.y, tall * 0.012);
            drawn_out = way * tall * (0.02 + 0.17 * exp(-2.6 * s));
            size = tall * (0.0050 + 0.0115 * own.z * own.z) * (1.0 - 0.45 * old);
            seen = step(0.0001, s) * smoothstep(0.0, 0.06, old) * pow(1.0 - old, 1.25) * left;
            let light = select(hot, select(hot, cold, fract(a / PI) < 0.5), act > 1.5);
            let coal = light * vec3<f32>(0.95, 0.40, 0.28);
            lit = mix(mix(white * 1.6, light * 1.3, smoothstep(0.0, 0.28, old)), coal, smoothstep(0.35, 0.95, old)) * (1.1 + 1.2 * who);
        }
    } else if kind < KIND_GAS + 0.5 {
        let gas = kind > KIND_ARMS + 0.5;
        if act < 0.5 {
            // Smoke that is lit from within, out over the ground.
            let s = max(t - bursts - 0.1 * who, 0.0);
            old = clamp(s / (1.7 + 0.9 * own.y), 0.0, 1.0);
            let a = TAU * (own.x + who);
            let slowed = 1.0 - exp(-1.5 * s);
            let r = reach * 0.35 + tall * (0.35 + 0.85 * own.z) * slowed;
            size = tall * (0.12 + 0.24 * sqrt(old)) * (0.7 + 0.6 * own.y);
            at = vec3<f32>(cos(a) * r, size * 0.55 + tall * 0.22 * slowed * own.y, sin(a) * r);
            seen = step(0.0001, s) * smoothstep(0.0, 0.15, old) * pow(1.0 - old, 1.6) * 0.42 * left;
            lit = mix(hot * vec3<f32>(1.0, 0.50, 0.28), hot * vec3<f32>(0.45, 0.10, 0.10), old);
        } else if gas {
            // One of the sheets the galaxy is laid of, each a cut through it at its own height.
            let k = clamp((t - closes - 0.25) / 1.05, 0.0, 1.0);
            let called = k * k * (3.0 - 2.0 * k);
            let spread = (1.0 - exp(-1.9 * laid)) * (1.0 - 0.96 * called);
            let up = who * 2.0 - 1.0;
            let place = corner * nova.size.w * GALAXY * spread;
            at = disc(place);
            at.y += up * tall * 0.055 * spread;
            seen = smoothstep(0.0, 0.45, laid) * (1.0 - smoothstep(0.86, 1.0, k)) * left;
            out.position = position_world_to_clip(nova.foot.xyz + at);
            if seen <= 0.002 {
                out.position = vec4<f32>(0.0, 0.0, -1.0, 0.0);
            }
            out.at = vec4<f32>(at, kind);
            out.uv = corner * GALAXY;
            out.lit = vec4<f32>(hot, seen);
            out.own = vec4<f32>(up, called, laid, 0.0);
            out.along = 0.0;
            return out;
        } else {
            // The galaxy: two arms, wound the tighter the nearer the middle, the one of the star's light, the other of the
            // dark one's, and white where they are the same.
            let arm = floor(own.y * 2.0);
            let jitter = fract(own.y * 2.0) * 2.0 - 1.0;
            let far = mix(0.05, 1.0, pow(own.x, 0.62));
            let wide = nova.size.w;
            let spread = 1.0 - exp(-1.9 * max(laid - 0.12 * own.z, 0.0));
            // In again, the farthest last.
            let since = max(t - closes - 0.60 * far - 0.15 * own.z, 0.0);
            let k = clamp(since / 0.85, 0.0, 1.0);
            let called = k * k * (3.0 - 2.0 * k);
            let r = wide * far * spread * (1.0 - called);
            let strays = jitter * abs(jitter) * (0.55 + 0.35 * (1.0 - far)) + (own.z - 0.5) * 0.25;
            let a = winds(far, laid, called) + arm * PI + strays;
            let bulge = exp(-far * 5.0);
            let high = (own.z * 2.0 - 1.0) * (0.040 + 0.20 * bulge) * tall * spread;
            at = disc(vec2<f32>(cos(a), sin(a)) * r);
            at.y += high * (1.0 - called);
            at = mix(at, nova.heart.xyz, called * called);
            let light = select(hot, cold, arm > 0.5);
            let core = mix(hot, white, 0.7);
            let hue = mix(light, core, smoothstep(0.30, 0.02, far));
            // As it wakes a wave of light runs out through all of it.
            let woke = max(t - nova.when.y, 0.0);
            let ran = 1.5 * (1.0 - exp(-1.5 * woke));
            let wave = exp(-pow((far - ran) / 0.13, 2.0)) * exp(-0.9 * woke) * smoothstep(0.0, 0.12, woke);
            let there = smoothstep(0.0, 0.35, laid) * (1.0 - smoothstep(0.80, 1.0, k)) * left;
            size = tall * (0.0036 + 0.0100 * who * who * who) * (1.0 + 0.7 * wave);
            let twinkles = 0.75 + 0.25 * sin(t * (1.0 + 3.0 * who) + 50.0 * own.x);
            seen = there * twinkles;
            lit = mix(hue, white, 0.35 * own.z) * (0.95 + 1.7 * who * who + 2.2 * wave + 0.8 * nova.goes.x);
            drawn_out = normalize(vec3<f32>(-sin(a), 0.0, cos(a))) * tall * (0.05 * exp(-3.0 * laid) + 0.07 * called * (1.0 - k));
        }
    } else if kind < KIND_TRAIL + 0.5 {
        // What each draws after it: a ribbon along the way it came, turned to whoever looks.
        let n = who * 2.0 * TRAIL - 0.5;
        let side = floor(n / TRAIL + 0.001);
        along = (n - side * TRAIL + vertex.uv.x) / TRAIL;
        let was = moves - along * LASTS;
        at = wheeling(side, was);
        let tangent = wheeling(side, was + 0.01) - wheeling(side, was - 0.01);
        let to_eye = normalize(view.world_position - nova.foot.xyz - at);
        let over = normalize(cross(tangent + vec3<f32>(0.0, 1e-7, 0.0), to_eye) + vec3<f32>(0.0, 1e-7, 0.0));
        let orb = nova.orbs[i32(side)];
        let grown = nova.states[i32(side)].x;
        let wide = max(orb.w, tall * 0.03) * 0.80 * pow(1.0 - along, 0.8);
        let placed = at + over * corner.y * wide;
        // Faster, brighter: hardly there as they set out.
        let speed = length(tangent) / 0.02 / tall;
        seen = grown * smoothstep(0.20, 1.9, speed) * step(WHEELS + 0.05, was) * left;
        lit = select(hot, cold * 1.25, side > 0.5);
        out.position = position_world_to_clip(nova.foot.xyz + placed);
        if seen <= 0.002 {
            out.position = vec4<f32>(0.0, 0.0, -1.0, 0.0);
        }
        out.at = vec4<f32>(placed, kind);
        out.uv = vec2<f32>(vertex.uv.x, corner.y);
        out.lit = vec4<f32>(lit, seen);
        out.own = vec4<f32>(side, 0.0, 0.0, 0.0);
        out.along = along;
        return out;
    } else {
        let one = i32(who * LIGHTS);
        which = f32(one);
        kept = 0.0;
        if one < EYES {
            let eye = nova.eyes[one];
            // Before the eye itself, which would hide it.
            at = eye.xyz + normalize(view.world_position - nova.foot.xyz - eye.xyz) * tall * 0.045;
            size = tall * mix(0.060, 0.190, eye.w);
            seen = eye.w * left;
            lit = hot;
        } else if one == STAR {
            let orb = nova.orbs[0];
            at = orb.xyz;
            size = orb.w * 2.7;
            ends = orb.w / size;
            seen = nova.states[0].x * (1.0 - smoothstep(0.0, 0.7, nova.states[0].y));
            lit = hot * 0.62;
        } else if one == RING {
            let orb = nova.orbs[1];
            at = orb.xyz;
            size = orb.w * 2.3;
            ends = orb.w / size;
            seen = nova.states[1].x;
            lit = cold;
        } else if one == DISC {
            let orb = nova.orbs[1];
            at = orb.xyz;
            size = orb.w * 2.5;
            ends = orb.w / size;
            seen = nova.states[1].x;
            lit = cold;
            plane = 1.0;
        } else if one == ONE {
            let orb = nova.orbs[2];
            at = orb.xyz;
            size = orb.w * 2.4;
            ends = orb.w / size;
            seen = nova.states[2].x * (1.0 - 0.8 * nova.states[2].y);
            lit = mix(hot, cold, 0.45) * 0.60;
        } else if one == HEART {
            // Before the piece, whose flesh would hide it; and what has gone into it is seen in it a while.
            at = nova.heart.xyz + normalize(view.world_position - nova.foot.xyz - nova.heart.xyz) * reach * 0.75;
            let filled = smoothstep(0.35, 0.8, nova.goes.z) * (1.0 - smoothstep(0.85, 1.0, nova.goes.z));
            let swallows = select(0.0, smoothstep(0.65, 1.0, nova.states[1].y) * (1.0 - closed_of()), act > 0.5 && act < 1.5);
            seen = max(filled * step(1.5, act), max(swallows, nova.goes.y * 0.65 * step(act, 1.5))) * left;
            size = tall * (0.42 + 0.20 * nova.goes.x);
            lit = mix(hot, white, 0.20) * select(0.55, 0.85, act > 1.5);
        } else {
            // The whole of the light as it bursts, in rays.
            at = middle;
            size = tall * (1.1 + 1.0 * (1.0 - exp(-2.0 * laid)));
            seen = nova.goes.x * select(1.0, 0.0, act > 0.5 && act < 1.5);
            lit = select(hot, mix(hot, cold, 0.35), act > 1.5) * 0.42;
        }
    }

    // Low down none is past the outline of the area.
    if kept > 0.5 {
        let soft = max(reach * 0.08, size * 0.8);
        seen *= max(smoothstep(0.0, soft, inside_area(at.xz)), smoothstep(nova.keeps.z, nova.keeps.z + reach * 0.3, at.y - size));
    }
    let centre = nova.foot.xyz + at;
    let apart = distance(view.world_position, centre);
    let to_eye = (view.world_position - centre) / apart;
    // Never smaller than can be drawn steadily; and nothing right before the eye.
    let least = apart * 0.0006;
    let drawn = max(size, least);
    seen *= smoothstep(0.05, 0.14, apart) * clamp(size / least, 0.3, 1.0);
    var side = normalize(cross(vec3<f32>(0.0, 1.0, 0.0), to_eye));
    var over = cross(to_eye, side);
    var longer = 1.0;
    let long = length(drawn_out);
    if long > 1e-6 {
        // Drawn out the way it goes, as far as that is seen from the side.
        let way = drawn_out / long;
        let flat_way = way - to_eye * dot(way, to_eye);
        let shows = length(flat_way);
        if shows > 0.02 {
            over = flat_way / shows;
            side = cross(over, to_eye);
            longer = 1.0 + long * shows / drawn;
        }
    }
    if plane > 0.5 {
        // A disc about the dark one, leaning, that turns slowly over.
        let lean = 0.17;
        let turns = 0.25 * t;
        let normal = normalize(vec3<f32>(sin(lean) * cos(turns), cos(lean), sin(lean) * sin(turns)));
        side = normalize(cross(normal, vec3<f32>(0.0, 0.0, 1.0)));
        over = cross(normal, side);
    }
    let placed = (side * corner.x + over * corner.y * longer) * drawn;
    out.position = position_world_to_clip(centre + placed);
    if seen <= 0.002 {
        out.position = vec4<f32>(0.0, 0.0, -1.0, 0.0);
    }
    out.at = vec4<f32>(at + placed, kind);
    out.uv = corner;
    out.lit = vec4<f32>(lit, seen);
    out.own = vec4<f32>(old, own.x * 7.0 + own.y, ends, which);
    out.along = along;
    return out;
}

// How far all of it has gone.
fn closed_of() -> f32 {
    return nova.goes.z;
}

// The ring of light about the dark one, `far` out from its edge, that way round.
fn streams(far: f32, round: f32, t: f32) -> f32 {
    // Faster the nearer in.
    let turned = round - t * (1.4 + 2.6 * exp(-far * 2.2));
    let way = vec2<f32>(cos(turned), sin(turned));
    let a = noise(vec3<f32>(way * 0.55, far * 1.1));
    let b = noise(vec3<f32>(way * 1.2, far * 3.1 + 0.4));
    return 0.35 + 0.9 * a * a + 0.8 * pow(1.0 - abs(2.0 * b - 1.0), 4.0);
}

// The galaxy, `p` from its middle (1 at its edge), `up` over its plane (-1 to 1).
fn galaxy(p: vec2<f32>, up: f32, called: f32, laid: f32) -> vec4<f32> {
    let far = length(p);
    let round = atan2(p.y, p.x);
    let phase = round - winds(far, laid, called);
    // What is in it turns with it.
    let turned = -nova.when.w + 0.20 * laid * far;
    let q = vec2<f32>(p.x * cos(turned) - p.y * sin(turned), p.x * sin(turned) + p.y * cos(turned));
    let great = noise(vec3<f32>(q * 0.55 + 0.3, up * 0.05 + 0.2));
    let fine = noise(vec3<f32>(q * 1.45, up * 0.12 + 0.6));
    let grain = noise(vec3<f32>(q * 3.6 + 0.7, up * 0.25));
    let clouds = great * 0.45 + fine * 0.35 + grain * 0.20;
    let bent = phase + (great - 0.5) * 1.3 + (fine - 0.5) * 0.6;
    let across = cos(bent);
    let arms = pow(abs(across), 3.2);
    // Thin at its edge, and thick in the middle.
    let thick = 0.34 + 0.66 * exp(-far * 3.2);
    let within = exp(-pow(up / thick, 2.0) * 1.6);
    let ends = 1.0 - smoothstep(0.62, 1.05, far + 0.25 * (great - 0.5));
    let gas = arms * smoothstep(0.30, 0.66, clouds) * (0.45 + 0.85 * exp(-far * 1.7));
    let hue = mix(nova.cold.rgb, nova.hot.rgb, smoothstep(-0.35, 0.35, across));
    let core = exp(-far * far * 60.0) * 0.55 + exp(-far * 8.0) * 0.40;
    // Where stars are born in it, of a rosy light.
    let births = smoothstep(0.64, 0.80, grain) * smoothstep(0.42, 0.60, fine) * arms * smoothstep(0.12, 0.3, far);
    let woke = max(nova.foot.w - nova.when.y, 0.0);
    let ran = 1.5 * (1.0 - exp(-1.5 * woke));
    let wave = exp(-pow((far - ran) / 0.10, 2.0)) * exp(-0.9 * woke) * smoothstep(0.0, 0.12, woke);
    let bright = 0.75 + 0.55 * nova.goes.x + 0.45 * nova.goes.w + 2.2 * wave;
    var color = hue * gas * bright + mix(nova.hot.rgb, vec3<f32>(1.0, 0.9, 0.8), 0.6) * core * (0.45 + 0.8 * nova.goes.x + 0.5 * nova.goes.w);
    color += vec3<f32>(1.0, 0.22, 0.48) * births * 1.1 * bright;
    // Dark dust along the inside of each arm.
    let lane = pow(max(cos(2.0 * bent + 1.5), 0.0), 3.0) * smoothstep(0.42, 0.62, 1.0 - fine) * smoothstep(0.05, 0.2, far);
    // Thinner about what stands in it.
    let bare = mix(0.16, 1.0, smoothstep(0.10, 0.42, far));
    return vec4<f32>(color, 0.55 * lane + 0.22 * gas) * within * ends * bare;
}

// How little of what is at a place is before the piece, for whoever looks (0 to 1): what is, is seen through.
fn aside(at: vec3<f32>) -> f32 {
    let eye = view.world_position - nova.foot.xyz;
    let goes = at - eye;
    let level = max(length(goes.xz), 1e-5);
    // Where that way of looking passes nearest to the piece's middle.
    let k = -dot(eye.xz, goes.xz) / (level * level);
    let past = distance(eye.xz + goes.xz * k, vec2<f32>(0.0)) / (nova.size.x * 0.85);
    let high = (eye.y + goes.y * k) / nova.size.y;
    let before = smoothstep(1.0, 1.25, k) * smoothstep(-0.15, 0.1, high) * (1.0 - smoothstep(0.95, 1.2, high));
    return 1.0 - 0.80 * before * exp(-past * past);
}

@fragment
fn fragment(in: Mote) -> @location(0) vec4<f32> {
    let kind = in.at.w;
    let seen = in.lit.w;
    let t = nova.foot.w;
    if kind > KIND_TRAIL - 0.5 && kind < KIND_TRAIL + 0.5 {
        let off = abs(in.uv.y);
        let k = in.along;
        let threads = pow(1.0 - abs(2.0 * noise(vec3<f32>(in.uv.y * 0.34 + in.own.x * 0.5, k * 0.9 - t * 1.4, 0.3)) - 1.0), 2.0);
        let core = exp(-off * off * 14.0) * 0.8 + (0.25 + 0.9 * threads) * (1.0 - smoothstep(0.35, 1.0, off)) * 0.55;
        let white = mix(in.lit.rgb, vec3<f32>(1.2, 1.1, 1.0), 0.55 * (1.0 - smoothstep(0.0, 0.3, k)));
        return vec4<f32>(white * core * pow(1.0 - k, 1.7) * seen, 0.0);
    }
    if kind > KIND_GAS - 0.5 && kind < KIND_GAS + 0.5 && nova.now.z > 1.5 {
        // Low down it is not past the outline of the area either.
        let clear = max(smoothstep(0.0, nova.size.x * 0.12, inside_area(in.at.xz)), smoothstep(nova.keeps.z, nova.keeps.z + nova.size.x * 0.3, in.at.y));
        let near = smoothstep(0.04, 0.16, distance(view.world_position, nova.foot.xyz + in.at.xyz));
        return galaxy(in.uv, in.own.x, in.own.y, in.own.z) * (0.30 * aside(in.at.xyz) * seen * clear * near * smoothstep(0.0, nova.size.y * 0.04, in.at.y));
    }
    let far = length(in.uv);
    if far >= 1.0 {
        discard;
    }
    let round = atan2(in.uv.y, in.uv.x);
    if kind > KIND_SHINE - 0.5 {
        let one = i32(in.own.w + 0.5);
        let edge = in.own.z;
        // None of it ends in a line where it stands in the ground.
        let fades = (1.0 - smoothstep(0.65, 1.0, far)) * smoothstep(0.0, nova.size.y * 0.16, in.at.y);
        if one < EYES {
            // A light with a long gleam across it.
            let across = exp(-abs(in.uv.y) * 34.0) * exp(-abs(in.uv.x) * 3.2) + 0.55 * exp(-abs(in.uv.x) * 40.0) * exp(-abs(in.uv.y) * 5.0);
            let shape = 0.55 * exp(-far * 6.0) + across * smoothstep(0.15, 0.8, seen) * 1.7;
            let core = vec3<f32>(1.0, 0.82, 0.52) * exp(-far * far * 60.0) * 3.2;
            return vec4<f32>((in.lit.rgb * shape * 1.8 + core) * fades * seen, 0.0);
        }
        if one == STAR || one == ONE {
            // Its crown: from its edge out, in streamers.
            let off = max(far - edge * 0.97, 0.0) / (1.0 - edge * 0.97);
            let way = in.uv / max(far, 1e-4);
            let flares = noise(vec3<f32>(way * 0.62, off * 0.20 - t * 0.16)) * 0.6 + noise(vec3<f32>(way * 1.5, off * 0.35 - t * 0.27 + 0.4)) * 0.4;
            let shape = 0.85 * exp(-off * 9.0) + (0.16 + 0.95 * smoothstep(0.42, 0.80, flares)) * exp(-off * 3.4) * 0.75;
            return vec4<f32>(in.lit.rgb * shape * fades * seen, 0.0);
        }
        if one == RING || one == DISC {
            let off = (far - edge) / (1.0 - edge);
            if one == RING {
                // The light bent round it: a thin line, and over and under it what is behind it.
                let line = exp(-pow((far - edge * 1.055) / (edge * 0.030), 2.0));
                let bent = exp(-pow((far - edge * 1.30) / (edge * 0.17), 2.0)) * (0.30 + 0.70 * abs(in.uv.y) / max(far, 1e-4));
                let glow = exp(-max(off, 0.0) * 5.0) * 0.22;
                let color = vec3<f32>(1.05, 1.08, 1.35) * line * 1.3 + in.lit.rgb * (bent * streams(0.3, round, t) * 1.0 + glow);
                return vec4<f32>(color * fades * seen, 0.0);
            }
            if off < 0.10 {
                discard;
            }
            // It comes toward whoever looks on the one side, and is the brighter there.
            let nearer = normalize(cross(vec3<f32>(0.0, 1.0, 0.0), view.world_position - nova.foot.xyz - nova.orbs[1].xyz));
            let where_ = normalize(in.at.xyz - nova.orbs[1].xyz);
            let brighter = 1.0 + 0.55 * dot(nearer, where_);
            let shape = streams(off * 2.0, round, t) * smoothstep(0.10, 0.20, off) * exp(-off * 2.3);
            let color = mix(vec3<f32>(1.1, 1.1, 1.35), in.lit.rgb, smoothstep(0.08, 0.50, off));
            return vec4<f32>(color * shape * brighter * (1.0 - smoothstep(0.6, 1.0, far)) * seen * 1.25, 0.0);
        }
        if one == HEART {
            let beats = 0.85 + 0.15 * sin(t * 7.0);
            let shape = exp(-far * far * 16.0) * 0.8 + 0.30 * exp(-far * 4.0);
            return vec4<f32>(in.lit.rgb * shape * beats * fades * seen, 0.0);
        }
        // The burst's rays, which turn slowly, two sets of them the two ways.
        let way = in.uv / max(far, 1e-4);
        let a = 0.09 * t;
        let slow = vec2<f32>(way.x * cos(a) - way.y * sin(a), way.x * sin(a) + way.y * cos(a));
        let fast = vec2<f32>(way.x * cos(a) + way.y * sin(a), way.y * cos(a) - way.x * sin(a));
        let rays = smoothstep(0.45, 0.80, noise(vec3<f32>(slow * 0.85, 0.3))) + 0.6 * smoothstep(0.48, 0.78, noise(vec3<f32>(fast * 1.7, 0.7)));
        let shape = 0.55 * exp(-far * far * 5.0) + rays * exp(-far * 2.6) * 0.85;
        return vec4<f32>(in.lit.rgb * shape * (1.0 - smoothstep(0.45, 1.0, far)) * smoothstep(0.0, nova.size.y * 0.5, in.at.y) * seen, 0.0);
    }
    if kind > KIND_ARMS + 0.5 {
        // Gas: rags that turn slowly.
        let whose = in.own.y;
        let a = whose * 5.0 + 0.15 * t;
        let p = vec2<f32>(in.uv.x * cos(a) - in.uv.y * sin(a), in.uv.x * sin(a) + in.uv.y * cos(a));
        let rags = noise(vec3<f32>(p * 0.24 + whose, whose * 0.7 + 0.03 * t)) * 0.65 + noise(vec3<f32>(p * 0.62 - whose, 0.05 * t)) * 0.35;
        let body = smoothstep(0.34, 0.74, rags + 0.34 * (1.0 - far)) * (1.0 - smoothstep(0.35, 1.0, far));
        let low = smoothstep(0.0, nova.size.y * 0.05, in.at.y);
        return vec4<f32>(in.lit.rgb * body * (0.5 + rags) * low * seen, 0.0);
    }
    let shape = 1.0 - smoothstep(0.20, 1.0, far);
    return vec4<f32>(in.lit.rgb * shape * seen, 0.0);
}
