// The ball of another sky a gateway is (`gateway.rs`): a hole in the air, the same from every side. Nothing
// of it lies on its surface: each point looks on along its own line of sight, bent the more the nearer it is
// to the ball's edge, so that all that sky is crowded in round it; to clouds of light and stars, and great
// globes that drift up within. Over it lies a skin as thin as a bubble's, which bursts from the crown down,
// and what is behind the piece then is the far side of it, seen from within.
//
// A corner's first texture coordinate is whether it is the ball's inside (0) or its outside (1).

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

// A number of a cell's own, 0 to 1, in whole numbers, so that it is the same from every side of the cell.
fn hash(p: vec3<f32>) -> f32 {
    let q = vec3<u32>(vec3<i32>(floor(p + 0.5)));
    var n = q.x * 1664525u + q.y * 2246822519u + q.z * 3266489917u + 1013904223u;
    n = (n ^ (n >> 15u)) * 2246822519u;
    n = (n ^ (n >> 13u)) * 3266489917u;
    n ^= n >> 16u;
    return f32(n >> 8u) / 16777215.0;
}

// The colors of a film so thick, as of oil on dark water: rose, violet and teal.
fn film(thick: f32) -> vec3<f32> {
    return vec3<f32>(0.50, 0.30, 0.66) + vec3<f32>(0.44, 0.30, 0.30) * cos(TAU * (thick * vec3<f32>(1.0, 1.08, 0.74) + vec3<f32>(0.02, 0.46, 0.20)));
}

struct Skin {
    @builtin(position) position: vec4<f32>,
    // Where on the ball it is (1 long), and whether it is seen from without.
    @location(0) own: vec4<f32>,
    // Where it is from the foot.
    @location(1) at: vec3<f32>,
}

@vertex
fn vertex(vertex_in: Vertex) -> Skin {
    var out: Skin;
    let vertex = decompress_vertex(vertex_in, vertex_in.instance_index);
    let n = vertex.position;
    let t = gateway.foot.w;
    let grown = gateway.ball.y / gateway.size.z;
    // It shakes as a bubble does, the more the smaller it is.
    let shakes = mix(0.085, 0.016, smoothstep(0.2, 1.0, grown));
    let wave = sin(n.y * 4.2 + t * 3.1) * 0.6 + sin(n.x * 3.7 - t * 2.3 + n.z * 2.0) * 0.5 + sin(n.z * 5.1 + t * 2.7) * 0.4;
    let at = n * gateway.ball.y * (1.0 + shakes * wave) + vec3<f32>(0.0, gateway.ball.x, 0.0);
    out.position = position_world_to_clip(gateway.foot.xyz + at);
    if grown <= 0.002 || (vertex.uv.x < 0.5 && gateway.ball.z <= 0.0) {
        out.position = vec4<f32>(0.0, 0.0, -1.0, 0.0);
    }
    out.own = vec4<f32>(n, vertex.uv.x);
    out.at = at;
    return out;
}

fn about(p: vec3<f32>, line: vec3<f32>, a: f32) -> vec3<f32> {
    return p * cos(a) + cross(line, p) * sin(a) + line * dot(line, p) * (1.0 - cos(a));
}

// The stars that way, so many across a turn; none is drawn smaller than a pixel: it is fainter for it.
fn stars(way: vec3<f32>, many: f32, few: f32, size: f32, pixel: f32) -> f32 {
    let p = way * many;
    let cell = floor(p);
    let lit = hash(cell + vec3<f32>(many));
    if lit < few {
        return 0.0;
    }
    let at = 0.3 + 0.4 * vec3<f32>(hash(cell + vec3<f32>(3.0, 0.0, 71.0)), hash(cell + vec3<f32>(5.0, 0.0, 131.0)), hash(cell + vec3<f32>(9.0, 0.0, 29.0)));
    let big = (lit - few) / (1.0 - few);
    let r = size * (0.4 + 0.6 * big * big);
    let seen = max(r, pixel * many * 0.8);
    let twinkles = 0.75 + 0.25 * sin(gateway.foot.w * (0.9 + 2.0 * big) + lit * 90.0);
    let d = length(fract(p) - at);
    return min(1.0, (r * r) / (seen * seen)) * (1.0 - smoothstep(seen * 0.3, seen * 1.25, d)) * twinkles;
}

