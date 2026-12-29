//! Generic defaults for how things look, for any game (Bingle's ADR 0124): the server says what
//! things are, and this client decides how they look. A per-game appearance (`appearance.rs`)
//! may improve on them; no game needs one.
//!
//! Every board is a slab of wood and every piece a stone in its seat's color. Where the board
//! stands (a felt-covered table, a garden) is an environment's (`environment.rs`).

use bevy::math::Affine2;

use bevy::prelude::*;
use serde::Deserialize;

use crate::{assets, textures};

/// A wood: scanned textures made by the asset pipeline (`assets-src/blender/woods.py`), as
/// `textures/wood/<name>_{albedo,normal,arm}.jpg`, the size in metres one copy of them covers, and
/// its finish: the color (sRGB) oil gives the raw veneer that was scanned, deeper and warmer.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Wood {
    pub name: &'static str,
    pub metres: f32,
    pub finish: [f32; 3],
}

pub const WOODS: [Wood; 5] = [
    // Boards: golden teak, dark walnut, warm cherry (`BOARD_WOODS`).
    Wood {
        name: "teak",
        metres: 1.0,
        finish: [1.0, 0.93, 0.84],
    },
    Wood {
        name: "walnut",
        metres: 1.0,
        finish: [0.58, 0.44, 0.35],
    },
    Wood {
        name: "cherry",
        metres: 1.0,
        finish: [0.78, 0.55, 0.46],
    },
    // Pale.
    Wood {
        name: "maple",
        metres: 1.0,
        finish: [1.0, 1.0, 1.0],
    },
    // Not a wood: the table's felt, made and mapped the same way.
    Wood {
        name: "felt",
        metres: 0.285,
        finish: [1.0, 1.0, 1.0],
    },
];

/// The woods a board may be made of, the first by default.
pub const BOARD_WOODS: [&str; 3] = ["teak", "walnut", "cherry"];

/// The wood a material names as `board`: whichever the board is made of.
pub const BOARD: &str = "board";

/// The wood a material names as `contrast`: one that stands out against the board's, as an
/// inlay of another wood does (`contrasting`).
pub const CONTRAST: &str = "contrast";

/// The wood that stands out against a board of `board_wood`: the dark walnut against the
/// lighter woods, and golden teak against walnut.
pub fn contrasting(board_wood: &str) -> &'static str {
    match board_wood {
        "walnut" => "teak",
        _ => "walnut",
    }
}

/// How much finer the grain's relief (its normal map) is than its color: the pores and the
/// small ripples a close look sees, laid over the figure without stretching a single photograph.
/// Not a whole number, so the two never line up.
pub const DETAIL: f32 = 3.17;

pub fn wood(name: &str) -> Option<Wood> {
    WOODS.iter().copied().find(|w| w.name == name)
}

