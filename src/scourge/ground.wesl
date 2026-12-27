// The ground of an area that is scourged (`scourge.rs`): dust drawn in under the tear; behind the beam, a trench of
// what has melted, and the land burnt black out from there, cracked, what is under it alight in the cracks; and, as the
// beam is cut off, a wave from where it ended, behind which all of it is itself again. All of it ends at the
// area's outline.

import bevy_pbr::render::forward_io::VertexOutput;

struct Scourge {
    // Where the scene's foot is in the world, and the clock in seconds.
    foot: vec4<f32>,
    // Half how tall the tear is, half how thick the beam, how deep the area is, and how far off its farthest corner.
    size: vec4<f32>,
    // The clock of what moves, which stops where the scene is cut short; what is left of all of it; how far the
    // tear is open, and how far the air about it has cracked.
    now: vec4<f32>,
    // What burns in the tear, the beam, how far down that has come, and what more of it there is at its last.
    goes: vec4<f32>,
    // How bright the wave is, how far out it is, when the beam is cut off, and how long after it has gone by the
    // ground bursts into flame.
    wave: vec4<f32>,
    // Where the tear is from the foot; and where the beam meets the ground (x, z).
    tear: vec4<f32>,
    lands: vec4<f32>,
    // Its light, linear, and what is hottest of it.
    hue: vec4<f32>,
    pale: vec4<f32>,
    // The way the beam goes: places (x, z from the foot), and when it is there.
    path: array<vec4<f32>, 32>,
    // Where the first corner (x, z) of the area's distances is from the foot, and how far they reach.
    lies: vec4<f32>,
    // How deep in the area any place is, how far its farthest corner is from the foot, and how high over
    // that the air is clear of what stands beside it.
    keeps: vec4<f32>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> scourge: Scourge;
@group(constants::MATERIAL_BIND_GROUP) @binding(1) var noise_texture: texture_3d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(2) var noise_sampler: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(3) var inside_texture: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(4) var inside_sampler: sampler;

const STEPS: i32 = 32;

fn noise(p: vec3<f32>) -> f32 {
    return textureSampleLevel(noise_texture, noise_sampler, p, 0.0).r;
}

// How far inside the area a place is (x, z from the foot), in metres: nothing outside it.
fn inside_area(p: vec2<f32>) -> f32 {
    let at = (p - scourge.lies.xy) / scourge.lies.zw;
    return textureSampleLevel(inside_texture, inside_sampler, at, 0.0).r * scourge.keeps.x;
}

// Noise over the ground, cut through its cube askew, so that nothing of the cube's own grid shows in it.
fn over_ground(q: vec2<f32>, own: f32) -> f32 {
    return noise(vec3<f32>(dot(q, vec2<f32>(0.78, 0.37)), dot(q, vec2<f32>(-0.45, 0.71)), dot(q, vec2<f32>(0.43, -0.60)) + own));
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

// How far a place is from the nearest of the cracks between plates about 1 across, and a number of its plate's own.
fn cracks(p: vec2<f32>) -> vec2<f32> {
    let cell = floor(p);
    var nearest = 9.0;
    var mine = vec2<f32>(0.0);
    var own = 0.0;
    for (var i = 0; i < 9; i++) {
        let there = cell + vec2<f32>(f32(i % 3) - 1.0, f32(i / 3) - 1.0);
        let point = there + 0.12 + 0.76 * chances(there);
        let d = distance(p, point);
        if d < nearest {
            nearest = d;
            mine = point;
            own = chances(there + 71.0).x;
        }
    }
    var edge = 9.0;
    for (var i = 0; i < 25; i++) {
        let there = cell + vec2<f32>(f32(i % 5) - 2.0, f32(i / 5) - 2.0);
        let point = there + 0.12 + 0.76 * chances(there);
        let apart = point - mine;
        if dot(apart, apart) > 1e-5 {
            edge = min(edge, dot(0.5 * (mine + point) - p, normalize(apart)));
        }
    }
    return vec2<f32>(edge, own);
}

// The light of something so hot (0 black, 1 white).
fn glows(heat: f32) -> vec3<f32> {
    let hue = scourge.hue.rgb;
    var c = hue * 0.40 * smoothstep(0.0, 0.30, heat);
    c = mix(c, hue * 1.35, smoothstep(0.22, 0.55, heat));
    c = mix(c, scourge.pale.rgb * 1.9, smoothstep(0.50, 0.82, heat));
    return mix(c, vec3<f32>(2.9, 2.7, 3.1), smoothstep(0.80, 1.05, heat));
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let p = in.world_position.xz - scourge.foot.xz;
    let within = inside_area(p);
    if within <= 0.0 {
        discard;
    }
    let deep = scourge.size.z;
    let thick = scourge.size.y;
    let t = scourge.now.x;
    let left = scourge.now.y;
    let hue = scourge.hue.rgb;
    let pale = scourge.pale.rgb;
    // Lengths against how deep the area is, so that it is as fine in a large one as in a small one.
    let q = p / deep;
    let pixel = max(length(fwidth(q)), 1e-5);
    let kept = smoothstep(0.0, 0.0022, within);

    // How far it is from the beam's way, when that was nearest, and when what it burns has spread to here.
    let bends = (vec2<f32>(over_ground(q * 0.55, 0.1), over_ground(q * 0.55, 0.6)) - 0.5) * 0.16;
    let bent = p + bends * deep;
    let spreads = deep * 1.15;
    var near = 1e3;
    var came = 1e3;
    var hot = 0.0;
    for (var i = 0; i < STEPS - 1; i++) {
        let a = scourge.path[i];
        let b = scourge.path[i + 1];
        let along = b.xy - a.xy;
        let k = clamp(dot(p - a.xy, along) / max(dot(along, along), 1e-9), 0.0, 1.0);
        let when = mix(a.z, b.z, k);
        let off = distance(p, a.xy + along * k);
        came = min(came, when + distance(bent, a.xy + along * k) / spreads);
        let since = t - when;
        if since > 0.0 {
            near = min(near, off);
            // What has melted, cooling: of all that has gone by here, the hottest.
            let cools = exp(-since * 0.95);
            hot = max(hot, cools * gauss(off / (thick * (0.80 + 0.50 * cools))));
        }
    }

    // Behind the wave all of it is healed.
    let from_end = distance(p, scourge.path[STEPS - 1].xy);
    let ragged = (over_ground(q * 0.9, 0.3) - 0.5) * 0.14 * deep;
    let past = (scourge.wave.y - from_end - ragged * smoothstep(0.0, 0.3 * deep, from_end)) / deep;
    let healed = smoothstep(-0.02, 0.16, past) * step(1e-4, scourge.wave.y);

    var light = vec3<f32>(0.0);
    var dark = 0.0;

    // The light goes out of the ground as the tear opens over it, and what is loose there creeps in under it.
    let drawn = scourge.now.w * left;
    let under = scourge.tear.xz * 0.6;
    let off_middle = p - under;
    let r = length(off_middle) / deep;
    let round = atan2(off_middle.y, off_middle.x);
    dark = 0.60 * drawn * (1.0 - healed);
    let streams = noise(vec3<f32>(vec2<f32>(cos(round), sin(round)) * 1.6, r * 0.45 + t * 0.55));
    let creeps = pow(1.0 - abs(2.0 * streams - 1.0), 9.0) * smoothstep(1.7, 0.2, r) * smoothstep(0.02, 0.25, r);
    let before = 1.0 - smoothstep(scourge.path[0].z - 0.1, scourge.path[0].z + 0.35, t);
    light += hue * creeps * 0.30 * drawn * before;

    // Burnt.
    let since = t - came;
    let burnt = smoothstep(0.0, 0.10, since) * (1.0 - healed);
    if burnt > 0.001 {
        let warp = q + (vec2<f32>(over_ground(q * 1.6, 0.2), over_ground(q * 1.6, 0.7)) - 0.5) * 0.26;
        let large = cracks(warp * 5.2);
        let fine = cracks(warp * 13.5 + 7.0);
        let cools = exp(-since * 0.62);
        let ember = over_ground(q * 1.3 + vec2<f32>(0.0, t * 0.03), 0.45);
        dark = max(dark, burnt * mix(0.94, 0.985, large.y));
        // The plates of it, each a little otherwise, ash gathering on them.
        let ash = 0.004 + 0.012 * smoothstep(0.45, 0.80, over_ground(q * 4.3, 0.9)) + 0.005 * large.y;
        light += vec3<f32>(ash) * mix(vec3<f32>(1.0), hue, 0.35) * burnt;
        let wide = max(0.034 * (0.25 + 0.75 * cools) * (0.35 + 1.1 * ember), pixel * 5.2 * 0.7);
        let line = (1.0 - smoothstep(wide * 0.25, wide, large.x)) + 0.22 * exp(-large.x / 0.055);
        let thin = max(0.036 * cools, pixel * 13.5 * 0.6);
        let hair = (1.0 - smoothstep(thin * 0.3, thin, fine.x)) * smoothstep(0.42, 0.70, ember) * cools;
        // Alight in places, and dead in others.
        let alive = 0.06 + 0.94 * smoothstep(0.38, 0.62, ember);
        light += glows(0.10 + cools * alive * 0.62) * (line * (0.08 + 0.92 * alive) + hair * 0.45) * burnt;
        // The edge of what burns, as it eats its way out.
        light += glows(0.50) * gauss((since - 0.04) / 0.032) * 0.80 * (1.0 - healed);
        // A glow over all of it while it is new.
        light += hue * 0.10 * exp(-since * 3.0) * burnt;
    }

    // Molten, skins of it going dark as they drift.
    if hot > 0.002 {
        let skin = over_ground(q * 3.4 + vec2<f32>(0.10 * t, -0.07 * t), 0.15) - 0.5;
        let heat = clamp(hot * 1.22 + skin * 0.55 * (1.0 - hot) * smoothstep(0.02, 0.2, hot), 0.0, 1.1);
        light += glows(heat) * smoothstep(0.02, 0.22, hot) * (1.0 - healed);
        dark = max(dark, smoothstep(0.03, 0.25, hot) * (1.0 - healed));
    }
    // What the beam lights where it meets the ground.
    let away = distance(p, scourge.lands.xy);
    let beam = scourge.goes.y * smoothstep(0.85, 1.0, scourge.goes.z);
    let pours = scourge.goes.w;
    light += vec3<f32>(2.6, 2.4, 2.9) * gauss(away / (thick * (1.15 + 1.5 * pours))) * beam;
    light += (hue * 0.75 + pale * 0.25) * exp(-away / (thick * (3.6 + 4.5 * pours))) * beam * 0.95;

    // The outline holds it in.
    let rim = exp(-within / (deep * 0.030)) + 0.35 * exp(-within / (deep * 0.11));
    light += hue * rim * (0.20 * drawn + 0.55 * beam + 0.5 * pours) * (1.0 - healed) * left;

    // The wave, and what it leaves: light in the cracks a moment longer, white, and gone.
    if scourge.wave.y > 0.0 {
        let bright = scourge.wave.x;
        let front = gauss(past / 0.034) * 1.9 + gauss((past - 0.07) / 0.11) * 0.45;
        light += (mix(pale, vec3<f32>(1.0), 0.25) * front + hue * gauss((past - 0.14) / 0.20) * 0.55) * bright;
        let clean = exp(-max(past, 0.0) * 1.5) * smoothstep(0.0, 0.08, past);
        let veins = cracks((q + (vec2<f32>(over_ground(q * 1.6, 0.2), over_ground(q * 1.6, 0.7)) - 0.5) * 0.26) * 5.2);
        let vein = exp(-veins.x / 0.022);
        let ends = 1.0 - smoothstep(scourge.wave.z + 0.7, scourge.wave.z + 2.1, t);
        light += (pale * 0.40 * vein + hue * 0.12) * clean * ends * left;
    }

    return vec4<f32>(light * kept * left, clamp(dark * kept, 0.0, 1.0) * left);
}