// What there is of that sky, that way.
fn heaven(way: vec3<f32>, pixel: f32) -> vec3<f32> {
    let t = gateway.foot.w;
    let q = way * 0.42 + vec3<f32>(0.013 * t, -0.021 * t, 0.0);
    let far = noise(q);
    let near = noise(q * 2.3 + far * 0.35 + vec3<f32>(0.31, 0.0, 0.017 * t));
    let fine = noise(q * 5.1 + near * 0.3);
    let cloud = smoothstep(0.46, 0.92, far * 0.55 + near * 0.33 + fine * 0.12);
    let fold = pow(1.0 - abs(2.0 * (near * 0.7 + fine * 0.3) - 1.0), 12.0);
    let sky = gateway.sky.rgb;
    let pale = mix(vec3<f32>(dot(sky, vec3<f32>(0.4))), sky, 0.45) + 0.08;
    let hue = mix(sky, film(far * 1.7 + 0.1), 0.42);
    var light = sky * 0.012;
    light += hue * cloud * cloud * 0.55 + pale * pow(cloud, 5.0) * 0.45;
    light += mix(gateway.light.rgb, hue, 0.6) * fold * (0.03 + 0.40 * cloud);
    // Dust before it.
    light *= 1.0 - 0.72 * smoothstep(0.52, 0.70, noise(q * 1.6 + vec3<f32>(0.5, 0.2, 0.0)));
    light += vec3<f32>(1.0, 0.95, 0.88) * stars(way, 9.0, 0.72, 0.050, pixel) * 5.0;
    light += pale * stars(way, 19.0, 0.62, 0.070, pixel) * 3.4;
    light += mix(pale, vec3<f32>(0.7), 0.5) * stars(way, 37.0, 0.55, 0.090, pixel) * 2.2;
    return light;
}

const GLOBES: i32 = 9;

// The `i`th of the globes that drift within: where its middle is in the ball, and how large it is, both in how
// far that reaches.
fn globe(i: i32) -> vec4<f32> {
    let t = gateway.foot.w;
    let k = f32(i);
    let own = vec3<f32>(k, 41.0, 5.0);
    let a = k * 2.399 + t * (0.30 + 0.35 * hash(own)) * select(-1.0, 1.0, hash(own + vec3<f32>(0.0, 1.0, 0.0)) > 0.4);
    let high = (k + 0.5) / f32(GLOBES);
    let comes = smoothstep(high * 0.55, high * 0.55 + 0.45, gateway.ball.w);
    // Out of the keyhole, one after another, until they stand over one another as the piece does.
    let up = mix(-1.25, mix(-0.62, 0.60, high), comes) + 0.05 * sin(t * 1.3 + k);
    let out = (0.40 - 0.26 * high) * (0.6 + 0.4 * sin(t * 0.7 + k * 1.7));
    let size = (0.31 - 0.13 * high) * (0.72 + 0.5 * hash(own + vec3<f32>(0.0, 2.0, 0.0))) * smoothstep(0.0, 0.5, comes);
    return vec4<f32>(cos(a) * out, up, sin(a) * out, size);
}

