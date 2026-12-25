// Outer space seen through a sheet, as through a window (`space.rs`): nothing of it lies in the sheet.
// Each point of the sheet looks on along its own line of sight, so what is seen moves behind the
// sheet's edges as whoever looks does, the far less than the near, and is right for each eye of a
// headset. Clouds of two colors, one behind the other, turn over slowly, with dust before them and
// threads of light in them; stars lie at three depths and twinkle; a shooting star crosses now and
// then; and worlds hang there, whole spheres that turn, lit from one side in hard bands as what is
// inked is, some of them cut into hexagons.
//
// It takes no light and no shadow: it is not there to be lit.

import bevy_pbr::render::{
    forward_io::{VertexOutput, FragmentOutput},
    mesh_functions,
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::main_pass_post_lighting_processing,
    mesh_view_bindings as view_bindings,
};

struct World {
    // Where its middle is under the sheet (metres, in the sheet's own space) and its radius.
    at: vec4<f32>,
    // Its ground (linear), and whether it is cut into hexagons.
    ground: vec4<f32>,
    // Its air (linear), seen round the side that is lit, and where its own pattern begins.
    air: vec4<f32>,
}

struct Space {
    // The dark (linear), and how many worlds there are.
    dark: vec4<f32>,
    // The clouds' colors (linear): the far one's and the near one's.
    clouds: array<vec4<f32>, 2>,
    worlds: array<World, 8>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(100) var<uniform> space: Space;

const TAU: f32 = 6.28318530718;
// Where the worlds' light comes from: far off to the left, over the sheet.
const SUN: vec3<f32> = vec3<f32>(-0.70, 0.60, -0.39);
// The pole a world turns about, leaning towards who looks: its hexagons are laid out from there.
const POLE: vec3<f32> = vec3<f32>(0.36, 0.83, 0.42);
const TILES: f32 = 4.6;
// How far beyond the sheet the clouds lie and the three depths of stars, in metres.
const FAR_CLOUD: f32 = 0.55;
const NEAR_CLOUD: f32 = 0.22;
// The longest a line of sight runs across for each metre down: from low over the sheet all is far off.
const LOWEST: f32 = 0.22;

// Two numbers of a cell's own, 0 to 1. **In whole numbers**: one made of fractions comes out a little
// other for one cell when it is worked out from two sides of its edge, and the clouds, which are as large
// as the sheet, then show a straight cut along it.
fn hash2(p: vec2<f32>) -> vec2<f32> {
    var q = vec2<u32>(vec2<i32>(floor(p + 0.5))) * 1664525u + 1013904223u;
    q.x += q.y * 1664525u;
    q.y += q.x * 1664525u;
    q ^= q >> vec2<u32>(16u);
    q.x += q.y * 1664525u;
    q.y += q.x * 1664525u;
    q ^= q >> vec2<u32>(16u);
    return vec2<f32>(q >> vec2<u32>(8u)) / 16777215.0;
}

fn hash(p: vec2<f32>) -> f32 {
    return hash2(p).x;
}

// Smooth value noise, 0 to 1.
fn noise(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    let a = hash(i);
    let b = hash(i + vec2<f32>(1.0, 0.0));
    let c = hash(i + vec2<f32>(0.0, 1.0));
    let d = hash(i + vec2<f32>(1.0, 1.0));
    return mix(mix(a, b, u.x), mix(c, d, u.x), u.y);
}

fn fbm(p: vec2<f32>, octaves: i32) -> f32 {
    var sum = 0.0;
    var amp = 0.5;
    var all = 0.0;
    var q = p;
    for (var i = 0; i < octaves; i++) {
        sum += amp * noise(q);
        all += amp;
        // Turned a little each time, so that no lattice shows.
        q = vec2<f32>(q.x * 1.62 - q.y * 1.21, q.x * 1.21 + q.y * 1.62) + vec2<f32>(5.2, 1.3);
        amp *= 0.5;
    }
    return sum / all;
}

// Stars at one depth: `p` in cells of theirs, `size` the largest's radius in them, `pixel` how wide a
// pixel is there. Each is drawn no smaller than a pixel, and fainter for it.
fn stars(p: vec2<f32>, few: f32, size: f32, pixel: f32, t: f32) -> vec3<f32> {
    let cell = floor(p);
    let own = hash(cell + 37.0);
    if own < few {
        return vec3<f32>(0.0);
    }
    let big = (own - few) / (1.0 - few);
    let at = 0.2 + 0.6 * hash2(cell + 91.0);
    let d = fract(p) - at;
    let r = size * (0.25 + 0.75 * big * big * big);
    let seen = max(r, pixel * 0.8);
    let light = min(1.0, (r * r) / (seen * seen)) * (1.0 - smoothstep(seen * 0.4, seen * 1.3, length(d)));
    // The brightest have four points.
    let points = max(1.0 - abs(d.x) / (size * 4.2), 0.0) * max(1.0 - abs(d.y) / max(size * 0.34, pixel * 0.7), 0.0)
        + max(1.0 - abs(d.y) / (size * 4.2), 0.0) * max(1.0 - abs(d.x) / max(size * 0.34, pixel * 0.7), 0.0);
    let hue = hash(cell + 213.0);
    let paint = mix(vec3<f32>(1.0, 0.80, 0.62), vec3<f32>(0.66, 0.80, 1.0), smoothstep(0.15, 0.6, hue));
    let twinkle = 0.78 + 0.22 * sin(t * (0.5 + 1.4 * hue) + own * 130.0);
    return paint * (light * (0.5 + 1.6 * big) + points * step(0.86, big) * 0.9) * twinkle;
}

// How far a point is from the nearest side between two hexagons (0 on it, 0.5 in a middle), and a
// number of the hexagon's own.
fn hexagon(p: vec2<f32>) -> vec2<f32> {
    let r = vec2<f32>(1.0, 1.7320508);
    let h = r * 0.5;
    let a = p - r * floor(p / r) - h;
    let b = p - h - r * floor((p - h) / r) - h;
    let g = select(b, a, dot(a, a) < dot(b, b));
    let q = abs(g);
    return vec2<f32>(0.5 - max(dot(q, vec2<f32>(0.5, 0.8660254)), q.x), hash(round((p - g) * 4.0) + 130.0));
}

// A world where a line of sight meets it, facing `n`; `pixel` is how wide a pixel is on it, against its
// radius.
fn ground(world: World, n: vec3<f32>, pixel: f32, t: f32) -> vec3<f32> {
    let lit = dot(n, SUN);
    let soft = clamp(pixel, 0.004, 0.2);
    let tone = 0.045 + 0.20 * smoothstep(-soft, soft, lit - 0.02) + 0.33 * smoothstep(-soft, soft, lit - 0.34)
        + 0.42 * smoothstep(-soft, soft, lit - 0.72);
    var paint = world.ground.rgb;
    // Its pattern, laid out from the pole and turning with it.
    let pole = normalize(POLE);
    let side = normalize(cross(pole, vec3<f32>(0.0, 0.0, 1.0)));
    let up = cross(side, pole);
    let from_pole = acos(clamp(dot(n, pole), -1.0, 1.0));
    let turn = atan2(dot(n, up), dot(n, side)) + t * 0.035 + world.air.w;
    let on = from_pole * vec2<f32>(cos(turn), sin(turn)) * TILES;
    // Darker low ground, patch by patch.
    let low = smoothstep(0.50, 0.56, fbm(on * 0.55 + world.air.w * 7.0, 3));
    paint *= mix(1.0, 0.72, low);
    if world.ground.w > 0.5 {
        let tile = hexagon(on);
        let wide = clamp(pixel * TILES, 0.0, 0.3);
        paint *= 0.86 + 0.28 * tile.y;
        paint *= mix(0.30, 1.0, smoothstep(0.035 - wide * 0.5, 0.055 + wide, tile.x));
    }
    return paint * tone;
}

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    let pbr_input = pbr_input_from_standard_material(in, is_front);
    let t = view_bindings::globals.time;

