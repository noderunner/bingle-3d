// The ground under something that awakens out of a star (`nova.rs`). Under one that bursts it breaks open, from under it
// out, and what is beneath shines through; under one that falls in, all the light on it runs inward; and under two
// that wheel about one another it is a sky, over which each draws its light, and then a galaxy.

import bevy_pbr::render::forward_io::VertexOutput;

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
// When the two meet (`nova::MEETS`).
const MEETS: f32 = 6.2;

fn noise(p: vec3<f32>) -> f32 {
    return textureSampleLevel(noise_texture, noise_sampler, p, 0.0).r;
}

// How far inside the area a place is (x, z from the foot), in metres: nothing outside it.
fn inside_area(p: vec2<f32>) -> f32 {
    let at = (p - nova.lies.xy) / nova.lies.zw;
    return textureSampleLevel(inside_texture, inside_sampler, at, 0.0).r * nova.keeps.x;
}

// Two numbers of a cell's own, 0 to 1.
fn chances(cell: vec2<f32>) -> vec2<f32> {
    let q = vec2<u32>(vec2<i32>(floor(cell + 0.5)));
    var n = q.x * 1664525u + q.y * 2246822519u + 1013904223u;
    n = (n ^ (n >> 15u)) * 2246822519u;
    n = (n ^ (n >> 13u)) * 3266489917u;
    n ^= n >> 16u;
    let m = (n ^ (n >> 14u)) * 2654435761u;
    return vec2<f32>(f32(n >> 8u), f32((m ^ (m >> 15u)) >> 8u)) / 16777215.0;
}

fn gauss(x: f32) -> f32 {
    return exp(-x * x);
}

// Noise over the ground, cut through its cube askew, so that nothing of the cube's own grid shows in it.
fn over_ground(q: vec2<f32>, own: f32) -> f32 {
    return noise(vec3<f32>(dot(q, vec2<f32>(0.78, 0.37)), dot(q, vec2<f32>(-0.45, 0.71)), dot(q, vec2<f32>(0.43, -0.60)) + own));
}

// How far a place is from the nearest of the cracks between cells, and how far that cell is raised.
fn cracks(p: vec2<f32>) -> vec2<f32> {
    let cell = floor(p);
    var nearest = 9.0;
    var mine = vec2<f32>(0.0);
    var own = vec2<f32>(0.0);
    for (var i = 0; i < 9; i++) {
        let there = cell + vec2<f32>(f32(i % 3) - 1.0, f32(i / 3) - 1.0);
        let point = there + 0.15 + 0.7 * chances(there);
        let d = distance(p, point);
        if d < nearest {
            nearest = d;
            mine = point;
            own = chances(there + 71.0);
        }
    }
    var edge = 9.0;
    for (var i = 0; i < 25; i++) {
        let there = cell + vec2<f32>(f32(i % 5) - 2.0, f32(i / 5) - 2.0);
        let point = there + 0.15 + 0.7 * chances(there);
        let apart = point - mine;
        if dot(apart, apart) > 1e-5 {
            edge = min(edge, dot(0.5 * (mine + point) - p, normalize(apart)));
        }
    }
    return vec2<f32>(edge, own.x);
}

