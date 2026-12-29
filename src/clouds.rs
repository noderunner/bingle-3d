//! Clouds (`[sky.clouds]` in an environment's file): a sky that is made as it is seen, with clouds in it that
//! have a body. They drift and change, the sun lights them from its side and they shade themselves; and below a
//! place that stands high, a sea of them lies all round.
//!
//! **What they cost.** A ray through a cloud is some sixty looks into it, and as many towards the sun: far too
//! much for each of a headset's millions of pixels, ninety times a second. But a cloud is so far off that both
//! eyes see the same of it, and so slow that it hardly moves in a second. So the sky is a cubemap, which a
//! compute shader (`clouds/clouds.wesl`) makes over a little at a time: each frame one texel of every square of
//! eight by eight, the whole of it in 64 frames, in an order that never lets the eye find an edge. Bevy draws
//! it behind everything as it draws any backdrop, in one look for each pixel; and the pond gives it back
//! (`pond.rs`).
//!
//! What a cloud's shape is made from is a block of noise, made once by the same shader. Neither is made until a
//! place with clouds is chosen, and in any other nothing is done.

use bevy::asset::RenderAssetUsages;
use bevy::asset::io::embedded::EmbeddedAssetRegistry;
use bevy::core_pipeline::schedule::camera_driver;
use bevy::image::{ImageAddressMode, ImageFilterMode, ImageSampler, ImageSamplerDescriptor};
use bevy::prelude::*;
use bevy::render::extract_resource::{ExtractResource, ExtractResourcePlugin};
use bevy::render::render_asset::RenderAssets;
use bevy::render::render_resource::binding_types::{
    sampler, texture_3d, texture_storage_2d_array, texture_storage_3d, uniform_buffer,
};
use bevy::render::render_resource::{
    BindGroup, BindGroupEntries, BindGroupLayoutDescriptor, BindGroupLayoutEntries,
    CachedComputePipelineId, ComputePassDescriptor, ComputePipelineDescriptor, Extent3d,
    PipelineCache, SamplerBindingType, ShaderStages, ShaderType, StorageTextureAccess,
    TextureDimension, TextureFormat, TextureSampleType, TextureUsages, TextureViewDescriptor,
    TextureViewDimension, UniformBuffer,
};
use bevy::render::renderer::{RenderContext, RenderDevice, RenderGraph, RenderQueue};
use bevy::render::texture::GpuImage;
use bevy::render::{Render, RenderApp, RenderStartup, RenderSystems};
use serde::Deserialize;

use crate::environment::{Chosen, Environment, Environments};

/// Where the shader is loaded from: compiled in, as every file the scene uses is.
const SHADER: &str = "shaders/sky_clouds.wesl";

/// How many texels a face of the sky has across, and the block of noise: multiples of 64, and of 4.
const SIZE: u32 = 1024;
const NOISE: u32 = 128;
/// The sky is made in squares of this many texels across, one of each a frame.
const SQUARE: u32 = 8;
/// While it is new, this many of each: all of it in eight frames, behind the loading screen.
const AT_FIRST: u32 = 8;
/// How many metres the noise takes to come round again: the wind's way is kept to less than this, so that no
/// hour of it loses the fraction.
const ROUND: f64 = 36_000.0;

/// The sky and its clouds, as a place's file says them. Colors are sRGB.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CloudsLook {
    /// How much of the sky they cover (0 to 1).
    pub cover: f32,
    /// How high their feet and their heads are, in metres over the table.
    pub base: f32,
    pub top: f32,
    /// Where the wind takes them (x, z), in metres a second.
    pub wind: [f32; 2],
    /// How far below the table a sea of cloud lies, in metres: none, and there is only haze.
    pub sea: Option<f32>,
    /// The clear sky overhead, and down where it meets the haze.
    pub zenith: [f32; 3],
    pub horizon: [f32; 3],
}

impl CloudsLook {
    /// What is wrong with it.
    pub fn problems(&self) -> Vec<String> {
        let mut out = Vec::new();
        if !(0.0..=1.0).contains(&self.cover) {
            out.push("the clouds: they cover 0 to 1 of the sky".into());
        }
        if !(self.base > 0.0 && self.top > self.base) {
            out.push(
                "the clouds: their heads are over their feet, and those over the table".into(),
            );
        }
        if self.sea.is_some_and(|deep| deep <= 0.0) {
            out.push("the clouds: their sea is below the table".into());
        }
        out
    }
}