    // The point and its line of sight in the sheet's own space, wherever that lies.
    let m = mesh_functions::get_world_from_local(in.instance_index);
    let turned = transpose(mat3x3<f32>(m[0].xyz, m[1].xyz, m[2].xyz));
    let scale = dot(m[0].xyz, m[0].xyz);
    let here = turned * (in.world_position.xyz - m[3].xyz) / scale;
    var sight = normalize(turned * (in.world_position.xyz - view_bindings::view.world_position));
    sight = normalize(vec3<f32>(sight.x, min(sight.y, -LOWEST), sight.z));
    let run = sight.xz / -sight.y;
    let pixel = length(fwidth(here.xz)) * 0.7;

    // The far cloud, folded over itself, and the near one before it.
    let p = here.xz + run * FAR_CLOUD;
    let q = here.xz + run * NEAR_CLOUD;
    let fold = vec2<f32>(fbm(p * 3.1 + vec2<f32>(t * 0.011, 3.0), 3), fbm(p * 3.1 + vec2<f32>(8.3, -t * 0.009), 3)) - 0.5;
    let far = fbm(p * 3.6 + fold * 2.6 + vec2<f32>(t * 0.006, 0.0), 5);
    let near = fbm(q * 5.2 - fold * 1.9 + vec2<f32>(11.0, t * 0.010), 5);
    let deep = smoothstep(0.42, 0.78, far);
    let pale = smoothstep(0.50, 0.82, near);
    // Threads where the far cloud folds: brightest along a line of its noise.
    let thread = pow(1.0 - abs(2.0 * fbm(p * 6.4 + fold * 4.0 - vec2<f32>(0.0, t * 0.008), 4) - 1.0), 7.0);
    var color = space.dark.rgb * (0.55 + 0.9 * far);
    color += space.clouds[0].rgb * (0.15 * deep + 0.56 * deep * deep * deep) * (0.65 + 0.7 * near);
    color += space.clouds[1].rgb * (0.16 * pale + 0.46 * pale * pale) * (0.5 + 0.8 * far);
    color += (space.clouds[0].rgb + space.clouds[1].rgb * 0.7 + 0.03) * thread * deep * 0.8;
    // Dust before both.
    color *= 1.0 - 0.62 * smoothstep(0.52, 0.72, fbm(q * 7.5 + fold * 3.0 + 31.0, 4)) * (1.0 - pale);

