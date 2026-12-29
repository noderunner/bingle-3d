// The sky and its clouds (`clouds.rs`): a cubemap made over one texel of every square of eight a frame, and
// the block of noise the clouds are cut from, made once.
//
// Colors are in the units of the sky's cubemaps, lengths in metres from the table.

struct Told {
    sun: vec4<f32>,
    light: vec4<f32>,
    zenith: vec4<f32>,
    horizon: vec4<f32>,
    layer: vec4<f32>,
    step: vec4<u32>,
    texels: array<vec4<u32>, 8>,
}

@group(0) @binding(0) var<uniform> told: Told;
@group(0) @binding(1) var noise: texture_3d<f32>;
@group(0) @binding(2) var noise_sampler: sampler;
@group(0) @binding(3) var sky: texture_storage_2d_array<rgba16float, write>;
@group(0) @binding(4) var noise_out: texture_storage_3d<rgba8unorm, write>;

// --- The noise: every kind of it comes round again at the block's edges ---

fn hash3(p: vec3<u32>) -> vec3<f32> {
    var v = p * 1664525u + 1013904223u;
    v.x += v.y * v.z;
    v.y += v.z * v.x;
    v.z += v.x * v.y;
    v ^= v >> vec3<u32>(16u);
    v.x += v.y * v.z;
    v.y += v.z * v.x;
    v.z += v.x * v.y;
    return vec3<f32>(v) / 4294967295.0;
}

fn cell(p: vec3<i32>, n: i32, seed: u32) -> vec3<f32> {
    let q = ((p % n) + n) % n;
    return hash3(vec3<u32>(q) + seed * 71u);
}

// Waves without a grid to be seen: 0 to 1, about a half.
fn perlin(at: vec3<f32>, n: i32, seed: u32) -> f32 {
    let p = at * f32(n);
    let i = vec3<i32>(floor(p));
    let f = fract(p);
    let u = f * f * f * (f * (f * 6.0 - 15.0) + 10.0);
    var out = 0.0;
    for (var c = 0; c < 8; c++) {
        let o = vec3<i32>(c & 1, (c >> 1) & 1, (c >> 2) & 1);
        let g = normalize(cell(i + o, n, seed) * 2.0 - 1.0 + 1e-4);
        let w = mix(1.0 - u, u, vec3<f32>(o));
        out += w.x * w.y * w.z * dot(g, f - vec3<f32>(o));
    }
    return clamp(out * 0.80 + 0.5, 0.0, 1.0);
}

// Round heads, close together: 1 in the middle of each.
fn heads(at: vec3<f32>, n: i32, seed: u32) -> f32 {
    let p = at * f32(n);
    let i = vec3<i32>(floor(p));
    let f = fract(p);
    var near = 2.0;
    for (var z = -1; z <= 1; z++) {
        for (var y = -1; y <= 1; y++) {
            for (var x = -1; x <= 1; x++) {
                let o = vec3<i32>(x, y, z);
                let d = vec3<f32>(o) + cell(i + o, n, seed) - f;
                near = min(near, dot(d, d));
            }
        }
    }
    return clamp(1.0 - sqrt(near), 0.0, 1.0);
}

@compute @workgroup_size(4, 4, 4)
fn make_noise(@builtin(global_invocation_id) id: vec3<u32>) {
    let at = (vec3<f32>(id) + 0.5) / 128.0;
    let waves = perlin(at, 4, 1u) * 0.52 + perlin(at, 8, 2u) * 0.27 + perlin(at, 16, 3u) * 0.14 + perlin(at, 32, 4u) * 0.07;
    let large = heads(at, 5, 5u) * 0.62 + heads(at, 10, 6u) * 0.26 + heads(at, 20, 7u) * 0.12;
    let small = heads(at, 12, 8u) * 0.60 + heads(at, 24, 9u) * 0.28 + heads(at, 40, 10u) * 0.12;
    let weather = perlin(at, 3, 11u) * 0.60 + perlin(at, 6, 12u) * 0.28 + perlin(at, 12, 13u) * 0.12;
    textureStore(noise_out, id, vec4<f32>(waves, large, small, weather));
}

// --- The sky ---

const PI: f32 = 3.1415927;
// So round is the world, for the clouds to come down to where it ends.
const WORLD: f32 = 260000.0;
// How often a ray looks for cloud on its way: overhead, and in the sea below, which is hardly ever seen; and
// how often from there to the sun.
const LOOKS: i32 = 52;
const LOOKS_BELOW: i32 = 22;
const TO_THE_SUN: i32 = 4;

fn remap(v: f32, a: f32, b: f32) -> f32 {
    return clamp((v - a) / (b - a), 0.0, 1.0);
}