/// A material as data: generic looks are written as these, and appearance files hold them.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MaterialSpec {
    /// A color texture, by its path under `assets/`.
    pub albedo: Option<String>,
    /// With a texture of its own: its relief, and its ambient occlusion, roughness and metalness
    /// in red, green and blue, as a wood has them. All from the mesh's own texture coordinates.
    pub normal: Option<String>,
    pub arm: Option<String>,
    /// The size in metres one copy of the textures covers, on a mesh whose texture coordinates
    /// are in metres (a floor, a wall); without it they are used as the mesh has them.
    pub metres: Option<f32>,
    /// One of `WOODS`, `board` for the board's own, or `contrast` for one that stands out
    /// against it: its color, normals and roughness, mapped by position on the table, so a
    /// mesh using it needs texture coordinates in metres (`world_uvs`).
    pub wood: Option<String>,
    /// Multiplies the color (sRGB), as a stain does; the whole color when there is no texture.
    pub tint: Option<[f32; 3]>,
    /// Perceptual roughness; with a wood, it scales the wood's own.
    pub roughness: Option<f32>,
    /// Bevy's reflectance: 0.5 is most things; less for a surface that reflects little.
    pub reflectance: Option<f32>,
    /// How much of it is metal (0 to 1): a metal has no color but what it reflects, tinted its
    /// own, so a polished one shows the room. Not for one with `arm`, whose texture says.
    pub metallic: Option<f32>,
    /// A clear coat over it: how much, and how rough. Polish.
    pub clearcoat: Option<f32>,
    pub clearcoat_roughness: Option<f32>,
    /// How much light passes through it to the other side, as through a shell (0 to 1).
    pub translucency: Option<f32>,
    /// Light of its own, as a lit cell's: linear RGB added to what the camera sees (Bevy does not
    /// scale an emissive color by the exposure), so 1 is about white.
    pub glow: Option<[f32; 3]>,
    /// Cut out by its color texture's alpha: what is below this is not there (a leaf's outline
    /// on a card). Seen from both sides.
    pub cutout: Option<f32>,
    /// See-through all over, as water is: how much of it is seen (0 to 1).
    pub opacity: Option<f32>,
    /// What it reflects is tinted this (sRGB): a pond among trees gives back their dark green,
    /// where the sky's light alone would make it a white sheet.
    pub reflects: Option<[f32; 3]>,
    /// How light falls on it, when not as on anything else: `toon`, flat as a cel is inked (the
    /// sun's light on it in a few hard bands, its shadows and the room's light still on it, and
    /// no shine: `toon.rs`), or `unlit`, exactly its color whatever the light (and so as if
    /// pasted on, since no shadow falls on it either), or `flame`, a flame that burns: its
    /// `tint` the dark body of it and its `glow` the light licking up it, on a mesh made to be
    /// one (`flame.rs`), or (format 91) `engine`, a machine's heart at work: its `glow` the light in
    /// it and its `tint` the metal and the glass round that, on a mesh made to be one (`engine.rs`), or
    /// (format 97) `rift`, a hole torn in the air and what is behind it: its `glow` the light along
    /// its edge and its `tint` the dark it opens on, on a mesh made to be one (`rift.rs`).
    pub shading: Option<Shading>,
    /// A toon material's bands of light (`toon::BANDS_LEAST` to `BANDS_MOST`; `BANDS` when it
    /// does not say), and how much of the sun's light the darkest has (0 to 1; `SHADE`).
    pub bands: Option<u32>,
    pub shade: Option<f32>,
    /// Water that moves: a picture (by its path under `assets/`, over the mesh's own texture
    /// coordinates, as its color texture lies) of where: in red how near a shore it is, white
    /// there fading to black as far out as the crests reach, in green how much of it is water,
    /// and in blue how open that is, black at a shore (`waves.rs`). Not with `shading`.
    pub waves: Option<String>,
    /// (format 88) A window on outer space, whatever else it says: clouds, stars and worlds behind
    /// what is drawn in it (`space.rs`). Not with `shading`, `waves` or `opacity`.
    pub space: Option<crate::space::SpaceLook>,
    /// (format 107) A light wind that blows over it now and then (`wind.rs`). Not with `shading`, `waves`,
    /// `space` or `opacity`.
    pub wind: Option<crate::wind::WindLook>,
}

/// How light falls on a material (`MaterialSpec::shading`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Shading {
    Toon,
    Unlit,
    Flame,
    Engine,
    Rift,
}

