//! The board's coordinates along its edges, shown or hidden with C or a button (`toggles.rs`).
//!
//! The server names each position (`a1`, `k11`); where every name is letters then a number, as
//! for Hex, the letters name a column and the number a row. Each row's number goes beyond its
//! left and right ends, and each column's letters beyond its far and near ends where those are
//! on the board's first and last rows (a hexagonal board's columns also end on its slanted
//! sides, where the rows' numbers are). A board named any other
//! way shows none: the client does not guess. A game on several boards (Alice chess) has each
//! board's along its own edges.
//!
//! They are engraved in the board's margin: glyphs of the client's font, made by the asset
//! pipeline (`assets-src/blender/engraving.py`) as an atlas of the cut's color and its walls'
//! slopes, laid flat on the wood and reading from the player's side, as on a real board. They
//! stand half way across the margin between the outermost spaces (or a stone on the outermost
//! lines) and the board's rounded rim (`board::Surface::label_at`), on any size of board.

use std::collections::BTreeMap;

use std::f32::consts::FRAC_PI_2;

use bevy::mesh::VertexAttributeValues;
use bevy::prelude::*;

use crate::appearance::Appearances;
use crate::board::{BOARD_HEIGHT, Layout, Surface};
use crate::net::WatchStatus;
use crate::net::api::BoardPosition;
use crate::textures;

pub struct CoordinatesPlugin;

impl Plugin for CoordinatesPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<ShowCoordinates>().add_systems(
            Update,
            (
                sync_labels.run_if(resource_changed::<WatchStatus>),
                show_labels,
            )
                .chain(),
        );
    }
}

/// Whether the coordinates are shown.
#[derive(Resource, Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct ShowCoordinates(pub bool);

/// A coordinate beside a position, pointing out of the board.
#[derive(Debug, Clone, PartialEq)]
pub struct EdgeLabel {
    pub text: String,
    pub position: String,
    /// The way out of the board, in layout axes (x right, y down the board).
    pub out: Vec2,
}

/// A position's name as a column (letters) and a row (a number), if it is one.
fn split(id: &str) -> Option<(&str, &str)> {
    let at = id.find(|c: char| c.is_ascii_digit())?;
    let (letters, digits) = id.split_at(at);
    let ok = !letters.is_empty()
        && letters.chars().all(|c| c.is_ascii_alphabetic())
        && digits.chars().all(|c| c.is_ascii_digit());
    ok.then_some((letters, digits))
}

/// Whether a board has coordinates engraved along its edges: positions named letters then a
/// number, and a margin to engrave them in. A game with no board has none, and a picture's areas
/// are in no rows to name along its edges.
pub fn engraved(
    board: &crate::net::api::Board,
    look: Option<&crate::appearance::Appearance>,
) -> bool {
    !matches!(Surface::of(board, look), Surface::Table(_) | Surface::Areas)
        && crate::board::parts(board)
            .iter()
            .any(|part| !edge_labels(part).is_empty())
}

/// The labels of a board's edges: each row's number at its two ends across the board (left and
/// right), each column's letters at its ends along it (far and near) that are on the board's first
/// and last rows. None, unless every position is named as a column and a row.
pub fn edge_labels(positions: &[BoardPosition]) -> Vec<EdgeLabel> {
    let mut columns: BTreeMap<&str, Vec<&BoardPosition>> = BTreeMap::new();
    let mut rows: BTreeMap<&str, Vec<&BoardPosition>> = BTreeMap::new();
    for p in positions {
        let Some((column, row)) = split(&p.id) else {
            return Vec::new();
        };
        columns.entry(column).or_default().push(p);
        rows.entry(row).or_default().push(p);
    }
    let (top, bottom) = positions.iter().fold((f32::MAX, f32::MIN), |(lo, hi), p| {
        (lo.min(p.y), hi.max(p.y))
    });
    let on_first_or_last_row =
        |p: &BoardPosition| (p.y - top).abs() < 0.01 || (p.y - bottom).abs() < 0.01;
    let mut out = Vec::new();
    let mut ends = |text: &str,
                    cells: &[&BoardPosition],
                    key: fn(&BoardPosition) -> f32,
                    axis: Vec2,
                    columns: bool| {
        let first = cells.iter().min_by(|a, b| key(a).total_cmp(&key(b)));
        let last = cells.iter().max_by(|a, b| key(a).total_cmp(&key(b)));
        if let (Some(first), Some(last)) = (first, last) {
            for (end, way) in [(first, -axis), (last, axis)] {
                if !columns || on_first_or_last_row(end) {
                    out.push(EdgeLabel {
                        text: text.to_string(),
                        position: end.id.clone(),
                        out: way,
                    });
                }
            }
        }
    };
    for (column, cells) in &columns {
        ends(column, cells, |p| p.y, Vec2::Y, true);
    }
    for (row, cells) in &rows {
        ends(row, cells, |p| p.x, Vec2::X, false);
    }
    out
}