struct Layer {
    low: f32,
    high: f32,
    cover: f32,
    thick: f32,
    // How large its clouds are: 1 as those overhead.
    size: f32,
    looks: i32,
}

// How much cloud is at a point, `up` from the layer's foot (0) to its head (1). `fine`: with its edges.
fn cloud(p: vec3<f32>, up: f32, layer: Layer, fine: bool) -> f32 {
    if up <= 0.0 || up >= 1.0 {
        return 0.0;
    }
    let changes = f32(told.step.z) * 0.1;
    let q = (p + vec3<f32>(-told.layer.z, 0.0, -told.layer.w)) / layer.size;
    let weather = textureSampleLevel(noise, noise_sampler, vec3<f32>(q.x, 900.0 + changes * 0.6, q.z) / 12000.0, 0.0).a;
    // Where the weather makes any, and how high they grow there.
    let grows = smoothstep(0.62 - layer.cover * 0.42, 0.80 - layer.cover * 0.36, weather);
    if grows <= 0.0 {
        return 0.0;
    }
    let tall = mix(0.35, 1.0, grows);
    let shape = smoothstep(0.0, 0.10, up) * (1.0 - smoothstep(tall * 0.45, tall, up));
    let n = textureSampleLevel(noise, noise_sampler, (q + vec3<f32>(0.0, changes * 1.1, 0.0)) / 3000.0, 0.0);
    let body = remap(n.r, (1.0 - n.g) * 0.42, 1.0);
    var d = remap(body * shape, 0.60 - 0.42 * grows, 1.0);
    if d <= 0.0 {
        return 0.0;
    }
    if fine {
        let e = textureSampleLevel(noise, noise_sampler, (q + vec3<f32>(0.0, changes * 2.2, 0.0)) / 900.0, 0.0);
        // Round above and torn beneath.
        let torn = mix(e.b, 1.0 - e.b, clamp(up * 3.0, 0.0, 1.0));
        d = remap(d, torn * 0.42 * (1.0 - d * 0.6), 1.0);
    }
    return d * layer.thick;
}

fn height(p: vec3<f32>) -> f32 {
    return p.y + dot(p.xz, p.xz) / (2.0 * WORLD);
}

fn lobe(cosine: f32, g: f32) -> f32 {
    return (1.0 - g * g) / pow(1.0 + g * g - 2.0 * g * cosine, 1.5);
}

// Where a ray from the table is at a height, on so round a world.
fn reaches(d: vec3<f32>, h: f32) -> f32 {
    let a = max(dot(d.xz, d.xz) / (2.0 * WORLD), 1e-9);
    let inside = d.y * d.y + 4.0 * a * h;
    if inside < 0.0 {
        return -1.0;
    }
    if h >= 0.0 {
        return (-d.y + sqrt(inside)) / (2.0 * a);
    }
    return (-d.y - sqrt(inside)) / (2.0 * a);
}

struct Seen {
    light: vec3<f32>,
    // How much of what is behind is still seen, and how far off the cloud is.
    clear: f32,
    far: f32,
}

fn through(d: vec3<f32>, from_: f32, to: f32, layer: Layer, ambient: vec3<f32>, beneath: vec3<f32>, jitter: f32) -> Seen {
    var out: Seen;
    out.clear = 1.0;
    out.light = vec3<f32>(0.0);
    let end = min(to, from_ + 9000.0);
    let step = (end - from_) / f32(layer.looks);
    let cosine = dot(d, told.sun.xyz);
    // Most of the light goes on nearly straight, some comes back: a bright rim towards the sun.
    let phase = mix(lobe(cosine, 0.62), lobe(cosine, -0.18), 0.55);
    var far = 0.0;
    var over = 0.0;
    var told_ = false;
    var t = from_ + step * jitter;
    for (var i = 0; i < layer.looks; i++) {
        let p = d * t;
        let up = (height(p) - layer.low) / (layer.high - layer.low);
        let dense = cloud(p, up, layer, true);
        if dense > 0.0 {
            // How much cloud is between here and the sun: asked at every other look, as it hardly changes.
            if !told_ || (i & 1) == 0 {
                over = 0.0;
                var s = 55.0 * layer.size;
                var gone = 0.0;
                for (var j = 0; j < TO_THE_SUN; j++) {
                    let q = p + told.sun.xyz * (gone + s * 0.5);
                    over += cloud(q, (height(q) - layer.low) / (layer.high - layer.low), layer, false) * s;
                    gone += s;
                    s *= 2.1;
                }
                told_ = true;
            }
            // Light that has been turned about many times comes through further than light that has not.
            let sunlit = exp(-over) * phase * 0.72 + exp(-over * 0.22) * 0.30 + exp(-over * 0.06) * 0.075;
            // Edges that face the light are thin, and darker for it.
            let powder = 1.0 - 0.55 * exp(-dense * 160.0);
            let sky_ = mix(beneath, ambient, clamp(up * 0.85 + 0.25, 0.0, 1.0));
            let light = told.light.rgb * sunlit * powder * 0.31 + sky_;
            let passes = exp(-dense * step);
            out.light += out.clear * (1.0 - passes) * light;
            far += out.clear * (1.0 - passes) * t;
            out.clear *= passes;
            if out.clear < 0.01 {
                out.clear = 0.0;
                break;
            }
        }
        t += step;
    }
    // What comes through comes from its far side.
    out.far = far + out.clear * end;
    return out;
}