impl MaterialSpec {
    /// What is wrong with it, if anything: a texture or wood the client does not have.
    pub fn problems(&self) -> Vec<String> {
        let mut out = Vec::new();
        for file in [&self.albedo, &self.normal, &self.arm, &self.waves]
            .into_iter()
            .flatten()
        {
            if !assets::exists(file) {
                out.push(format!("no texture {file}"));
            }
        }
        if self.wood.is_some() && (self.normal.is_some() || self.arm.is_some()) {
            out.push("a wood has its own relief and roughness".into());
        }
        if let Some(name) = &self.wood
            && name != BOARD
            && name != CONTRAST
            && wood(name).is_none()
        {
            out.push(format!("no wood {name}"));
        }
        if self.albedo.is_some() && self.wood.is_some() {
            out.push("both a texture and a wood".into());
        }
        let toon = self.shading == Some(Shading::Toon);
        if let Some(bands) = self.bands {
            if !toon {
                out.push("bands, but not shading = \"toon\"".into());
            } else if !(crate::toon::BANDS_LEAST..=crate::toon::BANDS_MOST).contains(&bands) {
                out.push(format!(
                    "{bands} bands: from {} to {}",
                    crate::toon::BANDS_LEAST,
                    crate::toon::BANDS_MOST
                ));
            }
        }
        if let Some(shade) = self.shade {
            if !toon {
                out.push("shade, but not shading = \"toon\"".into());
            } else if !(0.0..=1.0).contains(&shade) {
                out.push(format!("shade {shade}: from 0 to 1"));
            }
        }
        if self.waves.is_some() && (self.shading.is_some() || self.opacity.is_some()) {
            out.push("waves, and shading or opacity: moving water is drawn as it is lit".into());
        }
        if let Some(space) = &self.space {
            out.extend(space.problems());
            if self.shading.is_some() || self.waves.is_some() || self.opacity.is_some() {
                out.push("space, and shading, waves or opacity: it is drawn in no light".into());
            }
        }
        if let Some(wind) = &self.wind {
            out.extend(wind.problems());
            let otherwise = self.shading.is_some() || self.waves.is_some() || self.space.is_some();
            if otherwise || self.opacity.is_some() {
                out.push(
                    "wind, and shading, waves, space or opacity: it blows over what is lit".into(),
                );
            }
        }
        if self.shading.is_some() && self.opacity.is_some() {
            out.push("shading and opacity: a see-through material is drawn as any other".into());
        }
        out
    }

    /// Its bands, if it is drawn toon (`toon.rs`).
    pub fn toon(&self) -> Option<crate::toon::Toon> {
        (self.shading == Some(Shading::Toon)).then(|| {
            crate::toon::Toon::new(
                self.bands.unwrap_or(crate::toon::BANDS),
                self.shade.unwrap_or(crate::toon::SHADE),
            )
        })
    }

    /// Whether it is a flame that burns (`flame.rs`).
    pub fn burns(&self) -> bool {
        self.shading == Some(Shading::Flame)
    }

    /// Whether it is an engine at work (`engine.rs`).
    pub fn runs(&self) -> bool {
        self.shading == Some(Shading::Engine)
    }

    /// Whether it is a hole torn in the air (`rift.rs`).
    pub fn torn(&self) -> bool {
        self.shading == Some(Shading::Rift)
    }

    /// Whether it is light itself, and moves as its mesh does not: no line is drawn round it.
    pub fn alight(&self) -> bool {
        self.burns() || self.runs() || self.torn()
    }

    /// The same, with `board` for a wood replaced by the board's wood, and `contrast` by the
    /// wood that stands out against it.
    pub fn on_board(&self, board_wood: &str) -> MaterialSpec {
        let mut out = self.clone();
        match out.wood.as_deref() {
            Some(BOARD) => out.wood = Some(board_wood.to_string()),
            Some(CONTRAST) => out.wood = Some(contrasting(board_wood).to_string()),
            _ => {}
        }
        out
    }

    /// Whether its wood follows the board's, whichever that is: the board's own, or the one
    /// that stands out against it.
    pub fn is_board_wood(&self) -> bool {
        matches!(self.wood.as_deref(), Some(BOARD | CONTRAST))
    }