/// The glyphs in the atlas, in order, and its grid (as `engraving.py` makes it).
const GLYPHS: &str = "0123456789abcdefghijklmnopqrstuvwxyz";
const COLUMNS: usize = 8;
const ROWS: usize = 5;
/// A glyph's cell, in pitches (its letters about a quarter of a pitch high), and how far apart a
/// label's glyphs stand, in cells: a little under the advance of the font's figures, since each
/// glyph is centred in its cell and a narrow one (1) would otherwise stand apart.
const GLYPH_SIZE: f32 = 0.44;
const ADVANCE: f32 = 0.36;

/// Where a glyph is in the atlas, if it has one.
pub fn glyph(ch: char) -> Option<usize> {
    GLYPHS.find(ch.to_ascii_lowercase())
}

/// A label's glyphs, and each one's offset from the label's middle, in cells, left to right.
fn glyphs(text: &str) -> Vec<(usize, f32)> {
    let found: Vec<usize> = text.chars().filter_map(glyph).collect();
    let middle = (found.len() as f32 - 1.0) / 2.0;
    found
        .into_iter()
        .enumerate()
        .map(|(i, g)| (g, (i as f32 - middle) * ADVANCE))
        .collect()
}

/// A glyph's square, flat on the table and reading from the player's side (its top away from
/// them), its texture coordinates its cell of the atlas.
pub fn glyph_mesh(index: usize, size: f32) -> Mesh {
    let (col, row) = ((index % COLUMNS) as f32, (index / COLUMNS) as f32);
    let mut mesh = Rectangle::new(size, size)
        .mesh()
        .build()
        .rotated_by(Quat::from_rotation_x(-FRAC_PI_2));
    if let Some(VertexAttributeValues::Float32x2(uvs)) = mesh.attribute_mut(Mesh::ATTRIBUTE_UV_0) {
        for uv in uvs.iter_mut() {
            *uv = [(col + uv[0]) / COLUMNS as f32, (row + uv[1]) / ROWS as f32];
        }
    }
    if let Err(e) = mesh.generate_tangents() {
        warn!("an engraved glyph: {e}");
    }
    mesh
}

/// A word's glyphs side by side on one mesh that stands upright and faces +Z, centred on the
/// origin, a glyph's cell one unit square (its figures a little over half that high), each
/// with its cell of the atlas: a number floating over the table (`counts.rs`). What the atlas
/// lacks is left out.
pub fn upright(text: &str) -> Mesh {
    set(&glyphs(text))
}

/// How wide each glyph's ink is in the atlas, in cells and in the atlas's order: a figure
/// about three tenths of its cell, an `i` half that, an `m` nearly half as much again.
/// Measured from the atlas, which a test reads again.
const WIDTHS: [f32; GLYPHS.len()] = [
    0.312, 0.227, 0.281, 0.289, 0.312, 0.297, 0.305, 0.273, 0.312, 0.312, // 0 to 9
    0.305, 0.312, 0.266, 0.312, 0.305, 0.266, 0.320, 0.289, 0.141, 0.180, // a to j
    0.289, 0.164, 0.430, 0.289, 0.312, 0.312, 0.312, 0.219, 0.273, 0.242, // k to t
    0.281, 0.312, 0.422, 0.297, 0.312, 0.266, // u to z
];
/// Between two letters' ink in a word, and between two words, in cells: the ink measured is
/// the whole cut, whose pale walls already stand a letter apart from the next.
const LETTER_GAP: f32 = 0.02;
const WORD_GAP: f32 = 0.17;
/// How far a line of words reaches over and under its cells' middle, in cells: the top of a
/// tall letter (`l`) and the foot of one that hangs (`g`), as the atlas has them.
pub const WORDS_OVER: f32 = 0.23;
pub const WORDS_UNDER: f32 = 0.36;

/// A line of words set as type is, each glyph as wide as its own ink (where a coordinate's
/// or a number's are a fixed step apart): each glyph with the offset of its middle from the
/// line's, in cells and left to right, and how wide the line is, in cells. Capitals are
/// their small letters, the atlas having no others; what it lacks is left out, and whatever
/// stands between two words is one space.
pub fn words(text: &str) -> (Vec<(usize, f32)>, f32) {
    let mut out: Vec<(usize, f32)> = Vec::new();
    let (mut width, mut spaced) = (0.0, false);
    for ch in text.chars() {
        let Some(index) = glyph(ch) else {
            spaced |= ch.is_whitespace();
            continue;
        };
        if !out.is_empty() {
            width += if spaced { WORD_GAP } else { LETTER_GAP };
        }
        out.push((index, width + WIDTHS[index] / 2.0));
        width += WIDTHS[index];
        spaced = false;
    }
    out.iter_mut().for_each(|(_, at)| *at -= width / 2.0);
    (out, width)
}

/// A dash between two figures, which the atlas lacks, and how wide one is, in cells.
pub const DASH: char = '-';
pub const DASH_WIDE: f32 = 0.13;
/// Between two figures of a range, or a figure and its dash, in cells: room for a line round each.
const RANGE_GAP: f32 = 0.05;

