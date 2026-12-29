//! Textures with mipmaps. Bevy reads a PNG or a JPEG as a single level, and a board's grain seen
//! from across the table, or at a slant, then shimmers. Each of our textures (an `embedded://`
//! file under `textures/`) gets its smaller levels made here as it is read (`Loader`), and a sampler
//! that filters between them and across them at a slant.
//!
//! A color texture (`…_albedo`) is averaged in linear light, as the GPU reads it; the others
//! (normals, roughness) as stored.

use std::sync::LazyLock;

use bevy::asset::io::Reader;
use bevy::asset::{AssetLoader, AssetPath, LoadContext};
use bevy::image::{
    CompressedImageFormats, ImageAddressMode, ImageFilterMode, ImageLoader, ImageLoaderError,
    ImageLoaderSettings, ImageSampler, ImageSamplerDescriptor,
};
use bevy::prelude::*;
use bevy::render::render_resource::TextureFormat;

use crate::assets;

pub struct TexturesPlugin;

impl Plugin for TexturesPlugin {
    fn build(&self, app: &mut App) {
        // After Bevy's own (its plugins come first), so an image in one of these formats is this
        // one's: the last to be registered for an extension is asked.
        app.register_asset_loader(Loader(ImageLoader::new(CompressedImageFormats::NONE)));
    }
}

/// Loads one of our textures: in sRGB if it is a color, as data if not.
pub fn load(server: &AssetServer, file: &str) -> Handle<Image> {
    let srgb = is_color(file);
    server
        .load_builder()
        .with_settings(move |s: &mut ImageLoaderSettings| s.is_srgb = srgb)
        .load(assets::path(file))
}

/// Whether a texture holds colors (in sRGB), by our naming, rather than data.
pub fn is_color(file: &str) -> bool {
    file.rsplit('/')
        .next()
        .and_then(|name| name.rsplit_once('.'))
        .is_some_and(|(stem, _)| stem.ends_with("_albedo"))
}

/// Reads an image as Bevy does, and gives one of ours its mipmaps and its sampler before it is
/// handed on: on the thread that reads it, so a large one holds up no frame.
#[derive(TypePath)]
struct Loader(ImageLoader);

impl AssetLoader for Loader {
    type Asset = Image;
    type Settings = ImageLoaderSettings;
    type Error = ImageLoaderError;

    async fn load(
        &self,
        reader: &mut dyn Reader,
        settings: &ImageLoaderSettings,
        context: &mut LoadContext<'_>,
    ) -> Result<Image, ImageLoaderError> {
        let mut image = self.0.load(reader, settings, context).await?;
        if is_ours(context.path()) {
            add_mipmaps(&mut image);
        }
        debug!("read {}", context.path());
        Ok(image)
    }

    fn extensions(&self) -> &[&str] {
        &["png", "jpg", "jpeg"]
    }
}

/// Gives an image of one level its smaller ones, and a sampler that filters between them. One in
/// a format other than ours, or in layers, stays as it is.
fn add_mipmaps(image: &mut Image) {
    let format = image.texture_descriptor.format;
    let size = image.texture_descriptor.size;
    if image.texture_descriptor.mip_level_count > 1
        || !matches!(
            format,
            TextureFormat::Rgba8Unorm | TextureFormat::Rgba8UnormSrgb
        )
        || size.depth_or_array_layers != 1
    {
        return;
    }
    let Some(data) = image.data.as_deref() else {
        return;
    };
    let (data, levels) = mip_chain(
        data,
        size.width,
        size.height,
        format == TextureFormat::Rgba8UnormSrgb,
    );
    image.data = Some(data);
    image.texture_descriptor.mip_level_count = levels;
    image.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: ImageAddressMode::Repeat,
        address_mode_v: ImageAddressMode::Repeat,
        mag_filter: ImageFilterMode::Linear,
        min_filter: ImageFilterMode::Linear,
        mipmap_filter: ImageFilterMode::Linear,
        anisotropy_clamp: 16,
        ..default()
    });
}

fn is_ours(path: &AssetPath) -> bool {
    path.source().as_str() == Some(bevy::asset::io::embedded::EMBEDDED)
        && path.path().starts_with("textures")
}

/// How finely linear light is told apart between sRGB and back (`mip_chain`): no two of the
/// 256 values sRGB has are one in it.
const STEPS: usize = 1 << 14;

/// sRGB's 256 values in linear light, of [`STEPS`], and the way back.
struct Light {
    linear: [u16; 256],
    srgb: Vec<u8>,
}

static LIGHT: LazyLock<Light> = LazyLock::new(|| {
    let top = (STEPS - 1) as f32;
    let linear = std::array::from_fn(|v| {
        let c = v as f32 / 255.0;
        let c = if c <= 0.04045 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        };
        (c * top).round() as u16
    });
    let srgb = (0..STEPS)
        .map(|i| {
            let c = i as f32 / top;
            let e = if c <= 0.003_130_8 {
                c * 12.92
            } else {
                1.055 * c.powf(1.0 / 2.4) - 0.055
            };
            (e * 255.0).round() as u8
        })
        .collect();
    Light { linear, srgb }
});