    /// Builds it. A `board` wood here is the first of `BOARD_WOODS`, and `contrast` the wood
    /// that stands out against that: use `on_board` first to choose another.
    pub fn build(&self, server: &AssetServer) -> StandardMaterial {
        let tint = self.tint.unwrap_or([1.0; 3]);
        let mut m = StandardMaterial {
            base_color: Color::srgb(tint[0], tint[1], tint[2]),
            perceptual_roughness: self.roughness.unwrap_or(0.5),
            reflectance: self.reflectance.unwrap_or(0.5),
            metallic: self.metallic.unwrap_or(0.0),
            clearcoat: self.clearcoat.unwrap_or(0.0),
            clearcoat_perceptual_roughness: self.clearcoat_roughness.unwrap_or(0.5),
            diffuse_transmission: self.translucency.unwrap_or(0.0),
            emissive: self
                .glow
                .map_or(LinearRgba::BLACK, |[r, g, b]| LinearRgba::rgb(r, g, b)),
            ..default()
        };
        if let Some(file) = &self.albedo {
            m.base_color_texture = Some(textures::load(server, file));
        }
        if let Some(file) = &self.normal {
            m.normal_map_texture = Some(textures::load(server, file));
        }
        if let Some(file) = &self.arm {
            let arm = textures::load(server, file);
            m.metallic_roughness_texture = Some(arm.clone());
            m.occlusion_texture = Some(arm);
            // The texture's roughness, scaled.
            m.perceptual_roughness = self.roughness.unwrap_or(1.0);
        }
        if let Some(metres) = self.metres {
            m.uv_transform = Affine2::from_scale(Vec2::splat(1.0 / metres));
        }
        if let Some(cutoff) = self.cutout {
            m.alpha_mode = AlphaMode::Mask(cutoff);
            m.double_sided = true;
            m.cull_mode = None;
        }
        if let Some([r, g, b]) = self.reflects {
            m.specular_tint = Color::srgb(r, g, b);
        }
        if let Some(opacity) = self.opacity {
            m.alpha_mode = AlphaMode::Blend;
            m.base_color.set_alpha(opacity);
        }
        // A toon material is this one, drawn by its twin (`toon::Toons`).
        m.unlit = self.shading == Some(Shading::Unlit);
        let name = match self.wood.as_deref() {
            Some(BOARD) => Some(BOARD_WOODS[0]),
            Some(CONTRAST) => Some(contrasting(BOARD_WOODS[0])),
            other => other,
        };
        if let Some(w) = name.and_then(wood) {
            let file = |kind: &str| format!("textures/wood/{}_{kind}.jpg", w.name);
            m.base_color_texture = Some(textures::load(server, &file("albedo")));
            // The relief, finer (`DETAIL`), from the second set of texture coordinates.
            m.normal_map_texture = Some(textures::load(server, &file("normal")));
            m.normal_map_channel = bevy::mesh::UvChannel::Uv1;
            let arm = textures::load(server, &file("arm"));
            m.metallic_roughness_texture = Some(arm.clone());
            m.occlusion_texture = Some(arm);
            m.perceptual_roughness = self.roughness.unwrap_or(1.0);
            m.uv_transform = Affine2::from_scale(Vec2::splat(1.0 / w.metres));
            let [r, g, b] = w.finish;
            m.base_color = Color::srgb(tint[0] * r, tint[1] * g, tint[2] * b);
        }
        m
    }
}

/// Gives a mesh texture coordinates in metres by where each vertex will be on the table (its
/// position plus `at`), for a wood: a face looking up or down is mapped from above, one looking
/// sideways from that side, so the grain runs on across neighbouring meshes and round edges, and
/// is never stretched. A second set, `DETAIL` times finer, is for the grain's relief. Adds the
/// tangents a normal map needs.
pub fn world_uvs(mut mesh: Mesh, at: Vec3) -> Mesh {
    use bevy::mesh::VertexAttributeValues;
    let (
        Some(VertexAttributeValues::Float32x3(positions)),
        Some(VertexAttributeValues::Float32x3(normals)),
    ) = (
        mesh.attribute(Mesh::ATTRIBUTE_POSITION),
        mesh.attribute(Mesh::ATTRIBUTE_NORMAL),
    )
    else {
        return mesh;
    };
    let uvs: Vec<[f32; 2]> = positions
        .iter()
        .zip(normals)
        .map(|(p, n)| planar_uv(Vec3::from_array(*p) + at, Vec3::from_array(*n)))
        .collect();
    let detail: Vec<[f32; 2]> = uvs.iter().map(|[u, v]| [u * DETAIL, v * DETAIL]).collect();
    mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, uvs);
    mesh.insert_attribute(Mesh::ATTRIBUTE_UV_1, detail);
    if let Err(e) = mesh.generate_tangents() {
        warn!("no tangents for a wooden mesh: {e}");
    }
    mesh
}