/// A few figures and the dashes between them (`1-2`), set as words are, each as wide as its own
/// ink: the glyphs, and the middles of the dashes, from the line's middle, in cells.
pub fn range(text: &str) -> (Vec<(usize, f32)>, Vec<f32>) {
    let (mut figures, mut dashes): (Vec<(usize, f32)>, Vec<f32>) = Default::default();
    let mut width = 0.0;
    for ch in text.chars() {
        let known = glyph(ch);
        let wide = match known {
            Some(index) => WIDTHS[index],
            None if ch == DASH => DASH_WIDE,
            None => continue,
        };
        if width > 0.0 {
            width += RANGE_GAP;
        }
        let at = width + wide / 2.0;
        match known {
            Some(index) => figures.push((index, at)),
            None => dashes.push(at),
        }
        width += wide;
    }
    let all = figures.iter_mut().map(|(_, at)| at).chain(&mut dashes);
    all.for_each(|at| *at -= width / 2.0);
    (figures, dashes)
}

/// A line of words (`words`) as one mesh lying flat and reading from the player's side (its
/// letters' tops away from them, towards -Z), centred on the origin, a glyph's cell one unit
/// square: words engraved on something that lies on the table (`seat_boards.rs`), drawn with
/// `engraving`.
pub fn lying(glyphs: &[(usize, f32)]) -> Mesh {
    let mut mesh = set(glyphs).rotated_by(Quat::from_rotation_x(-FRAC_PI_2));
    if !glyphs.is_empty()
        && let Err(e) = mesh.generate_tangents()
    {
        warn!("engraved words: {e}");
    }
    mesh
}

/// These glyphs of the atlas, each a unit square with its middle at its offset along x, on
/// one mesh that stands upright and faces +Z.
pub fn set(glyphs: &[(usize, f32)]) -> Mesh {
    let mut positions: Vec<[f32; 3]> = Vec::new();
    let mut uvs: Vec<[f32; 2]> = Vec::new();
    let mut indices: Vec<u32> = Vec::new();
    for &(index, offset) in glyphs {
        let (col, row) = ((index % COLUMNS) as f32, (index / COLUMNS) as f32);
        let first = positions.len() as u32;
        // Its corners from the top left, down, across and up: the atlas's rows run downwards.
        for (x, y) in [(0.0, 0.0), (0.0, 1.0), (1.0, 1.0), (1.0, 0.0)] {
            positions.push([offset + x - 0.5, 0.5 - y, 0.0]);
            uvs.push([(col + x) / COLUMNS as f32, (row + y) / ROWS as f32]);
        }
        indices.extend([first, first + 1, first + 2, first, first + 2, first + 3]);
    }
    let normals = vec![[0.0, 0.0, 1.0]; positions.len()];
    Mesh::new(
        bevy::mesh::PrimitiveTopology::TriangleList,
        bevy::asset::RenderAssetUsages::default(),
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uvs)
    .with_inserted_indices(bevy::mesh::Indices::U32(indices))
}

/// How far apart a word's glyphs stand, in glyph cells (`upright`).
pub const UPRIGHT_ADVANCE: f32 = ADVANCE;

/// The cut a glyph is engraved with: dark where it is deep, its walls catching the light, laid
/// over the wood it is cut into.
pub fn engraving(server: &AssetServer) -> StandardMaterial {
    StandardMaterial {
        base_color_texture: Some(textures::load(
            server,
            "textures/engraving/glyphs_albedo.png",
        )),
        normal_map_texture: Some(textures::load(
            server,
            "textures/engraving/glyphs_normal.png",
        )),
        alpha_mode: AlphaMode::Blend,
        perceptual_roughness: 0.8,
        reflectance: 0.3,
        ..default()
    }
}

/// How far a rim reaches beyond a glyph's cut all round, in cells (`rim_image`): a line wide
/// enough to be seen round a figure a centimetre tall from across the table, and far less
/// than the room a glyph has in its cell.
pub const RIM: f32 = 0.055;

/// The atlas's glyphs again, each grown by `RIM` all round, white: drawn in any paint under
/// a glyph's cut (the same mesh, the same texture coordinates), it is a line of that paint
/// round the cut (`rim`).
pub fn rim_image() -> Option<Image> {
    cover_image(RIM)
}

/// The atlas's glyphs again, white, each grown by `by` cells all round (as they are, by none), to
/// be drawn in any paint. Made from the atlas's own cover, so it follows whatever the pipeline
/// cuts, with its smaller levels (`textures::mip_chain`). None where the atlas is not there to
/// read.
pub fn cover_image(by: f32) -> Option<Image> {
    drawn_cover(by, 1.0)
}

/// The same with crisp edges, for figures looked at from near: the atlas's own are soft, as the light in a
/// cut is, and read as out of focus where nothing is cut.
pub fn crisp_image(by: f32) -> Option<Image> {
    drawn_cover(by, CRISP)
}

/// How much steeper than the atlas's a crisp glyph's edge is: about a pixel and a half of the atlas's wide.
const CRISP: f32 = 4.0;

/// A cover made so much steeper about its half, where a glyph's edge is.
fn steeper(cover: u8, by: f32) -> u8 {
    ((f32::from(cover) - 127.5) * by + 127.5).clamp(0.0, 255.0) as u8
}

