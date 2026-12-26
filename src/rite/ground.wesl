// What a rite lays on the map (`rite.rs`): a line of light along the ground from each position it draws on to
// the middle, where a great sign draws itself, rings with letters of no alphabet between them and a star of
// seven points; and, as the heart above comes down there, a wave that runs out over the whole map, the land
// behind it burnt black for a moment, its cracks alight. On the areas themselves, each as high as it stands; a
// place's texture coordinates are where it is on the map.

import bevy_pbr::render::forward_io::VertexOutput;

struct Rites {
    // The clock in seconds, what is left of all of it (0 to 1), how many positions it draws on, and how long
    // a stream takes from one to the heart.
    now: vec4<f32>,
    // How much of the sign is drawn, how bright it is, how bright the stars are (each 0 to 1), and how many.
    sign: vec4<f32>,
    // Where the heart hangs, from the middle of the map, and how far from its middle it reaches.
    heart: vec4<f32>,
    // How far it has fallen in on itself and the light as it breaks (each 0 to 1), how far out the wave is,
    // and how far the farthest corner of the map.
    goes: vec4<f32>,
    // Half the map (x, z), how far out the sign reaches, and when the heart comes down.
    map: vec4<f32>,
    // The seat's paint, linear, and how long the wave takes to that corner; and the light of the heart.
    paint: vec4<f32>,
    pale: vec4<f32>,
    // Where each position it draws on is, and when it kindles.
    begins: array<vec4<f32>, 24>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> rite: Rites;
@group(constants::MATERIAL_BIND_GROUP) @binding(1) var noise_texture: texture_3d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(2) var noise_sampler: sampler;

const TAU: f32 = 6.28318530718;

fn noise(p: vec3<f32>) -> f32 {
    return textureSampleLevel(noise_texture, noise_sampler, p, 0.0).r;
}

fn chance(p: vec2<f32>) -> f32 {
    let q = fract(p * vec2<f32>(0.1031, 0.1030));
    let r = q + dot(q, q.yx + 33.33);
    return fract((r.x + r.y) * r.x);
}

fn gauss(x: f32) -> f32 {
    return exp(-x * x);
}

// How far a place is from a line between two others, and how far along that it is nearest (0 to 1).
fn from_line(p: vec2<f32>, a: vec2<f32>, b: vec2<f32>) -> vec2<f32> {
    let along = clamp(dot(p - a, b - a) / max(dot(b - a, b - a), 1e-9), 0.0, 1.0);
    return vec2<f32>(distance(p, mix(a, b, along)), along);
}

// A line so wide, never thinner than can be drawn steadily (fainter instead), and the glow about it.
fn line(away: f32, wide: f32, pixel: f32) -> f32 {
    let drawn = max(wide, pixel * 0.7);
    let core = (1.0 - smoothstep(drawn - pixel * 0.7, drawn + pixel * 0.7, away)) * wide / drawn;
    return core + 0.26 * exp(-away / (wide * 3.6));
}

// How far a place is from the nearest crack of a ground broken into pieces about 1 across: from the edge
// between the two pieces whose middles are nearest it.
fn crack(p: vec2<f32>) -> f32 {
    let cell = floor(p);
    let place = p - cell;
    var nearest = vec2<f32>(8.0);
    var far = 64.0;
    for (var j = -1; j <= 1; j++) {
        for (var i = -1; i <= 1; i++) {
            let next = vec2<f32>(f32(i), f32(j));
            let middle = next + 0.12 + 0.76 * vec2<f32>(chance(cell + next), chance(cell + next + 57.0)) - place;
            if dot(middle, middle) < far {
                far = dot(middle, middle);
                nearest = middle;
            }
        }
    }
    var away = 8.0;
    for (var j = -1; j <= 1; j++) {
        for (var i = -1; i <= 1; i++) {
            let next = vec2<f32>(f32(i), f32(j));
            let middle = next + 0.12 + 0.76 * vec2<f32>(chance(cell + next), chance(cell + next + 57.0)) - place;
            let between = middle - nearest;
            if dot(between, between) > 1e-4 {
                away = min(away, dot(0.5 * (middle + nearest), normalize(between)));
            }
        }
    }
    return away;
}

// A letter of no alphabet, in a square from -1 to 1: strokes between places of a grid of three by three.
fn letter(p: vec2<f32>, which: f32) -> f32 {
    var away = 9.0;
    for (var i = 0; i < 4; i++) {
        let k = f32(i);
        let a = floor(vec2<f32>(chance(vec2<f32>(which, k * 3.1 + 1.0)), chance(vec2<f32>(which, k * 5.3 + 2.0))) * 3.0) - 1.0;
        var b = floor(vec2<f32>(chance(vec2<f32>(which, k * 7.7 + 3.0)), chance(vec2<f32>(which, k * 9.1 + 4.0))) * 3.0) - 1.0;
        if a.x == b.x && a.y == b.y {
            b = -a + vec2<f32>(0.0, 1.0) * f32(a.x == 0.0 && a.y == 0.0);
        }
        away = min(away, from_line(p, a * vec2<f32>(0.58, 0.72), b * vec2<f32>(0.58, 0.72)).x);
    }
    return away;
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let p = in.uv;
    let t = rite.now.x;
    let left = rite.now.y;
    let r = length(p);
    let round = atan2(p.y, p.x);
    let pixel = max(length(fwidth(p)), 1e-5);
    let reach = rite.map.z;
    let paint = rite.paint.rgb;
    let pale = rite.pale.rgb;
    let lit = rite.sign.y;
    let falls = rite.goes.x;

    var light = vec3<f32>(0.0);
    var dark = 0.0;

    // The lines, from each position in to the edge of the sign, and the ring that spreads as one kindles.
    let many = i32(rite.now.z);
    for (var i = 0; i < many; i++) {
        let own = rite.begins[i];
        let since = t - own.w;
        if since <= 0.0 {
            continue;
        }
        let start = own.xz;
        let far = max(length(start), 1e-4);
        let end = start * min(1.0, reach / far);
        let crooked = (noise(vec3<f32>(p * 11.0, own.w + t * 0.08)) - 0.5) * 0.010;
        let across = normalize(vec2<f32>(-start.y, start.x) + vec2<f32>(1e-6, 0.0));
        let near = from_line(p + across * crooked, start, end);
        let run = clamp(since / 0.85, 0.0, 1.0);
        let there = 1.0 - smoothstep(run - 0.02, run + 0.001, near.y * step(1e-3, length(end - start)));
        let flows = 0.55 + 0.45 * sin((near.y * length(end - start) * 160.0 - t * 9.0));
        light += paint * line(near.x, 0.0011, pixel) * there * lit * (0.45 + 0.75 * flows);
        // About the position itself.
        let away = distance(p, start);
        let wide = 0.010 + 0.040 * (1.0 - exp(-since * 2.2));
        light += paint * line(abs(away - wide), 0.0009, pixel) * exp(-since * 1.5) * left * 1.3;
        light += paint * gauss(away / 0.020) * 0.30 * lit * smoothstep(0.0, 0.4, since);
    }

    // The sign: drawn round from one side, drawn in as the heart falls.
    if r < reach * 1.12 && lit > 0.0 {
        let drawn = rite.sign.x;
        let shrinks = 1.0 - 0.30 * falls * falls;
        let q = r / (reach * shrinks);
        let px = pixel / reach;
        let from_side = fract(round / TAU + 0.25);
        let ring = smoothstep(0.0, 0.03, drawn * 1.5 - from_side);
        var ink = 0.0;
        ink += line(abs(q - 1.0), 0.0085, px) * ring;
        ink += line(abs(q - 0.955), 0.0035, px) * ring;
        ink += line(abs(q - 0.800), 0.0055, px) * ring;
        // The letters between, going slowly round.
        let turned = fract((round + 0.10 * t) / TAU);
        let cells = 36.0;
        let cell = floor(turned * cells);
        let across = (fract(turned * cells) - 0.5) * 2.0 * 1.18;
        let up = (q - 0.8775) / 0.062;
        let stroke = letter(vec2<f32>(across, up), cell + 1.0);
        let burns = 0.55 + 0.45 * sin(t * 2.1 + 40.0 * chance(vec2<f32>(cell, 9.0)));
        ink += (1.0 - smoothstep(0.085, 0.085 + 2.0 * px / 0.062, stroke)) * step(abs(up), 0.95) * burns * 1.15 * smoothstep(0.0, 0.05, drawn * 1.35 - from_side);
        // The star, its points on the inner ring, going the other way: from each point on.
        let spin = -0.16 * t;
        let within = clamp(drawn * 1.7 - 0.7, 0.0, 1.0);
        let at = p / (reach * shrinks);
        for (var k = 0; k < 7; k++) {
            let a = spin + TAU * f32(k) / 7.0;
            let b = a + TAU * 3.0 / 7.0;
            let near = from_line(at, vec2<f32>(cos(a), sin(a)) * 0.80, vec2<f32>(cos(b), sin(b)) * 0.80);
            ink += line(near.x, 0.0050, px) * (1.0 - smoothstep(within - 0.03, within + 0.001, near.y)) * 0.85;
        }
        ink += line(abs(q - 0.300), 0.0050, px) * within;
        // Bright toward the heart as it falls in.
        let hot = smoothstep(0.75, 0.0, q) * falls;
        light += (paint * (1.15 + 0.5 * falls) + pale * hot * 1.2) * ink * lit;
        light += paint * 0.10 * (1.0 - smoothstep(0.0, 1.0, q)) * lit * drawn;
        // The map goes dark under it, for the lines to be seen on.
        dark = max(dark, 0.62 * (1.0 - smoothstep(0.86, 1.10, q)) * lit * smoothstep(0.0, 0.7, drawn));
    }

    // The wave, ragged at its front.
    let front = rite.goes.z;
    if front > 0.0 {
        let ragged = (noise(vec3<f32>(p * 7.0, 0.3)) - 0.5) * 0.050 + (noise(vec3<f32>(p * 23.0, 0.7)) - 0.5) * 0.018;
        let past = front - r - ragged * smoothstep(0.0, 0.08, r);
        let fast = rite.goes.w / rite.paint.w;
        let since = max(past, 0.0) / fast;
        let here = smoothstep(-0.001, 0.003, past);
        // Burnt behind it, for a moment, and itself again.
        let heals = 1.0 - smoothstep(0.35, 1.75, since + (noise(vec3<f32>(p * 9.0, 0.1)) - 0.5) * 0.5);
        dark = max(dark, 0.90 * here * heals * left);
        // Cracks in it, alight, crooked, and finer ones between them that go out first.
        let cools = exp(-since * 2.1);
        let bent = p + (vec2<f32>(noise(vec3<f32>(p * 19.0, 0.2)), noise(vec3<f32>(p * 19.0, 0.6))) - 0.5) * 0.022;
        let wide = 0.0012 + 0.0016 * cools;
        let large = line(crack(bent * 13.0) / 13.0, wide, pixel);
        let fine = line(crack(bent * 34.0 + 11.0) / 34.0, wide * 0.45, pixel);
        let some = smoothstep(0.30, 0.62, noise(vec3<f32>(p * 5.0, 0.8)));
        let cracks = large * (0.35 + 0.65 * some) + fine * cools * some * 0.7;
        let ember = mix(paint, pale, cools * 0.55);
        light += ember * cracks * here * heals * (0.30 + 1.5 * cools) * left;
        // The front of it.
        let edge = gauss(past / 0.0055) * 1.7 + gauss((past - 0.010) / 0.024) * 0.55;
        let dies = 1.0 - smoothstep(0.72, 1.25, front / rite.goes.w);
        light += mix(pale, paint, 0.35) * edge * left * (0.35 + 0.65 * dies);
    }
    // Where it came down.
    light += pale * rite.goes.y * exp(-r / 0.030) * 1.25;

    return vec4<f32>(light, clamp(dark, 0.0, 1.0));
}