/// A point's texture coordinates in metres, seen along the axis its normal is closest to.
pub fn planar_uv(p: Vec3, n: Vec3) -> [f32; 2] {
    let a = n.abs();
    if a.y >= a.x && a.y >= a.z {
        [p.x, p.z]
    } else if a.x >= a.z {
        [p.z, p.y]
    } else {
        [p.x, p.y]
    }
}

/// The model every piece is drawn as unless an appearance says otherwise: a stone, lens-shaped,
/// made to fill most of a 28 mm cell (`assets-src/blender/stones.py`).
pub const PIECE_MODEL: &str = "models/stone.glb";

/// The board: its wood (whichever is chosen), oiled and polished.
pub fn board() -> MaterialSpec {
    MaterialSpec {
        wood: Some(BOARD.into()),
        clearcoat: Some(0.5),
        clearcoat_roughness: Some(0.18),
        ..default()
    }
}

/// A tray for what a seat captures: the board's wood, whichever is chosen, oiled.
pub fn tray() -> MaterialSpec {
    MaterialSpec {
        wood: Some(BOARD.into()),
        clearcoat: Some(0.3),
        clearcoat_roughness: Some(0.25),
        ..default()
    }
}

/// A seat's board of words (`seat_boards.rs`) where its look does not say what it is made of:
/// maple, oiled, pale enough for what is engraved in it to read.
pub fn seat_board() -> MaterialSpec {
    MaterialSpec {
        wood: Some("maple".into()),
        tint: Some([0.95, 0.88, 0.76]),
        clearcoat: Some(0.25),
        clearcoat_roughness: Some(0.35),
        ..default()
    }
}

/// The lines between the cells, cut into the board and darkened.
pub fn groove() -> MaterialSpec {
    MaterialSpec {
        tint: Some([0.30, 0.22, 0.17]),
        ..board()
    }
}

/// A goal's edge of the board (its rim and sides), stained in its seat's paint (or a plain dark
/// stain for a goal every seat shares). Satin, not gloss: the sides face the room's window, and a
/// gloss there shows the window rather than the wood.
pub fn goal(paint: Option<Color>) -> MaterialSpec {
    let stain = paint.map_or([0.25, 0.22, 0.20], |c| {
        let c = c.to_srgba();
        [c.red, c.green, c.blue]
    });
    MaterialSpec {
        tint: Some(stain),
        clearcoat: Some(0.2),
        clearcoat_roughness: Some(0.4),
        ..board()
    }
}

/// A piece in its seat's paint, polished.
pub fn piece(paint: Color) -> MaterialSpec {
    let c = paint.to_srgba();
    MaterialSpec {
        tint: Some([c.red, c.green, c.blue]),
        roughness: Some(0.35),
        clearcoat: Some(0.3),
        clearcoat_roughness: Some(0.15),
        ..default()
    }
}

/// The back a playing card has until a game brings its own, drawn by the asset pipeline
/// (`assets-src/blender/playing_cards.py`).
pub const CARD_BACK: &str = "textures/cards/back_albedo.jpg";

/// A playing card's paper: its edge, and a side with no picture. Coated, as cards are.
pub fn paper() -> MaterialSpec {
    MaterialSpec {
        tint: Some([0.955, 0.945, 0.915]),
        roughness: Some(0.5),
        clearcoat: Some(0.15),
        clearcoat_roughness: Some(0.3),
        ..default()
    }
}

/// A side of a playing card with a picture on it (one of the client's files): printed on the
/// same paper.
pub fn card_side(picture: &str) -> MaterialSpec {
    MaterialSpec {
        albedo: Some(picture.into()),
        tint: None,
        ..paper()
    }
}

/// A die: ivory white, polished.
pub fn die() -> MaterialSpec {
    MaterialSpec {
        tint: Some([0.93, 0.90, 0.82]),
        roughness: Some(0.3),
        clearcoat: Some(0.5),
        clearcoat_roughness: Some(0.1),
        ..default()
    }
}