fn drawn_cover(by: f32, steep: f32) -> Option<Image> {
    use bevy::asset::RenderAssetUsages;
    use bevy::image::{
        CompressedImageFormats, ImageFilterMode, ImageSampler, ImageSamplerDescriptor, ImageType,
    };
    use bevy::render::render_resource::TextureFormat;
    let file = "textures/engraving/glyphs_albedo.png";
    let (_, bytes) = crate::assets::all().find(|(name, _)| *name == file)?;
    let mut image = Image::from_buffer(
        bytes,
        ImageType::Extension("png"),
        CompressedImageFormats::NONE,
        true,
        ImageSampler::linear(),
        RenderAssetUsages::default(),
    )
    .ok()?;
    let size = image.texture_descriptor.size;
    let (width, height) = (size.width as usize, size.height as usize);
    if image.texture_descriptor.format != TextureFormat::Rgba8UnormSrgb {
        return None;
    }
    let cover: Vec<u8> = image
        .data
        .as_deref()?
        .as_chunks::<4>()
        .0
        .iter()
        .map(|p| p[3])
        .collect();
    let reach = (by * width as f32 / COLUMNS as f32).round() as usize;
    let rgba: Vec<u8> = grown(&cover, width, height, reach)
        .into_iter()
        .flat_map(|cover| [255, 255, 255, steeper(cover, steep)])
        .collect();
    let (data, levels) = textures::mip_chain(&rgba, size.width, size.height, true);
    image.data = Some(data);
    image.texture_descriptor.mip_level_count = levels;
    image.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        mag_filter: ImageFilterMode::Linear,
        min_filter: ImageFilterMode::Linear,
        mipmap_filter: ImageFilterMode::Linear,
        anisotropy_clamp: 16,
        ..default()
    });
    Some(image)
}

/// A picture's cover (one value a point, row by row) with everything in it grown by `reach`
/// points all round: each point as covered as the most covered within that distance of it,
/// so a soft edge stays as soft, further out.
pub fn grown(cover: &[u8], width: usize, height: usize, reach: usize) -> Vec<u8> {
    let mut out = cover.to_vec();
    let r = reach as isize;
    // How far along a row the disc reaches, a row `dy` off.
    let spans: Vec<isize> = (0..=r)
        .map(|dy| ((r * r - dy * dy) as f32).sqrt().floor() as isize)
        .collect();
    for (at, &value) in cover.iter().enumerate() {
        if value == 0 {
            continue;
        }
        let (x, y) = ((at % width) as isize, (at / width) as isize);
        for dy in -r..=r {
            let row = y + dy;
            if row < 0 || row >= height as isize {
                continue;
            }
            let span = spans[dy.unsigned_abs()];
            let from = (x - span).max(0) as usize;
            let to = (x + span).min(width as isize - 1) as usize;
            let row = row as usize * width;
            for grown in &mut out[row + from..=row + to] {
                *grown = (*grown).max(value);
            }
        }
    }
    out
}

/// What a rim is drawn with (`rim_image`): flat, whatever light falls there, in `paint` made
/// as light as its hue goes (its strongest part full, the others in proportion, as a seat's
/// light is: `highlight::Beacon::light`), so a dark paint's line reads as well as a pale one's;
/// `bright` times that, where more than 1 glows on a camera that blooms.
pub fn rim(image: Handle<Image>, paint: Color, bright: f32) -> StandardMaterial {
    let c = paint.to_linear();
    let most = c.red.max(c.green).max(c.blue).max(1e-3) / bright;
    StandardMaterial {
        base_color: Color::linear_rgb(c.red / most, c.green / most, c.blue / most),
        base_color_texture: Some(image),
        alpha_mode: AlphaMode::Blend,
        unlit: true,
        ..default()
    }
}

/// The engraved coordinates of the board being shown.
#[derive(Component)]
struct Labels {
    room_code: String,
}