fn seen(d: vec3<f32>, jitter: f32) -> vec3<f32> {
    let cosine = max(dot(d, told.sun.xyz), 0.0);
    let up = max(d.y, 0.0);
    // The air: clear overhead, bright and warm towards the sun, pale where it is thickest.
    let warm = told.light.rgb / max(told.light.g, 1e-3);
    let haze = told.horizon.rgb * mix(vec3<f32>(1.0), warm, 0.18 + 0.82 * pow(cosine, 3.0)) * (1.0 + 0.9 * pow(cosine, 6.0));
    var color = mix(told.zenith.rgb, haze, exp(-up * 5.6));
    color += told.light.rgb * (0.050 * pow(cosine, 24.0) + 0.30 * pow(cosine, 420.0));

    let overhead = told.zenith.rgb * 0.60 + told.horizon.rgb * 0.24;
    if d.y > -0.02 {
        var layer: Layer;
        layer.low = told.layer.x;
        layer.high = told.layer.y;
        layer.cover = told.sun.w;
        layer.thick = 0.042;
        layer.size = 1.0;
        layer.looks = LOOKS;
        let from_ = reaches(d, layer.low);
        let to = reaches(d, layer.high);
        let c = through(d, from_, to, layer, overhead, told.horizon.rgb * 0.30, jitter);
        // Where the two layers end, there is only haze.
        let hazed = max(1.0 - exp(-c.far / 19000.0), 1.0 - smoothstep(0.0, 0.055, d.y));
        color = color * c.clear + mix(c.light, haze * (1.0 - c.clear), hazed);
    }
    if d.y < 0.0 {
        var below = haze;
        if told.light.w > 0.0 {
            var layer: Layer;
            layer.high = -told.light.w;
            layer.low = layer.high - 330.0;
            layer.cover = 0.80;
            layer.thick = 0.050;
            // A whole share of the noise's round, for the wind to come round with it.
            layer.size = 0.25;
            layer.looks = LOOKS_BELOW;
            let from_ = reaches(d, layer.high);
            // So flat a ray never comes to its foot.
            let foot = reaches(d, layer.low);
            let to = select(foot, 1e6, foot < 0.0);
            if from_ > 0.0 && from_ < 60000.0 {
                let c = through(d, from_, to, layer, overhead, told.zenith.rgb * 0.35, jitter);
                let hazed = max(1.0 - exp(-c.far / 2400.0), smoothstep(-0.075, -0.028, d.y));
                below = mix(c.light + (told.zenith.rgb * 0.40 + told.horizon.rgb * 0.16) * c.clear, haze, hazed);
            }
        }
        color = mix(color, below, 1.0 - smoothstep(-0.02, 0.0, d.y));
    }
    return color;
}

// The direction of a texel of a face, the world's axes: the cubemap's own z runs the other way.
fn direction(face: u32, uv: vec2<f32>) -> vec3<f32> {
    let u = uv.x;
    let v = -uv.y;
    var d: vec3<f32>;
    switch face {
        case 0u: { d = vec3<f32>(1.0, v, -u); }
        case 1u: { d = vec3<f32>(-1.0, v, u); }
        case 2u: { d = vec3<f32>(u, 1.0, -v); }
        case 3u: { d = vec3<f32>(u, -1.0, v); }
        case 4u: { d = vec3<f32>(u, v, 1.0); }
        default: { d = vec3<f32>(-u, v, -1.0); }
    }
    return normalize(d * vec3<f32>(1.0, 1.0, -1.0));
}

@compute @workgroup_size(8, 8, 1)
fn make_sky(@builtin(global_invocation_id) id: vec3<u32>) {
    for (var k = 0u; k < told.step.x; k++) {
        let at = id.xy * 8u + told.texels[k].xy;
        let uv = (vec2<f32>(at) + 0.5) / f32(told.step.y) * 2.0 - 1.0;
        let jitter = fract(52.9829189 * fract(dot(vec2<f32>(at), vec2<f32>(0.06711056, 0.00583715))));
        textureStore(sky, at, id.z, vec4<f32>(seen(direction(id.z, uv), jitter), 1.0));
    }
}