/// What the shader is told, lengths in metres, colors linear and in the units of the sky's cubemaps.
#[derive(ShaderType, Debug, Clone, Copy, Default, PartialEq)]
pub struct CloudsTold {
    /// Where the sun is, and how much of the sky is covered.
    sun: Vec4,
    /// Its light, and how far down the sea is (0: none).
    light: Vec4,
    zenith: Vec4,
    horizon: Vec4,
    /// Their feet and their heads, and how far the wind has taken them (x, z).
    layer: Vec4,
    /// How many texels of each square are made now, how large a face is, and how long the clouds have been
    /// changing, in tenths of a second.
    step: UVec4,
    /// Which those are (x, y).
    texels: [UVec4; AT_FIRST as usize],
}

impl CloudsTold {
    fn of(env: &Environment, look: &CloudsLook, seconds: f64) -> CloudsTold {
        let linear = |[r, g, b]: [f32; 3]| Color::srgb(r, g, b).to_linear().to_vec3();
        let from = Vec3::from_array(env.sun.from).normalize_or(Vec3::Y);
        let lit = env.sun.illuminance / env.sky.backdrop_brightness.max(1.0);
        let gone = look
            .wind
            .map(|w| (f64::from(w) * seconds).rem_euclid(ROUND) as f32);
        CloudsTold {
            sun: from.extend(look.cover),
            light: (linear(env.sun.color.unwrap_or([1.0; 3])) * lit)
                .extend(look.sea.unwrap_or_default()),
            zenith: linear(look.zenith).extend(0.0),
            horizon: linear(look.horizon).extend(0.0),
            layer: Vec4::new(look.base, look.top, gone[0], gone[1]),
            step: UVec4::new(0, SIZE, (seconds * 10.0) as u32, 0),
            texels: default(),
        }
    }
}

/// The sky with clouds, for whoever draws it.
#[derive(Resource, Clone, Default, ExtractResource)]
#[extract_app(RenderApp)]
pub struct Clouds {
    /// The cubemap and the noise, from when a place first asked for them.
    made: Option<[Handle<Image>; 2]>,
    /// What is in the sky now; none in a place that has no clouds.
    told: Option<CloudsTold>,
}

impl Clouds {
    /// The sky's cubemap: made when it is first asked for.
    pub fn map(&mut self, images: &mut Assets<Image>) -> Handle<Image> {
        let [map, _] = self
            .made
            .get_or_insert_with(|| [images.add(blank_sky()), images.add(blank_noise())]);
        map.clone()
    }
}

fn blank(size: Extent3d, dimension: TextureDimension, format: TextureFormat) -> Image {
    // The processor never has its texels: only the card.
    let mut image = Image::new_uninit(size, dimension, format, RenderAssetUsages::RENDER_WORLD);
    image.data = None;
    image.texture_descriptor.usage =
        TextureUsages::TEXTURE_BINDING | TextureUsages::STORAGE_BINDING;
    image
}

fn blank_sky() -> Image {
    let size = Extent3d {
        width: SIZE,
        height: SIZE,
        depth_or_array_layers: 6,
    };
    let mut image = blank(size, TextureDimension::D2, TextureFormat::Rgba16Float);
    image.texture_view_descriptor = Some(TextureViewDescriptor {
        dimension: Some(TextureViewDimension::Cube),
        ..default()
    });
    image.sampler = ImageSampler::linear();
    image
}

fn blank_noise() -> Image {
    let size = Extent3d {
        width: NOISE,
        height: NOISE,
        depth_or_array_layers: NOISE,
    };
    let mut image = blank(size, TextureDimension::D3, TextureFormat::Rgba8Unorm);
    image.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: ImageAddressMode::Repeat,
        address_mode_v: ImageAddressMode::Repeat,
        address_mode_w: ImageAddressMode::Repeat,
        mag_filter: ImageFilterMode::Linear,
        min_filter: ImageFilterMode::Linear,
        ..default()
    });
    image
}

/// Says what is in the sky now.
fn blow(time: Res<Time>, chosen: Res<Chosen>, all: Res<Environments>, mut clouds: ResMut<Clouds>) {
    let told = all.chosen(&chosen).and_then(|env| {
        let look = env.sky.clouds.as_ref()?;
        Some(CloudsTold::of(env, look, time.elapsed_secs_f64()))
    });
    if clouds.told.is_some() || told.is_some() {
        clouds.told = told;
    }
}