// What grows out from under it, `reaches` far: stems, each on a way of its own, that fork, and end in a light. How
// bright a place is.
fn tendrils(r: f32, round: f32, reaches: f32) -> f32 {
    let many = 15.0;
    let share = round / TAU * many;
    var light = 0.0;
    for (var k = -1; k <= 1; k++) {
        let i = floor(share) + f32(k);
        let id = i - many * floor(i / many);
        let own = chances(vec2<f32>(id, 7.0));
        let other = chances(vec2<f32>(id, 19.0));
        // It winds as it goes, more slowly and more quickly.
        let winds = (noise(vec3<f32>(id * 0.137, r * 0.62, 0.3)) - 0.5) * 0.75 + (noise(vec3<f32>(id * 0.213, r * 2.1, 0.6)) - 0.5) * 0.16;
        let middle = (i + 0.5 + 0.7 * (own.x - 0.5)) / many * TAU;
        let off = (round - middle) * r - winds * smoothstep(0.0, 0.8, r);
        let forks = 0.30 + 0.50 * own.y;
        let past = max(r - forks, 0.0);
        let d = abs(abs(off) - 0.30 * past * past / (past + 0.12));
        let ends = reaches * (0.62 + 0.38 * other.x);
        let thick = 0.017 * (1.0 - 0.55 * smoothstep(0.0, ends, r)) + 0.003;
        let there = 1.0 - smoothstep(ends - 0.05, ends, r);
        // What it swallowed runs out through them.
        let runs = 0.55 + 0.75 * pow(0.5 + 0.5 * sin(r * 8.0 - 7.0 * nova.foot.w + 6.0 * other.y), 3.0);
        light += (gauss(d / thick) + 0.20 * exp(-d / (thick * 3.5))) * there * runs;
        light += 1.6 * exp(-(d * d + (r - ends) * (r - ends)) / 0.0011);
    }
    return light;
}