@fragment
fn fragment(in: Skin) -> @location(0) vec4<f32> {
    let t = gateway.foot.w;
    let n = normalize(in.own.xyz);
    let without = in.own.w > 0.5;
    let gone = gateway.ball.z;
    // Low down it keeps to its area, and higher to where nothing else stands.
    let clear = max(smoothstep(0.0, 0.0012, inside_area(in.at.xz)), smoothstep(gateway.keeps.z, gateway.keeps.z + gateway.size.x * 0.25, in.at.y));

    // The skin goes from the crown down, in rags.
    let ragged = (noise(n * 0.55 + vec3<f32>(0.0, 0.1 * t, 0.0)) - 0.5) * 0.62 + (noise(n * 1.9) - 0.5) * 0.26;
    let still = mix(1.42, -1.42, gone) - (n.y + ragged);
    if still <= 0.0 || clear <= 0.003 {
        discard;
    }
    let world = gateway.foot.xyz + in.at;
    let sees = normalize(world - view.world_position);
    let faces = clamp(abs(dot(n, sees)), 0.0, 1.0);
    let pixel = clamp(length(fwidth(n)) * 0.6, 0.0004, 0.05);
    let runs = noise(vec3<f32>(n.x * 0.5, n.y * 0.9 - t * 0.045, n.z * 0.5) + 0.12 * noise(n * 1.1 + vec3<f32>(0.0, t * 0.07, 0.0)));
    let thick = 0.35 + runs * 2.1 + n.y * 0.55 + t * 0.05;
    let grown = gateway.ball.y / gateway.size.z;

    var color: vec3<f32>;
    var there = 1.0;
    if without {
        // The nearer its edge, the farther round a line of sight is bent.
        let b = sqrt(max(1.0 - faces * faces, 0.0));
        let line = normalize(cross(sees, n) + vec3<f32>(1e-5, 0.0, 0.0));
        let way = about(sees, line, 0.30 * b + 2.3 * pow(b, 5.0));
        color = heaven(way, pixel * (0.6 + 6.0 * pow(b, 4.0)));
        // The globes in it, the nearest that is met.
        let into = normalize(mix(sees, -n, 0.28));
        var nearest = 9.0;
        var met = vec4<f32>(0.0);
        var whose = 0.0;
        for (var i = 0; i < GLOBES; i++) {
            let g = globe(i);
            let to = n - g.xyz;
            let half_b = dot(to, into);
            let under = half_b * half_b - dot(to, to) + g.w * g.w;
            if under > 0.0 && g.w > 0.004 {
                let far = -half_b - sqrt(under);
                if far > 0.0 && far < nearest {
                    nearest = far;
                    met = vec4<f32>((n + into * far - g.xyz) / g.w, g.w);
                    whose = f32(i);
                }
            }
        }
        if nearest < 8.0 {
            let m = met.xyz;
            let turned = clamp(-dot(m, into), 0.0, 1.0);
            let edge = 1.0 - turned;
            let skin = film(0.5 + 0.37 * whose + m.y * 0.7 + noise(m * 0.45 + vec3<f32>(whose * 0.17, -t * 0.06, 0.0)) * 1.6);
            // Dark within, its skin alight at its edges, and a light in the heart of it that looks out.
            let heart = pow(turned, 26.0) * (0.75 + 0.25 * sin(t * 1.7 + whose * 2.1));
            let globe_color = color * 0.16 + skin * (0.022 + 0.62 * pow(edge, 2.8)) + gateway.sky.rgb * (0.02 + 0.6 * pow(edge, 5.0))
                + mix(gateway.light.rgb, gateway.sky.rgb * 1.6, 0.5) * heart * 1.1
                + vec3<f32>(0.9) * pow(max(dot(m, normalize(vec3<f32>(0.3, 0.9, 0.0) - into * 0.6)), 0.0), 70.0);
            let fades = exp(-nearest * 0.35);
            color = mix(color, globe_color * fades, 1.0 - smoothstep(0.93, 1.0, edge) * 0.85);
        }
        // The skin over all of it.
        let rim = pow(1.0 - faces, 2.4);
        color += film(thick) * (0.010 + 0.62 * rim) + gateway.light.rgb * pow(1.0 - faces, 9.0) * 0.7;
        // A window's light on it, high and low.
        let shines = reflect(sees, n);
        color += vec3<f32>(0.75, 0.80, 1.0) * (smoothstep(0.90, 0.985, dot(shines, normalize(vec3<f32>(0.35, 0.85, 0.35)))) * 0.16);
        // Small, it is a light more than a place.
        color += (gateway.light.rgb * 1.1 + gateway.sky.rgb) * (1.0 - smoothstep(0.02, 0.45, grown)) * (0.35 + 0.9 * faces);
        there = mix(1.0, 0.72, smoothstep(0.0, 0.3, gone));
    } else {
        // Its far side, from within: that sky still, going.
        color = heaven(sees, pixel) * 0.75 + film(thick) * (0.05 + 0.35 * pow(1.0 - faces, 2.0));
        there = 0.88 * (1.0 - smoothstep(0.35, 1.0, gone));
    }
    if gone > 0.0 {
        // The edge that runs down it burns, and just before that it is drawn thin.
        let edge = exp(-still / 0.030);
        color += (gateway.light.rgb * 1.6 + film(thick * 2.0) * 1.1) * edge * (1.0 - 0.5 * gone);
        color += film(thick * 1.5) * exp(-still / 0.16) * 0.55;
        there *= smoothstep(0.0, 0.012, still);
    }
    color *= 1.0 + 0.6 * gateway.goes.y * (1.0 - gone);
    let seen = there * clear * gateway.goes.w;
    return vec4<f32>(color * seen, seen);
}