/// A die's pips: near black, dull.
pub fn pips() -> MaterialSpec {
    MaterialSpec {
        tint: Some([0.05, 0.05, 0.06]),
        roughness: Some(0.5),
        ..default()
    }
}

/// A two-sided disc's light side: ivory, polished. A ring in a showcase wears it too.
pub fn disc_light() -> MaterialSpec {
    MaterialSpec {
        tint: Some([0.90, 0.88, 0.82]),
        roughness: Some(0.3),
        clearcoat: Some(0.4),
        clearcoat_roughness: Some(0.12),
        ..default()
    }
}

/// A two-sided disc's dark side: near black, as polished as the light.
pub fn disc_dark() -> MaterialSpec {
    MaterialSpec {
        tint: Some([0.045, 0.045, 0.05]),
        ..disc_light()
    }
}

/// The trim of a light ring: polished gold. A metal's tint is what it reflects; a little
/// short of all metal, so that it keeps some color of its own where it reflects a dim room.
pub fn trim_gold() -> MaterialSpec {
    MaterialSpec {
        tint: Some([1.0, 0.86, 0.57]),
        metallic: Some(0.85),
        roughness: Some(0.25),
        ..default()
    }
}

/// The trim of a dark ring: polished silver.
pub fn trim_silver() -> MaterialSpec {
    MaterialSpec {
        tint: Some([0.98, 0.97, 0.95]),
        ..trim_gold()
    }
}

/// A chess clock's dials: white enamel, a little glossy.
pub fn clock_face() -> MaterialSpec {
    MaterialSpec {
        tint: Some([0.94, 0.93, 0.89]),
        roughness: Some(0.35),
        clearcoat: Some(0.6),
        clearcoat_roughness: Some(0.08),
        ..default()
    }
}

/// A chess clock's marks and its hour and minute hands: black, as printed and as blued steel.
pub fn clock_ink() -> MaterialSpec {
    MaterialSpec {
        tint: Some([0.03, 0.03, 0.035]),
        roughness: Some(0.4),
        ..default()
    }
}

/// A chess clock's second hands and flags: red.
pub fn clock_red() -> MaterialSpec {
    MaterialSpec {
        tint: Some([0.75, 0.06, 0.04]),
        roughness: Some(0.4),
        ..default()
    }
}

/// A chess clock's bezels and buttons: brass, a little worn.
pub fn clock_brass() -> MaterialSpec {
    MaterialSpec {
        tint: Some([0.95, 0.78, 0.48]),
        roughness: Some(0.32),
        ..trim_gold()
    }
}

/// A chess clock's lamp: amber glass, unlit or lit. Lit, it is a little brighter than white
/// where the camera blooms, so its core blooms, and a strong amber of its own where it does not
/// (`scene::BloomOn`), as the highlight is tuned.
pub fn clock_lamp(lit: bool, bloom: bool) -> MaterialSpec {
    let glow = match (lit, bloom) {
        (false, _) => None,
        (true, true) => Some([8.0, 2.8, 0.3]),
        (true, false) => Some([2.6, 1.15, 0.15]),
    };
    MaterialSpec {
        tint: Some(if lit {
            [1.0, 0.72, 0.30]
        } else {
            [0.30, 0.16, 0.05]
        }),
        roughness: Some(0.15),
        clearcoat: Some(0.8),
        clearcoat_roughness: Some(0.05),
        glow,
        ..default()
    }
}

/// The paint a seat is drawn in, in the standard look (Bingle's ADR 0154). A seat's color is a
/// name, not a value to draw with, but most games name their colors after a color word players
/// know, so a color whose name is a word this client knows is painted as the word says. Any
/// other gets a paint from a palette by seat, so that every seat still looks different. With
/// `appearance::seat_paint`, the only place a color becomes paint.
pub fn seat_paint(color: &str, seat: u32) -> Color {
    named(color).unwrap_or_else(|| {
        let i = (seat.max(1) - 1) as usize % PALETTE.len();
        PALETTE[i]
    })
}