// The stars on a flat sky: one to a cell or none, each its own size, slowly breathing.
fn stars(p: vec2<f32>, few: f32) -> f32 {
    let cell = floor(p);
    let own = chances(cell);
    if own.x < few {
        return 0.0;
    }
    let other = chances(cell + 57.0);
    let d = fract(p) - (0.25 + 0.5 * other);
    let bright = (own.x - few) / (1.0 - few);
    let size = 0.045 + 0.075 * bright * bright;
    return exp(-dot(d, d) / (size * size)) * (0.25 + bright) * (0.75 + 0.25 * sin(nova.foot.w * (0.8 + own.y) + 40.0 * own.y));
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let tall = nova.size.y;
    let place = in.world_position.xz - nova.foot.xz;
    // It ends at the area's outline, whose own line is left.
    let kept = smoothstep(0.0003, 0.0014, inside_area(place));
    if kept <= 0.0 {
        discard;
    }
    // In heights of what awakens.
    let p = place / tall;
    let r = length(p);
    let round = atan2(p.y, p.x);
    let reach = nova.size.x / tall;
    let farthest = max(nova.keeps.y / tall, reach);
    let t = nova.foot.w;
    let moves = nova.now.x;
    let left = nova.now.y;
    let act = nova.now.z;
    let hot = nova.hot.rgb;
    let cold = nova.cold.rgb;
    let laid = t - nova.when.x;
    let closed = nova.goes.z;
    let worn = over_ground(p * 0.9, 0.2);
    let fine = over_ground(p * 2.6, 0.6);
    var color = vec3<f32>(0.0);
    var hides = 0.0;

    if act < 0.5 {
        // --- It breaks open -----------------------------------------------------------
        let runs = smoothstep(0.15, 1.6, moves) * farthest * 1.25;
        let ahead = runs - r - 0.35 * (worn - 0.5);
        let open = smoothstep(0.0, 0.22, ahead);
        let bend = vec2<f32>(over_ground(p * 0.8, 0.31), over_ground(p * 0.8, 0.77)) - 0.5;
        let great = cracks(p * 3.6 + bend * 1.6);
        let small = cracks(p * 8.3 + bend * 2.4 + 5.0);
        let wide = (0.050 + 0.075 * exp(-r * 1.4)) * open;
        // It cools from its edge in.
        let cools = smoothstep(0.0, 0.5, closed * (1.7 + farthest) - (farthest - r) - 0.35 * fine);
        let heat = (1.0 - cools) * (0.55 + 0.30 * nova.states[0].x + 0.7 * nova.goes.x);
        let gap = 1.0 - smoothstep(wide * 0.25, wide + 1e-4, great.x);
        let hair = (1.0 - smoothstep(0.0, 0.05, small.x)) * exp(-r * 0.9) * 0.6;
        let glows = exp(-great.x / (0.06 + wide * 1.6)) * open;
        let flows = 0.55 + 0.9 * over_ground(p * 1.7 + vec2<f32>(0.0, -0.12 * t), 0.13 * t);
        let near = 0.35 + 1.1 * exp(-r * 1.15);
        color += mix(hot * vec3<f32>(1.0, 0.42, 0.18), vec3<f32>(1.7, 1.25, 0.70), smoothstep(0.5, 1.4, near * flows * heat)) * gap * heat * flows * near * 1.7;
        color += hot * vec3<f32>(1.0, 0.36, 0.12) * (glows * 0.30 + hair * open) * heat * near;
        // What is left of the ground between is burnt.
        hides = open * (0.90 + 0.06 * great.y) * (1.0 - closed);
        let slabs = (0.010 + 0.030 * great.y * fine) * smoothstep(wide, wide + 0.10, great.x);
        color += hot * vec3<f32>(1.0, 0.55, 0.40) * slabs * open * (0.4 + heat) * (1.0 - closed);
        // The star's own light on it.
        let lit = nova.states[0].x * (1.0 - nova.states[0].y);
        color += hot * 0.16 * lit * gauss(r / (nova.orbs[0].w / tall * 1.7)) * (0.6 + 0.8 * fine);
        if laid > 0.0 {
            // And as that bursts a wave of it runs out over everything.
            let ran = reach * 0.5 + farthest * 1.25 * (1.0 - exp(-2.3 * laid));
            let thick = 0.045 + 0.10 * laid;
            let ring = gauss((r - ran) / thick) + 0.35 * gauss((r - ran * 0.80) / (thick * 1.3));
            color += mix(hot, vec3<f32>(1.3, 1.0, 0.7), 0.35) * ring * exp(-1.5 * laid) * smoothstep(0.0, 0.12, laid) * (0.6 + 0.8 * fine);
        }
    } else if act < 1.5 {
        // --- It runs inward -----------------------------------------------------------
        let there = nova.states[1].x * (1.0 - nova.states[1].y);
        let pulls = smoothstep(0.05, 1.5, moves);
        let gone = closed;
        // Lines wound toward the middle, which slide along themselves, the faster the longer it goes on.
        let wound = log(r + 0.12);
        let slid = 0.55 * moves + 0.40 * moves * moves;
        let a = round + 1.7 * wound;
        let way = vec2<f32>(cos(a), sin(a));
        let lines = noise(vec3<f32>(way * 1.55, wound * 0.34 + slid * 0.24));
        let threads = noise(vec3<f32>(way * 3.7, wound * 0.55 + slid * 0.42 + 0.4));
        let streaks = pow(1.0 - abs(2.0 * lines - 1.0), 7.0) + 0.7 * pow(1.0 - abs(2.0 * threads - 1.0), 6.0);
        let from_edge = smoothstep(farthest * (1.15 - 1.3 * pulls), farthest * (1.45 - 1.3 * pulls), r);
        let nearer = 0.28 + 0.9 * exp(-r * 1.6);
        let runs = pulls * (1.0 - smoothstep(0.0, 1.0, nova.states[1].y));
        color += mix(cold, vec3<f32>(0.85, 0.9, 1.2), smoothstep(0.7, 1.5, streaks * nearer)) * streaks * from_edge * nearer * runs * 0.95;
        // The ground's own color goes with them.
        hides = pulls * from_edge * (0.88 + 0.08 * gauss(r / 0.9)) * (1.0 - gone);
        // Rings, one after another, from its edge in.
        for (var i = 0; i < 3; i++) {
            let starts = 0.35 + 0.42 * f32(i);
            let k = clamp((moves - starts) / (1.05 - 0.13 * f32(i)), 0.0, 1.0);
            let ran = farthest * 1.05 * (1.0 - k * k);
            color += cold * gauss((r - ran) / (0.030 + 0.05 * (1.0 - k))) * smoothstep(0.0, 0.15, k) * (1.0 - smoothstep(0.85, 1.0, k)) * 0.55 * (0.5 + worn);
        }
        // And the last of all, as it falls in.
        if laid > 0.0 {
            let k = clamp(laid / 0.95, 0.0, 1.0);
            let ran = farthest * 1.1 * (1.0 - k * k);
            let ring = gauss((r - ran) / (0.035 + 0.07 * (1.0 - k))) ;
            color += mix(cold, vec3<f32>(0.9, 0.95, 1.2), 0.45) * ring * smoothstep(0.0, 0.2, k) * (1.0 - smoothstep(0.88, 1.0, k));
        }
        // What it swallowed burns in the piece, and runs out from under that in threads, as a fungus grows.
        let grows = smoothstep(-0.05, 1.05, t - nova.when.y);
        if grows > 0.0 {
            let reaches = (farthest * 0.95 - reach * 0.6) * grows + reach * 0.6;
            let grown = tendrils(r, round, reaches) * (1.0 - closed);
            color += mix(hot * 1.5, mix(cold, vec3<f32>(0.8, 0.85, 1.2), 0.3) * 1.5, smoothstep(reach, farthest * 0.85, r)) * grown;
        }
        color += hot * 0.16 * nova.goes.y * gauss(r / (reach * 1.9)) * (0.5 + fine);
        // The shade of it.
        color *= 1.0 - 0.75 * there * gauss(r / (nova.orbs[1].w / tall * 0.9 + 0.02));
    } else {
        // --- A sky --------------------------------------------------------------------
        let sky = nova.now.w;
        let from_middle = smoothstep(0.0, 0.35, sky * (farthest * 1.35 + 0.35) - r - 0.4 * (worn - 0.5));
        hides = 0.93 * from_middle;
        let wheels = 0.05 * t;
        let turned = vec2<f32>(p.x * cos(wheels) - p.y * sin(wheels), p.x * sin(wheels) + p.y * cos(wheels));
        let shine = stars(turned * 9.0, 0.55) + 0.7 * stars(turned * 19.0 + 3.7, 0.60);
        let clouds = smoothstep(0.40, 0.80, over_ground(turned * 0.55, 0.4) * 0.65 + over_ground(turned * 1.5, 0.9) * 0.35);
        color += vec3<f32>(0.80, 0.86, 1.05) * shine * 0.60 + mix(cold, hot, worn) * clouds * 0.040;
        // The light each of the two has under it, and what it draws after it.
        for (var i = 0; i < 2; i++) {
            let orb = nova.orbs[i];
            let light = select(hot, cold, i == 1);
            let there = nova.states[i].x;
            let off = p - orb.xz / tall;
            let high = orb.y / tall;
            color += light * there * 0.42 / (1.0 + dot(off, off) * 9.0 / (0.25 + high * high)) * (0.35 + 0.9 * fine);
            let behind = fract((atan2(orb.z, orb.x) - round) / TAU);
            let out = length(orb.xz) / tall;
            let trail = gauss((r - out * (1.0 + 0.18 * behind)) / (0.06 + 0.10 * behind)) * exp(-behind * 3.2);
            color += light * trail * there * smoothstep(0.02, 0.2, out) * 0.60 * (0.4 + 1.1 * threads_of(p, t));
        }
        // What they are as one: a light that whirls under it.
        let one = nova.states[2].x * (1.0 - nova.states[2].y);
        let phase = round - nova.when.w + 1.9 * log(r + 0.12);
        let arm = cos(phase);
        let hue = mix(cold, hot, smoothstep(-0.5, 0.5, arm));
        color += hue * one * gauss(r / (nova.orbs[2].w / tall * 1.8)) * 0.40 * (0.4 + pow(abs(arm), 3.0) + 0.5 * fine);
        // Space itself shakes as they meet.
        for (var i = 0; i < 4; i++) {
            let since = moves - MEETS - 0.17 * f32(i);
            if since > 0.0 {
                let ran = 0.10 + farthest * 1.15 * (1.0 - exp(-1.25 * since));
                color += mix(cold, hot, 0.25 + 0.5 * f32(i % 2)) * gauss((r - ran) / (0.018 + 0.03 * since)) * exp(-1.5 * since) * smoothstep(0.0, 0.15, since) * 0.75;
            }
        }
        if laid > 0.0 {
            // The galaxy: out from the middle as it opens, and wound in again as all of it goes.
            let spread = (nova.size.w / tall * 1.15) * (1.0 - exp(-1.7 * laid)) * (1.0 - closed);
            let dust = over_ground(p * 1.3 + 0.35 * vec2<f32>(cos(nova.when.w), sin(nova.when.w)), 0.5);
            let arms = pow(0.5 + 0.5 * cos(2.0 * phase + 5.0 * closed + 1.6 * (dust - 0.5)), 2.2);
            let within = 1.0 - smoothstep(spread * 0.55, spread + 0.05, r);
            let bulge = gauss(r / 0.42);
            let lanes = 1.0 - 0.7 * smoothstep(0.5, 0.72, dust) * smoothstep(0.1, 0.5, r);
            let bright = 0.17 + 0.36 * nova.goes.x + 0.30 * nova.goes.w;
            color += (hue * arms * lanes * (0.35 + 0.65 * exp(-r * 0.8)) + mix(hot, vec3<f32>(1.0), 0.4) * bulge * 0.35) * within * bright * left;
            color += vec3<f32>(1.0, 0.95, 0.9) * stars(turned * 27.0 + 1.3, 0.45) * arms * within * bright * 1.6;
            // Two waves, one of each, as it opens.
            for (var i = 0; i < 2; i++) {
                let since = max(laid - 0.28 * f32(i), 0.0);
                let ran = reach * 0.4 + farthest * 1.2 * (1.0 - exp(-1.35 * since));
                let ring = gauss((r - ran) / (0.04 + 0.08 * since)) * exp(-1.1 * since) * smoothstep(0.0, 0.15, since);
                color += mix(select(hot, cold, i == 1), vec3<f32>(1.0), 0.25) * ring * 0.9 * (0.6 + 0.8 * fine);
            }
            // And one through all of it as it wakes.
            let woke = t - nova.when.y;
            if woke > 0.0 {
                let ran = farthest * 1.2 * (1.0 - exp(-1.6 * woke));
                color += mix(hue, vec3<f32>(1.0, 0.95, 1.0), 0.25) * gauss((r - ran) / (0.035 + 0.05 * woke)) * exp(-1.2 * woke) * smoothstep(0.0, 0.15, woke) * (0.4 + 1.1 * fine);
            }
        }
        // What stands there has a shade.
        color *= 1.0 - 0.55 * gauss(r / (reach * 0.8)) * smoothstep(0.2, 0.8, nova.states[2].y);
    }
    // Where a ball stands in the ground a line of its light runs round it.
    for (var i = 0; i < 3; i++) {
        let orb = nova.orbs[i] / tall;
        let into = orb.w * orb.w - orb.y * orb.y;
        if into > 0.0 && nova.states[i].x > 0.0 {
            let ring = sqrt(into);
            let off = distance(p, orb.xz) - ring;
            var light = select(hot, mix(cold, vec3<f32>(0.8, 0.85, 1.2), 0.5), i == 1);
            if i == 2 {
                light = mix(cold, hot, smoothstep(-0.4, 0.4, cos(round - nova.when.w)));
            }
            color += light * (1.1 * gauss(off / 0.018) + 0.55 * exp(-max(off, 0.0) * 9.0)) * nova.states[i].x * (1.0 - nova.states[i].y);
        }
    }
    let there = kept * left;
    return vec4<f32>(color * there, clamp(hides, 0.0, 1.0) * there);
}

// What is torn off as it is drawn along.
fn threads_of(p: vec2<f32>, t: f32) -> f32 {
    return pow(1.0 - abs(2.0 * over_ground(p * 1.9, 0.09 * t) - 1.0), 3.0);
}