/// Which texel of each square of eight by eight is the `n`th made: each as far as may be from the last few.
fn nth(n: u32) -> UVec2 {
    let mut at = UVec2::ZERO;
    // The bits of `n`, two at a time, the lowest the widest step.
    for bit in 0..3 {
        let two = (n >> (2 * bit)) & 3;
        let step = (SQUARE / 2) >> bit;
        at += UVec2::new((two ^ (two >> 1)) & 1, two >> 1) * step;
    }
    at
}

pub struct CloudsPlugin;

impl Plugin for CloudsPlugin {
    fn build(&self, app: &mut App) {
        app.world_mut()
            .resource_mut::<EmbeddedAssetRegistry>()
            .insert_asset(
                std::path::PathBuf::new(),
                std::path::Path::new(SHADER),
                include_bytes!("clouds/clouds.wesl").as_slice(),
            );
        app.init_resource::<Clouds>()
            .add_plugins(ExtractResourcePlugin::<Clouds>::default())
            .add_systems(Update, blow);
        if let Some(render) = app.get_sub_app_mut(RenderApp) {
            render
                .add_systems(RenderStartup, queue)
                .add_systems(Render, ready.in_set(RenderSystems::PrepareBindGroups))
                .add_systems(RenderGraph, make.before(camera_driver));
        }
    }
}

/// The two passes, in the render world.
#[derive(Resource)]
struct Passes {
    noise_layout: BindGroupLayoutDescriptor,
    sky_layout: BindGroupLayoutDescriptor,
    noise: CachedComputePipelineId,
    sky: CachedComputePipelineId,
    told: UniformBuffer<CloudsTold>,
    /// This frame's, while there are clouds to make.
    bound: Option<[BindGroup; 2]>,
    /// Whether the noise has been made, and how many of a square's texels ever were.
    has_noise: bool,
    done: u32,
}

fn queue(mut commands: Commands, cache: Res<PipelineCache>, server: Res<AssetServer>) {
    let noise_layout = BindGroupLayoutDescriptor::new(
        "clouds_noise_layout",
        &BindGroupLayoutEntries::with_indices(
            ShaderStages::COMPUTE,
            ((
                4,
                texture_storage_3d(TextureFormat::Rgba8Unorm, StorageTextureAccess::WriteOnly),
            ),),
        ),
    );
    let sky_layout = BindGroupLayoutDescriptor::new(
        "clouds_sky_layout",
        &BindGroupLayoutEntries::with_indices(
            ShaderStages::COMPUTE,
            (
                (0, uniform_buffer::<CloudsTold>(false)),
                (1, texture_3d(TextureSampleType::Float { filterable: true })),
                (2, sampler(SamplerBindingType::Filtering)),
                (
                    3,
                    texture_storage_2d_array(
                        TextureFormat::Rgba16Float,
                        StorageTextureAccess::WriteOnly,
                    ),
                ),
            ),
        ),
    );
    let shader = server.load(crate::assets::path(SHADER));
    let pass = |label: &'static str, layout: &BindGroupLayoutDescriptor, entry: &'static str| {
        cache.queue_compute_pipeline(ComputePipelineDescriptor {
            label: Some(label.into()),
            layout: vec![layout.clone()],
            shader: shader.clone(),
            entry_point: Some(entry.into()),
            ..default()
        })
    };
    let noise = pass("clouds_noise", &noise_layout, "make_noise");
    let sky = pass("clouds_sky", &sky_layout, "make_sky");
    commands.insert_resource(Passes {
        noise_layout,
        sky_layout,
        noise,
        sky,
        told: UniformBuffer::default(),
        bound: None,
        has_noise: false,
        done: 0,
    });
}