/// Distinct, fairly saturated colors that read well on a light board and on each other.
const PALETTE: [Color; 8] = [
    Color::srgb(0.80, 0.18, 0.16),
    Color::srgb(0.15, 0.33, 0.78),
    Color::srgb(0.95, 0.75, 0.15),
    Color::srgb(0.20, 0.60, 0.30),
    Color::srgb(0.55, 0.30, 0.70),
    Color::srgb(0.95, 0.50, 0.15),
    Color::srgb(0.15, 0.65, 0.70),
    Color::srgb(0.85, 0.40, 0.60),
];

fn named(color: &str) -> Option<Color> {
    Some(match color.to_ascii_lowercase().as_str() {
        "red" => PALETTE[0],
        "blue" => PALETTE[1],
        "yellow" | "gold" => PALETTE[2],
        "green" => PALETTE[3],
        "purple" | "violet" => PALETTE[4],
        "orange" => PALETTE[5],
        "cyan" | "teal" => PALETTE[6],
        "pink" => PALETTE[7],
        "white" => Color::srgb(0.92, 0.91, 0.87),
        "black" => Color::srgb(0.08, 0.08, 0.09),
        "grey" | "gray" | "silver" => Color::srgb(0.55, 0.56, 0.58),
        "brown" => Color::srgb(0.45, 0.28, 0.15),
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_generic_looks_use_only_what_the_client_has() {
        let looks = [
            board(),
            groove(),
            goal(None),
            piece(Color::BLACK),
            paper(),
            card_side(CARD_BACK),
            die(),
            pips(),
        ];
        for look in looks {
            assert!(
                look.problems().is_empty(),
                "{look:?}: {:?}",
                look.problems()
            );
        }
        assert!(assets::exists(PIECE_MODEL));
        assert!(BOARD_WOODS.iter().all(|w| wood(w).is_some()));
        for w in WOODS {
            for kind in ["albedo", "normal", "arm"] {
                assert!(assets::exists(&format!(
                    "textures/wood/{}_{kind}.jpg",
                    w.name
                )));
            }
        }
    }

    #[test]
    fn wood_is_mapped_from_the_side_a_face_looks_to() {
        let p = Vec3::new(1.0, 2.0, 3.0);
        assert_eq!(planar_uv(p, Vec3::Y), [1.0, 3.0]);
        assert_eq!(planar_uv(p, Vec3::NEG_Y), [1.0, 3.0]);
        assert_eq!(planar_uv(p, Vec3::X), [3.0, 2.0]);
        assert_eq!(planar_uv(p, Vec3::NEG_Z), [1.0, 2.0]);
        let mesh = world_uvs(
            Cuboid::new(1.0, 1.0, 1.0).mesh().build(),
            Vec3::new(5.0, 0.0, 0.0),
        );
        let Some(bevy::mesh::VertexAttributeValues::Float32x2(uvs)) =
            mesh.attribute(Mesh::ATTRIBUTE_UV_0)
        else {
            panic!("the mesh has texture coordinates");
        };
        assert!(uvs.iter().all(|[u, _]| *u >= -0.5 && *u <= 5.5));
        assert!(mesh.attribute(Mesh::ATTRIBUTE_TANGENT).is_some());
    }

    #[test]
    fn the_board_wood_is_whichever_is_chosen() {
        let ebony = MaterialSpec {
            wood: Some(BOARD.into()),
            tint: Some([0.2, 0.1, 0.1]),
            ..default()
        };
        assert!(ebony.problems().is_empty());
        assert!(ebony.is_board_wood());
        let on_cherry = ebony.on_board("cherry");
        assert_eq!(on_cherry.wood.as_deref(), Some("cherry"));
        assert_eq!(on_cherry.tint, ebony.tint);
        assert!(!on_cherry.is_board_wood());
        let felt = MaterialSpec {
            wood: Some("felt".into()),
            ..default()
        };
        assert_eq!(felt.on_board("cherry"), felt, "another wood stays itself");
    }

    #[test]
    fn a_contrasting_wood_stands_out_against_whichever_board_is_chosen() {
        let inlay = MaterialSpec {
            wood: Some(CONTRAST.into()),
            ..default()
        };
        assert!(inlay.problems().is_empty());
        assert!(
            inlay.is_board_wood(),
            "built again when the board's wood changes"
        );
        for board in BOARD_WOODS {
            let on = inlay.on_board(board);
            let named = on.wood.as_deref().unwrap();
            assert_ne!(named, board, "never the board's own wood");
            assert!(wood(named).is_some(), "{named}");
            assert!(!on.is_board_wood());
        }
        assert_eq!(inlay.on_board("teak").wood.as_deref(), Some("walnut"));
        assert_eq!(inlay.on_board("cherry").wood.as_deref(), Some("walnut"));
        assert_eq!(inlay.on_board("walnut").wood.as_deref(), Some("teak"));
    }

    #[test]
    fn a_material_naming_what_is_not_there_says_so() {
        let spec = MaterialSpec {
            albedo: Some("textures/none.jpg".into()),
            wood: Some("balsa".into()),
            ..default()
        };
        assert_eq!(spec.problems().len(), 3);
        let spec = MaterialSpec {
            normal: Some("textures/none_normal.jpg".into()),
            wood: Some("teak".into()),
            ..default()
        };
        assert_eq!(spec.problems().len(), 2, "{:?}", spec.problems());
    }

    #[test]
    fn moving_water_needs_its_field_and_is_lit_as_it_is() {
        let spec = |shading, opacity| MaterialSpec {
            waves: Some("textures/none_waves.png".into()),
            shading,
            opacity,
            ..default()
        };
        assert_eq!(
            spec(None, None).problems(),
            ["no texture textures/none_waves.png"]
        );
        for wrong in [spec(Some(Shading::Toon), None), spec(None, Some(0.5))] {
            assert!(
                wrong
                    .problems()
                    .iter()
                    .any(|p| p.starts_with("waves, and shading")),
                "{:?}",
                wrong.problems()
            );
        }
    }

    #[test]
    fn a_wind_blows_over_what_is_lit() {
        let blown = |of: MaterialSpec| MaterialSpec {
            wind: Some(crate::wind::WindLook::default()),
            ..of
        };
        assert!(blown(MaterialSpec::default()).problems().is_empty());
        let shaded = MaterialSpec {
            shading: Some(Shading::Toon),
            ..default()
        };
        let seen_through = MaterialSpec {
            opacity: Some(0.5),
            ..default()
        };
        for wrong in [shaded, seen_through] {
            assert_eq!(
                blown(wrong).problems(),
                ["wind, and shading, waves, space or opacity: it blows over what is lit"]
            );
        }
    }

    #[test]
    fn a_cutout_is_seen_from_both_sides_and_water_is_seen_through() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default()))
            .init_asset::<Image>();
        let server = app.world().resource::<AssetServer>().clone();
        let leaves = MaterialSpec {
            cutout: Some(0.4),
            ..default()
        }
        .build(&server);
        assert_eq!(leaves.alpha_mode, AlphaMode::Mask(0.4));
        assert!(leaves.double_sided && leaves.cull_mode.is_none());
        let water = MaterialSpec {
            opacity: Some(0.8),
            metres: Some(2.0),
            ..default()
        }
        .build(&server);
        assert_eq!(water.alpha_mode, AlphaMode::Blend);
        assert!((water.base_color.alpha() - 0.8).abs() < 1e-6);
        assert_eq!(water.uv_transform, Affine2::from_scale(Vec2::splat(0.5)));
    }

    #[test]
    fn known_color_words_are_painted_so_and_others_differ_by_seat() {
        assert_eq!(seat_paint("Red", 2), seat_paint("red", 1));
        assert_ne!(seat_paint("red", 1), seat_paint("blue", 2));
        assert_eq!(seat_paint("cthonic", 1), PALETTE[0]);
        assert_ne!(seat_paint("cthonic", 1), seat_paint("abyssal", 2));
        assert_eq!(seat_paint("x", 9), PALETTE[0], "the palette goes round");
        assert_eq!(seat_paint("x", 0), PALETTE[0]);
    }
}