/// An RGBA8 image and every smaller level after it, each half the size of the one before (and
/// at least 1) down to 1×1, each texel the average of the two by two above it. With `srgb`, the
/// average is taken in linear light and alpha as it is. Returns the data and the level count.
pub fn mip_chain(rgba: &[u8], width: u32, height: u32, srgb: bool) -> (Vec<u8>, u32) {
    let light = &*LIGHT;
    let plain = |[a, b, c, d]: [u8; 4]| {
        ((u32::from(a) + u32::from(b) + u32::from(c) + u32::from(d) + 2) / 4) as u8
    };
    let lit = |four: [u8; 4]| {
        let sum: u32 = four
            .iter()
            .map(|&v| u32::from(light.linear[usize::from(v)]))
            .sum();
        light.srgb[((sum + 2) / 4) as usize]
    };
    // All the smaller levels together are a third of the first, and a few texels.
    let mut out = Vec::with_capacity(rgba.len() * 4 / 3 + 256);
    out.extend_from_slice(rgba);
    let (mut w, mut h) = (width as usize, height as usize);
    let mut start = 0;
    let mut levels = 1;
    while w > 1 || h > 1 {
        let (nw, nh) = ((w / 2).max(1), (h / 2).max(1));
        let end = out.len();
        out.resize(end + nw * nh * 4, 0);
        let (above, next) = out.split_at_mut(end);
        let above = &above[start..];
        // The texel to the right, where there is one.
        let right = if w > 1 { 4 } else { 0 };
        for (y, row) in next.chunks_exact_mut(nw * 4).enumerate() {
            let y1 = (y * 2 + 1).min(h - 1);
            let top = &above[y * 2 * w * 4..][..w * 4];
            let low = &above[y1 * w * 4..][..w * 4];
            for (x, texel) in row.as_chunks_mut::<4>().0.iter_mut().enumerate() {
                let a = &top[x * 8..][..right + 4];
                let b = &low[x * 8..][..right + 4];
                for (c, value) in texel.iter_mut().enumerate() {
                    let four = [a[c], a[right + c], b[c], b[right + c]];
                    *value = if srgb && c < 3 {
                        lit(four)
                    } else {
                        plain(four)
                    };
                }
            }
        }
        start = end;
        w = nw;
        h = nh;
        levels += 1;
    }
    (out, levels)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_level_down_to_one_texel() {
        let image: Vec<u8> = (0..8 * 4 * 4).map(|i| i as u8).collect();
        let (data, levels) = mip_chain(&image, 8, 4, false);
        // 8×4, 4×2, 2×1, 1×1.
        assert_eq!(levels, 4);
        assert_eq!(data.len(), (32 + 8 + 2 + 1) * 4);
        assert_eq!(
            &data[..image.len()],
            &image[..],
            "the first level as it was"
        );
    }

    #[test]
    fn a_level_is_the_average_of_the_one_above() {
        // A 2×2 of black and white: grey, as data, and lighter in sRGB, where the eye's
        // half-way is not the number half-way.
        let image = [
            0, 0, 0, 255, 255, 255, 255, 255, 0, 0, 0, 255, 255, 255, 255, 255,
        ];
        let (data, _) = mip_chain(&image, 2, 2, false);
        assert_eq!(&data[16..], &[128, 128, 128, 255]);
        let (data, _) = mip_chain(&image, 2, 2, true);
        assert_eq!(&data[16..], &[188, 188, 188, 255]);
    }

    #[test]
    fn an_odd_size_keeps_its_last_row_and_column() {
        let image = vec![200u8; 3 * 3 * 4];
        let (data, levels) = mip_chain(&image, 3, 3, true);
        assert_eq!(levels, 2);
        assert_eq!(&data[36..], &[200, 200, 200, 200]);
    }

    /// Bevy's loader is there too, as in the client, and ours is the one asked.
    #[test]
    fn a_texture_of_ours_has_its_mipmaps_when_it_has_loaded() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default()))
            .init_asset::<Image>()
            .register_asset_loader(ImageLoader::new(CompressedImageFormats::NONE))
            .add_plugins(TexturesPlugin);
        crate::assets::AssetsPlugin { private_dir: None }.build(&mut app);
        let handle: Handle<Image> = load(
            app.world().resource::<AssetServer>(),
            "textures/stone/slate_albedo.jpg",
        );
        let started = std::time::Instant::now();
        while !app.world().resource::<Assets<Image>>().contains(&handle) {
            assert!(started.elapsed().as_secs() < 60, "it never loaded");
            app.update();
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        let images = app.world().resource::<Assets<Image>>();
        let image = images.get(&handle).unwrap();
        let size = image.texture_descriptor.size;
        let levels = size.width.max(size.height).ilog2() + 1;
        assert!(levels > 1);
        assert_eq!(image.texture_descriptor.mip_level_count, levels);
        assert_eq!(
            image.texture_descriptor.format,
            TextureFormat::Rgba8UnormSrgb
        );
        let ImageSampler::Descriptor(sampler) = &image.sampler else {
            panic!("a sampler of its own");
        };
        assert_eq!(sampler.address_mode_u, ImageAddressMode::Repeat);
    }

    #[test]
    fn every_color_comes_back_from_linear_light_as_it_was() {
        for v in 0..=255u8 {
            let (data, _) = mip_chain(&[v; 16], 2, 2, true);
            assert_eq!(data[16..], [v; 4]);
        }
    }

    #[test]
    fn color_textures_are_known_by_name() {
        assert!(is_color("textures/wood/teak_albedo.jpg"));
        assert!(!is_color("textures/wood/teak_normal.jpg"));
        assert!(!is_color("textures/wood/teak_arm.jpg"));
        assert!(!is_color("albedo"));
    }
}