fn sync_labels(
    mut commands: Commands,
    watch: Res<WatchStatus>,
    show: Res<ShowCoordinates>,
    server: Res<AssetServer>,
    appearances: Res<Appearances>,
    (mut meshes, mut materials): (ResMut<Assets<Mesh>>, ResMut<Assets<StandardMaterial>>),
    roots: Query<(Entity, &Labels)>,
) {
    let room = watch.table.as_ref().map(|t| t.room_code.as_str());
    if roots
        .iter()
        .any(|(_, l)| Some(l.room_code.as_str()) == room)
    {
        return;
    }
    for (root, _) in &roots {
        commands.entity(root).despawn();
    }
    let Some(table) = &watch.table else { return };
    let look = appearances.for_game(&table.info.id);
    if !engraved(&table.info.board, look) {
        return;
    }
    // Along each board's own edges, for a game on several (Alice chess).
    let labels: Vec<EdgeLabel> = crate::board::parts(&table.info.board)
        .iter()
        .flat_map(|part| edge_labels(part))
        .collect();
    let surface = Surface::of(&table.info.board, look);
    let layout = Layout::of(&table.info.board, look);
    let material = materials.add(engraving(&server));
    let size = layout.pitch * GLYPH_SIZE;
    let mut shapes: Vec<Option<Handle<Mesh>>> = vec![None; GLYPHS.len()];
    let root = commands
        .spawn((
            Name::new("Coordinates"),
            Labels {
                room_code: table.room_code.clone(),
            },
            Transform::default(),
            visibility(show.0),
        ))
        .id();
    for label in labels {
        let Some(centre) = layout.centres.get(&label.position) else {
            continue;
        };
        let out = surface.label_at(label.out.y != 0.0, layout.pitch);
        let middle = *centre + Vec3::new(label.out.x, 0.0, label.out.y) * layout.pitch * out;
        for (index, offset) in glyphs(&label.text) {
            let mesh = shapes[index]
                .get_or_insert_with(|| meshes.add(glyph_mesh(index, size)))
                .clone();
            commands.spawn((
                Name::new(format!("Coordinate {}", label.text)),
                Mesh3d(mesh),
                MeshMaterial3d(material.clone()),
                // Just over the wood, which it darkens and shapes.
                Transform::from_translation(
                    middle + Vec3::new(offset * size, BOARD_HEIGHT + 0.0001, 0.0),
                ),
                ChildOf(root),
            ));
        }
    }
}

fn visibility(show: bool) -> Visibility {
    if show {
        Visibility::Inherited
    } else {
        Visibility::Hidden
    }
}

