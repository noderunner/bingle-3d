// The house a masque is played to (`masque.rs`): it hides the room. A far wall of boxes, tier over
// tier, somebody pale and masked in every one, who look up as the sign burns; and shells of dusty
// dark within it, each seen from inside alone, so that nothing of them is before what awakens. The
// second texture coordinates are which wall this is (0 the far one, to 1) and how far up it; the
// first, how far round.

import bevy_pbr::render::{
    forward_io::VertexOutput,
    mesh_view_bindings::view,
};

struct Masque {
    // Where the foot of what awakens is in the world, and the clock in seconds.
    foot: vec4<f32>,
    // How far it reaches and how tall it is, how high the house stands, and when the sign burns.
    size: vec4<f32>,
    // The house's middle (x, z) from that foot, and half how far it reaches (x, z).
    spread: vec4<f32>,
    // The way the stage is turned (x, z), how thick the house stands, and how much of the boards is
    // laid.
    front: vec4<f32>,
    // The opening the curtain hangs in: half how wide, how high, how far behind the foot; and how
    // far up the stage is.
    opening: vec4<f32>,
    // How far the curtain is parted, how far the trap is open, how much smoke there is, and what is
    // left of all of it.
    comes: vec4<f32>,
    // How bright the footlights are, the beams, the sign and the eyes.
    light: vec4<f32>,
    // The curtain's cloth, linear, and how far the house has looked up.
    cloth: vec4<f32>,
    // The sign's light, linear, and how far it reaches.
    sign: vec4<f32>,
    // Where the eyes of what awakens are from its foot (0 for the fourth: none).
    eyes: array<vec4<f32>, 2>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> masque: Masque;
@group(constants::MATERIAL_BIND_GROUP) @binding(1) var noise_texture: texture_3d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(2) var noise_sampler: sampler;

const DARK: vec3<f32> = vec3<f32>(0.0030, 0.0020, 0.0016);
const PLUSH: vec3<f32> = vec3<f32>(0.0140, 0.0022, 0.0026);
const GILT: vec3<f32> = vec3<f32>(0.170, 0.095, 0.022);
const MASK: vec3<f32> = vec3<f32>(0.34, 0.31, 0.24);
// How many boxes there are round the house, and how high the first tier and each one is, in shares
// of the wall's height.
const BOXES: f32 = 84.0;
const FIRST: f32 = 0.085;
const TIER: f32 = 0.205;

// How far in from the walls the raised edge of the board reaches, in metres.
const RIM: f32 = 0.265;

fn noise(p: vec3<f32>) -> f32 {
    return textureSampleLevel(noise_texture, noise_sampler, p, 0.0).r;
}

// A number of its own for each whole number (0 to 1).
fn chance(n: f32) -> f32 {
    return fract(sin(n * 78.233 + 11.7) * 43758.547);
}

// How far inside a rounded arch's outline a point is, its middle at nought, `half` wide each way
// and `high` to where it springs.
fn arch(p: vec2<f32>, half: f32, high: f32) -> f32 {
    let q = vec2<f32>(abs(p.x), max(p.y - high, 0.0));
    return half - length(q);
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let p = in.world_position.xyz - masque.foot.xyz;
    let thick = masque.front.z;
    if thick <= 0.0 {
        discard;
    }
    let t = masque.foot.w;
    let shell = in.uv_b.x;
    let up = in.uv_b.y;
    let far_wall = step(shell, 0.01);

    let drift = vec3<f32>(p.x + 0.006 * t, p.y - 0.004 * t, p.z + 3.0 * shell);
    let great = noise(drift * vec3<f32>(2.0, 3.0, 2.0));
    let fine = noise(drift * vec3<f32>(7.0, 9.0, 7.0) + vec3<f32>(0.3, 0.0, 0.1));
    let dust = smoothstep(0.34, 0.76, great * 0.62 + fine * 0.38);

    // The dark comes down from above, as a house's lights are let down, the far wall first.
    let comes = clamp(thick * 1.6 - 0.6 * shell, 0.0, 1.0);
    let stands = mix(-0.6, 1.9, comes) - (1.0 - up) * 0.7 + (great - 0.5) * 0.7;
    let wall = smoothstep(0.0, 0.40, stands);
    // The dark of the pit stands before the edge of the board, which is higher.
    // It is hidden by what is between it and whoever looks: here, where the line of sight goes on
    // down to it.
    let along = normalize(in.world_position.xyz - view.world_position);
    let lands = p + along * (p.y / max(-along.y, 1e-3));
    let inside = masque.spread.zw - abs(lands.xz - masque.spread.xy);
    let here = masque.spread.zw - abs(p.xz - masque.spread.xy);
    let bank = (1.0 - smoothstep(RIM, RIM + 0.03, min(inside.x, inside.y) + (fine - 0.5) * 0.03)) * (1.0 - smoothstep(0.32, 0.42, min(here.x, here.y))) * step(along.y, 0.0);
    let hides = wall * mix(max(mix(0.05, 0.22, dust) * (1.0 - 0.4 * up), 0.97 * bank), 1.0, far_wall);
    if hides <= 0.002 {
        discard;
    }

    // What light there is comes from the stage: from below, warm; then the sign's, on everybody.
    let foot = vec3<f32>(1.0, 0.56, 0.22) * masque.light.x;
    let sign = masque.sign.rgb * masque.light.z;
    let way = normalize(p.xz + vec2<f32>(1e-5, 0.0));
    // Those beside and behind the stage are lit less than those it faces.
    let faced = 0.45 + 0.55 * smoothstep(-0.9, 0.6, dot(way, masque.front.xy));

    var color = DARK * mix(0.5, 1.6, dust);
    if far_wall > 0.5 {
        let round = in.uv.x * BOXES;
        let tier = floor((up - FIRST) / TIER);
        let v = fract((up - FIRST) / TIER);
        let id = floor(round) + tier * 131.0;
        // A box: as wide as it is high, about.
        let u = (fract(round) - 0.5) * 1.05;
        color = PLUSH * (0.5 + 0.9 * fine) * (0.35 + 2.4 * foot.r * faced * exp(-up * 1.5));
        if tier >= 0.0 && tier < 4.0 {
            let own = chance(id);
            let q = vec2<f32>(u, v);
            // Its opening over a parapet, gilt round it.
            let inside = arch(q - vec2<f32>(0.0, 0.30), 0.36, 0.30);
            let open = smoothstep(0.0, 0.02, inside) * step(0.30, v);
            let rim = 1.0 - smoothstep(0.010, 0.026, abs(inside)) ;
            let rail = 1.0 - smoothstep(0.012, 0.024, abs(v - 0.285));
            let swags = 1.0 - smoothstep(0.012, 0.028, abs(v - 0.10 - 0.10 * abs(u) * 2.0));
            let worn = 0.25 + 1.3 * smoothstep(0.35, 0.7, fine);
            let gilt = max(max(rim * step(0.285, v), rail), 0.45 * swags * step(v, 0.27)) * worn;
            color += GILT * gilt * (0.06 + 2.0 * foot * faced * exp(-up * 1.2) + 1.3 * sign * faced);
            // The dark in it, and who sits there.
            let gloom = DARK * 0.7 + vec3<f32>(0.004, 0.0016, 0.0008) * foot.r;
            color = mix(color, gloom, open);
            if open > 0.0 && own > 0.10 {
                // Bent forward a little, and each its own height; it sits up as the sign burns.
                let looks = masque.cloth.w;
                let sits = 0.02 * sin(t * (0.5 + own) + 40.0 * own);
                let head = vec2<f32>((own - 0.5) * 0.22 + sits, 0.545 + 0.05 * chance(id + 7.0) + 0.030 * looks);
                let d = q - head;
                let shoulders = length((q - vec2<f32>(head.x, 0.27)) / vec2<f32>(0.21, 0.19));
                let hood = length(d / vec2<f32>(0.088, 0.120));
                let body = 1.0 - smoothstep(0.94, 1.03, min(shoulders, hood));
                color = mix(color, DARK * 0.18, body * open);
                // The mask: a long pale face, turned aside until it looks up.
                let turned = (chance(id + 3.0) - 0.5) * 0.050 * (1.0 - looks);
                let m = (d - vec2<f32>(turned, -0.010)) / vec2<f32>(0.056, 0.084);
                let narrows = 1.0 + 0.45 * max(-m.y, 0.0);
                let face = 1.0 - smoothstep(0.88, 1.0, length(vec2<f32>(m.x * narrows, m.y)));
                let slit = vec2<f32>(abs(m.x) - 0.40, m.y - 0.14 + 0.12 * abs(m.x));
                let eyes = 1.0 - smoothstep(0.6, 1.0, length(slit / vec2<f32>(0.27, 0.13)));
                // Smiling, or the other way.
                let smiles = select(-1.0, 1.0, chance(id + 5.0) > 0.5);
                let mouth = (1.0 - smoothstep(0.05, 0.11, abs(m.y + 0.48 - smiles * 0.9 * m.x * m.x))) * step(abs(m.x), 0.42);
                let shade = 0.55 - 0.35 * m.y;
                let lit = 0.030 + foot * 0.95 * faced * shade + sign * 1.5 * faced;
                color = mix(color, MASK * lit * (1.0 - 0.9 * max(eyes, mouth)), face * open);
                // Its eyes take the sign's light once it looks, each a moment after another.
                let woken = smoothstep(0.10 + 0.6 * own, 0.35 + 0.6 * own, looks) * masque.light.z;
                color += masque.sign.rgb * 1.5 * woken * eyes * face * open;
            }
        }
        // Lost upward, and in dust along its foot.
        color *= 1.0 - 0.75 * smoothstep(0.45, 1.0, up);
    } else {
        color += (foot * 0.0035 * exp(-up * 3.0) + sign * 0.0065) * mix(0.4, 1.5, dust) * faced;
    }
    return vec4<f32>(color * hides, hides);
}