/// Tells the card what this frame's part of the sky is.
fn ready(
    passes: Option<ResMut<Passes>>,
    clouds: Option<Res<Clouds>>,
    images: Res<RenderAssets<GpuImage>>,
    cache: Res<PipelineCache>,
    device: Res<RenderDevice>,
    render_queue: Res<RenderQueue>,
) {
    let Some(mut passes) = passes else {
        return;
    };
    let passes = &mut *passes;
    passes.bound = None;
    let Some((mut told, [map, noise])) = clouds
        .as_ref()
        .and_then(|c| Some((c.told?, c.made.as_ref()?)))
    else {
        // Another place, without: when this one is come back to, its sky is made anew.
        passes.done = 0;
        return;
    };
    let (Some(map), Some(noise)) = (images.get(map), images.get(noise)) else {
        return;
    };
    let new = passes.done < SQUARE * SQUARE;
    told.step.x = if new { AT_FIRST } else { 1 };
    for (n, texel) in (passes.done..).zip(&mut told.texels) {
        *texel = nth(n % (SQUARE * SQUARE)).extend(0).extend(0);
    }
    passes.told.set(told);
    passes.told.write_buffer(&device, &render_queue);
    let Some(uniform) = passes.told.binding() else {
        return;
    };
    let faces = map.texture.create_view(&TextureViewDescriptor {
        label: Some("clouds_faces"),
        dimension: Some(TextureViewDimension::D2Array),
        usage: Some(TextureUsages::STORAGE_BINDING),
        ..default()
    });
    passes.bound = Some([
        device.create_bind_group(
            "clouds_noise",
            &cache.get_bind_group_layout(&passes.noise_layout),
            &BindGroupEntries::with_indices(((4, &noise.texture_view),)),
        ),
        device.create_bind_group(
            "clouds_sky",
            &cache.get_bind_group_layout(&passes.sky_layout),
            &BindGroupEntries::with_indices((
                (0, uniform),
                (1, &noise.texture_view),
                (2, &noise.sampler),
                (3, &faces),
            )),
        ),
    ]);
}

/// Makes this frame's part of it, before any camera draws.
fn make(passes: Option<ResMut<Passes>>, cache: Res<PipelineCache>, mut ctx: RenderContext) {
    let Some(mut passes) = passes else {
        return;
    };
    let Some([noise, sky]) = passes.bound.clone() else {
        return;
    };
    let (Some(makes_noise), Some(makes_sky)) = (
        cache.get_compute_pipeline(passes.noise),
        cache.get_compute_pipeline(passes.sky),
    ) else {
        return;
    };
    let diagnostics = ctx.diagnostic_recorder();
    let diagnostics = diagnostics.as_deref();
    let span = {
        use bevy::render::diagnostic::RecordDiagnostics;
        diagnostics.time_span(ctx.command_encoder(), "clouds")
    };
    {
        let mut pass = ctx
            .command_encoder()
            .begin_compute_pass(&ComputePassDescriptor {
                label: Some("clouds"),
                timestamp_writes: None,
            });
        if !passes.has_noise {
            pass.set_pipeline(makes_noise);
            pass.set_bind_group(0, &noise, &[]);
            pass.dispatch_workgroups(NOISE / 4, NOISE / 4, NOISE / 4);
            passes.has_noise = true;
        }
        let across = SIZE / SQUARE / 8;
        pass.set_pipeline(makes_sky);
        pass.set_bind_group(0, &sky, &[]);
        pass.dispatch_workgroups(across, across, 6);
    }
    span.end(ctx.command_encoder());
    let all = SQUARE * SQUARE;
    passes.done = if passes.done < all {
        passes.done + AT_FIRST
    } else {
        // Past the first round it is only counted round and round.
        all + (passes.done + 1 - all) % all
    };
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn every_texel_of_a_square_is_made_once_in_a_round() {
        let all: HashSet<UVec2> = (0..SQUARE * SQUARE).map(nth).collect();
        assert_eq!(all.len() as u32, SQUARE * SQUARE);
        assert!(all.iter().all(|at| at.max_element() < SQUARE));
    }

    /// So that a cloud that moves meanwhile is a little unsharp all over, and nowhere cut in two.
    #[test]
    fn the_first_few_texels_of_a_square_are_spread_all_over_it() {
        for (many, apart) in [(4, 4), (16, 2)] {
            let blocks: HashSet<UVec2> = (0..many).map(|n| nth(n) / apart).collect();
            assert_eq!(blocks.len() as u32, many, "one in each block of {apart}");
        }
    }

    #[test]
    fn the_sky_is_made_in_whole_squares() {
        assert_eq!(SIZE % (SQUARE * 8), 0);
        assert_eq!(NOISE % 4, 0);
        assert_eq!(SQUARE * SQUARE % AT_FIRST, 0);
    }

    #[test]
    fn hours_of_wind_are_no_further_than_the_noise_goes_round() {
        let all = Environments::built_in();
        let garden = all.get("garden").unwrap();
        let look = garden.sky.clouds.as_ref().expect("clouds over the garden");
        let told = CloudsTold::of(garden, look, 100.0 * 3600.0);
        assert!((0.0..ROUND as f32).contains(&told.layer.z));
        assert!((0.0..ROUND as f32).contains(&told.layer.w));
    }
}