/// Shows or hides the engraving as the coordinates are turned on or off.
fn show_labels(show: Res<ShowCoordinates>, mut roots: Query<&mut Visibility, With<Labels>>) {
    if !show.is_changed() {
        return;
    }
    for mut v in &mut roots {
        v.set_if_neq(visibility(show.0));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pos(id: &str, x: f32, y: f32) -> BoardPosition {
        BoardPosition {
            id: id.into(),
            x,
            y,
            name: String::new(),
        }
    }

    /// A 3×3 hex board as Bingle lays it out: columns a to c, rows 1 to 3 down the board, each
    /// row half a cell to the right of the one above.
    fn hex3() -> Vec<BoardPosition> {
        let mut out = Vec::new();
        for r in 0..3 {
            for q in 0..3 {
                let id = format!("{}{}", (b'a' + q) as char, r + 1);
                out.push(pos(&id, q as f32 + r as f32 / 2.0, r as f32 * 0.866));
            }
        }
        out
    }

    #[test]
    fn a_range_is_its_figures_with_a_dash_between_centred_and_none_touching() {
        let (figures, dashes) = range("1-2");
        let [(one, a), (two, b)] = figures[..] else {
            panic!("{figures:?}");
        };
        assert_eq!((one, two), (1, 2));
        let [dash] = dashes[..] else {
            panic!("{dashes:?}");
        };
        let clear = |left: f32, wide: f32, right: f32, next: f32| {
            assert!(right - left > (wide + next) / 2.0 + 0.04, "{left} {right}");
        };
        clear(a, WIDTHS[1], dash, DASH_WIDE);
        clear(dash, DASH_WIDE, b, WIDTHS[2]);
        // As far to its left as to its right.
        assert!((a - WIDTHS[1] / 2.0 + b + WIDTHS[2] / 2.0).abs() < 1e-6);
        assert_eq!(range("4"), (vec![(4, 0.0)], vec![]));
    }

    #[test]
    fn a_cover_is_grown_all_round_and_keeps_its_soft_edge() {
        // One covered point and a half-covered one beside it, in a field of nine by five.
        let (w, h) = (9, 5);
        let mut cover = vec![0u8; w * h];
        cover[2 * w + 4] = 255;
        cover[2 * w + 5] = 100;
        let out = grown(&cover, w, h, 2);
        let at = |x: usize, y: usize| out[y * w + x];
        // Two points out along a row and a column, one on the slant: a disc, not a square.
        assert_eq!(
            (at(2, 2), at(6, 2), at(4, 0), at(4, 4)),
            (255, 255, 255, 255)
        );
        assert_eq!((at(3, 1), at(5, 3)), (255, 255));
        assert_eq!(at(2, 0), 0, "the corner of the square is outside the disc");
        // Beyond the covered point's reach, the half-covered one's: the edge is as soft.
        assert_eq!((at(7, 2), at(8, 2), at(1, 2)), (100, 0, 0));
        // Nothing grows past the picture's sides, and none grown is as it was.
        assert_eq!(grown(&cover, w, h, 0), cover);
        assert_eq!(grown(&[255], 1, 1, 3), [255]);
    }

    #[test]
    fn the_rims_are_the_atlas_grown_white_with_its_smaller_levels() {
        let image = rim_image().expect("the atlas is compiled in");
        let size = image.texture_descriptor.size;
        assert_eq!(size.width as usize % COLUMNS, 0);
        assert!(image.texture_descriptor.mip_level_count > 1);
        let data = image.data.as_deref().unwrap();
        let (w, h) = (size.width as usize, size.height as usize);
        let top = &data[..w * h * 4];
        let points = top.as_chunks::<4>().0;
        assert!(points.iter().all(|p| p[..3] == [255, 255, 255]));
        // More of it is covered than of the cut, and still far from all: a line round each
        // glyph, none reaching its cell's side.
        let covered = points.iter().filter(|p| p[3] > 127).count() as f32 / (w * h) as f32;
        assert!(covered > 0.05 && covered < 0.3, "{covered}");
        let cell = w / COLUMNS;
        for column in 0..COLUMNS {
            for y in 0..h {
                assert_eq!(
                    top[(y * w + column * cell) * 4 + 3],
                    0,
                    "column {column}, row {y}"
                );
            }
        }
        // For figures seen from near the same glyphs with a narrower edge, no larger and no smaller.
        assert_eq!(
            [0, 96, 128, 160, 255].map(|c| steeper(c, CRISP)),
            [0, 1, 129, 255, 255]
        );
        assert_eq!([0, 96, 255].map(|c| steeper(c, 1.0)), [0, 96, 255]);
        let [soft, crisp] = [cover_image(0.0), crisp_image(0.0)].map(|image| {
            let data = image.unwrap().data.unwrap();
            let cover: Vec<u8> = data[..w * h * 4]
                .iter()
                .skip(3)
                .step_by(4)
                .copied()
                .collect();
            let edge = cover.iter().filter(|c| (20..220).contains(*c)).count();
            (cover.iter().filter(|c| **c > 127).count(), edge)
        });
        assert_eq!(soft.0, crisp.0);
        assert!(crisp.1 * 2 < soft.1, "{crisp:?} {soft:?}");
        // Drawn flat, whatever light falls there, in the paint's hue at its lightest.
        let drawn = rim(Handle::default(), Color::linear_rgb(0.1, 0.4, 0.2), 1.0);
        assert!(drawn.unlit);
        let light = drawn.base_color.to_linear();
        assert!((light.green - 1.0).abs() < 1e-6, "{light:?}");
        assert!((light.red - 0.25).abs() < 1e-6 && (light.blue - 0.5).abs() < 1e-6);
        // Brighter by as much as it is asked, its hue the same.
        let bright = rim(Handle::default(), Color::linear_rgb(0.1, 0.4, 0.2), 2.0);
        let light = bright.base_color.to_linear();
        assert!((light.green - 2.0).abs() < 1e-6 && (light.red - 0.5).abs() < 1e-6);
    }

    #[test]
    fn columns_are_named_at_both_ends_and_rows_at_both_sides() {
        let labels = edge_labels(&hex3());
        assert_eq!(
            labels.len(),
            12,
            "three columns and three rows, two ends each"
        );
        let at = |text: &str, out: Vec2| {
            labels
                .iter()
                .find(|l| l.text == text && l.out == out)
                .map(|l| l.position.as_str())
        };
        assert_eq!(at("a", -Vec2::Y), Some("a1"), "a column's far end is row 1");
        assert_eq!(at("a", Vec2::Y), Some("a3"));
        assert_eq!(
            at("2", -Vec2::X),
            Some("a2"),
            "a row's left end is column a"
        );
        assert_eq!(at("2", Vec2::X), Some("c2"));
    }

    #[test]
    fn on_a_hexagonal_board_a_column_ending_on_a_slanted_side_is_not_named_there() {
        let hexhex = [
            pos("b1", 1.0, 0.0),
            pos("c1", 2.0, 0.0),
            pos("a2", 0.5, 0.866),
            pos("b2", 1.5, 0.866),
            pos("c2", 2.5, 0.866),
            pos("b3", 1.0, 1.732),
            pos("c3", 2.0, 1.732),
        ];
        let labels = edge_labels(&hexhex);
        assert!(
            labels.iter().all(|l| l.text != "a"),
            "a ends on the sides only"
        );
        assert_eq!(labels.iter().filter(|l| l.text == "b").count(), 2);
        assert_eq!(
            labels.iter().filter(|l| l.text == "2").count(),
            2,
            "rows still"
        );
    }

    #[test]
    fn a_board_not_named_by_column_and_row_has_no_labels() {
        assert!(edge_labels(&[pos("a1", 0.0, 0.0), pos("centre", 1.0, 0.0)]).is_empty());
        assert!(edge_labels(&[pos("1a", 0.0, 0.0)]).is_empty());
        assert!(edge_labels(&[]).is_empty());
        assert_eq!(split("aa10"), Some(("aa", "10")));
        assert_eq!(split("a1b"), None);
    }

    #[test]
    fn a_label_is_its_glyphs_side_by_side_round_its_middle() {
        assert_eq!(glyphs("a"), vec![(10, 0.0)]);
        let two = glyphs("11");
        assert_eq!(two.len(), 2);
        assert_eq!(two[0].0, 1);
        assert!((two[0].1 + two[1].1).abs() < 1e-6, "centred");
        assert!(two[0].1 < two[1].1, "left to right");
        assert_eq!(glyph('K'), glyph('k'));
        assert!(
            glyphs("?").is_empty(),
            "a character with no glyph is left out"
        );
    }

    #[test]
    fn an_upright_word_is_its_glyphs_side_by_side_facing_forwards() {
        use bevy::mesh::Indices;
        let mesh = upright("12");
        let Some(VertexAttributeValues::Float32x3(p)) = mesh.attribute(Mesh::ATTRIBUTE_POSITION)
        else {
            panic!("positions");
        };
        let Some(VertexAttributeValues::Float32x2(uv)) = mesh.attribute(Mesh::ATTRIBUTE_UV_0)
        else {
            panic!("texture coordinates");
        };
        let Some(Indices::U32(indices)) = mesh.indices() else {
            panic!("indices");
        };
        assert_eq!((p.len(), indices.len()), (8, 12), "a square for each glyph");
        assert!(p.iter().all(|v| v[2] == 0.0), "upright");
        // Centred: the 1 left of the middle and the 2 right of it, an advance apart.
        let middle = |quad: &[[f32; 3]]| quad.iter().map(|v| v[0]).sum::<f32>() / 4.0;
        assert!((middle(&p[..4]) + UPRIGHT_ADVANCE / 2.0).abs() < 1e-6);
        assert!((middle(&p[4..]) - UPRIGHT_ADVANCE / 2.0).abs() < 1e-6);
        for (quad, (v, t)) in p.iter().zip(uv).enumerate() {
            // '1' and '2' are the second and third glyphs of the first row of 8 by 5.
            let col = (1 + quad / 4) as f32;
            assert!(t[0] >= col / 8.0 - 1e-6 && t[0] <= (col + 1.0) / 8.0 + 1e-6);
            // A glyph's top (the texture's) is up.
            assert_eq!(t[1] < 0.1, v[1] > 0.0);
        }
        // Every face looks forwards (+Z), where it is seen from.
        for face in indices.chunks(3) {
            let [a, b, c] = [0, 1, 2].map(|k| Vec3::from_array(p[face[k] as usize]));
            assert!((b - a).cross(c - a).z > 0.0);
        }
        // What the atlas lacks is left out.
        assert_eq!(upright("1 ?").count_vertices(), 4);
    }

    #[test]
    fn a_line_of_words_is_set_as_type_is_each_glyph_as_wide_as_its_ink() {
        let (line, width) = words("Ill Wind");
        // Capitals are their small letters, and a space is no glyph.
        let letters: Vec<usize> = "illwind".chars().filter_map(glyph).collect();
        assert_eq!(line.iter().map(|g| g.0).collect::<Vec<_>>(), letters);
        // Centred: the first glyph's ink starts where the last one's ends, the other way.
        let ink = |i: usize| WIDTHS[line[i].0] / 2.0;
        assert!((line[0].1 - ink(0) + width / 2.0).abs() < 1e-6);
        assert!((line[6].1 + ink(6) - width / 2.0).abs() < 1e-6);
        // Left to right, each a letter's gap from the last, and a word's gap between words:
        // so two narrow letters are nearer one another than two wide ones.
        let gap = |i: usize| line[i + 1].1 - ink(i + 1) - line[i].1 - ink(i);
        for i in [0, 1, 3, 4, 5] {
            assert!((gap(i) - LETTER_GAP).abs() < 1e-6, "{i}");
        }
        assert!((gap(2) - WORD_GAP).abs() < 1e-6);
        assert!(line[1].1 - line[0].1 < 0.6 * (line[6].1 - line[5].1));
        // What the atlas lacks is left out, and whatever is between two words is one space.
        assert_eq!(words("Red (top \u{2013} bottom)"), words("red top bottom"));
        assert_eq!(words("o'clock"), words("oclock"));
        assert_eq!(words("  north  "), words("north"));
        assert_eq!(words("?!"), (vec![], 0.0));
        assert_eq!(words(""), (vec![], 0.0));
    }

    /// The atlas says how wide each glyph's ink is, and how far over and under its cells'
    /// middle a line of them reaches: what `words` sets them by.
    #[test]
    fn the_glyphs_widths_are_the_atlass() {
        use bevy::asset::RenderAssetUsages;
        use bevy::image::{CompressedImageFormats, ImageSampler, ImageType};
        let file = "textures/engraving/glyphs_albedo.png";
        let bytes = crate::assets::FILES
            .iter()
            .find(|(f, _)| *f == file)
            .expect("the atlas")
            .1;
        let image = Image::from_buffer(
            bytes,
            ImageType::Extension("png"),
            CompressedImageFormats::NONE,
            true,
            ImageSampler::default(),
            RenderAssetUsages::default(),
        )
        .unwrap();
        let (wide, high) = (image.width() as usize, image.height() as usize);
        let data = image.data.as_ref().expect("pixels");
        assert_eq!(data.len(), wide * high * 4, "four bytes a pixel");
        let (cell_w, cell_h) = (wide / COLUMNS, high / ROWS);
        let (mut over, mut under) = (0.0f32, 0.0f32);
        for (index, ch) in GLYPHS.chars().enumerate() {
            let (left, top) = ((index % COLUMNS) * cell_w, (index / COLUMNS) * cell_h);
            // Where the cut covers the wood: more than a quarter of it.
            let inked = |x: usize, y: usize| data[((top + y) * wide + left + x) * 4 + 3] > 64;
            let columns: Vec<usize> = (0..cell_w)
                .filter(|x| (0..cell_h).any(|y| inked(*x, y)))
                .collect();
            let rows: Vec<usize> = (0..cell_h)
                .filter(|y| (0..cell_w).any(|x| inked(x, *y)))
                .collect();
            let (first, last) = (columns[0], columns[columns.len() - 1] + 1);
            let measured = (last - first) as f32 / cell_w as f32;
            assert!(
                (WIDTHS[index] - measured).abs() < 0.01,
                "{ch}: {} is {measured} wide in the atlas",
                WIDTHS[index]
            );
            // Its ink is in the middle of its cell, where `words` takes it to be.
            let middle = (first + last) as f32 / 2.0 / cell_w as f32;
            assert!((middle - 0.5).abs() < 0.03, "{ch}: its middle at {middle}");
            over = over.max(0.5 - rows[0] as f32 / cell_h as f32);
            under = under.max((rows[rows.len() - 1] + 1) as f32 / cell_h as f32 - 0.5);
        }
        assert!((WORDS_OVER - over).abs() < 0.01, "{over}");
        assert!((WORDS_UNDER - under).abs() < 0.01, "{under}");
    }

    #[test]
    fn words_lying_read_from_the_players_side_and_face_up() {
        use bevy::mesh::Indices;
        let (line, _) = words("no");
        let mesh = lying(&line);
        let Some(VertexAttributeValues::Float32x3(p)) = mesh.attribute(Mesh::ATTRIBUTE_POSITION)
        else {
            panic!("positions");
        };
        let Some(VertexAttributeValues::Float32x2(uv)) = mesh.attribute(Mesh::ATTRIBUTE_UV_0)
        else {
            panic!("texture coordinates");
        };
        let Some(Indices::U32(indices)) = mesh.indices() else {
            panic!("indices");
        };
        assert_eq!((p.len(), indices.len()), (8, 12), "a square for each glyph");
        assert!(p.iter().all(|v| v[1].abs() < 1e-6), "flat on the table");
        // The n left of the o, each a unit square round its middle.
        let middle = |quad: &[[f32; 3]]| quad.iter().map(|v| v[0]).sum::<f32>() / 4.0;
        assert!((middle(&p[..4]) - line[0].1).abs() < 1e-6 && line[0].1 < 0.0);
        assert!((middle(&p[4..]) - line[1].1).abs() < 1e-6 && line[1].1 > 0.0);
        let n = GLYPHS.find('n').unwrap();
        for (v, t) in p[..4].iter().zip(uv) {
            assert!((v[2].abs() - 0.5).abs() < 1e-6);
            // A glyph's top (the texture's) is away from the player (-Z), on its own cell.
            let row = (n / COLUMNS) as f32;
            let top = (t[1] - row / ROWS as f32).abs() < 1e-6;
            assert_eq!(top, v[2] < 0.0);
            assert!(top || (t[1] - (row + 1.0) / ROWS as f32).abs() < 1e-6);
        }
        // Every face looks up, where it is seen from, and the cut's slopes have their
        // tangents to be lit by.
        for face in indices.chunks(3) {
            let [a, b, c] = [0, 1, 2].map(|k| Vec3::from_array(p[face[k] as usize]));
            assert!((b - a).cross(c - a).y > 0.0);
        }
        assert!(mesh.attribute(Mesh::ATTRIBUTE_TANGENT).is_some());
        // No words, no mesh to speak of.
        assert_eq!(lying(&[]).count_vertices(), 0);
    }

    #[test]
    fn a_glyph_reads_from_the_players_side_on_its_cell_of_the_atlas() {
        let mesh = glyph_mesh(GLYPHS.find('k').unwrap(), 1.0);
        let Some(VertexAttributeValues::Float32x3(p)) = mesh.attribute(Mesh::ATTRIBUTE_POSITION)
        else {
            panic!("positions");
        };
        let Some(VertexAttributeValues::Float32x2(uv)) = mesh.attribute(Mesh::ATTRIBUTE_UV_0)
        else {
            panic!("texture coordinates");
        };
        assert!(p.iter().all(|v| v[1].abs() < 1e-6), "flat on the table");
        // 'k' is the 21st glyph: row 2, column 4 of 8 by 5.
        for (v, t) in p.iter().zip(uv) {
            assert!(t[0] >= 4.0 / 8.0 - 1e-6 && t[0] <= 5.0 / 8.0 + 1e-6);
            assert!(t[1] >= 2.0 / 5.0 - 1e-6 && t[1] <= 3.0 / 5.0 + 1e-6);
            // The glyph's top (the texture's) is away from the player (-Z).
            if v[2] < 0.0 {
                assert!((t[1] - 2.0 / 5.0).abs() < 1e-6);
            }
        }
        assert!(mesh.attribute(Mesh::ATTRIBUTE_TANGENT).is_some());
    }
}
