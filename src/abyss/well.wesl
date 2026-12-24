// The abyss something awakens out of (`abyss.rs`): a sheet over the board, in which the board breaks
// and falls away from where it is to stand, and what is under it is seen. Each pixel's line of sight
// is followed on down until it meets the side of a well, which is steep about the middle and flattens
// out into a plain of stars; what lies on it wheels round and down into the black at its heart, and
// burns the more the deeper it is. Far down in it eyes open, and come nearer.

import bevy_pbr::render::{
    forward_io::VertexOutput,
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

const TAU: f32 = 6.28318530718;
const VOID: vec3<f32> = vec3<f32>(0.0011, 0.0009, 0.0024);
const STEPS: i32 = 34;
// How thick the board is where an area alone falls away, in metres.
const THICK: f32 = 0.0045;

fn noise(p: vec3<f32>) -> f32 {
    return textureSampleLevel(noise_texture, noise_sampler, p, 0.0).r;
}

// Two numbers of its own for each cell of a grid (0 to 1).
fn chances(cell: vec2<f32>) -> vec2<f32> {
    let n = vec2<f32>(dot(cell, vec2<f32>(127.1, 311.7)), dot(cell, vec2<f32>(269.5, 183.3)));
    return fract(sin(n) * 43758.547);
}

// The stars there, on a flat sky: one to a cell or none, each its own size, slowly breathing.
fn stars(p: vec2<f32>, few: f32) -> f32 {
    let cell = floor(p);
    let own = chances(cell);
    if own.x < few {
        return 0.0;
    }
    let other = chances(cell + 57.0);
    let d = fract(p) - (0.25 + 0.5 * other);
    let bright = (own.x - few) / (1.0 - few);
    let size = 0.050 + 0.085 * bright * bright;
    let breathes = 0.80 + 0.20 * sin(abyss.foot.w * (0.8 + own.y) + 40.0 * own.y);
    return exp(-dot(d, d) / (size * size)) * (0.25 + bright) * breathes;
}

// The two waves that run out as it wakes: how high each stands at so far from it, and how far out
// one that began `since` seconds ago has run, in how tall what awakens is.
const FAST: f32 = 2.6;

fn wave(r: f32, since: f32) -> f32 {
    if since <= 0.0 {
        return 0.0;
    }
    let d = (r - FAST * since) / 0.085;
    return exp(-d * d) * exp(-0.9 * since) * smoothstep(0.0, 0.10, since);
}

fn waves(r: f32) -> f32 {
    let since = abyss.foot.w - abyss.size.w;
    return wave(r, since) + 0.8 * wave(r, since - abyss.deep.z);
}

// How far across the well is about its heart, and how deep, in heights of what awakens.
fn wide() -> f32 {
    return max(abyss.size.x / abyss.size.y * 1.30, 0.40);
}

const DEEP: f32 = 1.15;

// How deep it is now: what awakens drives its heart up before it, until it comes out of it.
fn deep() -> f32 {
    return DEEP * mix(1.0, 0.13, abyss.deep.y);
}

// How deep the well's side lies under the board, so far from its middle.
fn side(r: f32, across: f32, open: f32) -> f32 {
    let k = across * across / (r * r + across * across);
    return -deep() * open * k + 0.10 * waves(r) * open;
}

// The light of the eyes far down in it, along a line of sight as far as `ends`: they rise to where
// what awakens has its own.
fn watchers(eye: vec3<f32>, along: vec3<f32>, ends: f32) -> vec3<f32> {
    let bright = abyss.deep.x;
    let near = abyss.deep.y;
    var light = vec3<f32>(0.0);
    if bright <= 0.0 {
        return light;
    }
    let tall = abyss.size.y;
    let small = mix(0.42, 1.0, near);
    for (var i = 0; i < i32(abyss.deep.w); i++) {
        let own = abyss.eyes[i].xyz / tall;
        let top = abyss.eyes[0].y / tall;
        let at = vec3<f32>(own.x * small, (own.y - top) * small - mix(DEEP * 0.80, 0.06, near), own.z * small);
        let s = clamp(dot(at - eye, along), 0.0, ends);
        let off = length(eye + along * s - at);
        // They open, one after another; and blink once.
        let opens = smoothstep(0.25 * f32(i), 0.25 * f32(i) + 0.4, bright * 1.2);
        let size = 0.036 * small;
        let ball = 1.0 - smoothstep(size * 0.7, size, off);
        light += (abyss.gaze.rgb * (1.6 * ball + 0.30 * exp(-off / (size * 1.8))) + vec3<f32>(0.6, 0.9, 0.6) * ball * (1.0 - smoothstep(0.0, size * 0.5, off))) * opens;
    }
    return light * bright;
}

// How far inside the board's border a place is (x, z from the foot): less than nought past it.
fn inside_border(p: vec2<f32>) -> f32 {
    let to_edge = abyss.floor.zw - abs(p - abyss.floor.xy);
    return min(to_edge.x, to_edge.y);
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let tall = abyss.size.y;
    // Everything here is in heights of what awakens, from its foot.
    let p = (in.world_position.xyz - abyss.foot.xyz) / tall;
    let eye = (view.world_position - abyss.foot.xyz) / tall;
    let t = abyss.foot.w;
    let open = abyss.comes.x;
    let closes = abyss.comes.y;
    let left = abyss.comes.w;
    let r = length(p.xz);
    let way = p.xz / max(r, 1e-4);
    let across = wide();

    // How far out the board has fallen away: from the middle, in shards.
    let bounded = abyss.keeps.x > 0.0;
    var far = length(abyss.spread.zw) * 2.1 / tall;
    if bounded {
        // To the area's farthest corner, however ragged.
        far = (abyss.keeps.y / tall + 1.1) / 1.25;
    }
    let shard = noise(vec3<f32>(p.xz * 0.21, 0.4));
    let fine = noise(vec3<f32>(p.xz * 0.95, 0.7));
    let crumbs = floor(noise(vec3<f32>(p.xz * 0.55, 0.15)) * 7.0) / 7.0;
    let out_to = far * open * open * 1.25 * (1.0 - pow(closes, 0.55));
    let ragged = (shard - 0.5) * 1.3 + (crumbs - 0.5) * 0.7 + (fine - 0.5) * 0.12;
    let inside = out_to - r - ragged * min(1.0, out_to * 0.9);
    // Not past the board's raised edge, where it would be seen lying beyond it.
    if inside_border(p.xz * tall) < 0.0 {
        discard;
    }
    // Nor past the outline of the area it is kept inside.
    let within = inside_area(in.world_position.xz);
    let kept = select(1.0, smoothstep(0.0, max(fwidth(within), 0.0004), within), bounded);
    if kept <= 0.0 {
        discard;
    }
    let gone = smoothstep(0.0, 0.03, inside) * smoothstep(0.0, 0.02, open) * (1.0 - smoothstep(0.94, 1.0, closes));

    // Before it goes, the board is cracked, and what is under it shines through.
    let n = abs(noise(vec3<f32>(p.xz * 0.80, 0.25)) - 0.5) * 2.0;
    let m = abs(noise(vec3<f32>(p.xz * 1.9, 0.65)) - 0.5) * 2.0;
    let cracks = pow(max(1.0 - n, 0.0), 26.0) + 0.6 * pow(max(1.0 - m, 0.0), 22.0);
    let about = exp(-max(-inside, 0.0) * 2.6) * step(inside, 0.03) * smoothstep(0.0, 0.05, open) * (1.0 - smoothstep(0.85, 1.0, closes));
    // Its edge burns as it runs out, and as it is drawn in again.
    let moves = max(1.0 - smoothstep(0.85, 1.0, open), step(0.001, closes));
    let edge = exp(-pow(inside / 0.030, 2.0)) * moves * smoothstep(0.0, 0.06, open) * (1.0 - smoothstep(0.90, 1.0, closes));
    let burning = abyss.hot.rgb * (cracks * 0.75 * about + 1.4 * edge);
    let shaded = 0.55 * about;
    if gone <= 0.002 && shaded + length(burning) <= 0.004 {
        discard;
    }

    // Down along the line of sight, until it meets the well's side.
    let along = normalize(p - eye);
    let deep_now = smoothstep(0.10, 0.85, open) * (1.0 - smoothstep(0.35, 0.95, closes));
    var at = vec3<f32>(p.x, 0.0, p.z);
    var gone_down = 0.0;
    for (var i = 0; i < STEPS; i++) {
        let over = at.y - side(length(at.xz), across, deep_now);
        if over < 0.002 {
            break;
        }
        let ahead = max(over * 0.50, 0.004);
        at += along * ahead;
        gone_down += ahead;
    }
    let low = max(length(at.xz), 1e-4);
    let round = atan2(at.z, at.x);
    let k = low / across;
    let wound = log(max(k, 0.02));

    // What falls in: arms of it, wound the tighter the nearer, that wheel; and gas between them.
    let turn = abyss.goes.y;
    let bent = round + 2.3 * wound + turn;
    let flat = vec2<f32>(cos(bent), sin(bent));
    let gas = noise(vec3<f32>(flat * 0.55, wound * 0.34 + 0.05 * turn));
    let wisps = noise(vec3<f32>(flat * 1.75, wound * 1.35 + 0.16 * turn + 0.3));
    let threads = noise(vec3<f32>(flat * 0.70, wound * 5.2 + 0.30 * turn + 0.6));
    let arms = 0.5 + 0.5 * cos(2.0 * bent + 2.2 * wound + 3.0 * (gas - 0.5));
    let thick = smoothstep(0.30, 0.78, 0.42 * arms + 0.34 * gas + 0.20 * wisps + 0.14 * threads);
    let heat = abyss.goes.x;
    let hotter = exp(-1.55 * max(k - mix(0.30, 0.66, abyss.deep.y), 0.0));
    let colder = exp(-0.55 * max(k - 0.8, 0.0));
    let white = mix(abyss.hot.rgb, vec3<f32>(1.0, 0.93, 0.80), 0.55 * smoothstep(0.55, 0.95, hotter));
    let ember = abyss.hot.rgb * vec3<f32>(0.95, 0.34, 0.16);
    var glow = mix(abyss.cold.rgb * 0.34, mix(ember, white, smoothstep(0.35, 0.85, hotter)), smoothstep(0.10, 0.62, hotter));
    var color = VOID + glow * thick * (1.35 * hotter + 0.17 * colder) * heat * (0.55 + 0.9 * threads);
    // The farther plain is only stars, and what light lies on them.
    let beneath = at.xz + along.xz / max(-along.y, 0.12) * 0.55;
    let s = sin(turn * 0.16);
    let c = cos(turn * 0.16);
    let wheeled = vec2<f32>(beneath.x * c - beneath.y * s, beneath.x * s + beneath.y * c);
    let shine = stars(wheeled * 5.0, 0.55) + 0.8 * stars(wheeled * 11.0 + 3.7, 0.62);
    let nearer = 1.0 - smoothstep(0.25, 0.8, hotter * heat);
    color += mix(vec3<f32>(0.85, 0.88, 1.0), abyss.hot.rgb, 0.35) * shine * 0.75 * nearer * smoothstep(0.0, 0.35, open);
    let clouds = smoothstep(0.42, 0.75, noise(vec3<f32>(wheeled * 0.10, 0.4)) * 0.65 + noise(vec3<f32>(wheeled * 0.33, 0.9)) * 0.35);
    color += abyss.cold.rgb * clouds * 0.030;
    // The waves, as light on what they lift.
    color += mix(abyss.hot.rgb, vec3<f32>(1.0), 0.15) * waves(low) * (0.10 + 0.75 * thick * threads + 0.5 * pow(threads, 3.0));
    // Its heart is black, with one thin ring of light about it.
    let heart = across * mix(0.30, 0.66, abyss.deep.y);
    let black = smoothstep(heart * 1.02, heart * 0.90, low) * smoothstep(0.35, 0.9, deep_now);
    color *= 1.0 - black;
    color += white * exp(-pow((low - heart * 1.06) / (heart * 0.07), 2.0)) * 0.9 * heat * deep_now;
    color += watchers(eye, along, length(at - eye));

    if bounded {
        // The area's outline is the board broken off: its side is seen under the far edge of it, lit
        // from below, and a thin light runs along the top.
        let down = THICK / tall;
        for (var i = 1; i <= 8; i++) {
            let deeper = down * f32(i) / 8.0;
            let there = p + along * (deeper / max(-along.y, 0.05));
            if inside_area(there.xz * tall + abyss.foot.xz) < 0.0004 {
                let f = f32(i) / 8.0;
                let rough = noise(vec3<f32>(there.xz * 2.6, there.y * 9.0));
                let stone = vec3<f32>(0.012, 0.010, 0.017) * (0.5 + rough);
                color = stone + mix(abyss.cold.rgb, abyss.hot.rgb, 0.7) * f * f * (0.05 + 0.22 * rough * heat);
                break;
            }
        }
        color += abyss.hot.rgb * exp(-within / 0.0007) * (0.10 + 0.55 * heat);
    }

    // Where it breaks through, what falls in is thrown up about it.
    let boils = abyss.goes.z;
    let reach = abyss.size.x / tall;
    let ring = exp(-pow((r - reach * (0.85 + 0.35 * (wisps - 0.5))) / (reach * 0.34), 2.0));
    color += mix(ember, white, wisps) * ring * boils * (0.25 + 1.5 * smoothstep(0.4, 0.75, threads));

    let hides = max(gone, shaded * (1.0 - gone)) * left;
    let lit = color * gone + burning * (1.0 - 0.5 * gone);
    return vec4<f32>(lit * left, hides) * kept;
}