    // The stars, fainter behind the clouds' thick.
    let clear = 1.0 - 0.55 * max(deep, pale);
    color += stars((here.xz + run * 1.6 + vec2<f32>(t * 0.0008, 0.0)) * 34.0, 0.62, 0.050, pixel * 34.0, t) * clear * 0.55;
    color += stars((here.xz + run * 0.7 + vec2<f32>(t * 0.0006, 0.0) + 3.1) * 24.0, 0.78, 0.060, pixel * 24.0, t) * clear * 0.8;
    color += stars((here.xz + run * 0.3 + 7.7) * 11.0, 0.80, 0.036, pixel * 11.0, t);

    // A shooting star, now and then, each its own way.
    let turn = floor(t / 7.0);
    let gone = fract(t / 7.0) * 7.0 / 1.4;
    let starts = (hash2(vec2<f32>(turn, 4.0)) - 0.5) * vec2<f32>(0.8, 0.4);
    let angle = 0.35 + 0.5 * hash(vec2<f32>(turn, 9.0)) + select(0.0, 2.2, hash(vec2<f32>(turn, 5.0)) > 0.5);
    let way = vec2<f32>(cos(angle), sin(angle));
    let off = here.xz + run * 0.12 - starts - way * (gone * 0.34 - 0.10);
    let behind = -dot(off, way);
    let beside = abs(dot(off, vec2<f32>(-way.y, way.x)));
    let tail = clamp(1.0 - behind / 0.085, 0.0, 1.0) * step(0.0, behind);
    let fades = smoothstep(0.0, 0.2, gone) * smoothstep(1.0, 0.65, gone);
    color += vec3<f32>(0.75, 0.88, 1.0) * tail * tail * fades * (1.0 - smoothstep(0.0, max(0.0007, pixel), beside)) * 1.3;

    // The worlds, the nearest over the rest, their air round them.
    let start = vec3<f32>(here.x, 0.0, here.z);
    // In the sheet's own metres, as `along` is.
    let away = max(distance(in.world_position.xyz, view_bindings::view.world_position) / sqrt(scale), 0.01);
    var first = 1e9;
    for (var i = 0; i < min(i32(space.dark.w), 8); i++) {
        let world = space.worlds[i];
        let to = world.at.xyz - start;
        let along = dot(to, sight);
        let r = world.at.w;
        let off_middle = to - sight * along;
        let miss = length(off_middle);
        // Its air reaches no farther than this.
        if along <= 0.0 || miss > r * 1.5 {
            continue;
        }
        let edge = pixel * (1.0 + along / away);
        let solid = 1.0 - smoothstep(r - edge, r + edge, miss);
        let bright = smoothstep(-0.15, 0.75, dot(normalize(-off_middle), SUN));
        // Thin air: a line just inside the rim, and a haze outside it.
        let haze = exp(-max(miss - r, 0.0) / (r * 0.045)) * bright * 0.32;
        let half = sqrt(max(r * r - miss * miss, 0.0));
        let hit = along - half;
        if hit > first {
            continue;
        }
        color += world.air.rgb * haze * (1.0 - solid);
        if solid > 0.0 {
            let n = normalize(start + sight * hit - world.at.xyz);
            let rim = smoothstep(r * 0.90, r * 0.985, miss) * bright;
            let paint = ground(world, n, edge / r / max(half / r, 0.2), t);
            color = mix(color, paint + world.air.rgb * rim * 0.95, solid);
        }
        if solid > 0.5 {
            first = hit;
        }
    }

    var out: FragmentOutput;
    out.color = main_pass_post_lighting_processing(pbr_input, vec4<f32>(color, 1.0));
    return out;
}
