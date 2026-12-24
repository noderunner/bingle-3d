//! The board and pieces of the game being watched, built from the game definition and the
//! position alone (Bingle's ADR 0124): the board's kind and its positions' layout coordinates say
//! where every cell is, and each stack's pieces are drawn in their seat's color.
//!
//! Nothing here names a game. A hex board's cells are hexagons and a grid's squares, and any other
//! board's positions are round spots; the same code draws every board of each kind.
//!
//! How it looks comes from `look.rs`: one slab of wood with a rounded rim (`slab.rs`), the cells
//! cut into it with dark lines between them, and stones in each seat's color. Along each goal's
//! edge the rim is stained in the seat's color and the cells are shaded towards it. A game's
//! appearance file (`appearance.rs`) may choose each kind of piece's model and how it stands,
//! what each seat's pieces and rim are made of, and its color. The board's wood is the player's
//! choice (`BoardWood`).
//!
//! A piece stands by its model's foot, and what is on it in a stack is raised by its model's
//! height, so a stack may be of pieces of several kinds (flat blocks under one on its edge).
//! Where a game's look says the pieces at a position are a crowd (`[board] gather = "crowd"`),
//! they stand side by side round its middle instead, in the room it has, those of one kind and
//! color as one model with their count over it (`crowd.rs`, `counts.rs`).
//!
//! A seat's goal is drawn from the game's `goals` and the board's `regions`: a strip in the seat's
//! color along the outer sides of each region the seat must connect (a hex board's edges), and a
//! neutral one for a goal every seat shares. Only `connect` goals are drawn; any other type is
//! skipped, as the API asks.
//!
//! While this client's seat is on impulse, the positions a click would be taken on are lit, and
//! the move being built is shown as see-through pieces in the seat's color: where its selections
//! put something, and under the pointer, where a click would. Anything in hand is lifted and
//! bobs over where it came from (a piece over its space, a stone over its bowl, a tile over its
//! place in the stock), and once put somewhere stands there (`hand.rs`); nothing follows the
//! pointer after a click, and what the move then aims (an arrow) is only shown see-through where
//! it would land. A game's appearance may lay the cells in two materials by turns, as a
//! chessboard's (`squares`).

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::f32::consts::{FRAC_PI_2, PI, TAU};
use std::time::Duration;

use bevy::app::Propagate;
use bevy::camera::visibility::{RenderLayers, VisibilitySystems};
use bevy::ecs::system::SystemParam;
use bevy::gltf::GltfAssetLabel;
use bevy::light::NotShadowCaster;
use bevy::picking::Pickable;
use bevy::picking::mesh_picking::ray_cast::SimplifiedMesh;
use bevy::picking::mesh_picking::ray_cast::{MeshRayCast, MeshRayCastSettings, RayCastVisibility};
use bevy::picking::pointer::PointerId;
use bevy::prelude::*;

use crate::action_panel::PanelAim;
use crate::appearance::{
    self, Appearance, Appearances, CardFrame, Mark, PieceLook, PlayOn, Stands,
};
use crate::areas::{self, Canvas};
use crate::assets;
use crate::badges;
use crate::breach::{self, Breaching, Diving, Printed, Struck, Swallowed};
use crate::counts::Counted;
use crate::crowd;
use crate::drag::{Drag, Dragging, Source};
use crate::environment::{BoardStand, Stand};
use crate::hand::{BoardEdge, Carry, HandPlugin, Hands, Held, LIFT, PointerOnBoard, Rest, Route};
use crate::highlight::{Lit, Outline, Tone};
use crate::look::{self, MaterialSpec, seat_paint};
use crate::net::WatchStatus;
use crate::net::api::{
    Board, BoardPosition, GameInfo, Gesture, LegalSelection, PieceOnBoard, Position, Tablet,
};
use crate::outline::Outlines;
use crate::picks::Glow;
use crate::play::{
    Choice, Hovering, LineAim, Moved, Offered, PieceAim, SideAim, Spot, Stage, TakeToPlace, TakeUp,
    Turn, moves_of,
};
use crate::portal::{self, Passage, Portal};
use crate::props;
use crate::rig::{self, Rigs};
use crate::seating::Seating;
use crate::shifts;
use crate::sitters::OfRoom;
use crate::slab::{self, Rim};
use crate::sounds::Cue;
use crate::table::{Table, Tick};
use crate::tags::Tagged;
use crate::tints::{self, Tinted};
use crate::toon::Toons;
use crate::trays;
use crate::warm::{self, Warm};

pub struct BoardPlugin;

impl Plugin for BoardPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Toons>()
            .init_resource::<Rigs>()
            .init_resource::<Outlines>()
            .add_plugins(HandPlugin)
            .configure_sets(
                Update,
                (
                    Hands
                        .after(show_turn)
                        .after(hold_dragged)
                        .after(hold_beside)
                        .after(bowl_stones)
                        .after(show_fences)
                        .after(show_tints)
                        .after(show_badges),
                    // A drop is a click: the turn it makes is shown in the same frame.
                    Dragging.before(show_turn),
                ),
            )
            .add_message::<BoardBuilt>()
            .add_message::<crate::sounds::Cue>()
            .add_message::<crate::sounds::Own>()
            // After everything that makes or changes a piece, and before where its parts are
            // drawn is worked out, so a piece is never seen undressed.
            .add_systems(
                PostUpdate,
                (dress_sides, dress_parts)
                    .before(bevy::transform::TransformSystems::Propagate)
                    .before(rig::RigSystems),
            )
            // Another seat's piece moved is carried across (`travel.rs`).
            .add_systems(Update, carry_moved.after(sync_board))
            // Or it breaks up through the ground there (`breach.rs`).
            .add_systems(
                Update,
                (
                    begin_breach.after(sync_board).after(show_badges),
                    take_in.after(sync_board).after(show_badges),
                )
                    .before(leave_pieces)
                    .before(Hands),
            )
            // A crowd makes room for what the pointer would put down (`sync_board` does it as the
            // game changes).
            .add_systems(
                Update,
                make_room
                    .run_if(resource_changed::<Hovering>)
                    .after(sync_board),
            )
            // Who of a table's rigged pieces stands moving, and what plays when a move is shown.
            .add_systems(
                Update,
                (
                    play_moments,
                    call_moments,
                    taken_moments,
                    fight_moments,
                    leave_pieces,
                    choose_standing,
                )
                    .after(rise_pieces),
            )
            .add_systems(
                Update,
                (
                    sync_board.run_if(resource_changed::<WatchStatus>),
                    raise_cells.run_if(resource_changed::<WatchStatus>),
                    line_aim,
                    show_turn.run_if(
                        resource_changed::<WatchStatus>
                            .or_eager(resource_changed::<Hovering>)
                            .or_eager(resource_changed::<ShowLegalMoves>)
                            .or_eager(resource_changed::<LineAim>)
                            .or_eager(resource_changed::<PanelAim>),
                    ),
                    hold_dragged
                        .run_if(resource_changed::<Drag>.or_eager(resource_changed::<WatchStatus>)),
                    show_taken.run_if(
                        resource_changed::<WatchStatus>
                            .or_eager(resource_changed::<Hovering>)
                            .or_eager(resource_changed::<ShowLegalMoves>)
                            .or_eager(resource_changed::<LineAim>),
                    ),
                    bowl_stones.run_if(
                        resource_changed::<WatchStatus>.or_eager(resource_changed::<Shifted>),
                    ),
                    show_supply.run_if(resource_changed::<WatchStatus>),
                    show_fences.run_if(resource_changed::<WatchStatus>),
                    show_tints.run_if(
                        resource_changed::<WatchStatus>.or_eager(resource_changed::<Hovering>),
                    ),
                    (
                        show_badges.run_if(
                            resource_changed::<WatchStatus>.or_eager(resource_changed::<Hovering>),
                        ),
                        show_spread,
                        show_tallies,
                        show_slates,
                        show_captives,
                        show_pools,
                    )
                        .chain(),
                    (show_offered, show_given, show_picks, glow_tinted).chain(),
                    (
                        piece_aim,
                        locate_picked
                            .in_set(crate::cursor::Locate)
                            .run_if(crate::cursor::asked),
                    )
                        .chain(),
                    fence_aim,
                    hold_beside,
                    drop_pieces,
                    flip_pieces,
                    pass_pieces,
                    rise_pieces,
                    change_wood.run_if(resource_changed::<BoardWood>),
                )
                    .chain(),
            )
            .init_resource::<BoardWood>()
            .init_resource::<Drag>()
            .init_resource::<BoardOutline>()
            .init_resource::<BoardFloor>()
            .init_resource::<BoardStand>()
            .init_resource::<SideAim>()
            .init_resource::<LineAim>()
            .init_resource::<PieceAim>()
            .init_resource::<LastPicked>()
            .init_resource::<crate::cursor::Under>()
            .init_resource::<PanelAim>()
            .init_resource::<Shifted>()
            .init_resource::<crate::wheels::Shown>()
            .init_resource::<crate::tallies::Looked>()
            .init_resource::<crate::slates::Shown>()
            .add_message::<crate::slates::Clicked>()
            .init_resource::<crate::captives::Shown>()
            .init_resource::<crate::action_tray::Shown>()
            .init_resource::<crate::inscriptions::Inscriptions>()
            .init_resource::<ShowLegalMoves>()
            .init_resource::<TableOptions>()
            .init_resource::<MapLayers>()
            .add_systems(Update, (offer_options, show_layers).after(sync_board))
            .add_systems(
                PostUpdate,
                hide_pieces
                    .after(VisibilitySystems::VisibilityPropagate)
                    .before(VisibilitySystems::CheckVisibility),
            );
    }
}

/// Metres between neighbouring cells, unless the board would then be too big for the table.
pub const PITCH: f32 = 0.028;
/// The widest a board may be, so a large one still fits in front of the player.
pub const MAX_SIZE: f32 = 0.5;

/// The slab's top, and the cells cut into it, standing a little proud of the lines between them.
pub const BOARD_HEIGHT: f32 = 0.03;
/// Only just proud: higher, each line between cells is a trench walled on both sides, which
/// shadow and ambient occlusion darken, and those round the outside (walled on one side) look
/// thinner than those inside.
const CELL_HEIGHT: f32 = 0.0003;
/// The top of the cells, where pieces stand.
pub const SURFACE: f32 = BOARD_HEIGHT + CELL_HEIGHT;
/// How much of a cell is left between the lines.
pub(crate) const CELL_SCALE: f32 = 0.955;
/// The darkened cells under the cells, against the pitch. Between two cells the line is both
/// cells' margins; round the outside it would be one cell's alone, half as thick, so each is
/// grown by a margin more (they overlap between cells, unseen).
const LINE_SCALE: f32 = 2.0 - CELL_SCALE;
/// The wood round the cells, as a share of the pitch (room for the coordinates), and how round
/// the slab's top edge is.
const MARGIN: f32 = 0.85;
const RIM_RADIUS: f32 = 0.005;
/// How dark the shading of a goal's cells is at the edge, and how far in it fades (in pitches):
/// a third of the way across the cell.
const SHADE_STRENGTH: f32 = 0.75;
const SHADE_FADE: f32 = CELL_SCALE / 3.0;

/// A border round the cells (a chessboard's): where it starts and ends beyond them, in pitches,
/// short of the coordinates in the margin.
const BORDER: (f32, f32) = (0.07, 0.2);

/// The wood beyond the outermost lines of a board played on its points, in pitches: room for a
/// stone on the edge and the coordinates beyond it.
const POINTS_MARGIN: f32 = 1.2;
/// A points board's lines, and its edge's (thicker, as on a Go board), in pitches.
const LINE_WIDTH: f32 = 0.035;
const EDGE_LINE_WIDTH: f32 = 0.07;
/// A marked position's dot (a Go board's star points), across, in pitches.
const MARK_SIZE: f32 = 0.2;
/// The middle of a mark's ring from the mark's, and half its width, in pitches: clear of the
/// dot, well inside the last move's ring and thinner than it.
const MARK_RING: f32 = 0.2;
const MARK_RING_HALF: f32 = 0.02;
/// How far over the board a point a click lands on lies, so it is picked before the board.
const POINT_RAISE: f32 = 0.0003;
/// The wood round a picture board's picture (`Surface::Areas`), in pitches: a frame.
const AREAS_MARGIN: f32 = 0.45;
/// How far over the slab a picture board's picture lies: under its areas, which are where a
/// cell's top would be.
pub(crate) const PICTURE_LIFT: f32 = 0.0001;
/// How far each of a picture's layers lies over the one under it.
const LAYER_LIFT: f32 = 0.0002;
/// A portal opening on a point: a disc this far out from it, in pitches, as wide as a stone.
const PORTAL_ON_POINT: f32 = 0.4;

/// A score's dots (`trays::marks`): how far beyond the outermost positions, and how far apart,
/// in pitches; room for a ring as wide as most of a pitch round each.
const SCORE_OUT: f32 = 1.2;
const SCORE_STEP: f32 = 1.15;

/// What a game is played on: its board's spaces (cells of a shape), or the points where its
/// lines cross. The server says which positions there are and where; which of these they are
/// drawn as is this client's choice (Bingle's ADR 0124), the game's appearance saying `points`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Surface {
    Cells(CellShape),
    Points,
    /// The table itself, with no board on it: the cells are there to click and light, unseen.
    Table(CellShape),
    /// A picture on a slab, with an area of any outline for each position (`areas.rs`): a map.
    Areas,
}

impl Surface {
    pub fn of(board: &Board, look: Option<&Appearance>) -> Self {
        match look.map(|l| l.board.on) {
            Some(PlayOn::Points) => Surface::Points,
            Some(PlayOn::Table) => Surface::Table(CellShape::of(board)),
            // Only with its picture and areas: a look that leaves them out is drawn as cells.
            Some(PlayOn::Areas) if look.is_some_and(|l| l.board.areas().is_some()) => {
                Surface::Areas
            }
            _ => Surface::Cells(CellShape::of(board)),
        }
    }

    /// The height pieces stand on.
    pub fn height(self) -> f32 {
        match self {
            Surface::Cells(_) | Surface::Areas => SURFACE,
            Surface::Points => BOARD_HEIGHT,
            Surface::Table(_) => 0.0,
        }
    }

    /// How far a position's space reaches from its middle, in pitches: towards the far and near
    /// sides (`along`) or to either side. A point's is a stone's on it.
    pub fn reach(self, along: bool) -> f32 {
        match self {
            Surface::Cells(CellShape::Hexagon) | Surface::Table(CellShape::Hexagon) if along => {
                1.0 / 3f32.sqrt()
            }
            Surface::Cells(CellShape::Spot) | Surface::Table(CellShape::Spot) => 0.3,
            // What the picture does not hold is a round space beside it.
            Surface::Areas => 0.3,
            Surface::Cells(_) | Surface::Table(_) => 0.5,
            Surface::Points => 0.4,
        }
    }

    /// How far the board's wood reaches beyond its outermost spaces' edges, or its outermost
    /// points, in pitches: as the game's look says (room for what it lays there), or the
    /// usual.
    pub fn margin(self, look: Option<&Appearance>) -> f32 {
        let usual = match self {
            Surface::Points => POINTS_MARGIN,
            Surface::Cells(_) | Surface::Table(_) => MARGIN,
            Surface::Areas => AREAS_MARGIN,
        };
        match self {
            Surface::Table(_) => usual,
            _ => look.and_then(|l| l.board.margin).unwrap_or(usual),
        }
    }

    /// Where the flat of the board ends beyond the outermost position's middle, in pitches: the
    /// usual margin of wood, short of the rounded rim. A wider margin a look asks for is room
    /// for what it lays there: the coordinates keep to the lines.
    pub fn flat_to(self, along: bool, pitch: f32) -> f32 {
        let margin = match self {
            Surface::Cells(_) | Surface::Table(_) => self.reach(along) + MARGIN,
            Surface::Points => POINTS_MARGIN,
            Surface::Areas => AREAS_MARGIN,
        };
        margin - RIM_RADIUS / pitch
    }

    /// Where a coordinate goes beyond its position's middle, in pitches: half way between the
    /// position's reach and the end of the flat.
    pub fn label_at(self, along: bool, pitch: f32) -> f32 {
        (self.reach(along) + self.flat_to(along, pitch)) / 2.0
    }
}

/// Whether the positions a click would be taken on are lit. Off by default: at the start of most
/// games every position is one, and the whole board lights up. The ghost stone under the pointer
/// still shows where a click would play.
#[derive(Resource, Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct ShowLegalMoves(pub bool);

/// Which of the table's options change what the board watched shows: the escape menu's *Game
/// Options* offers only those. Its wood where something of it is made of the board's wood, its
/// coordinates where it has them, the legal moves lit where its look does not say what is lit
/// (`[play] asked`). With no board (the main screen, a card game) all of them.
#[derive(Resource, Debug, Clone, Copy, PartialEq, Eq)]
pub struct TableOptions {
    pub wood: bool,
    pub coordinates: bool,
    pub legal_moves: bool,
}

impl Default for TableOptions {
    fn default() -> Self {
        TableOptions {
            wood: true,
            coordinates: true,
            legal_moves: true,
        }
    }
}

/// The layers over a picture board (`AreaLayer`) and the pieces on it (`PiecesLayer`) the player
/// may hide, by label, as *Game Options* offers them (those of the board watched), and the labels
/// hidden, for the run.
#[derive(Resource, Debug, Default, Clone, PartialEq, Eq)]
pub struct MapLayers {
    pub offered: Vec<String>,
    /// Which of those is the pieces'.
    pub pieces: Option<String>,
    pub hidden: std::collections::BTreeSet<String>,
}

impl MapLayers {
    /// Whether a label's layers show.
    pub fn shows(&self, label: &str) -> bool {
        !self.hidden.contains(label)
    }

    /// Shows a label's layers, or hides them.
    pub fn flip(&mut self, label: &str) {
        if !self.hidden.remove(label) {
            self.hidden.insert(label.to_string());
        }
    }

    /// Whether the pieces on the board show.
    pub fn shows_pieces(&self) -> bool {
        self.pieces.as_ref().is_none_or(|label| self.shows(label))
    }
}

/// The pieces on the board are not drawn while the player has their layer hidden, whatever else
/// shows or hides one (a move being built, a scene): it is settled after Bevy has worked out what
/// is seen, and before what is drawn is chosen, so that a click goes through one too. Their
/// `Visibility` is left as it is, and marked changed once the layer is back, for Bevy to work it
/// out again.
fn hide_pieces(
    layers: Res<MapLayers>,
    mut pieces: Query<(Entity, &mut Visibility), With<PieceAt>>,
    children: Query<&Children>,
    mut seen: Query<&mut InheritedVisibility>,
    mut hidden: Local<bool>,
) {
    let hide = !layers.shows_pieces();
    if !hide && !*hidden {
        return;
    }
    *hidden = hide;
    for (piece, mut visibility) in &mut pieces {
        if !hide {
            visibility.set_changed();
            continue;
        }
        for entity in std::iter::once(piece).chain(children.iter_descendants(piece)) {
            if let Ok(mut seen) = seen.get_mut(entity) {
                seen.set_if_neq(InheritedVisibility::HIDDEN);
            }
        }
    }
}

/// A layer over the picture, by its label.
#[derive(Component, Debug, Clone, PartialEq)]
pub struct LayerOf(pub String);

/// Each layer shown or hidden as the player chose.
fn show_layers(
    layers: Res<MapLayers>,
    added: Query<(), Added<LayerOf>>,
    mut drawn: Query<(&LayerOf, &mut Visibility)>,
) {
    if !layers.is_changed() && added.is_empty() {
        return;
    }
    for (of, mut visibility) in &mut drawn {
        let want = if layers.shows(&of.0) {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
        visibility.set_if_neq(want);
    }
}

/// Says which of the table's options the board built has any use for.
fn offer_options(
    watch: Res<WatchStatus>,
    appearances: Res<Appearances>,
    roots: Query<(&BoardRoot, &Kit)>,
    mut options: ResMut<TableOptions>,
    mut layers: ResMut<MapLayers>,
) {
    let now = match (
        &watch.table,
        roots.iter().find(|(r, _)| {
            watch
                .table
                .as_ref()
                .is_some_and(|t| t.room_code == r.room_code)
        }),
    ) {
        (Some(table), Some((_, kit))) => TableOptions {
            wood: !kit.woodwork.is_empty(),
            coordinates: crate::coordinates::engraved(
                &table.info.board,
                appearances.for_game(&table.info.id),
            ),
            legal_moves: !kit.lit_when_asked,
        },
        _ => TableOptions::default(),
    };
    options.set_if_neq(now);
    let built = roots.iter().any(|(r, _)| {
        watch
            .table
            .as_ref()
            .is_some_and(|t| t.room_code == r.room_code)
    });
    let areas = watch
        .table
        .as_ref()
        .filter(|_| built)
        .and_then(|t| appearances.for_game(&t.info.id))
        .and_then(|look| look.board.areas());
    let offered: Vec<String> = areas
        .iter()
        .flat_map(|a| a.hideable())
        .map(|(label, _)| label)
        .collect();
    let pieces = areas.and_then(|a| Some(a.pieces.as_ref()?.label.clone()));
    if layers.offered != offered || layers.pieces != pieces {
        layers.offered = offered;
        layers.pieces = pieces;
    }
}

/// The wood the board is made of: one of `look::BOARD_WOODS`, chosen by the player.
#[derive(Resource, Debug, Clone, Copy, PartialEq, Eq)]
pub struct BoardWood(pub &'static str);

impl Default for BoardWood {
    fn default() -> Self {
        BoardWood(look::BOARD_WOODS[0])
    }
}

/// A board has been put on the table, centred on the origin: the camera may frame it.
#[derive(Message, Debug, Clone, Copy, PartialEq)]
pub struct BoardBuilt {
    /// Its width (X) and depth (Z), in metres, with what stands in front of it for the player
    /// (their tray).
    pub size: Vec2,
    /// The middle of that on the table (x, z): the board's, or a little nearer the player.
    pub middle: Vec2,
    /// All it has laid on the table, its slab's margin and what lies beside it too, as a box
    /// (x, z): what a camera framing it between panels keeps in view (`camera::Room`). None:
    /// `size` round `middle`.
    pub extent: Option<Rect>,
}

/// Where every position of a board is on the table.
#[derive(Debug, Clone, PartialEq)]
pub struct Layout {
    /// Metres per layout unit: the distance between neighbours.
    pub pitch: f32,
    /// Each position's centre on the table plane (y = 0), the board centred on the origin.
    pub centres: HashMap<String, Vec3>,
    /// The width (X) and depth (Z) its cells cover, with the space between its boards.
    pub size: Vec2,
    /// The positions of each board it is (`parts`): one for most games, two for Alice chess's.
    pub parts: Vec<Vec<String>>,
}

/// Empty layout units between the cells of two boards side by side: room for the margin of each
/// and a strip of table between them.
const BOARDS_APART: f32 = 3.0;

/// The positions of each board a game is played on, in the order the server lists them: the
/// API's `boards` for a game on several side by side (Alice chess), with any position none of
/// them has as one more; or all of them, as one board.
pub fn parts(board: &Board) -> Vec<Vec<BoardPosition>> {
    if board.boards.len() < 2 {
        return vec![board.positions.clone()];
    }
    let by_id: HashMap<&str, &BoardPosition> =
        board.positions.iter().map(|p| (p.id.as_str(), p)).collect();
    let mut out: Vec<Vec<BoardPosition>> = board
        .boards
        .iter()
        .map(|b| {
            b.positions
                .iter()
                .filter_map(|id| by_id.get(id.as_str()).map(|p| (*p).clone()))
                .collect::<Vec<_>>()
        })
        .filter(|part| !part.is_empty())
        .collect();
    let listed: std::collections::HashSet<&str> = board
        .boards
        .iter()
        .flat_map(|b| b.positions.iter().map(String::as_str))
        .collect();
    let rest: Vec<BoardPosition> = board
        .positions
        .iter()
        .filter(|p| !listed.contains(p.id.as_str()))
        .cloned()
        .collect();
    if !rest.is_empty() {
        out.push(rest);
    }
    out
}

/// The least and greatest layout coordinates of `positions`.
fn bounds(positions: &[BoardPosition]) -> (Vec2, Vec2) {
    positions.iter().fold(
        (Vec2::splat(f32::INFINITY), Vec2::splat(f32::NEG_INFINITY)),
        |(lo, hi), p| {
            let v = Vec2::new(p.x, p.y);
            (lo.min(v), hi.max(v))
        },
    )
}

impl Layout {
    /// A board's positions laid out on the table, each of its boards (`parts`) set apart from
    /// the next by `BOARDS_APART`, and the size of a cell that of the largest board alone: two
    /// boards side by side are each as big as one would be. Or, for a game whose look makes
    /// its board a picture with areas (`Surface::Areas`), each where its area says its pieces
    /// stand (`Layout::on_areas`). **The one place a game's positions are put on the table**:
    /// whatever needs to know where one is asks here with the game's look, or reads the layout
    /// the board was built with.
    pub fn of(board: &Board, look: Option<&Appearance>) -> Self {
        if let Some(areas) = look.and_then(|l| l.board.areas()) {
            return Layout::on_areas(board, areas);
        }
        if board.boards.len() < 2 {
            return Layout::new(&board.positions);
        }
        let parts = parts(board);
        let boxes: Vec<(Vec2, Vec2)> = parts.iter().map(|p| bounds(p)).collect();
        let mut moved = Vec::with_capacity(board.positions.len());
        let mut largest: f32 = 0.0;
        for (part, (lo, hi)) in parts.iter().zip(&boxes) {
            // Moved on by the space between boards once for each board wholly before it, along
            // the way they are side by side.
            let before = |axis: fn(Vec2) -> f32| {
                boxes
                    .iter()
                    .filter(|(_, other_hi)| axis(*other_hi) < axis(*lo) - 0.5)
                    .count() as f32
            };
            let shift = Vec2::new(before(|v| v.x), before(|v| v.y)) * BOARDS_APART;
            largest = largest.max((*hi - *lo + 1.0).max_element());
            moved.extend(part.iter().map(|p| BoardPosition {
                x: p.x + shift.x,
                y: p.y + shift.y,
                ..p.clone()
            }));
        }
        let mut layout = Layout::spread(&moved, largest);
        layout.parts = parts
            .iter()
            .map(|part| part.iter().map(|p| p.id.clone()).collect())
            .collect();
        layout
    }

    /// Lays a board's positions out on the table: layout x to the right (+X), layout y (which
    /// grows downwards) towards the player (+Z), so the top of the board is the far side. One
    /// board, as the positions are; `Layout::of` sets a game's boards apart.
    pub fn new(positions: &[BoardPosition]) -> Self {
        let (min, max) = bounds(positions);
        let mut layout = Layout::spread(positions, (max - min + 1.0).max_element());
        layout.parts = vec![positions.iter().map(|p| p.id.clone()).collect()];
        layout
    }

    /// A picture board's positions: each where its area says its pieces stand, on the picture
    /// as large as the look lays it (wider than `MAX_SIZE`, if it says), and one the look
    /// gives no area in a row beyond the picture's far side (`areas::spare`), in the order the
    /// server lists them. The pieces are their models' size (the full pitch), and the board is
    /// one board, whatever the server's `boards`: the picture is the look's.
    fn on_areas(board: &Board, look: &appearance::AreasLook) -> Self {
        let canvas = Canvas::of(look);
        let on_table = |v: Vec2| Vec3::new(v.x, 0.0, v.y);
        let mut centres: HashMap<String, Vec3> = HashMap::new();
        let mut spare: Vec<&str> = Vec::new();
        for p in &board.positions {
            match look.stand_of(&p.id) {
                Some(stand) => {
                    centres.insert(p.id.clone(), on_table(canvas.at(stand)));
                }
                None => spare.push(&p.id),
            }
        }
        let row = areas::spare(&canvas, spare.len(), PITCH);
        // What it covers either side of the table's middle, which the picture is centred on.
        let reach = row
            .iter()
            .map(|at| at.abs() + PITCH / 2.0)
            .fold(canvas.size / 2.0, Vec2::max);
        centres.extend(
            spare
                .iter()
                .zip(&row)
                .map(|(id, at)| (id.to_string(), on_table(*at))),
        );
        Layout {
            pitch: PITCH,
            centres,
            size: reach * 2.0,
            parts: vec![board.positions.iter().map(|p| p.id.clone()).collect()],
        }
    }

    /// `positions` on the table, centred on the origin, a cell as large as fits a board `span`
    /// units across in `MAX_SIZE`.
    fn spread(positions: &[BoardPosition], span: f32) -> Self {
        if positions.is_empty() {
            return Layout {
                pitch: PITCH,
                centres: HashMap::new(),
                size: Vec2::ZERO,
                parts: Vec::new(),
            };
        }
        let (min, max) = bounds(positions);
        let pitch = PITCH.min(MAX_SIZE / span);
        let middle = (min + max) / 2.0;
        let centres = positions
            .iter()
            .map(|p| {
                let v = (Vec2::new(p.x, p.y) - middle) * pitch;
                (p.id.clone(), Vec3::new(v.x, 0.0, v.y))
            })
            .collect();
        Layout {
            pitch,
            centres,
            // One unit more than the span: the cells at the edges are a whole cell wide.
            size: (max - min + 1.0) * pitch,
            parts: Vec::new(),
        }
    }
}

/// Which of a chessboard's two materials each position is: 0 for the corner nearest the player
/// on the left (a chessboard's a1, dark) and every other position from there, 1 for the rest, by
/// the positions' layout coordinates.
pub fn by_turns(positions: &[BoardPosition]) -> HashMap<String, usize> {
    let left = positions.iter().map(|p| p.x).fold(f32::INFINITY, f32::min);
    let near = positions
        .iter()
        .map(|p| p.y)
        .fold(f32::NEG_INFINITY, f32::max);
    positions
        .iter()
        .map(|p| {
            let steps = ((p.x - left) + (near - p.y)).round() as i64;
            (p.id.clone(), steps.rem_euclid(2) as usize)
        })
        .collect()
}

/// The shape of a board's cells, from its kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CellShape {
    Hexagon,
    Square,
    Spot,
}

impl CellShape {
    pub fn of(board: &Board) -> Self {
        match board.kind.as_str() {
            "hex" => CellShape::Hexagon,
            "grid" => CellShape::Square,
            _ => CellShape::Spot,
        }
    }

    /// A cell's shape `size` across, flat on y = 0 and facing up.
    pub(crate) fn flat(self, size: f32) -> Mesh {
        match self {
            CellShape::Hexagon => RegularPolygon::new(size / 3f32.sqrt(), 6).mesh().build(),
            CellShape::Square => Rectangle::new(size, size).mesh().build(),
            CellShape::Spot => Circle::new(size * 0.3).mesh().build(),
        }
        .rotated_by(Quat::from_rotation_x(-FRAC_PI_2))
    }

    /// A cell's mesh, standing on y = 0, `scale` of the full size that would touch its neighbours.
    fn mesh(self, pitch: f32, scale: f32, height: f32) -> Mesh {
        let size = pitch * scale;
        match self {
            // Neighbours are one pitch apart across flat sides, so the hexagon's inradius is half
            // a pitch. Its points are towards the far and near sides, as the layout's rows are.
            CellShape::Hexagon => {
                Extrusion::new(RegularPolygon::new(size / 3f32.sqrt(), 6), height)
                    .mesh()
                    .build()
                    .rotated_by(Quat::from_rotation_x(-FRAC_PI_2))
            }
            CellShape::Square => Cuboid::new(size, height, size).mesh().build(),
            CellShape::Spot => Cylinder::new(size * 0.3, height).mesh().build(),
        }
        .translated_by(Vec3::Y * height / 2.0)
    }
}

/// What the scene shows, so the board is built again only when the game changes, or the seat
/// that sits in front of it (`seating.rs`).
#[derive(Component, Default)]
pub struct BoardRoot {
    room_code: String,
    front: usize,
}

/// A piece on the board, by what it is and where.
#[derive(Component, Debug, Clone, PartialEq, Eq)]
pub(crate) struct PieceAt {
    cell: String,
    layer: usize,
    piece: PieceOnBoard,
    /// How much stands under it in its stack, in micrometres at the full pitch: a piece is put
    /// down again when what is under it changes height.
    under: u32,
    /// For a die standing for its whole stack (`PieceLook::die`), the number it shows, which
    /// is how many the stack is; 0 for any other piece.
    showing: u8,
    /// For one of a crowd (`crowd.rs`): where it stands from its position's middle (x, z), in
    /// micrometres on the table, and how large it is against its full size, in parts of ten
    /// thousand. The middle and 10,000 for any other piece.
    aside: (i32, i32),
    small: u32,
    /// How many pieces it stands for: in a crowd, those of its kind and color at its position
    /// (`layer` is then the last of them); one anywhere else.
    many: u32,
    /// Whether it stands on the piece a badge of its position is drawn as (`badges.rs`), and
    /// not among the crowd: a model of its own, beside the one of its kind and color there.
    on_badge: bool,
    /// For one of a crowd, which of those of its kind and color at its position it is, in the
    /// order they stand (`crowd::groups`); 0 for any other piece.
    nth: u32,
}

impl PieceAt {
    /// How large one of a crowd is against its full size; 1 for any other piece.
    fn shrunk(&self) -> f32 {
        self.small as f32 / 1e4
    }

    /// Whether it is the same model as `other` in a crowd, standing elsewhere there or another
    /// size: of the same kind and color at the same position, and the same one of them
    /// (`nth`), or the one on a badge's piece. It is moved where it now stands, not taken away
    /// and put down again.
    fn same_of_crowd(&self, other: &PieceAt) -> bool {
        self.cell == other.cell
            && self.piece == other.piece
            && self.on_badge == other.on_badge
            && self.nth == other.nth
    }
}

/// What is drawn over the board without knowing its pieces stands on (`arcs.rs`), in metres:
/// the height pieces stand on, how tall the tallest kind of them is, and the distance between
/// neighbouring positions. On the board's root, whose space the layout's centres are in.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct Footing {
    pub surface: f32,
    pub tallest: f32,
    pub pitch: f32,
}

/// A position of the board, which is lit while a click on it would be taken (`highlight::Lit`:
/// how that looks is `highlight.rs`'s).
#[derive(Component)]
struct Cell {
    id: String,
}

/// A see-through piece: part of the move being built, or where a click would put one.
#[derive(Component)]
struct Ghost;

/// A piece of a move sent and not yet played, shown solid where it goes: what arrives there when
/// it is played is not dropped in again.
#[derive(Component)]
struct Sent(String);

/// The mark on the cell of the last move.
#[derive(Component)]
struct LastMoveMark;

/// How thick the generic piece is (`assets-src/blender/stones.py`), at the full pitch, should
/// its model not say.
const STONE_THICKNESS: f32 = 0.0088;
/// A block set down square to the board by hand: how far from true it may be turned, either
/// way, and how far from its position's middle it may lie, each way across the board (metres at
/// the full pitch). Enough that the blocks of a stack do not line up; too little for one to
/// leave its space.
const SQUARE_OFF: f32 = 0.08;
const SQUARE_ASIDE: f32 = 0.0013;
/// How far from true a piece looking across the board may be turned, either way.
const FORWARD_OFF: f32 = 0.09;
/// The way a piece that looks at the seat in front (`Stands::Front`) looks, as a turn about the
/// vertical from the first seat's way across the board: towards the player's side (+z), where
/// the seat in front sits whoever it is (`seating.rs`). Every such piece looks this way
/// wherever it stands, not turned to a point (plan, 2026-12-14).
pub const FRONT: f32 = PI;

/// A piece on its way down to where it was played.
#[derive(Component)]
struct Dropping {
    timer: Timer,
    to: f32,
}

pub const DROP_HEIGHT: f32 = 0.06;
const DROP_TIME: Duration = Duration::from_millis(280);

/// A piece passing by portal from one of the game's boards to another (`portal::Passage`): it
/// comes down onto the position of its own board it moved to (`first`, where it is when there),
/// sinks there by `depth`, and rises at `rest`, on the same position of the other board, in
/// place of its `Rest` until it is done. It is done at once when another move has been played
/// since (`seq`, the moves played when it began).
#[derive(Component, Debug, Clone)]
struct Passing {
    passage: Passage,
    secs: f32,
    first: Transform,
    rest: Transform,
    depth: f32,
    seq: u64,
}

/// A piece put on the board by an action its look says it rises by (`PieceLook::rises`): it
/// rises out of a portal opened where it arrives (`portal::Emergence`), or out of a sea that
/// floods its area (`awakens`, `sea.rs`), up from `depth` under `rest`, in place of its `Rest`
/// until it is done, playing its `rises` as it starts up. It is done at once when another move
/// has been played since (`seq`).
#[derive(Component, Debug, Clone)]
struct Rising {
    emergence: portal::Emergence,
    secs: f32,
    rest: Transform,
    depth: f32,
    seq: u64,
    started: bool,
    awakens: bool,
}

/// How long after a move is shown the portal a piece rises out of starts opening: as long as
/// whoever calls it up takes to raise a hand (`rig::CALLS`).
const CALL_LEAD: f32 = 0.5;

/// How much wider than the piece the portal it rises out of is.
const RISE_ROOM: f32 = 1.5;

/// A portal a passage opened, closed at once when another move has been played since (the
/// moves played when it opened).
#[derive(Component, Debug, Clone, Copy)]
struct PassagePortal(u64);

/// A kind of piece as the board draws it.
#[derive(Debug, Clone)]
struct PieceKit {
    mesh: Handle<Mesh>,
    /// How large it is drawn against its model, at the full pitch (`PieceLook::scale`: its
    /// look's `size`, or 1). **Every number below is the piece's as drawn, this already in
    /// it**, and whatever puts one somewhere scales it by `Kit::drawn`, which has it too:
    /// nothing reads the model's own numbers again, so nothing is left at the model's size.
    size: f32,
    /// Where its foot is below its origin, and how tall it is, at the full pitch.
    foot: f32,
    height: f32,
    /// How high above its foot what stands on it is put, at the full pitch: its height, or
    /// lower where its look says (`PieceLook::rests_at`: a cup a ball sits in). Every stack,
    /// pile and piece put on another is raised by this, and nothing else.
    rests: f32,
    /// The corners of the box it fills about its origin, at the full pitch: the room it takes
    /// on the table (a seat's supply, a tile's outline, the light round it on a point).
    low: Vec3,
    high: Vec3,
    stands: Stands,
    /// What it is made of, when that is not its seat's material, and the same see-through.
    material: Option<Handle<StandardMaterial>>,
    ghost: Option<Handle<StandardMaterial>>,
    /// For a piece of a material of its own whose parts the seats' looks give materials of
    /// theirs (`SeatLook::parts`): that material again for each such color word, solid and
    /// see-through, as `Kit::dress` knows it, so a piece wearing it is dressed as its seat's.
    worn: HashMap<String, PartMaterial>,
    /// Its two sides, for a piece of two sides (`sides.rs`): `mesh` is then its upper half.
    sides: Option<SidesKit>,
    /// Its model's parts after the first (an inlay, a trim), each its mesh and what it is made
    /// of: `mesh` is then its first part. None for a piece of two sides.
    parts: Vec<PartKit>,
    /// A box of its model's size, which a click is found on in place of the model itself
    /// (`SimplifiedMesh`): Bevy's ray cast passes through a model's smallest triangles (an
    /// engraving's, in metres), so a tile lying face up could not be clicked on its face. It
    /// is the model's own, since it is on the piece and so drawn as large as the piece is.
    hit: Handle<Mesh>,
    /// Whether a stack of it is drawn as one die showing its count (`PieceLook::die`).
    die: bool,
    /// The actions that put it on the board by a portal (`PieceLook::rises`), or out of a sea
    /// (`PieceLook::sea`), in a blizzard (`PieceLook::blizzard`), out of the ice
    /// (`PieceLook::icebound`), out of the dark (`PieceLook::umbra`), out of a mire
    /// (`PieceLook::mire`), in a masque (`PieceLook::masque`) or out of an abyss
    /// (`PieceLook::abyss`).
    rises: Vec<String>,
    awakens: Option<crate::sea::Element>,
    /// The ground it breaks up through where it goes and destroys something (`PieceLook::breach`).
    breaches: Option<crate::appearance::BreachLook>,
    /// Where its eyes are on its model, for a blizzard, the dark, a masque or an abyss, or its maw,
    /// for a mire (`PieceLook::eyes`).
    eyes: Vec<Vec3>,
    /// Whether its look gives it a clip for being taken (`rig::TAKEN`): taken off the table, it
    /// plays it where it stood before it goes (`Leaving`).
    falls: bool,
    /// Whether its model has the second set of texture coordinates a wood reads its relief from.
    second_uvs: bool,
}

/// A part of a piece's model after its first: its mesh, the material its look gives it
/// whoever's piece it is, and the one each seat's look gives it, by color word. A part given
/// neither is of the piece's own material.
#[derive(Debug, Clone)]
struct PartKit {
    mesh: Handle<Mesh>,
    own: Option<PartMaterial>,
    seats: HashMap<String, PartMaterial>,
    /// Its own material is a flame (`flame.rs`): it moves, so no line is drawn round it.
    burns: bool,
}

/// What a part is made of, and the same see-through.
#[derive(Debug, Clone)]
struct PartMaterial {
    solid: Handle<StandardMaterial>,
    ghost: Handle<StandardMaterial>,
}

impl PartKit {
    /// The material of this part on a piece wearing `piece`, which is the color word's
    /// (`Kit::dress`), see-through or not, if it is any seat's.
    fn material(
        &self,
        piece: &Handle<StandardMaterial>,
        seat: Option<&(String, bool)>,
    ) -> Handle<StandardMaterial> {
        let theirs = seat.and_then(|(word, _)| self.seats.get(word));
        match self.own.as_ref().or(theirs) {
            Some(made) if seat.is_some_and(|(_, see_through)| *see_through) => made.ghost.clone(),
            Some(made) => made.solid.clone(),
            None => piece.clone(),
        }
    }
}

/// A piece with parts of their own, dressed (`dress_parts`): the children drawing them.
#[derive(Component)]
struct Parts(Vec<Entity>);

/// A piece of two sides as the board draws it: its model's lower half (the upper is
/// `PieceKit::mesh`), each part's material, solid and see-through, and whether each color
/// word's pieces have the second part's side up.
#[derive(Debug, Clone)]
struct SidesKit {
    under: Handle<Mesh>,
    solid: [Handle<StandardMaterial>; 2],
    ghost: [Handle<StandardMaterial>; 2],
    turned: HashMap<String, bool>,
}

/// A piece of two sides, dressed (`dress_sides`): the child drawing its lower half.
#[derive(Component)]
struct Sides {
    under: Entity,
}

/// A piece of two sides turning over where it lies, its new side coming up (`sides::flip_pose`),
/// in place of its `Rest` until it is done.
#[derive(Component)]
struct Flipping {
    rest: Transform,
    axis: Vec3,
    lift: f32,
    delay: f32,
    secs: f32,
}

/// The outline on the table (x, z) of the board being shown, its margin round the cells too:
/// what lies beside it (the move tiles) keeps clear of it. Empty with no board.
#[derive(Resource, Debug, Default, Clone, PartialEq)]
pub struct BoardOutline(pub Vec<Vec2>);

/// Where the board being shown lies open, as a box on the table (x, z): the hollow its picture is
/// sunk in, inside the border that stands round it, else all its slab covers. What a scene puts on
/// the board goes no farther (`sea::Spread::floor`), or it would go through that border. None with
/// no board.
#[derive(Resource, Debug, Default, Clone, Copy, PartialEq)]
pub struct BoardFloor(pub Option<Rect>);

/// What the board being shown has laid on the table beside it (bowls, supplies, trays, the
/// score's dots, a move card at the side), each as the box it covers (x, z): what else stands
/// there (the chess clock) keeps clear of them. The stock and the bowl of fences, at the first
/// seat's left, are left out: nothing else stands there. Empty with no board.
#[derive(Resource, Debug, Default, Clone, PartialEq)]
pub struct BesideBoard(pub Vec<Rect>);

/// The meshes and materials of the board being shown.
#[derive(Component)]
struct Kit {
    /// Where every position of the board is on the table, as it was built (`Layout::of`).
    layout: Layout,
    /// The generic piece, and each kind the game's look gives a model, by its id.
    stone: PieceKit,
    pieces: HashMap<String, PieceKit>,
    /// The models are made for the full pitch; a smaller board's pieces are smaller.
    scale: f32,
    /// Each color word's material, and the way its seat looks across the board (a turn about
    /// the vertical from the first seat's, which looks to the far side).
    materials: HashMap<String, Handle<StandardMaterial>>,
    facing: HashMap<String, f32>,
    /// A piece of the move being built, in this client's seat's color.
    ghost: Handle<StandardMaterial>,
    /// The materials made of the board's wood, to build again when another is chosen.
    woodwork: Vec<(Handle<StandardMaterial>, MaterialSpec)>,
    /// The height pieces stand on.
    surface: f32,
    /// How much higher than `surface` a position's pieces stand, at the full pitch, where they
    /// do: one beside a picture that lies sunk below the board's top (`AreasLook::sunk`).
    raised: HashMap<String, f32>,
    /// The kind of piece what a move aims is shown as, if the game's look says.
    aimed: Option<String>,
    /// The actions whose selections' positions are always lit, where the game's look says
    /// (`[play] lit`): lit whether the player lights the legal moves or not.
    always_lit: Vec<String>,
    /// Whether the positions are lit whenever a click on one is all the turn can go on by, where
    /// the game's look says (`[play] asked`): lit whether the player lights the legal moves or not.
    lit_when_asked: bool,
    /// A sacrifice, as the game's look says on its action panel (`OfferLook`): the actions
    /// that offer up a piece of the seat's own, and the choices that take those offered.
    offer: crate::appearance::OfferLook,
    /// What the game's look says of a piece given up (`GivesLook`), and nothing else of its
    /// action panel.
    panel: crate::appearance::ActionPanelLook,
    /// The piece a choice stands for where its selections name none, by the choice's value, as
    /// the game's look says on its action panel (`ActionIcon::pieces`): what a move of it is
    /// shown putting down.
    choice_pieces: HashMap<String, String>,
    /// The kind of piece a move of each kind leaves where it started, where the game's look
    /// says (a disc dropped in a ring that moves on).
    leaves: HashMap<String, String>,
    /// Where a stone taken from each color's bowl waits, by color word.
    bowls: HashMap<String, Vec3>,
    /// Each seat's supply beside the board, by its color word, and each kind of piece's pool;
    /// how far the supply reaches to either side, for the camera.
    supply: HashMap<String, Vec<SupplyPool>>,
    pools: HashMap<String, String>,
    beside: f32,
    /// How walls between positions are drawn and put down, for a game whose look has fences.
    fences: Option<FenceKit>,
    /// The mouth of the bag the pieces are drawn from, for a game whose look has one.
    bag: Option<Vec3>,
    /// The board's playing area's outline (its cells', or its points'), for what is held to
    /// stay over while the pointer is off the board.
    edge: Vec<Vec2>,
    /// The slab's own outline, its margin round the playing area too: what lies beside the
    /// board keeps clear of it (`BoardOutline`).
    outline: Vec<Vec2>,
    /// Where it lies open, inside the border its picture is sunk in (`BoardFloor`).
    floor: Option<Rect>,
    /// Where each seat's side of the slab is, in the order they sit, for a look that has the
    /// board stand on a pedestal (`environment::Stand::sides`): none for a seat with no place.
    sides: Vec<Option<(Vec2, f32)>>,
    /// What lies beside the board, as boxes on the table (`BesideBoard`).
    taken: Vec<Rect>,
    /// The width (X) and depth (Z) the camera frames: the board's, or the middle of the table
    /// for a game with no board.
    size: Vec2,
    /// A game with no board: its cells, unseen, are raised to the top of what stands on them,
    /// so a cell lit there is lit on top (`raise_cells`).
    on_table: bool,
    /// Each kind of piece's color word, for a game whose pieces have their own (Blooms').
    piece_color: HashMap<String, String>,
    /// Each color word's see-through material.
    ghosts: HashMap<String, Handle<StandardMaterial>>,
    /// Which color word each of the materials a piece is given is, and whether it is the
    /// see-through one: how a piece of two sides is dressed (`dress_sides`), and a piece's
    /// parts (`dress_parts`), wherever it was made.
    dress: HashMap<AssetId<StandardMaterial>, (String, bool)>,
    /// Each seat's tray, in seat order, for a game that counts what each captures (none
    /// otherwise); the pool the count is kept in; how big the pieces in them are.
    trays: Vec<Tray>,
    counter: String,
    tray_scale: f32,
    /// A score kept on dots on the board's margin in place of trays, for a game whose look
    /// says: the view's counter, and the kind of piece of a seat's own that goes on a dot.
    score: Option<(String, String)>,
    /// How far towards the player what lies before the first seat reaches (its tray, its
    /// board of words), and how far away from them what lies before the seats across the
    /// table does (their boards of words), where it is beyond the board itself.
    front: f32,
    far: f32,
    /// How each key of the view's tints is drawn, for a game whose look says (`tints.rs`).
    tints: HashMap<String, TintKit>,
    /// The keys of the view's tints whose position's piece glows, and the glow's color
    /// (`glow_tinted`), for a game whose look says.
    tint_glows: HashMap<String, Vec4>,
    /// How each badge of the view's is drawn, by its key, for a game whose look says
    /// (`badges.rs`).
    badges: HashMap<String, BadgeKit>,
    /// What both seats have still to place, beside the board, for a game whose look says.
    stock: Option<StockKit>,
    /// The outline of a portal on a position, for a game on several boards whose look says a
    /// piece passes between them by portal (`portal.rs`); none otherwise.
    portal: Option<Vec<Vec2>>,
    /// How the pieces at one position stand side by side, for a game whose look says they do
    /// (`[board] gather = "crowd"`); none where they are a stack.
    crowd: Option<CrowdKit>,
}

/// Several pieces at one position standing side by side (`crowd.rs`): how small they may be
/// drawn against their full size, how far each position reaches from where its pieces stand
/// (in metres: an area's `room`, by its id, and `room` for any other, a cell's own), and the
/// colors in the seats' order.
struct CrowdKit {
    least: f32,
    rooms: HashMap<String, f32>,
    room: f32,
    colors: Vec<String>,
}

/// The space between the top of a piece that stands for several and the number over it, at
/// the full pitch, and a figure's cell there (`counts::Counted`): its figures about a quarter
/// of a pitch high, as the coordinates are.
const COUNT_OVER: f32 = 0.003;
const COUNT_SIZE: f32 = 0.012;
/// What is written before the foot of a badge's piece (`Kit::tagged`): how large a figure's cell
/// is against how wide the piece is, and within what in metres; and how far its middle is beyond
/// the piece's edge and over its foot, in cells.
const TAG_SIZE: f32 = 0.5;
const TAG_LEAST: f32 = 0.004;
const TAG_MOST: f32 = 0.014;
const TAG_CLEAR: f32 = 0.22;
const TAG_OVER: f32 = 0.4;

/// How the positions the view tints with one key are drawn: a piece laid there (a tile), lit
/// as a cell is while a click there would be taken (its outline in its own space); or a stamp
/// printed there.
enum TintKit {
    Laid {
        piece: String,
        outline: Outline,
    },
    Stamp {
        mesh: Handle<Mesh>,
        material: Handle<StandardMaterial>,
    },
}

/// The view's count of what both seats have still to place (`ext.view.<counts>`), and where each
/// kind's pieces lie beside the board.
struct StockKit {
    counts: String,
    slots: Vec<(String, Vec<Vec2>)>,
}

/// A tint drawn on a position: where, and its key.
#[derive(Component, Debug, Clone, PartialEq, Eq)]
struct TintAt {
    cell: String,
    key: String,
}

/// What the view marks the positions with: the key each is tinted with, and the badges on
/// each. A piece a tint lays on a position, and one a badge is drawn as where the pieces are
/// a stack, is under what stands there (`Kit::floor`); a badge's piece stands among the
/// pieces of a crowd (`Kit::crowded`). And the view itself, which says what stands on a
/// badge's piece in a map the look names (`BadgeKit::carries`).
struct Marks<'a> {
    tints: BTreeMap<String, String>,
    badges: BTreeMap<String, Vec<String>>,
    view: &'a serde_json::Value,
    /// The view of the move being built, by the positions read from it in place of `view`
    /// (`Marks::during`).
    stayed: BTreeMap<String, &'a serde_json::Value>,
}

impl<'a> Marks<'a> {
    fn of(position: &'a Position) -> Self {
        Self {
            tints: position.tints(),
            badges: position.badges(),
            view: &position.ext["view"],
            stayed: BTreeMap::new(),
        }
    }

    /// The marks while the move being built (`turn`) goes on: the position's own, but where a
    /// selection made is done with a piece where it stands (`LegalSelection::stays`: it goes onto
    /// a post there, or steps off it), those the server's preview has there. The piece is then
    /// seen on the post, or off it, at once.
    fn during(position: &'a Position, turn: Option<&'a Turn>) -> Self {
        let mut marks = Self::of(position);
        let Some((after, made)) = turn.and_then(Turn::preview_of) else {
            return marks;
        };
        let badges = after.badges();
        for cell in made
            .iter()
            .filter(|s| s.stays())
            .filter_map(|s| s.to.as_deref())
        {
            match badges.get(cell) {
                Some(on) => marks.badges.insert(cell.to_string(), on.clone()),
                None => marks.badges.remove(cell),
            };
            marks.stayed.insert(cell.to_string(), &after.ext["view"]);
        }
        marks
    }

    /// The kind of piece the view names for `cell` in its map `kinds`.
    fn kind_at(&self, kinds: &str, cell: &str) -> Option<&'a str> {
        let view: &'a serde_json::Value = self.stayed.get(cell).copied().unwrap_or(self.view);
        view[kinds][cell].as_str()
    }
}

/// How a badge of the view's is drawn: the piece of the look it is, and, where one piece of
/// its position stands on that, the name of the view's map that says its kind by position,
/// and its color (`appearance::CarriesLook`); and what is heard as it comes and goes.
#[derive(Debug, Clone)]
struct BadgeKit {
    piece: String,
    carries: Option<(String, String)>,
    sounds: appearance::BadgeSounds,
    /// The badge whose piece it goes over (`appearance::BadgeLook::covers`).
    covers: Option<String>,
    /// Where it lies on a position that has a place for it (`appearance::BadgeLook::at`): how far
    /// from where the position's pieces stand, across and towards the front, in metres.
    apart: BTreeMap<String, Vec2>,
    /// What is written before its foot, by position (`appearance::BadgeLook::labels`).
    labels: BTreeMap<String, String>,
}

/// The pieces of a position that stand side by side, with what its badges are drawn as
/// (`Kit::crowded`).
struct Stood {
    /// The models that stand for the position's pieces (`crowd::groups`), without those on
    /// a badge's piece.
    groups: Vec<crowd::Group>,
    /// Where each of `groups` stands, and how small they all are.
    crowd: crowd::Crowd,
    /// Each badge's piece, in `Kit::badges_at`'s order: where it stands, and the piece of the
    /// position that stands on it, by its place in the position's list.
    badges: Vec<(Vec2, Option<usize>)>,
}

/// A badge drawn on a position as a piece of the look's: where, its key, and how it stands
/// there, as a `PieceAt` says it of a piece (`under`, and `aside` and `small` for one that
/// stands in a crowd).
#[derive(Component, Debug, Clone, PartialEq, Eq)]
struct BadgeAt {
    cell: String,
    key: String,
    under: u32,
    aside: (i32, i32),
    small: u32,
}

/// The kind of piece something on the board is, by its id in the look, where its mesh does
/// not say: several kinds may be of one model, and differ in what its parts after the first
/// are made of (`dress_parts`).
#[derive(Component, Debug, Clone, PartialEq, Eq)]
struct OfKind(String);

/// A piece of the stock beside the board: its kind, and its place in the kind's column.
#[derive(Component, Debug, Clone, PartialEq, Eq)]
struct InStock {
    kind: String,
    index: usize,
}

/// A piece taken from the stock: lifted over its place there, or (once placed) carried to its
/// position.
#[derive(Component, Debug, Clone, PartialEq, Eq)]
struct FromStock {
    kind: String,
    cell: Option<String>,
}

/// Fences: one's mesh and material, where its foot is below its middle (metres at the full
/// pitch), where one taken from the bowl waits (over its rim), the side of its square each
/// fence-building choice puts it on (a step to the neighbour beyond).
struct FenceKit {
    mesh: Handle<Mesh>,
    material: Handle<StandardMaterial>,
    foot: f32,
    over: Vec3,
    sides: HashMap<String, Vec2>,
    /// What a click on the bowl takes up, and on the fence in hand puts back.
    take: Vec<Gesture>,
}

/// The space between the bowl of fences and the board, or what stands beside it.
const FENCE_BOWL_GAP: f32 = 0.012;

/// The space between a game's bag and the board, or what stands beside it.
const BAG_GAP: f32 = 0.014;
/// A piece drawn from the bag: how small it is as it comes out of the gathered mouth (it grows
/// to its size on the way), how long after the one before it sets off, how long it takes over,
/// and how far it is raised over the mouth first (metres at the full pitch).
const DRAWN_SMALL: f32 = 0.55;
const DRAWN_EACH: f32 = 0.22;
const DRAWN_ACROSS: f32 = 0.5;
const DRAWN_OVER: f32 = 0.03;

/// A see-through fence on the side a click would put the one taken on.
#[derive(Component)]
struct FenceGhost;

/// A wall the position has, drawn as a fence, by its name (`fences::key`).
#[derive(Component, Debug, Clone, PartialEq, Eq)]
struct WallAt(String);

/// A fence taken from the bowl: waiting over it, or (once a side is chosen) put on that side,
/// named as the wall it makes.
#[derive(Component, Debug, Clone, PartialEq, Eq)]
struct HeldFence(Option<String>);

/// One pool of a seat's supply: its id, the kind of piece a click on it takes, where each of
/// its pieces stands, and how high they stand.
struct SupplyPool {
    id: String,
    piece: String,
    slots: Vec<Transform>,
    height: f32,
    /// A pile of what the seat has drawn from the game's bag: a piece that joins it comes out
    /// of the bag.
    piled: bool,
    /// The seat's number; the view's counter that says how many it has, when the reserves do
    /// not (`[supply]`); and the choice a click on it makes.
    seat: u32,
    counter: Option<String>,
    take: Gesture,
}

impl SupplyPool {
    /// How many the seat of color word `color` has in it, as the position says.
    fn count(&self, table: &Table, color: &str) -> usize {
        let state = &table.state.state;
        match &self.counter {
            Some(id) => state.view_counter(self.seat, id).unwrap_or(0) as usize,
            None => state.count(color, &self.id) as usize,
        }
    }
}

/// A piece of a seat's supply (by its color word), of a pool, and its place in the line.
#[derive(Component, Debug, Clone, PartialEq, Eq)]
struct InSupply {
    color: String,
    pool: String,
    index: usize,
}

/// What a piece lying beside the board is of, for whoever says what is under the pointer
/// (`piece_words.rs`).
#[derive(SystemParam)]
pub struct Supplies<'w, 's> {
    kits: Query<'w, 's, &'static Kit, With<BoardRoot>>,
    pieces: Query<'w, 's, &'static InSupply>,
}

impl Supplies<'_, '_> {
    /// The pool `entity` is a piece of, as `color/pool`: the kind of piece a click on it takes,
    /// and how many the position shown says its seat has left. None for anything else.
    pub fn of(&self, table: &Table, entity: Entity) -> Option<(String, String, usize)> {
        let piece = self.pieces.get(entity).ok()?;
        let source = format!("{}/{}", piece.color, piece.pool);
        let pool = self.kits.single().ok()?.supply_pool(&source)?;
        Some((source, pool.piece.clone(), pool.count(table, &piece.color)))
    }
}

/// Where a board's positions and pieces are on the table, for what aims the camera at them
/// (`aim.rs`).
#[derive(SystemParam)]
pub struct Places<'w, 's> {
    roots: Query<
        'w,
        's,
        (
            Entity,
            &'static Kit,
            &'static Footing,
            &'static GlobalTransform,
        ),
        With<BoardRoot>,
    >,
    pieces: Query<'w, 's, (&'static PieceAt, &'static GlobalTransform, &'static ChildOf)>,
}

impl Places<'_, '_> {
    /// The middle of position `id`, on the board's surface, and the distance between
    /// neighbouring positions; none where the board has no such position.
    pub fn position(&self, id: &str) -> Option<(Vec3, f32)> {
        let (_, kit, footing, root) = self.roots.single().ok()?;
        let centre = kit.layout.centres.get(id)?;
        let at = root.transform_point(centre.with_y(footing.surface));
        Some((at, footing.pitch * root.scale().y))
    }

    /// The middle of the first piece of kind `kind` (of any, where none is said) standing at
    /// position `at`, halfway up it, and how tall it is drawn; none where none stands there.
    pub fn piece(&self, kind: Option<&str>, at: &str) -> Option<(Vec3, f32)> {
        let (root, kit, ..) = self.roots.single().ok()?;
        let (piece, place, _) = self
            .pieces
            .iter()
            .filter(|(p, _, parent)| parent.parent() == root && p.cell == at)
            .filter(|(p, ..)| kind.is_none_or(|k| p.piece.piece == k))
            .min_by_key(|(p, ..)| p.layer)?;
        let drawn = kit.piece(&piece.piece.piece);
        let scale = place.scale().y / drawn.size;
        let middle = place.translation() + Vec3::Y * (drawn.foot + drawn.height / 2.0) * scale;
        Some((middle, drawn.height * scale))
    }

    /// How large the smallest kind of piece of `table`'s board is drawn, in metres: its height,
    /// or how wide it is where it lies flat. A crowd's are as small as the fullest position
    /// needs them (`Kit::crowd_scale`). None with no piece on the board.
    pub fn least(&self, table: &Table) -> Option<f32> {
        let (_, kit, _, root) = self.roots.single().ok()?;
        let cells = crowd_cells(table, kit, None, &[]);
        let drawn = kit.scale * kit.crowd_drawn(table, &cells) * root.scale().y;
        let kinds: BTreeSet<&str> = cells.values().flatten().map(|p| p.piece.as_str()).collect();
        kinds
            .into_iter()
            .map(|id| kit.piece(id))
            .map(|kind| (kind.high - kind.low).max_element() * drawn)
            .min_by(f32::total_cmp)
    }

    /// How much room what stands at position `id` of `table` takes, in metres: across all that
    /// stand there side by side, and up the tallest of them. None where the board's pieces are
    /// stacks, or none stands there.
    pub fn crowd(&self, table: &Table, id: &str) -> Option<(f32, f32)> {
        let (_, kit, _, root) = self.roots.single().ok()?;
        let crowd = kit.crowd.as_ref()?;
        let marks = Marks::of(&table.state.state);
        let cells = crowd_cells(table, kit, None, &[]);
        let stack = cells.get(id).filter(|s| !s.is_empty())?;
        let scale = kit.crowd_scale(crowd, &marks, &cells, None);
        let (_, reaches, _) = kit.gathered(crowd, &marks, id, stack);
        let across = crowd::at_scale(&reaches, scale)
            .at
            .iter()
            .zip(&reaches)
            .map(|(at, reach)| (at.length() + reach * scale) * 2.0)
            .fold(0.0, f32::max);
        let tall = stack
            .iter()
            .map(|p| kit.piece(&p.piece).height * kit.scale * scale)
            .fold(0.0, f32::max);
        Some((across * root.scale().y, tall * root.scale().y))
    }
}

/// A seat's tray of what it captured: the color word its count is kept under, the colors it
/// plays, and where each square's middle is.
struct Tray {
    seat: String,
    number: u32,
    colors: Vec<String>,
    squares: Vec<Vec3>,
}

/// A piece in a seat's tray (by the seat's place in the game's seats), and its place there.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
struct InTray {
    seat: usize,
    index: usize,
}

/// A captured piece's way to its tray: it waits for the move that took it to be set down, and
/// each after it a little longer, so several go one after another.
const CAPTURE_WAIT: f32 = 0.3;
const CAPTURE_EACH: f32 = 0.16;
const CAPTURE_ACROSS: f32 = 0.32;
/// How far over the board's other pieces it is raised (metres at the full pitch).
const CAPTURE_OVER: f32 = 0.018;

impl Kit {
    /// The sides of the slab these places of its margin are at: straight out from each, on the
    /// slab's edge, and the way out there.
    fn sides_of(&self, places: &[Option<crate::emblems::Place>]) -> Vec<Option<(Vec2, f32)>> {
        let side = |place: &Option<crate::emblems::Place>| {
            let place = place.as_ref()?;
            let out = Vec2::new(place.turn.sin(), place.turn.cos());
            let edge = self.outline.iter().map(|p| p.dot(out));
            let edge = edge.fold(place.at.dot(out), f32::max);
            Some((place.at + out * (edge - place.at.dot(out)), place.turn))
        };
        places.iter().map(side).collect()
    }

    /// The color word a piece of kind `id` is played in: its own, or else the player's.
    fn color_of<'a>(&'a self, id: &str, yours: &'a str) -> &'a str {
        self.piece_color.get(id).map_or(yours, String::as_str)
    }

    /// Where a stone of kind `id` is taken from, if it comes from a bowl: its color word.
    fn bowl_of<'a>(&'a self, id: &str, yours: &'a str) -> Option<&'a str> {
        let color = self.color_of(id, yours);
        self.bowls.contains_key(color).then_some(color)
    }

    fn piece(&self, id: &str) -> &PieceKit {
        self.pieces.get(id).unwrap_or(&self.stone)
    }

    /// What a piece of this kind in this color word wears: its own material (the copy its
    /// color word has, if it has one: `PieceKit::worn`), or else its color word's.
    fn wears(&self, kind: &PieceKit, color: &str) -> Handle<StandardMaterial> {
        kind.worn
            .get(color)
            .map(|worn| worn.solid.clone())
            .or_else(|| kind.material.clone())
            .or_else(|| self.materials.get(color).cloned())
            .unwrap_or_default()
    }

    /// The same, see-through: for a piece of the move being built, or one it takes.
    fn wears_see_through(&self, kind: &PieceKit, color: &str) -> Handle<StandardMaterial> {
        kind.worn
            .get(color)
            .map(|worn| worn.ghost.clone())
            .or_else(|| kind.ghost.clone())
            .or_else(|| self.ghosts.get(color).cloned())
            .unwrap_or_else(|| self.ghost.clone())
    }

    /// How large a piece of this kind is drawn on this board, against its model: the board's
    /// scale and the piece's own size. What every piece's `Transform` is scaled by, wherever
    /// it is put (a tray has its own: `in_tray`).
    fn drawn(&self, kind: &PieceKit) -> f32 {
        self.scale * kind.size
    }

    /// Where its pieces stand and how tall the tallest is (`Footing`).
    fn footing(&self, pitch: f32) -> Footing {
        let tallest = self
            .pieces
            .values()
            .map(|p| p.height)
            .fold(self.stone.height, f32::max);
        Footing {
            surface: self.surface,
            tallest: tallest * self.scale,
            pitch,
        }
    }

    /// Where a piece of kind `id` that this client's seat (of color word `yours`) places is
    /// taken from, if from somewhere to see: its color's bowl (the color word), or its pool of
    /// the seat's supply (`color/pool`).
    /// Where what a choice places comes from (its color's bowl, or `color/pool` of the seat's
    /// supply), and the kind of piece it is: a
    /// choice of piece from its bowl or its pool of the seat's supply, or the choice a pool of
    /// the supply is taken with (Fendo's `add`).
    fn source_for(&self, choice: &Gesture, yours: &str) -> Option<(String, String)> {
        let pools = self.supply.get(yours).map_or(&[][..], Vec::as_slice);
        let pool = if choice.kind == "piece" {
            if let Some(color) = self.bowl_of(&choice.value, yours) {
                return Some((color.to_string(), choice.value.clone()));
            }
            let id = self.pools.get(&choice.value)?;
            let pool = pools.iter().find(|p| p.counter.is_none() && &p.id == id)?;
            return Some((format!("{yours}/{}", pool.id), choice.value.clone()));
        } else {
            pools.iter().find(|p| p.take == *choice)?
        };
        Some((format!("{yours}/{}", pool.id), pool.piece.clone()))
    }

    /// Where what a selection placing something comes from, and the kind of piece: by the first
    /// of its gestures that names a source.
    fn source_of_placing(&self, s: &LegalSelection, yours: &str) -> Option<(String, String)> {
        let (source, piece) = s.gestures.iter().find_map(|g| self.source_for(g, yours))?;
        Some((source, s.piece.clone().unwrap_or(piece)))
    }

    /// Where a fence on the side between `a` and `b` stands, if both are on the board.
    fn fence_between(&self, layout: &Layout, a: &str, b: &str) -> Option<Transform> {
        let fence = self.fences.as_ref()?;
        let (middle, yaw) =
            crate::fences::between(*layout.centres.get(a)?, *layout.centres.get(b)?);
        Some(
            Transform::from_translation(middle.with_y(self.surface - fence.foot * self.scale))
                .with_rotation(Quat::from_rotation_y(yaw))
                .with_scale(Vec3::splat(self.scale)),
        )
    }

    /// The wall the choice `choice` (a fence-building one) puts on a side of `cell`, and where
    /// its fence stands.
    fn fence_on(&self, layout: &Layout, cell: &str, choice: &str) -> Option<(String, Transform)> {
        let step = *self.fences.as_ref()?.sides.get(choice)?;
        let centre = *layout.centres.get(cell)?;
        let beyond = crate::fences::neighbour(&layout.centres, centre, step, layout.pitch)?;
        Some((
            crate::fences::key(cell, beyond),
            self.fence_between(layout, cell, beyond)?,
        ))
    }

    /// The pool of a seat's supply a source names.
    fn supply_pool(&self, source: &str) -> Option<&SupplyPool> {
        let (color, pool) = source.split_once('/')?;
        self.supply.get(color)?.iter().find(|p| p.id == pool)
    }

    /// The way a piece of this kind and color word looks, as a turn about the vertical
    /// (`stance`): across the board from its seat's side, or, one that looks at the seat in
    /// front (`Stands::Front`), at that seat's side, whoever's it is.
    fn facing_of(&self, kind: &PieceKit, color: &str) -> f32 {
        match kind.stands {
            Stands::Front => FRONT,
            _ => self.facing.get(color).copied().unwrap_or(0.0),
        }
    }

    /// Where a piece of kind `id` lies in seat `seat`'s tray, the `index`th in: in its square,
    /// as loose as on the board, and on the first ones in once every square has one.
    fn in_tray(&self, id: &str, color: &str, seat: usize, index: usize) -> Option<Transform> {
        let squares = &self.trays.get(seat)?.squares;
        let centre = *squares.get(index % squares.len().max(1))?;
        let layer = index / squares.len();
        let kind = self.piece(id);
        let facing = self.facing_of(kind, color);
        let stance = stance(kind.stands, &format!("tray {seat}"), index, facing);
        let y = centre.y + (layer as f32 * kind.rests - kind.foot * stance.size) * self.tray_scale;
        Some(
            Transform::from_xyz(centre.x, y, centre.z)
                .with_rotation(stance.turn)
                .with_scale(Vec3::splat(self.tray_scale * kind.size * stance.size)),
        )
    }

    /// The kind of piece of color word `color`, for one nobody saw captured: the kind played in
    /// it, if its pieces have their own colors, or the generic stone.
    fn kind_in(&self, color: &str) -> &str {
        self.piece_color
            .iter()
            .find(|(_, c)| *c == color)
            .map_or("", |(id, _)| id.as_str())
    }

    /// How high a position's floor is over the board, at the full pitch: the piece a tint lays
    /// there (a tile), if any, and on it the pieces its badges are drawn as, which what stands
    /// there stands on. Not the badges' where the pieces at a position stand side by side:
    /// they stand among them (`crowded`). `marks` is the view's.
    fn floor(&self, marks: &Marks, cell: &str) -> f32 {
        let tile = self.tile(marks, cell);
        if self.crowd.is_some() {
            return tile;
        }
        let badges = self.badges_at(marks, cell);
        tile + badges
            .iter()
            .map(|(_, piece)| self.piece(piece).rests)
            .sum::<f32>()
    }

    /// How much higher than the surface a position's pieces stand, at the full pitch.
    fn raised(&self, cell: &str) -> f32 {
        self.raised.get(cell).copied().unwrap_or(0.0)
    }

    /// How high the piece a tint lays on a position (a tile) raises what is on it, at the
    /// full pitch; nothing where it lays none.
    fn tile(&self, marks: &Marks, cell: &str) -> f32 {
        self.raised(cell)
            + match marks.tints.get(cell).and_then(|key| self.tints.get(key)) {
                Some(TintKit::Laid { piece, .. }) => self.piece(piece).rests,
                _ => 0.0,
            }
    }

    /// The badges on `cell` that the look draws as a piece of their own standing there, in the
    /// view's order, each key with its piece (`badges::laid`): without those that go over
    /// another's, and those that lie in a place of their own.
    fn badges_at<'a>(&'a self, marks: &'a Marks, cell: &str) -> Vec<(&'a str, &'a str)> {
        self.badges_placed(marks, cell).1
    }

    /// Those that lie in a place of their own on `cell`, each with how far that is from where
    /// its pieces stand, and those that stand there among them.
    #[allow(clippy::type_complexity)]
    fn badges_placed<'a>(
        &'a self,
        marks: &'a Marks,
        cell: &str,
    ) -> (Vec<(&'a str, Vec2)>, Vec<(&'a str, &'a str)>) {
        let on = badges::uncovered(self.badges_laid(marks, cell), |key| self.covers(key));
        badges::placed(on, |key| self.badges.get(key)?.apart.get(cell).copied())
    }

    /// All of them.
    fn badges_laid<'a>(&'a self, marks: &'a Marks, cell: &str) -> Vec<(&'a str, &'a str)> {
        badges::laid(&marks.badges, cell, |key| {
            self.badges.get(key).map(|badge| badge.piece.as_str())
        })
    }

    /// The badge whose piece this one's goes over.
    fn covers(&self, key: &str) -> Option<&str> {
        self.badges.get(key).and_then(|b| b.covers.as_deref())
    }

    /// How each badge on `cell` that is drawn as a piece stands there, `stack` the position's
    /// pieces: first among them where they stand side by side, so in the middle with them
    /// round it, as small as they all are; or, where they are a stack, lying on the
    /// position's floor one on another, the stack on them. One that covers another's stands
    /// just as that one does.
    fn badges_stand(
        &self,
        marks: &Marks,
        (cell, stack): (&str, &[PieceOnBoard]),
        scale: f32,
    ) -> Vec<BadgeAt> {
        let (placed, drawn) = self.badges_placed(marks, cell);
        let micro = |v: f32| (v * 1e6_f32).round();
        let mut under = self.tile(marks, cell);
        let own = placed.into_iter().map(|(key, by)| BadgeAt {
            cell: cell.to_string(),
            key: key.to_string(),
            under: micro(under) as u32,
            aside: (micro(by.x) as i32, micro(by.y) as i32),
            small: 10_000,
        });
        let mut out: Vec<BadgeAt> = own.collect();
        if drawn.is_empty() {
            return out;
        }
        let stood = self
            .crowd
            .as_ref()
            .map(|crowd| self.crowded(crowd, marks, (cell, stack), scale));
        let over = badges::covering(self.badges_laid(marks, cell), &drawn, |key| {
            self.covers(key)
        });
        let first = out.len();
        for (i, (key, piece)) in drawn.into_iter().enumerate() {
            let (aside, small) = match &stood {
                Some(all) => (all.badges[i].0, all.crowd.scale),
                None => (Vec2::ZERO, 1.0),
            };
            out.push(BadgeAt {
                cell: cell.to_string(),
                key: key.to_string(),
                under: micro(under) as u32,
                aside: (micro(aside.x) as i32, micro(aside.y) as i32),
                small: (small * 1e4_f32).round() as u32,
            });
            if stood.is_none() {
                under += self.piece(piece).rests;
            }
        }
        for (key, i) in over {
            out.push(BadgeAt {
                key: key.to_string(),
                ..out[first + i].clone()
            });
        }
        out
    }

    /// Where a badge's piece rests, its position's middle at `centre`.
    fn badge_rest(&self, at: &BadgeAt, centre: Vec3) -> Transform {
        let piece = self.badges.get(&at.key).map_or("", |b| b.piece.as_str());
        let aside = Vec3::new(at.aside.0 as f32, 0.0, at.aside.1 as f32) * 1e-6;
        let by = format!("{}/{}", at.cell, at.key);
        let (under, shrunk) = (at.under as f32 * 1e-6, at.small as f32 / 1e4);
        self.stood(piece, "", centre + aside, (&by, 0), under, shrunk)
    }

    /// How high on a stack of pieces, bottom first, what is put on it stands, at the full
    /// pitch: each piece's `rests` over the last; one die's for a stack drawn as a die.
    /// Nothing, where the pieces at a position stand side by side (`crowd`).
    fn stack_height<'a>(&self, stack: impl IntoIterator<Item = &'a PieceOnBoard>) -> f32 {
        if self.crowd.is_some() {
            return 0.0;
        }
        let stack: Vec<&PieceOnBoard> = stack.into_iter().collect();
        match (self.die_shows(&stack), stack.first()) {
            (Some(_), Some(top)) => self.piece(&top.piece).rests,
            _ => stack.iter().map(|p| self.piece(&p.piece).rests).sum(),
        }
    }

    /// The number a die standing for this stack shows: how many it is, if its pieces are all
    /// of one kind drawn as a die (`PieceLook::die`) and one color, and a die has that many
    /// sides. None for any other stack, which is drawn as a pile.
    fn die_shows(&self, stack: &[&PieceOnBoard]) -> Option<u8> {
        let first = stack.first()?;
        let same = stack
            .iter()
            .all(|p| p.piece == first.piece && p.color == first.color);
        let count = u8::try_from(stack.len()).ok()?;
        (self.piece(&first.piece).die && same && props::die_side(count).is_some()).then_some(count)
    }

    /// Where a piece of this kind goes, on `under` (metres at the full pitch) of others on
    /// `centre`: standing on its foot, set down as its kind is.
    fn set_down(
        &self,
        id: &str,
        color: &str,
        centre: Vec3,
        place: (&str, usize),
        under: f32,
    ) -> Transform {
        self.stood(id, color, centre, place, under, 1.0)
    }

    /// `set_down`, the piece drawn `shrunk` against its full size (one of a crowd): its foot
    /// still on what it stands on.
    fn stood(
        &self,
        id: &str,
        color: &str,
        centre: Vec3,
        (cell, layer): (&str, usize),
        under: f32,
        shrunk: f32,
    ) -> Transform {
        let kind = self.piece(id);
        let facing = self.facing_of(kind, color);
        let stance = stance(kind.stands, cell, layer, facing);
        let size = stance.size * shrunk;
        let y = self.surface + (under - kind.foot * size) * self.scale;
        let aside = stance.aside * self.scale;
        Transform::from_translation(Vec3::new(centre.x + aside.x, y, centre.z + aside.y))
            .with_rotation(stance.turn)
            .with_scale(Vec3::splat(self.drawn(kind) * size))
    }

    /// Where a piece of the position rests, its position's middle at `centre`: set down on
    /// what is under it, or, one of a crowd, where it stands beside the others, as small as
    /// they all are. One of a crowd is set down the same way however many it stands for and
    /// wherever the server lists them: by its kind and color, not its place in the list.
    fn rest_of(&self, at: &PieceAt, centre: Vec3) -> Transform {
        let under = at.under as f32 * 1e-6;
        let (id, color) = (at.piece.piece.as_str(), at.piece.color.as_str());
        let mut rest = if self.crowd.is_some() {
            let aside = Vec3::new(at.aside.0 as f32, 0.0, at.aside.1 as f32) * 1e-6;
            let by = one_of_crowd(&at.cell, &at.piece, at.nth);
            self.stood(id, color, centre + aside, (&by, 0), under, at.shrunk())
        } else {
            self.set_down(id, color, centre, (&at.cell, at.layer), under)
        };
        if at.showing > 0 {
            rest.rotation *= props::die_showing(at.showing);
        }
        rest
    }

    /// Where a piece of kind `id` and color `color` that the move being built puts on `cell`
    /// stands, the position's middle at `centre`, `stack` what will be there under it and
    /// `marks` what the view marks the positions with, whose floor raises it (`Kit::floor`):
    /// on top of the stack. Or, where the pieces at a position stand side by side, beside them: where it
    /// would stand among them once it is there, as small as they would then all be, but
    /// from where they stand now, since they stay as they are until the move is played
    /// (with the model of its own kind and color, if one is there).
    fn put_on(
        &self,
        id: &str,
        color: &str,
        centre: Vec3,
        (cell, stack): (&str, &[PieceOnBoard]),
        (marks, cells): (&Marks, &BTreeMap<String, Vec<PieceOnBoard>>),
    ) -> Transform {
        let floor = self.floor(marks, cell);
        let Some(crowd) = &self.crowd else {
            let under = floor + self.stack_height(stack);
            return self.set_down(id, color, centre, (cell, stack.len()), under);
        };
        let piece = PieceOnBoard {
            piece: id.to_string(),
            color: color.to_string(),
        };
        let mut with = stack.to_vec();
        with.push(piece.clone());
        let (were, then) = (
            self.crowd_scale(crowd, marks, cells, Some((cell, stack))),
            self.crowd_scale(crowd, marks, cells, Some((cell, &with))),
        );
        let (were, then) = (
            self.crowded(crowd, marks, (cell, stack), were),
            self.crowded(crowd, marks, (cell, &with), then),
        );
        let (were, now) = (were.groups, were.crowd);
        let (groups, then) = (then.groups, then.crowd);
        // Each model by its kind, color and which of those it is, as `PieceAt::nth`.
        let nths = |groups: &[crowd::Group]| -> Vec<u32> {
            groups
                .iter()
                .enumerate()
                .map(|(i, g)| groups[..i].iter().filter(|o| o.piece == g.piece).count() as u32)
                .collect()
        };
        let (were_nth, then_nth) = (nths(&were), nths(&groups));
        let place = |of: &PieceOnBoard, nth: u32| {
            let i = groups
                .iter()
                .zip(&then_nth)
                .position(|(g, n)| g.piece == *of && *n == nth)?;
            Some(then.at[i])
        };
        // The new one is the last of its kind and color there.
        let nth = stack.iter().filter(|p| **p == piece).count() as u32;
        // The first of those there now that the whole is moved back by: its own model, or
        // the first in the order they stand in.
        let moved = were
            .iter()
            .zip(&were_nth)
            .zip(&now.at)
            .filter_map(|((g, n), at)| Some((g.piece == piece, place(&g.piece, *n)? - *at)))
            // The last of the best, so the first of them.
            .rev()
            .max_by_key(|(own, _)| *own)
            .map_or(Vec2::ZERO, |(_, by)| by);
        let aside = place(&piece, nth).unwrap_or(Vec2::ZERO) - moved;
        let by = one_of_crowd(cell, &piece, nth);
        let at = centre + Vec3::new(aside.x, 0.0, aside.y);
        self.stood(id, color, at, (&by, 0), floor, then.scale)
    }

    /// Where a piece the move being built puts down stands among a crowd: `cells` has it, at
    /// `place` among those at `cell` (`crowd_cells`); where it will stand once it is there, as
    /// large as every piece will then be, as the others are drawn while it is shown
    /// (`wanted_pieces`). Its position's middle is at `centre`.
    fn crowd_coming(
        &self,
        marks: &Marks,
        cells: &BTreeMap<String, Vec<PieceOnBoard>>,
        (cell, place): (&str, usize),
        centre: Vec3,
    ) -> Option<Transform> {
        let crowd = self.crowd.as_ref()?;
        let stack = cells.get(cell)?;
        let (id, color) = (&stack.get(place)?.piece, &stack.get(place)?.color);
        let scale = self.crowd_scale(crowd, marks, cells, None);
        let stood = self.crowded(crowd, marks, (cell, stack), scale);
        let i = stood.groups.iter().position(|g| g.last == place)?;
        let piece = &stood.groups[i].piece;
        let nth = stood.groups[..i]
            .iter()
            .filter(|g| g.piece == *piece)
            .count() as u32;
        let by = one_of_crowd(cell, piece, nth);
        let aside = stood.crowd.at[i];
        let at = centre + Vec3::new(aside.x, 0.0, aside.y);
        let floor = self.floor(marks, cell);
        Some(self.stood(id, color, at, (&by, 0), floor, scale))
    }

    /// How far a piece of kind `id` reaches from its middle on this board, in metres: half
    /// its model's box across, as it is drawn.
    fn reach(&self, id: &str) -> f32 {
        let kind = self.piece(id);
        let across = kind.low.xz().abs().max(kind.high.xz().abs());
        across.max_element() * self.scale
    }

    /// The models that stand for a position's pieces in a crowd (`crowd::groups`), and where
    /// each stands, all drawn `scale` of their full size (`crowd_scale`); and where the pieces its badges
    /// are drawn as stand (`badges_at`), which are of the crowd, the first of it: in its
    /// middle, the position's own pieces round them. A piece of the position that stands on
    /// a badge's piece (`carried_by`) is not among them: the two take the room of the larger.
    fn crowded(
        &self,
        crowd: &CrowdKit,
        marks: &Marks,
        (cell, stack): (&str, &[PieceOnBoard]),
        scale: f32,
    ) -> Stood {
        let (groups, reaches, on) = self.gathered(crowd, marks, cell, stack);
        let stood = crowd::at_scale(&reaches, scale);
        let (first, at) = badges::apart(stood.at, on.len());
        Stood {
            groups,
            crowd: crowd::Crowd { at, scale },
            badges: first.into_iter().zip(on).collect(),
        }
    }

    /// How large every piece of a board whose pieces stand side by side is drawn, against its
    /// full size, with the pieces at each position `cells` gives (and at one more, `also`, in
    /// place of what `cells` has there): as small as the position with the least room for its
    /// pieces needs them, so that all fit and each is as large against another as their
    /// models are; full size while every position's pieces fit; never under the look's least.
    fn crowd_scale(
        &self,
        crowd: &CrowdKit,
        marks: &Marks,
        cells: &BTreeMap<String, Vec<PieceOnBoard>>,
        also: Option<(&str, &[PieceOnBoard])>,
    ) -> f32 {
        let fit = |cell: &str, stack: &[PieceOnBoard]| {
            let (_, reaches, _) = self.gathered(crowd, marks, cell, stack);
            let room = crowd.rooms.get(cell).copied().unwrap_or(crowd.room);
            crowd::fit(&reaches, room)
        };
        cells
            .iter()
            .filter(|(cell, _)| also.is_none_or(|(at, _)| at != cell.as_str()))
            .map(|(cell, stack)| fit(cell, stack))
            .chain(also.map(|(cell, stack)| fit(cell, stack)))
            .fold(1.0, f32::min)
            .max(crowd.least)
    }

    /// How large every piece of `table`'s board is drawn against its full size, with these at
    /// its positions: 1 where its pieces are stacks.
    fn crowd_drawn(&self, table: &Table, cells: &BTreeMap<String, Vec<PieceOnBoard>>) -> f32 {
        let marks = Marks::of(&table.state.state);
        self.crowd
            .as_ref()
            .map_or(1.0, |crowd| self.crowd_scale(crowd, &marks, cells, None))
    }

    /// The models of a position's pieces in a crowd (`crowd::groups`, without those on a
    /// badge's piece), how far each of the crowd reaches (its badges' pieces first), and the
    /// place of the piece that stands on each badge's piece, if one does.
    fn gathered(
        &self,
        crowd: &CrowdKit,
        marks: &Marks,
        cell: &str,
        stack: &[PieceOnBoard],
    ) -> (Vec<crowd::Group>, Vec<f32>, Vec<Option<usize>>) {
        let first = self.badges_at(marks, cell);
        let mut taken: Vec<usize> = Vec::new();
        let on: Vec<Option<usize>> = first
            .iter()
            .map(|(key, _)| {
                let place = self.carried_by(marks, cell, key, stack, &taken);
                taken.extend(place);
                place
            })
            .collect();
        let groups = crowd::groups(stack, &crowd.colors, |id| self.reach(id));
        let groups = badges::without(groups, &taken);
        let reaches: Vec<f32> = first
            .iter()
            .zip(&on)
            .map(|((_, piece), on)| {
                let own = self.reach(piece);
                on.map_or(own, |place| own.max(self.reach(&stack[place].piece)))
            })
            .chain(groups.iter().map(|g| self.reach(&g.piece.piece)))
            .collect();
        (groups, reaches, on)
    }

    /// The place in `stack`, the pieces at `cell`, of the one that stands on the piece badge
    /// `key` is drawn as, where its look says one does (`carries`): of the kind the view
    /// names for the position in the map the look names, and of the look's color, and not one
    /// of those `taken` already (`badges::carried`).
    fn carried_by(
        &self,
        marks: &Marks,
        cell: &str,
        key: &str,
        stack: &[PieceOnBoard],
        taken: &[usize],
    ) -> Option<usize> {
        let (kinds, color) = self.badges.get(key)?.carries.as_ref()?;
        let kind = marks.kind_at(kinds, cell)?;
        badges::carried(stack, kind, color, taken)
    }

    /// What is written before the foot of a badge's piece that rests at `rest` (`tags.rs`), where
    /// its look has something for the position.
    fn tagged(&self, at: &BadgeAt, rest: &Transform) -> Option<Tagged> {
        let badge = self.badges.get(&at.key)?;
        let kind = self.piece(&badge.piece);
        let drawn = rest.scale.y / kind.size;
        let across = (kind.high - kind.low) * drawn;
        let size = (TAG_SIZE * across.x.max(across.z)).clamp(TAG_LEAST, TAG_MOST);
        Some(Tagged {
            says: badge.labels.get(&at.cell)?.clone(),
            out: across.x.max(across.z) / 2.0 + TAG_CLEAR * size,
            rise: kind.foot * drawn + TAG_OVER * size,
            size,
        })
    }

    /// The number floating over a piece that stands for several (`counts.rs`), none over one
    /// that stands for itself or shows its count as a die does: over its top where it rests
    /// at `rest`, as large on any board as the coordinates round one.
    fn counted(&self, at: &PieceAt, rest: &Transform) -> Option<Counted> {
        if at.many < 2 || at.showing > 0 {
            return None;
        }
        let kind = self.piece(&at.piece.piece);
        let size = COUNT_SIZE * self.scale;
        let top = (kind.foot + kind.height) * rest.scale.y / kind.size;
        Some(Counted {
            count: at.many,
            rise: top + COUNT_OVER * self.scale + size * crate::counts::PLATE,
            size,
        })
    }
}

/// What a board is drawn with: where its meshes and materials go, where its files come from, and
/// the game's own look, if it has one.
struct Tools<'a> {
    server: &'a AssetServer,
    meshes: &'a mut Assets<Mesh>,
    materials: &'a mut Assets<StandardMaterial>,
    /// The materials of them drawn toon (`toon.rs`).
    toons: &'a mut Toons,
    /// The kinds of piece with a skeleton (`rig.rs`).
    rigs: &'a mut Rigs,
    /// The kinds of piece with a line round them (`outline.rs`).
    outlines: &'a mut Outlines,
    look: Option<&'a Appearance>,
    wood: &'static str,
    /// The materials made so far of the board's wood.
    woodwork: Vec<(Handle<StandardMaterial>, MaterialSpec)>,
}

impl Tools<'_> {
    fn material(&mut self, spec: &MaterialSpec) -> Handle<StandardMaterial> {
        let handle = self
            .toons
            .add(self.materials, self.server, &spec.on_board(self.wood));
        if spec.is_board_wood() {
            self.woodwork.push((handle.clone(), spec.clone()));
        }
        handle
    }

    /// The paint a seat is shown in: its appearance's, or the standard look's.
    fn seat_paint(&self, color: &str, seat: u32) -> Color {
        appearance::seat_paint(self.look, color, seat)
    }

    /// A kind of piece: the model its look gives, or the generic stone.
    fn piece_kit(&mut self, look: Option<&PieceLook>) -> PieceKit {
        let model = look.map_or(look::PIECE_MODEL, |l| l.model.as_str());
        let (low, high) =
            assets::model_span(model).unwrap_or((-STONE_THICKNESS / 2.0, STONE_THICKNESS / 2.0));
        let own = look
            .and_then(|l| l.material.as_ref())
            .and_then(|name| self.look?.materials.get(name))
            .cloned();
        let ghost = own.as_ref().map(|spec| self.see_through(spec));
        let sides = look.and_then(|l| self.sides_kit(l));
        let parts = look.map(|l| self.parts_kit(l)).unwrap_or_default();
        // Worn by a piece of every seat, its own material says nothing of whose it is: each
        // color word whose look gives one of its parts a material is given a copy of its own.
        let worn = own
            .as_ref()
            .map(|spec| {
                let words: BTreeSet<&String> = parts
                    .iter()
                    .filter(|p| p.own.is_none())
                    .flat_map(|p| p.seats.keys())
                    .collect();
                words
                    .into_iter()
                    .map(|word| (word.clone(), self.part_material(spec)))
                    .collect()
            })
            .unwrap_or_default();
        let half = Vec3::new(0.013, STONE_THICKNESS / 2.0, 0.013);
        let (lo, hi) = assets::model_bounds(model).unwrap_or((-half, half));
        let hit = self.meshes.add(Cuboid::from_corners(lo, hi));
        // Everything that follows from how large the piece is, at its size.
        let size = look.map_or(1.0, PieceLook::scale);
        let (low, high) = (low * size, high * size);
        let kit = PieceKit {
            hit,
            size,
            low: lo * size,
            high: hi * size,
            ghost,
            worn,
            sides,
            parts,
            mesh: self.server.load(
                GltfAssetLabel::Primitive {
                    mesh: 0,
                    primitive: 0,
                }
                .from_asset(assets::path(model)),
            ),
            foot: low,
            height: high - low,
            // Its look says where of the model as made: as much higher on a larger piece.
            rests: look
                .and_then(|l| l.rests_at)
                .map_or(high - low, |rests| (rests * size).min(high - low)),
            stands: look.map(|l| l.stands).unwrap_or_default(),
            material: own.map(|spec| self.material(&spec)),
            die: look.is_some_and(|l| l.die),
            rises: look.map(|l| l.rises.clone()).unwrap_or_default(),
            awakens: look.and_then(crate::sea::Element::of),
            breaches: look.and_then(|l| l.breach.clone()),
            eyes: look.map(|l| l.eyes()).unwrap_or_default(),
            falls: look.is_some_and(|l| l.clips.contains_key(rig::TAKEN)),
            second_uvs: assets::model_has_second_uvs(model),
        };
        // With a skeleton, if its model has one and its look gives it clips. A piece of two
        // sides' lower half is its model's second part, bound to the same skeleton: drawn
        // without it, a skinned mesh fails the GPU's checks (#177).
        if let Some(look) = look {
            let parts: Vec<Handle<Mesh>> = kit
                .parts
                .iter()
                .map(|p| p.mesh.clone())
                .chain(kit.sides.as_ref().map(|s| s.under.clone()))
                .collect();
            self.rigs
                .register(self.server, &look.model, &kit.mesh, &parts, &look.clips);
            // With a line round it, if its look asks for one: round every part but one that
            // burns, which moves as its mesh does not.
            if let Some(line) = &look.outline {
                let all: Vec<Handle<Mesh>> = std::iter::once(kit.mesh.clone())
                    .chain(
                        kit.parts
                            .iter()
                            .filter(|p| !p.burns)
                            .map(|p| p.mesh.clone()),
                    )
                    .chain(kit.sides.as_ref().map(|s| s.under.clone()))
                    .collect();
                self.outlines.register(&all, line);
            }
        }
        kit
    }

    /// A material, see-through: for a piece of the move being built.
    fn see_through(&mut self, spec: &MaterialSpec) -> Handle<StandardMaterial> {
        let mut m = spec.on_board(self.wood).build(self.server);
        m.base_color = m.base_color.with_alpha(0.5);
        m.alpha_mode = AlphaMode::Blend;
        self.materials.add(m)
    }

    /// A piece's two sides, if its look gives them: its model's second part, and each part's
    /// material by the look's `sides` (`Appearance::problems` says what is wrong with them).
    fn sides_kit(&mut self, look: &PieceLook) -> Option<SidesKit> {
        if look.sides.is_empty() {
            return None;
        }
        let parts = assets::model_parts(&look.model);
        let [first, second] = parts.as_slice() else {
            return None;
        };
        let spec = |part: &String| {
            self.look
                .and_then(|l| l.materials.get(look.sides.get(part)?))
                .cloned()
        };
        let specs = [spec(first)?, spec(second)?];
        Some(SidesKit {
            under: self.server.load(
                GltfAssetLabel::Primitive {
                    mesh: 0,
                    primitive: 1,
                }
                .from_asset(assets::path(&look.model)),
            ),
            solid: specs.clone().map(|s| self.material(&s)),
            ghost: specs.map(|s| self.see_through(&s)),
            turned: look
                .up
                .iter()
                .map(|(word, side)| (word.clone(), side == second))
                .collect(),
        })
    }

    /// A piece's model's parts after its first, each with the material its look gives it
    /// (`parts`) and those the seats' looks do (`seats.<word>.parts`), which
    /// `Appearance::problems` checks. None for a piece of two sides, whose second part is its
    /// other side.
    fn parts_kit(&mut self, look: &PieceLook) -> Vec<PartKit> {
        if !look.sides.is_empty() {
            return Vec::new();
        }
        let parts = assets::model_parts(&look.model);
        let mut out = Vec::new();
        for (index, part) in parts.iter().enumerate().skip(1) {
            let own = look
                .parts
                .get(part)
                .and_then(|name| self.look?.materials.get(name))
                .cloned();
            let burns = own.as_ref().is_some_and(MaterialSpec::burns);
            let own = own.map(|spec| self.part_material(&spec));
            let theirs: Vec<(String, MaterialSpec)> = self
                .look
                .into_iter()
                .flat_map(|l| &l.seats)
                .filter_map(|(word, seat)| {
                    let spec = self.look?.materials.get(seat.parts.get(part)?)?;
                    Some((word.clone(), spec.clone()))
                })
                .collect();
            out.push(PartKit {
                mesh: self.server.load(
                    GltfAssetLabel::Primitive {
                        mesh: 0,
                        primitive: index,
                    }
                    .from_asset(assets::path(&look.model)),
                ),
                own,
                seats: theirs
                    .into_iter()
                    .map(|(word, spec)| (word, self.part_material(&spec)))
                    .collect(),
                burns,
            });
        }
        out
    }

    fn part_material(&mut self, spec: &MaterialSpec) -> PartMaterial {
        PartMaterial {
            solid: self.material(spec),
            ghost: self.see_through(spec),
        }
    }

    /// What a seat's pieces are made of: the appearance's material, or the seat's paint in
    /// the standard look.
    fn piece_material(&self, color: &str, seat: u32) -> MaterialSpec {
        self.look
            .and_then(|l| l.material(l.seats.get(color).and_then(|s| s.pieces.as_ref())))
            .cloned()
            .unwrap_or_else(|| look::piece(seat_paint(color, seat)))
    }
}

/// The resources a board is drawn with, as one system parameter.
#[derive(SystemParam)]
struct Drawing<'w> {
    meshes: ResMut<'w, Assets<Mesh>>,
    materials: ResMut<'w, Assets<StandardMaterial>>,
    toons: ResMut<'w, Toons>,
    rigs: ResMut<'w, Rigs>,
    outlines: ResMut<'w, Outlines>,
    server: Res<'w, AssetServer>,
    appearances: Res<'w, Appearances>,
    wood: Res<'w, BoardWood>,
    /// Whether a timed game of two seats has a chess clock beside the board, for the camera.
    clock_on: Option<Res<'w, crate::chess_clock::ChessClockOn>>,
    /// Whether the player has turned the pieces' motion off.
    graphics: Option<Res<'w, crate::graphics::Graphics>>,
}

/// A piece the scene shows: what and where it is, whether the move being built holds it, and
/// where a click on it is taken.
type Shown = (
    Entity,
    &'static PieceAt,
    Option<&'static Carry>,
    &'static Spot,
);

/// What a board stands on whose look asks for a pedestal: its slab, each seat's side of it with
/// who sits there (nobody in the player's own seat), and what lies in the floor.
fn stand_of(
    look: &Appearance,
    table: &Table,
    outline: &[Vec2],
    sides: &[Option<(Vec2, f32)>],
) -> Stand {
    use crate::environment::{Laid, Side, Sitter};
    use crate::showcase::{self, Shown};
    let drawn = |name: &String, word: &str| -> Option<(&PieceLook, Shown)> {
        let piece = look.pieces.get(name)?;
        Some((piece, showcase::shown(look, piece, word)?))
    };
    let laid = |name: &String, word: &str| {
        drawn(name, word).map(|(piece, shown)| Laid {
            rests: piece.rests_at.unwrap_or_default(),
            shown,
        })
    };
    let sat = Seating::of(table, Some(look)).sat(&table.info.seats);
    let own = crate::seating::viewer(table).map(|i| table.info.seats[i].seat);
    let sitter = |word: &str| -> Option<Sitter> {
        let said = look.environment.sitter.as_ref()?;
        Some(Sitter {
            shown: drawn(&said.piece, word)?.1,
            scale: said.scale,
            sits_at: said.sits_at,
            gestures: said.gestures.clone(),
        })
    };
    let first = sat.first().map_or("", |s| s.color.as_str());
    let inlay = look.environment.inlay.as_ref().and_then(|said| {
        let of_seat = |seat: &crate::net::api::SeatDef| {
            let name = said.seats.get(&seat.color)?;
            Some((seat.seat, laid(name, &seat.color)?))
        };
        Some((
            laid(&said.piece, first)?,
            sat.iter().filter_map(of_seat).collect(),
        ))
    });
    Stand {
        slab: covered(outline).unwrap_or_default(),
        sides: sat
            .iter()
            .zip(sides)
            .filter_map(|(seat, side)| {
                let (at, turn) = (*side)?;
                Some(Side {
                    at,
                    turn,
                    seat: seat.seat,
                    paint: appearance::seat_paint(Some(look), &seat.color, seat.seat),
                    sitter: (own != Some(seat.seat))
                        .then(|| sitter(&seat.color))
                        .flatten(),
                })
            })
            .collect(),
        inlay,
    }
}

/// What else `sync_board` reads of the scene: the pieces shown, those of a move sent, those
/// taken from bowls, and those in trays.
type Others<'w, 's> = (
    Query<'w, 's, Shown>,
    Query<'w, 's, &'static Sent>,
    Query<'w, 's, (&'static FromBowl, Option<&'static ShownOn>)>,
    Query<'w, 's, (Entity, &'static InTray)>,
);

/// What the board last showed in place of the game as it stands: an earlier position, by its move,
/// and which position of a move shown again alone.
type Looked = (Option<u64>, Option<usize>);

fn sync_board(
    mut commands: Commands,
    watch: Res<WatchStatus>,
    mut drawing: Drawing,
    roots: Query<(Entity, &BoardRoot, &Kit)>,
    (pieces, sent, from_bowls, in_trays): Others,
    mut marks: Query<(&mut Transform, &mut Visibility), With<LastMoveMark>>,
    (mut built, mut looked, hovering): (MessageWriter<BoardBuilt>, Local<Looked>, Res<Hovering>),
) {
    // A past position, and the game again after one, stand at once, as on a board just built; so
    // do the position before a move shown again alone, and the game after it.
    let now_looked = watch.table.as_ref().and_then(Table::looked_at);
    let replaying = watch.table.as_ref().and_then(Table::replaying);
    let (was_looked, was_replaying) = std::mem::replace(&mut *looked, (now_looked, replaying));
    let at_once = was_looked.is_some()
        || now_looked.is_some()
        || replaying == Some(0)
        || (was_replaying.is_some() && replaying.is_none());
    let Some(table) = &watch.table else {
        for (root, ..) in &roots {
            commands.entity(root).despawn();
        }
        commands.insert_resource(BoardEdge::default());
        commands.insert_resource(BoardOutline::default());
        commands.insert_resource(BoardFloor::default());
        commands.insert_resource(BoardStand::default());
        commands.insert_resource(BesideBoard::default());
        return;
    };
    let previews = watch.turn.as_ref().map(Turn::previews).unwrap_or_default();
    // A card game's cards are laid in place of its board, which is nothing to look at
    // (`card_table.rs`).
    if crate::card_table::on_table(&table.info, drawing.appearances.for_game(&table.info.id)) {
        for (root, ..) in &roots {
            commands.entity(root).despawn();
        }
        commands.insert_resource(BoardStand::default());
        return;
    }
    let front = Seating::of(table, drawing.appearances.for_game(&table.info.id)).front;
    let current = roots
        .iter()
        .find(|(_, shown, _)| shown.room_code == table.room_code && shown.front == front);
    let Some((root, _, kit)) = current else {
        for (old, ..) in &roots {
            commands.entity(old).despawn();
        }
        let Drawing {
            meshes,
            materials,
            toons,
            rigs,
            outlines,
            server,
            appearances,
            wood,
            clock_on,
            ..
        } = &mut drawing;
        let mut tools = Tools {
            server,
            meshes,
            materials,
            toons,
            rigs,
            outlines,
            look: appearances.for_game(&table.info.id),
            wood: wood.0,
            woodwork: Vec::new(),
        };
        let layout = Layout::of(&table.info.board, tools.look);
        let kit = build_board(&mut commands, &mut tools, table, &layout);
        commands.insert_resource(BoardEdge(kit.1.edge.clone()));
        commands.insert_resource(BoardOutline(kit.1.outline.clone()));
        commands.insert_resource(BoardFloor(kit.1.floor));
        commands.insert_resource(BoardStand(
            tools
                .look
                .filter(|l| l.environment.pedestal && !kit.1.on_table)
                .map(|l| stand_of(l, table, &kit.1.outline, &kit.1.sides)),
        ));
        commands.insert_resource(BesideBoard(kit.1.taken.clone()));
        // Framed with the player's tray in front of it, if it has one, the move tiles round it
        // (`move_tiles.rs`), and the chess clock beside it.
        let (mut front, mut beside) = (kit.1.front, kit.1.beside);
        if tools.look.is_some_and(|l| l.move_tiles.is_some()) {
            let (f, b) = crate::move_tiles::reaches(&kit.1.outline);
            (front, beside) = (front.max(f), beside.max(b));
        }
        if clock_on.as_ref().is_none_or(|on| on.0) && crate::chess_clock::stands(table) {
            let at = crate::chess_clock::place(&kit.1.outline, &kit.1.taken);
            beside = beside.max(crate::chess_clock::reach(at));
        }
        let size = kit.1.size;
        let (near, far) = (front.max(size.y / 2.0), kit.1.far.max(size.y / 2.0));
        let (size, middle) = (
            Vec2::new(size.x.max(2.0 * beside), near + far),
            Vec2::Y * (near - far) / 2.0,
        );
        let extent = kit.1.outline.iter().fold(
            kit.1
                .taken
                .iter()
                .fold(Rect::from_center_size(middle, size), |all, r| all.union(*r)),
            |all, point| all.union_point(*point),
        );
        built.write(BoardBuilt {
            size,
            middle,
            extent: Some(extent),
        });
        // A board just built shows the position as it is, without dropping every piece.
        let root = kit.0;
        let wanted = wanted_pieces(table, &kit.1, &previews, watch.turn.as_ref(), &[]);
        place_pieces(
            &mut commands,
            root,
            &kit.1,
            &layout,
            (table, &wanted),
            &[],
            (None, true),
            &[],
        );
        fill_trays(&mut commands, root, &kit.1, table, &[], &[]);
        let footing = kit.1.footing(layout.pitch);
        commands.entity(root).insert((kit.1, footing));
        return;
    };

    let layout = &kit.layout;
    let shown: Vec<(Entity, &PieceAt)> = pieces.iter().map(|(e, at, ..)| (e, at)).collect();
    // Where the move just played was shown put down already: what arrives there is not dropped.
    let put: Vec<&str> = pieces
        .iter()
        .filter(|(_, _, carry, _)| matches!(carry, Some(Carry::Put(_))))
        .map(|(.., spot)| spot.0.as_str())
        .chain(sent.iter().map(|s| s.0.as_str()))
        // Where the preview moved it on to, if it did (`ShownOn`).
        .chain(
            from_bowls
                .iter()
                .filter_map(|(f, on)| on.map(|o| o.0.as_str()).or(f.cell.as_deref())),
        )
        .collect();
    // What left the board and was captured goes to its captor's tray, rather than away. Where
    // pieces stand as a crowd, they make room for what the move being built puts down.
    let in_flight: Vec<&str> = from_bowls
        .iter()
        .filter_map(|(f, _)| f.cell.as_deref())
        .collect();
    let coming = watch
        .turn
        .as_ref()
        .map(|t| coming(kit, table, t, hovering.0.as_deref(), &in_flight))
        .unwrap_or_default();
    let wanted = wanted_pieces(table, kit, &previews, watch.turn.as_ref(), &coming);
    let gone: Vec<(Entity, &PieceAt)> = shown
        .iter()
        .filter(|(_, at)| {
            !at_once && !wanted.contains(at) && stays_in_crowd(kit, at, &wanted).is_none()
        })
        .copied()
        .collect();
    let still = drawing.graphics.as_ref().is_some_and(|g| g.still_pieces);
    let held: Vec<(Entity, InTray)> = in_trays.iter().map(|(e, t)| (e, *t)).collect();
    let taken = fill_trays(&mut commands, root, kit, table, &gone, &held);
    place_pieces(
        &mut commands,
        root,
        kit,
        layout,
        (table, &wanted),
        &shown,
        ((!at_once).then_some(&put), still),
        &taken,
    );
    for (mut t, mut vis) in &mut marks {
        match table
            .last_move
            .as_ref()
            .filter(|_| table.marks_last_move())
            .and_then(|c| Some((c, layout.centres.get(c)?)))
        {
            Some((cell, centre)) => {
                let top = kit.surface + kit.raised(cell) * kit.scale;
                t.translation = *centre + Vec3::Y * (top + 0.0005);
                *vis = Visibility::Inherited;
            }
            None => *vis = Visibility::Hidden,
        }
    }
}

/// A board laid for the picture on its game's card (`card_pictures.rs`): built as the table's
/// is, with the position's pieces at rest, under a root of its own that is no `BoardRoot`, so
/// nothing that follows the watched game finds it. The root, and the points its picture is
/// framed by: the slab's outline at the board's surface, and again as high as its tallest
/// piece stands; or, where the look frames the pieces (`[card] frame`), each piece's space.
pub(crate) fn lay_picture(
    commands: &mut Commands,
    (server, meshes, materials, toons, rigs, outlines): (
        &AssetServer,
        &mut Assets<Mesh>,
        &mut Assets<StandardMaterial>,
        &mut Toons,
        &mut Rigs,
        &mut Outlines,
    ),
    look: Option<&Appearance>,
    wood: &'static str,
    table: &Table,
) -> (Entity, Vec<Vec3>) {
    let layout = Layout::of(&table.info.board, look);
    let mut tools = Tools {
        server,
        meshes,
        materials,
        toons,
        rigs,
        outlines,
        look,
        wood,
        woodwork: Vec::new(),
    };
    let (root, kit) = build_board(commands, &mut tools, table, &layout);
    let wanted = wanted_pieces(table, &kit, &[], None, &[]);
    place_pieces(
        commands,
        root,
        &kit,
        &layout,
        (table, &wanted),
        &[],
        (None, true),
        &[],
    );
    fill_trays(commands, root, &kit, table, &[], &[]);
    let tallest = wanted
        .iter()
        .map(|at| at.under as f32 * 1e-6 + kit.piece(&at.piece.piece).height)
        .fold(0.0_f32, f32::max)
        * kit.scale;
    let spaces: Vec<Vec3> = wanted
        .iter()
        .filter_map(|at| layout.centres.get(&at.cell).copied())
        .collect();
    let pieces = look.is_some_and(|l| l.card.frame == CardFrame::Pieces) && !spaces.is_empty();
    let outline: Vec<Vec2> = if pieces {
        around(&spaces, layout.pitch)
    } else {
        kit.outline.clone()
    };
    let frame = [kit.surface, kit.surface + tallest]
        .iter()
        .flat_map(|y| outline.iter().map(|p| Vec3::new(p.x, *y, p.y)))
        .collect();
    let footing = kit.footing(layout.pitch);
    commands.entity(root).remove::<BoardRoot>().insert((
        kit,
        footing,
        Name::new(format!("Picture of {}", table.info.name)),
    ));
    (root, frame)
}

/// The corners of the spaces round these middles, half a pitch from each: what a picture that
/// frames the pieces frames.
fn around(centres: &[Vec3], pitch: f32) -> Vec<Vec2> {
    let half = pitch / 2.0;
    centres
        .iter()
        .flat_map(|c| {
            [(-1.0, -1.0), (-1.0, 1.0), (1.0, -1.0), (1.0, 1.0)]
                .map(|(x, z)| Vec2::new(c.x + x * half, c.z + z * half))
        })
        .collect()
}

/// Where an unseen cell of a game with no board is: on the table, or on the top of what stands
/// there (`under`, at the full pitch, scaled by `scale`), so its light is seen.
fn cell_height(under: f32, scale: f32) -> f32 {
    CELL_LIFT + under * scale
}

/// How far over the table, or what stands there, an unseen cell lies.
const CELL_LIFT: f32 = 0.0003;

/// Raises each cell of a game with no board to the top of the stack on it, as the position has
/// it, so where a click would put a piece on others (one climbing) is lit where it is seen.
fn raise_cells(
    watch: Res<WatchStatus>,
    kits: Query<&Kit, With<BoardRoot>>,
    mut cells: Query<(&Cell, &mut Transform)>,
) {
    let (Some(table), Ok(kit)) = (&watch.table, kits.single()) else {
        return;
    };
    if !kit.on_table {
        return;
    }
    let stacks = &table.state.state.cells;
    let marks = Marks::of(&table.state.state);
    for (cell, mut t) in &mut cells {
        let under = stacks.get(&cell.id).map_or(0.0, |stack| {
            kit.floor(&marks, &cell.id) + kit.stack_height(stack)
        });
        let y = cell_height(under, kit.scale);
        if (t.translation.y - y).abs() > 1e-6 {
            t.translation.y = y;
        }
    }
}

/// The pieces the position has and the scene does not are added, and those the scene has and the
/// position does not are taken away, but those `kept` (gone to a tray). With `animate`, those
/// added drop in, but on the positions it names, where the move being built showed them already.
/// `still`, none comes out of a sea (`PieceLook::sea`): it is all motion, which the player has
/// turned off, and their piece comes by a portal.
#[allow(clippy::too_many_arguments)]
fn place_pieces(
    commands: &mut Commands,
    root: Entity,
    kit: &Kit,
    layout: &Layout,
    (table, wanted): (&Table, &[PieceAt]),
    shown: &[(Entity, &PieceAt)],
    (animate, still): (Option<&[&str]>, bool),
    kept: &[Entity],
) {
    // A piece of two sides that changed hands is turned over where it lies, rather than taken
    // away and another put down; at once on a board just built.
    let from = table
        .last_move
        .as_ref()
        .and_then(|cell| layout.centres.get(cell))
        .copied();
    let mut turned: Vec<&PieceAt> = Vec::new();
    // What left the board, by position and color: where a piece new on another board passed
    // from, by portal, where the game's look says (`passes_from`).
    let left: Vec<(&str, &str)> = shown
        .iter()
        .filter(|(entity, at)| !wanted.contains(at) && !kept.contains(entity))
        .map(|(_, at)| (at.cell.as_str(), at.piece.color.as_str()))
        .collect();
    // How many of each kind and color the table has fewer of than it shows: those taken off it,
    // which fall where they stood before they go, if their look says how (`Leaving`).
    let mut fewer = fewer_on_table(
        shown
            .iter()
            .filter(|(entity, _)| !kept.contains(entity))
            .map(|(_, at)| *at),
        wanted,
    );
    for (entity, at) in shown {
        if wanted.contains(at) || kept.contains(entity) {
            continue;
        }
        // One of a crowd that stands elsewhere in it now, another size, or for another count
        // (one joined or left its position): the same model, which goes where it now stands
        // by itself (`hand::carry`, to its `Rest`) with its new number over it.
        if let Some(now) = stays_in_crowd(kit, at, wanted)
            && let Some(centre) = layout.centres.get(&now.cell)
        {
            stand_elsewhere(commands, kit, (*entity, now), *centre, animate.is_some());
            turned.push(now);
            continue;
        }
        let over = animate.and(
            wanted
                .iter()
                .find(|w| turns_over(kit, at, w) && !shown.iter().any(|(_, s)| *s == *w)),
        );
        match (over, layout.centres.get(&at.cell)) {
            (Some(now), Some(centre)) => {
                let rest = kit.rest_of(now, *centre);
                let flip = Flipping {
                    rest,
                    axis: crate::sides::flip_axis(from, *centre),
                    // As far as it is large: it stands on its edge on the way over.
                    lift: crate::sides::FLIP_LIFT * kit.drawn(kit.piece(&now.piece.piece)),
                    delay: crate::sides::flip_delay(from, *centre, layout.pitch),
                    secs: 0.0,
                };
                // Its new side down, as its old side was up, until it goes over.
                let (start, _) = crate::sides::flip_pose(rest, flip.axis, flip.lift, 1.0, 0.0);
                let material = kit.materials.get(&now.piece.color).cloned();
                commands
                    .entity(*entity)
                    .remove::<(Rest, Dropping)>()
                    .insert((
                        Name::new(format!("{} at {}", now.piece.piece, now.cell)),
                        MeshMaterial3d(material.unwrap_or_default()),
                        start,
                        flip,
                        now.clone(),
                    ));
                turned.push(now);
            }
            _ => {
                // Taken off the table, rather than moved elsewhere on it.
                let off = match fewer.get_mut(&(at.piece.piece.as_str(), at.piece.color.as_str())) {
                    Some(n) if *n > 0 => {
                        *n -= 1;
                        true
                    }
                    _ => false,
                };
                let falls = off && animate.is_some() && kit.piece(&at.piece.piece).falls;
                if falls {
                    commands
                        .entity(*entity)
                        // Where it is, carried nowhere any longer: it falls there.
                        .remove::<(PieceAt, Spot, Dropping, Rest, Carry)>()
                        .insert((
                            Name::new(format!("{} leaving {}", at.piece.piece, at.cell)),
                            Pickable::IGNORE,
                            Leaving {
                                from: at.cell.clone(),
                                ..default()
                            },
                        ));
                } else {
                    commands.entity(*entity).despawn();
                }
            }
        }
    }
    for at in wanted.iter().cloned() {
        if shown.iter().any(|(_, s)| **s == at) || turned.contains(&&at) {
            continue;
        }
        let Some(centre) = layout.centres.get(&at.cell) else {
            // A piece on a position the board does not have: not a board cell (a reserve, say),
            // which this stage does not draw yet.
            continue;
        };
        let kind = kit.piece(&at.piece.piece);
        let material = kit.wears(kind, &at.piece.color);
        let mut rest = kit.rest_of(&at, *centre);
        let counted = kit.counted(&at, &rest);
        let to = rest.translation.y;
        let settled = Rest(rest);
        // Passing to another board by portal, from the same position of the board it moved
        // on.
        let passage = animate.and(kit.portal.as_ref()).and_then(|corners| {
            let from = passes_from(&table.info.board, &at.cell, &at.piece.color, &left)?;
            Some((corners, layout.centres.get(&from)?, from))
        });
        if let (Some((corners, first_at, from)), Some(put)) = (passage, animate) {
            let there = put.contains(&from.as_str());
            let passage = Passage {
                arrive: if there { 0.0 } else { DROP_TIME.as_secs_f32() },
            };
            let mut first = rest;
            first.translation += *first_at - *centre;
            let mut start = first;
            if !there {
                start.translation.y += DROP_HEIGHT;
            }
            let depth = (at.under as f32 * 1e-6 * kit.scale
                + kind.height * rest.scale.y / kind.size)
                + PASSAGE_CLEAR;
            let seq = table.state.move_seq;
            let name = format!("{} at {}", at.piece.piece, at.cell);
            commands.spawn((
                Name::new(name),
                Mesh3d(kind.mesh.clone()),
                MeshMaterial3d(material),
                start,
                // Hidden while it is wholly under.
                Visibility::default(),
                Spot(at.cell.clone()),
                Pickable::default(),
                SimplifiedMesh(kind.hit.clone()),
                at,
                ChildOf(root),
                Passing {
                    passage,
                    secs: 0.0,
                    first,
                    rest,
                    depth,
                    seq,
                },
            ));
            let lift = Vec3::Y * (kit.surface + portal::LIFT);
            for ((opens, stays), place) in passage.portals().into_iter().zip([*first_at, *centre]) {
                commands.spawn((
                    Name::new("Portal"),
                    Portal::new(corners.clone(), opens, stays),
                    PassagePortal(seq),
                    Transform::from_translation(place + lift),
                    ChildOf(root),
                ));
            }
            continue;
        }
        // Called up by an action its look says it rises by: out of a portal opened where it
        // arrives, whoever put it there.
        let called = animate
            .and(table.played.as_ref())
            .is_some_and(|(_, p)| called_up(&kind.rises, p, &at));
        if called {
            let s = rest.scale / kind.size;
            let depth = kind.height * s.y + PASSAGE_CLEAR;
            let across = (kind.high - kind.low).abs();
            let reach = 0.5 * across.x.max(across.z) * s.x;
            // Out of a sea under a storm, in a blizzard, out of the ice, the dark, a mire or an
            // abyss, or in a masque, if its look says so.
            let awakens = kind.awakens.clone().filter(|_| !still);
            let emergence = if let Some(element) = &awakens {
                let (at, takes) = element.raises();
                portal::Emergence {
                    lead: at - portal::OPENING,
                    takes,
                }
            } else {
                portal::Emergence {
                    lead: CALL_LEAD,
                    takes: portal::EMERGE,
                }
            };
            let seq = table.state.move_seq;
            let mut under = rest;
            under.translation.y -= depth;
            let at_cell = at.cell.clone();
            let mut piece = commands.spawn((
                Name::new(format!("{} at {}", at.piece.piece, at.cell)),
                Mesh3d(kind.mesh.clone()),
                MeshMaterial3d(material),
                under,
                Visibility::Hidden,
                Spot(at.cell.clone()),
                Pickable::default(),
                SimplifiedMesh(kind.hit.clone()),
                at,
                ChildOf(root),
                Rising {
                    emergence,
                    secs: 0.0,
                    rest,
                    depth,
                    seq,
                    started: false,
                    awakens: awakens.is_some(),
                },
            ));
            if let Some(counted) = counted {
                piece.insert(counted);
            }
            let mut place = rest.translation;
            place.y = kit.surface + portal::LIFT;
            if let Some(element) = awakens {
                commands.spawn((
                    Name::new(format!("Storm over {}", at_cell)),
                    crate::sea::Rising::new(at_cell, reach, kind.height * s.y, element, seq)
                        .with_eyes(kind.eyes.iter().map(|e| rest.rotation * (rest.scale * *e))),
                    Transform::from_translation(place),
                    Visibility::default(),
                    ChildOf(root),
                ));
                continue;
            }
            let (opens, stays) = emergence.portal();
            commands.spawn((
                Name::new("Portal"),
                Portal::new(portal::round(reach * RISE_ROOM), opens, stays),
                PassagePortal(seq),
                Transform::from_translation(place),
                ChildOf(root),
            ));
            continue;
        }
        let animate = animate.is_some_and(|put| !put.contains(&at.cell.as_str()));
        if animate {
            rest.translation.y += DROP_HEIGHT;
        }
        let mut piece = commands.spawn((
            Name::new(format!("{} at {}", at.piece.piece, at.cell)),
            Mesh3d(kind.mesh.clone()),
            MeshMaterial3d(material),
            rest,
            // A click on a piece is a click on where it stands, found on a box of its model's
            // size (`PieceKit::hit`): a thin figure is clicked on its wings and its arms, not
            // only where its body is thick enough for the ray cast to meet.
            Spot(at.cell.clone()),
            Pickable::default(),
            SimplifiedMesh(kind.hit.clone()),
            at,
            ChildOf(root),
        ));
        if animate {
            piece.insert(Dropping {
                timer: Timer::new(DROP_TIME, TimerMode::Once),
                to,
            });
        } else {
            piece.insert(settled);
        }
        if let Some(counted) = counted {
            piece.insert(counted);
        }
    }
}

/// Another seat's piece moved across the board is carried there as its move is shown
/// (`travel.rs`): a copy of the model it joined, from where it stood; a model new there waits
/// unseen until it lands. Not on a board whose pieces pass by portal, nor while an earlier
/// position is shown. The model is looked for once `sync_board` has laid the position, which
/// may be a frame after the move is shown (`net::release_moves` is not ordered with it): until
/// one of its kind and color is new or changed where it went, or the next move.
#[allow(clippy::type_complexity)]
fn carry_moved(
    mut commands: Commands,
    watch: Res<WatchStatus>,
    roots: Query<(Entity, &Kit), With<BoardRoot>>,
    graphics: Option<Res<crate::graphics::Graphics>>,
    pieces: Query<(
        Entity,
        Ref<PieceAt>,
        &Transform,
        Option<&Rest>,
        Option<&Dropping>,
        Has<Passing>,
        Has<Rising>,
    )>,
    mut seen: Local<Option<((String, Tick), bool)>>,
) {
    let Some(table) = watch.table.as_ref() else {
        return;
    };
    let Some(((_, played), tick)) = table.played.as_ref().zip(table.tick()) else {
        return;
    };
    let key = (table.room_code.clone(), tick);
    match seen.as_mut() {
        Some((was, waiting)) if *was == key => {
            if !*waiting {
                return;
            }
        }
        _ => *seen = Some((key, true)),
    }
    // Whatever comes of it, this move is done with unless its model is still to be laid.
    let Some((_, waiting)) = seen.as_mut() else {
        return;
    };
    *waiting = false;
    let mine: Vec<u32> = table
        .game
        .seats
        .iter()
        .filter(|s| s.yours)
        .map(|s| s.seat)
        .collect();
    let (Some(carried), Ok((root, kit))) = (crate::travel::carried(played, &mine), roots.single())
    else {
        return;
    };
    let centre = |cell: &str| kit.layout.centres.get(cell).copied();
    let (Some(from), Some(to), Some(kind)) = (
        centre(carried.from),
        centre(carried.to),
        kit.pieces.get(carried.piece),
    ) else {
        return;
    };
    if table.again.is_some() || kit.portal.is_some() {
        return;
    }
    // It goes under the ground (`begin_breach`).
    if !graphics.is_some_and(|g| g.still_pieces) && breach_of(table, kit).is_some() {
        return;
    }
    // The model it joined: of its kind and color where it went, laid or changed since this
    // last looked, the last of them.
    let Some((entity, at, t, rest, dropping, ..)) = pieces
        .iter()
        .filter(|(_, at, .., passing, rising)| {
            !passing
                && !rising
                && at.is_changed()
                && at.cell == carried.to
                && at.piece.piece == carried.piece
                && at.piece.color == carried.color
        })
        .max_by_key(|(_, at, ..)| at.layer)
    else {
        *waiting = true;
        return;
    };
    let mut land = rest.map_or(*t, |r| r.0);
    if let Some(dropping) = dropping {
        land.translation.y = dropping.to;
    }
    let mut start = land;
    start.translation += from - to;
    let new = at.is_added();
    if new {
        commands.entity(entity).insert(Visibility::Hidden);
    }
    commands.spawn((
        Name::new(format!("{} carried to {}", carried.piece, carried.to)),
        Mesh3d(kind.mesh.clone()),
        MeshMaterial3d(kit.wears(kind, carried.color)),
        start,
        OfKind(carried.piece.to_string()),
        Pickable::IGNORE,
        ChildOf(root),
        crate::travel::Traveller::new(start, land, kit.scale, new.then_some(entity)),
    ));
}

/// What a stage of a selection has a piece do that breaks up through the ground where it goes.
struct Breach<'a> {
    look: &'a crate::appearance::BreachLook,
    piece: &'a str,
    /// Where it was, if it says, and where it goes.
    from: &'a str,
    to: &'a str,
    /// The badge there that is gone in the next stage: what it destroys, by its key.
    badge: Option<String>,
    /// Whether a piece there is gone too, which it swallows.
    swallows: bool,
}

/// That of the stage shown, if it is one: it says that a piece whose look has a `breach` went
/// somewhere, or stayed there, and in the next something fewer stands there.
fn breach_of<'a>(table: &'a Table, kit: &'a Kit) -> Option<Breach<'a>> {
    let staged = table.staged().filter(|_| table.again.is_none())?;
    let stage = staged.stage();
    let look = kit.pieces.get(&stage.piece)?.breaches.as_ref()?;
    let to = stage.to.as_str();
    if to.is_empty() {
        return None;
    }
    let (now, next) = (&table.state.state, staged.next().state);
    let built = |p: &Position| p.badges().remove(to).unwrap_or_default();
    let (was, left) = (built(now), built(&next));
    let badge = was
        .iter()
        .find(|key| !left.contains(key))
        .filter(|_| left.len() < was.len())
        .cloned();
    let stood = |p: &Position| p.cells.get(to).map_or(0, Vec::len);
    let swallows = stood(&next) < stood(now);
    (badge.is_some() || swallows).then_some(Breach {
        look,
        piece: &stage.piece,
        from: &stage.from,
        to,
        badge,
        swallows,
    })
}

/// As a stage that has a piece break up through the ground is shown (`breach_of`), begins its scene
/// where what it destroys stands: the piece waits unseen under it (`Breaching`), and a copy of it goes
/// down where it was (`Diving`), if it was anywhere. As with a piece carried across, its model is
/// looked for until it is laid. Not with *Still pieces*.
#[allow(clippy::type_complexity)]
fn begin_breach(
    mut commands: Commands,
    watch: Res<WatchStatus>,
    graphics: Option<Res<crate::graphics::Graphics>>,
    roots: Query<(Entity, &Kit), With<BoardRoot>>,
    pieces: Query<(
        Entity,
        Ref<PieceAt>,
        &Transform,
        Option<&Rest>,
        Option<&Dropping>,
    )>,
    (badges, printed): (Query<(&BadgeAt, &Rest)>, Query<&Printed>),
    mut seen: Local<Option<((String, Tick), bool)>>,
) {
    let Some(table) = watch.table.as_ref() else {
        return;
    };
    let Some(tick) = table.tick() else {
        return;
    };
    let key = (table.room_code.clone(), tick);
    if !seen.as_ref().is_some_and(|(was, _)| *was == key) {
        *seen = Some((key, true));
    }
    let Some((_, waiting)) = seen.as_mut().filter(|(_, waiting)| *waiting) else {
        return;
    };
    *waiting = false;
    let Ok((root, kit)) = roots.single() else {
        return;
    };
    let still = graphics.is_some_and(|g| g.still_pieces);
    let Some(breach) = breach_of(table, kit).filter(|_| !still) else {
        return;
    };
    let Some(centre) = kit.layout.centres.get(breach.to) else {
        return;
    };
    let Some((entity, at, t, rest, dropping)) = pieces
        .iter()
        .filter(|(_, at, ..)| at.cell == breach.to && at.piece.piece == breach.piece)
        .max_by_key(|(_, at, ..)| at.layer)
    else {
        *waiting = true;
        return;
    };
    let mut stands = rest.map_or(*t, |r| r.0);
    if let Some(dropping) = dropping {
        stands.translation.y = dropping.to;
    }
    let built = badges
        .iter()
        .find(|(b, _)| b.cell == breach.to && Some(&b.key) == breach.badge.as_ref())
        // Where it comes to rest: what is there makes room for the piece as it is laid.
        .map(|(_, rest)| rest.0);
    let mut foot = built.unwrap_or(stands).translation;
    foot.y = kit.surface + portal::LIFT;
    let kind = kit.piece(breach.piece);
    let s = stands.scale / kind.size;
    let depth = kind.height * s.y + PASSAGE_CLEAR;
    let across = (kind.high - kind.low).abs();
    let reach = 0.5 * across.x.max(across.z) * s.x;
    let mut look = breach.look.clone();
    if !breach.swallows {
        look.sounds.swallows = None;
    }
    let mut comes = stands;
    (comes.translation.x, comes.translation.z) = (foot.x, foot.z);
    let maw = look.maw.map(Vec3::from_array);
    let element = crate::sea::Element::Breach(look);
    let seq = table.state.move_seq;
    let tall = kind.height * s.y;
    // How far the board's picture goes, if it has one.
    let picture = printed
        .iter()
        .find(|p| p.over == 0)
        .and_then(|p| p.on.first());
    let scene = commands
        .spawn((
            Name::new(format!("The ground of {} broken", breach.to)),
            crate::sea::Rising::new(breach.to.into(), reach, tall, element, seq)
                .with_eyes(maw.iter().map(|m| comes.rotation * (comes.scale * *m))),
            Struck {
                tick,
                built,
                room: picture.map(|(c, _)| Rect::from_corners(c[0], c[2])),
            },
            Transform::from_translation(foot),
            Visibility::default(),
            ChildOf(root),
        ))
        .id();
    // Where it was before: elsewhere, or there, and not one just come onto the board.
    let from = kit.layout.centres.get(breach.from);
    if from.is_some() || !at.is_added() {
        let mut from_there = stands;
        from_there.translation += from.map_or(Vec3::ZERO, |from| *from - *centre);
        commands.spawn((
            Name::new(format!("{} going under", breach.piece)),
            Mesh3d(kind.mesh.clone()),
            MeshMaterial3d(kit.wears(kind, &at.piece.color)),
            from_there,
            OfKind(breach.piece.to_string()),
            Pickable::IGNORE,
            ChildOf(root),
            Diving {
                from: from_there,
                depth,
                secs: 0.0,
            },
        ));
    }
    commands.entity(entity).remove::<Dropping>().insert((
        Visibility::Hidden,
        Rest(stands),
        Breaching {
            scene,
            at: comes,
            depth,
            begun: false,
        },
    ));
}

/// What is taken off the board where a piece bursts out of the ground goes with it: a piece is thrown
/// up and into its maw (`Swallowed`), and what was built there gives way to its wreck.
fn take_in(
    mut commands: Commands,
    going: Query<(Entity, &Leaving, &Transform), Added<Leaving>>,
    scenes: Query<(Entity, &crate::sea::Rising), With<Struck>>,
) {
    for (n, (entity, leaving, at)) in going.iter().enumerate() {
        let there = scenes
            .iter()
            .find(|(_, s)| s.cell == leaving.from && s.cut.is_none() && s.secs < breach::GULPS);
        let Some((scene, rising)) = there else {
            continue;
        };
        if !leaving.built {
            let own = chance(&leaving.from, n, 7);
            commands
                .entity(entity)
                .remove::<Leaving>()
                .insert(Swallowed {
                    scene,
                    from: *at,
                    own,
                });
        } else if let crate::sea::Element::Breach(look) = &rising.element
            && look.wreck.is_some()
        {
            commands.entity(entity).despawn();
        }
    }
}

/// How many of each kind and color of piece fewer the table has (`wanted`) than are shown: as
/// many as were taken off it. A piece that moved, passed to another board or stands elsewhere
/// in its crowd is still on it; one that turned over is another color.
fn fewer_on_table<'a>(
    shown: impl IntoIterator<Item = &'a PieceAt>,
    wanted: &'a [PieceAt],
) -> HashMap<(&'a str, &'a str), u32> {
    let mut out: HashMap<(&str, &str), i64> = HashMap::new();
    for at in shown {
        *out.entry((at.piece.piece.as_str(), at.piece.color.as_str()))
            .or_default() += i64::from(at.many);
    }
    for at in wanted {
        *out.entry((at.piece.piece.as_str(), at.piece.color.as_str()))
            .or_default() -= i64::from(at.many);
    }
    out.into_iter()
        .filter(|(_, n)| *n > 0)
        .map(|(k, n)| (k, u32::try_from(n).unwrap_or(u32::MAX)))
        .collect()
}

/// A piece taken off the table whose look says how it falls (`rig::TAKEN`): it plays that
/// where it stood, nothing of the game's any longer (no `PieceAt`, never picked), and then
/// shrinks away (`GOING`) and is gone (`leave_pieces`). With *Still pieces*, it only shrinks.
#[derive(Component, Debug, Default)]
struct Leaving {
    /// Where it stood, and whether it was a badge's: built there, not standing there.
    from: String,
    built: bool,
    secs: f32,
    /// Its size as it began to go, once seen.
    scale: Option<Vec3>,
    /// Whether its clip has been asked for.
    started: bool,
}

/// How long a piece taken off the table takes to shrink away once its clip is done, and the
/// longest its clip may hold it there.
const GOING: f32 = 0.3;
const FALLING_MOST: f32 = 3.0;

/// Plays each leaving piece's `taken`, then shrinks it away and takes it off the table.
#[allow(clippy::type_complexity)]
fn leave_pieces(
    mut commands: Commands,
    time: Res<Time>,
    rigs: Res<Rigs>,
    // None in an app with no animation (a test's).
    clips: Option<Res<Assets<AnimationClip>>>,
    graphics: Option<Res<crate::graphics::Graphics>>,
    mut pieces: Query<(Entity, &mut Leaving, &mut Transform, Option<&Mesh3d>)>,
) {
    let still = graphics.is_some_and(|g| g.still_pieces);
    for (entity, mut leaving, mut t, mesh) in &mut pieces {
        let scale = *leaving.scale.get_or_insert(t.scale);
        let rigged = !still && mesh.is_some_and(|m| rigs.has_moment(m.id(), rig::TAKEN));
        if rigged && !leaving.started {
            leaving.started = true;
            commands.entity(entity).insert(rig::Play(rig::TAKEN.into()));
        }
        leaving.secs += time.delta_secs();
        let falling = if rigged {
            mesh.zip(clips.as_deref())
                .and_then(|(m, clips)| rigs.length(m.id(), rig::TAKEN, clips))
                .unwrap_or(0.0)
                .min(FALLING_MOST)
        } else {
            0.0
        };
        match going(leaving.secs, falling) {
            None => commands.entity(entity).despawn(),
            Some(size) => t.scale = scale * size,
        }
    }
}

/// How large a piece leaving the table is drawn, `secs` after it began to, against its size
/// then, when its fall takes `falling`: whole while it falls, then less and less over `GOING`;
/// none once it is gone. Never quite nothing while drawn: a skin scaled to nothing has no
/// normals.
fn going(secs: f32, falling: f32) -> Option<f32> {
    let t = (secs - falling) / GOING;
    if t >= 1.0 {
        return None;
    }
    let t = t.clamp(0.0, 1.0);
    Some((1.0 - t * t * (3.0 - 2.0 * t)).max(0.01))
}

/// The pieces where a battle is fought play `fights` as its dice are thrown (`battle::Follow`),
/// each that has a clip for it, whoever's: a throw seen as the game is opened, at rest, is not
/// thrown, and a reroll is thrown again.
#[allow(clippy::type_complexity)]
fn fight_moments(
    mut commands: Commands,
    followed: Option<Res<crate::battle::Follow>>,
    rigs: Res<Rigs>,
    graphics: Option<Res<crate::graphics::Graphics>>,
    mut seen: Local<Option<(String, u64)>>,
    pieces: Query<
        (Entity, &PieceAt, &Mesh3d),
        (
            With<rig::Dressed>,
            Without<Ghost>,
            Without<Taken>,
            Without<Rising>,
        ),
    >,
) {
    let thrown = followed.as_ref().and_then(|f| {
        let battle = f.battle.as_ref().filter(|_| f.visible)?;
        let (_, at) = f.thrown.as_ref().filter(|(_, at)| at.is_finite())?;
        Some((battle.area.clone(), at.to_bits()))
    });
    if *seen == thrown {
        return;
    }
    seen.clone_from(&thrown);
    let Some((area, _)) = thrown else {
        return;
    };
    if graphics.is_some_and(|g| g.still_pieces) {
        return;
    }
    for (entity, at, mesh) in &pieces {
        if at.cell == area && rigs.has_moment(mesh.id(), rig::FIGHTS) {
            commands
                .entity(entity)
                .insert(rig::Play(rig::FIGHTS.into()));
        }
    }
}

/// What one of a crowd is set down by (`stance`), in place of its position and its place in
/// the position's list: its position, kind and color, so it stands the same way however many
/// it stands for and wherever the server lists them.
fn one_of_crowd(cell: &str, piece: &PieceOnBoard, nth: u32) -> String {
    format!("{cell} {} {} {nth}", piece.piece, piece.color)
}

/// The model of a crowd that the one shown as `was` now is, if it is still there and not as
/// it was: `wanted` has one of its kind and color at its position (`PieceAt::same_of_crowd`),
/// standing elsewhere, another size or for another count. None on a board whose pieces stack.
fn stays_in_crowd<'a>(kit: &Kit, was: &PieceAt, wanted: &'a [PieceAt]) -> Option<&'a PieceAt> {
    kit.crowd.as_ref()?;
    wanted.iter().find(|now| now.same_of_crowd(was))
}

/// How far under the surface a piece passing by portal goes past its own height, so its top is
/// well under.
const PASSAGE_CLEAR: f32 = 0.001;

/// Which of a game's boards (`parts`) the position `cell` is on.
fn which_board(board: &Board, cell: &str) -> Option<usize> {
    parts(board)
        .iter()
        .position(|part| part.iter().any(|p| p.id == cell))
}

/// The position of board `on` (of `parts`) at the same place in it as `cell` is in its own: by
/// their layout coordinates from each board's least, so Alice chess's e4 on board A is m4 on
/// board B.
pub fn twin(board: &Board, cell: &str, on: usize) -> Option<String> {
    let parts = parts(board);
    let own = parts
        .iter()
        .find(|part| part.iter().any(|p| p.id == cell))?;
    let p = own.iter().find(|p| p.id == cell)?;
    let other = parts.get(on)?;
    let offset = Vec2::new(p.x, p.y) - bounds(own).0;
    let wanted = bounds(other).0 + offset;
    other
        .iter()
        .find(|q| (Vec2::new(q.x, q.y) - wanted).length() < 1e-3)
        .map(|q| q.id.clone())
}

/// Where a piece of `color` new on position `cell` passed from, for a game on several boards:
/// the same position of another board that a piece of its color left in the same change
/// (`left`, by position and color). A pawn promoted as it passes is another kind of piece, so
/// the kind is not asked; in castling the king and the rook each pass from their own.
pub fn passes_from(
    board: &Board,
    cell: &str,
    color: &str,
    left: &[(&str, &str)],
) -> Option<String> {
    let on = which_board(board, cell)?;
    let from = left
        .iter()
        .filter(|(_, c)| *c == color)
        .find_map(|(at, _)| which_board(board, at).filter(|b| *b != on))?;
    twin(board, cell, from)
}

/// Whether the piece shown as `was` is the piece `now` turned over: the same kind of piece, of
/// two sides, in the same place, another seat's.
fn turns_over(kit: &Kit, was: &PieceAt, now: &PieceAt) -> bool {
    was.cell == now.cell
        && was.layer == now.layer
        && was.under == now.under
        && was.piece.piece == now.piece.piece
        && was.piece.color != now.piece.color
        && kit.piece(&now.piece.piece).sides.is_some()
}

/// Each seat's tray brought up to its count: pieces that left the board (`gone`) and that a
/// seat's count going up says it captured are carried there from where they stood (returned, to
/// be kept), others it captured that nobody saw (a game opened part way through) laid there at
/// once, and the last taken out of a tray whose count went down. `held` is what the trays hold.
fn fill_trays(
    commands: &mut Commands,
    root: Entity,
    kit: &Kit,
    table: &Table,
    gone: &[(Entity, &PieceAt)],
    held: &[(Entity, InTray)],
) -> Vec<Entity> {
    if kit.trays.is_empty() {
        return Vec::new();
    }
    let had: Vec<usize> = (0..kit.trays.len())
        .map(|seat| held.iter().filter(|(_, t)| t.seat == seat).count())
        .collect();
    let counts: Vec<u32> = kit
        .trays
        .iter()
        .map(|t| match &kit.score {
            Some((counter, _)) => table
                .state
                .state
                .view_counter(t.number, counter)
                .unwrap_or(0),
            None => table.state.state.count(&t.seat, &kit.counter),
        })
        .collect();
    let colors: Vec<Vec<String>> = kit.trays.iter().map(|t| t.colors.clone()).collect();
    // A score kept with the seats' own pieces takes only its kind (a ring, not the row's
    // discs that went with it).
    let gone: Vec<(Entity, &PieceAt)> = gone
        .iter()
        .filter(|(_, at)| {
            kit.score
                .as_ref()
                .is_none_or(|(_, piece)| *piece == at.piece.piece)
        })
        .copied()
        .collect();
    let gone = gone.as_slice();
    let gone_colors: Vec<&str> = gone
        .iter()
        .map(|(_, at)| kit.color_of(&at.piece.piece, &at.piece.color))
        .collect();
    let mut taken = Vec::new();
    let own = kit.score.is_some();
    for (seat, change) in trays::fill(&had, &counts, &colors, &gone_colors, own)
        .into_iter()
        .enumerate()
    {
        let mut last: Vec<&(Entity, InTray)> =
            held.iter().filter(|(_, t)| t.seat == seat).collect();
        last.sort_by_key(|(_, t)| std::cmp::Reverse(t.index));
        for (entity, _) in last.into_iter().take(change.drop) {
            commands.entity(*entity).despawn();
        }
        for (k, source) in change.add.into_iter().enumerate() {
            let index = had[seat] + k;
            match source {
                trays::Source::Board(i) => {
                    let (entity, at) = gone[i];
                    let Some(to) = kit.in_tray(&at.piece.piece, &at.piece.color, seat, index)
                    else {
                        continue;
                    };
                    commands
                        .entity(entity)
                        .remove::<(PieceAt, Spot, Pickable, Dropping)>()
                        .insert((
                            Name::new(format!("{} captured by seat {}", at.piece.piece, seat + 1)),
                            InTray { seat, index },
                            Rest(to),
                            Route {
                                delay: CAPTURE_WAIT + CAPTURE_EACH * taken.len() as f32,
                                over: CAPTURE_OVER * kit.scale,
                                across: CAPTURE_ACROSS,
                                lands: Some(lands_in_tray(kit)),
                            },
                            Carry::Put(to),
                        ));
                    taken.push(entity);
                }
                trays::Source::Unseen(color) => {
                    let id = match &kit.score {
                        Some((_, piece)) => piece.as_str(),
                        None => kit.kind_in(&color),
                    };
                    let Some(to) = kit.in_tray(id, &color, seat, index) else {
                        continue;
                    };
                    let kind = kit.piece(id);
                    let material = kit.wears(kind, &color);
                    commands.spawn((
                        Name::new(format!("{color} captured by seat {}", seat + 1)),
                        Mesh3d(kind.mesh.clone()),
                        MeshMaterial3d(material),
                        to,
                        Rest(to),
                        InTray { seat, index },
                        ChildOf(root),
                    ));
                }
            }
        }
    }
    taken
}

/// The sound a piece carried to a tray makes as it lands there: a capture's, or where the look
/// keeps a score with the seats' own pieces (`[score]`), a point scored, cheered as a win is.
fn lands_in_tray(kit: &Kit) -> Cue {
    if kit.score.is_some() {
        Cue::Win
    } else {
        Cue::Capture
    }
}

/// A number from 0 to 1 for a place on the board and what it is for: the same for the same
/// place, and different from place to place. FNV-1a: small, and the same everywhere.
fn chance(cell: &str, layer: usize, what: u8) -> f32 {
    let mut h: u32 = 0x811c_9dc5;
    for b in cell.bytes().chain([layer as u8, what]) {
        h = (h ^ b as u32).wrapping_mul(0x0100_0193);
    }
    // FNV's low bits are its weakest; fold the high ones in.
    h ^= h >> 15;
    (h % 10_000) as f32 / 10_000.0
}

/// How far a piece is turned about its axis, so no two stones' lines lie the same way.
fn yaw(cell: &str, layer: usize) -> f32 {
    chance(cell, layer, 0) * TAU
}

/// How a piece lies: turned about its axis, and leaning a degree or so, as no two stones put
/// down by hand lie quite alike.
fn lie(cell: &str, layer: usize) -> Quat {
    let lean_towards = chance(cell, layer, 1) * TAU;
    let lean = (chance(cell, layer, 2) * 1.2).to_radians();
    let axis = Vec3::new(lean_towards.cos(), 0.0, lean_towards.sin());
    Quat::from_axis_angle(axis, lean) * Quat::from_rotation_y(yaw(cell, layer))
}

/// How big a piece is, against the model: within 2 % either way, as stones are.
fn size(cell: &str, layer: usize) -> f32 {
    1.0 + (chance(cell, layer, 3) - 0.5) * 0.04
}

/// How a piece is set down on its position.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Stance {
    turn: Quat,
    /// How big it is against its model.
    size: f32,
    /// How far from the position's middle it is, across the board (x, z), in metres at the
    /// full pitch.
    aside: Vec2,
}

/// How a piece is set down, by the way its kind is: the same for the same place, and different
/// from place to place, so each piece of a stack has its own. `facing` is the way a piece with
/// a face looks, a turn about the vertical (`Kit::facing_of`): across the board from its seat's
/// side, or at the seat in front; either give or take a little, so a crowd of them is not
/// drilled.
fn stance(stands: Stands, cell: &str, layer: usize, facing: f32) -> Stance {
    let off = |what: u8, by: f32| (chance(cell, layer, what) - 0.5) * 2.0 * by;
    let upright = |turn: f32| Stance {
        turn: Quat::from_rotation_y(turn),
        size: 1.0,
        aside: Vec2::ZERO,
    };
    match stands {
        Stands::Loose => Stance {
            turn: lie(cell, layer),
            size: size(cell, layer),
            aside: Vec2::ZERO,
        },
        Stands::Upright => upright(yaw(cell, layer)),
        Stands::Square => {
            let quarters = (chance(cell, layer, 4) * 4.0).floor();
            Stance {
                aside: Vec2::new(off(7, SQUARE_ASIDE), off(8, SQUARE_ASIDE)),
                ..upright(quarters * FRAC_PI_2 + off(5, SQUARE_OFF))
            }
        }
        Stands::Forward | Stands::Front => upright(facing + off(6, FORWARD_OFF)),
        Stands::Fitted => upright(0.0),
    }
}

/// Every piece of the position, bottom of each stack first; or, where the pieces at a
/// position stand side by side (`Kit::crowd`), each model that stands for those of one kind
/// and color there, as the move being built for it (`turn`) leaves them: a crowd has no top to
/// lift a piece from, so what it moves is drawn where it went, and the model of its kind where
/// it was stands for one fewer (`crowd_after`).
///
/// Where they stand as a crowd, what the move being built puts down (`coming`) is counted
/// among them, so they stand aside to where they will stand once it is there, and are as small
/// as they will then be; it is drawn see-through, not here (`show_turn`).
fn wanted_pieces(
    table: &Table,
    kit: &Kit,
    previews: &[&Position],
    turn: Option<&Turn>,
    coming: &[(&str, String)],
) -> Vec<PieceAt> {
    let mut out = Vec::new();
    let marks = Marks::during(&table.state.state, turn);
    let cells = crowd_cells(table, kit, turn, coming);
    // How many of those at each position the move puts down: the last there.
    let new_at = |cell: &str| coming.iter().filter(|(c, _)| *c == cell).count();
    let scale = kit
        .crowd
        .as_ref()
        .map_or(1.0, |crowd| kit.crowd_scale(crowd, &marks, &cells, None));
    for (cell, stack) in &cells {
        let mut under = kit.floor(&marks, cell);
        let alone = |layer: usize, piece: PieceOnBoard, under: f32, showing: u8| PieceAt {
            cell: cell.clone(),
            layer,
            piece,
            under: (under * 1e6_f32).round() as u32,
            showing,
            aside: (0, 0),
            small: 10_000,
            many: 1,
            on_badge: false,
            nth: 0,
        };
        if let Some(crowd) = &kit.crowd {
            let Stood {
                groups,
                crowd: stood,
                badges: on,
            } = kit.crowded(crowd, &marks, (cell, stack), scale);
            let micro = |at: Vec2| {
                (
                    (at.x * 1e6_f32).round() as i32,
                    (at.y * 1e6_f32).round() as i32,
                )
            };
            let small = (stood.scale * 1e4_f32).round() as u32;
            // One that stands on a badge's piece: in its middle, on what it rests things at,
            // which is as much lower as the crowd is smaller.
            for ((_, badge), (at, place)) in kit.badges_at(&marks, cell).into_iter().zip(&on) {
                if let Some(place) = *place {
                    let rests = kit.piece(badge).rests * stood.scale;
                    out.push(PieceAt {
                        aside: micro(*at),
                        small,
                        on_badge: true,
                        ..alone(place, stack[place].clone(), under + rests, 0)
                    });
                }
            }
            let nths: Vec<u32> = groups
                .iter()
                .enumerate()
                .map(|(i, g)| groups[..i].iter().filter(|o| o.piece == g.piece).count() as u32)
                .collect();
            let new = stack.len().saturating_sub(new_at(cell));
            for ((group, at), nth) in groups.into_iter().zip(&stood.at).zip(nths) {
                if group.last >= new {
                    continue;
                }
                out.push(PieceAt {
                    aside: micro(*at),
                    small,
                    many: group.count as u32,
                    nth,
                    ..alone(group.last, group.piece, under, 0)
                });
            }
            continue;
        }
        // A stack drawn as a die is its top piece alone, showing the stack's count.
        let counted: Vec<&PieceOnBoard> = stack.iter().collect();
        if let (Some(showing), Some(top)) = (kit.die_shows(&counted), stack.last()) {
            out.push(alone(0, top.clone(), under, showing));
            continue;
        }
        for (layer, piece) in stack.iter().enumerate() {
            let mut piece = piece.clone();
            // A piece of two sides that the move being built turns over (the discs a ring
            // jumps) is shown turned, as the server's preview has it, until the move is played
            // or taken back; and one it then takes away, as the last preview to have it had it.
            if let Some(after) = previews
                .iter()
                .find_map(|p| {
                    p.cells
                        .get(cell)?
                        .get(layer)
                        .filter(|a| a.piece == piece.piece)
                })
                .filter(|a| a.color != piece.color)
                .filter(|_| kit.piece(&piece.piece).sides.is_some())
            {
                piece.color = after.color.clone();
            }
            let rests = kit.piece(&piece.piece).rests;
            out.push(alone(layer, piece, under, 0));
            under += rests;
        }
    }
    out
}

/// One of a crowd that stands elsewhere in it now, another size, or for another count: the same
/// model, which goes where it now stands by itself (`hand::carry`, to its `Rest`; at once
/// unless `glide`) with its new number over it.
fn stand_elsewhere(
    commands: &mut Commands,
    kit: &Kit,
    (entity, now): (Entity, &PieceAt),
    centre: Vec3,
    glide: bool,
) {
    let rest = kit.rest_of(now, centre);
    let mut piece = commands.entity(entity);
    piece.remove::<Dropping>().insert((Rest(rest), now.clone()));
    if !glide {
        piece.insert(rest);
    }
    match kit.counted(now, &rest) {
        Some(counted) => piece.insert(counted),
        None => piece.remove::<Counted>(),
    };
}

/// Where pieces stand as a crowd, those of a position the pointer is over where a click would
/// put one down stand aside to where they will stand once it is there, and every piece is as
/// small as it will then be (`wanted_pieces`); they go back as the pointer leaves. What the
/// move puts down is shown there see-through (`show_turn`). The rest of the board's pieces are
/// `sync_board`'s, which makes room the same way whenever the game changes.
fn make_room(
    mut commands: Commands,
    watch: Res<WatchStatus>,
    hovering: Res<Hovering>,
    roots: Query<&Kit, With<BoardRoot>>,
    pieces: Query<(Entity, &PieceAt)>,
    in_flight: Query<&FromBowl>,
) {
    let (Some(table), Ok(kit)) = (&watch.table, roots.single()) else {
        return;
    };
    if watch.is_changed() || kit.crowd.is_none() || table.looked_at().is_some() {
        return;
    }
    let in_flight: Vec<&str> = in_flight.iter().filter_map(|f| f.cell.as_deref()).collect();
    let turn = watch.turn.as_ref();
    let coming = turn
        .map(|t| coming(kit, table, t, hovering.0.as_deref(), &in_flight))
        .unwrap_or_default();
    let previews = turn.map(Turn::previews).unwrap_or_default();
    let wanted = wanted_pieces(table, kit, &previews, turn, &coming);
    for (entity, at) in &pieces {
        if wanted.contains(at) {
            continue;
        }
        if let Some(now) = stays_in_crowd(kit, at, &wanted)
            && let Some(centre) = kit.layout.centres.get(&now.cell)
        {
            stand_elsewhere(&mut commands, kit, (entity, now), *centre, true);
        }
    }
}

/// The pieces at each position as the move being built leaves them: what a sacrifice took gone
/// until the move is played or taken back (`take_offered`); and where the pieces stand as a
/// crowd, what it moves where it went (`crowd_after`) and what it puts down (`coming`, of the
/// mover's color) among those there, each last at its position.
fn crowd_cells(
    table: &Table,
    kit: &Kit,
    turn: Option<&Turn>,
    coming: &[(&str, String)],
) -> BTreeMap<String, Vec<PieceOnBoard>> {
    unmarked(crowd_cells_marked(table, kit, turn, coming))
}

/// The places among `crowd_cells` (`turn` with nothing put down) of the pieces the move being
/// built has moved to another position, where the pieces stand as a crowd: drawn see-through
/// there until the move is played, as a piece carried is where it lands (`show_taken`).
fn crowd_moved(table: &Table, kit: &Kit, turn: Option<&Turn>) -> BTreeSet<(String, usize)> {
    let mut out = BTreeSet::new();
    for (cell, stack) in crowd_cells_marked(table, kit, turn, &[]) {
        for (place, (_, moved)) in stack.iter().enumerate() {
            if *moved {
                out.insert((cell.clone(), place));
            }
        }
    }
    out
}

/// `crowd_cells`, each piece marked with whether the move being built moved it to another
/// position.
fn crowd_cells_marked(
    table: &Table,
    kit: &Kit,
    turn: Option<&Turn>,
    coming: &[(&str, String)],
) -> BTreeMap<String, Vec<(PieceOnBoard, bool)>> {
    let turn = turn.filter(|t| t.asked_at == table.state.move_seq);
    let mover = table.yours().map_or("", |s| s.color.as_str());
    let crowded = kit.crowd.is_some();
    let moved = turn
        .filter(|_| crowded)
        .map(Turn::moved)
        .unwrap_or_default();
    let mut cells = crowd_after_marked(&table.state.state.cells, &moved, mover);
    if let Some(turn) = turn {
        let (_, taken) = turn.offered(&kit.offer.choose, &kit.offer.take);
        take_offered(&mut cells, &taken, mover);
        if crowded && let Some((preview, made)) = turn.preview_of() {
            let mut known = crowd_after_marked(&table.state.state.cells, &moves_of(made), mover);
            take_offered(&mut known, &taken, mover);
            // A piece given up stands there until the move is sent.
            let given = turn.given();
            let theirs = given_color(table, kit).unwrap_or(mover);
            take_offered(&mut known, &named(&given, kit), theirs);
            take_previewed(&mut cells, &unmarked(known), &preview.cells);
        }
    }
    if crowded {
        for (cell, id) in coming {
            cells.entry(cell.to_string()).or_default().push((
                PieceOnBoard {
                    piece: id.clone(),
                    color: mover.to_string(),
                },
                false,
            ));
        }
    }
    cells
}

/// `given`, each piece by its kind alone where the look names the one on a badge apart
/// (`picks::posted`).
fn named<'a>(given: &[Offered<'a>], kit: &Kit) -> Vec<Offered<'a>> {
    given
        .iter()
        .map(|o| Offered {
            piece: o.piece.map(|p| crate::picks::posted(&kit.panel, p).0),
            ..*o
        })
        .collect()
}

/// The color of the pieces given up, where the position says they are another seat's.
fn given_color<'a>(table: &'a Table, kit: &Kit) -> Option<&'a str> {
    crate::picks::given_color(&kit.panel, &table.state.state)
}

/// The pieces of `marked`, without their marks.
fn unmarked(
    marked: BTreeMap<String, Vec<(PieceOnBoard, bool)>>,
) -> BTreeMap<String, Vec<PieceOnBoard>> {
    marked
        .into_iter()
        .map(|(cell, stack)| (cell, stack.into_iter().map(|(p, _)| p).collect()))
        .collect()
}

/// The pieces at each position after the moves `moved`, for a board whose pieces stand as a
/// crowd: each taken from among those where it was and put among those where it went. A crowd
/// has no top, so the piece taken is the last there of the kind its selection names, and of
/// the mover's `color` where one is; the last there of any kind where it names none.
fn crowd_after(
    cells: &BTreeMap<String, Vec<PieceOnBoard>>,
    moved: &[Moved],
    color: &str,
) -> BTreeMap<String, Vec<PieceOnBoard>> {
    unmarked(crowd_after_marked(cells, moved, color))
}

/// `crowd_after`, each piece marked with whether a move put it at another position than it
/// stood (one that steps off where it stands is not).
fn crowd_after_marked(
    cells: &BTreeMap<String, Vec<PieceOnBoard>>,
    moved: &[Moved],
    color: &str,
) -> BTreeMap<String, Vec<(PieceOnBoard, bool)>> {
    let mut after: BTreeMap<String, Vec<(PieceOnBoard, bool)>> = cells
        .iter()
        .map(|(cell, stack)| {
            (
                cell.clone(),
                stack.iter().map(|p| (p.clone(), false)).collect(),
            )
        })
        .collect();
    for m in moved {
        let Some(stack) = after.get_mut(m.from) else {
            continue;
        };
        let kind = |p: &PieceOnBoard| m.piece.is_none_or(|k| p.piece == k);
        let place = stack
            .iter()
            .rposition(|(p, _)| kind(p) && p.color == color)
            .or_else(|| stack.iter().rposition(|(p, _)| kind(p)));
        let Some(place) = place else {
            continue;
        };
        let (piece, was) = stack.remove(place);
        let moved = was || m.from != m.to;
        after
            .entry(m.to.to_string())
            .or_default()
            .push((piece, moved));
    }
    after
}

/// Takes off `cells` each of the seat's own pieces a sacrifice took (`Turn::offered`), as the
/// game takes it: the last there of its kind and of the seat's `color`.
fn take_offered(
    cells: &mut BTreeMap<String, Vec<(PieceOnBoard, bool)>>,
    taken: &[Offered],
    color: &str,
) {
    for o in taken {
        let Some(stack) = cells.get_mut(o.from) else {
            continue;
        };
        if let Some(place) = stack
            .iter()
            .rposition(|(p, _)| p.color == color && o.piece.is_none_or(|k| p.piece == k))
        {
            stack.remove(place);
        }
    }
}

/// Takes off `cells` what the server's preview of the selections made has taken off the board
/// (a unit a battle kills), for a board whose pieces stand as a crowd: at each position, of
/// each kind and color, as many as `known` (the position after the moves of those selections,
/// as `crowd_after` makes them) has there more than `preview`; one not moved there before one
/// that was, the last first. Never more at a position than it has fewer pieces in all, so a
/// piece the client moved where the server moved another of the position's is not taken too.
fn take_previewed(
    cells: &mut BTreeMap<String, Vec<(PieceOnBoard, bool)>>,
    known: &BTreeMap<String, Vec<PieceOnBoard>>,
    preview: &BTreeMap<String, Vec<PieceOnBoard>>,
) {
    let none: &[PieceOnBoard] = &[];
    for (cell, was) in known {
        let after = preview.get(cell).map_or(none, Vec::as_slice);
        let mut fewer = was.len().saturating_sub(after.len());
        let Some(stack) = cells.get_mut(cell) else {
            continue;
        };
        let mut kinds: Vec<&PieceOnBoard> = Vec::new();
        for p in was {
            if !kinds.contains(&p) {
                kinds.push(p);
            }
        }
        for kind in kinds {
            let count = |s: &[PieceOnBoard]| s.iter().filter(|p| *p == kind).count();
            let gone = count(was).saturating_sub(count(after)).min(fewer);
            for _ in 0..gone {
                let place = stack
                    .iter()
                    .rposition(|(p, moved)| p == kind && !moved)
                    .or_else(|| stack.iter().rposition(|(p, _)| p == kind));
                if let Some(place) = place {
                    stack.remove(place);
                    fewer -= 1;
                }
            }
        }
    }
}

/// Which of the pieces drawn the move being built offers up (`Turn::offered`), each of those it
/// names, of the seat's own `color`: where several of a kind stand, one not on a badge before
/// one that is (the badge's keeper is the last to go), and the last of them first. Each piece
/// is one of `shown`, by its place there.
fn offered_pieces(shown: &[&PieceAt], offered: &[Offered], color: &str) -> BTreeSet<usize> {
    let mut out = BTreeSet::new();
    for o in offered {
        let best = shown
            .iter()
            .enumerate()
            .filter(|(i, at)| {
                !out.contains(i)
                    && at.cell == o.from
                    && at.piece.color == color
                    && o.piece.is_none_or(|k| at.piece.piece == k)
            })
            .max_by_key(|(_, at)| (!at.on_badge, at.layer, at.nth))
            .map(|(i, _)| i);
        out.extend(best);
    }
    out
}

/// A piece the move being built offers up, kneeling (`rig::Holds`), so that a click on it
/// picks nothing more (`show_picks`).
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
struct Offering;

/// Gives each piece the move being built offers up (`offered_pieces`) its `offers` moment and
/// then its `offered` one, round and round (`rig::Holds`); takes that off one no longer
/// offered, which stands again. Every frame, since a piece may be drawn again at any time.
fn show_offered(
    mut commands: Commands,
    watch: Res<WatchStatus>,
    roots: Query<&Kit, With<BoardRoot>>,
    pieces: Query<(Entity, &PieceAt, Has<Offering>), Without<Ghost>>,
) {
    let (Some(table), Ok(kit)) = (&watch.table, roots.single()) else {
        return;
    };
    let offered = watch
        .turn
        .as_ref()
        .filter(|t| t.asked_at == table.state.move_seq)
        .map(|t| t.offered(&kit.offer.choose, &kit.offer.take).0)
        .unwrap_or_default();
    let mover = table.yours().map_or("", |s| s.color.as_str());
    let all: Vec<(Entity, &PieceAt, bool)> = pieces.iter().collect();
    let shown: Vec<&PieceAt> = all.iter().map(|(_, at, _)| *at).collect();
    let wanted = offered_pieces(&shown, &offered, mover);
    for (i, (entity, _, was)) in all.iter().enumerate() {
        match (wanted.contains(&i), *was) {
            (true, false) => {
                commands.entity(*entity).insert((
                    Offering,
                    rig::Play(rig::OFFERS.into()),
                    rig::Holds(rig::OFFERED.into()),
                ));
            }
            (false, true) => {
                commands.entity(*entity).remove::<(Offering, rig::Holds)>();
            }
            _ => {}
        }
    }
}

/// A piece the move being built gives up (`Turn::given`): it glows red, and stands there until
/// the move is sent.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
struct Given;

/// The piece a click would last have chosen by (`piece_aim`): of several alike, the one the
/// player gave up.
#[derive(Resource, Debug, Default)]
struct LastPicked(Option<PieceAt>);

/// Which of the pieces drawn is the one a selection gives up: `clicked`, where it is one the
/// selection may name, else one not on a badge before one that is, the last of them first; none
/// that is given up already (`taken`). One of `shown`, by its place there.
fn given_piece(
    shown: &[&PieceAt],
    (given, post): (&Offered, crate::picks::Post),
    color: &str,
    clicked: Option<&PieceAt>,
    taken: &[PieceAt],
) -> Option<usize> {
    let mut of = shown
        .iter()
        .enumerate()
        .filter(|(_, at)| {
            at.cell == given.from
                && at.piece.color == color
                && given.piece.is_none_or(|k| at.piece.piece == k)
                && post.is(at.on_badge)
                && !taken.iter().any(|t| t.same_of_crowd(at))
        })
        .collect::<Vec<_>>();
    of.sort_by_key(|(_, at)| {
        let clicked = clicked.is_some_and(|c| c.same_of_crowd(at));
        (clicked, !at.on_badge, at.layer, at.nth)
    });
    of.last().map(|(i, _)| *i)
}

/// Marks each piece the move being built gives up (`Given`), the one clicked where several are
/// alike. Every frame, since a piece may be drawn again at any time; which ones they are is
/// worked out again when the selections that give one up change, and for the last when it is
/// made again (another like it clicked instead).
fn show_given(
    mut commands: Commands,
    watch: Res<WatchStatus>,
    roots: Query<&Kit, With<BoardRoot>>,
    pieces: Query<(Entity, &PieceAt, Has<Given>), Without<Ghost>>,
    clicked: Res<LastPicked>,
    mut chosen: Local<Vec<PieceAt>>,
    mut was: Local<(Vec<String>, bool)>,
) {
    let (Some(table), Ok(kit)) = (&watch.table, roots.single()) else {
        return;
    };
    let turn = watch
        .turn
        .as_ref()
        .filter(|t| t.asked_at == table.state.move_seq);
    let given = turn.map(Turn::given).unwrap_or_default();
    let asking = turn.is_some_and(|t| t.stage == Stage::Asking);
    let now: (Vec<String>, bool) = (given.iter().map(|o| format!("{o:?}")).collect(), asking);
    if *was != now {
        let same = was.0.iter().zip(&now.0).take_while(|(a, b)| a == b).count();
        // Asked about again: the last is chosen anew.
        let keep = if asking && !was.1 {
            same.min(now.0.len().saturating_sub(1))
        } else {
            same
        };
        chosen.truncate(keep);
        let shown: Vec<&PieceAt> = pieces.iter().map(|(_, at, _)| at).collect();
        let mover = table.yours().map_or("", |s| s.color.as_str());
        let color = given_color(table, kit).unwrap_or(mover);
        for o in &given[chosen.len().min(given.len())..] {
            let (kind, post) = match o.piece {
                Some(name) => {
                    let (kind, post) = crate::picks::posted(&kit.panel, name);
                    (Some(kind), post)
                }
                None => (None, crate::picks::Post::Any),
            };
            let o = Offered { piece: kind, ..*o };
            let one = given_piece(&shown, (&o, post), color, clicked.0.as_ref(), &chosen);
            if let Some(i) = one {
                chosen.push(shown[i].clone());
            }
        }
        *was = now;
    }
    for (entity, at, marked) in &pieces {
        match (chosen.iter().any(|c| c.same_of_crowd(at)), marked) {
            (true, false) => {
                commands.entity(entity).insert(Given);
            }
            (false, true) => {
                commands.entity(entity).remove::<Given>();
            }
            _ => {}
        }
    }
}

/// How far from the middle of the table the frame of a game with no board reaches, in pitches:
/// as wide as the web page's smallest picture of such a game, nine cells, and a little more.
const TABLE_FRAME: f32 = 5.0;

/// The corners of the cells a game with no board is framed by: those within `TABLE_FRAME` of the
/// middle of its positions (`centres`, each with the cell's `corners`).
fn table_frame(centres: &[Vec2], corners: &[Vec2], pitch: f32) -> Vec<Vec2> {
    centres
        .iter()
        .filter(|c| c.length() <= TABLE_FRAME * pitch + 1e-4)
        .flat_map(|c| corners.iter().map(move |k| *c + *k))
        .collect()
}

/// The box these points cover; none of none.
fn covered(points: &[Vec2]) -> Option<Rect> {
    points
        .iter()
        .map(|p| Rect::from_center_size(*p, Vec2::ZERO))
        .reduce(|all, one| all.union(one))
}

fn build_board(
    commands: &mut Commands,
    tools: &mut Tools,
    table: &Table,
    layout: &Layout,
) -> (Entity, Kit) {
    let shape = CellShape::of(&table.info.board);
    let surface = Surface::of(&table.info.board, tools.look);
    let pitch = layout.pitch;
    // One material for the board's whole top, its cells and its margin alike, so the spaces are
    // the same wood in the same light as the wood round them: the board's wood, or what the
    // game's look makes its board of (a slab of stone).
    let wood = tools.material(&slab_material(tools.look));
    // Who sits where round it: whatever is laid for each seat is laid at its place, and the
    // seats in the order they sit, from the one in front, are `sat`.
    let seating = Seating::of(table, tools.look);
    let sat = seating.sat(&table.info.seats);

    let root = commands
        .spawn((
            Name::new(format!("Board of {}", table.info.name)),
            BoardRoot {
                room_code: table.room_code.clone(),
                front: seating.front,
            },
            Transform::default(),
            Visibility::default(),
        ))
        .id();

    // The slab: round every cell, or every point, with a margin of wood and a rounded top edge.
    let centres: Vec<Vec2> = layout
        .centres
        .values()
        .map(|c| Vec2::new(c.x, c.z))
        .collect();
    let corners = slab::cell_corners(shape, pitch);
    // A picture board's picture and areas, and the positions it gives no area: round spaces
    // beside it.
    let pictured = tools
        .look
        .and_then(|l| l.board.areas())
        .filter(|_| surface == Surface::Areas);
    let spare: Vec<(&String, Vec2)> = pictured
        .map(|areas| {
            let mut spare: Vec<(&String, Vec2)> = layout
                .centres
                .iter()
                .filter(|(id, _)| areas.stand_of(id).is_none())
                .map(|(id, c)| (id, Vec2::new(c.x, c.z)))
                .collect();
            spare.sort_by(|a, b| a.0.cmp(b.0));
            spare
        })
        .unwrap_or_default();
    // How far below the board's top the picture lies, in a hollow of its outline cut into the
    // slab: the positions beside it stay on the top.
    let sunk = pictured.map_or(0.0, |areas| areas.sunk);
    let hollow: Vec<Vec2> = match pictured {
        Some(areas) if sunk > 0.0 => Canvas::of(areas).corners().to_vec(),
        _ => Vec::new(),
    };
    let spot_corners = slab::cell_corners(CellShape::Spot, pitch);
    // Where play is on a board of these positions' cells or points.
    let playing_of = |centres: &[Vec2]| match (surface, pictured) {
        // The picture, and the round spaces beside it.
        (Surface::Areas, Some(areas)) => slab::hull(
            &Canvas::of(areas)
                .corners()
                .into_iter()
                .chain(
                    spare
                        .iter()
                        .flat_map(|(_, c)| spot_corners.iter().map(move |k| *c + *k)),
                )
                .collect::<Vec<_>>(),
        ),
        (Surface::Cells(_) | Surface::Table(_), _) => slab::hull(
            &centres
                .iter()
                .flat_map(|c| corners.iter().map(move |k| *c + *k))
                .collect::<Vec<_>>(),
        ),
        (Surface::Points | Surface::Areas, _) => slab::hull(centres),
    };
    // Each board's own centres: one board for most games, two side by side for Alice chess's.
    let boards: Vec<Vec<Vec2>> = layout
        .parts
        .iter()
        .map(|ids| {
            ids.iter()
                .filter_map(|id| layout.centres.get(id))
                .map(|c| Vec2::new(c.x, c.z))
                .collect()
        })
        .collect();
    // All of them together: what stands round the board (bowls, supply, trays) and the camera
    // keep clear of the whole, the space between boards too.
    let playing = playing_of(&centres);
    let margin = surface.margin(tools.look);
    let outline = match surface {
        Surface::Cells(_) | Surface::Points | Surface::Areas => {
            slab::grown(&playing, pitch * margin, 6)
        }
        // No board: what stands round it (the supply) and the camera keep to the middle of the
        // table, where play is, however far its positions reach.
        Surface::Table(_) => slab::grown(
            &slab::hull(&table_frame(&centres, &corners, pitch)),
            pitch * MARGIN,
            6,
        ),
    };
    let rim = Rim {
        height: BOARD_HEIGHT,
        radius: tools.look.and_then(|l| l.board.round).unwrap_or(RIM_RADIUS),
        steps: 5,
    };
    // The picture's hollow, its lip as round as the slab's edge, and the outline the top is cut
    // round to meet it.
    let (sunk_mesh, cut) = if hollow.len() >= 3 {
        let (mesh, cut) = slab::rounded_hollow(
            &hollow,
            0.0,
            rim.radius,
            (BOARD_HEIGHT, BOARD_HEIGHT - sunk),
            rim.steps,
        );
        (Some(mesh), cut)
    } else {
        (None, Vec::new())
    };
    // A goal's edge is found along its cells' outer sides, which a picture's areas have none of.
    let strips = match surface {
        Surface::Areas => Vec::new(),
        _ => goal_strips(&table.info, layout, shape),
    };
    let on_table = matches!(surface, Surface::Table(_));
    // A slab of wood for each board, with its own margin and rounded rim.
    let slabs: Vec<Vec<(Vec2, Vec2)>> = match boards.len() {
        0 | 1 => vec![outline.clone()],
        _ => boards
            .iter()
            .map(|b| slab::grown(&playing_of(b), pitch * margin, 6))
            .collect(),
    };
    // A track cut into the margin of a board of one slab, for a game whose look has one
    // (`track.rs`): its numbers, as the view lists them. Its top is cut round the track's spaces
    // once what lies in the margin is laid, below.
    let track = tools
        .look
        .and_then(|l| l.track.as_ref())
        .filter(|_| slabs.len() == 1 && !on_table)
        .map(|said| {
            (
                said,
                table.state.state.view_numbers(&said.view, &said.spaces),
            )
        })
        .filter(|(_, numbers)| !numbers.is_empty());
    for outline in slabs.iter().filter(|o| o.len() >= 3 && !on_table) {
        if track.is_none() {
            commands.spawn((
                Name::new("Board"),
                Mesh3d(tools.meshes.add(look::world_uvs(
                    slab::top_around(outline, &rim, &cut),
                    Vec3::ZERO,
                ))),
                MeshMaterial3d(wood.clone()),
                ChildOf(root),
            ));
        }
        if let Some(mesh) = &sunk_mesh {
            commands.spawn((
                Name::new("Board's hollow"),
                Mesh3d(tools.meshes.add(look::world_uvs(mesh.clone(), Vec3::ZERO))),
                MeshMaterial3d(wood.clone()),
                ChildOf(root),
            ));
        }
        // Its sides, each stretch in the wood of the goal it runs along, if any.
        let mut by_owner: BTreeMap<Option<Option<u32>>, Vec<usize>> = BTreeMap::new();
        for i in 0..outline.len() {
            by_owner
                .entry(rim_owner(outline, i, &strips))
                .or_default()
                .push(i);
        }
        for (owner, edges) in by_owner {
            let material = match owner {
                None => wood.clone(),
                Some(seat) => {
                    let spec = goal_material(tools, table, seat);
                    tools.material(&spec)
                }
            };
            commands.spawn((
                Name::new("Board's edge"),
                Mesh3d(tools.meshes.add(look::world_uvs(
                    slab::side(outline, &rim, &edges),
                    Vec3::ZERO,
                ))),
                MeshMaterial3d(material),
                ChildOf(root),
            ));
        }
    }

    // The grooves' material, made only for a board that has them: one made of the board's wood
    // is what the wood chosen changes (`TableOptions`).
    match surface {
        Surface::Cells(_) => {
            // The lines between the cells: each cell, darkened, under the cells, and grown so the
            // lines round the outside are as thick as those between cells.
            let line_corners = slab::cell_corners(shape, pitch * LINE_SCALE);
            commands.spawn((
                Name::new("Lines"),
                Mesh3d(tools.meshes.add(look::world_uvs(
                    slab::flat_cells(&centres, &line_corners, BOARD_HEIGHT + 0.0001),
                    Vec3::ZERO,
                ))),
                MeshMaterial3d(tools.material(&look::groove())),
                ChildOf(root),
            ));
            let cell_mesh = shape.mesh(pitch, CELL_SCALE, CELL_HEIGHT);
            let cell_outline =
                Outline::space(slab::cell_corners(shape, pitch * CELL_SCALE), CELL_HEIGHT);
            // A chessboard's two materials by turns, if the game's look has them.
            let squares = tools
                .look
                .and_then(|l| l.board.squares.clone())
                .map(|names| {
                    let look = tools.look.expect("a look has the names");
                    let specs = names.map(|n| look.materials.get(&n).cloned());
                    specs.map(|spec| Some(tools.material(&spec?)))
                });
            // Each board's from its own corner.
            let turns: HashMap<String, usize> = squares
                .as_ref()
                .map(|_| {
                    parts(&table.info.board)
                        .iter()
                        .flat_map(|part| by_turns(part))
                        .collect()
                })
                .unwrap_or_default();
            // A region's cells in their own material, if the game's look gives the region one.
            let regions: HashMap<&str, Handle<StandardMaterial>> = tools
                .look
                .map(|look| {
                    let named = &table.info.board.regions;
                    look.board
                        .regions
                        .iter()
                        .filter_map(|(region, name)| {
                            Some((named.get(region)?, look.materials.get(name)?.clone()))
                        })
                        .collect::<Vec<_>>()
                })
                .unwrap_or_default()
                .into_iter()
                .flat_map(|(cells, spec)| {
                    let material = tools.material(&spec);
                    cells.iter().map(move |c| (c.as_str(), material.clone()))
                })
                .collect();
            for (id, centre) in &layout.centres {
                let at = *centre + Vec3::Y * BOARD_HEIGHT;
                let material = regions
                    .get(id.as_str())
                    .cloned()
                    .or_else(|| {
                        squares
                            .as_ref()
                            .and_then(|s| s[turns.get(id).copied().unwrap_or(0)].clone())
                    })
                    .unwrap_or_else(|| wood.clone());
                commands.spawn((
                    Name::new(format!("Cell {id}")),
                    Mesh3d(tools.meshes.add(look::world_uvs(cell_mesh.clone(), at))),
                    MeshMaterial3d(material),
                    Transform::from_translation(at),
                    Cell { id: id.clone() },
                    cell_outline.clone(),
                    Spot(id.clone()),
                    Pickable::default(),
                    ChildOf(root),
                ));
            }
            // A border inlaid round the cells, if the game's look has one.
            let border = tools
                .look
                .and_then(|l| l.materials.get(l.board.border.as_ref()?))
                .cloned();
            if let Some(spec) = border {
                let material = tools.material(&spec);
                // Round each board's cells.
                for cells in &boards {
                    let band = slab::band(
                        &playing_of(cells),
                        pitch * BORDER.0,
                        pitch * BORDER.1,
                        BOARD_HEIGHT + 0.0002,
                    );
                    commands.spawn((
                        Name::new("Border"),
                        Mesh3d(tools.meshes.add(look::world_uvs(band, Vec3::ZERO))),
                        MeshMaterial3d(material.clone()),
                        ChildOf(root),
                    ));
                }
            }
        }
        Surface::Table(_) => {
            // Each position a cell a click lands on, unseen on the table; it glows while a click
            // there would be taken (`highlight.rs`).
            let unseen = tools.materials.add(StandardMaterial {
                base_color: Color::NONE,
                alpha_mode: AlphaMode::Blend,
                unlit: true,
                ..default()
            });
            let cell = tools.meshes.add(shape.flat(pitch * CELL_SCALE));
            let lit = Outline::space(slab::cell_corners(shape, pitch * CELL_SCALE), 0.0);
            for (id, centre) in &layout.centres {
                commands.spawn((
                    Name::new(format!("Cell {id}")),
                    Mesh3d(cell.clone()),
                    MeshMaterial3d(unseen.clone()),
                    Transform::from_translation(*centre + Vec3::Y * CELL_LIFT),
                    Cell { id: id.clone() },
                    lit.clone(),
                    Spot(id.clone()),
                    Pickable::default(),
                    ChildOf(root),
                ));
            }
        }
        Surface::Areas => {
            let areas = pictured.expect("a board on areas has them");
            let canvas = Canvas::of(areas);
            // The picture, on the slab's top, the board's wood round it.
            if let Some(spec) = tools.look.and_then(|l| l.materials.get(&areas.picture)) {
                let material = tools.material(&spec.clone());
                commands.spawn((
                    Name::new("Picture"),
                    Mesh3d(
                        tools
                            .meshes
                            .add(areas::picture(&canvas, BOARD_HEIGHT - sunk + PICTURE_LIFT)),
                    ),
                    MeshMaterial3d(material),
                    Printed {
                        on: areas::whole(&canvas),
                        over: 0,
                    },
                    ChildOf(root),
                ));
            }
            // Its layers over it, the last on top, each shown as the player chose (`MapLayers`).
            for (i, layer) in areas.layers.iter().enumerate() {
                let Some(spec) = tools.look.and_then(|l| l.materials.get(&layer.material)) else {
                    continue;
                };
                let material = tools.material(&spec.clone());
                let lift = PICTURE_LIFT + LAYER_LIFT * (i + 1) as f32;
                commands.spawn((
                    Name::new(format!("Layer {}", layer.label)),
                    Mesh3d(tools.meshes.add(areas::laid(
                        &canvas,
                        layer,
                        BOARD_HEIGHT - sunk + lift,
                    ))),
                    MeshMaterial3d(material),
                    LayerOf(layer.label.clone()),
                    Printed {
                        on: areas::patches(&canvas, layer),
                        over: i + 1,
                    },
                    Visibility::Inherited,
                    Pickable::IGNORE,
                    ChildOf(root),
                ));
            }
            // Each position's area a click lands on anywhere inside its outline, and nowhere
            // else: unseen over the picture, or a thin plate of its own where the look says. A
            // polygon each, so each is lit along its own outline (`highlight.rs`), all of an
            // area's with it. An area the game has no position for is not drawn.
            let unseen = tools.materials.add(StandardMaterial {
                base_color: Color::NONE,
                alpha_mode: AlphaMode::Blend,
                unlit: true,
                ..default()
            });
            let at = Vec3::Y * (BOARD_HEIGHT - sunk);
            for (id, area) in &areas.at {
                if !layout.centres.contains_key(id) {
                    continue;
                }
                let plate = tools
                    .look
                    .and_then(|l| l.material(area.plate.as_ref()))
                    .cloned()
                    .map(|spec| tools.material(&spec));
                let whole: Vec<Vec<Vec2>> =
                    area.outline.iter().map(|p| canvas.outline(p)).collect();
                for polygon in whole.clone() {
                    // One that cannot be cut into triangles (a problem of the look) is not
                    // drawn: there is nothing to find a click on.
                    if !areas::sound(&polygon) {
                        continue;
                    }
                    let mesh = areas::flat(std::slice::from_ref(&polygon), CELL_HEIGHT);
                    let mut mesh = look::world_uvs(mesh, at);
                    if area.pictured {
                        mesh = areas::pictured(mesh, &whole);
                    }
                    commands.spawn((
                        Name::new(format!("Area {id}")),
                        Mesh3d(tools.meshes.add(mesh)),
                        MeshMaterial3d(plate.clone().unwrap_or_else(|| unseen.clone())),
                        Transform::from_translation(at),
                        Cell { id: id.clone() },
                        Outline::area(polygon, CELL_HEIGHT),
                        Spot(id.clone()),
                        Pickable::default(),
                        ChildOf(root),
                    ));
                }
            }
            // A position the look gives no area: a round space on the wood beside the picture,
            // as on any board of spots.
            let spot = CellShape::Spot.mesh(pitch, CELL_SCALE, CELL_HEIGHT);
            let lit = Outline::space(
                slab::cell_corners(CellShape::Spot, pitch * CELL_SCALE),
                CELL_HEIGHT,
            );
            for (id, centre) in &spare {
                let at = Vec3::new(centre.x, BOARD_HEIGHT, centre.y);
                commands.spawn((
                    Name::new(format!("Cell {id}")),
                    Mesh3d(tools.meshes.add(look::world_uvs(spot.clone(), at))),
                    MeshMaterial3d(wood.clone()),
                    Transform::from_translation(at),
                    Cell { id: (*id).clone() },
                    lit.clone(),
                    Spot((*id).clone()),
                    Pickable::default(),
                    ChildOf(root),
                ));
            }
        }
        Surface::Points => {
            // The lines, cut into the board between neighbouring points.
            commands.spawn((
                Name::new("Lines"),
                Mesh3d(tools.meshes.add(look::world_uvs(
                    slab::grid_lines(
                        &centres,
                        pitch,
                        pitch * LINE_WIDTH,
                        pitch * EDGE_LINE_WIDTH,
                        BOARD_HEIGHT + 0.0001,
                    ),
                    Vec3::ZERO,
                ))),
                MeshMaterial3d(tools.material(&look::groove())),
                ChildOf(root),
            ));
            // Each point is a disc a click lands on, unseen; it glows while a click there
            // would be taken (`highlight.rs`).
            let unseen = tools.materials.add(StandardMaterial {
                base_color: Color::NONE,
                alpha_mode: AlphaMode::Blend,
                unlit: true,
                ..default()
            });
            let disc = tools.meshes.add(
                Circle::new(pitch * 0.42)
                    .mesh()
                    .build()
                    .rotated_by(Quat::from_rotation_x(-FRAC_PI_2)),
            );
            for (id, centre) in &layout.centres {
                commands.spawn((
                    Name::new(format!("Point {id}")),
                    Mesh3d(disc.clone()),
                    MeshMaterial3d(unseen.clone()),
                    Transform::from_translation(*centre + Vec3::Y * (BOARD_HEIGHT + POINT_RAISE)),
                    Cell { id: id.clone() },
                    Outline::point(pitch, 0.0),
                    OnPoint { pitch },
                    Spot(id.clone()),
                    Pickable::default(),
                    ChildOf(root),
                ));
            }
        }
    }

    // Marked positions (a Go board's star points): dots cut as the lines are, or each of a
    // material of its look's, a thin ring round it where the look says.
    let marks = tools
        .look
        .map(|l| l.board.marks(&table.info.id))
        .unwrap_or_default();
    // On a sunk picture, each at the height of its position: in the hollow, or beside it on the
    // board's top.
    let beside: HashSet<&str> = spare.iter().map(|(id, _)| id.as_str()).collect();
    let marks_at = |on_top: bool| {
        mark_groups(marks, |id| {
            (sunk == 0.0 || beside.contains(id) == on_top)
                .then(|| layout.centres.get(id).map(|c| Vec2::new(c.x, c.z)))
                .flatten()
        })
    };
    let mut groups = vec![(surface.height() - sunk, marks_at(false))];
    if sunk > 0.0 {
        groups.push((surface.height(), marks_at(true)));
    }
    // A round spot's corners are 0.3 of its size from its middle.
    let dot = slab::cell_corners(CellShape::Spot, pitch * MARK_SIZE / 0.6);
    let own = tools.look;
    let spec = |name: Option<&String>| {
        own.and_then(|l| l.material(name))
            .cloned()
            .unwrap_or_else(look::groove)
    };
    for (height, (dots, rings)) in groups {
        for (name, at) in dots {
            let ink = tools.material(&spec(name.as_ref()));
            commands.spawn((
                Name::new(match &name {
                    Some(n) => format!("Marks of {n}"),
                    None => "Marks".into(),
                }),
                Mesh3d(tools.meshes.add(look::world_uvs(
                    slab::flat_cells(&at, &dot, height + 0.00015),
                    Vec3::ZERO,
                ))),
                MeshMaterial3d(ink),
                ChildOf(root),
            ));
        }
        if !rings.is_empty() {
            // Thinner than the last move's ring, and unlit: inlaid, half of it under the surface.
            let ring = tools.meshes.add(Torus::new(
                pitch * (MARK_RING - MARK_RING_HALF),
                pitch * (MARK_RING + MARK_RING_HALF),
            ));
            for (name, at) in rings {
                let metal = tools.material(&spec(Some(&name)));
                for c in at {
                    commands.spawn((
                        Name::new(format!("Mark's ring of {name}")),
                        Mesh3d(ring.clone()),
                        MeshMaterial3d(metal.clone()),
                        Transform::from_xyz(c.x, height, c.y).with_scale(Vec3::new(1.0, 0.5, 1.0)),
                        ChildOf(root),
                    ));
                }
            }
        }
    }

    // A goal's cells are shaded towards its edge; a points board has no cells to shade.
    if let Surface::Cells(_) = surface {
        shade_goals(commands, tools, root, table, layout, shape, &strips);
    }

    // The last move's ring, but on a picture's areas: there a ring round where units came from
    // and went to says nothing their places do not.
    if surface != Surface::Areas {
        let mark = tools.materials.add(StandardMaterial {
            base_color: Color::srgb(0.98, 0.84, 0.30),
            emissive: LinearRgba::rgb(0.6, 0.45, 0.1),
            ..default()
        });
        commands.spawn((
            Name::new("Last move"),
            LastMoveMark,
            Mesh3d(tools.meshes.add(Torus::new(pitch * 0.40, pitch * 0.47))),
            MeshMaterial3d(mark),
            Transform::default(),
            Visibility::Hidden,
            ChildOf(root),
        ));
    }

    // Each kind of piece the game's appearance gives a model is drawn as that; any other as the
    // generic stone.
    let stone = tools.piece_kit(None);
    let pieces: HashMap<String, PieceKit> = tools
        .look
        .map(|l| &l.pieces)
        .into_iter()
        .flatten()
        .map(|(id, piece)| (id.clone(), tools.piece_kit(Some(piece))))
        .collect();
    let yours = table.yours();
    let mut ghost = yours
        .map(|s| tools.piece_material(&s.color, s.seat))
        .unwrap_or_else(|| look::piece(seat_paint("", 1)))
        .build(tools.server);
    ghost.base_color = ghost.base_color.with_alpha(0.5);
    ghost.alpha_mode = AlphaMode::Blend;
    let materials = piece_materials(table, tools);
    let ghost = tools.materials.add(ghost);
    // Each color word's see-through material, for what the move being built would put down.
    let ghosts: HashMap<String, Handle<StandardMaterial>> = materials
        .iter()
        .filter_map(|(word, handle)| {
            let mut m = tools.materials.get(handle)?.clone();
            m.base_color = m.base_color.with_alpha(0.5);
            m.alpha_mode = AlphaMode::Blend;
            Some((word.clone(), tools.materials.add(m)))
        })
        .collect();
    let mut dress: HashMap<AssetId<StandardMaterial>, (String, bool)> = HashMap::new();
    dress.insert(
        ghost.id(),
        (yours.map(|s| s.color.clone()).unwrap_or_default(), true),
    );
    for (word, handle) in &materials {
        dress.insert(handle.id(), (word.clone(), false));
    }
    for (word, handle) in &ghosts {
        dress.insert(handle.id(), (word.clone(), true));
    }
    for (word, worn) in pieces.values().flat_map(|kind| &kind.worn) {
        dress.insert(worn.solid.id(), (word.clone(), false));
        dress.insert(worn.ghost.id(), (word.clone(), true));
    }
    let piece_color: HashMap<String, String> = table
        .info
        .pieces
        .iter()
        .filter(|p| !p.color.is_empty())
        .map(|p| (p.id.clone(), p.color.clone()))
        .collect();
    // A bowl of each color's stones beside the board, for a game whose look has them: a click
    // on one takes a stone of the piece in that color.
    let edge: Vec<Vec2> = outline.iter().map(|(point, _)| *point).collect();
    let mut taken: Vec<Rect> = Vec::new();
    let mut bowls_at = HashMap::new();
    if let Some(bowls) = tools.look.and_then(|l| l.bowls.as_ref())
        && let Some(spec) = tools.look.and_then(|l| l.materials.get(&bowls.material))
    {
        let bowl = tools.material(&spec.clone());
        let seats: Vec<Vec<crate::bowls::Filled>> = sat
            .iter()
            .map(|s| {
                let words = if s.colors.is_empty() {
                    std::slice::from_ref(&s.color)
                } else {
                    s.colors.as_slice()
                };
                words
                    .iter()
                    .map(|word| crate::bowls::Filled {
                        color: word.clone(),
                        stones: materials.get(word).cloned().unwrap_or_default(),
                        choice: piece_color.iter().find(|(_, c)| *c == word).map(|(id, _)| {
                            Gesture {
                                kind: "piece".into(),
                                value: id.clone(),
                            }
                        }),
                        yours: table.game.seats.iter().any(|g| g.yours && g.seat == s.seat),
                    })
                    .collect()
            })
            .collect();
        bowls_at = crate::bowls::spawn(commands, root, tools.server, bowls, bowl, seats, &edge);
        let half = Vec2::splat(crate::bowls::BOWL_RADIUS * bowls.size.unwrap_or(1.0));
        taken.extend(
            bowls_at
                .values()
                .map(|at| Rect::from_center_half_size(Vec2::new(at.x, at.z), half)),
        );
    }
    // A tray in front of each seat for a game that counts what each captures, a square for each
    // capture its win wants; or, for a game whose look keeps a score with the seats' own pieces,
    // a dot for each point on the margin at each seat's right hand.
    let score = tools.look.and_then(|l| l.score.as_ref());
    let counter = trays::counter(&table.info).filter(|_| score.is_none());
    let tray_size = match score {
        Some(_) => 1.0,
        None => tools.look.and_then(|l| l.trays.size).unwrap_or(trays::SIZE),
    };
    let mut seat_trays = Vec::new();
    let mut front = 0.0;
    let points = score
        .and_then(|s| table.state.state.view_counter_max(1, &s.counter))
        .filter(|n| (1..=trays::MOST).contains(n));
    if let Some(n) = points {
        let seats = &sat;
        let at = trays::marks(
            seats.len(),
            &playing,
            n as usize,
            pitch * SCORE_OUT,
            pitch * SCORE_STEP,
        );
        let dot = slab::cell_corners(CellShape::Spot, pitch * MARK_SIZE / 0.6);
        let all: Vec<Vec2> = at.iter().flatten().copied().collect();
        let half = Vec2::splat(pitch * MARK_SIZE / 2.0);
        taken.extend(all.iter().map(|d| Rect::from_center_half_size(*d, half)));
        let ink = tools.material(&look::groove());
        commands.spawn((
            Name::new("Score's dots"),
            Mesh3d(tools.meshes.add(look::world_uvs(
                slab::flat_cells(&all, &dot, surface.height() + 0.00015),
                Vec3::ZERO,
            ))),
            MeshMaterial3d(ink),
            ChildOf(root),
        ));
        for (s, dots) in seats.iter().zip(at) {
            seat_trays.push(Tray {
                seat: s.color.clone(),
                number: s.seat,
                colors: if s.colors.is_empty() {
                    vec![s.color.clone()]
                } else {
                    s.colors.clone()
                },
                squares: dots
                    .iter()
                    .map(|d| Vec3::new(d.x, surface.height(), d.y))
                    .collect(),
            });
        }
    }
    if let Some(counter) = counter {
        let spec = tools
            .look
            .and_then(|l| l.materials.get(l.trays.material.as_ref()?))
            .cloned()
            .unwrap_or_else(look::tray);
        let [r, g, b] = spec.tint.unwrap_or([1.0; 3]);
        let lines = MaterialSpec {
            tint: Some([r * 0.42, g * 0.33, b * 0.27]),
            ..spec.clone()
        };
        let wood = (tools.material(&spec), tools.material(&lines));
        let (n, side) = (counter.max as usize, pitch * tray_size);
        let depth = trays::half_size(n, side).y;
        let seats = &sat;
        for (i, place) in trays::places(seats.len(), &edge, depth)
            .into_iter()
            .enumerate()
        {
            if i == 0 {
                front = place.0.y + depth;
            }
            taken.push(turned_box(place.0, trays::half_size(n, side), place.1));
            let s = &seats[i];
            let squares = trays::spawn(
                commands,
                tools.meshes,
                root,
                wood.clone(),
                place,
                (n, side),
                i,
            );
            seat_trays.push(Tray {
                seat: s.color.clone(),
                number: s.seat,
                colors: if s.colors.is_empty() {
                    vec![s.color.clone()]
                } else {
                    s.colors.clone()
                },
                squares,
            });
        }
    }
    // Each seat's supply beside the board, for a game whose seats keep pieces to place.
    let mut supply: HashMap<String, Vec<SupplyPool>> = HashMap::new();
    let mut beside = 0.0f32;
    // How far from the middle away from the player things beside the board reach: a supply on
    // its own seat's side, at a table of more than two seats, and the seats' boards (below).
    let mut far = 0.0f32;
    // How far to the first seat's left the supply reaches (the other seat's line, at its right).
    let mut left = edge.iter().fold(0.0f32, |l, p| l.max(-p.x));
    // The board's own side there, and the stretches of it the supply lies along (z).
    let (board_left, mut along_left) = (left, Vec::new());
    let mut kinds: Vec<(crate::supply::Pool, Option<String>, Gesture)> =
        crate::supply::pools(&table.info)
            .into_iter()
            .map(|k| {
                let take = Gesture::piece(&k.piece);
                (k, None, take)
            })
            .collect();
    // A game whose view counts each seat's pieces left to place, as its look says.
    if kinds.is_empty()
        && let Some((counter, take)) = tools
            .look
            .and_then(|l| l.supply.as_ref())
            .and_then(|s| s.counted())
        && let Some(piece) = table.info.pieces.first()
    {
        // Room for what each seat has left and what it has on the board, the most of any.
        let cells = &table.state.state.cells;
        let start = table
            .info
            .seats
            .iter()
            .map(|s| {
                let left = table.state.state.view_counter(s.seat, counter).unwrap_or(0);
                let on = cells
                    .values()
                    .flatten()
                    .filter(|p| p.color == s.color)
                    .count();
                left + on as u32
            })
            .max()
            .unwrap_or(0);
        if start > 0 {
            kinds.push((
                crate::supply::Pool {
                    id: counter.to_string(),
                    piece: piece.id.clone(),
                    start,
                    piled: false,
                },
                Some(counter.to_string()),
                Gesture {
                    kind: "action".into(),
                    value: take.to_string(),
                },
            ));
        }
    }
    // What each seat has drawn from the game's bag, where its look has one: a pile of each
    // kind it starts with none of.
    let bag_look = tools.look.and_then(|l| l.bag.as_ref());
    if let Some(said) = bag_look {
        kinds.extend(
            crate::supply::drawn(&table.info, said.hold())
                .into_iter()
                .map(|k| {
                    let take = Gesture::piece(&k.piece);
                    (k, None, take)
                }),
        );
    }
    // Nothing, where the game's look keeps the supply off the table: its own choices bring
    // its pieces on.
    if tools
        .look
        .and_then(|l| l.supply.as_ref())
        .is_some_and(|s| s.off_table)
    {
        kinds.clear();
    }
    if !kinds.is_empty() {
        let lie = tools
            .look
            .and_then(|l| l.supply.as_ref())
            .map(|s| s.lie)
            .unwrap_or_default();
        let stances: Vec<(crate::supply::Stance, usize)> = kinds
            .iter()
            .map(|(k, ..)| {
                // The room it takes in the line is its box as drawn, at its size.
                let kit = pieces.get(&k.piece).unwrap_or(&stone);
                let (low, high) = (kit.low, kit.high);
                // A pile lies flat, and takes one place in the line however high it is.
                if k.piled {
                    let lying = appearance::Lie::Flat;
                    (
                        crate::supply::Stance::of(low, high, pitch / PITCH, lying),
                        1,
                    )
                } else {
                    let mut stance = crate::supply::Stance::of(low, high, pitch / PITCH, lie);
                    // One that looks at the seat in front is turned whichever way its seat's
                    // line runs: as much room along the line as across it.
                    if kit.stands == Stands::Front {
                        let room = stance.along.max(stance.out);
                        (stance.along, stance.out) = (room, room);
                    }
                    (stance, k.start as usize)
                }
            })
            .collect();
        let seats = &sat;
        for (i, seat) in seats.iter().enumerate() {
            let places = crate::supply::places(i, seats.len(), &edge, &stances);
            for (((kind, counter, take), mut slots), (stance, _)) in
                kinds.iter().zip(places).zip(&stances)
            {
                // A piece that looks at the seat in front does so in its line too, whoever's
                // line it is.
                if !kind.piled && pieces.get(&kind.piece).unwrap_or(&stone).stands == Stands::Front
                {
                    let key = format!("supply {} {}", seat.color, kind.id);
                    for (index, t) in slots.iter_mut().enumerate() {
                        let turn = self::stance(Stands::Front, &key, index, FRONT).turn;
                        t.rotation = turn * stance.turn;
                    }
                }
                for t in &slots {
                    let half = Vec2::splat(stance.out.max(stance.along) / 2.0);
                    taken.push(Rect::from_center_half_size(t.translation.xz(), half));
                    beside = beside.max(t.translation.x.abs() + stance.out);
                    if seats.len() > 2 {
                        let z = t.translation.z;
                        (front, far) = (front.max(z + half.y), far.max(half.y - z));
                    }
                    if t.translation.x < -board_left {
                        left = left.max(-t.translation.x + stance.out / 2.0);
                        let z = t.translation.z;
                        along_left.push((z - stance.along / 2.0, z + stance.along / 2.0));
                    }
                }
                let slots = match slots.first() {
                    // Each on the last, at the height its look says what is on it rests.
                    Some(foot) if kind.piled => {
                        let rests = pieces.get(&kind.piece).unwrap_or(&stone).rests;
                        let step = (rests * pitch / PITCH).min(stance.height);
                        crate::supply::pile(*foot, step, kind.start as usize)
                    }
                    _ => slots,
                };
                supply
                    .entry(seat.color.clone())
                    .or_default()
                    .push(SupplyPool {
                        id: kind.id.clone(),
                        piece: kind.piece.clone(),
                        slots,
                        height: stance.height,
                        piled: kind.piled,
                        seat: seat.seat,
                        counter: counter.clone(),
                        take: take.clone(),
                    });
            }
        }
    }
    // The bag the pieces are drawn from, just off the board's side to the first seat's left,
    // where the supply there leaves room, or beyond it: the bow of its drawstring towards the
    // first seat. Where the look has a tray for it (`bag_tray.rs`), the tray stands there and
    // the bag in its middle, smaller.
    let mut tray_node = None;
    let bag = bag_look.map(|said| {
        let scale = pitch / PITCH;
        let (low, high) = assets::model_bounds(&said.model).unwrap_or((
            Vec3::new(-0.058, 0.0, -0.058),
            Vec3::new(0.058, 0.099, 0.058),
        ));
        let tray = said.tray.as_ref().map(|t| {
            let bounds = assets::model_bounds(&t.model)
                .unwrap_or((Vec3::new(-0.08, 0.0, -0.08), Vec3::new(0.08, 0.01, 0.08)));
            (t, bounds)
        });
        let (out_low, out_high) = tray.map_or((low, high), |(_, bounds)| bounds);
        let radius = out_low.xz().abs().max(out_high.xz().abs()).max_element() * scale;
        let side = edge
            .iter()
            .fold((f32::INFINITY, f32::NEG_INFINITY), |(lo, hi), p| {
                (lo.min(p.y), hi.max(p.y))
            });
        let at = crate::fences::bowl_place(board_left, side, &along_left, left, radius, BAG_GAP);
        beside = beside.max(at.x.abs() + radius);
        left = left.max(-at.x + radius);
        along_left.push((at.y - radius, at.y + radius));
        taken.push(Rect::from_center_half_size(at, Vec2::splat(radius)));
        let mut part = |model: &str, index: usize, name: &str| {
            let spec = tools
                .look
                .and_then(|l| l.materials.get(name))
                .cloned()
                .unwrap_or_else(look::groove);
            let mesh: Handle<Mesh> = tools.server.load(
                GltfAssetLabel::Primitive {
                    mesh: 0,
                    primitive: index,
                }
                .from_asset(assets::path(model)),
            );
            (Mesh3d(mesh), MeshMaterial3d(tools.material(&spec)))
        };
        // The tray: a node on the table where it stands, its parts the model's, at the board's
        // scale, its foot on the table.
        let (on, size) = match tray {
            Some((t, (tray_low, tray_high))) => {
                let node = commands
                    .spawn((
                        Name::new("Bag's tray"),
                        Transform::from_xyz(at.x, 0.0, at.y),
                        Visibility::default(),
                        ChildOf(root),
                    ))
                    .id();
                for (index, name) in t.parts.iter().enumerate() {
                    commands.spawn((
                        Name::new(format!("Bag's tray: {name}")),
                        part(&t.model, index, name),
                        Transform::from_xyz(0.0, -tray_low.y * scale, 0.0)
                            .with_scale(Vec3::splat(scale)),
                        ChildOf(node),
                    ));
                }
                tray_node = Some((node, t, (tray_high.y - tray_low.y) * scale));
                ((tray_high.y - tray_low.y) * scale, t.bag_size)
            }
            None => (0.0, 1.0),
        };
        let (cloth, cord) = (
            part(&said.model, 0, &said.material),
            part(&said.model, 1, &said.cord),
        );
        let by = scale * size;
        commands.spawn((
            Name::new("Bag"),
            cloth,
            Transform::from_xyz(at.x, on - low.y * by, at.y).with_scale(Vec3::splat(by)),
            ChildOf(root),
            children![cord],
        ));
        Vec3::new(at.x, on + (high.y - low.y) * by, at.y)
    });
    // The bowl of fences both seats take from, at the first seat's left hand, for a game whose
    // look has fences.
    let fences = tools.look.and_then(|l| l.fences.as_ref()).map(|said| {
        let size = said.size.unwrap_or(1.0);
        let load = |file: &str| -> Handle<Mesh> {
            tools.server.load(
                GltfAssetLabel::Primitive {
                    mesh: 0,
                    primitive: 0,
                }
                .from_asset(assets::path(file)),
            )
        };
        let spec = |name: &str| {
            tools
                .look
                .and_then(|l| l.materials.get(name))
                .cloned()
                .unwrap_or_else(look::groove)
        };
        let (wood, bowl_wood) = (spec(&said.material), spec(&said.bowl_material));
        let (fence_material, bowl_material) = (tools.material(&wood), tools.material(&bowl_wood));
        let radius = crate::bowls::BOWL_RADIUS * size;
        // Shared: just off the board's side to the first seat's left, where the supply there
        // leaves room, or beyond it.
        let side = edge
            .iter()
            .fold((f32::INFINITY, f32::NEG_INFINITY), |(lo, hi), p| {
                (lo.min(p.y), hi.max(p.y))
            });
        let at =
            crate::fences::bowl_place(board_left, side, &along_left, left, radius, FENCE_BOWL_GAP);
        beside = beside.max(at.x.abs() + radius);
        let choices: Vec<Gesture> = said
            .sides
            .keys()
            .map(|id| Gesture {
                kind: "action".into(),
                value: id.clone(),
            })
            .collect();
        commands.spawn((
            Name::new("Bowl of fences"),
            Mesh3d(load(&said.bowl)),
            MeshMaterial3d(bowl_material),
            Transform::from_xyz(at.x, 0.0, at.y).with_scale(Vec3::splat(size)),
            Pickable::default(),
            TakeUp(choices.clone()),
            Source,
            ChildOf(root),
            children![(
                Mesh3d(load(&said.heap)),
                MeshMaterial3d(fence_material.clone()),
                Pickable::default(),
            )],
        ));
        let rim = assets::model_span(&said.bowl).map_or(0.04, |(_, high)| high) * size;
        let (low, _) = assets::model_span(&said.model).unwrap_or((-0.003, 0.003));
        let mut ghost = wood.on_board(tools.wood).build(tools.server);
        ghost.base_color = ghost.base_color.with_alpha(0.6);
        ghost.alpha_mode = AlphaMode::Blend;
        commands.spawn((
            Name::new("Fence aimed"),
            FenceGhost,
            Mesh3d(load(&said.model)),
            MeshMaterial3d(tools.materials.add(ghost)),
            Transform::default(),
            Visibility::Hidden,
            ChildOf(root),
        ));
        FenceKit {
            mesh: load(&said.model),
            material: fence_material,
            foot: low,
            over: Vec3::new(at.x, rim, at.y),
            take: choices,
            sides: said
                .sides
                .iter()
                .map(|(id, [x, y])| (id.clone(), Vec2::new(*x, *y)))
                .collect(),
        }
    });
    // How the view's tints are drawn: a piece of the look laid on the position, lit as a cell
    // is while a click there would be taken; or a stamp printed on it.
    let mut tint_kits = HashMap::new();
    for (key, said) in tools.look.map(|l| &l.tints).into_iter().flatten() {
        let kit = match Tinted::of(said) {
            Some(Tinted::Laid(piece)) => {
                // The tile's top, as its model is: the board's cell's shape, as wide across as
                // the model.
                // The tile's top as it is drawn. The outline is in the tile's own space, which
                // is scaled as the tile is (`Kit::drawn`), so it is the model's there.
                let bounds = pieces
                    .get(&piece)
                    .map(|k| (k.low / k.size, k.high / k.size));
                let (across, top) =
                    bounds.map_or((PITCH * CELL_SCALE, 0.0), |(lo, hi)| (hi.x - lo.x, hi.y));
                TintKit::Laid {
                    piece,
                    outline: Outline::space(slab::cell_corners(shape, across), top),
                }
            }
            Some(Tinted::Stamp { material, size }) => {
                let Some(spec) = tools.look.and_then(|l| l.materials.get(&material)).cloned()
                else {
                    continue;
                };
                TintKit::Stamp {
                    mesh: tools.meshes.add(
                        Circle::new(pitch * size / 2.0)
                            .mesh()
                            .resolution(48)
                            .build()
                            .rotated_by(Quat::from_rotation_x(-FRAC_PI_2)),
                    ),
                    material: tools.material(&spec),
                }
            }
            None => continue,
        };
        tint_kits.insert(key.clone(), kit);
    }
    // How each badge of the view's is drawn: as a piece the look has.
    let badges: HashMap<String, BadgeKit> = tools
        .look
        .map(|l| &l.badges)
        .into_iter()
        .flatten()
        .filter(|(_, said)| pieces.contains_key(&said.piece))
        .map(|(key, said)| {
            let carries = said
                .carries
                .as_ref()
                .map(|c| (c.kinds.clone(), c.color.clone()));
            let kit = BadgeKit {
                piece: said.piece.clone(),
                carries,
                sounds: said.sounds.clone(),
                covers: said.covers.clone(),
                labels: said.labels.clone(),
                apart: pictured
                    .map(|areas| {
                        let canvas = Canvas::of(areas);
                        let from = |cell: &str| areas.stand_of(cell).map(Vec2::from_array);
                        said.at
                            .iter()
                            .filter_map(|(cell, at)| {
                                let by = Vec2::from_array(*at) - from(cell)?;
                                Some((cell.clone(), by * canvas.size / canvas.units))
                            })
                            .collect()
                    })
                    .unwrap_or_default(),
            };
            (key.clone(), kit)
        })
        .collect();
    // What both seats have still to place, beside the board to the first seat's left, beyond
    // anything there: room for as many of each kind as the view counts now.
    let stock = tools.look.and_then(|l| l.stock.as_ref()).and_then(|said| {
        let counts = table.state.state.view_counts(&said.counts);
        if counts.is_empty() {
            return None;
        }
        let fence_bowl = fences
            .as_ref()
            .map_or(0.0, |f| -f.over.x + crate::bowls::BOWL_RADIUS);
        let (slots, reach) = tints::stock(&counts, pitch, left.max(fence_bowl));
        beside = beside.max(reach);
        Some(StockKit {
            counts: said.counts.clone(),
            slots,
        })
    });
    let pools: HashMap<String, String> = table
        .info
        .pieces
        .iter()
        .filter(|p| !p.pool.is_empty())
        .map(|p| (p.id.clone(), p.pool.clone()))
        .collect();
    let size = if on_table {
        let (lo, hi) = outline.iter().fold(
            (Vec2::splat(f32::INFINITY), Vec2::splat(f32::NEG_INFINITY)),
            |(lo, hi), (p, _)| (lo.min(*p), hi.max(*p)),
        );
        hi - lo
    } else {
        layout.size
    };
    // The move card at the side, at the right hand of the seat on impulse: either side.
    if tools.look.is_some_and(|l| l.move_tiles.is_some()) {
        let reach = crate::move_tiles::reaches(&edge).1;
        let half = crate::move_tiles::DEPTH / 2.0;
        taken.push(Rect::new(-reach, -half, reach, half));
    }
    // A board of words before each seat, for a game whose look has them (`seat_boards.rs`):
    // beyond the board and whatever lies between it and its seat, and framed with them.
    if let Some(said) = tools.look.and_then(|l| l.seat_boards.as_ref()) {
        let seats = &sat;
        let size = said.size();
        let places = crate::seat_boards::places(seats.len(), &edge, &taken, size);
        let spec = tools
            .look
            .and_then(|l| l.materials.get(said.material.as_ref()?))
            .cloned()
            .unwrap_or_else(look::seat_board);
        let made = crate::seat_boards::Made {
            board: tools.material(&spec),
            ink: tools
                .materials
                .add(crate::coordinates::engraving(tools.server)),
            rule: tools.material(&crate::seat_boards::rule()),
        };
        let bands: HashMap<String, Handle<StandardMaterial>> = seats
            .iter()
            .map(|s| {
                let paint = crate::seat_boards::band_paint(tools.seat_paint(&s.color, s.seat));
                (s.color.clone(), tools.material(&paint))
            })
            .collect();
        crate::seat_boards::spawn(
            commands,
            tools.meshes,
            root,
            &made,
            &bands,
            seats,
            &places,
            (size, &said.lines),
        );
        taken.extend(
            places
                .iter()
                .map(|place| turned_box(place.0, size / 2.0, place.1)),
        );
        let reach = crate::seat_boards::reach(&places, size);
        (front, beside, far) = (front.max(reach.0), beside.max(reach.1), far.max(reach.2));
    }
    // A piece passing between the game's boards goes by portal where its look says, each
    // portal the shape of the position it opens on (a disc on a point).
    let portal = (table.info.board.boards.len() > 1
        && tools
            .look
            .is_some_and(|l| l.board.passage == appearance::Passage::Portal))
    .then(|| match surface {
        Surface::Points => slab::cell_corners(CellShape::Spot, pitch * PORTAL_ON_POINT / 0.3),
        Surface::Cells(shape) | Surface::Table(shape) => {
            slab::cell_corners(shape, pitch * CELL_SCALE)
        }
        Surface::Areas => slab::cell_corners(CellShape::Spot, pitch * CELL_SCALE),
    });
    // Where the pieces at one position stand side by side: the room each has round where
    // they stand. An area's is its look's, or what its outline leaves; any other position's
    // is its cell's, its point's or its round space's.
    let crowd = tools.look.and_then(|l| l.board.crowd()).map(|least| {
        let rooms = pictured
            .map(|areas| {
                let canvas = Canvas::of(areas);
                let metres = (canvas.size / canvas.units).min_element();
                areas
                    .at
                    .iter()
                    .filter(|(id, _)| areas.stand_of(id).is_some())
                    .map(|(id, area)| {
                        let room = area.room.filter(|r| r.is_finite()).unwrap_or_else(|| {
                            let polygons: Vec<Vec<Vec2>> = area
                                .outline
                                .iter()
                                .map(|p| p.iter().map(|c| Vec2::from_array(*c)).collect())
                                .collect();
                            areas::room(&polygons, Vec2::from_array(area.stand))
                        });
                        (id.clone(), room.max(0.0) * metres)
                    })
                    .collect()
            })
            .unwrap_or_default();
        CrowdKit {
            least,
            rooms,
            room: surface.reach(false).min(surface.reach(true)) * pitch,
            colors: table
                .info
                .seats
                .iter()
                .flat_map(|seat| seat.played().map(String::from))
                .collect(),
        }
    });
    let mut kit = Kit {
        layout: layout.clone(),
        crowd,
        portal,
        edge: playing,
        floor: covered(if hollow.is_empty() { &edge } else { &hollow }),
        outline: edge,
        sides: Vec::new(),
        taken,
        size,
        on_table,
        fences,
        bag,
        supply,
        pools,
        beside,
        stone,
        pieces,
        scale: pitch / PITCH,
        materials,
        facing: facings(&table.info, seating),
        ghost,
        woodwork: std::mem::take(&mut tools.woodwork),
        surface: surface.height() - sunk,
        raised: spare
            .iter()
            .filter(|_| sunk > 0.0)
            .map(|(id, _)| ((*id).clone(), sunk * PITCH / pitch))
            .collect(),
        aimed: tools.look.and_then(|l| l.aimed.clone()),
        always_lit: tools.look.map(|l| l.play.lit.clone()).unwrap_or_default(),
        lit_when_asked: tools.look.is_some_and(|l| l.play.asked),
        panel: tools
            .look
            .and_then(|l| l.action_panel.as_ref())
            .map(|p| crate::appearance::ActionPanelLook {
                gives: p.gives.clone(),
                ..default()
            })
            .unwrap_or_default(),
        offer: tools
            .look
            .and_then(|l| l.action_panel.as_ref()?.offer.clone())
            .unwrap_or_default(),
        choice_pieces: tools
            .look
            .and_then(|l| l.action_panel.as_ref())
            .map(|panel| {
                panel
                    .icons
                    .iter()
                    .flat_map(|icon| icon.pieces.clone())
                    .collect()
            })
            .unwrap_or_default(),
        leaves: tools
            .look
            .map(|l| {
                l.pieces
                    .iter()
                    .filter_map(|(id, p)| Some((id.clone(), p.leaves.clone()?)))
                    .collect()
            })
            .unwrap_or_default(),
        bowls: bowls_at,
        piece_color,
        dress,
        ghosts,
        trays: seat_trays,
        counter: counter.map(|c| c.id.clone()).unwrap_or_default(),
        tray_scale: pitch / PITCH * tray_size,
        score: score.map(|s| (s.counter.clone(), s.piece.clone())),
        front,
        far,
        tints: tint_kits,
        tint_glows: tools
            .look
            .map(|l| &l.tints)
            .into_iter()
            .flatten()
            .filter_map(|(key, said)| Some((key.clone(), crate::aura::bright(said.glow?))))
            .collect(),
        badges,
        stock,
    };
    // Where the seats sit, for a board on a pedestal that has no emblems: as if it had.
    if tools.look.is_some_and(|l| l.environment.pedestal) {
        let spot = Rect::from_center_size(Vec2::ZERO, Vec2::splat(pitch * margin / 2.0));
        let places = crate::emblems::places(sat.len(), &kit.edge, pitch * margin, spot);
        kit.sides = kit.sides_of(&places);
    }
    // What lies in the margin round each seat's emblem, from one end to the other along its
    // side: what a track there keeps clear of.
    let mut in_margin: Vec<(Vec2, Vec2)> = Vec::new();
    // A seat's emblem set into the board's margin on its side, for a game whose look has them
    // (`emblems.rs`): on the slab, so nothing beside the board has to keep clear of it.
    if let Some(said) = tools.look.and_then(|l| l.emblems.as_ref())
        && !on_table
    {
        let seats = &sat;
        // What is laid for a seat round its emblem, at full size: every seat's alike, as
        // large as the largest's.
        let group = seats
            .iter()
            .filter_map(|seat| emblem_group(tools.look?, said, &kit, &seat.color, pitch * margin))
            .reduce(|a, b| a.union(b))
            .unwrap_or_default();
        let places = crate::emblems::places(seats.len(), &kit.edge, pitch * margin, group);
        kit.sides = kit.sides_of(&places);
        // The board's own outline: what lies beside an emblem within it lies on the board.
        let slab: Vec<Vec2> = slab::grown(&kit.edge, pitch * margin, 6)
            .into_iter()
            .map(|(point, _)| point)
            .collect();
        // The cut the tallies' numbers are engraved with, made when the first is laid.
        let mut ink: Option<Handle<StandardMaterial>> = None;
        for (seat, place) in seats.iter().zip(places) {
            let (Some(place), Some(emblem)) = (place, said.seats.get(&seat.color)) else {
                continue;
            };
            let crate::emblems::Place { at, turn, scale } = place;
            let Some(base) = kit.pieces.get(&emblem.base) else {
                continue;
            };
            let on_it = emblem
                .piece
                .as_ref()
                .and_then(|id| Some((id, kit.pieces.get(id)?)));
            // How much larger than on the board they are drawn (smaller where the board's sides
            // have too little room); what the look says of the base's model is as much larger
            // as the base is drawn.
            let by = kit.scale * said.scale() * scale;
            let sunk = said.sunk.unwrap_or(0.0) * base.size;
            let (base_at, piece_at) = crate::emblems::stand(
                BOARD_HEIGHT,
                base.foot,
                on_it.map_or(0.0, |(_, piece)| piece.foot),
                base.rests,
                sunk,
                by,
            );
            let radius = said
                .light
                .map_or((base.high.x - base.low.x) / 2.0, |light| light * base.size);
            let node = commands
                .spawn((
                    Name::new(format!("Emblem of seat {}", seat.seat)),
                    crate::emblems::Emblem {
                        seat: seat.seat,
                        paint: tools.seat_paint(&seat.color, seat.seat),
                        radius: radius * by,
                        top: BOARD_HEIGHT,
                    },
                    Transform::from_xyz(at.x, 0.0, at.y).with_rotation(Quat::from_rotation_y(turn)),
                    Visibility::default(),
                    ChildOf(root),
                ))
                .id();
            let parts = [(Some((&emblem.base, base)), base_at), (on_it, piece_at)];
            for (id, kind, y) in parts
                .into_iter()
                .filter_map(|(part, y)| part.map(|(id, kind)| (id, kind, y)))
            {
                // Turned as the emblem is, from its seat's side; or one that looks at the seat
                // in front, at that seat, whoever's emblem it is.
                let own = match kind.stands {
                    Stands::Front => FRONT - turn,
                    _ => 0.0,
                };
                commands.spawn((
                    Name::new(format!("Emblem's {id}")),
                    Mesh3d(kind.mesh.clone()),
                    MeshMaterial3d(kit.wears(kind, &seat.color)),
                    // Each at its own size in the look, as a piece on the board is.
                    Transform::from_xyz(0.0, y, 0.0)
                        .with_rotation(Quat::from_rotation_y(own))
                        .with_scale(Vec3::splat(by * kind.size)),
                    OfKind(id.clone()),
                    ChildOf(node),
                ));
            }
            let beside = Beside {
                emblem: node,
                seat: seat.seat,
                at,
                turn,
                unit: base.size * by,
                by,
                scale,
                paint: tools.seat_paint(&seat.color, seat.seat),
            };
            // From one end of what lies round it to the other, along its side; and as far as
            // the pool it may have, which none of the others' emblems made room for.
            let right_hand = Vec2::new(turn.cos(), -turn.sin());
            let pool = tools
                .look
                .and_then(|l| l.pool.as_ref())
                .filter(|p| p.seats.contains(&seat.color));
            let reach = pool
                .and_then(|p| {
                    let kind = kit.pieces.get(&p.rim)?;
                    let middle = p.at[0] * beside.unit;
                    Some((middle + kind.low.x * by, middle + kind.high.x * by))
                })
                .unwrap_or_default();
            in_margin.push((
                at + right_hand * (group.min.x * scale).min(reach.0),
                at + right_hand * (group.max.x * scale).max(reach.1),
            ));
            if let Some(pool) = pool {
                lay_pool(commands, &kit, pool, &beside, &slab);
            }
            // A slab of places beside it (`slates.rs`).
            if let Some(slates) = tools.look.and_then(|l| l.slates.as_ref()) {
                lay_slate(commands, &kit, slates, &beside, &slab);
            }
            // A pen beside it, where what the seat holds stands (`captives.rs`).
            if let Some(captives) = tools.look.and_then(|l| l.captives.as_ref()) {
                lay_pen(commands, &kit, captives, &beside, &slab);
            }
            // What the seat has, counted beside its emblem (`tallies.rs`).
            if let Some(tallies) = tools.look.and_then(|l| l.tallies.as_ref()) {
                let ink = ink.get_or_insert_with(|| {
                    let mut cut = crate::coordinates::engraving(tools.server);
                    // Drawn after a rim under it, which is as far from the eye.
                    cut.depth_bias = 0.01;
                    if let Some([r, g, b]) = tallies.cut {
                        cut.base_color = Color::srgb(r, g, b);
                    }
                    tools.materials.add(cut)
                });
                lay_tallies(commands, &kit, tallies, &beside, &slab, ink);
            }
        }
    }
    // A piece of each kind lying in its socket on the bag's tray, and how many of it the bag
    // holds engraved beside it (`bag_tray.rs`).
    if let Some((node, said, top)) = tray_node {
        let mut cut = crate::coordinates::engraving(tools.server);
        if let Some([r, g, b]) = said.cut {
            cut.base_color = Color::srgb(r, g, b);
        }
        let ink = tools.materials.add(cut);
        lay_tray(commands, &kit, said, node, top, &ink);
    }
    // The track, where the margin has room for it, and the slab's top cut round its spaces and
    // the picture's hollow.
    if let (Some((said, numbers)), Some(outline)) = (track, slabs.first()) {
        let holes = lay_track(
            commands,
            tools,
            root,
            &kit,
            (said, &numbers),
            pitch * margin,
            &in_margin,
            &wood,
        );
        let mesh = if holes.is_empty() {
            slab::top_around(outline, &rim, &cut)
        } else {
            let mut holes = holes;
            if cut.len() >= 3 {
                holes.push(cut.clone());
            }
            slab::top_with_holes(outline, &rim, &holes)
        };
        commands.spawn((
            Name::new("Board"),
            Mesh3d(tools.meshes.add(look::world_uvs(mesh, Vec3::ZERO))),
            MeshMaterial3d(wood.clone()),
            ChildOf(root),
        ));
    }
    (root, kit)
}

/// How many corners a track's space has round it.
const TRACK_CORNERS: usize = 32;
/// How tall a track's figures are against its space, and how much of a space the piece lying
/// in the last fills across.
const TRACK_FIGURES: f32 = 0.85;
const TRACK_END_FILLS: f32 = 0.78;

/// Lays a track in the board's margin (`track.rs`), `margin` wide round the board, where what
/// lies round the seats' emblems (`taken`) leaves room: under `root`, each space's walls and
/// floor cut into the slab of `wood`, a [`track::Space`] for each under the track's node, which
/// its marker is put on, a number on each floor of `numbers` (in the look's ink, cut as a
/// tally's is, and its rim), and the end piece lying in the last. The holes the spaces make in the slab's
/// top; none where there is no room.
#[allow(clippy::too_many_arguments)]
fn lay_track(
    commands: &mut Commands,
    tools: &mut Tools,
    root: Entity,
    kit: &Kit,
    (said, numbers): (&appearance::TrackLook, &[i64]),
    margin: f32,
    taken: &[(Vec2, Vec2)],
    wood: &Handle<StandardMaterial>,
) -> Vec<Vec<Vec2>> {
    use crate::track::{LIT, Lit, Number, Row, Space, Track};
    let Some(row) = crate::track::row(
        &kit.edge,
        margin,
        taken,
        numbers.len() + 1,
        said.size * kit.scale,
        said.gap * kit.scale,
        said.corner,
    ) else {
        return Vec::new();
    };
    // Each space's lip rounded as the slab's edges are, no more than its size and the stone
    // between two allow.
    let lip = crate::track::lip(&row, tools.look.and_then(|l| l.board.round).unwrap_or(0.0));
    let Row { centres, size } = row;
    let floor = BOARD_HEIGHT - (said.sunk * kit.scale).min(BOARD_HEIGHT * 0.9);
    let srgb = |[r, g, b]: [f32; 3]| Color::srgb(r, g, b);
    let node = commands
        .spawn((
            Name::new("Track"),
            Track {
                view: said.view.clone(),
                at: said.at.clone(),
                marker: srgb(said.marker),
                radius: size / 2.0,
                top: BOARD_HEIGHT,
            },
            Transform::default(),
            Visibility::default(),
            ChildOf(root),
        ))
        .id();
    let mut cut = crate::coordinates::engraving(tools.server);
    if let Some([r, g, b]) = said.ink {
        cut.base_color = Color::srgb(r, g, b);
    }
    let ink = tools.materials.add(cut);
    let end = said
        .end
        .as_ref()
        .and_then(|id| Some((id, kit.pieces.get(id)?)));
    let mut holes = Vec::new();
    for (k, centre) in centres.into_iter().enumerate() {
        let round = slab::circle(centre, size / 2.0, TRACK_CORNERS);
        let (mesh, cut) = if lip > 0.0 {
            slab::rounded_hollow(&round, 0.0, lip, (BOARD_HEIGHT, floor), 3)
        } else {
            (slab::hollow(&round, BOARD_HEIGHT, floor), round)
        };
        commands.spawn((
            Name::new(format!("Track's space {k}")),
            Mesh3d(tools.meshes.add(look::world_uvs(mesh, Vec3::ZERO))),
            MeshMaterial3d(wood.clone()),
            ChildOf(root),
        ));
        holes.push(cut);
        commands.spawn((
            Name::new(format!("Track's marker place {k}")),
            Space(k),
            Transform::from_xyz(centre.x, 0.0, centre.y),
            Visibility::default(),
            ChildOf(node),
        ));
        match numbers.get(k) {
            Some(n) => {
                let (glyphs, _) = crate::coordinates::words(&n.to_string());
                let figures = size * TRACK_FIGURES;
                let mesh = tools.meshes.add(crate::coordinates::lying(&glyphs));
                let number = commands
                    .spawn((
                        Name::new(format!("Track's number {n}")),
                        Number(k),
                        Mesh3d(mesh.clone()),
                        MeshMaterial3d(ink.clone()),
                        Transform::from_xyz(centre.x, floor + NUMBER_OVER, centre.y)
                            .with_scale(Vec3::splat(figures)),
                        ChildOf(node),
                    ))
                    .id();
                // A line round it in the look's paint, between the floor and the cut, as a
                // tally's (`tallies::line` gives it its material), and one in the paint it is
                // lit in, brighter, which `track::mark` shows in its place while the marker
                // stands there.
                let lines = [
                    said.rim.map(|p| (srgb(p), 1.0, false)),
                    said.lit.map(|p| (srgb(p), LIT, true)),
                ];
                for (paint, bright, lit) in lines.into_iter().flatten() {
                    let mut line = commands.spawn((
                        Name::new("Track's rim"),
                        crate::tallies::Rim { paint, bright },
                        Mesh3d(mesh.clone()),
                        Transform::from_xyz(0.0, -NUMBER_OVER / 2.0 / figures, 0.0),
                        if lit {
                            Visibility::Hidden
                        } else {
                            Visibility::Inherited
                        },
                        ChildOf(number),
                    ));
                    if lit {
                        line.insert(Lit);
                    }
                }
            }
            None => {
                // The end: its piece lying on the floor, as large as fits across it.
                let Some((id, kind)) = end else {
                    continue;
                };
                let wide = (kind.high.x - kind.low.x).max(kind.high.z - kind.low.z);
                let by = kit.scale.min(size * TRACK_END_FILLS / wide.max(1e-6));
                commands.spawn((
                    Name::new(format!("Track's {id}")),
                    Mesh3d(kind.mesh.clone()),
                    MeshMaterial3d(kit.wears(kind, "")),
                    Transform::from_xyz(centre.x, floor - kind.foot * by, centre.y)
                        .with_scale(Vec3::splat(by * kind.size)),
                    OfKind(id.clone()),
                    ChildOf(root),
                ));
            }
        }
    }
    holes
}

/// Lays what is on the bag's tray, under its node: a piece of each socket's kind lying on the
/// socket's floor, and where how many of that kind the bag holds is engraved (in `ink`, just
/// over the tray's top at `top`; `bag_tray::count` cuts it). Places are the tray model's own
/// metres, at the board's scale.
fn lay_tray(
    commands: &mut Commands,
    kit: &Kit,
    said: &appearance::BagTrayLook,
    node: Entity,
    top: f32,
    ink: &Handle<StandardMaterial>,
) {
    let scale = kit.scale;
    for socket in &said.sockets {
        let [x, z] = socket.at;
        if let Some(kind) = kit.pieces.get(&socket.piece) {
            commands.spawn((
                Name::new(format!("Tray's {}", socket.piece)),
                Mesh3d(kind.mesh.clone()),
                MeshMaterial3d(kit.wears(kind, "")),
                Transform::from_xyz(x * scale, (said.floor - kind.foot) * scale, z * scale)
                    .with_scale(Vec3::splat(kit.drawn(kind))),
                OfKind(socket.piece.clone()),
                ChildOf(node),
            ));
        }
        let [x, z] = socket.count;
        commands.spawn((
            Name::new(format!("Tray's count of {}", socket.piece)),
            crate::bag_tray::TrayCount {
                piece: socket.piece.clone(),
            },
            MeshMaterial3d(ink.clone()),
            Transform::from_xyz(x * scale, top + NUMBER_OVER, z * scale)
                .with_scale(Vec3::splat(said.figures * scale)),
            Visibility::default(),
            ChildOf(node),
        ));
    }
}

/// A seat's emblem as what lies beside it is laid: its node, whose it is, where it is on the
/// table and how it is turned, how many metres on the table one of the look's is (`unit`: the
/// look says them at the size of the emblem's base's model), how much larger than at the
/// board's full pitch its pieces are drawn (`by`), and how much smaller than the look says
/// all of them are where the board's sides have too little room (`scale`, `emblems::Place`).
struct Beside {
    emblem: Entity,
    seat: u32,
    at: Vec2,
    turn: f32,
    unit: f32,
    by: f32,
    scale: f32,
    /// The seat's paint.
    paint: Color,
}

/// What is laid for the seat of `color` round its emblem in a margin `margin` wide
/// (`emblems::places`' group), for a look with `[emblems]`: a box round the emblem's middle in
/// its own frame at full size, x to the seat's right and y towards the seat, holding its base
/// and the piece on it, as far along its side as the look's `reach` says, and the pieces beside
/// it (a slab of places, a pen, each tally's piece and each pile's first) whose middle is within
/// the margin while the emblem is half way across it: one the look puts further out lies on the
/// table beyond the board's edge, not in the margin. None for a seat the look gives no emblem.
fn emblem_group(
    look: &Appearance,
    said: &appearance::EmblemsLook,
    kit: &Kit,
    color: &str,
    margin: f32,
) -> Option<Rect> {
    let emblem = said.seats.get(color)?;
    let base = kit.pieces.get(&emblem.base)?;
    let by = kit.scale * said.scale();
    let unit = base.size * by;
    // A piece of the kit lying at `at` from the emblem's middle, in the look's metres.
    let piece = |id: &str, at: [f32; 2]| {
        let at = Vec2::from(at) * unit;
        let kind = kit.pieces.get(id).filter(|_| at.y.abs() <= margin / 2.0)?;
        Some(Rect::from_corners(
            at + Vec2::new(kind.low.x, kind.low.z) * by,
            at + Vec2::new(kind.high.x, kind.high.z) * by,
        ))
    };
    let mut group = piece(&emblem.base, [0.0, 0.0])?;
    let reach = said.reach.map(|[left, right]| {
        Rect::from_corners(Vec2::new(left * unit, 0.0), Vec2::new(right * unit, 0.0))
    });
    let beside = [
        emblem.piece.as_ref().and_then(|id| piece(id, [0.0, 0.0])),
        reach,
        look.slates.as_ref().and_then(|s| piece(&s.slate, s.at)),
        look.captives.as_ref().and_then(|c| piece(&c.pen, c.at)),
    ];
    let tallies = look.tallies.iter().flat_map(|t| {
        t.counters
            .iter()
            .map(|c| piece(&c.piece, c.at))
            .chain(t.piles.iter().map(|p| piece(&p.piece, p.at)))
    });
    for other in beside.into_iter().chain(tallies).flatten() {
        group = group.union(other);
    }
    Some(group)
}

impl Beside {
    /// Where something the look puts `at` from the emblem's middle (to the seat's right,
    /// towards the seat) lies in the emblem's own space, on the board's top or, beyond the
    /// board's edge, on the table.
    fn place(&self, at: [f32; 2], slab: &[Vec2]) -> Vec3 {
        let local = Vec2::from(at) * self.unit;
        let (sin, cos) = self.turn.sin_cos();
        let on_table = self.at + Vec2::new(cos, -sin) * local.x + Vec2::new(sin, cos) * local.y;
        let top = if crate::tallies::within(slab, on_table) {
            BOARD_HEIGHT
        } else {
            0.0
        };
        Vec3::new(local.x, top, local.y)
    }
}

/// Lays what a seat has beside its emblem (`tallies.rs`), under the emblem's node so it is
/// turned as the emblem is: each counter's piece and, beside it, where its number is engraved
/// (in `ink`, the cut; `tallies::count` cuts the number), and a place for each pile, whose
/// pieces `show_tallies` keeps as the position has them.
fn lay_tallies(
    commands: &mut Commands,
    kit: &Kit,
    said: &appearance::TalliesLook,
    beside: &Beside,
    slab: &[Vec2],
    ink: &Handle<StandardMaterial>,
) {
    use crate::tallies::{Pile, Tally};
    let figures = said.figures() * beside.unit;
    for tally in &said.counters {
        let Some(kind) = kit.pieces.get(&tally.piece) else {
            continue;
        };
        let at = beside.place(tally.at, slab);
        let mut piece = commands.spawn((
            Name::new(format!("Tally's {}", tally.piece)),
            Mesh3d(kind.mesh.clone()),
            MeshMaterial3d(kit.wears(kind, "")),
            Transform::from_translation(at - Vec3::Y * kind.foot * beside.by)
                .with_scale(Vec3::splat(beside.by * kind.size)),
            OfKind(tally.piece.clone()),
            ChildOf(beside.emblem),
        ));
        // A flame of its burning as strong as the count, where the look says.
        if let Some(full) = tally.burns {
            piece.insert(crate::tallies::Burns {
                seat: beside.seat,
                counter: tally.counter.clone(),
                full,
            });
        }
        // Its number begins where the look says from the piece, or just clear of its right
        // side, its figures level with the piece's middle.
        let from_piece = tally.number.map_or_else(
            || {
                Vec2::new(
                    (kind.high.x - kind.low.x) / 2.0 * beside.by + figures * NUMBER_CLEAR,
                    figures * NUMBER_DOWN,
                )
            },
            |number| Vec2::from(number) * beside.unit,
        );
        let number = commands
            .spawn((
                Name::new(format!("Tally of {}", tally.counter)),
                Tally {
                    seat: beside.seat,
                    counter: tally.counter.clone(),
                },
                // Just over the board, which it darkens and shapes, as its coordinates do.
                MeshMaterial3d(ink.clone()),
                Transform::from_translation(
                    at + Vec3::new(from_piece.x, NUMBER_OVER, from_piece.y),
                )
                .with_scale(Vec3::splat(figures)),
                Visibility::default(),
                ChildOf(beside.emblem),
            ))
            .id();
        // A line round it in the seat's paint, between the board and the cut.
        if said.rim {
            commands.spawn((
                Name::new("Tally's rim"),
                crate::tallies::Rim {
                    paint: beside.paint,
                    bright: 1.0,
                },
                Transform::from_xyz(0.0, -NUMBER_OVER / 2.0 / figures, 0.0),
                Visibility::default(),
                ChildOf(number),
            ));
        }
    }
    for (pile, of) in said.piles.iter().enumerate() {
        // Its pieces are laid at the size the look says (`show_tallies`): as much smaller as
        // what else lies beside the emblem.
        commands.spawn((
            Name::new(format!("Pile of {}", of.counter)),
            Pile {
                seat: beside.seat,
                pile,
            },
            Transform::from_translation(beside.place(of.at, slab))
                .with_scale(Vec3::splat(beside.scale)),
            Visibility::default(),
            ChildOf(beside.emblem),
        ));
    }
}

/// Lays a seat's slab beside its emblem (`slates.rs`), under the emblem's node so it is turned
/// as the emblem is and read from the seat's side: the slab, which a click looks at, and a
/// node for each of its places, whose words and tablet `show_slates` keeps as the view says.
/// The places are in the slab's model's own metres, as the look says them.
fn lay_slate(
    commands: &mut Commands,
    kit: &Kit,
    said: &appearance::SlatesLook,
    beside: &Beside,
    slab: &[Vec2],
) {
    use crate::slates::{Place, Slate};
    let Some(kind) = kit.pieces.get(&said.slate) else {
        return;
    };
    let at = beside.place(said.at, slab);
    let slate = commands
        .spawn((
            Name::new(format!("Slate of seat {}", beside.seat)),
            Slate { seat: beside.seat },
            Mesh3d(kind.mesh.clone()),
            MeshMaterial3d(kit.wears(kind, "")),
            Transform::from_translation(at - Vec3::Y * kind.foot * beside.by)
                .with_scale(Vec3::splat(beside.by * kind.size)),
            OfKind(said.slate.clone()),
            Pickable::default(),
            SimplifiedMesh(kind.hit.clone()),
            ChildOf(beside.emblem),
        ))
        .observe(crate::slates::ask(beside.seat))
        .id();
    let floor = kind.foot / kind.size + said.floor;
    for (index, place) in said.places.iter().enumerate() {
        commands.spawn((
            Name::new(format!("Place {index} of a slate")),
            Place {
                seat: beside.seat,
                index,
            },
            Transform::from_xyz(place[0], floor, place[1]),
            Visibility::default(),
            ChildOf(slate),
        ));
        // Its light and where a click finds it, beside it: what the place holds is laid
        // again as it changes, and its light with it would go.
        commands.spawn((
            Name::new(format!("Light of place {index} of a slate")),
            crate::slates::Lamp {
                seat: beside.seat,
                index,
                looked: false,
            },
            place_outline(kit, said),
            Transform::from_xyz(place[0], floor, place[1]),
            Visibility::default(),
            ChildOf(slate),
        ));
    }
}

/// A place of a slab as its light traces it and a click finds it (`slates::Lamp`), in the slab's
/// model's metres about the place's middle: round the tablet that lies in it, or its words where
/// that is larger, a little clear of them, its light at the tablet's top.
fn place_outline(kit: &Kit, said: &appearance::SlatesLook) -> Outline {
    let tablet = kit.pieces.get(&said.tablet).map(|k| {
        let size = k.size.max(1e-6);
        ((k.high - k.low) / size, k.height / size)
    });
    let (across, top) = tablet.unwrap_or((Vec3::ZERO, said.face));
    let half = Vec2::new(
        across.x.max(said.socket_words[0]),
        across.z.max(said.socket_words[1]),
    ) / 2.0
        * PLACE_CLEAR;
    Outline::space(
        vec![
            Vec2::new(-half.x, -half.y),
            Vec2::new(-half.x, half.y),
            Vec2::new(half.x, half.y),
            Vec2::new(half.x, -half.y),
        ],
        top,
    )
}

/// How much larger than what lies in it a place's light is traced (`place_outline`).
const PLACE_CLEAR: f32 = 1.08;

/// Lays a seat's pen beside its emblem (`captives.rs`), under the emblem's node so it is turned
/// as the emblem is and read from the seat's side: the pen, which a click looks at, and the
/// node on its floor that `show_captives` stands what it holds under, in the pen's model's own
/// metres.
fn lay_pen(
    commands: &mut Commands,
    kit: &Kit,
    said: &appearance::CaptivesLook,
    beside: &Beside,
    slab: &[Vec2],
) {
    use crate::captives::{Floor, Pen};
    let Some(kind) = kit.pieces.get(&said.pen) else {
        return;
    };
    let at = beside.place(said.at, slab);
    let pen = commands
        .spawn((
            Name::new(format!("Pen of seat {}", beside.seat)),
            Pen { seat: beside.seat },
            Mesh3d(kind.mesh.clone()),
            MeshMaterial3d(kit.wears(kind, "")),
            Transform::from_translation(at - Vec3::Y * kind.foot * beside.by)
                .with_scale(Vec3::splat(beside.by * kind.size)),
            OfKind(said.pen.clone()),
            Pickable::default(),
            SimplifiedMesh(kind.hit.clone()),
            ChildOf(beside.emblem),
        ))
        .observe(crate::captives::ask(beside.seat))
        .id();
    commands.spawn((
        Name::new("Pen's floor"),
        Floor {
            seat: beside.seat,
            holds: Vec::new(),
            // A piece that looks at the seat in front does, whoever's pen.
            front: FRONT - beside.turn,
        },
        Transform::from_xyz(0.0, kind.foot / kind.size + said.floor, 0.0),
        Visibility::default(),
        ChildOf(pen),
    ));
}

/// Stands what a pen holds on its floor (`floor`, a node at its height on the pen's model, in
/// the model's metres): each piece a model of its own in its own color, facing the seat, which
/// is towards +z there, or turned `front` there where its look says it looks at the seat in
/// front (`Stands::Front`), placed by `captives::lay` in the look's room, as large as on the
/// board against the pen as it lies by its emblem (drawn `unit` times its model's size there,
/// against the board's pieces) while they fit. On the table (no `layer`) each is picked as the
/// pen is: a click on one bubbles up to it. Spread over the window, each is on the spread's
/// layer at once, and only shows.
fn stand_captives(
    commands: &mut Commands,
    kit: &Kit,
    said: &appearance::CaptivesLook,
    (holds, unit): (&[crate::captives::Held], f32),
    floor: Entity,
    front: f32,
    layer: Option<&RenderLayers>,
) {
    if unit <= 0.0 {
        return;
    }
    let reach = holds
        .iter()
        .map(|h| kit.piece(&h.piece))
        .map(|k| (k.high.x - k.low.x).max(k.high.z - k.low.z))
        .fold(0.0, f32::max)
        / unit;
    let (scale, at) = crate::captives::lay(holds.len(), reach, Vec2::from(said.room));
    for (held, spot) in holds.iter().zip(at) {
        let kind = kit.piece(&held.piece);
        // A piece looks to -z on its own.
        let turn = match kind.stands {
            Stands::Front => front,
            _ => PI,
        };
        let mut made = commands.spawn((
            Name::new(format!("Captive {} {}", held.color, held.piece)),
            Mesh3d(kind.mesh.clone()),
            MeshMaterial3d(kit.wears(kind, &held.color)),
            Transform::from_xyz(spot.x, -kind.foot * scale / unit, spot.y)
                .with_rotation(Quat::from_rotation_y(turn))
                .with_scale(Vec3::splat(kind.size * scale / unit)),
            OfKind(held.piece.clone()),
            ChildOf(floor),
        ));
        match layer {
            Some(layer) => made.insert(layer.clone()),
            None => made.insert(Pickable::default()),
        };
    }
}

/// Lays a seat's pool beside its emblem (`pools.rs`), under the emblem's node so it is turned as
/// the emblem is: a node in metres of the rim's model, out of sight until something stands in it,
/// with the rim on it and the bed that `show_pools` stands what it holds on. `pools.rs` pours
/// the water. A click goes through it.
fn lay_pool(
    commands: &mut Commands,
    kit: &Kit,
    said: &appearance::PoolLook,
    beside: &Beside,
    slab: &[Vec2],
) {
    use crate::pools::{Bed, Filled, Pool};
    let Some(kind) = kit.pieces.get(&said.rim) else {
        return;
    };
    let pool = Pool {
        seat: beside.seat,
        scale: beside.by * kind.size,
        at: beside.place(said.at, slab),
        holds: Vec::new(),
        feet: Vec::new(),
        front: FRONT - beside.turn,
        up: 0.0,
    };
    let node = commands
        .spawn((
            Name::new(format!("Pool of seat {}", beside.seat)),
            pool.stands(),
            pool,
            Filled(said.clone()),
            Visibility::default(),
            ChildOf(beside.emblem),
        ))
        .id();
    commands.spawn((
        Name::new("Pool's rim"),
        Mesh3d(kind.mesh.clone()),
        MeshMaterial3d(kit.wears(kind, "")),
        Transform::from_xyz(0.0, -kind.foot / kind.size, 0.0),
        OfKind(said.rim.clone()),
        Pickable::IGNORE,
        ChildOf(node),
    ));
    commands.spawn((
        Name::new("Pool's bed"),
        Bed { seat: beside.seat },
        Transform::from_xyz(0.0, said.level - said.deep, 0.0),
        Visibility::default(),
        ChildOf(node),
    ));
}

/// Keeps what stands in each seat's pool as the view's detail says (`pools.rs`), or the server's
/// preview's of the move the player is building: one that comes rises out of the water, and those
/// there already move to where they now stand.
#[allow(clippy::type_complexity)]
fn show_pools(
    mut commands: Commands,
    watch: Res<WatchStatus>,
    appearances: Option<Res<Appearances>>,
    kits: KitOf,
    mut pools: Query<(&mut crate::pools::Pool, &Children)>,
    beds: Query<(Entity, Option<&Children>), With<crate::pools::Bed>>,
    mut standing: Query<(&mut crate::pools::Standing, &Transform)>,
) {
    use crate::pools::{self, Standing};
    if pools.is_empty() || !watch.is_changed() {
        return;
    }
    let Some(table) = &watch.table else {
        return;
    };
    let look = appearances
        .as_ref()
        .and_then(|all| all.for_game(&table.info.id));
    let Some((said, emblems)) = look.and_then(|l| Some((l.pool.as_ref()?, l.emblems.as_ref()?)))
    else {
        return;
    };
    let position = watch
        .turn
        .as_ref()
        .filter(|t| t.asked_at == table.state.move_seq)
        .and_then(Turn::preview)
        .unwrap_or(&table.state.state);
    for (mut pool, under) in &mut pools {
        let holds = pools::held(said, position, pool.seat);
        if holds == pool.holds {
            continue;
        }
        let Some((bed, there)) = under.iter().find_map(|e| beds.get(e).ok()) else {
            continue;
        };
        let Some((kit, rim)) = kits
            .of(bed)
            .and_then(|kit| Some((kit, kit.pieces.get(&said.rim)?)))
        else {
            continue;
        };
        let unit = emblems.scale() * rim.size;
        let across = |h: &crate::captives::Held| {
            let kind = kit.piece(&h.piece);
            // Not a wing's or a tail's reach, which may be over another.
            (kind.high.x - kind.low.x).min(kind.high.z - kind.low.z) / unit
        };
        let reach: Vec<f32> = holds.iter().map(across).collect();
        let (scale, at) = pools::gather(&reach, Vec2::from(said.room));
        let mut there: Vec<Entity> = there.into_iter().flatten().copied().collect();
        for (held, spot) in holds.iter().zip(&at) {
            let kind = kit.piece(&held.piece);
            // A piece looks to -z on its own.
            let turn = match kind.stands {
                Stands::Front => pool.front,
                _ => PI,
            };
            let to = Transform::from_xyz(spot.x, -kind.foot * scale / unit, spot.y)
                .with_rotation(Quat::from_rotation_y(turn))
                .with_scale(Vec3::splat(kind.size * scale / unit));
            // One of its kind that stands there already goes to where it is to stand.
            let already = there
                .iter()
                .position(|e| standing.get(*e).is_ok_and(|(s, _)| s.held == *held));
            if let Some(already) = already
                && let Ok((mut s, now)) = standing.get_mut(there.remove(already))
            {
                *s = Standing {
                    held: held.clone(),
                    from: *now,
                    to,
                    since: 0.0,
                };
                continue;
            }
            let coming = Standing::coming(held.clone(), to, said.deep);
            commands.spawn((
                Name::new(format!("In the pool: {} {}", held.color, held.piece)),
                Mesh3d(kind.mesh.clone()),
                MeshMaterial3d(kit.wears(kind, &held.color)),
                coming.from,
                coming,
                OfKind(held.piece.clone()),
                Pickable::IGNORE,
                ChildOf(bed),
            ));
        }
        for gone in there {
            commands.entity(gone).despawn();
        }
        pool.feet = at
            .into_iter()
            .zip(&reach)
            .map(|(p, r)| (p, r * scale * 0.44))
            .collect();
        pool.holds = holds;
    }
}

/// Keeps what stands in each seat's pen as the view's detail says (`captives.rs`). Laid again
/// only where it has changed.
fn show_captives(
    mut commands: Commands,
    watch: Res<WatchStatus>,
    appearances: Option<Res<Appearances>>,
    kits: KitOf,
    floors: Query<(Entity, &crate::captives::Floor, Option<&Children>)>,
    added: Query<(), Added<crate::captives::Floor>>,
) {
    if floors.is_empty() || (!watch.is_changed() && added.is_empty()) {
        return;
    }
    let Some(table) = &watch.table else {
        return;
    };
    let Some(look) = appearances
        .as_ref()
        .and_then(|all| all.for_game(&table.info.id))
    else {
        return;
    };
    let (Some(said), Some(emblems)) = (look.captives.as_ref(), look.emblems.as_ref()) else {
        return;
    };
    let position = &table.state.state;
    for (entity, floor, children) in &floors {
        let wanted = crate::captives::held(said, position, floor.seat);
        if wanted == floor.holds {
            continue;
        }
        for child in children.into_iter().flatten() {
            commands.entity(*child).despawn();
        }
        let Some(kit) = kits.of(entity) else {
            continue;
        };
        let Some(pen) = kit.pieces.get(&said.pen) else {
            continue;
        };
        let unit = emblems.scale() * pen.size;
        stand_captives(
            &mut commands,
            kit,
            said,
            (&wanted, unit),
            entity,
            floor.front,
            None,
        );
        commands.entity(entity).insert(crate::captives::Floor {
            holds: wanted,
            ..floor.clone()
        });
    }
}

/// What words are written with on a slab and its tablets (`inscriptions.rs`).
#[derive(SystemParam)]
struct Writing<'w> {
    inscriptions: ResMut<'w, crate::inscriptions::Inscriptions>,
    images: ResMut<'w, Assets<Image>>,
    materials: ResMut<'w, Assets<crate::inscriptions::WordsMaterial>>,
    meshes: ResMut<'w, Assets<Mesh>>,
}

/// How far over what they are written on a slab's words lie, in metres of its model: clear of
/// it, and too little to see.
const WORDS_LIFT: f32 = 0.0002;

/// How many pixels across the words of a place or a tablet are written in: small on the
/// table, where they are small, and large where they are looked at: a slab spread over a window
/// 2160 pixels tall shows a tablet's face about 500 across, and the words are shown from a
/// picture larger than they are seen (`inscriptions::WordsMaterial`).
const WORDS_ON_TABLE: u32 = 384;
const WORDS_LOOKED_AT: u32 = 1280;

impl Writing<'_> {
    /// Words lying flat on what `parent` is, at height `y` of its model, in the room `room`
    /// (across, top to bottom), read from +z: an inscription's square.
    fn write(
        &mut self,
        commands: &mut Commands,
        (title, words): (&str, &str),
        (room, y): ([f32; 2], f32),
        (ink, across): (Color, u32),
        parent: Entity,
        layer: Option<&RenderLayers>,
    ) {
        if title.is_empty() && words.is_empty() {
            return;
        }
        let said = crate::inscriptions::Inscription::new(title, words, room, across, ink);
        let material = self
            .inscriptions
            .material(&said, &mut self.images, &mut self.materials);
        let mesh = self.meshes.add(crate::slates::words_mesh(Vec2::from(room)));
        let mut words = commands.spawn((
            Name::new("Words"),
            Mesh3d(mesh),
            MeshMaterial3d(material),
            Transform::from_xyz(0.0, y + WORDS_LIFT, 0.0),
            NotShadowCaster,
            ChildOf(parent),
        ));
        if let Some(layer) = layer {
            words.insert(layer.clone());
        }
    }

    /// A tablet standing on `parent`'s origin, its rim in the paint of the color the view
    /// gives it, its title and words on its face; in its model's metres.
    fn tablet(
        &mut self,
        commands: &mut Commands,
        kit: &Kit,
        said: &appearance::SlatesLook,
        tablet: &Tablet,
        parent: Entity,
        (across, layer): (u32, Option<&RenderLayers>),
    ) {
        let Some(kind) = kit.pieces.get(&said.tablet) else {
            return;
        };
        let foot = kind.foot / kind.size;
        let mut made = commands.spawn((
            Name::new(format!("Tablet: {}", tablet.title)),
            Mesh3d(kind.mesh.clone()),
            MeshMaterial3d(kit.wears(kind, &tablet.color)),
            Transform::from_xyz(0.0, -foot, 0.0),
            OfKind(said.tablet.clone()),
            ChildOf(parent),
        ));
        if let Some(layer) = layer {
            made.insert(layer.clone());
        }
        let made = made.id();
        self.write(
            commands,
            (&tablet.title, &tablet.words),
            (said.tablet_words, foot + said.face),
            (said.ink(), across),
            made,
            layer,
        );
    }

    /// What a place of a slab holds: the tablet lying in it, or its own words on its floor.
    fn place(
        &mut self,
        commands: &mut Commands,
        kit: &Kit,
        said: &appearance::SlatesLook,
        holds: &crate::slates::Holds,
        place: Entity,
        drawn: (u32, Option<&RenderLayers>),
    ) {
        match &holds.tablet {
            Some(tablet) => self.tablet(commands, kit, said, tablet, place, drawn),
            None => self.write(
                commands,
                ("", &holds.words),
                (said.socket_words, 0.0),
                (said.ink(), drawn.0),
                place,
                drawn.1,
            ),
        }
    }
}

/// Keeps each place of a seat's slab as the view says (`slates.rs`): the tablet lying in it,
/// or the place's own words. Laid again only where what it holds has changed.
fn show_slates(
    mut commands: Commands,
    watch: Res<WatchStatus>,
    appearances: Option<Res<Appearances>>,
    kits: KitOf,
    places: Query<(
        Entity,
        &crate::slates::Place,
        Option<&crate::slates::Holds>,
        Option<&Children>,
    )>,
    added: Query<(), Added<crate::slates::Place>>,
    mut writing: Writing,
) {
    if places.is_empty() || (!watch.is_changed() && added.is_empty()) {
        return;
    }
    let Some(table) = &watch.table else {
        return;
    };
    let Some(said) = appearances
        .as_ref()
        .and_then(|all| all.for_game(&table.info.id))
        .and_then(|look| look.slates.as_ref())
    else {
        return;
    };
    let position = &table.state.state;
    let mut seats: HashMap<u32, Vec<crate::slates::Holds>> = HashMap::new();
    for (entity, place, held, children) in &places {
        let wanted = seats
            .entry(place.seat)
            .or_insert_with(|| crate::slates::holds(said, position, place.seat))
            .get(place.index)
            .cloned()
            .unwrap_or_default();
        if held == Some(&wanted) {
            continue;
        }
        for child in children.into_iter().flatten() {
            commands.entity(*child).despawn();
        }
        let Some(kit) = kits.of(entity) else {
            continue;
        };
        writing.place(
            &mut commands,
            kit,
            said,
            &wanted,
            entity,
            (WORDS_ON_TABLE, None),
        );
        commands.entity(entity).insert(wanted);
    }
}

/// How far clear of its piece's side a tally's number begins, and how far towards the seat
/// its cells' middle is from the piece's, so that its figures (which stand over the middle of
/// their cells) are level with it: both against a figure's cell.
const NUMBER_CLEAR: f32 = 0.3;
const NUMBER_DOWN: f32 = 0.05;
/// How far over the board a tally's number lies, in metres: its rim half way between.
const NUMBER_OVER: f32 = 0.0002;

/// The most pieces of one pile that are drawn (`show_tallies`): more than any game's seat
/// holds of anything it keeps in stacks.
const PILE_MOST: usize = 36;

/// Keeps each pile beside a seat's emblem as the position drawn has it (`tallies.rs`): that
/// many of its piece, in stacks, those the seat has turned face up first, each as its worth's
/// piece. Where the view says what any is worth (a seat's own, to this client; those face up,
/// to everybody), a click on one looks at the pile.
fn show_tallies(
    mut commands: Commands,
    watch: Res<WatchStatus>,
    appearances: Option<Res<Appearances>>,
    kits: KitOf,
    piles: Query<(Entity, &crate::tallies::Pile, Option<&Children>)>,
    tokens: Query<(&crate::tallies::Token, &OfKind)>,
) {
    use crate::tallies::{self, Token};
    if piles.is_empty() {
        return;
    }
    let Some(table) = &watch.table else {
        return;
    };
    let Some((said, emblems)) = appearances
        .as_ref()
        .and_then(|all| all.for_game(&table.info.id))
        .and_then(|look| Some((look.tallies.as_ref()?, look.emblems.as_ref()?)))
    else {
        return;
    };
    let position = &table.state.state;
    for (entity, pile, children) in &piles {
        let (Some(of), Some(kit)) = (said.piles.get(pile.pile), kits.of(entity)) else {
            continue;
        };
        let Some(kind) = kit.pieces.get(&of.piece) else {
            continue;
        };
        // What lies there: those turned face up as their worths' pieces, then those face
        // down; a click looks at it where this client is told what any of them is worth.
        let heap = tallies::heap(of, position, pile.seat);
        let looks = !heap.seen().is_empty();
        let mut laid = heap.laid(of);
        laid.truncate(PILE_MOST);
        let mut have = vec![false; laid.len()];
        for child in children.into_iter().flatten() {
            let Ok((token, OfKind(id))) = tokens.get(*child) else {
                continue;
            };
            let same = laid
                .iter()
                .position(|(index, piece)| *index == token.index && piece == id);
            match same {
                Some(i) if token.looks == looks => have[i] = true,
                _ => commands.entity(*child).despawn(),
            }
        }
        let by = kit.scale * emblems.scale();
        let width = (kind.high.x - kind.low.x).max(kind.high.z - kind.low.z) * by;
        for (index, id) in laid
            .into_iter()
            .zip(have)
            .filter_map(|(l, has)| (!has).then_some(l))
        {
            let (at, turn) = tallies::lies(index, of.stack(), width, kind.height * by);
            // A piece face up is a model of its own, as large and as thick as the pile's.
            let kind = kit.pieces.get(&id).unwrap_or(kind);
            let mut token = commands.spawn((
                Name::new(format!("{id} of a pile")),
                Token { index, looks },
                Mesh3d(kind.mesh.clone()),
                MeshMaterial3d(kit.wears(kind, "")),
                Transform {
                    translation: at - Vec3::Y * kind.foot * by,
                    rotation: Quat::from_rotation_y(turn),
                    scale: Vec3::splat(by * kind.size),
                },
                OfKind(id),
                ChildOf(entity),
            ));
            if looks {
                token
                    .insert((Pickable::default(), SimplifiedMesh(kind.hit.clone())))
                    .observe(tallies::ask(pile.seat, pile.pile));
            }
        }
    }
}

/// The materials a look makes its board's own meshes of, apart from its pieces and its
/// picture: the slab (`[board] material`), its cells' (`squares`, `regions`), its border, its
/// marks and their rings, and its areas' plates. Each once, in no order that matters.
fn board_materials(look: &Appearance) -> Vec<MaterialSpec> {
    let board = &look.board;
    let names = board
        .material
        .iter()
        .chain(board.squares.iter().flatten())
        .chain(&board.border)
        .chain(board.regions.values())
        .chain(
            board
                .marks
                .values()
                .flatten()
                .flat_map(|m| m.material.iter().chain(&m.ring)),
        )
        .chain(
            board
                .areas()
                .into_iter()
                .flat_map(|a| a.at.values().filter_map(|area| area.plate.as_ref())),
        );
    let mut seen = HashSet::new();
    names
        .filter(|name| seen.insert(name.as_str()))
        .filter_map(|name| look.materials.get(name).cloned())
        .collect()
}

/// What the board itself is made of: the material the game's look gives it (`[board]
/// material`), or the board's wood.
fn slab_material(look: Option<&Appearance>) -> MaterialSpec {
    look.and_then(|l| l.materials.get(l.board.material.as_ref()?))
        .cloned()
        .unwrap_or_else(look::board)
}

/// The box on the table (x, z) that a box of these half sizes covers, its middle at `at`, turned
/// `turn` about the vertical.
fn turned_box(at: Vec2, half: Vec2, turn: f32) -> Rect {
    let (sin, cos) = (turn.sin().abs(), turn.cos().abs());
    Rect::from_center_half_size(
        at,
        Vec2::new(cos * half.x + sin * half.y, sin * half.x + cos * half.y),
    )
}

/// Whose goal the slab's edge `i` runs along: the seat (or `None` for a goal every seat shares)
/// of the goal region facing most nearly the way the edge does, among those with a cell side
/// facing that way, or no one's. A rounded corner between two regions' edges is split where it
/// faces both equally; of two regions facing the same way, the nearer has it.
fn rim_owner(outline: &[(Vec2, Vec2)], i: usize, strips: &[GoalStrip]) -> Option<Option<u32>> {
    let (a, na) = outline[i];
    let (b, nb) = outline[(i + 1) % outline.len()];
    let (middle, facing) = ((a + b) / 2.0, (na + nb).normalize_or_zero());
    let score = |s: &GoalStrip| {
        let aligned = (s.outward.dot(facing) * 1000.0).round();
        let near = Vec2::new(s.centre.x, s.centre.z).distance(middle);
        (aligned, -near)
    };
    strips
        .iter()
        .filter(|s| s.normal.dot(facing) > 0.3)
        .max_by(|x, y| {
            let (sx, sy) = (score(x), score(y));
            sx.0.total_cmp(&sy.0).then(sx.1.total_cmp(&sy.1))
        })
        .map(|s| s.seat)
}

/// What the rim along a seat's goal is made of: the appearance's material, or a stain in the
/// seat's color (a plain dark one for a goal every seat shares).
fn goal_material(tools: &Tools, table: &Table, seat: Option<u32>) -> MaterialSpec {
    let seat = seat.and_then(|s| table.info.seats.iter().find(|d| d.seat == s));
    seat.and_then(|seat| {
        let look = tools.look?;
        look.material(look.seats.get(&seat.color)?.goal.as_ref())
            .cloned()
    })
    .unwrap_or_else(|| look::goal(seat.map(|seat| seat_paint(&seat.color, seat.seat))))
}

/// The outer side of a cell in a region a goal names: where the board shows that goal.
#[derive(Debug, Clone, PartialEq)]
pub struct GoalStrip {
    pub region: String,
    /// The seat whose goal the region is, or `None` when it is more than one seat's.
    pub seat: Option<u32>,
    /// The middle of the strip, on the table plane.
    pub centre: Vec3,
    /// The middle of the cell it is beside.
    pub cell: Vec3,
    /// The way the side faces, out of the board (X and Z).
    pub normal: Vec2,
    /// The way the region faces out of the board: square to the board's edge it lies along.
    pub outward: Vec2,
    pub length: f32,
}

/// How wide a goal strip is, as a share of the pitch.
const STRIP_WIDTH: f32 = 0.16;

/// Where the strips of the game's `connect` goals go. Each region's cells' sides that face off the
/// board are marked; a side of a corner cell that is in two regions (Hex's corners) goes to the
/// region it faces most, so each edge of the board shows one color.
pub fn goal_strips(info: &GameInfo, layout: &Layout, shape: CellShape) -> Vec<GoalStrip> {
    // Which seat each region is the goal of.
    let mut owners: BTreeMap<&str, Option<u32>> = BTreeMap::new();
    for goal in info.goals.iter().filter(|g| g.kind == "connect") {
        for region in goal.named_regions() {
            let owner = owners.entry(region).or_insert(goal.seat);
            if *owner != goal.seat {
                *owner = None;
            }
        }
    }
    let flat = |v: Vec3| Vec2::new(v.x, v.z);
    let cells: Vec<Vec2> = layout.centres.values().map(|c| flat(*c)).collect();
    if cells.is_empty() {
        return Vec::new();
    }
    let middle = cells.iter().sum::<Vec2>() / cells.len() as f32;

    // Each goal region's cells, and the way it faces out of the board.
    struct Region<'a> {
        name: &'a str,
        seat: Option<u32>,
        cells: Vec<Vec2>,
        outward: Vec2,
    }
    // A region every seat shares (both of Tak's pairs of sides) is nobody's to color: shading it
    // would say nothing, so only a seat's own goals are marked.
    let regions: Vec<Region> = owners
        .iter()
        .filter(|(_, seat)| seat.is_some())
        .filter_map(|(name, seat)| {
            let cells: Vec<Vec2> = info
                .board
                .regions
                .get(*name)?
                .iter()
                .filter_map(|id| layout.centres.get(id).map(|c| flat(*c)))
                .collect();
            if cells.is_empty() {
                return None;
            }
            let outward = outward(&cells, middle)?;
            Some(Region {
                name,
                seat: *seat,
                cells,
                outward,
            })
        })
        .collect();

    let pitch = layout.pitch;
    let (sides, apothem, side_length): (Vec<Vec2>, f32, f32) = match shape {
        CellShape::Hexagon => (
            (0..6)
                .map(|i| Vec2::from_angle(i as f32 * TAU / 6.0))
                .collect(),
            pitch / 2.0,
            pitch / 3f32.sqrt(),
        ),
        CellShape::Square => (
            (0..4)
                .map(|i| Vec2::from_angle(i as f32 * TAU / 4.0))
                .collect(),
            pitch / 2.0,
            pitch,
        ),
        // Spots have no sides: one short strip beside each, facing out of the board.
        CellShape::Spot => (Vec::new(), pitch * 0.3, pitch * 0.5),
    };
    let off_board = |cell: Vec2, side: Vec2| {
        let beyond = cell + side * pitch;
        !cells.iter().any(|c| c.distance(beyond) < pitch * 0.25)
    };

    let mut strips = Vec::new();
    let mut taken: Vec<(Vec2, Vec2)> = Vec::new();
    for region in &regions {
        for &cell in &region.cells {
            let facing: Vec<Vec2> = if shape == CellShape::Spot {
                vec![region.outward]
            } else {
                sides
                    .iter()
                    .copied()
                    .filter(|&side| off_board(cell, side))
                    .collect()
            };
            for side in facing {
                // The region of this cell that the side faces most. A side that faces two
                // equally (a hex board's obtuse corners) goes to the first by name, so the
                // same board is always marked the same way.
                let mut best: Option<(&str, f32)> = None;
                for r in regions
                    .iter()
                    .filter(|r| r.cells.iter().any(|c| c.distance(cell) < 1e-5))
                {
                    let dot = side.dot(r.outward);
                    if best.is_none_or(|(_, d)| dot > d + 1e-3) {
                        best = Some((r.name, dot));
                    }
                }
                let best = best.map(|(name, _)| name);
                if best != Some(region.name) || side.dot(region.outward) < 0.3 {
                    continue;
                }
                if taken.contains(&(cell, side)) {
                    continue;
                }
                taken.push((cell, side));
                let at = cell + side * (apothem + pitch * STRIP_WIDTH / 2.0);
                strips.push(GoalStrip {
                    region: region.name.to_string(),
                    seat: region.seat,
                    centre: Vec3::new(at.x, 0.0, at.y),
                    cell: Vec3::new(cell.x, 0.0, cell.y),
                    outward: region.outward,
                    normal: side,
                    length: side_length,
                });
            }
        }
    }
    strips
}

/// The way a region faces out of the board: square to the line its cells lie along (a board's
/// edge), away from the board's middle. A region that is not a line faces the way its middle
/// lies from the board's.
fn outward(cells: &[Vec2], middle: Vec2) -> Option<Vec2> {
    let n = cells.len() as f32;
    let centre = cells.iter().sum::<Vec2>() / n;
    let away = centre - middle;
    // The covariance of the cells' positions: its main axis is the line they lie along.
    let (mut xx, mut xy, mut yy) = (0.0, 0.0, 0.0);
    for c in cells {
        let d = *c - centre;
        xx += d.x * d.x;
        xy += d.x * d.y;
        yy += d.y * d.y;
    }
    let mean = (xx + yy) / 2.0;
    let spread = (((xx - yy) / 2.0).powi(2) + xy * xy).sqrt();
    let (major, minor) = (mean + spread, mean - spread);
    if cells.len() < 2 || minor > major * 0.1 {
        return away.try_normalize();
    }
    let along = Vec2::from_angle(0.5 * f32::atan2(2.0 * xy, xx - yy));
    let out = along.perp();
    Some(if out.dot(away) < 0.0 { -out } else { out })
}

/// Shades each goal's cells towards the board's edge they lie along, in the seat's color: one
/// see-through layer over the cells per seat, so a corner cell on two seats' edges is shaded from
/// both, each from its own side.
fn shade_goals(
    commands: &mut Commands,
    tools: &mut Tools,
    root: Entity,
    table: &Table,
    layout: &Layout,
    shape: CellShape,
    strips: &[GoalStrip],
) {
    let pitch = layout.pitch;
    let corners = slab::cell_corners(shape, pitch * CELL_SCALE);
    let apothem = match shape {
        CellShape::Spot => pitch * 0.3,
        _ => pitch * CELL_SCALE / 2.0,
    };
    let mut by_seat: BTreeMap<Option<u32>, Mesh> = BTreeMap::new();
    for strip in strips {
        let paint = match strip
            .seat
            .and_then(|s| table.info.seats.iter().find(|d| d.seat == s))
        {
            Some(seat) => tools.seat_paint(&seat.color, seat.seat),
            None => Color::srgb(0.25, 0.22, 0.20),
        };
        let shading = slab::shading(
            strip.cell + Vec3::Y * (SURFACE + 0.00015),
            &corners,
            strip.normal,
            apothem,
            pitch * SHADE_FADE,
            paint.to_linear(),
            SHADE_STRENGTH,
        );
        match by_seat.get_mut(&strip.seat) {
            Some(all) => {
                if let Err(e) = all.merge(&shading) {
                    warn!("a goal's shading: {e}");
                }
            }
            None => {
                by_seat.insert(strip.seat, shading);
            }
        }
    }
    for (_, mesh) in by_seat {
        let material = tools.materials.add(StandardMaterial {
            // The color and how much of it are the mesh's own, vertex by vertex.
            base_color: Color::WHITE,
            alpha_mode: AlphaMode::Blend,
            perceptual_roughness: 0.4,
            ..default()
        });
        commands.spawn((
            Name::new("Goal shading"),
            Mesh3d(tools.meshes.add(mesh)),
            MeshMaterial3d(material),
            ChildOf(root),
        ));
    }
}

/// One material per color word: each seat's, each the game's look gives one though no seat
/// plays it (a piece that is nobody's), and each a piece on the board has now. A piece in any
/// other color is drawn in the default material, which none of these is.
fn piece_materials(table: &Table, tools: &mut Tools) -> HashMap<String, Handle<StandardMaterial>> {
    let mut words: Vec<(String, u32)> = table
        .info
        .seats
        .iter()
        .map(|s| (s.color.clone(), s.seat))
        .collect();
    let others = tools
        .look
        .map(|l| l.seats.keys())
        .into_iter()
        .flatten()
        .chain(table.state.state.cells.values().flatten().map(|p| &p.color));
    for word in others {
        if !words.iter().any(|(known, _)| known == word) {
            // Past the seats, so a word that is not a color gets one of its own.
            words.push((word.clone(), words.len() as u32 + 1));
        }
    }
    words
        .into_iter()
        .map(|(word, seat)| {
            let spec = tools.piece_material(&word, seat);
            let material = tools.material(&spec);
            (word, material)
        })
        .collect()
}

/// The way each seat looks across the board, by its color word: the one in front from the
/// player's side to the far side, the others from their places round the table
/// (`seating.rs`).
fn facings(info: &GameInfo, seating: Seating) -> HashMap<String, f32> {
    info.seats
        .iter()
        .enumerate()
        .map(|(i, s)| (s.color.clone(), seating.turn(i)))
        .collect()
}

/// A piece as `show_turn` sees it: where it is, where a click on it is taken, and how the move
/// being built carries it.
type TurnPiece = (
    Entity,
    &'static PieceAt,
    &'static mut Spot,
    Option<&'static Carry>,
    (Has<MovedOn>, Has<SweptOff>),
);

/// A cell as `show_turn` lights it: whether it is lit, whether a tile lies on it, and the tone
/// of its light.
type LitCell = (
    Entity,
    &'static Cell,
    Has<Lit>,
    Has<TintAt>,
    Option<&'static Tone>,
    (Option<&'static OnPoint>, &'static Outline),
);

/// The dots of a board's marks by their material (None for the groove's), and the rings round
/// them by theirs, each where `at` puts its position; a mark of a position the board does not
/// have is left out.
type MarkGroups = (
    BTreeMap<Option<String>, Vec<Vec2>>,
    BTreeMap<String, Vec<Vec2>>,
);

fn mark_groups(marks: &[Mark], at: impl Fn(&str) -> Option<Vec2>) -> MarkGroups {
    let (mut dots, mut rings) = MarkGroups::default();
    for mark in marks {
        let Some(c) = at(&mark.at) else { continue };
        dots.entry(mark.material.clone()).or_default().push(c);
        if let Some(ring) = &mark.ring {
            rings.entry(ring.clone()).or_default().push(c);
        }
    }
    (dots, rings)
}

/// A point of a board played on points, `pitch` apart: lit as a dot while nothing stands on
/// it, and round what stands there, at its top, while something does (`point_outline`).
#[derive(Component, Debug, Clone, Copy)]
struct OnPoint {
    pitch: f32,
}

/// How far out from a point what stands on it is lit, in pitches: just beyond a ring's rim.
const ON_POINT_LIT: f32 = 0.47;

/// A point's outline as it is lit: a dot when nothing stands on it, else round the piece at
/// the top of what stands there (`on`: how high the stack is, in the cell's units, and how
/// large its top piece is drawn against its model, `PieceKit::size`), at its top, so the light
/// is not hidden under it, and as much wider as the piece is larger.
fn point_outline(pitch: f32, on: Option<(f32, f32)>) -> Outline {
    match on {
        None => Outline::point(pitch, 0.0),
        Some((top, size)) => Outline::space(
            (0..24)
                .map(|i| Vec2::from_angle(-(i as f32) * TAU / 24.0) * pitch * ON_POINT_LIT * size)
                .collect(),
            top,
        ),
    }
}

/// Which line a click would choose, where the selections are lines chosen by what they take
/// (`Turn::lines`): of those through the piece under the pointer, the one whose middle is
/// nearest it (`play::nearest_line`).
fn line_aim(
    watch: Res<WatchStatus>,
    hovering: Res<Hovering>,
    pointer: Res<PointerOnBoard>,
    roots: Query<&Kit, With<BoardRoot>>,
    mut aim: ResMut<LineAim>,
) {
    let wanted = (|| {
        watch.table.as_ref()?;
        let lines = watch.turn.as_ref()?.lines();
        let at = hovering.0.as_deref()?;
        let kit = roots.single().ok()?;
        let (hit, eye) = pointer.0?;
        let on = crate::hand::on_surface(hit, eye, kit.surface);
        let layout = &kit.layout;
        let centre = |c: &str| layout.centres.get(c).map(|v| (v.x, v.z));
        crate::play::nearest_line(&lines, at, (on.x, on.z), centre).cloned()
    })();
    if aim.0 != wanted {
        aim.0 = wanted;
    }
}

/// A piece a click on chooses whose pieces a selection is against (`picks.rs`): the gestures the
/// click makes, or none where it is of several selections that want different ones (a click on
/// it is then one on its position).
/// And what it glows in (`picks::Pick::glow`).
#[derive(Component, Debug, Clone, PartialEq, Eq)]
struct Picked(Option<Vec<Gesture>>, Glow);

/// What a click on each piece a click chooses by makes, by its position and its place there
/// (`picks::by_piece`), and what it glows in (`picks::glow_of`): for a piece beside a badge, and
/// for one that stands on it.
type PicksByPiece = [BTreeMap<(String, usize), (Option<Vec<Gesture>>, Glow)>; 2];

/// How far a picked piece's glow stands off it at its furthest, against the widest it reaches
/// from its middle.
const PICK_GLOW: f32 = 0.12;

/// What a piece that may be given up glows in (sRGB): pale gold, which no red paint of a seat's
/// is taken for, since the one given up turns red.
const GIVES_PAINT: [f32; 3] = [1.0, 0.86, 0.5];

/// How far a tint's glow stands off its piece (`glow_tinted`), as `PICK_GLOW`: wider, as it
/// marks the one piece the move goes on with, and may be of the piece's own paint.
const TINT_GLOW: f32 = 0.3;

/// Gives each piece a click on chooses whose pieces the selection being made is against a red
/// glow (`picks.rs`, `aura.rs`), or one the seat moves a glow in its paint, and marks it with
/// what the click makes (`Picked`); takes both off one that no longer is. Every frame, since a
/// piece may be drawn again at any time; what is picked is worked out again only when the turn
/// changes, or the action chosen on the panel (`Turn::prefer`).
#[expect(
    clippy::too_many_arguments,
    clippy::type_complexity,
    reason = "a Bevy system takes what it reads as parameters"
)]
fn show_picks(
    mut commands: Commands,
    watch: Res<WatchStatus>,
    appearances: Res<Appearances>,
    roots: Query<&Kit, With<BoardRoot>>,
    pieces: Query<(
        Entity,
        &PieceAt,
        Option<&Picked>,
        Has<Offering>,
        Has<Given>,
        Option<&crate::aura::Aura>,
    )>,
    mut ungiven: RemovedComponents<Given>,
    mut wanted: Local<PicksByPiece>,
    mut preferred: Local<(Vec<String>, bool)>,
    mut paint: Local<Vec4>,
) {
    let Ok(kit) = roots.single() else {
        return;
    };
    let ungiven: Vec<Entity> = ungiven.read().collect();
    let prefer = watch.turn.as_ref().map(|t| (&t.prefer, t.in_place));
    if watch.is_changed() || appearances.is_changed() || prefer != Some((&preferred.0, preferred.1))
    {
        *preferred = prefer.map(|(p, s)| (p.clone(), s)).unwrap_or_default();
        *wanted = (|| {
            let table = watch.table.as_ref()?;
            let turn = watch.turn.as_ref()?;
            let look = appearances
                .for_game(&table.info.id)?
                .action_panel
                .as_ref()?;
            let seat = table.yours();
            let mover = seat.map_or("", |s| s.color.as_str());
            if let Some(seat) = seat {
                let [r, g, b, _] = appearances
                    .seat_paint(&table.info.id, &seat.color, seat.seat)
                    .to_srgba()
                    .to_f32_array();
                *paint = crate::aura::bright([r, g, b]);
            }
            let picks = crate::picks::picks_on(turn, look, mover, &table.state.state);
            // The pieces as they are drawn, each by its place there (`wanted_pieces`).
            let cells = crowd_cells(table, kit, Some(turn), &[]);
            Some([false, true].map(|on_badge| {
                let picks: Vec<crate::picks::Pick> = picks
                    .iter()
                    .filter(|p| p.post.is(on_badge))
                    .cloned()
                    .collect();
                crate::picks::by_piece(&picks, &cells)
                    .into_iter()
                    .map(|((cell, place), gestures)| {
                        let glow = cells
                            .get(&cell)
                            .and_then(|s| s.get(place))
                            .map_or(Glow::Against, |p| crate::picks::glow_of(&picks, &cell, p));
                        ((cell, place), (gestures.map(<[Gesture]>::to_vec), glow))
                    })
                    .collect()
            }))
        })()
        .unwrap_or_default();
    }
    // In the model's own metres, as large as it is.
    let aura = |at: &PieceAt, color: Vec4| {
        let kind = kit.piece(&at.piece.piece);
        let across = kind.low.xz().abs().max(kind.high.xz().abs()).max_element();
        crate::aura::Aura {
            width: across / kind.size * PICK_GLOW,
            color,
            inlays: true,
        }
    };
    for (entity, at, was, offering, given, lit) in &pieces {
        // One given up glows red whatever else may be chosen.
        if given {
            let red = aura(at, crate::aura::RED);
            if was.is_some() || lit != Some(&red) {
                commands.entity(entity).remove::<Picked>().insert(red);
            }
            continue;
        }
        // A piece offered up already is chosen: another of its kind there is picked instead.
        let now = wanted[usize::from(at.on_badge)]
            .get(&(at.cell.clone(), at.layer))
            .filter(|_| !offering);
        // One that was given up, and is not now, glows red still.
        let stale = ungiven.contains(&entity);
        if !stale && now.map(|(g, m)| (g, *m)) == was.map(|p| (&p.0, p.1)) {
            continue;
        }
        match now {
            Some((gestures, glow)) => {
                let color = match glow {
                    Glow::Against => crate::aura::RED,
                    Glow::Moves => *paint,
                    Glow::Gives => crate::aura::bright(GIVES_PAINT),
                };
                commands
                    .entity(entity)
                    .insert((Picked(gestures.clone(), *glow), aura(at, color)));
            }
            None => {
                commands
                    .entity(entity)
                    .remove::<(Picked, crate::aura::Aura)>();
            }
        }
    }
}

/// A glow a tint gave its position's piece (`glow_tinted`), not a click's (`show_picks`).
#[derive(Component, Debug, Clone, Copy)]
struct TintGlow;

/// Gives the pieces standing on each position the view tints with a key whose look glows
/// (`Kit::tint_glows`: the piece that leads those the move carries along) a glow in that paint,
/// and takes it off a piece that no longer stands on one. While a move is built, by the
/// preview's tints, as stamps are (`show_tints`), and where the move being built shows each
/// piece: carried, moved on by the preview (`Shifted`), or placed from a bowl or a supply. A
/// piece a click picks keeps its own glow (`show_picks`).
#[expect(
    clippy::type_complexity,
    reason = "a Bevy system takes what it reads as parameters"
)]
fn glow_tinted(
    mut commands: Commands,
    watch: Res<WatchStatus>,
    roots: Query<&Kit, With<BoardRoot>>,
    pieces: Query<(
        Entity,
        &PieceAt,
        &Spot,
        Option<&crate::aura::Aura>,
        Has<TintGlow>,
        Has<Picked>,
    )>,
    placed: Query<(
        Entity,
        &FromBowl,
        Option<&ShownOn>,
        Option<&crate::aura::Aura>,
        Has<TintGlow>,
    )>,
) {
    let (Ok(kit), Some(table)) = (roots.single(), &watch.table) else {
        return;
    };
    if kit.tint_glows.is_empty() {
        return;
    }
    let tints = watch
        .turn
        .as_ref()
        .and_then(Turn::preview)
        .map_or_else(|| table.state.state.tints(), Position::tints);
    // In the model's own metres, as large as it is, as a piece a click picks glows.
    let wanted = |cell: Option<&str>, piece: &str| {
        let color = *kit.tint_glows.get(tints.get(cell?)?)?;
        let kind = kit.piece(piece);
        let across = kind.low.xz().abs().max(kind.high.xz().abs()).max_element();
        Some(crate::aura::Aura {
            width: across / kind.size * TINT_GLOW,
            color,
            inlays: false,
        })
    };
    let mut set = |entity: Entity, wanted: Option<crate::aura::Aura>, now, ours: bool| match wanted
    {
        Some(aura) if now != Some(&aura) => {
            commands.entity(entity).insert((aura, TintGlow));
        }
        None if ours => {
            commands
                .entity(entity)
                .remove::<(crate::aura::Aura, TintGlow)>();
        }
        _ => {}
    };
    for (entity, at, spot, now, ours, picked) in &pieces {
        if !picked {
            set(entity, wanted(Some(&spot.0), &at.piece.piece), now, ours);
        }
    }
    // One placed stands where it was put, or where the preview moved it on to; one in hand on
    // none.
    for (entity, from, on, now, ours) in &placed {
        let cell = on.map(|o| o.0.as_str()).or(from.cell.as_deref());
        set(entity, wanted(cell, &from.piece), now, ours);
    }
}

/// The piece under the pointer that a click on chooses by (`Picked`), for `play::click_at`: the
/// nearest thing there, or, where that is a piece no click chooses by (a great one's wing), the
/// nearest behind it that one does.
fn piece_aim(
    under: Res<crate::cursor::Under>,
    rays: Option<Res<bevy::picking::backend::ray::RayMap>>,
    mut ray_cast: MeshRayCast,
    picked: Query<(&Picked, &Spot, Option<&PieceAt>)>,
    (pieces, parents): (Query<(), With<PieceAt>>, Query<&ChildOf>),
    mut aim: ResMut<PieceAim>,
    mut last: ResMut<LastPicked>,
) {
    let chosen_by = |e: Entity| {
        std::iter::once(e)
            .chain(parents.iter_ancestors(e))
            .find_map(|e| picked.get(e).ok())
    };
    let found = under
        .chain
        .iter()
        .find_map(|e| picked.get(*e).ok())
        .or_else(|| {
            if under.ui || !under.chain.iter().any(|e| pieces.contains(*e)) {
                return None;
            }
            let ray = rays
                .as_ref()?
                .iter()
                .find(|(id, _)| id.pointer == PointerId::Mouse)?
                .1;
            let settings = MeshRayCastSettings {
                visibility: RayCastVisibility::VisibleInView,
                filter: &|e| chosen_by(e).is_some(),
                early_exit_test: &|_| true,
            };
            let (e, _) = ray_cast.cast_ray(*ray, &settings).first()?;
            chosen_by(*e)
        });
    if let Some((_, _, Some(at))) = found
        && last.0.as_ref() != Some(at)
    {
        last.0 = Some(at.clone());
    }
    let wanted = found.and_then(|(p, spot, _)| Some((spot.0.clone(), p.0.clone()?)));
    aim.set_if_neq(PieceAim(wanted));
}

/// Says where the pieces are that a click on chooses by (`Picked`): halfway up each, for a
/// controller's pad (`cursor::Locate`).
fn locate_picked(
    picked: Query<(&PieceAt, &GlobalTransform), With<Picked>>,
    kits: Query<&Kit, With<BoardRoot>>,
    mut located: ResMut<crate::cursor::Located>,
) {
    let Ok(kit) = kits.single() else {
        return;
    };
    for (piece, place) in &picked {
        let drawn = kit.piece(&piece.piece.piece);
        let scale = place.scale().y / drawn.size;
        let up = (drawn.foot + drawn.height / 2.0) * scale;
        located.at.push(place.translation() + Vec3::Y * up);
    }
}

/// What `show_turn` lights by, besides the turn: the position under the pointer, the player's
/// setting, the line and the panel's icon pointed at, and the game's look.
type TurnAims<'w> = (
    Res<'w, Hovering>,
    Res<'w, ShowLegalMoves>,
    Res<'w, LineAim>,
    Res<'w, PanelAim>,
    Res<'w, Appearances>,
);

/// Lights the cells a click would be taken on (when the player wants that, always while a piece
/// is in hand, always towards a selection of an action the game's look lights, and those the
/// action panel points at), and shows the move being built: each piece it moves, lifted over where it
/// stands or put down; what the server's preview has moved that no selection moves, put down
/// where the preview has it (`Shifted`); and what it puts down new, see-through. What it aims
/// is shown only see-through where the pointer is, and nothing is held for it.
#[expect(
    clippy::too_many_arguments,
    reason = "a Bevy system takes what it reads as parameters"
)]
fn show_turn(
    mut commands: Commands,
    watch: Res<WatchStatus>,
    (hovering, legal, line, panel, appearances): TurnAims,
    roots: Query<(Entity, &Kit), With<BoardRoot>>,
    cells: Query<LitCell>,
    mut pieces: Query<TurnPiece>,
    (ghosts, in_flight): (Query<Entity, With<Ghost>>, Query<&FromBowl>),
    (mut shifted, mut found): (ResMut<Shifted>, Local<ShiftsFound>),
) {
    for ghost in &ghosts {
        commands.entity(ghost).despawn();
    }
    let (Some(table), Ok((root, kit))) = (&watch.table, roots.single()) else {
        return;
    };
    let turn = watch.turn.as_ref();
    let targets = turn.map(|t| t.targets()).unwrap_or_default();
    // Like pieces of a store standing in for one a click is taken on are lit with it.
    let standing_in = crate::play::standing_in(&watch);
    // And where the game's look says, whenever a click on a position is all the turn can go on
    // by (the Gate a summoned god appears at, once the action is chosen).
    let asked = kit.lit_when_asked && turn.is_some_and(Turn::asks_for_a_position);
    // Where the look says what is lit, the player's setting is not asked.
    let lit = (legal.0 && !kit.lit_when_asked) || asked || turn.is_some_and(Turn::holding);
    // What the look always lights is lit whatever the player's setting, and what stands in for it.
    let mut always = turn
        .map(|t| t.targets_of(&kit.always_lit))
        .unwrap_or_default();
    // What the action panel points at (an icon under the pointer, or the one chosen).
    always.extend(panel.0.iter().cloned());
    // Where every click goes on towards a selection a click on a piece makes, the pieces are
    // lit (`show_picks`), not the position.
    let only_picked = turn
        .zip(
            appearances
                .for_game(&table.info.id)
                .and_then(|l| l.action_panel.as_ref()),
        )
        .map(|(t, look)| crate::picks::only_picked(t, look))
        .unwrap_or_default();
    // Where a tile in hand would go is shown by the tile, see-through (`show_tints`), not lit.
    let previewed = hovering
        .0
        .as_deref()
        .filter(|_| turn.is_some_and(Turn::taken_after_click));
    // A cell a tile lies on is lit on the tile.
    let tiled: Vec<&str> = cells
        .iter()
        .filter(|(_, _, _, on_tile, ..)| *on_tile)
        .map(|(_, c, ..)| c.id.as_str())
        .collect();
    let stacks = &table.state.state.cells;
    let floors = Marks::of(&table.state.state);
    for (entity, cell, was, on_tile, tone, (point, outline)) in &cells {
        let id = cell.id.as_str();
        // A line pointed at is lit alone, whether the legal moves are or not.
        let wanted = match &line.0 {
            Some(aimed) => aimed.captures.contains(&cell.id),
            None => {
                (lit && (targets.contains(&cell.id) || standing_in.contains_key(&cell.id)))
                    || always.contains(&cell.id)
                    || standing_in
                        .get(&cell.id)
                        .is_some_and(|n| always.contains(n))
            }
        } && previewed != Some(id)
            && !only_picked.contains(id)
            && (on_tile || !tiled.contains(&id));
        let toned = if wanted && turn.is_some_and(|t| t.takes_at(id)) {
            Tone::Take
        } else {
            Tone::Plain
        };
        // A point is lit round what stands on it; drawn again when that changes (`light`
        // draws a position again when its tone is set).
        let reshaped = point
            .filter(|_| wanted)
            .map(|p| {
                let on = stacks
                    .get(id)
                    .and_then(|s| Some((s, s.last()?)))
                    .map(|(s, top)| {
                        let high = (kit.floor(&floors, id) + kit.stack_height(s)) * kit.scale;
                        (high - POINT_RAISE, kit.piece(&top.piece).size)
                    });
                point_outline(p.pitch, on)
            })
            .filter(|o| o != outline);
        if let Some(o) = reshaped {
            commands.entity(entity).insert((o, toned, Lit));
        } else if wanted && !was {
            commands.entity(entity).insert((Lit, toned));
        } else if !wanted && was {
            commands.entity(entity).remove::<(Lit, Tone)>();
        } else if wanted && tone != Some(&toned) {
            commands.entity(entity).insert(toned);
        }
    }

    let layout = &kit.layout;
    let cells = &table.state.state.cells;
    let tints = Marks::during(&table.state.state, turn);
    // Where pieces stand as a crowd, what the move being built moves is drawn where it went
    // already (`wanted_pieces`): nothing of the position is carried.
    let crowded = kit.crowd.is_some();
    let carrying = turn.filter(|_| !crowded);
    // The position as the move being built leaves it, so what it puts down stands on what will be
    // there: each piece it moves taken off its space, and on where it is put.
    let mut after = match turn.filter(|t| crowded && t.asked_at == table.state.move_seq) {
        Some(t) => crowd_after(cells, &t.moved(), table.yours().map_or("", |s| &s.color)),
        None => cells.clone(),
    };
    // What it is sure to take is off the board already, so a piece arriving where one is taken
    // stands in its place, not on it (`show_taken`).
    let mut left_off: Vec<(PieceOnBoard, PieceKey)> = Vec::new();
    if let Some(t) = turn {
        let froms: Vec<&str> = t.carried().iter().map(|c| c.from).collect();
        for cell in t.taking() {
            if !froms.contains(&cell) {
                after.remove(cell);
            }
        }
        // And what the whole move takes off otherwise (`Turn::leaves_off`), unless the preview
        // has moved it on (kept aside, for `Shifted`). A crowd is drawn without it already.
        let left = if crowded {
            BTreeMap::new()
        } else {
            t.leaves_off(cells)
        };
        for (cell, stays) in left {
            if let Some(stack) = after.get_mut(&cell) {
                for (k, piece) in stack.drain(stays.min(stack.len())..).enumerate() {
                    left_off.push((piece, (cell.clone(), stays + k)));
                }
            }
        }
    }
    let mut carried: HashMap<(String, usize), (Carry, String)> = HashMap::new();
    // Which piece of the position stands where the move being built has put it (by its place in
    // the position), so one moved again in the same impulse (a unit's second action) is the
    // same piece, carried on.
    let mut origin: HashMap<(String, usize), (String, usize)> = HashMap::new();
    for c in carrying.map(Turn::carried).unwrap_or_default() {
        let Some(piece) = after.get_mut(c.from).and_then(Vec::pop) else {
            continue;
        };
        let layer = after[c.from].len();
        let key = origin
            .remove(&(c.from.to_string(), layer))
            .unwrap_or_else(|| (c.from.to_string(), layer));
        let (carry, at) = match c.to.and_then(|to| Some((to, layout.centres.get(to)?))) {
            Some((to, centre)) => {
                let stack = after.get(to).cloned().unwrap_or_default();
                let put = kit.put_on(
                    &piece.piece,
                    &piece.color,
                    *centre,
                    (to, &stack),
                    (&tints, &after),
                );
                origin.insert((to.to_string(), stack.len()), key.clone());
                after.entry(to.to_string()).or_default().push(piece);
                (Carry::Put(put), to)
            }
            None => {
                after.get_mut(c.from).expect("taken from it").push(piece);
                origin.insert((c.from.to_string(), layer), key.clone());
                let lift = LIFT * kit.scale;
                (
                    Carry::Held {
                        lift,
                        scale: kit.scale,
                    },
                    c.from,
                )
            }
        };
        carried.insert(key, (carry, at.to_string()));
    }
    // A stack moved: as many of its top pieces as are carried, lifted over it; each dropped
    // carried to where it was dropped, bottom first; what is left held over the last of those.
    for m in carrying.map(Turn::stack_moves).unwrap_or_default() {
        let height = after.get(m.from).map_or(0, Vec::len);
        if m.count == 0 || m.count > height {
            continue;
        }
        let taken = after
            .get_mut(m.from)
            .expect("a stack there")
            .split_off(height - m.count);
        let lift = LIFT * kit.scale;
        let mut over: Option<(&str, f32)> = None;
        for (k, piece) in taken.into_iter().enumerate() {
            let layer = height - m.count + k;
            let key = (m.from.to_string(), layer);
            if let Some(&to) = m.drops.get(k)
                && let Some(centre) = layout.centres.get(to)
            {
                let stack = after.get(to).cloned().unwrap_or_default();
                let put = kit.put_on(
                    &piece.piece,
                    &piece.color,
                    *centre,
                    (to, &stack),
                    (&tints, &after),
                );
                after.entry(to.to_string()).or_default().push(piece);
                carried.insert(key, (Carry::Put(put), to.to_string()));
                over = Some((to, 0.0));
                continue;
            }
            match over {
                // Nothing dropped yet: lifted where it stands.
                None => {
                    carried.insert(
                        key,
                        (
                            Carry::Held {
                                lift,
                                scale: kit.scale,
                            },
                            m.from.to_string(),
                        ),
                    );
                }
                // Held over the last space dropped on, on what will be there.
                Some((cell, ref mut above)) => {
                    let Some(centre) = layout.centres.get(cell) else {
                        continue;
                    };
                    let stack = after.get(cell).map_or(&[][..], Vec::as_slice);
                    let mut at = kit.set_down(
                        &piece.piece,
                        &piece.color,
                        *centre,
                        (cell, stack.len() + k),
                        kit.floor(&tints, cell) + kit.stack_height(stack) + *above,
                    );
                    at.translation.y += lift;
                    *above += kit.piece(&piece.piece).rests;
                    carried.insert(
                        key,
                        (
                            Carry::Over {
                                at,
                                scale: kit.scale,
                            },
                            cell.to_string(),
                        ),
                    );
                }
            }
        }
    }
    // What the server's preview has moved that no selection moves (a line of stones following its
    // head): put down where the preview has it, as a piece moved is, and solid there
    // (`MovedOn`), unless a selection moved it too; or hidden, where it is taken off there
    // (`SweptOff`).
    let mut keyed: BTreeMap<String, Vec<(PieceOnBoard, PieceKey)>> = after
        .iter()
        .map(|(cell, stack)| {
            let keyed = stack.iter().enumerate().map(|(layer, p)| {
                let at = (cell.clone(), layer);
                (p.clone(), origin.get(&at).cloned().unwrap_or(at))
            });
            (cell.clone(), keyed.collect())
        })
        .collect();
    let mut shown: BTreeMap<String, Vec<shifts::Shown>> = keyed
        .iter()
        .map(|(cell, stack)| {
            let stack = stack
                .iter()
                .map(|(p, key)| shifts::Shown::standing(key.clone(), p));
            (cell.clone(), stack.collect())
        })
        .collect();
    for (piece, key) in &left_off {
        shown
            .entry(key.0.clone())
            .or_default()
            .push(shifts::Shown::standing(key.clone(), piece));
    }
    if let Some(t) = carrying {
        for (s, nth) in nth_placed(t) {
            if let (Some(cell), Some(piece)) = (s.to.as_deref(), s.piece.as_deref()) {
                shown
                    .entry(cell.to_string())
                    .or_default()
                    .push(shifts::Shown::placed(cell, nth, piece));
            }
        }
    }
    if let Some(moves) = found.find(carrying, table, layout, &shown) {
        shifted.set_if_neq(Shifted { moves });
    }
    let (mut moved_on, mut swept): (HashSet<PieceKey>, HashSet<PieceKey>) = Default::default();
    let mut landing: Vec<(PieceOnBoard, (String, usize), &str)> = Vec::new();
    for m in &shifted.moves {
        let shifts::Id::Standing(cell, layer) = &m.id else {
            continue;
        };
        let key = (cell.clone(), *layer);
        let Some(piece) = keyed
            .values_mut()
            .chain(std::iter::once(&mut left_off))
            .find_map(|stack| {
                let i = stack.iter().position(|(_, k)| *k == key)?;
                Some(stack.remove(i).0)
            })
        else {
            continue;
        };
        match &m.to {
            Some((to, _)) => landing.push((piece, key, to)),
            None => {
                carried.remove(&key);
                swept.insert(key);
            }
        }
    }
    // Bottom first, as `shifts::moved` orders them.
    for (piece, key, to) in landing {
        let Some(centre) = layout.centres.get(to) else {
            continue;
        };
        let below: Vec<PieceOnBoard> = keyed
            .get(to)
            .map(|st| st.iter().map(|(p, _)| p.clone()).collect())
            .unwrap_or_default();
        let put = kit.put_on(
            &piece.piece,
            &piece.color,
            *centre,
            (to, &below),
            (&tints, &after),
        );
        if !carried.contains_key(&key) {
            moved_on.insert(key.clone());
        }
        carried.insert(key.clone(), (Carry::Put(put), to.to_string()));
        keyed.entry(to.to_string()).or_default().push((piece, key));
    }
    if !shifted.moves.is_empty() {
        after.clear();
        origin.clear();
        for (cell, stack) in keyed {
            for (layer, (piece, key)) in stack.into_iter().enumerate() {
                if key != (cell.clone(), layer) {
                    origin.insert((cell.clone(), layer), key);
                }
                after.entry(cell.clone()).or_default().push(piece);
            }
        }
    }
    // The piece in hand (`Turn::held_at`): one picked up to be moved where its selections do
    // not have it clicked (Courtfall's unit, once activated), lifted over where it stands as a
    // piece clicked is, a click on it a click on its space; or one part-way through a chain,
    // over where it stands, while it may jump on. Over where the move being built has put it,
    // if it has moved it already.
    let lifted = carrying.and_then(Turn::held_at).and_then(|from| {
        let top = (from.to_string(), after.get(from)?.len().checked_sub(1)?);
        Some(origin.get(&top).cloned().unwrap_or(top))
    });
    if let Some(key) = lifted {
        let lift = LIFT * kit.scale;
        let up = match carried.remove(&key) {
            Some((Carry::Put(mut put), cell)) => {
                put.translation.y += lift;
                (
                    Carry::Over {
                        at: put,
                        scale: kit.scale,
                    },
                    cell,
                )
            }
            Some(other) => other,
            None => (
                Carry::Held {
                    lift,
                    scale: kit.scale,
                },
                key.0.clone(),
            ),
        };
        carried.insert(key, up);
    }
    // A like piece taken in place of the one the gestures name (`Turn::stand_in`) is drawn as
    // that one, and that one as it: the piece the player took is the one that moves.
    let stand_in = turn.and_then(Turn::stand_in);
    let drawn_as = |cell: &str| match stand_in {
        Some((named, taken)) if cell == taken => named.to_string(),
        Some((named, taken)) if cell == named => taken.to_string(),
        _ => cell.to_string(),
    };
    for (entity, at, mut spot, now, (was_moved_on, was_swept)) in &mut pieces {
        let key = (drawn_as(&at.cell), at.layer);
        match (moved_on.contains(&key), was_moved_on) {
            (true, false) => {
                commands.entity(entity).insert(MovedOn);
            }
            (false, true) => {
                commands.entity(entity).remove::<MovedOn>();
            }
            _ => {}
        }
        match (swept.contains(&key), was_swept) {
            (true, false) => {
                commands.entity(entity).insert(SweptOff);
            }
            (false, true) => {
                commands.entity(entity).remove::<SweptOff>();
            }
            _ => {}
        }
        match carried.get(&key) {
            Some((carry, cell)) => {
                // Only when it changes: a piece put down is carried there once.
                if now != Some(carry) {
                    commands.entity(entity).insert(*carry);
                }
                // A click on a piece put down is a click on where it is now.
                if spot.0 != *cell {
                    spot.0 = cell.clone();
                }
            }
            None => {
                if now.is_some() {
                    commands.entity(entity).remove::<Carry>();
                }
                if spot.0 != at.cell {
                    spot.0 = at.cell.clone();
                }
            }
        }
    }

    let color = table.yours().map_or("", |s| s.color.as_str());
    let Some(turn) = turn else { return };
    // Over a piece a move may start with that leaves another where it stood (a ring, which
    // leaves a disc), what it would leave, see-through in its place.
    if let Some(cell) = hovering.0.as_deref()
        && turn.moves_only().contains(&cell)
        && let Some(stack) = cells.get(cell).filter(|s| !s.is_empty())
        && let Some(centre) = layout.centres.get(cell)
    {
        let (moved, under) = stack.split_last().expect("not empty");
        if let Some(left) = kit.leaves.get(&moved.piece) {
            let kind = kit.piece(left);
            commands.spawn((
                Name::new(format!("{left} to leave on {cell}")),
                Ghost,
                Mesh3d(kind.mesh.clone()),
                MeshMaterial3d(kit.wears_see_through(kind, &moved.color)),
                kit.put_on(left, &moved.color, *centre, (cell, under), (&tints, cells)),
                ChildOf(root),
            ));
        }
    }
    // What the move being built puts down, see-through: where a crowd stands, among the others
    // where it will stand once it is there (`crowd_coming`), as large as it will then be.
    let in_flight: Vec<&str> = in_flight.iter().filter_map(|f| f.cell.as_deref()).collect();
    let coming = coming(kit, table, turn, hovering.0.as_deref(), &in_flight);
    let crowd_cells = kit
        .crowd
        .is_some()
        .then(|| crowd_cells(table, kit, Some(turn), &coming));
    // Which of those it puts down at each position each is: they are the last there, in order.
    let mut put_at: HashMap<&str, usize> = HashMap::new();
    let mut placed_at: HashMap<&str, usize> = HashMap::new();
    for (cell, id) in &coming {
        let id = id.as_str();
        // Where the preview has moved what a selection placed (`Shifted`), unless it took it off.
        let n = placed_at.entry(cell).or_default();
        *n += 1;
        let cell = match shifts::placed_to(&shifted.moves, cell, *n - 1) {
            Some(Some(to)) => to,
            Some(None) => continue,
            None => *cell,
        };
        let k = put_at.entry(cell).or_default();
        let nth = *k;
        *k += 1;
        let Some(centre) = layout.centres.get(cell) else {
            continue;
        };
        let at = match &crowd_cells {
            Some(with) => {
                let all = with.get(cell).map_or(0, Vec::len);
                let new = coming.iter().filter(|(c, _)| *c == cell).count();
                match kit.crowd_coming(&tints, with, (cell, all - new + nth), *centre) {
                    Some(at) => at,
                    None => continue,
                }
            }
            None => {
                let stack = after.get(cell).map_or(&[][..], Vec::as_slice);
                kit.put_on(id, color, *centre, (cell, stack), (&tints, &after))
            }
        };
        let kind = kit.piece(id);
        let word = kit.color_of(id, placing_color(table));
        // Once the move is sent it is shown as played, solid, without waiting for the server.
        let sent = turn.stage == Stage::Sending;
        let material = if sent {
            kit.wears(kind, word)
        } else {
            kit.wears_see_through(kind, word)
        };
        let mut ghost = commands.spawn((
            Name::new(format!("Ghost at {cell}")),
            Ghost,
            Mesh3d(kind.mesh.clone()),
            MeshMaterial3d(material),
            at,
            ChildOf(root),
        ));
        if sent {
            ghost.insert(Sent(cell.to_string()));
        }
    }
}

/// What the move being built puts down, shown see-through (`show_turn`): each position and the
/// kind of piece that would stand there. What the selections made put down, at every stage of
/// the move being built (while the next selection of the same impulse is chosen too, the second
/// of an opening's two placements, and while the server cannot be asked what follows, until
/// the move is sent or taken back); and under the pointer, `hovered`, where a click would put
/// something. Not what is carried there from a bowl or the stock beside the board (nor what is
/// on its way from a bowl: `in_flight`), which is shown solid.
fn coming<'a>(
    kit: &Kit,
    table: &Table,
    turn: &'a Turn,
    hovered: Option<&'a str>,
    in_flight: &[&str],
) -> Vec<(&'a str, String)> {
    let cells = &table.state.state.cells;
    let color = table.yours().map_or("", |s| s.color.as_str());
    let targets = turn.targets();
    // What the move aims is what the game's look says it puts down, never held. The server says
    // only where it aims; without the look, nothing is put there (Fist's pin captures the piece
    // aimed at where it stands).
    let aimed = kit.aimed.as_deref();
    let mut shown: Vec<(&str, crate::play::Arriving, Vec<&LegalSelection>)> = turn
        .shown_placed()
        .map(|cell| {
            let by = turn.landing_at(cell).collect();
            (cell, turn.arriving(cell).unwrap_or_default(), by)
        })
        .collect();
    // Under the pointer too, where a click would put something (not where it would pick one up).
    // Not before anything is in hand, where what would go there comes from a bowl or the
    // supply: it is shown once it is taken.
    let in_hand = turn
        .in_hand_choice()
        .and_then(|g| kit.source_for(g, color))
        .map(|(_, piece)| piece)
        .or_else(|| turn.auto_hand().map(String::from));
    // Nor where a click could place one of several kinds (Courtfall's tiles, chosen on the panel
    // once the hex is clicked): which is not known yet.
    let one_kind = |cell: &str| {
        let mut kinds = turn.could_place(cell).filter_map(|s| s.piece.as_deref());
        kinds.next().is_none_or(|first| kinds.all(|k| k == first))
    };
    // Where the piece every click moves would go, but not where a click acts on another piece
    // (Courtfall's strike, shove or shot at a unit): it does not go there.
    let acts_on = |cell: &str| {
        turn.unclicked_from().is_some() && cells.get(cell).is_some_and(|s| !s.is_empty())
    };
    // Only what that click goes on to: not a piece elsewhere that could move there, nor what an
    // action not chosen yet would bring.
    if let Some(cell) = hovered.filter(|c| targets.contains(*c))
        && !acts_on(cell)
        && let Some(arriving) = turn.arriving_by_click(cell)
        && (in_hand.is_some()
            || (one_kind(cell)
                && !turn
                    .could_place(cell)
                    .any(|s| kit.source_of_placing(s, color).is_some())))
    {
        let mut by = turn.begun_by_click(cell);
        by.retain(|s| s.to.as_deref() == Some(cell));
        shown.push((cell, arriving, by));
    }
    // What is placed from a bowl is carried there solid (`bowl_stones`), not shown see-through.
    let from_bowls: Vec<&str> = turn
        .placings()
        .filter(|s| kit.source_of_placing(s, color).is_some())
        .filter_map(|s| s.to.as_deref())
        .collect();
    // Nor what is placed from the stock beside the board: it is carried there (`show_tints`).
    let from_stock: Vec<&str> = kit
        .stock
        .as_ref()
        .map(|stock| {
            turn.placings()
                .filter(|s| {
                    s.piece
                        .as_ref()
                        .is_some_and(|p| stock.slots.iter().any(|(k, _)| k == p))
                })
                .filter_map(|s| s.to.as_deref())
                .collect()
        })
        .unwrap_or_default();
    shown.retain(|(cell, ..)| {
        !from_stock.contains(cell) && !from_bowls.contains(cell) && !in_flight.contains(cell)
    });
    let mut out = Vec::new();
    // The kind of piece that would stand there: the one the selections name, the one that would
    // come from where they say, or what the move aims.
    for (cell, coming, by) in shown {
        // Where the move aims, what the look says it puts there, or nothing.
        if coming.aimed && aimed.is_none() {
            continue;
        }
        // A selection's piece is what arrives only when it is a kind of piece: a move made by
        // a card names the card there, and what arrives is the piece standing where it starts.
        let a_piece = |id: &&str| {
            kit.pieces.contains_key(*id) || table.info.pieces.iter().any(|p| p.id == *id)
        };
        // A choice of the action panel the selections there are made by, where the look names
        // the piece it stands for (a worker hired, whose selection names none).
        let named = || {
            by.iter()
                .flat_map(|s| &s.gestures)
                .filter(|g| g.kind == "action")
                .find_map(|g| kit.choice_pieces.get(&g.value))
                .map(String::as_str)
        };
        let id = if coming.aimed {
            aimed
        } else {
            coming
                .piece
                .filter(a_piece)
                .or_else(|| Some(cells.get(coming.from?)?.last()?.piece.as_str()))
                // What is in hand, when the selections do not say (Fendo's pawn, added).
                .or(in_hand.as_deref())
                .or_else(named)
        }
        .unwrap_or_default();
        // Never the client's own stone for a piece nothing names, where the game's look gives
        // its pieces models of their own: it would stand for none of them.
        if id.is_empty() && !kit.pieces.is_empty() {
            continue;
        }
        out.push((cell, id.to_string()));
    }
    out
}

/// A piece on the board as a drag holds it: where it is, how the move being built carries it,
/// whether it is held under the pointer, and its parts, picked as it is.
type DraggedPiece = (
    Entity,
    &'static PieceAt,
    &'static Spot,
    Option<&'static Carry>,
    Option<&'static Held>,
    Option<&'static Children>,
    Option<&'static Rest>,
);

/// How high a piece in hand stands, to hold a stack in hand under the pointer as it stands:
/// over where it rests, or where it is held over.
fn in_hand_height(carry: Option<&Carry>, rest: Option<&Rest>) -> f32 {
    match carry {
        Some(Carry::Over { at, .. }) => at.translation.y,
        _ => rest.map_or(0.0, |r| r.0.translation.y),
    }
}

/// While a drag carries the piece in hand (`Drag::carried`), it is held under the pointer in
/// place of the pointer's hand (`hand::Held`), out of picking's way with its parts, so the space
/// under it is what the pointer is over; a stack in hand is held whole, each piece as high over
/// the lowest as it stands. Let go, it goes where the turn now has it: carried from under the
/// pointer to where it was put (`hand::Carry::Put`), or back over its space.
fn hold_dragged(
    mut commands: Commands,
    drag: Res<Drag>,
    kits: Query<&Kit, With<BoardRoot>>,
    pieces: Query<DraggedPiece>,
    parts: Query<(), With<Pickable>>,
) {
    let Ok(kit) = kits.single() else {
        return;
    };
    let carried = drag.carried();
    let wanted = |spot: &Spot, carry: Option<&Carry>| {
        matches!(carry, Some(Carry::Held { .. } | Carry::Over { .. }))
            && carried == Some(spot.0.as_str())
    };
    let lowest = pieces
        .iter()
        .filter(|(_, _, spot, carry, ..)| wanted(spot, *carry))
        .map(|(.., carry, _, _, rest)| in_hand_height(carry, rest))
        .reduce(f32::min)
        .unwrap_or(0.0);
    for (entity, at, spot, carry, held, children, rest) in &pieces {
        let pick = if wanted(spot, carry) {
            let kind = kit.piece(&at.piece.piece);
            let hold = Held {
                board: kit.surface,
                lift: (LIFT - kind.foot) * kit.scale + in_hand_height(carry, rest) - lowest,
                scale: kit.scale,
            };
            if held == Some(&hold) {
                continue;
            }
            commands.entity(entity).insert(hold);
            Pickable::IGNORE
        } else if held.is_none() {
            continue;
        } else {
            commands.entity(entity).remove::<Held>();
            Pickable::default()
        };
        commands.entity(entity).insert(pick);
        for part in children.into_iter().flatten() {
            if parts.contains(*part) {
                commands.entity(*part).try_insert(pick);
            }
        }
    }
}

/// What waits in hand beside the board, as a drag from there holds it: a stone or a supply's
/// piece over where it was taken from, a piece of the stock, a fence over its bowl.
type BesidePiece = (
    Entity,
    Option<&'static FromBowl>,
    Option<&'static FromStock>,
    Option<&'static HeldFence>,
    Option<&'static Carry>,
    Has<Held>,
);

/// What may wait in hand beside the board.
type InHandBeside = Or<(With<FromBowl>, With<FromStock>, With<HeldFence>)>;

/// While a drag from beside the board carries what waits in hand there
/// (`Drag::carried_beside`), it is held under the pointer, out of picking's way, as a piece
/// dragged on the board is (`hold_dragged`). Let go, it is carried from there to where the
/// click put it, or back over where it came from. After what makes it (`bowl_stones`,
/// `show_tints`, `show_fences`), so one taken up as the drag began is held at once.
fn hold_beside(
    mut commands: Commands,
    drag: Res<Drag>,
    kits: Query<&Kit, With<BoardRoot>>,
    pieces: Query<BesidePiece, InHandBeside>,
) {
    let Ok(kit) = kits.single() else {
        return;
    };
    let carried = drag.carried_beside();
    for (entity, bowl, stock, fence, carry, held) in &pieces {
        // In hand, not yet put anywhere, and how far its foot is below its middle.
        let foot = match (bowl, stock, fence) {
            (Some(b), ..) if b.cell.is_none() => Some(kit.piece(&b.piece).foot),
            (_, Some(s), _) if s.cell.is_none() => Some(kit.piece(&s.kind).foot),
            (.., Some(HeldFence(None))) => kit.fences.as_ref().map(|f| f.foot),
            _ => None,
        };
        let in_hand = foot.is_some() && matches!(carry, Some(Carry::Held { .. }));
        let wanted = carried && in_hand;
        if wanted == held {
            continue;
        }
        let mut e = commands.entity(entity);
        if wanted {
            e.insert((
                Held {
                    board: kit.surface,
                    lift: (LIFT - foot.unwrap_or(0.0)) * kit.scale,
                    scale: kit.scale,
                },
                Pickable::IGNORE,
            ));
        } else {
            e.remove::<Held>();
            if in_hand {
                e.insert(Pickable::default());
            }
        }
    }
}

/// A piece the move being built takes, not drawn until the move is played or taken back.
#[derive(Component)]
struct Taken;

/// A piece the move being built puts where it lands, shown see-through there.
#[derive(Component)]
struct Arriving;

/// A piece of the position that no selection moves and the server's preview has moved on
/// (`Shifted`): carried there and shown solid, as the position the player builds on.
#[derive(Component)]
struct MovedOn;

/// A piece of the position the server's preview has moved on and then taken off (`Shifted`):
/// hidden, as one taken is.
#[derive(Component)]
struct SweptOff;

/// A piece the move being built turns over where it stands, shown see-through in the color
/// word it turns to.
#[derive(Component, Debug, Clone, PartialEq, Eq)]
struct Turning(String);

/// A piece on the board as `show_taken` sees it: where it is, whether the move being built
/// carries it, how it is drawn, and whether it is hidden as taken, see-through as arriving or
/// see-through as turned over.
type PreviewedPiece = (
    Entity,
    &'static PieceAt,
    (Option<&'static Carry>, Has<MovedOn>, Has<SweptOff>),
    &'static mut MeshMaterial3d<StandardMaterial>,
    Has<Taken>,
    Has<Arriving>,
    Option<&'static Turning>,
);

/// A piece hidden as taken that is no longer on the board (carried to a tray).
type TakenOffBoard = (With<Taken>, Without<PieceAt>);

/// While a move is being built, what it is sure to take is not drawn, each piece it moves is
/// see-through where it lands, whether it takes anything there or not, and each it turns over is
/// see-through in the color it turns to: the player sees the position the move they confirm
/// leaves. The others as they are, and solid where the preview has moved them on (`MovedOn`),
/// as what the player goes on building on. Where pieces stand as a crowd, each the move has
/// moved is drawn where it went already, and see-through there (`crowd_moved`).
fn show_taken(
    mut commands: Commands,
    watch: Res<WatchStatus>,
    kits: Query<Ref<Kit>, With<BoardRoot>>,
    mut pieces: Query<PreviewedPiece>,
    left: Query<Entity, TakenOffBoard>,
    mut moved_here: Local<BTreeSet<(String, usize)>>,
) {
    // Hidden, then carried to a tray as the move is played: seen again on its way.
    for entity in &left {
        commands
            .entity(entity)
            .insert(Visibility::Inherited)
            .remove::<Taken>();
    }
    let (Some(table), Ok(kit)) = (&watch.table, kits.single()) else {
        return;
    };
    if watch.is_changed() || kit.is_changed() {
        *moved_here = match &kit.crowd {
            Some(_) => crowd_moved(table, &kit, watch.turn.as_ref()),
            None => BTreeSet::new(),
        };
    }
    // What the server says the move takes (`Turn::taking`), but not where a piece the move
    // carries away stood (what is taken there is what it left behind: `bowl_stones`).
    let taken: Vec<&str> = watch
        .turn
        .as_ref()
        .map(|t| {
            let left: Vec<&str> = t.carried().iter().map(|c| c.from).collect();
            t.taking()
                .into_iter()
                .filter(|c| !left.contains(c))
                .collect()
        })
        .unwrap_or_default();
    // What the whole move takes off that no selection captures (`Turn::leaves_off`): the pieces
    // above those that stay. A crowd has no top: it is drawn without them (`take_previewed`).
    let left_off = match (&watch.turn, &watch.table) {
        (Some(t), Some(table)) if kit.crowd.is_none() => t.leaves_off(&table.state.state.cells),
        _ => Default::default(),
    };
    // What it turns over (`Turn::turning`), and the color word each turns to.
    let turning = watch.turn.as_ref().map(|t| t.turning()).unwrap_or_default();
    for (
        entity,
        at,
        (carry, moved_on, swept),
        mut material,
        was_taken,
        was_arriving,
        was_turning,
    ) in &mut pieces
    {
        let carried = carry.is_some();
        let hide = swept
            || !carried
                && (taken.contains(&at.cell.as_str())
                    || left_off
                        .get(&at.cell)
                        .is_some_and(|stays| at.layer >= *stays));
        if hide && !was_taken {
            commands.entity(entity).insert((Taken, Visibility::Hidden));
        } else if !hide && was_taken {
            commands
                .entity(entity)
                .insert(Visibility::Inherited)
                .remove::<Taken>();
        }
        let arriving = matches!(carry, Some(Carry::Put(_))) && !moved_on
            || moved_here.contains(&(at.cell.clone(), at.layer));
        let turning_to = turning
            .get(at.cell.as_str())
            .filter(|to| !carried && !hide && **to != at.piece.color)
            .map(|to| to.to_string());
        if arriving == was_arriving && turning_to.as_ref() == was_turning.map(|t| &t.0) {
            continue;
        }
        if arriving {
            commands.entity(entity).insert(Arriving);
        } else {
            commands.entity(entity).remove::<Arriving>();
        }
        match &turning_to {
            Some(to) => commands.entity(entity).insert(Turning(to.clone())),
            None => commands.entity(entity).remove::<Turning>(),
        };
        let see_through = arriving || turning_to.is_some();
        let kind = kit.piece(&at.piece.piece);
        let color = turning_to.as_ref().unwrap_or(&at.piece.color);
        let wanted = if see_through {
            kit.wears_see_through(kind, color)
        } else {
            kit.wears(kind, color)
        };
        // A piece of two sides wears its upper side's own once dressed (`dress_sides`).
        let dressed = kind.sides.as_ref().map(|s| {
            let parts = if see_through { &s.ghost } else { &s.solid };
            crate::sides::halves(parts, s.turned.get(color).copied().unwrap_or(false)).0
        });
        if material.0 != wanted && dressed.as_ref() != Some(&material.0) {
            material.0 = wanted;
        }
    }
}

/// A piece taken from a bowl or a seat's supply (its source, `Kit::source_of`): waiting over
/// it, or carried to the cell it is placed on.
#[derive(Component, Debug, Clone, PartialEq, Eq)]
struct FromBowl {
    source: String,
    piece: String,
    cell: Option<String>,
}

/// Where a piece taken from a bowl or a supply stands once the server's preview has moved it
/// on from where it was placed (`Shifted`): carried on there, and drawn there when the move is
/// played.
#[derive(Component, Debug, Clone, PartialEq, Eq)]
struct ShownOn(String);

/// The pieces the server's preview of the move being built has moved that no selection moves
/// (`shifts.rs`: a line of stones following its head), as `show_turn` last found them. It
/// carries the position's own there; `bowl_stones` those placed from a bowl or a supply; and
/// what is placed see-through is shown there.
#[derive(Resource, Debug, Default, Clone, PartialEq)]
pub(crate) struct Shifted {
    moves: Vec<shifts::Moved>,
}

/// A piece of the position, by where it stands in it: its position and its layer there.
type PieceKey = (String, usize);

/// What `show_turn` found the preview of each run of the selections made had moved, by their
/// notations, for the position it was found for: each preview is compared with the board as the
/// last left it (`shifts::moved`).
#[derive(Debug, Default)]
struct ShiftsFound {
    seq: u64,
    by_made: Vec<(Vec<String>, Vec<shifts::Moved>)>,
}

impl ShiftsFound {
    /// What the preview of every selection made has moved, from the position as the move being
    /// built shows it (`shown`: the one played, with what the selections carry, take and place),
    /// once the server has previewed them all: `None` while it is asked about the last, when
    /// they stay as they were. With no preview, or no turn to show (`turn`: none where pieces
    /// stand as a crowd), there are none.
    fn find(
        &mut self,
        turn: Option<&Turn>,
        table: &Table,
        layout: &Layout,
        shown: &BTreeMap<String, Vec<shifts::Shown>>,
    ) -> Option<Vec<shifts::Moved>> {
        let Some(turn) = turn.filter(|t| t.asked_at == table.state.move_seq) else {
            return Some(Vec::new());
        };
        if turn.stage == Stage::Asking {
            return None;
        }
        let Some(preview) = turn.preview() else {
            return Some(Vec::new());
        };
        if self.seq != table.state.move_seq {
            *self = Self {
                seq: table.state.move_seq,
                by_made: Vec::new(),
            };
        }
        let made: Vec<String> = turn.made.iter().map(|s| s.notation.clone()).collect();
        // What came before: what was found for the longest run of these that is not all of them.
        self.by_made
            .retain(|(m, _)| m.len() < made.len() && made.starts_with(m));
        let before = self
            .by_made
            .last()
            .map_or(&[][..], |(_, moves)| moves.as_slice());
        let apart = |a: &str, b: &str| match (layout.centres.get(a), layout.centres.get(b)) {
            (Some(a), Some(b)) => a.xz().distance(b.xz()),
            _ => f32::MAX,
        };
        let moves = shifts::moved(shown, before, &preview.cells, apart);
        self.by_made.push((made, moves.clone()));
        Some(moves)
    }
}

/// Which of the pieces placed on each position each selection placing is, in order: its `nth`
/// there (`shifts::Id::Placed`).
fn nth_placed<'t>(turn: &'t Turn) -> impl Iterator<Item = (&'t LegalSelection, usize)> + 't {
    let mut seen: HashMap<&str, usize> = HashMap::new();
    turn.placings().map(move |s| {
        let k = seen.entry(s.to.as_deref().unwrap_or_default()).or_default();
        *k += 1;
        (s, *k - 1)
    })
}

/// The source of the stone a turn holds by itself in a game with no bowl to take it from.
const HAND: &str = "hand";

/// The color word the pieces this client's seat places are played in: its own, but in an
/// opening in which each seat places another's (Tak's first stones), the other seat's.
fn placing_color(table: &Table) -> &str {
    let yours = table.yours().map_or("", |s| s.color.as_str());
    let opening = table
        .info
        .opening
        .as_ref()
        .is_some_and(|o| o.owner == "opponent" && table.state.ply < o.plies);
    if !opening {
        return yours;
    }
    table
        .info
        .seats
        .iter()
        .map(|s| s.color.as_str())
        .find(|c| *c != yours)
        .unwrap_or(yours)
}

/// How many pieces the move being built takes from `source`: those it places, and the one in
/// hand.
fn taken_from(turn: Option<&Turn>, kit: &Kit, yours: &str, source: &str) -> usize {
    let Some(turn) = turn else { return 0 };
    let placed = turn
        .placings()
        .filter(|s| {
            kit.source_of_placing(s, yours)
                .is_some_and(|(from, _)| from == source)
        })
        .count();
    let held = turn
        .in_hand_choice()
        .and_then(|g| kit.source_for(g, yours))
        .is_some_and(|(from, _)| from == source);
    placed + usize::from(held)
}

/// The pieces the move being built takes from bowls or the supply: the one in hand waits over
/// where it was taken from, lifted and bobbing (another kind of the same pool chosen with the
/// wheel, it becomes that); each placed is carried from there to its cell and set down, solid.
/// One in hand that is then placed goes on from where it waits. One the server's preview has
/// moved on from where it was placed (`Shifted`) is carried on there.
fn bowl_stones(
    mut commands: Commands,
    watch: Res<WatchStatus>,
    roots: Query<(Entity, &Kit), With<BoardRoot>>,
    stones: Query<(Entity, &FromBowl, Option<&ShownOn>)>,
    shifted: Res<Shifted>,
) {
    let mut left: Vec<(Entity, FromBowl)> = stones.iter().map(|(e, f, _)| (e, f.clone())).collect();
    let shown_on: HashMap<Entity, &str> = stones
        .iter()
        .filter_map(|(e, _, on)| Some((e, on?.0.as_str())))
        .collect();
    let (Some(table), Some(turn), Ok((root, kit))) =
        (&watch.table, watch.turn.as_ref(), roots.single())
    else {
        for (entity, _) in left {
            commands.entity(entity).despawn();
        }
        return;
    };
    let yours = table.yours().map_or("", |s| s.color.as_str());
    let placing = placing_color(table);
    let layout = &kit.layout;
    let cells = &table.state.state.cells;
    let mut take = |found: &dyn Fn(&FromBowl) -> bool| -> Option<(Entity, FromBowl)> {
        let i = left.iter().position(|(_, f)| found(f))?;
        Some(left.remove(i))
    };
    let looks = |id: &str| {
        let kind = kit.piece(id);
        let color = kit.color_of(id, placing);
        let material = kit.wears(kind, color);
        (Mesh3d(kind.mesh.clone()), MeshMaterial3d(material))
    };
    // Where a piece from `source` waits: just over its bowl's rim, or over the place in the
    // supply it was taken from (the first left empty).
    let over = |source: &str, id: &str| {
        let at = match kit.supply_pool(source) {
            Some(pool) => {
                let color = source.split_once('/').map_or("", |(c, _)| c);
                let have = pool.count(table, color);
                let shown = have.saturating_sub(taken_from(Some(turn), kit, yours, source));
                let slot = pool
                    .slots
                    .get(shown.min(pool.slots.len().saturating_sub(1)));
                slot.map_or(Vec3::ZERO, |t| t.translation.with_y(pool.height))
            }
            None => kit.bowls.get(source).copied().unwrap_or_default(),
        };
        Transform::from_translation(at + Vec3::Y * 0.012 * kit.scale)
            .with_scale(Vec3::splat(kit.drawn(kit.piece(id))))
    };
    for (s, nth) in nth_placed(turn) {
        let cell = s.to.as_deref().unwrap_or_default();
        // From a bowl or the supply.
        let Some((source, id)) = kit.source_of_placing(s, yours) else {
            continue;
        };
        let id = id.as_str();
        // Where it stands: where it was placed, or where the preview has moved it since; hidden
        // where the preview has taken it off.
        let (on, off) = match shifts::placed_to(&shifted.moves, cell, nth) {
            Some(Some(to)) => (to, false),
            Some(None) => (cell, true),
            None => (cell, false),
        };
        let Some(centre) = layout.centres.get(on) else {
            continue;
        };
        let stack = cells.get(on).map_or(&[][..], Vec::as_slice);
        let to = kit.put_on(
            id,
            kit.color_of(id, placing),
            *centre,
            (on, stack),
            (&Marks::of(&table.state.state), cells),
        );
        if let Some((entity, _)) = take(&|f| f.cell.as_deref() == Some(cell)) {
            // Placed already: carried on, if the preview has moved it.
            let mut e = commands.entity(entity);
            if shown_on.get(&entity).copied().unwrap_or(cell) != on {
                e.insert((Carry::Put(to), ShownOn(on.to_string())));
            }
            e.insert(if off {
                Visibility::Hidden
            } else {
                Visibility::Inherited
            });
            continue;
        }
        let placed = FromBowl {
            source: source.clone(),
            piece: id.to_string(),
            cell: Some(cell.to_string()),
        };
        match take(&|f| f.cell.is_none() && f.source == source) {
            // The piece in hand goes on from where it waits, as the kind placed.
            Some((entity, held)) => {
                let mut e = commands.entity(entity);
                if held.piece != id {
                    e.insert(looks(id));
                }
                // No longer in hand: a click there is on its space.
                e.remove::<(Source, Pickable, Choice)>().insert((
                    placed,
                    Rest(to),
                    Carry::Put(to),
                    ShownOn(on.to_string()),
                ));
            }
            None => {
                let at = over(&source, id);
                commands.spawn((
                    Name::new(format!("{id} for {cell}")),
                    placed,
                    looks(id),
                    at,
                    Rest(at),
                    Carry::Put(to),
                    ShownOn(on.to_string()),
                    ChildOf(root),
                ));
            }
        }
    }
    // What a move leaves where it started, as the game's look says (a disc dropped in the
    // ring that then moves on): put down there from the hand as the piece is picked up, in the
    // mover's color, and see-through while a later selection of the move takes it off again
    // (in a row that the move made).
    let tints = Marks::of(&table.state.state);
    let taking = turn.taking();
    for c in turn.carried() {
        let Some(stack) = cells.get(c.from).filter(|s| !s.is_empty()) else {
            continue;
        };
        let (moved, under) = stack.split_last().expect("not empty");
        let (Some(left), Some(centre)) = (kit.leaves.get(&moved.piece), layout.centres.get(c.from))
        else {
            continue;
        };
        let to = kit.put_on(
            left,
            &moved.color,
            *centre,
            (c.from, under),
            (&tints, cells),
        );
        let kind = kit.piece(left);
        let material = if taking.contains(c.from) {
            kit.wears_see_through(kind, &moved.color)
        } else {
            kit.wears(kind, &moved.color)
        };
        let placed = FromBowl {
            source: HAND.to_string(),
            piece: left.clone(),
            cell: Some(c.from.to_string()),
        };
        let looks = (Mesh3d(kind.mesh.clone()), MeshMaterial3d(material));
        if let Some((entity, _)) = take(&|f| f.cell.as_deref() == Some(c.from)) {
            commands.entity(entity).insert(looks.1);
            continue;
        }
        // Dropped in from just over where it is left.
        let mut over = to;
        over.translation.y += LIFT * kit.scale;
        commands.spawn((
            Name::new(format!("{left} left on {}", c.from)),
            placed,
            looks,
            over,
            Rest(to),
            Carry::Put(to),
            ChildOf(root),
        ));
    }
    // What a move leaves, before the piece it moves is picked up: every move begins by picking
    // up a piece that leaves the same kind.
    let leaving = {
        let mut kinds = turn.moves_only().into_iter().map(|from| {
            cells
                .get(from)
                .and_then(|s| s.last())
                .and_then(|p| kit.leaves.get(&p.piece))
        });
        match kinds.next() {
            Some(Some(first)) if kinds.all(|k| k == Some(first)) => Some(first.as_str()),
            _ => None,
        }
    };
    // The stone a turn holds by itself (every click places one), or what a move leaves: lifted
    // over its bowl, where it has one, as a stone taken from it is; with none, nothing is held.
    let auto = turn.auto_hand().or(leaving).and_then(|piece| {
        let (source, _) = kit.source_for(&Gesture::piece(piece), yours)?;
        Some((source, piece.to_string()))
    });
    // A click on what was chosen puts it back, as one on its source does; on the stone the
    // turn holds by itself, there is nothing to put back.
    let click = turn
        .in_hand_choice()
        .filter(|_| auto.is_none())
        .map(|g| Choice(g.clone()));
    if let Some((source, id)) =
        auto.or_else(|| turn.in_hand_choice().and_then(|g| kit.source_for(g, yours)))
    {
        let id = id.as_str();
        let held = FromBowl {
            source: source.clone(),
            piece: id.to_string(),
            cell: None,
        };
        let in_hand = Carry::Held {
            lift: LIFT * kit.scale,
            scale: kit.scale,
        };
        match take(&|f| f.cell.is_none() && f.source == source) {
            // Another kind of the same pool: the piece in hand becomes it, as large as it is.
            Some((entity, was)) => {
                let mut e = commands.entity(entity);
                if was.piece != id {
                    e.insert((looks(id), held, Rest(over(&source, id)), in_hand));
                }
                match click {
                    Some(c) => e.insert(c),
                    None => e.remove::<Choice>(),
                };
            }
            None => {
                let at = over(&source, id);
                // Pressed where it waits, it is carried from there (`drag.rs`).
                let mut e = commands.spawn((
                    Name::new(format!("{id} in hand")),
                    held,
                    looks(id),
                    at,
                    Rest(at),
                    in_hand,
                    (Source, Pickable::default()),
                    ChildOf(root),
                ));
                if let Some(c) = click {
                    e.insert(c);
                }
            }
        }
    }
    for (entity, _) in left {
        commands.entity(entity).despawn();
    }
}

/// What `show_supply` last saw each seat hold of each pool (by the seat's color word and the
/// pool's id), on which board: a pile that holds more than it did was drawn from the bag.
#[derive(Default)]
struct Drawn {
    board: Option<Entity>,
    held: HashMap<(String, String), usize>,
}

/// Each seat's supply shows what it has left: the position's count, less what the move being
/// built takes from it (the piece in hand among them), each piece in its place in the line. A
/// click on this client's seat's own takes a piece of its pool. A piece that joins a pile of
/// what the seat has drawn (`[bag]`) is carried there out of the bag.
fn show_supply(
    mut commands: Commands,
    watch: Res<WatchStatus>,
    roots: Query<(Entity, &Kit), With<BoardRoot>>,
    shown: Query<(Entity, &InSupply)>,
    mut before: Local<Drawn>,
) {
    let (Some(table), Ok((root, kit))) = (&watch.table, roots.single()) else {
        return;
    };
    if kit.supply.is_empty() {
        return;
    }
    // A board just made shows what its seats hold as it is: nothing was seen to be drawn.
    if before.board != Some(root) {
        before.board = Some(root);
        before.held.clear();
    }
    let yours = table.yours().map_or("", |s| s.color.as_str());
    let turn = watch.turn.as_ref();
    let mut have: Vec<&InSupply> = Vec::new();
    // How many pieces have set off from the bag this time, each a little after the last.
    let mut drawn = 0usize;
    for (color, pools) in &kit.supply {
        for pool in pools {
            let mut count = pool.count(table, color);
            // A pile the position gives more to than it had: they come out of the bag.
            let from_bag = kit.bag.filter(|_| {
                pool.piled
                    && before
                        .held
                        .get(&(color.clone(), pool.id.clone()))
                        .is_some_and(|had| count > *had)
            });
            before.held.insert((color.clone(), pool.id.clone()), count);
            if color == yours {
                let source = format!("{color}/{}", pool.id);
                count = count.saturating_sub(taken_from(turn, kit, yours, &source));
            }
            let count = count.min(pool.slots.len());
            for (entity, piece) in &shown {
                if piece.color == *color && piece.pool == pool.id {
                    if piece.index >= count {
                        commands.entity(entity).despawn();
                    } else {
                        have.push(piece);
                    }
                }
            }
            let kind = kit.piece(&pool.piece);
            let material = kit.wears(kind, color);
            for index in 0..count {
                let there = InSupply {
                    color: color.clone(),
                    pool: pool.id.clone(),
                    index,
                };
                if have.contains(&&there) {
                    continue;
                }
                let place = pool.slots[index].with_scale(Vec3::splat(kit.drawn(kind)));
                let mut piece = commands.spawn((
                    Name::new(format!("{} of {color}'s supply", pool.piece)),
                    Mesh3d(kind.mesh.clone()),
                    MeshMaterial3d(material.clone()),
                    place,
                    there,
                    ChildOf(root),
                ));
                if let Some(mouth) = from_bag {
                    // Out of the bag's mouth, small, and over to its pile, one after another.
                    piece.insert((
                        place
                            .with_translation(mouth)
                            .with_scale(Vec3::splat(kit.drawn(kind) * DRAWN_SMALL)),
                        Rest(place),
                        Route {
                            delay: DRAWN_EACH * drawn as f32,
                            over: DRAWN_OVER * kit.scale,
                            across: DRAWN_ACROSS,
                            lands: Some(Cue::Put),
                        },
                        Carry::Put(place),
                    ));
                    drawn += 1;
                }
                if color == yours {
                    piece.insert((
                        Pickable::default(),
                        Choice(pool.take.clone()),
                        Source,
                        SimplifiedMesh(kind.hit.clone()),
                    ));
                }
            }
        }
    }
}

/// How far under the table what is spread is laid to be drawn (`show_spread`): out of the way of
/// everything on it.
const WHEELS_AT: f32 = -5.0;

/// Lays what is spread over the window (`spread.rs`) on a stage of its own under the board,
/// on a render layer only the camera that draws it over the interface sees: the wheels of a
/// choice among orders (`lay_wheels`), or a pile being looked at (`lay_looked`). Pieces of the
/// board's kit, so they are dressed as any piece is. Laid again whenever what is spread
/// changes, and when the board is built again, which takes the stage with it.
#[allow(clippy::too_many_arguments)]
fn show_spread(
    mut commands: Commands,
    shown: Res<crate::wheels::Shown>,
    looked: Res<crate::tallies::Looked>,
    slates: Res<crate::slates::Shown>,
    (pens, tray): (Res<crate::captives::Shown>, Res<crate::action_tray::Shown>),
    appearances: Option<Res<Appearances>>,
    watch: Res<WatchStatus>,
    roots: Query<(Entity, &Kit), With<BoardRoot>>,
    stages: Query<Entity, With<crate::spread::Stage>>,
    mut writing: Writing,
) {
    if shown.is_changed()
        || looked.is_changed()
        || slates.is_changed()
        || pens.is_changed()
        || tray.is_changed()
    {
        for stage in &stages {
            commands.entity(stage).despawn();
        }
    } else if !stages.is_empty() {
        return;
    }
    let (Some(table), Ok((root, kit))) = (&watch.table, roots.single()) else {
        return;
    };
    if !shown.0.is_empty() {
        let said = appearances
            .as_ref()
            .and_then(|all| all.for_game(&table.info.id)?.wheels.as_ref());
        if let Some(said) = said {
            lay_wheels(&mut commands, &shown.0, said, root, kit);
        }
    } else if !looked.0.is_empty() {
        lay_looked(&mut commands, &looked.0, root, kit);
    } else if *slates != crate::slates::Shown::Nothing {
        let said = appearances
            .as_ref()
            .and_then(|all| all.for_game(&table.info.id)?.slates.as_ref());
        if let Some(said) = said {
            let position = &table.state.state;
            lay_slates(
                &mut commands,
                &slates,
                said,
                position,
                root,
                kit,
                &mut writing,
            );
        }
    } else if let Some(seat) = pens.0 {
        let look = appearances
            .as_ref()
            .and_then(|all| all.for_game(&table.info.id));
        if let Some((said, emblems)) =
            look.and_then(|l| Some((l.captives.as_ref()?, l.emblems.as_ref()?)))
        {
            let holds = crate::captives::held(said, &table.state.state, seat);
            lay_pen_looked(&mut commands, said, (&holds, emblems.scale()), root, kit);
        }
    } else if !tray.0.is_empty() {
        lay_action_tray(&mut commands, &tray.0, root, kit);
    }
}

/// Where each of `count` pieces of a choice in the action tray lies in its group, in their
/// radii, about the group's middle: side by side, then a triangle, then a square.
fn tray_group(count: usize) -> Vec<Vec2> {
    const APART: f32 = 1.08;
    match count {
        0 | 1 => vec![Vec2::ZERO],
        2 => vec![Vec2::new(-APART, 0.0), Vec2::new(APART, 0.0)],
        3 => {
            let h = APART * 3f32.sqrt();
            vec![
                Vec2::new(-APART, h / 3.0),
                Vec2::new(APART, h / 3.0),
                Vec2::new(0.0, -2.0 * h / 3.0),
            ]
        }
        _ => [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)]
            .map(|(x, y)| Vec2::new(x, y) * APART)
            .to_vec(),
    }
}

/// How far a choice in the action tray is tipped towards the eye from lying flat, against the
/// spread's camera: flat pieces (stones) show their tops and a little of their edges; a piece
/// that stands (a pawn) is seen from its side.
const TRAY_TIP: f32 = 0.55;

/// Lays the action tray's choices (`action_tray.rs`): each that many of its piece in the seat's
/// color, grouped and tipped towards the eye, a piece taller than wide standing; all of a kind as
/// large, and one alone of a kind as large as the largest group.
fn lay_action_tray(
    commands: &mut Commands,
    shown: &[crate::action_tray::Choice],
    root: Entity,
    kit: &Kit,
) {
    use crate::spread::{self, Glow, Model};
    let layer = RenderLayers::layer(spread::LAYER);
    let half_across = |k: &PieceKit| (k.high.x - k.low.x).max(k.high.z - k.low.z) / 2.0 * kit.scale;
    let standing = |k: &PieceKit| k.high.y - k.low.y > (k.high.x - k.low.x) * 1.2;
    // As wide as the largest group of flat pieces; a piece that stands as tall.
    let radius = shown
        .iter()
        .filter_map(|c| Some((c, kit.pieces.get(&c.piece)?)))
        .filter(|(_, k)| !standing(k))
        .map(|(c, k)| {
            let reach = tray_group(c.count)
                .iter()
                .map(|p| p.length())
                .fold(0.0, f32::max);
            (reach + 1.0) * half_across(k)
        })
        .fold(0.0, f32::max);
    let radius = if radius > 0.0 {
        radius
    } else {
        shown
            .iter()
            .filter_map(|c| kit.pieces.get(&c.piece))
            .map(|k| (k.high.y - k.low.y) / 2.0 * kit.scale)
            .fold(0.0, f32::max)
    };
    if radius <= 0.0 {
        return;
    }
    let count = shown.len();
    let (stage, laid) = spread_stage(commands, root, count, (radius, 1.0), true);
    for (i, choice) in shown.iter().enumerate() {
        let Some(kind) = kit.pieces.get(&choice.piece) else {
            continue;
        };
        let across = kind.low.xz().abs().max(kind.high.xz().abs()).max_element();
        let node = commands
            .spawn((
                Name::new(format!("Action tray: {}", choice.label)),
                Model(i),
                Glow(across / kind.size * TINT_GLOW),
                Transform::from_translation(laid.at(i)),
                Visibility::default(),
                ChildOf(stage),
            ))
            .id();
        let (tip, by, places) = if standing(kind) {
            // Seen from its side, as tall as the stage is wide.
            let tall = (kind.high.y - kind.low.y) * kit.scale;
            (
                -(std::f32::consts::FRAC_PI_2 - spread::TILT),
                1.7 * radius / tall,
                vec![Vec2::ZERO],
            )
        } else {
            (spread::TILT - TRAY_TIP, 1.0, tray_group(choice.count))
        };
        let group = commands
            .spawn((
                Transform::from_rotation(Quat::from_rotation_x(tip)),
                Visibility::default(),
                layer.clone(),
                ChildOf(node),
            ))
            .id();
        let middle = (kind.high.y + kind.low.y) / 2.0 * kit.scale * by;
        let r = half_across(kind) * by;
        for at in places {
            commands.spawn((
                Name::new(format!("Action tray's {}", choice.piece)),
                Mesh3d(kind.mesh.clone()),
                MeshMaterial3d(kit.wears(kind, &choice.color)),
                Transform::from_xyz(at.x * r, -middle, at.y * r)
                    .with_scale(Vec3::splat(kit.drawn(kind) * by)),
                OfKind(choice.piece.clone()),
                // At once, not a frame later when the stage's is handed down.
                layer.clone(),
                ChildOf(group),
            ));
        }
    }
}

/// How far from straight above a pen looked at is seen, from the side towards its seat, where
/// what stands in it faces: far enough that it is seen from the front, not from over its head.
/// The pen is turned the other way from a slab looked at (`spread::TILT`), whose words are read
/// from above.
const PEN_TILT: f32 = -0.7;

/// Lays a seat's pen looked at (`captives.rs`), with what stands in it as it stands by the
/// seat's emblem, turned to face the player.
fn lay_pen_looked(
    commands: &mut Commands,
    said: &appearance::CaptivesLook,
    (holds, emblems): (&[crate::captives::Held], f32),
    root: Entity,
    kit: &Kit,
) {
    use crate::spread::{self, Model};
    let Some(kind) = kit.pieces.get(&said.pen) else {
        return;
    };
    let (across, deep) = (kind.high.x - kind.low.x, kind.high.z - kind.low.z);
    let radius = across.max(deep) / 2.0 * kit.scale;
    if radius <= 0.0 {
        return;
    }
    let layer = RenderLayers::layer(spread::LAYER);
    // Wider than deep: its share of the window is too, so it is drawn larger.
    let wide = if deep > 0.0 {
        (across / deep).max(1.0)
    } else {
        1.0
    };
    let (stage, laid) = spread_stage(commands, root, 1, (radius, wide), false);
    let middle = (kind.high.y + kind.low.y) / 2.0 * kit.scale;
    let node = commands
        .spawn((
            Name::new("Spread's pen"),
            Model(0),
            Transform::from_translation(laid.at(0)),
            Visibility::default(),
            ChildOf(stage),
        ))
        .id();
    let standing = commands
        .spawn((
            Transform::from_rotation(Quat::from_rotation_x(PEN_TILT))
                * Transform::from_xyz(0.0, -middle, 0.0).with_scale(Vec3::splat(kit.drawn(kind))),
            Visibility::default(),
            layer.clone(),
            ChildOf(node),
        ))
        .id();
    let foot = kind.foot / kind.size;
    let pen = commands
        .spawn((
            Name::new("Pen looked at"),
            Mesh3d(kind.mesh.clone()),
            MeshMaterial3d(kit.wears(kind, "")),
            Transform::from_xyz(0.0, -foot, 0.0),
            OfKind(said.pen.clone()),
            layer.clone(),
            ChildOf(standing),
        ))
        .id();
    let floor = commands
        .spawn((
            Name::new("Pen's floor looked at"),
            Transform::from_xyz(0.0, foot + said.floor, 0.0),
            Visibility::default(),
            layer.clone(),
            ChildOf(pen),
        ))
        .id();
    // Every piece facing the player, the camera here, whatever its look says.
    stand_captives(
        commands,
        kit,
        said,
        (holds, emblems * kind.size),
        floor,
        PI,
        Some(&layer),
    );
}

/// Lays what of the slabs is spread over the window (`slates.rs`): a seat's slab looked at,
/// with what its places hold, or the tablets a choice offers side by side; each turned to face
/// the player.
fn lay_slates(
    commands: &mut Commands,
    shown: &crate::slates::Shown,
    said: &appearance::SlatesLook,
    position: &crate::net::api::Position,
    root: Entity,
    kit: &Kit,
    writing: &mut Writing,
) {
    use crate::slates::Shown;
    use crate::spread::{self, Model};
    let (id, count) = match shown {
        Shown::Nothing => return,
        Shown::Slate(_) => (&said.slate, 1),
        Shown::Offered(offers) => (&said.tablet, offers.len().min(spread::MOST)),
    };
    let Some(kind) = kit.pieces.get(id) else {
        return;
    };
    let radius = (kind.high.x - kind.low.x).max(kind.high.z - kind.low.z) / 2.0 * kit.scale;
    if radius <= 0.0 || count == 0 {
        return;
    }
    let layer = RenderLayers::layer(spread::LAYER);
    // A slab is wider than deep: its share of the window is too, so it is drawn larger.
    let (across, deep) = (kind.high.x - kind.low.x, kind.high.z - kind.low.z);
    let wide = if deep > 0.0 {
        (across / deep).max(1.0)
    } else {
        1.0
    };
    let (stage, laid) = spread_stage(commands, root, count, (radius, wide), false);
    for i in 0..count {
        // Standing to face the player, about its middle; its size as drawn on the board.
        let middle = (kind.high.y + kind.low.y) / 2.0 * kit.scale;
        let node = commands
            .spawn((
                Name::new(format!("Spread's {id} {i}")),
                Model(i),
                Transform::from_translation(laid.at(i)),
                Visibility::default(),
                ChildOf(stage),
            ))
            .id();
        let standing = commands
            .spawn((
                Transform::from_rotation(Quat::from_rotation_x(spread::TILT))
                    * Transform::from_xyz(0.0, -middle, 0.0)
                        .with_scale(Vec3::splat(kit.drawn(kind))),
                Visibility::default(),
                layer.clone(),
                ChildOf(node),
            ))
            .id();
        let drawn = (WORDS_LOOKED_AT, Some(&layer));
        match shown {
            Shown::Slate(seat) => {
                let foot = kind.foot / kind.size;
                let slate = commands
                    .spawn((
                        Name::new("Slate looked at"),
                        Mesh3d(kind.mesh.clone()),
                        MeshMaterial3d(kit.wears(kind, "")),
                        Transform::from_xyz(0.0, -foot, 0.0),
                        OfKind(id.clone()),
                        layer.clone(),
                        ChildOf(standing),
                    ))
                    .id();
                let holds = crate::slates::holds(said, position, *seat);
                for (index, place) in said.places.iter().enumerate() {
                    let node = commands
                        .spawn((
                            Name::new(format!("Place {index} looked at")),
                            crate::slates::Lamp {
                                seat: *seat,
                                index,
                                looked: true,
                            },
                            place_outline(kit, said),
                            Transform::from_xyz(place[0], foot + said.floor, place[1]),
                            Visibility::default(),
                            layer.clone(),
                            ChildOf(slate),
                        ))
                        .id();
                    if let Some(holds) = holds.get(index) {
                        writing.place(commands, kit, said, holds, node, drawn);
                    }
                }
            }
            Shown::Offered(offers) => {
                writing.tablet(commands, kit, said, &offers[i].tablet, standing, drawn);
            }
            Shown::Nothing => {}
        }
    }
}

/// A stage for `count` things reaching `radius` from their middles across, each one's share
/// `wide` times as wide as it is deep, under the board: in one row for a tray, else in as many
/// as `spread::rows` says. With where each thing stands on it (`Stage::at`).
fn spread_stage(
    commands: &mut Commands,
    root: Entity,
    count: usize,
    (radius, wide): (f32, f32),
    tray: bool,
) -> (Entity, crate::spread::Stage) {
    let stage = crate::spread::Stage {
        count,
        rows: crate::spread::rows(count, tray),
        radius,
        wide,
    };
    let entity = commands
        .spawn((
            Name::new("Spread's stage"),
            stage,
            Transform::from_xyz(0.0, WHEELS_AT, 0.0),
            Visibility::default(),
            Propagate(RenderLayers::layer(crate::spread::LAYER)),
            ChildOf(root),
        ))
        .id();
    (entity, stage)
}

/// Lays a pile being looked at (`tallies.rs`): each of its pieces by itself, side by side, as
/// the piece its worth is shown as.
fn lay_looked(commands: &mut Commands, pieces: &[String], root: Entity, kit: &Kit) {
    use crate::spread::{self, Model};
    let pieces = &pieces[..pieces.len().min(spread::MOST)];
    let radius = pieces
        .iter()
        .filter_map(|id| kit.pieces.get(id))
        .map(|k| (k.high.x - k.low.x).max(k.high.z - k.low.z) / 2.0 * kit.scale)
        .fold(0.0, f32::max);
    if radius <= 0.0 {
        return;
    }
    let (stage, laid) = spread_stage(commands, root, pieces.len(), (radius, 1.0), false);
    let layer = RenderLayers::layer(spread::LAYER);
    for (i, id) in pieces.iter().enumerate() {
        let Some(kind) = kit.pieces.get(id) else {
            continue;
        };
        commands.spawn((
            Name::new(format!("Looked at: {id}")),
            Model(i),
            Transform::from_translation(laid.at(i)),
            Visibility::default(),
            ChildOf(stage),
            children![(
                Name::new(format!("Looked at's {id}")),
                Mesh3d(kind.mesh.clone()),
                MeshMaterial3d(kit.wears(kind, "")),
                Transform::from_xyz(0.0, -kind.foot * kit.scale, 0.0)
                    .with_scale(Vec3::splat(kit.drawn(kind))),
                OfKind(id.clone()),
                // At once, not a frame later when the stage's is handed down.
                layer.clone(),
            )],
        ));
    }
}

/// Lays the wheels shown (`wheels.rs`: a choice among orders the seats may play in): for each
/// a piece of the look, and each seat's piece lying on it where the base says what is on it
/// rests, in the choice's order.
fn lay_wheels(
    commands: &mut Commands,
    shown: &[crate::wheels::Wheel],
    said: &appearance::WheelsLook,
    root: Entity,
    kit: &Kit,
) {
    use crate::spread::Model;
    use crate::wheels;
    let layer = RenderLayers::layer(crate::spread::LAYER);
    // As large as the pieces are on the board; the camera frames the widest.
    let radius = shown
        .iter()
        .filter_map(|w| kit.pieces.get(&w.base))
        .map(|k| (k.high.x - k.low.x).max(k.high.z - k.low.z) / 2.0 * kit.scale)
        .fold(0.0, f32::max);
    if radius <= 0.0 {
        return;
    }
    let count = shown.len();
    let (stage, laid) = spread_stage(commands, root, count, (radius, 1.0), false);
    for (i, wheel) in shown.iter().enumerate() {
        let Some(base) = kit.pieces.get(&wheel.base) else {
            continue;
        };
        let node = commands
            .spawn((
                Name::new(format!("Wheel: {}", wheel.label)),
                Model(i),
                Transform::from_translation(laid.at(i)),
                Visibility::default(),
                ChildOf(stage),
            ))
            .id();
        let mut lay = |id: &str, kind: &PieceKit, color: &str, at: Vec3, by: f32| {
            commands.spawn((
                Name::new(format!("Wheel's {id}")),
                Mesh3d(kind.mesh.clone()),
                MeshMaterial3d(kit.wears(kind, color)),
                Transform::from_translation(at).with_scale(Vec3::splat(kit.drawn(kind) * by)),
                OfKind(id.to_string()),
                // At once, not a frame later when the stage's is handed down.
                layer.clone(),
                ChildOf(node),
            ));
        };
        // The piece of a seat's emblem is in its paint, as the board's is.
        let color = match wheel.seats.first() {
            Some(seated) if wheel.emblem => seated.color.as_str(),
            _ => "",
        };
        let foot = Vec3::new(0.0, -base.foot * kit.scale, 0.0);
        lay(&wheel.base, base, color, foot, 1.0);
        if wheel.emblem {
            continue;
        }
        // The seats' pieces: what the look says of the base's model is as much larger as the
        // base is drawn, and they are all as large as the widest leaves room for.
        let out = said.radius * base.size;
        let seats = wheel.seats.iter().map(|seated| {
            let id = seated.piece.as_ref()?;
            Some((seated, id, kit.pieces.get(id)?))
        });
        let widest = seats
            .clone()
            .flatten()
            .map(|(_, _, kind)| kind.high.x - kind.low.x)
            .fold(0.0, f32::max);
        let by = said.scale() * wheels::fit(wheel.seats.len(), out, widest * said.scale());
        let places = wheels::places(wheel.seats.len(), wheel.way, out * kit.scale);
        for (seat, at) in seats.zip(places) {
            let Some((seated, id, kind)) = seat else {
                continue;
            };
            let y = (base.rests - kind.foot * by) * kit.scale;
            lay(id, kind, &seated.color, Vec3::new(at.x, y, at.y), by);
        }
    }
}

/// The badges the view marks positions with, each drawn as the game's look says: a piece of
/// the look, nobody's, standing first among the position's pieces where they stand side by
/// side, or lying under them where they are a stack (`Kit::badges_stand`). The board's own,
/// as a tile a tint lays is: the move being built does not change them. One whose position
/// gains or loses a piece goes where it now stands by itself (`hand::carry`, to its `Rest`).
///
/// One a move just shown put there (`badges::Told`) plays its piece's `arrives` from the first
/// frame it is drawn, and one a move took off plays its `taken` where it stood and is gone
/// (`Leaving`), as any piece taken off the table does; each is heard, where the look gives it a
/// sound. Otherwise they are there, or gone, at once and silently.
fn show_badges(
    mut commands: Commands,
    (watch, hovering): (Res<WatchStatus>, Res<Hovering>),
    (rigs, graphics): (Res<Rigs>, Option<Res<crate::graphics::Graphics>>),
    roots: Query<(Entity, &Kit), With<BoardRoot>>,
    (drawn, in_flight): (Query<(Entity, &BadgeAt)>, Query<&FromBowl>),
    mut told: Local<crate::badges::Told>,
    mut heard: MessageWriter<crate::sounds::Own>,
) {
    let (Some(table), Ok((root, kit))) = (&watch.table, roots.single()) else {
        return;
    };
    if kit.badges.is_empty() {
        return;
    }
    // Nothing is told while an earlier position is shown (*Show again*, the history).
    let tick = table.tick().filter(|_| table.again.is_none());
    let played = told.just_played(&table.room_code, tick);
    let still = graphics.is_some_and(|g| g.still_pieces);
    let mut sounds: Vec<&String> = Vec::new();
    let position = &table.state.state;
    // Among the pieces as the move being built leaves them, as they are drawn (`wanted_pieces`).
    let in_flight: Vec<&str> = in_flight.iter().filter_map(|f| f.cell.as_deref()).collect();
    let turn = watch.turn.as_ref();
    let marks = Marks::during(position, turn);
    let coming = turn
        .map(|t| coming(kit, table, t, hovering.0.as_deref(), &in_flight))
        .unwrap_or_default();
    let cells = crowd_cells(table, kit, turn, &coming);
    let scale = kit
        .crowd
        .as_ref()
        .map_or(1.0, |crowd| kit.crowd_scale(crowd, &marks, &cells, None));
    let wanted: Vec<BadgeAt> = marks
        .badges
        .keys()
        .flat_map(|cell| {
            let stack = cells.get(cell).map_or(&[][..], Vec::as_slice);
            kit.badges_stand(&marks, (cell, stack), scale)
        })
        .collect();
    let mut have: Vec<BadgeAt> = Vec::new();
    for (entity, at) in &drawn {
        let now = wanted
            .iter()
            .find(|w| w.cell == at.cell && w.key == at.key)
            .zip(kit.layout.centres.get(&at.cell));
        match now {
            Some((now, _)) if now == at => {}
            Some((now, centre)) => {
                let rest = kit.badge_rest(now, *centre);
                let mut badge = commands.entity(entity);
                badge.insert((Rest(rest), now.clone()));
                if let Some(tagged) = kit.tagged(now, &rest) {
                    badge.insert(tagged);
                }
            }
            None => {
                let badge = kit.badges.get(&at.key).filter(|_| played);
                sounds.extend(badge.and_then(|b| b.sounds.taken.as_ref()));
                if badge.is_some_and(|b| kit.piece(&b.piece).falls) {
                    commands
                        .entity(entity)
                        .remove::<(BadgeAt, Spot, Rest, Carry)>()
                        .insert((
                            Name::new(format!("{} leaving {}", at.key, at.cell)),
                            Pickable::IGNORE,
                            Leaving {
                                from: at.cell.clone(),
                                built: true,
                                ..default()
                            },
                        ));
                } else {
                    commands.entity(entity).despawn();
                }
                continue;
            }
        }
        have.extend(now.map(|(now, _)| now.clone()));
    }
    for at in wanted {
        let (Some(centre), Some(badge)) =
            (kit.layout.centres.get(&at.cell), kit.badges.get(&at.key))
        else {
            continue;
        };
        let piece = &badge.piece;
        if have.contains(&at) {
            continue;
        }
        let kind = kit.piece(piece);
        let rest = kit.badge_rest(&at, *centre);
        let tagged = kit.tagged(&at, &rest);
        let mut made = commands.spawn((
            Name::new(format!("{} at {}", at.key, at.cell)),
            Mesh3d(kind.mesh.clone()),
            MeshMaterial3d(kind.material.clone().unwrap_or_default()),
            rest,
            Rest(rest),
            OfKind(piece.clone()),
            // A click on it is a click on its position.
            Spot(at.cell.clone()),
            Pickable::default(),
            at,
            ChildOf(root),
        ));
        if let Some(tagged) = tagged {
            made.insert(tagged);
        }
        if played {
            sounds.extend(&badge.sounds.arrives);
            // Given before it is dressed, so its clip is the first thing it does: it is not
            // seen whole, and then coming.
            if !still && rigs.has_moment(kind.mesh.id(), rig::ARRIVES) {
                made.insert(rig::Play(rig::ARRIVES.into()));
            }
        }
    }
    // Several of a kind that come or go by one move are heard once.
    sounds.sort_unstable();
    sounds.dedup();
    heard.write_batch(sounds.into_iter().cloned().map(crate::sounds::Own));
}

/// What `show_tints` keeps of the stock: the pieces in it, and the one taken from it.
type StockParts<'w, 's> = (
    Query<'w, 's, Entity, With<InStock>>,
    Query<'w, 's, (Entity, &'static FromStock)>,
    Query<'w, 's, Entity, With<TileGhost>>,
    Res<'w, Hovering>,
);

/// A see-through piece of the stock's on the position the pointer is over, where the one in
/// hand would go.
#[derive(Component)]
struct TileGhost;

/// The positions the view tints, drawn as the game's look says (a tile laid there, or a stamp),
/// and the stock beside the board: what the view counts left of each kind, less what the move
/// being built places.
fn show_tints(
    mut commands: Commands,
    watch: Res<WatchStatus>,
    roots: Query<(Entity, &Kit), With<BoardRoot>>,
    drawn: Query<(Entity, &TintAt)>,
    (stocked, in_hand, ghosts, hovering): StockParts,
) {
    let (Some(table), Ok((root, kit))) = (&watch.table, roots.single()) else {
        return;
    };
    if kit.tints.is_empty() && kit.stock.is_none() {
        return;
    }
    let layout = &kit.layout;
    let marks = Marks::of(&table.state.state);
    let tints = &marks.tints;
    // What the view stamps is what it points out, the preview's while a move is built (a line
    // the move makes, to be removed next); what it lays is the board's own (terrain),
    // which the move being built shows for itself.
    let preview = watch
        .turn
        .as_ref()
        .and_then(Turn::preview)
        .map(|p| p.tints());
    let laid = |key: &str| matches!(kit.tints.get(key), Some(TintKit::Laid { .. }));
    let stamped = |key: &str| matches!(kit.tints.get(key), Some(TintKit::Stamp { .. }));
    let wanted: Vec<TintAt> = tints::shown(tints, laid)
        .chain(tints::shown(preview.as_ref().unwrap_or(tints), stamped))
        .map(|(cell, key)| TintAt {
            cell: cell.to_string(),
            key: key.to_string(),
        })
        .collect();
    let mut have = Vec::new();
    for (entity, at) in &drawn {
        if wanted.contains(at) {
            have.push(at);
        } else {
            commands.entity(entity).despawn();
        }
    }
    for at in &wanted {
        let Some(centre) = layout.centres.get(&at.cell) else {
            continue;
        };
        if have.contains(&at) {
            continue;
        }
        let name = Name::new(format!("{} at {}", at.key, at.cell));
        // A click on it is a click on its position.
        let spot = (Spot(at.cell.clone()), Pickable::default());
        match &kit.tints[&at.key] {
            TintKit::Laid { piece, outline } => {
                let kind = kit.piece(piece);
                let rest = kind.material.clone().unwrap_or_default();
                commands.spawn((
                    name,
                    Mesh3d(kind.mesh.clone()),
                    MeshMaterial3d(rest),
                    kit.set_down(piece, "", *centre, (&at.cell, 0), kit.raised(&at.cell)),
                    Cell {
                        id: at.cell.clone(),
                    },
                    outline.clone(),
                    at.clone(),
                    spot,
                    ChildOf(root),
                ));
            }
            TintKit::Stamp { mesh, material } => {
                commands.spawn((
                    name,
                    Mesh3d(mesh.clone()),
                    MeshMaterial3d(material.clone()),
                    Transform::from_translation(*centre + Vec3::Y * (kit.surface + 0.00012)),
                    at.clone(),
                    spot,
                    ChildOf(root),
                ));
            }
        }
    }

    let Some(stock) = &kit.stock else { return };
    let counts = table.state.state.view_counts(&stock.counts);
    let turn = watch
        .turn
        .as_ref()
        .filter(|t| t.stage == Stage::Choosing || !t.made.is_empty());
    // What the move being built takes from the stock: the piece in hand (by the choice taken
    // up), and what it has placed, where.
    let choosing = turn.filter(|t| t.stage == Stage::Choosing);
    let takes: HashMap<&str, Vec<Gesture>> = stock
        .slots
        .iter()
        .map(|(kind, _)| {
            let takes = choosing
                .map(|t| tints::takes(&t.options, &t.gestures, kind))
                .unwrap_or_default();
            (kind.as_str(), takes)
        })
        .collect();
    let taken: Option<&str> = choosing.and_then(Turn::taken).and_then(|choices| {
        takes
            .iter()
            .find(|(_, t)| choices.iter().any(|c| t.contains(c)))
            .map(|(kind, _)| *kind)
    });
    let placed: Vec<(String, String)> = turn
        .map(|t| {
            t.placements()
                .filter_map(|(cell, kind)| {
                    let kind = kind.filter(|k| takes.contains_key(k))?;
                    Some((cell.to_string(), kind.to_string()))
                })
                .collect()
        })
        .unwrap_or_default();
    // Where the piece in hand would go, see-through on the position under the pointer, if it
    // may go there.
    for entity in &ghosts {
        commands.entity(entity).despawn();
    }
    if let (Some(kind), Some(turn), Some(cell)) = (taken, choosing, hovering.0.as_deref())
        && turn.targets().contains(cell)
        && let Some(centre) = layout.centres.get(cell)
    {
        let piece = kit.piece(kind);
        commands.spawn((
            Name::new(format!("{kind} would go on {cell}")),
            TileGhost,
            Mesh3d(piece.mesh.clone()),
            MeshMaterial3d(
                piece
                    .ghost
                    .clone()
                    .or_else(|| piece.material.clone())
                    .unwrap_or_default(),
            ),
            kit.set_down(kind, "", *centre, (cell, 0), kit.floor(&marks, cell)),
            ChildOf(root),
        ));
    }
    let shown = |kind: &str| {
        let out =
            placed.iter().filter(|(_, k)| k == kind).count() + usize::from(taken == Some(kind));
        (counts.get(kind).copied().unwrap_or(0) as usize).saturating_sub(out)
    };
    // The stock as it stands, laid again: a piece of a kind the player may take now is taken
    // up by a click.
    for entity in &stocked {
        commands.entity(entity).despawn();
    }
    let rest_at = |kind: &str, index: usize, at: Vec2| {
        let mut put = kit.set_down(kind, "", Vec3::new(at.x, 0.0, at.y), (kind, index), 0.0);
        put.translation.y -= kit.surface;
        put
    };
    for (kind, slots) in &stock.slots {
        let count = shown(kind).min(slots.len());
        let piece = kit.piece(kind);
        let material = piece.material.clone().unwrap_or_default();
        for (index, at) in slots.iter().enumerate().take(count) {
            let mut spawned = commands.spawn((
                Name::new(format!("{kind} in the stock")),
                Mesh3d(piece.mesh.clone()),
                MeshMaterial3d(material.clone()),
                rest_at(kind, index, *at),
                InStock {
                    kind: kind.clone(),
                    index,
                },
                ChildOf(root),
            ));
            if !takes[kind.as_str()].is_empty() {
                spawned.insert((
                    Pickable::default(),
                    TakeToPlace(takes[kind.as_str()].clone()),
                    Source,
                ));
            }
        }
    }

    // The piece in hand: lifted over its place in the stock, bobbing, until it is placed; then
    // carried from there (or, chosen on the panel, from that place) to where it goes.
    let put_at = |kind: &str, cell: &str| {
        let centre = layout.centres.get(cell)?;
        Some(kit.set_down(kind, "", *centre, (cell, 0), kit.floor(&marks, cell)))
    };
    let mut kept = false;
    for (entity, hand) in &in_hand {
        let goes = placed.iter().find(|(_, k)| *k == hand.kind);
        match (goes, &hand.cell) {
            (Some((cell, _)), Some(at)) if cell == at && !kept => kept = true,
            (Some((cell, kind)), None) if !kept => {
                let Some(to) = put_at(kind, cell) else {
                    commands.entity(entity).despawn();
                    continue;
                };
                commands
                    .entity(entity)
                    .remove::<(Source, Pickable, TakeToPlace)>()
                    .insert((
                        FromStock {
                            kind: kind.clone(),
                            cell: Some(cell.clone()),
                        },
                        Rest(to),
                        Carry::Put(to),
                    ));
                kept = true;
            }
            (None, None) if taken == Some(hand.kind.as_str()) && !kept => {
                // A click on it puts it back, as one on its column does.
                commands
                    .entity(entity)
                    .insert(TakeToPlace(takes[hand.kind.as_str()].clone()));
                kept = true;
            }
            _ => commands.entity(entity).despawn(),
        }
    }
    if kept {
        return;
    }
    // Where the next piece of a kind lies in the stock: the first place left empty (or the
    // last, where it has more than places).
    let next_in = |kind: &str| {
        let slots = &stock.slots.iter().find(|(k, _)| k == kind)?.1;
        let index = shown(kind).min(slots.len().checked_sub(1)?);
        Some(rest_at(kind, index, slots[index]))
    };
    if let Some((cell, kind)) = placed.first() {
        if let (Some(from), Some(to)) = (next_in(kind), put_at(kind, cell)) {
            let piece = kit.piece(kind);
            commands.spawn((
                Name::new(format!("{kind} put down")),
                FromStock {
                    kind: kind.clone(),
                    cell: Some(cell.clone()),
                },
                Mesh3d(piece.mesh.clone()),
                MeshMaterial3d(piece.material.clone().unwrap_or_default()),
                from,
                Rest(from),
                Carry::Put(to),
                ChildOf(root),
            ));
        }
    } else if let Some(kind) = taken
        && let Some(from) = next_in(kind)
    {
        let piece = kit.piece(kind);
        commands.spawn((
            Name::new(format!("{kind} in hand")),
            FromStock {
                kind: kind.to_string(),
                cell: None,
            },
            Mesh3d(piece.mesh.clone()),
            MeshMaterial3d(piece.material.clone().unwrap_or_default()),
            from,
            Rest(from),
            Carry::Held {
                lift: LIFT * kit.scale,
                scale: kit.scale,
            },
            (
                Source,
                Pickable::default(),
                TakeToPlace(takes[kind].clone()),
            ),
            ChildOf(root),
        ));
    }
}

/// The walls the position has, each a fence on the side its two squares share (one that has
/// just appeared drops in, but one the player put there); and the move being built's: a fence
/// taken from the bowl waits over it, and once a side is chosen it is carried there and set
/// down. Where it may go is not lit: the see-through fence on the side aimed at shows it.
/// The fences `show_fences` keeps: the position's walls and the fence in hand.
type FenceParts<'w, 's> = (
    Query<'w, 's, (Entity, &'static WallAt)>,
    Query<'w, 's, (Entity, &'static HeldFence)>,
);

fn show_fences(
    mut commands: Commands,
    watch: Res<WatchStatus>,
    roots: Query<(Entity, &Kit), With<BoardRoot>>,
    (walls, held): FenceParts,
    mut room: Local<String>,
) {
    let (Some(table), Ok((root, kit))) = (&watch.table, roots.single()) else {
        return;
    };
    let Some(fence) = kit.fences.as_ref() else {
        return;
    };
    let layout = &kit.layout;
    let turn = watch.turn.as_ref();
    // A game just opened shows its walls as they stand, without dropping each in.
    let opened = *room != table.room_code;
    if opened {
        room.clone_from(&table.room_code);
    }

    // The move being built's fence: chosen (where it goes), or taken and waiting.
    let chosen: Option<(String, Transform)> = turn.and_then(|t| {
        t.made.iter().find_map(|s| {
            let cell = s.to.as_deref().or(s.from.as_deref())?;
            s.gestures
                .iter()
                .find_map(|g| kit.fence_on(layout, cell, &g.value))
        })
    });
    let taken = turn.and_then(Turn::taken);
    let mut kept = false;
    for (entity, h) in &held {
        match (&chosen, &h.0) {
            (Some((key, _)), Some(k)) if k == key => kept = true,
            // Put down: from over the bowl, carried to the side chosen.
            (Some((key, to)), None) if !kept => {
                commands
                    .entity(entity)
                    .remove::<(Source, Pickable, TakeUp)>()
                    .insert((HeldFence(Some(key.clone())), Rest(*to), Carry::Put(*to)));
                kept = true;
            }
            (None, None) if taken.is_some() && !kept => kept = true,
            _ => {
                commands.entity(entity).despawn();
            }
        }
    }
    let waiting = Transform::from_translation(fence.over + Vec3::Y * 0.012 * kit.scale)
        .with_scale(Vec3::splat(kit.scale));
    if !kept {
        let looks = (
            Mesh3d(fence.mesh.clone()),
            MeshMaterial3d(fence.material.clone()),
            ChildOf(root),
        );
        match (&chosen, &taken) {
            // Chosen with nothing in hand (the panel's button): from the bowl.
            (Some((key, to)), _) => {
                commands.spawn((
                    Name::new("Fence put down"),
                    HeldFence(Some(key.clone())),
                    looks,
                    waiting,
                    Rest(waiting),
                    Carry::Put(*to),
                ));
            }
            // Taken: lifted over the bowl, as a stone taken from one is.
            (None, Some(_)) => {
                commands.spawn((
                    Name::new("Fence in hand"),
                    HeldFence(None),
                    looks,
                    waiting,
                    Rest(waiting),
                    Carry::Held {
                        lift: LIFT * kit.scale,
                        scale: kit.scale,
                    },
                    // A click on it puts it back, as one on the bowl does.
                    (Source, Pickable::default(), TakeUp(fence.take.clone())),
                ));
            }
            _ => {}
        }
    }

    // The position's walls.
    let wanted: Vec<(String, Transform)> = table
        .state
        .state
        .walls()
        .iter()
        .filter_map(|(a, b)| Some((crate::fences::key(a, b), kit.fence_between(layout, a, b)?)))
        .collect();
    let mut have: Vec<&str> = Vec::new();
    for (entity, wall) in &walls {
        if wanted.iter().any(|(k, _)| *k == wall.0) {
            have.push(&wall.0);
        } else {
            commands.entity(entity).despawn();
        }
    }
    for (key, at) in wanted {
        if have.contains(&key.as_str()) {
            continue;
        }
        // The player's own, just played, is where they put it already.
        let theirs = chosen.as_ref().is_some_and(|(k, _)| *k == key);
        let mut wall = commands.spawn((
            Name::new(format!("Fence {key}")),
            WallAt(key),
            Mesh3d(fence.mesh.clone()),
            MeshMaterial3d(fence.material.clone()),
            ChildOf(root),
        ));
        if theirs || opened {
            wall.insert((at, Rest(at)));
        } else {
            let mut high = at;
            high.translation.y += DROP_HEIGHT;
            wall.insert((
                high,
                Dropping {
                    timer: Timer::new(DROP_TIME, TimerMode::Once),
                    to: at.translation.y,
                },
            ));
        }
    }
}

/// How near a side the pointer must come for the fence taken to be aimed at it, against the
/// distance between neighbours.
const AIM_REACH: f32 = 0.7;

/// While a fence is taken up: which side it would go on (`play::SideAim`) — the one the
/// pointer is nearest, when it is near one, or the one the wheel turned to — shown by a
/// see-through fence there.
fn fence_aim(
    watch: Res<WatchStatus>,
    roots: Query<&Kit, With<BoardRoot>>,
    pointer: Res<PointerOnBoard>,
    mut aim: ResMut<SideAim>,
    mut ghosts: Query<(&mut Transform, &mut Visibility), With<FenceGhost>>,
) {
    let places: Vec<(Gesture, Transform)> = (|| {
        watch.table.as_ref()?;
        let turn = watch.turn.as_ref()?;
        let kit = roots.single().ok()?;
        let taken = turn.taken()?;
        let cell = turn.gestures.iter().rev().find(|g| g.is_pos())?;
        let layout = &kit.layout;
        Some(
            taken
                .into_iter()
                .filter_map(|g| Some((g.clone(), kit.fence_on(layout, &cell.value, &g.value)?.1)))
                .collect(),
        )
    })()
    .unwrap_or_default();
    if places.is_empty() {
        if *aim != SideAim::default() {
            *aim = SideAim::default();
        }
        for (_, mut vis) in &mut ghosts {
            vis.set_if_neq(Visibility::Hidden);
        }
        return;
    }
    let kit = roots.single().expect("a board");
    // The pointer near a side aims at it; away from them all, it leaves what the wheel chose.
    if pointer.is_changed()
        && let Some((hit, eye)) = pointer.0
    {
        let at = crate::hand::on_surface(hit, eye, kit.surface);
        let reach = AIM_REACH * PITCH * kit.scale;
        let nearest = places
            .iter()
            .map(|(g, t)| (g, t.translation.xz().distance(at.xz())))
            .filter(|(_, d)| *d < reach)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(g, _)| g.clone());
        match nearest {
            Some(g) => {
                let wanted = SideAim {
                    choice: Some(g),
                    by_wheel: false,
                };
                if *aim != wanted {
                    *aim = wanted;
                }
            }
            None if !aim.by_wheel && aim.choice.is_some() => *aim = SideAim::default(),
            None => {}
        }
    }
    let aimed = aim
        .choice
        .as_ref()
        .and_then(|c| places.iter().find(|(g, _)| g == c));
    if aimed.is_none() && aim.choice.is_some() {
        *aim = SideAim::default();
    }
    for (mut t, mut vis) in &mut ghosts {
        match aimed {
            Some((_, at)) => {
                if *t != *at {
                    *t = *at;
                }
                vis.set_if_neq(Visibility::Inherited);
            }
            None => {
                vis.set_if_neq(Visibility::Hidden);
            }
        }
    }
}

/// Builds the board's wooden materials again in the wood just chosen.
fn change_wood(
    wood: Res<BoardWood>,
    server: Res<AssetServer>,
    kits: Query<&Kit>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    for kit in &kits {
        for (handle, spec) in &kit.woodwork {
            if let Some(mut m) = materials.get_mut(handle) {
                *m = spec.on_board(wood.0).build(&server);
            }
        }
    }
}

/// The kit a piece was made with: its board's, found from the piece up (a board laid for a
/// card's picture has one too), or else the watched board's.
#[derive(SystemParam)]
struct KitOf<'w, 's> {
    kits: Query<'w, 's, &'static Kit>,
    watched: Query<'w, 's, &'static Kit, With<BoardRoot>>,
    parents: Query<'w, 's, &'static ChildOf>,
}

impl KitOf<'_, '_> {
    fn of(&self, piece: Entity) -> Option<&Kit> {
        self.parents
            .iter_ancestors(piece)
            .find_map(|up| self.kits.get(up).ok())
            .or_else(|| self.watched.single().ok())
    }
}

/// Dresses each piece of two sides, wherever it was made and whatever it was given: a piece is
/// made, like any other, as its upper half in its color word's material (or the see-through
/// one), and here that half is given the material of the side its color has up, and a child the
/// lower half in the other's. Again whenever its material is changed (a piece the move takes
/// made see-through, a piece turned over given its new color's).
#[allow(clippy::type_complexity)]
fn dress_sides(
    mut commands: Commands,
    kits: KitOf,
    pieces: Query<
        (
            Entity,
            &Mesh3d,
            &MeshMaterial3d<StandardMaterial>,
            Has<Pickable>,
            Option<&Sides>,
        ),
        (Changed<MeshMaterial3d<StandardMaterial>>, Without<OfRoom>),
    >,
) {
    for (entity, mesh, material, pickable, dressed) in &pieces {
        let Some(kit) = kits.of(entity) else {
            continue;
        };
        let sided = kit.pieces.values().filter(|k| k.sides.is_some());
        let Some(sides) = sided
            .into_iter()
            .find(|k| k.mesh == mesh.0)
            .and_then(|k| k.sides.as_ref())
        else {
            continue;
        };
        // Given one of its sides' own: dressed already.
        let Some((color, see_through)) = kit.dress.get(&material.0.id()) else {
            continue;
        };
        let turned = sides.turned.get(color).copied().unwrap_or(false);
        let parts = if *see_through {
            &sides.ghost
        } else {
            &sides.solid
        };
        let (upper, lower) = crate::sides::halves(parts, turned);
        commands.entity(entity).insert(MeshMaterial3d(upper));
        match dressed {
            Some(dressed) => {
                commands
                    .entity(dressed.under)
                    .try_insert(MeshMaterial3d(lower));
            }
            None => {
                let mut under = commands.spawn((
                    Name::new("lower half"),
                    Mesh3d(sides.under.clone()),
                    MeshMaterial3d(lower),
                    Transform::default(),
                    ChildOf(entity),
                ));
                // Picked as the piece is: a click on it bubbles up to the piece.
                if pickable {
                    under.insert(Pickable::default());
                }
                let under = under.id();
                commands.entity(entity).insert(Sides { under });
            }
        }
    }
}

/// Dresses each piece whose model has more parts than one, wherever it was made: a piece is
/// made, like any other, as its model's first part, and here it is given a child for each of
/// its other parts, in the material the piece's look gives that part, or its seat's look, or
/// else the piece's own; see-through when the piece is. Again whenever the piece's material is
/// changed (made see-through, or solid again, or another seat's).
#[allow(clippy::type_complexity)]
fn dress_parts(
    mut commands: Commands,
    kits: KitOf,
    pieces: Query<
        (
            Entity,
            &Mesh3d,
            &MeshMaterial3d<StandardMaterial>,
            Has<Pickable>,
            Option<&Parts>,
            Option<&PieceAt>,
            Option<&OfKind>,
        ),
        (Changed<MeshMaterial3d<StandardMaterial>>, Without<OfRoom>),
    >,
) {
    for (entity, mesh, material, pickable, dressed, at, of_kind) in &pieces {
        let Some(kit) = kits.of(entity) else {
            continue;
        };
        // By its kind where it says: several kinds may be of one model, their parts after
        // the first of other materials. By its mesh otherwise (one beside the board).
        let said = at
            .map(|at| at.piece.piece.as_str())
            .or(of_kind.map(|kind| kind.0.as_str()))
            .and_then(|id| kit.pieces.get(id))
            .filter(|k| k.mesh == mesh.0);
        let kind = match said {
            Some(own) => Some(own).filter(|k| !k.parts.is_empty()),
            None => kit
                .pieces
                .values()
                .find(|k| !k.parts.is_empty() && k.mesh == mesh.0),
        };
        let Some(kind) = kind else {
            continue;
        };
        let seat = kit.dress.get(&material.0.id());
        let pick = |part: &PartKit| MeshMaterial3d(part.material(&material.0, seat));
        match dressed {
            Some(Parts(children)) => {
                for (child, part) in children.iter().zip(&kind.parts) {
                    commands.entity(*child).try_insert(pick(part));
                }
            }
            None => {
                let children = kind
                    .parts
                    .iter()
                    .map(|part| {
                        let mut child = commands.spawn((
                            Name::new("part"),
                            Mesh3d(part.mesh.clone()),
                            pick(part),
                            Transform::default(),
                            ChildOf(entity),
                        ));
                        // Picked as the piece is: a click on it bubbles up to the piece.
                        if pickable {
                            child.insert(Pickable::default());
                        }
                        child.id()
                    })
                    .collect();
                commands.entity(entity).insert(Parts(children));
            }
        }
    }
}

/// How long a move's moment waits for its piece to be dressed (`rig.rs`): a piece put down by
/// the move is made in the frame it is shown, and dressed after.
const MOMENT_WAIT: f32 = 1.5;

/// Plays the moments of each selection shown (`Table::played`, `rig::moments`) on the table's
/// rigged pieces: a move's, a placement's, or an action the look names. Says once, when a game is
/// opened, of a moment its look names that is no action of the game.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn play_moments(
    mut commands: Commands,
    watch: Res<WatchStatus>,
    time: Res<Time>,
    rigs: Res<Rigs>,
    appearances: Res<Appearances>,
    graphics: Option<Res<crate::graphics::Graphics>>,
    kits: Query<&Kit, With<BoardRoot>>,
    (mut seen, mut pending, mut checked): (
        Local<Option<(String, u64)>>,
        Local<Option<(crate::net::api::Played, f32)>>,
        Local<Option<String>>,
    ),
    pieces: Query<
        (Entity, &PieceAt, &Mesh3d),
        (
            With<rig::Dressed>,
            Without<Ghost>,
            Without<Taken>,
            Without<Rising>,
        ),
    >,
) {
    let Some(table) = &watch.table else {
        *pending = None;
        return;
    };
    if checked.as_deref() != Some(table.room_code.as_str()) {
        *checked = Some(table.room_code.clone());
        for p in unknown_moments(appearances.for_game(&table.info.id), &table.info.actions) {
            warn!("{}: {p}", table.info.id);
        }
    }
    if let Some((seq, played)) = &table.played {
        let now = (table.room_code.clone(), *seq);
        if seen.as_ref() != Some(&now) {
            *seen = Some(now);
            *pending = Some((played.clone(), MOMENT_WAIT));
        }
    }
    if graphics.is_some_and(|g| g.still_pieces) {
        *pending = None;
    }
    let Some((played, left)) = pending.as_mut() else {
        return;
    };
    let found: Vec<(Entity, &PieceAt, &Mesh3d)> = pieces.iter().collect();
    let on_board: Vec<rig::OnBoard> = found
        .iter()
        .map(|(_, at, _)| rig::OnBoard {
            cell: &at.cell,
            kind: &at.piece.piece,
            color: &at.piece.color,
            layer: at.layer,
        })
        .collect();
    // A piece that rose out of a portal by the action played its `rises` as it did.
    let rose = |i: usize| {
        kits.single().is_ok_and(|kit| {
            kit.piece(&found[i].1.piece.piece)
                .rises
                .contains(&played.action)
        })
    };
    let chosen = rig::moments(played, &on_board, |i, m| {
        rigs.has_moment(found[i].2.id(), m) && !((m == rig::ARRIVES || m == rig::MOVES) && rose(i))
    });
    if chosen.is_empty() {
        *left -= time.delta_secs();
        if *left <= 0.0 {
            *pending = None;
        }
        return;
    }
    for (i, moment) in chosen {
        commands.entity(found[i].0).insert(rig::Play(moment));
    }
    *pending = None;
}

/// Whether the move just played is what brought up a piece new on the board, by one of the
/// actions its look says it `rises` by: a move that put it there; or one that names no position
/// at all, for a piece called for earlier that comes only as something else is settled (the last
/// of the other seats has answered), wherever it comes and whoever's it is: the move's color is
/// then the seat's that answered.
fn called_up(rises: &[String], played: &crate::net::api::Played, at: &PieceAt) -> bool {
    let nowhere = played.to.is_empty()
        && played.from.is_empty()
        && played.aim.is_empty()
        && played.path.is_empty();
    let its_own = played.color.is_empty() || played.color == at.piece.color;
    rises.contains(&played.action)
        && (played.piece.is_empty() || played.piece == at.piece.piece)
        && (nowhere || (played.to == at.cell && its_own))
}

/// The moments a look names that are no action of its game, nor one of the client's own: each
/// said as what is wrong with it.
fn unknown_moments(
    look: Option<&Appearance>,
    actions: &[crate::net::api::ActionDef],
) -> Vec<String> {
    let Some(look) = look else {
        return Vec::new();
    };
    look.pieces
        .iter()
        .flat_map(|(id, piece)| piece.clips.keys().map(move |m| (id, m)))
        .filter(|(_, m)| {
            !rig::OWN_MOMENTS.contains(&m.as_str()) && !actions.iter().any(|a| a.id == **m)
        })
        .map(|(id, m)| format!("piece {id}: a moment {m}, which is no action of the game"))
        .chain(look.pieces.iter().flat_map(|(id, piece)| {
            piece
                .rises
                .iter()
                .filter(|a| !actions.iter().any(|d| d.id == **a))
                .map(move |a| format!("piece {id}: rises by {a}, which is no action of the game"))
        }))
        .collect()
}

/// A rigged piece carried off to a tray plays its `taken` moment.
#[allow(clippy::type_complexity)]
fn taken_moments(
    mut commands: Commands,
    rigs: Res<Rigs>,
    graphics: Option<Res<crate::graphics::Graphics>>,
    pieces: Query<(Entity, &Mesh3d), (Added<InTray>, With<rig::Dressed>)>,
) {
    if graphics.is_some_and(|g| g.still_pieces) {
        return;
    }
    for (entity, mesh) in &pieces {
        if rigs.has_moment(mesh.id(), rig::TAKEN) {
            commands.entity(entity).insert(rig::Play(rig::TAKEN.into()));
        }
    }
}

/// Which of the table's rigged pieces stand moving (`rig::Stand`): the nearest the camera
/// (`rig::MOST_STANDING`) of those that may (`may_stand`): on the board and on top of their
/// stack, or waiting in a seat's supply; none while *Still pieces* is on. The rest hold their
/// rest pose. **Only a table's pieces are chosen among**: those on the board or in a supply. A
/// rigged piece drawn by anything else keeps what its maker told it: the showcase stands its
/// own, and a tray's or a warm board's is told nothing and holds its rest pose.
#[allow(clippy::type_complexity)]
fn choose_standing(
    mut commands: Commands,
    watch: Res<WatchStatus>,
    graphics: Option<Res<crate::graphics::Graphics>>,
    kits: Query<&Kit, With<BoardRoot>>,
    cameras: Query<&GlobalTransform, With<crate::camera::OrbitCamera>>,
    pieces: Query<
        (
            Entity,
            Option<&PieceAt>,
            Has<InSupply>,
            &GlobalTransform,
            Has<Ghost>,
            Has<Taken>,
            Option<&rig::Stand>,
        ),
        (With<rig::Dressed>, Or<(With<PieceAt>, With<InSupply>)>),
    >,
) {
    let still = graphics.is_some_and(|g| g.still_pieces);
    let crowded = kits.single().is_ok_and(|k| k.crowd.is_some());
    let cells = watch.table.as_ref().map(|t| &t.state.state.cells);
    let on_top = |at: &PieceAt| {
        crowded
            || cells
                .and_then(|c| c.get(&at.cell))
                .is_none_or(|stack| at.layer + 1 >= stack.len())
    };
    let eye = cameras.iter().next().map(GlobalTransform::translation);
    let may: Vec<Option<f32>> = pieces
        .iter()
        .map(|(_, at, supply, t, ghost, taken, _)| {
            may_stand(at.map(on_top), supply, ghost, taken)
                .then(|| eye.map_or(0.0, |eye| eye.distance_squared(t.translation())))
        })
        .collect();
    let wants = rig::who_stands(&may, still);
    for ((entity, .., stand), want) in pieces.iter().zip(wants) {
        if stand.map(|s| s.0) != Some(want) {
            commands.entity(entity).insert(rig::Stand(want));
        }
    }
}

/// Whether a rigged piece may stand moving: one on the board on top of its stack (`on_board`:
/// whether it is on top, if it is on the board), or one waiting in a seat's supply; never a
/// ghost, nor one taken. Anything else that draws its model (a tray's, a warm board's) holds its
/// rest pose.
fn may_stand(on_board: Option<bool>, in_supply: bool, ghost: bool, taken: bool) -> bool {
    !ghost && !taken && on_board.unwrap_or(in_supply)
}

/// Turns each piece turning over (`Flipping`), and lays it where it lies once it is done, with
/// the soft sound of a piece set down, and, if it has a skeleton with a clip for it, its `turns`
/// (#177): a moment given while it turns plays as it goes over, the skeleton turning with it.
fn flip_pieces(
    mut commands: Commands,
    time: Res<Time>,
    rigs: Res<Rigs>,
    graphics: Option<Res<crate::graphics::Graphics>>,
    mut pieces: Query<(Entity, &mut Flipping, &mut Transform, Option<&Mesh3d>)>,
    mut cues: MessageWriter<Cue>,
) {
    let still = graphics.is_some_and(|g| g.still_pieces);
    for (entity, mut flip, mut t, mesh) in &mut pieces {
        flip.secs += time.delta_secs();
        let (at, done) =
            crate::sides::flip_pose(flip.rest, flip.axis, flip.lift, flip.delay, flip.secs);
        *t = at;
        if done {
            cues.write(Cue::Capture);
            commands
                .entity(entity)
                .remove::<Flipping>()
                .insert(Rest(flip.rest));
            if !still && mesh.is_some_and(|m| rigs.has_moment(m.id(), rig::TURNS)) {
                commands.entity(entity).insert(rig::Play(rig::TURNS.into()));
            }
        }
    }
}

/// Moves each piece passing by portal (`Passing`) as its passage says, and lays it where it lies
/// once it is done, or at once, with the portals it opened gone, when another move has been
/// played since it began.
fn pass_pieces(
    mut commands: Commands,
    time: Res<Time>,
    watch: Res<WatchStatus>,
    mut pieces: Query<(Entity, &mut Passing, &mut Transform, &mut Visibility)>,
    portals: Query<(Entity, &PassagePortal)>,
) {
    let seq = watch.table.as_ref().map(|t| t.state.move_seq);
    for (entity, portal) in &portals {
        if Some(portal.0) != seq {
            commands.entity(entity).despawn();
        }
    }
    for (entity, mut passing, mut t, mut visibility) in &mut pieces {
        passing.secs += time.delta_secs();
        let stage = if Some(passing.seq) == seq {
            passing.passage.stage(passing.secs)
        } else {
            portal::Stage::Done
        };
        if stage == portal::Stage::Done {
            *t = passing.rest;
            visibility.set_if_neq(Visibility::Inherited);
            commands
                .entity(entity)
                .remove::<Passing>()
                .insert(Rest(passing.rest));
            continue;
        }
        let (at, seen) = portal::pose(
            stage,
            passing.first,
            passing.rest,
            passing.depth,
            DROP_HEIGHT,
        );
        *t = at;
        visibility.set_if_neq(if seen {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
    }
}

/// Raises each piece rising out of a portal, or in a scene of its own (`Rising`) as its
/// emergence says, playing its `rises` as it starts up, with a portal's sound (`Cue::Rise`; a sea has its own), and
/// lays it where it lies once it is done, or at once when another move has been played since it
/// began.
#[allow(clippy::type_complexity)]
fn rise_pieces(
    mut commands: Commands,
    time: Res<Time>,
    watch: Res<WatchStatus>,
    rigs: Res<Rigs>,
    graphics: Option<Res<crate::graphics::Graphics>>,
    mut pieces: Query<(
        Entity,
        &mut Rising,
        &mut Transform,
        &mut Visibility,
        &Mesh3d,
    )>,
    mut cues: MessageWriter<crate::sounds::Cue>,
) {
    let seq = watch.table.as_ref().map(|t| t.state.move_seq);
    let still = graphics.is_some_and(|g| g.still_pieces);
    for (entity, mut rising, mut t, mut visibility, mesh) in &mut pieces {
        rising.secs += time.delta_secs();
        let stage = if Some(rising.seq) == seq {
            rising.emergence.stage(rising.secs)
        } else {
            portal::Stage::Done
        };
        if stage == portal::Stage::Done {
            *t = rising.rest;
            visibility.set_if_neq(Visibility::Inherited);
            commands
                .entity(entity)
                .remove::<Rising>()
                .insert(Rest(rising.rest));
            continue;
        }
        if matches!(stage, portal::Stage::Rising(_)) && !rising.started {
            rising.started = true;
            if !rising.awakens {
                cues.write(crate::sounds::Cue::Rise);
            }
            if !still && rigs.has_moment(mesh.id(), rig::RISES) {
                commands.entity(entity).insert(rig::Play(rig::RISES.into()));
            }
        }
        let (at, seen) = portal::pose(stage, rising.rest, rising.rest, rising.depth, 0.0);
        *t = at;
        visibility.set_if_neq(if seen {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
    }
}

/// When a piece starts rising out of a portal, the pieces of its color where it rises that have
/// a `calls` clip play it, calling it up: only the one on a badge's piece there (a gate's
/// keeper), if one of them is.
#[allow(clippy::type_complexity)]
fn call_moments(
    mut commands: Commands,
    rigs: Res<Rigs>,
    graphics: Option<Res<crate::graphics::Graphics>>,
    risen: Query<&PieceAt, Added<Rising>>,
    pieces: Query<
        (Entity, &PieceAt, &Mesh3d),
        (
            With<rig::Dressed>,
            Without<Ghost>,
            Without<Taken>,
            Without<Rising>,
        ),
    >,
) {
    if graphics.is_some_and(|g| g.still_pieces) {
        return;
    }
    for rising in &risen {
        let callers: Vec<(Entity, bool)> = pieces
            .iter()
            .filter(|(_, at, mesh)| {
                at.cell == rising.cell
                    && at.piece.color == rising.piece.color
                    && rigs.has_moment(mesh.id(), rig::CALLS)
            })
            .map(|(e, at, _)| (e, at.on_badge))
            .collect();
        let keeper = callers.iter().any(|(_, on)| *on);
        for (entity, on_badge) in callers {
            if on_badge || !keeper {
                commands.entity(entity).insert(rig::Play(rig::CALLS.into()));
            }
        }
    }
}

fn drop_pieces(
    mut commands: Commands,
    time: Res<Time>,
    mut pieces: Query<(Entity, &mut Dropping, &mut Transform)>,
) {
    for (entity, mut drop, mut t) in &mut pieces {
        drop.timer.tick(time.delta());
        let f = drop.timer.fraction();
        // Falls faster and faster, as a dropped stone does.
        t.translation.y = drop.to + DROP_HEIGHT * (1.0 - f * f);
        if drop.timer.is_finished() {
            t.translation.y = drop.to;
            commands
                .entity(entity)
                .remove::<Dropping>()
                .insert(Rest(*t));
        }
    }
}

/// Keeps a warm board (`warm.rs`) in the scene, so that a board opened draws its wood and its
/// pieces in the first frame it is seen.
pub struct WarmBoardsPlugin;

impl Plugin for WarmBoardsPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, warm_boards.run_if(crate::front::scene_wanted));
    }
}

/// Puts a warm board in the scene, if none is yet, once the client is between games: a board's
/// wood, what each look makes its board of (`board_materials`: a slab of stone, its cells, and
/// its picture on the picture's mesh), and each kind of piece of every look and of the
/// standard one, made as a board makes them (`Tools`), each model's parts in each material a
/// seat's pieces of it are. Not while a
/// game is open or about to be at start-up, whose own pipelines would wait behind these; it is
/// done when the player leaves it. Nor before the sky's light has loaded, which every pipeline
/// is made again for. See-through pieces and the highlight are left to be made when first
/// shown.
fn warm_boards(
    mut commands: Commands,
    mut drawing: Drawing,
    watch: Res<WatchStatus>,
    on_start: Option<Res<crate::game_panel::WatchOnStart>>,
    skies: Query<&EnvironmentMapLight, With<Camera3d>>,
    images: Res<Assets<Image>>,
    warm: Query<&Warm>,
) {
    let lit = |sky: &EnvironmentMapLight| {
        images.contains(&sky.diffuse_map) && images.contains(&sky.specular_map)
    };
    if warm::has(&warm, Warm::Boards)
        || watch.target.is_some()
        || on_start.is_some_and(|s| s.is_pending())
        || !skies.iter().any(lit)
    {
        return;
    }
    let Drawing {
        meshes,
        materials,
        toons,
        rigs,
        outlines,
        server,
        appearances,
        wood,
        ..
    } = &mut drawing;
    let mut drawn: Vec<(Handle<Mesh>, Handle<StandardMaterial>)> = Vec::new();
    // The board: its top, sides, cells and lines are all on meshes alike, whatever they are
    // made of.
    let outline = slab::grown(&slab::hull(&[Vec2::ZERO, Vec2::X, Vec2::Y]), 0.1, 6);
    let rim = Rim {
        height: BOARD_HEIGHT,
        radius: RIM_RADIUS,
        steps: 5,
    };
    let top = meshes.add(look::world_uvs(slab::top(&outline, &rim), Vec3::ZERO));
    for look in std::iter::once(None).chain(appearances.0.iter().map(Some)) {
        let mut tools = Tools {
            server,
            meshes,
            materials,
            toons,
            rigs,
            outlines,
            look,
            wood: wood.0,
            woodwork: Vec::new(),
        };
        if look.is_none() {
            drawn.push((top.clone(), tools.material(&look::board())));
        }
        // What the look makes the board of: a slab of stone, its cells, a picture.
        if let Some(look) = look {
            for spec in board_materials(look) {
                drawn.push((top.clone(), tools.material(&spec)));
            }
            let picture = look.board.areas().and_then(|areas| {
                let spec = look.materials.get(&areas.picture)?;
                Some((areas::picture(&Canvas::of(areas), 0.0), spec.clone()))
            });
            if let Some((mesh, spec)) = picture {
                drawn.push((tools.meshes.add(mesh), tools.material(&spec)));
            }
        }
        let seats: Vec<Handle<StandardMaterial>> = std::iter::once("")
            .chain(
                look.into_iter()
                    .flat_map(|l| l.seats.keys().map(String::as_str)),
            )
            .enumerate()
            .map(|(seat, color)| {
                let spec = tools.piece_material(color, seat as u32 + 1);
                tools.material(&spec)
            })
            .collect();
        let kits: Vec<PieceKit> = std::iter::once(None)
            .chain(look.into_iter().flat_map(|l| l.pieces.values().map(Some)))
            .map(|piece| tools.piece_kit(piece))
            .collect();
        for kit in kits {
            if let Some(sides) = &kit.sides {
                for material in &sides.solid {
                    drawn.push((kit.mesh.clone(), material.clone()));
                    drawn.push((sides.under.clone(), material.clone()));
                }
                continue;
            }
            let own = kit.material.clone().map(|m| vec![m]);
            for material in own.unwrap_or_else(|| seats.clone()) {
                for part in &kit.parts {
                    let made = part.own.iter().chain(part.seats.values());
                    drawn.extend(made.map(|m| (part.mesh.clone(), m.solid.clone())));
                    drawn.push((part.mesh.clone(), material.clone()));
                }
                // A wood of another game's seat is never put on a model without the coordinates
                // its relief is read from, and a pipeline for the two would not compile.
                let wooden = materials
                    .get(&material)
                    .is_some_and(|m| m.normal_map_channel == bevy::mesh::UvChannel::Uv1);
                if kit.second_uvs || !wooden {
                    drawn.push((kit.mesh.clone(), material));
                }
            }
        }
    }
    // One of each pipeline: a mesh (its vertex attributes) with a kind of material.
    let mut made = Vec::new();
    let whole = warm::whole(&mut commands, Warm::Boards);
    for (mesh, material) in drawn {
        let Some(m) = materials.get(&material) else {
            continue;
        };
        let kind = (
            mesh.id(),
            bevy::pbr::StandardMaterialKey::from(m).bits(),
            std::mem::discriminant(&m.alpha_mode),
        );
        if made.contains(&kind) {
            continue;
        }
        made.push(kind);
        commands.spawn((
            Mesh3d(mesh),
            MeshMaterial3d(material),
            Transform::default(),
            Pickable::IGNORE,
            ChildOf(whole),
        ));
    }
}

#[cfg(test)]
mod tests {

    fn kneeler(cell: &str, kind: &str, color: &str, nth: u32, on_badge: bool) -> PieceAt {
        PieceAt {
            cell: cell.into(),
            layer: nth as usize,
            piece: PieceOnBoard {
                piece: kind.into(),
                color: color.into(),
            },
            under: 0,
            showing: 0,
            aside: (0, 0),
            small: 10_000,
            many: 1,
            on_badge,
            nth,
        }
    }

    /// A piece rises by a move that put it where it is, or by one that names no position at all;
    /// not by one that put another there, nor by an action it does not rise by.
    #[test]
    fn a_piece_is_called_up_by_what_put_it_there_or_by_an_answer_that_names_no_place() {
        let at = kneeler("b1", "beast", "red", 0, false);
        let rises = ["call".to_string(), "answer".to_string()];
        let by = |action: &str, piece: &str, color: &str, to: &str, from: &str| {
            let played = crate::net::api::Played {
                action: action.into(),
                piece: piece.into(),
                color: color.into(),
                to: to.into(),
                from: from.into(),
                ..default()
            };
            called_up(&rises, &played, &at)
        };
        assert!(by("call", "beast", "red", "b1", ""));
        assert!(by("call", "", "", "b1", ""));
        assert!(!by("call", "beast", "red", "a1", ""), "put elsewhere");
        assert!(!by("call", "keeper", "red", "b1", ""), "another kind");
        assert!(!by("call", "beast", "blue", "b1", ""), "another's");
        assert!(!by("step", "beast", "red", "b1", ""), "it only walked");
        assert!(by("answer", "", "", "", ""), "an answer names no place");
        assert!(by("answer", "", "blue", "", ""), "nor whose piece comes");
        assert!(!by("answer", "keeper", "blue", "", ""), "another kind");
        assert!(!by("answer", "", "", "", "a1"), "from somewhere is a place");
        assert!(!by("step", "", "", "", ""));
    }

    #[test]
    fn the_pieces_offered_up_are_the_seats_own_off_the_badge_and_the_last_first() {
        let shown = [
            kneeler("a1", "acolyte", "red", 0, true),
            kneeler("a1", "acolyte", "red", 1, false),
            kneeler("a1", "acolyte", "red", 2, false),
            kneeler("a1", "acolyte", "blue", 3, false),
            kneeler("a1", "tower", "red", 4, false),
        ];
        let shown: Vec<&PieceAt> = shown.iter().collect();
        let one = Offered {
            from: "a1",
            piece: Some("acolyte"),
        };
        assert_eq!(offered_pieces(&shown, &[one], "red"), [2].into());
        assert_eq!(offered_pieces(&shown, &[one, one], "red"), [1, 2].into());
        // The keeper of the badge goes last, and never one of another seat's.
        assert_eq!(
            offered_pieces(&shown, &[one, one, one, one], "red"),
            [0, 1, 2].into()
        );
        assert!(offered_pieces(&shown, &[one], "green").is_empty());
    }

    /// A great piece stands before a small one a click chooses by.
    #[test]
    fn a_click_reaches_the_piece_it_chooses_by_behind_one_it_does_not() {
        use bevy::camera::primitives::Aabb;
        use bevy::picking::backend::ray::{RayId, RayMap};
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default()))
            .init_asset::<Mesh>()
            .init_resource::<PieceAim>()
            .init_resource::<LastPicked>()
            .init_resource::<crate::cursor::Under>()
            .add_systems(Update, piece_aim);
        let mesh = app
            .world_mut()
            .resource_mut::<Assets<Mesh>>()
            .add(Cuboid::from_length(1.0));
        let mut stand = |kind: &str, nth: u32, z: f32| {
            app.world_mut()
                .spawn((
                    Mesh3d(mesh.clone()),
                    Aabb::from_min_max(Vec3::splat(-0.5), Vec3::splat(0.5)),
                    GlobalTransform::from_xyz(0.0, 0.0, z),
                    InheritedVisibility::VISIBLE,
                    ViewVisibility::VISIBLE,
                    Spot("a1".into()),
                    kneeler("a1", kind, "red", nth, false),
                ))
                .id()
        };
        let great = stand("giant", 0, 4.0);
        let small = stand("acolyte", 1, 2.0);
        let behind = stand("acolyte", 2, 0.0);
        let choice = vec![Gesture {
            kind: "piece".into(),
            value: "acolyte".into(),
        }];
        for e in [small, behind] {
            app.world_mut()
                .entity_mut(e)
                .insert(Picked(Some(choice.clone()), Glow::Gives));
        }
        let camera = app.world_mut().spawn_empty().id();
        let ray = Ray3d::new(Vec3::new(0.0, 0.0, 9.0), Dir3::NEG_Z);
        let mut rays = RayMap::default();
        rays.map.insert(RayId::new(camera, PointerId::Mouse), ray);
        app.insert_resource(rays);
        let mut aim = |chain: Vec<Entity>, ui: bool| {
            app.insert_resource(crate::cursor::Under { chain, ui });
            app.update();
            let last = app.world().resource::<LastPicked>().0.clone();
            let aim = app.world().resource::<PieceAim>().0.clone();
            (aim, last.map(|p| p.nth))
        };
        let wanted = Some(("a1".to_owned(), choice.clone()));
        assert_eq!(aim(vec![camera], false), (None, None), "no piece there");
        assert_eq!(aim(vec![great], true), (None, None), "the interface");
        assert_eq!(aim(vec![great], false), (wanted.clone(), Some(1)));
        assert_eq!(aim(vec![behind], false), (wanted, Some(2)));
    }

    #[test]
    fn a_piece_given_up_is_the_one_clicked_or_the_last_beside_the_badge() {
        use crate::picks::Post;
        let shown = [
            kneeler("a1", "acolyte", "red", 0, true),
            kneeler("a1", "acolyte", "red", 1, false),
            kneeler("a1", "acolyte", "red", 2, false),
            kneeler("a1", "acolyte", "blue", 3, false),
        ];
        let shown: Vec<&PieceAt> = shown.iter().collect();
        let one = Offered {
            from: "a1",
            piece: Some("acolyte"),
        };
        let which = |post, clicked: Option<usize>, taken: &[usize]| {
            let taken: Vec<PieceAt> = taken.iter().map(|i| shown[*i].clone()).collect();
            let clicked = clicked.map(|i| shown[i]);
            given_piece(&shown, (&one, post), "red", clicked, &taken)
        };
        assert_eq!(which(Post::Off, None, &[]), Some(2));
        assert_eq!(which(Post::Off, Some(1), &[]), Some(1));
        assert_eq!(which(Post::On, Some(1), &[]), Some(0));
        assert_eq!(
            which(Post::Any, None, &[2]),
            Some(1),
            "one already given up"
        );
        assert_eq!(
            which(Post::Any, Some(3), &[1, 2]),
            Some(0),
            "never another's"
        );
        assert_eq!(which(Post::Off, None, &[1, 2]), None);
    }

    #[test]
    fn the_pieces_taken_by_a_sacrifice_leave_the_board_before_the_server_says_so() {
        let p = |kind: &str, color: &str| PieceOnBoard {
            piece: kind.into(),
            color: color.into(),
        };
        let mut cells: BTreeMap<String, Vec<(PieceOnBoard, bool)>> = [(
            "a1".to_string(),
            vec![
                (p("acolyte", "red"), false),
                (p("acolyte", "blue"), false),
                (p("acolyte", "red"), true),
                (p("tower", "red"), false),
            ],
        )]
        .into();
        let one = Offered {
            from: "a1",
            piece: Some("acolyte"),
        };
        take_offered(&mut cells, &[one, one, one], "red");
        assert_eq!(
            cells["a1"],
            [(p("acolyte", "blue"), false), (p("tower", "red"), false)]
        );
    }

    #[test]
    fn a_rigged_piece_stands_on_top_of_the_board_or_in_a_supply_and_nowhere_else() {
        // On the board: only on top of its stack.
        assert!(may_stand(Some(true), false, false, false));
        assert!(!may_stand(Some(false), false, false, false));
        // In a seat's supply, off the board (Great Cthulhu before it is summoned).
        assert!(may_stand(None, true, false, false));
        // Anywhere else: not one the board chooses among (`choose_standing` leaves it alone).
        assert!(!may_stand(None, false, false, false));
        // Never a ghost, nor one taken.
        assert!(!may_stand(Some(true), false, true, false));
        assert!(!may_stand(Some(true), false, false, true));
        assert!(!may_stand(None, true, true, false));
    }

    /// The board chooses who stands among a table's pieces only. A rigged piece of anything
    /// else keeps what it was told: the showcase's goes on standing, and one told nothing (a
    /// tray's) is told nothing.
    #[test]
    fn a_rigged_piece_that_is_not_a_tables_keeps_what_it_was_told() {
        use bevy::mesh::skinning::SkinnedMeshInverseBindposes;
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default()))
            .init_asset::<Mesh>()
            .init_asset::<AnimationClip>()
            .init_asset::<AnimationGraph>()
            .init_asset::<SkinnedMeshInverseBindposes>()
            .add_plugins(rig::RigPlugin)
            .init_resource::<WatchStatus>()
            .add_systems(Update, choose_standing);
        let mesh = app
            .world_mut()
            .resource_mut::<Assets<Mesh>>()
            .add(Mesh::from(Cuboid::default()));
        let clips = [(rig::STANDS.to_string(), "idle".to_string())].into();
        app.world_mut()
            .resource_scope(|world, mut rigs: Mut<Rigs>| {
                let server = world.resource::<AssetServer>();
                rigs.register(server, assets::RIGGED_PAWN, &mesh, &[], &clips);
            });
        app.update();
        let piece = || (Mesh3d(mesh.clone()), Transform::default());
        let shown = app.world_mut().spawn((piece(), rig::Stand(true))).id();
        let told_nothing = app.world_mut().spawn(piece()).id();
        let waiting = app
            .world_mut()
            .spawn((
                piece(),
                InSupply {
                    color: "red".into(),
                    pool: "pieces".into(),
                    index: 0,
                },
            ))
            .id();
        // Dressed after the first frame's choice; chosen among in the second.
        app.update();
        app.update();
        let stand = |e: Entity| app.world().get::<rig::Stand>(e).copied();
        assert!(app.world().get::<rig::Dressed>(shown).is_some());
        assert_eq!(stand(waiting), Some(rig::Stand(true)), "a supply's stands");
        assert_eq!(stand(shown), Some(rig::Stand(true)), "left standing");
        assert_eq!(stand(told_nothing), None);
    }
    use super::*;
    use crate::net::api::{BoardPart, Goal};

    #[test]
    fn a_picture_of_the_pieces_frames_their_spaces_alone() {
        let corners = around(&[Vec3::new(0.1, 0.0, 0.2), Vec3::new(0.14, 0.0, 0.2)], 0.04);
        assert_eq!(corners.len(), 8);
        let (least, most) = corners.iter().fold(
            (Vec2::splat(f32::MAX), Vec2::splat(f32::MIN)),
            |(l, m), p| (l.min(*p), m.max(*p)),
        );
        assert!((least - Vec2::new(0.08, 0.18)).length() < 1e-6, "{least}");
        assert!((most - Vec2::new(0.16, 0.22)).length() < 1e-6, "{most}");
    }

    fn pos(id: &str, x: f32, y: f32) -> BoardPosition {
        BoardPosition {
            id: id.into(),
            x,
            y,
            name: String::new(),
        }
    }

    /// A 3×3 hex board's positions as Bingle lays them out: each row half a cell to the right of
    /// the one above, rows √3/2 apart.
    #[test]
    fn a_game_with_no_board_is_framed_by_the_cells_round_its_middle() {
        let pitch = 0.02;
        let centres: Vec<Vec2> = (-8..=8).map(|i| Vec2::new(i as f32 * pitch, 0.0)).collect();
        let corners = slab::cell_corners(CellShape::Square, pitch);
        let frame = table_frame(&centres, &corners, pitch);
        let reach = frame.iter().fold(0.0f32, |r, p| r.max(p.x.abs()));
        assert!(
            (reach - (TABLE_FRAME + 0.5) * pitch).abs() < 1e-5,
            "{reach}"
        );
        assert!(matches!(
            Surface::of(
                &Board {
                    kind: "hex".into(),
                    ..Default::default()
                },
                Some(&Appearance::parse("games = [\"t\"]\n[board]\non = \"table\"").unwrap())
            ),
            Surface::Table(CellShape::Hexagon)
        ));
        assert_eq!(Surface::Table(CellShape::Hexagon).height(), 0.0);
    }

    fn hex3() -> Vec<BoardPosition> {
        let mut out = Vec::new();
        for r in 0..3 {
            for q in 0..3 {
                let id = format!("{}{}", (b'a' + q) as char, r + 1);
                out.push(pos(&id, q as f32 + r as f32 / 2.0, r as f32 * 0.866_025_4));
            }
        }
        out
    }

    #[test]
    fn neighbours_are_one_pitch_apart_and_the_board_is_centred() {
        let layout = Layout::new(&hex3());
        assert_eq!(layout.pitch, PITCH);
        let c = |id: &str| layout.centres[id];
        assert!((c("a1").distance(c("b1")) - PITCH).abs() < 1e-5);
        assert!(
            (c("a1").distance(c("a2")) - PITCH).abs() < 1e-5,
            "hex neighbours too"
        );
        assert!(c("b2").length() < 1e-5, "the middle cell is at the origin");
        assert!(c("a1").z < c("a3").z, "the top row is on the far side");
        assert!(c("a1").x < c("c1").x, "columns run to the right");
        assert!(layout.centres.values().all(|v| v.y == 0.0));
        // Three columns plus the last row's shift of one cell; three rows √3/2 apart.
        let expected = Vec2::new(4.0, 1.0 + 2.0 * 0.866_025_4) * PITCH;
        assert!(layout.size.distance(expected) < 1e-5, "{}", layout.size);
    }

    #[test]
    fn a_piece_is_set_down_as_its_kind_is() {
        let up = |turn: Quat| (turn * Vec3::Y).distance(Vec3::Y);
        // A stone, as before: turned any way, leaning a little, never quite one size, in the
        // middle of its position.
        let stone = stance(Stands::Loose, "c4", 0, 0.0);
        assert_eq!(
            (stone.turn, stone.size),
            (lie("c4", 0), super::size("c4", 0))
        );
        assert!(up(stone.turn) > 0.0 && up(stone.turn) < 0.03);
        assert_eq!(stone.aside, Vec2::ZERO);
        // The others stand upright, the model's own size.
        for stands in [Stands::Upright, Stands::Square, Stands::Forward] {
            for cell in ["a1", "c4", "h8"] {
                let set = stance(stands, cell, 1, 2.0);
                assert!(up(set.turn) < 1e-6, "{stands:?} at {cell}");
                assert_eq!(set.size, 1.0);
                assert_eq!(stance(stands, cell, 1, 2.0), set, "the same again");
            }
        }
        let yaw = |turn: Quat| turn.to_euler(EulerRot::YXZ).0;
        let cells = ["a1", "b2", "c3", "d4", "e5", "f6", "g7", "h8"];
        // A block is square to the board, give or take; not every one the same quarter turn.
        let mut quarters = Vec::new();
        for cell in cells {
            let turn = yaw(stance(Stands::Square, cell, 0, 0.0).turn);
            let quarter = (turn / FRAC_PI_2).round();
            assert!((turn - quarter * FRAC_PI_2).abs() <= SQUARE_OFF + 1e-5);
            quarters.push(quarter.rem_euclid(4.0) as i32);
        }
        quarters.dedup();
        assert!(quarters.len() > 1, "{quarters:?}");
        // A piece with a face looks the way its seat does, give or take; a turned one any way.
        // Both stand in the middle of their positions.
        for cell in cells {
            for facing in [0.0, FRAC_PI_2, 3.0] {
                let set = stance(Stands::Forward, cell, 0, facing);
                let off = (set.turn * Quat::from_rotation_y(-facing))
                    .to_axis_angle()
                    .1;
                assert!(off <= FORWARD_OFF + 1e-5, "{off}");
                assert_eq!(set.aside, Vec2::ZERO);
            }
            assert_eq!(stance(Stands::Upright, cell, 0, 0.0).aside, Vec2::ZERO);
        }
        let a = yaw(stance(Stands::Upright, "a1", 0, 0.0).turn);
        let b = yaw(stance(Stands::Upright, "h8", 0, 0.0).turn);
        assert!((a - b).abs() > 0.01);
    }

    #[test]
    fn a_figure_looks_at_the_seat_in_front_give_or_take_a_little() {
        // Upright, its model's own size, in the middle of its position, looking towards the
        // player's side, give or take as much as a piece that looks across the board: no two
        // places alike, and the same again in the same place.
        let mut ways = Vec::new();
        for cell in ["a1", "b2", "c3", "d4", "e5", "f6", "g7", "h8"] {
            let set = stance(Stands::Front, cell, 0, FRONT);
            assert!((set.turn * Vec3::Y).distance(Vec3::Y) < 1e-6, "{cell}");
            assert_eq!((set.size, set.aside), (1.0, Vec2::ZERO));
            let looks = (set.turn * Vec3::NEG_Z).xz();
            assert!(
                looks.angle_to(Vec2::Y).abs() <= FORWARD_OFF + 1e-5,
                "{cell}: {looks}"
            );
            assert_eq!(stance(Stands::Front, cell, 0, FRONT), set, "the same again");
            ways.push(looks.x);
        }
        assert!(ways.iter().any(|x| (x - ways[0]).abs() > 1e-3), "{ways:?}");
    }

    #[test]
    fn the_blocks_of_a_stack_do_not_line_up() {
        // Ten blocks on one position, as a hand sets them down: each a little aside of the
        // middle and a little askew, no two alike, none far enough to leave its space.
        let stack: Vec<Stance> = (0..10)
            .map(|layer| stance(Stands::Square, "c3", layer, 0.0))
            .collect();
        let askew = |s: &Stance| {
            let turn = s.turn.to_euler(EulerRot::YXZ).0;
            turn - (turn / FRAC_PI_2).round() * FRAC_PI_2
        };
        for (i, a) in stack.iter().enumerate() {
            assert!(a.aside.abs().max_element() <= SQUARE_ASIDE, "{}", a.aside);
            for b in &stack[i + 1..] {
                assert!(a.aside.distance(b.aside) > 1e-5, "two in one place");
                assert!((askew(a) - askew(b)).abs() > 1e-4, "two turned alike");
            }
        }
        // Plainly so, not by a hair: among ten, some lie more than half a millimetre apart
        // and some are turned more than two degrees apart.
        let spread = |f: &dyn Fn(&Stance) -> f32| {
            let all: Vec<f32> = stack.iter().map(f).collect();
            all.iter().cloned().fold(f32::MIN, f32::max)
                - all.iter().cloned().fold(f32::MAX, f32::min)
        };
        assert!(spread(&|s| s.aside.x) > 0.0005 && spread(&|s| s.aside.y) > 0.0005);
        assert!(spread(&askew) > 2f32.to_radians());
        // A block 18.5 mm square, as far aside and askew as it may be, is inside its cell.
        let half = 0.0185 / 2.0 * (SQUARE_OFF.cos() + SQUARE_OFF.sin()) + SQUARE_ASIDE;
        assert!(half < PITCH * CELL_SCALE / 2.0, "{half}");
        // The same block in the same place lies the same way, whenever it is drawn.
        assert_eq!(stance(Stands::Square, "c3", 4, 0.0), stack[4]);
        assert_ne!(stance(Stands::Square, "d3", 4, 0.0), stack[4]);
    }

    #[test]
    fn each_seat_looks_across_the_board_from_its_place_at_the_table() {
        let mut info = hex3_with_goals();
        let seat = |seat: u32, word: &str| crate::net::api::SeatDef {
            seat,
            color: word.into(),
            label: word.into(),
            colors: vec![],
        };
        info.seats = vec![seat(1, "white"), seat(2, "black")];
        let two = facings(&info, Seating::first(2));
        assert_eq!(two["white"], 0.0, "the first, from the player's side");
        assert!((two["black"] - TAU / 2.0).abs() < 1e-6, "the second, back");
        info.seats.extend([seat(3, "red"), seat(4, "blue")]);
        assert!(
            (facings(&info, Seating::first(4))["black"] - TAU / 4.0).abs() < 1e-6,
            "four"
        );
        // The third in front: it looks from the player's side, and the first from the place
        // after the fourth's.
        let third = facings(&info, Seating { front: 2, seats: 4 });
        assert!(third["red"].abs() < 1e-6, "in front");
        assert!(
            (third["blue"] - TAU / 4.0).abs() < 1e-6,
            "next in the order of play"
        );
        assert!((third["white"] - TAU / 2.0).abs() < 1e-6, "across");
        info.seats.clear();
        assert!(facings(&info, Seating::first(0)).is_empty());
    }

    #[test]
    fn a_chessboards_squares_go_by_turns_from_the_near_left_corner() {
        // A layout's y grows towards the player: a1 is at the bottom left.
        let squares = by_turns(&[
            pos("a2", 0.0, 0.0),
            pos("b2", 1.0, 0.0),
            pos("a1", 0.0, 1.0),
            pos("b1", 1.0, 1.0),
        ]);
        assert_eq!(squares["a1"], 0);
        assert_eq!(squares["b2"], 0);
        assert_eq!(squares["a2"], 1);
        assert_eq!(squares["b1"], 1);
        assert!(by_turns(&[]).is_empty());
    }

    #[test]
    fn a_big_board_is_shrunk_to_fit_the_table() {
        let positions: Vec<_> = (0..40)
            .flat_map(|y| (0..40).map(move |x| pos(&format!("{x},{y}"), x as f32, y as f32)))
            .collect();
        let layout = Layout::new(&positions);
        assert!(layout.pitch < PITCH);
        let xs = layout.centres.values().map(|v| v.x);
        let width = xs.clone().fold(f32::MIN, f32::max) - xs.fold(f32::MAX, f32::min);
        assert!(width + layout.pitch <= MAX_SIZE + 1e-4, "{width}");
    }

    mod systems {
        use super::*;
        use crate::hand::Held;
        use crate::net::api::{BoardPart, Event, Game, GameState, Position, SeatDef};
        use crate::net::session::Opened;

        fn app() -> App {
            let mut app = App::new();
            app.add_plugins((MinimalPlugins, AssetPlugin::default(), BoardPlugin))
                .init_asset::<Mesh>()
                .init_asset::<StandardMaterial>()
                .init_asset::<crate::inscriptions::WordsMaterial>()
                .init_asset::<Image>()
                .init_resource::<Appearances>()
                .init_resource::<WatchStatus>()
                .init_resource::<Hovering>();
            app
        }

        fn state(seq: u64, cells: &[&str]) -> GameState {
            GameState {
                state: Position {
                    cells: cells
                        .iter()
                        .map(|c| {
                            let stone = PieceOnBoard {
                                piece: "stone".into(),
                                color: "red".into(),
                            };
                            (c.to_string(), vec![stone])
                        })
                        .collect(),
                    ..Default::default()
                },
                status: "active".into(),
                move_seq: seq,
                ..Default::default()
            }
        }

        fn table() -> Table {
            Table::new(Opened {
                room_code: "AB12CD".into(),
                info: GameInfo {
                    id: "g".into(),
                    name: "A game".into(),
                    seats: vec![SeatDef {
                        seat: 1,
                        color: "red".into(),
                        label: "Red".into(),
                        colors: vec![],
                    }],
                    board: Board {
                        kind: "hex".into(),
                        positions: hex3(),
                        boards: vec![],
                        regions: Default::default(),
                    },
                    actions: vec![],
                    goals: vec![],
                    pieces: vec![],
                    counters: vec![],
                    opening: None,
                    reserves: Default::default(),
                    cards: None,
                    engine: String::new(),
                    clients: Vec::new(),
                    endings: Default::default(),
                    start: None,
                    preview: Default::default(),
                    sample_view: None,
                    display: None,
                },
                game: Game {
                    game_def_id: "g".into(),
                    status: "active".into(),
                    invite_url: String::new(),
                    clock: None,
                    impulse_deadline: String::new(),
                    server_time: String::new(),
                    move_time_seconds: None,
                    lobby: false,
                    host_seat: None,
                    reservations: vec![],
                    seats: vec![],
                },
                state: state(1, &["a1"]),
                bots: vec![],
                factions: Default::default(),
            })
        }

        /// A game on a 3×3 grid for two seats, white then black, by a game's id, with these
        /// stacks: each piece as (kind, color word), bottom first.
        fn grid_table(id: &str, cells: &[(&str, &[(&str, &str)])]) -> Table {
            let mut t = table();
            t.info.id = id.into();
            t.info.board.kind = "grid".into();
            t.info.board.positions = (0..9)
                .map(|i| {
                    let id = format!("{}{}", (b'a' + i % 3) as char, 3 - i / 3);
                    pos(&id, (i % 3) as f32, (i / 3) as f32)
                })
                .collect();
            t.info.seats = [(1, "white"), (2, "black")]
                .map(|(seat, word)| SeatDef {
                    seat,
                    color: word.into(),
                    label: word.into(),
                    colors: vec![],
                })
                .to_vec();
            t.state = stacks(1, cells);
            t
        }

        fn stacks(seq: u64, cells: &[(&str, &[(&str, &str)])]) -> GameState {
            let stack = |pieces: &[(&str, &str)]| {
                pieces
                    .iter()
                    .map(|(piece, color)| PieceOnBoard {
                        piece: piece.to_string(),
                        color: color.to_string(),
                    })
                    .collect()
            };
            GameState {
                state: Position {
                    cells: cells
                        .iter()
                        .map(|(cell, pieces)| (cell.to_string(), stack(pieces)))
                        .collect(),
                    ..Default::default()
                },
                status: "active".into(),
                move_seq: seq,
                ..Default::default()
            }
        }

        /// Each piece shown, by its cell and layer: its kind, where it is, and its mesh and
        /// material.
        type Drawn = (
            String,
            Transform,
            Handle<Mesh>,
            Handle<StandardMaterial>,
            Entity,
        );

        fn drawn(app: &mut App) -> HashMap<(String, usize), Drawn> {
            let mut q = app.world_mut().query::<(
                Entity,
                &PieceAt,
                &Transform,
                &Mesh3d,
                &MeshMaterial3d<StandardMaterial>,
            )>();
            q.iter(app.world())
                .map(|(entity, at, transform, mesh, material)| {
                    (
                        (at.cell.clone(), at.layer),
                        (
                            at.piece.piece.clone(),
                            *transform,
                            mesh.0.clone(),
                            material.0.clone(),
                            entity,
                        ),
                    )
                })
                .collect()
        }

        fn with_looks() -> App {
            let mut app = app();
            app.insert_resource(Appearances::built_in());
            app
        }

        /// A click on `entity` (a press and a release on it), as `play::on_click` takes it.
        fn click_on(app: &mut App, entity: Entity) {
            use bevy::picking::backend::HitData;
            use bevy::picking::events::{Pointer, PointerClick};
            use bevy::picking::pointer::{Location, PointerButton, PointerId};
            if !app.world().contains_resource::<crate::net::Net>() {
                app.insert_resource(crate::net::Net::for_test().0)
                    .add_observer(crate::play::on_click);
            }
            let at = Location {
                target: bevy::camera::NormalizedRenderTarget::None {
                    width: 1,
                    height: 1,
                },
                position: Vec2::ZERO,
            };
            app.world_mut().trigger(PointerClick {
                entity,
                pointer: Pointer::new(PointerId::Mouse, at),
                button: PointerButton::Primary,
                hit: HitData::new(Entity::PLACEHOLDER, 0.0, None, None),
                duration: Duration::ZERO,
                count: 1,
            });
            app.update();
        }

        /// A piece on the board is clicked on a box of its model's size: Bevy's ray cast misses
        /// a model's smallest triangles, so a thin figure would be clicked only where its body
        /// is thick.
        #[test]
        fn a_piece_on_the_board_is_clicked_on_a_box_of_its_models_size() {
            use bevy::camera::primitives::MeshAabb;
            let mut app = app();
            app.world_mut().resource_mut::<WatchStatus>().table = Some(table());
            app.update();
            let mut q = app
                .world_mut()
                .query_filtered::<&SimplifiedMesh, (With<PieceAt>, With<Pickable>)>();
            let found: Vec<Handle<Mesh>> = q.iter(app.world()).map(|hit| hit.0.clone()).collect();
            assert_eq!(found.len(), 1, "the one piece, with its box");
            let (lo, hi) = assets::model_bounds(look::PIECE_MODEL).unwrap();
            let meshes = app.world().resource::<Assets<Mesh>>();
            let aabb = meshes.get(&found[0]).unwrap().get_aabb().unwrap();
            assert!((Vec3::from(aabb.min()) - lo).length() < 1e-6);
            assert!((Vec3::from(aabb.max()) - hi).length() < 1e-6);
        }

        #[test]
        fn each_kind_of_piece_is_its_own_model_and_a_stack_stands_on_what_is_under_it() {
            let mut app = with_looks();
            let flat = assets::model_span("models/tak/flat.glb").unwrap();
            let wall = assets::model_span("models/tak/wall.glb").unwrap();
            // Tak's capstone is a pawn.
            let cap = assets::model_span("models/chess/pawn.glb").unwrap();
            let (flat, wall, cap) = (flat.1 - flat.0, wall.1 - wall.0, cap.1 - cap.0);
            let cells: &[(&str, &[(&str, &str)])] = &[
                (
                    "a1",
                    &[("flat", "white"), ("flat", "black"), ("wall", "white")],
                ),
                ("b2", &[("flat", "black"), ("cap", "black")]),
            ];
            app.world_mut().resource_mut::<WatchStatus>().table =
                Some(grid_table("tak-5x5", cells));
            app.update();
            let shown = drawn(&mut app);
            assert_eq!(shown.len(), 5);
            let at = |cell: &str, layer: usize| shown[&(cell.to_string(), layer)].clone();
            let middle = |cell: &str, layer: usize| at(cell, layer).1.translation.y - SURFACE;
            // Each stands on its foot on what is under it: its middle half its height above.
            assert!((middle("a1", 0) - flat / 2.0).abs() < 1e-6);
            assert!((middle("a1", 1) - flat * 1.5).abs() < 1e-6);
            assert!((middle("a1", 2) - (2.0 * flat + wall / 2.0)).abs() < 1e-6);
            assert!((middle("b2", 1) - (flat + cap / 2.0)).abs() < 1e-6);
            // A flat stone, a wall and a capstone are three models; two flat stones are one.
            assert_eq!(at("a1", 0).2, at("a1", 1).2);
            assert_ne!(at("a1", 0).2, at("a1", 2).2);
            assert_ne!(at("b2", 0).2, at("b2", 1).2);
            assert_ne!(at("a1", 2).2, at("b2", 1).2);
            // Each seat's are its own wood.
            assert_eq!(at("a1", 0).3, at("a1", 2).3);
            assert_ne!(at("a1", 0).3, at("a1", 1).3);
            // Blocks stand upright, whatever way they are turned.
            for (_, transform, ..) in shown.values() {
                assert!((transform.rotation * Vec3::Y).distance(Vec3::Y) < 1e-5);
                assert_eq!(transform.scale, Vec3::ONE, "a block is its model's size");
            }
            // The blocks of a stack do not line up: each is a little aside of its position's
            // middle, its own way. The capstone, a turned piece, stands in the middle.
            let layout = Layout::new(&grid_table("tak-5x5", cells).info.board.positions);
            let aside = |cell: &str, layer: usize| {
                let off = at(cell, layer).1.translation - layout.centres[cell];
                Vec2::new(off.x, off.z)
            };
            for layer in 0..3 {
                let off = aside("a1", layer);
                assert!(off.length() > 1e-6 && off.abs().max_element() <= SQUARE_ASIDE);
            }
            assert!(aside("a1", 0).distance(aside("a1", 1)) > 1e-5);
            assert!(aside("a1", 1).distance(aside("a1", 2)) > 1e-5);
            assert_eq!(aside("b2", 1), Vec2::ZERO);

            // What is under a piece changes height: the piece is put down again, on it.
            let before = at("b2", 1).4;
            let mut watch = app.world_mut().resource_mut::<WatchStatus>();
            watch.table.as_mut().unwrap().apply(&Event::Move {
                by: None,
                impulse: 0,
                made_for: false,
                played: Default::default(),
                seq: 2,
                state: stacks(2, &[("b2", &[("wall", "black"), ("cap", "black")])]),
            });
            app.update();
            let shown = drawn(&mut app);
            assert_eq!(shown.len(), 2);
            let capstone = &shown[&("b2".to_string(), 1)];
            assert_ne!(capstone.4, before, "put down again");
            assert!(capstone.1.translation.y > SURFACE + wall + cap / 2.0);
        }

        #[test]
        fn a_stack_of_a_piece_drawn_as_a_die_is_one_die_showing_its_count() {
            let mut app = with_looks();
            let side = props::DIE_SIDE;
            let tokens = |n: usize, color: &'static str| vec![("token", color); n];
            let (three, two, seven) = (tokens(3, "red"), tokens(2, "grey"), tokens(7, "white"));
            let cells: &[(&str, &[(&str, &str)])] = &[
                ("a1", &three),
                ("b2", &two),
                ("c3", &seven),
                ("a3", &[("token", "red"), ("token", "white")]),
            ];
            app.world_mut().resource_mut::<WatchStatus>().table =
                Some(grid_table("tumbleweed", cells));
            app.update();
            let shown = drawn(&mut app);
            let shows = |shown: &HashMap<(String, usize), Drawn>, cell: &str| {
                let rotation = shown[&(cell.to_string(), 0)].1.rotation;
                (1..=6u8)
                    .find(|n| (rotation * props::die_side(*n).unwrap()).distance(Vec3::Y) < 1e-4)
                    .expect("a side up")
            };
            // One die for each stack of one color, showing how many it is, on the board.
            assert!(!shown.contains_key(&("a1".to_string(), 1)));
            assert_eq!(shows(&shown, "a1"), 3);
            assert_eq!(
                shows(&shown, "b2"),
                2,
                "the neutral stack, whose color no seat plays"
            );
            let middle = shown[&("a1".to_string(), 0)].1.translation.y - SURFACE;
            assert!((middle - side / 2.0).abs() < 1e-6, "{middle}");
            // Each color's die is its own.
            assert_ne!(
                shown[&("a1".to_string(), 0)].3,
                shown[&("b2".to_string(), 0)].3
            );
            // A stack taller than a die has sides, or of two colors, is a pile.
            assert!(shown.contains_key(&("c3".to_string(), 6)));
            assert!(shown.contains_key(&("a3".to_string(), 1)));
            assert_eq!(shown.len(), 2 + 7 + 2);

            // A stack made higher is put down again, showing its new count.
            let four = tokens(4, "red");
            let mut watch = app.world_mut().resource_mut::<WatchStatus>();
            watch.table.as_mut().unwrap().apply(&Event::Move {
                by: None,
                impulse: 0,
                made_for: false,
                played: Default::default(),
                seq: 2,
                state: stacks(2, &[("a1", &four), ("b2", &two)]),
            });
            app.update();
            let shown = drawn(&mut app);
            assert_eq!(shown.len(), 2);
            assert_eq!(shows(&shown, "a1"), 4);
        }

        #[test]
        fn a_piece_with_no_look_is_a_stone_and_one_that_is_nobodys_has_a_color() {
            let mut app = with_looks();
            let cells: &[(&str, &[(&str, &str)])] = &[
                ("a1", &[("king", "white")]),
                ("b2", &[("pawn", "green")]),
                ("c3", &[("oddity", "mauve")]),
                ("a3", &[("king", "black")]),
            ];
            app.world_mut().resource_mut::<WatchStatus>().table = Some(grid_table("fist", cells));
            app.update();
            let shown = drawn(&mut app);
            let at = |cell: &str| shown[&(cell.to_string(), 0)].clone();
            let nothing = Handle::<StandardMaterial>::default();
            // The pawn that is neither seat's has the look its game gives its color word; a
            // piece the look does not know, in a color no seat plays, is a stone of some color.
            for cell in ["a1", "b2", "c3", "a3"] {
                assert_ne!(at(cell).3, nothing, "{cell}");
            }
            assert_ne!(at("b2").3, at("a1").3);
            assert_ne!(at("c3").3, at("b2").3);
            assert_ne!(at("c3").2, at("a1").2, "not a king's model");
            let stone = (SURFACE + STONE_THICKNESS / 2.0) - at("c3").1.translation.y;
            assert!(stone.abs() < 2e-4, "a stone lies on the board: {stone}");
            // A king looks across the board from its seat's side: the first seat's to the far
            // side, the second's back at it.
            let looks = |cell: &str| at(cell).1.rotation * Vec3::NEG_Z;
            assert!(looks("a1").z < -0.99, "{}", looks("a1"));
            assert!(looks("a3").z > 0.99, "{}", looks("a3"));
        }

        #[test]
        fn the_move_being_built_is_shown_as_the_piece_it_would_put_there() {
            use crate::net::api::{Gesture, LegalSelection, Selections};
            use crate::play::Turn;

            let mut app = with_looks();
            let cells: &[(&str, &[(&str, &str)])] = &[("b2", &[("flat", "white")])];
            app.world_mut().resource_mut::<WatchStatus>().table =
                Some(grid_table("tak-5x5", cells));
            app.update();
            let place = |piece: &str, notation: &str| LegalSelection {
                notation: notation.into(),
                action: "place".into(),
                to: Some("c3".into()),
                from: None,
                piece: Some(piece.into()),
                aim: None,
                gestures: vec![
                    Gesture {
                        kind: "piece".into(),
                        value: piece.into(),
                    },
                    Gesture::pos("c3"),
                ],
                captures: Vec::new(),
                converts_to: Default::default(),
                path: Vec::new(),
            };
            let mut turn = Turn::new(1);
            turn.answered(Selections {
                seat: 1,
                ply: 3,
                made: vec![],
                options: vec![place("flat", "c3"), place("wall", "Sc3")],
                complete: false,
                may_end: false,
                state: None,
            });
            turn.gesture(&Gesture {
                kind: "piece".into(),
                value: "wall".into(),
            });
            app.world_mut().resource_mut::<WatchStatus>().turn = Some(turn);
            // Under the pointer: a wall, standing on the board.
            app.world_mut().resource_mut::<Hovering>().0 = Some("c3".into());
            app.update();
            let wall = assets::model_span("models/tak/wall.glb").unwrap();
            let mut ghosts = app
                .world_mut()
                .query_filtered::<(&Mesh3d, &Transform), With<Ghost>>();
            let shown: Vec<(Handle<Mesh>, Transform)> = ghosts
                .iter(app.world())
                .map(|(mesh, transform)| (mesh.0.clone(), *transform))
                .collect();
            assert_eq!(shown.len(), 1);
            let (mesh, transform) = shown[0].clone();
            assert!((transform.translation.y - (SURFACE - wall.0)).abs() < 1e-6);
            let stood = drawn(&mut app);
            assert_ne!(
                mesh,
                stood[&("b2".to_string(), 0)].2,
                "not a flat stone's model"
            );

            // Over a position a click would put nothing on, nothing is shown.
            app.world_mut().resource_mut::<Hovering>().0 = Some("b2".into());
            app.update();
            let mut ghosts = app.world_mut().query_filtered::<(), With<Ghost>>();
            assert_eq!(ghosts.iter(app.world()).count(), 0);
        }

        #[test]
        fn what_the_preview_moves_and_no_selection_does_is_carried_there_solid() {
            use crate::net::api::{Gesture, LegalSelection, Selections};
            use crate::play::Turn;

            // A made-up game: a line of two stones whose head a click leads on, the tail after.
            let mut app = with_looks();
            let cells: &[(&str, &[(&str, &str)])] =
                &[("a1", &[("flat", "white")]), ("b1", &[("flat", "white")])];
            app.world_mut().resource_mut::<WatchStatus>().table =
                Some(grid_table("tak-5x5", cells));
            app.update();
            let lead = |to: &str| LegalSelection {
                notation: format!("~{to}"),
                action: "flow".into(),
                to: Some(to.into()),
                from: None,
                piece: None,
                aim: None,
                gestures: vec![Gesture::pos(to)],
                captures: Vec::new(),
                converts_to: Default::default(),
                path: Vec::new(),
            };
            let stones = |at: &[&str]| Position {
                cells: at
                    .iter()
                    .map(|c| {
                        let stone = PieceOnBoard {
                            piece: "flat".into(),
                            color: "white".into(),
                        };
                        (c.to_string(), vec![stone])
                    })
                    .collect(),
                ..Default::default()
            };
            let answer =
                |made: Vec<LegalSelection>, next: Vec<LegalSelection>, at: &[&str]| Selections {
                    seat: 1,
                    ply: 3,
                    complete: next.is_empty(),
                    made: made.into_iter().map(|m| m.notation).collect(),
                    options: next,
                    may_end: false,
                    state: Some(stones(at)),
                };
            let shown = |app: &mut App| {
                let mut q =
                    app.world_mut()
                        .query::<(&PieceAt, &Spot, Option<&Carry>, Has<MovedOn>, Has<Arriving>)>();
                let mut out: Vec<(String, String, bool, bool, bool)> = q
                    .iter(app.world())
                    .map(|(at, spot, carry, solid, ghost)| {
                        let put = matches!(carry, Some(Carry::Put(_)));
                        (at.cell.clone(), spot.0.clone(), put, solid, ghost)
                    })
                    .collect();
                out.sort();
                out
            };
            let mut turn = Turn::new(1);
            turn.answered(answer(vec![], vec![lead("c1")], &["a1", "b1"]));
            turn.gesture(&Gesture::pos("c1"));
            turn.answered(answer(vec![lead("c1")], vec![lead("c2")], &["b1", "c1"]));
            app.world_mut().resource_mut::<WatchStatus>().turn = Some(turn);
            app.update();
            // The tail is put down where the head went, and stands there solid.
            let s =
                |a: &str, b: &str, put, solid| (a.to_string(), b.to_string(), put, solid, false);
            assert_eq!(
                shown(&mut app),
                [s("a1", "c1", true, true), s("b1", "b1", false, false)]
            );
            // Led on again: from where the last left the line, the tail again.
            let mut watch = app.world_mut().resource_mut::<WatchStatus>();
            let turn = watch.turn.as_mut().unwrap();
            turn.gesture(&Gesture::pos("c2"));
            turn.answered(answer(vec![lead("c1"), lead("c2")], vec![], &["c1", "c2"]));
            app.update();
            assert_eq!(
                shown(&mut app),
                [s("a1", "c1", true, true), s("b1", "c2", true, true)]
            );
            // Sent back to the start: where they stand.
            app.world_mut().resource_mut::<WatchStatus>().turn = None;
            app.update();
            assert_eq!(
                shown(&mut app),
                [s("a1", "a1", false, false), s("b1", "b1", false, false)]
            );
        }

        #[test]
        fn a_region_the_look_gives_a_material_has_its_cells_in_it() {
            // Fist's keep, in the middle of the board, in a chessboard's dark squares.
            let mut app = with_looks();
            let mut table = grid_table("fist", &[]);
            table
                .info
                .board
                .regions
                .insert("keep".into(), vec!["b2".into()]);
            app.world_mut().resource_mut::<WatchStatus>().table = Some(table);
            app.update();
            let mut q = app
                .world_mut()
                .query::<(&Cell, &MeshMaterial3d<StandardMaterial>)>();
            let materials: HashMap<String, Handle<StandardMaterial>> = q
                .iter(app.world())
                .map(|(c, m)| (c.id.clone(), m.0.clone()))
                .collect();
            assert_eq!(materials.len(), 9);
            assert_ne!(materials["b2"], materials["a1"], "the keep stands out");
            assert_eq!(materials["a1"], materials["c3"], "the rest are the board's");
            let look = app
                .world()
                .resource::<Appearances>()
                .for_game("fist")
                .cloned();
            assert_eq!(
                look.unwrap().board.regions.get("keep").map(String::as_str),
                Some("dark_square")
            );
        }

        /// A made-up game played with cards that name the move: a piece of its own model, and
        /// a region of the board inlaid in the wood that stands out against the board's.
        fn with_card_moves_look() -> App {
            let mut app = app();
            let look = Appearance::parse(
                r#"
games = ["t-cards"]

[pieces.chief]
model = "models/chess/king.glb"
stands = "forward"

[board.regions]
band = "inlay"

[materials.inlay]
wood = "contrast"
"#,
            )
            .unwrap();
            assert!(look.problems().is_empty(), "{:?}", look.problems());
            app.insert_resource(Appearances(vec![look]));
            let mut table = grid_table("t-cards", &[("a1", &[("chief", "white")])]);
            table
                .info
                .board
                .regions
                .insert("band".into(), vec!["b2".into()]);
            app.world_mut().resource_mut::<WatchStatus>().table = Some(table);
            app.update();
            app
        }

        #[test]
        fn a_region_inlaid_in_a_contrasting_wood_follows_the_boards_wood() {
            let mut app = with_card_moves_look();
            let texture = |app: &mut App, cell: &str| {
                let mut q = app
                    .world_mut()
                    .query::<(&Cell, &MeshMaterial3d<StandardMaterial>)>();
                let handle = q
                    .iter(app.world())
                    .find(|(c, _)| c.id == cell)
                    .map(|(_, m)| m.0.clone())
                    .expect("the cell");
                let materials = app.world().resource::<Assets<StandardMaterial>>();
                let texture = materials.get(&handle).unwrap().base_color_texture.clone();
                texture.and_then(|t| t.path().map(|p| p.to_string()))
            };
            let wood_of = |app: &mut App, cell: &str| {
                let path = texture(app, cell).expect("a wood's texture");
                look::WOODS
                    .iter()
                    .map(|w| w.name)
                    .find(|w| path.contains(&format!("/{w}_")))
                    .unwrap_or_else(|| panic!("{path}"))
            };
            // On the teak board the inlay is walnut; on a walnut board, teak.
            assert_eq!(wood_of(&mut app, "a1"), "teak");
            assert_eq!(wood_of(&mut app, "b2"), "walnut");
            app.insert_resource(BoardWood("walnut"));
            app.update();
            assert_eq!(wood_of(&mut app, "a1"), "walnut");
            assert_eq!(wood_of(&mut app, "b2"), "teak");
        }

        #[test]
        fn a_piece_moved_by_a_card_is_shown_as_itself_where_it_would_go() {
            use crate::net::api::{LegalSelection, Selections};
            use crate::play::Turn;

            // The selection's piece is the card that makes the move (as a game of move cards
            // names it), not a kind of piece: what arrives is the piece that stands where the
            // move starts.
            let mut app = with_card_moves_look();
            let step = |to: &str| LegalSelection {
                notation: format!("q a1-{to}"),
                action: "move".into(),
                to: Some(to.into()),
                from: Some("a1".into()),
                piece: Some("q".into()),
                aim: None,
                gestures: vec![
                    Gesture {
                        kind: "action".into(),
                        value: "card-q".into(),
                    },
                    Gesture::pos("a1"),
                    Gesture::pos(to),
                ],
                captures: Vec::new(),
                converts_to: Default::default(),
                path: Vec::new(),
            };
            let mut turn = Turn::new(1);
            turn.answered(Selections {
                seat: 1,
                ply: 1,
                made: vec![],
                options: vec![step("a2"), step("b1")],
                complete: false,
                may_end: false,
                state: None,
            });
            turn.gesture(&Gesture {
                kind: "action".into(),
                value: "card-q".into(),
            });
            turn.gesture(&Gesture::pos("a1"));
            app.world_mut().resource_mut::<WatchStatus>().turn = Some(turn);
            app.world_mut().resource_mut::<Hovering>().0 = Some("a2".into());
            app.update();
            let chief = drawn(&mut app)[&("a1".to_string(), 0)].2.clone();
            let mut ghosts = app.world_mut().query_filtered::<&Mesh3d, With<Ghost>>();
            let shown: Vec<Handle<Mesh>> = ghosts.iter(app.world()).map(|m| m.0.clone()).collect();
            assert_eq!(shown, [chief], "the piece itself, not a stone");
        }

        #[test]
        fn what_lies_beside_the_board_is_kept_clear_of_its_margin() {
            let app = with_card_moves_look();
            let edge = &app.world().resource::<BoardEdge>().0;
            let outline = &app.world().resource::<BoardOutline>().0;
            assert!(!edge.is_empty() && !outline.is_empty());
            let reach = |points: &[Vec2], dir: Vec2| {
                points.iter().fold(f32::MIN, |far, p| far.max(p.dot(dir)))
            };
            let pitch = Layout::new(&grid_table("t-cards", &[]).info.board.positions).pitch;
            for dir in [Vec2::X, Vec2::NEG_X, Vec2::Y, Vec2::NEG_Y] {
                let margin = reach(outline, dir) - reach(edge, dir);
                assert!(
                    (margin - pitch * MARGIN).abs() < 1e-4,
                    "the slab's edge is its margin beyond the cells: {margin}"
                );
            }
        }

        #[test]
        fn a_move_being_built_shows_what_it_turns_over_see_through_in_the_color_it_turns_to() {
            use crate::net::api::{Gesture, LegalSelection, Selections};
            use crate::play::Turn;

            let cells: &[(&str, &[(&str, &str)])] = &[
                ("a1", &[("q", "white")]),
                ("b1", &[("q", "black")]),
                ("b2", &[("q", "black")]),
            ];
            // White places on c1, turning b1 over to white; a placement on c3 turns nothing.
            let place = |to: &str, turns: &[&str]| LegalSelection {
                notation: to.into(),
                action: "place".into(),
                to: Some(to.into()),
                piece: Some("q".into()),
                gestures: vec![Gesture::pos(to)],
                converts_to: turns
                    .iter()
                    .map(|c| (c.to_string(), "white".to_string()))
                    .collect(),
                ..Default::default()
            };
            let mut app = with_looks();
            app.world_mut().resource_mut::<WatchStatus>().table = Some(grid_table("g", cells));
            app.update();
            let mut turn = Turn::new(1);
            turn.answered(Selections {
                seat: 1,
                ply: 1,
                made: vec![],
                options: vec![place("c1", &["b1"]), place("c3", &[])],
                complete: false,
                may_end: false,
                state: None,
            });
            turn.gesture(&Gesture::pos("c1"));
            app.world_mut().resource_mut::<WatchStatus>().turn = Some(turn);
            app.update();
            app.update();
            // Each piece by cell: its material.
            let seen = |app: &mut App| {
                let mut q = app
                    .world_mut()
                    .query::<(&PieceAt, &MeshMaterial3d<StandardMaterial>)>();
                q.iter(app.world())
                    .map(|(at, m)| (at.cell.clone(), m.0.clone()))
                    .collect::<HashMap<_, _>>()
            };
            let (ghosts, solids) = {
                let mut kits = app.world_mut().query::<&Kit>();
                let kit = kits.single(app.world()).unwrap();
                (kit.ghosts.clone(), kit.materials.clone())
            };
            let ghost = |w: &str| ghosts[w].clone();
            let solid = |w: &str| solids[w].clone();
            let now = seen(&mut app);
            assert_eq!(now["b1"], ghost("white"), "turned over: see-through, white");
            assert_eq!(now["b2"], solid("black"), "the rest as they are");
            assert_eq!(now["a1"], solid("white"));

            // Taken back: as it was.
            assert!(
                app.world_mut()
                    .resource_mut::<WatchStatus>()
                    .turn
                    .as_mut()
                    .unwrap()
                    .back()
            );
            app.update();
            app.update();
            assert_eq!(seen(&mut app)["b1"], solid("black"));
        }

        #[test]
        fn each_placement_made_is_shown_until_the_impulse_is_sent_or_taken_back() {
            use crate::net::api::{Gesture, LegalSelection, Selections};
            use crate::net::session::Problem;
            use crate::play::Turn;

            let place = |cell: &str| LegalSelection {
                notation: cell.into(),
                action: "place".into(),
                to: Some(cell.into()),
                from: None,
                piece: Some("stone".into()),
                aim: None,
                gestures: vec![Gesture::pos(cell)],
                captures: Vec::new(),
                converts_to: Default::default(),
                path: Vec::new(),
            };
            let answer = |made: &[&str], options: Vec<LegalSelection>| Selections {
                seat: 1,
                ply: 1,
                made: made.iter().map(|m| m.to_string()).collect(),
                options,
                complete: false,
                may_end: false,
                state: None,
            };
            let table = grid_table("g", &[]);
            let layout = Layout::new(&table.info.board.positions);
            // Where each see-through piece stands, by the cell under it.
            let ghosts_on = |app: &mut App| {
                let mut q = app.world_mut().query_filtered::<&Transform, With<Ghost>>();
                let mut on: Vec<String> = q
                    .iter(app.world())
                    .filter_map(|t| {
                        layout
                            .centres
                            .iter()
                            .find(|(_, c)| c.xz().distance(t.translation.xz()) < 1e-5)
                            .map(|(id, _)| id.clone())
                    })
                    .collect();
                on.sort();
                on
            };
            let mut app = with_looks();
            app.world_mut().resource_mut::<WatchStatus>().table = Some(table);
            app.update();

            // An impulse of two placements: the first is made, and the server asked what follows.
            let mut turn = Turn::new(1);
            turn.answered(answer(&[], vec![place("a1"), place("b2"), place("c3")]));
            assert_eq!(turn.gesture(&Gesture::pos("a1")), crate::play::Outcome::Ask);
            app.world_mut().resource_mut::<WatchStatus>().turn = Some(turn);
            app.update();
            assert_eq!(ghosts_on(&mut app), ["a1"], "asking");

            // The server says the second may go on b2 or c3: the first is still shown while it
            // is chosen, and where the pointer would put the second too.
            let mut watch = app.world_mut().resource_mut::<WatchStatus>();
            let turn = watch.turn.as_mut().unwrap();
            turn.answered(answer(&["a1"], vec![place("b2"), place("c3")]));
            assert_eq!(turn.stage, Stage::Choosing);
            app.update();
            assert_eq!(ghosts_on(&mut app), ["a1"], "choosing the second");
            app.world_mut().resource_mut::<Hovering>().0 = Some("c3".into());
            app.update();
            assert_eq!(ghosts_on(&mut app), ["a1", "c3"]);
            app.world_mut().resource_mut::<Hovering>().0 = None;

            // Taken back while the second is chosen: nothing is shown.
            let mut watch = app.world_mut().resource_mut::<WatchStatus>();
            let turn = watch.turn.as_mut().unwrap();
            assert!(turn.back());
            assert!(turn.made.is_empty());
            app.update();
            assert!(ghosts_on(&mut app).is_empty(), "taken back");

            // Made again, and the server could not be asked what follows: what was made is still
            // the move being built.
            let mut watch = app.world_mut().resource_mut::<WatchStatus>();
            let turn = watch.turn.as_mut().unwrap();
            assert_eq!(turn.gesture(&Gesture::pos("b2")), crate::play::Outcome::Ask);
            turn.ask_failed(Problem::Unreachable("gone".into()));
            app.update();
            assert_eq!(ghosts_on(&mut app), ["b2"], "failed");
        }

        #[test]
        fn a_move_being_built_hides_what_it_takes_and_shows_the_mover_see_through_where_it_lands() {
            use crate::net::api::{Gesture, LegalSelection, Selections};
            use crate::play::Turn;

            let cells: &[(&str, &[(&str, &str)])] = &[
                ("a1", &[("q", "white")]),
                ("a2", &[("q", "black")]),
                ("b1", &[("q", "black")]),
            ];
            let to = |to: &str, takes: &[&str], last: Option<&str>| {
                let mut gestures = vec![Gesture::pos("a1"), Gesture::pos(to)];
                gestures.extend(last.map(|a| Gesture {
                    kind: "action".into(),
                    value: a.into(),
                }));
                LegalSelection {
                    notation: format!("a1-{to}{}", last.unwrap_or_default()),
                    action: last.unwrap_or("move").into(),
                    to: Some(to.into()),
                    from: Some("a1".into()),
                    piece: Some("q".into()),
                    aim: None,
                    gestures,
                    captures: takes.iter().map(|c| c.to_string()).collect(),
                    converts_to: Default::default(),
                    path: Vec::new(),
                }
            };
            let answer = |options: Vec<LegalSelection>| Selections {
                seat: 1,
                ply: 1,
                made: vec![],
                options,
                complete: false,
                may_end: false,
                state: None,
            };
            // Each piece by cell: whether it is drawn, see-through, and how high it stands.
            let seen = |app: &mut App| {
                let mut kits = app.world_mut().query::<&Kit>();
                let kit = kits.single(app.world()).unwrap();
                let ghosts: Vec<Handle<StandardMaterial>> = kit
                    .ghosts
                    .values()
                    .cloned()
                    .chain([kit.ghost.clone()])
                    .collect();
                let mut q = app.world_mut().query::<(
                    &PieceAt,
                    Option<&Visibility>,
                    &MeshMaterial3d<StandardMaterial>,
                    Option<&Carry>,
                    &Transform,
                )>();
                q.iter(app.world())
                    .map(|(at, vis, m, carry, t)| {
                        let y = match carry {
                            Some(Carry::Put(put)) => put.translation.y,
                            _ => t.translation.y,
                        };
                        (
                            at.cell.clone(),
                            (vis != Some(&Visibility::Hidden), ghosts.contains(&m.0), y),
                        )
                    })
                    .collect::<HashMap<_, _>>()
            };
            let play = |options: Vec<LegalSelection>, clicks: &[&str]| {
                let mut app = with_looks();
                app.world_mut().resource_mut::<WatchStatus>().table = Some(grid_table("g", cells));
                app.update();
                let mut turn = Turn::new(1);
                turn.answered(answer(options));
                for c in clicks {
                    turn.gesture(&Gesture::pos(c));
                }
                app.world_mut().resource_mut::<WatchStatus>().turn = Some(turn);
                app.update();
                app.update();
                app
            };

            // A capture where it lands: the piece taken is not drawn, and the one taking it is
            // see-through in its place, at its height, not on top of it.
            let mut app = play(
                vec![to("a2", &["a2"], None), to("a3", &[], None)],
                &["a1", "a2"],
            );
            let before = seen(&mut play(vec![], &[]));
            let now = seen(&mut app);
            assert!(!now["a2"].0, "taken: not drawn");
            let (shown, ghost, y) = now["a1"];
            assert!(shown && ghost, "the mover is see-through where it lands");
            assert!(
                (y - before["a2"].2).abs() < 1e-5,
                "where the piece taken stood: {y}"
            );

            // Taken back: the piece is there again, and the mover solid where it stood.
            {
                let mut watch = app.world_mut().resource_mut::<WatchStatus>();
                let turn = watch.turn.as_mut().unwrap();
                assert!(turn.back());
                assert!(turn.back());
            }
            app.update();
            app.update();
            let now = seen(&mut app);
            assert!(now["a2"].0 && !now["a2"].1, "back: {:?}", now["a2"]);
            assert!(now["a1"].0 && !now["a1"].1, "back: {:?}", now["a1"]);

            // A capture that promotes, the piece it becomes not chosen yet: the same.
            let promote = |p: &str| to("a2", &["a2"], Some(p));
            let now = seen(&mut play(
                vec![promote("promote-q"), promote("promote-n")],
                &["a1", "a2"],
            ));
            assert!(!now["a2"].0, "taken while the promotion is chosen");
            assert!(now["a1"].0 && now["a1"].1, "the pawn see-through on it");

            // A piece taken where the mover does not land (en passant): not drawn either.
            let now = seen(&mut play(vec![to("b2", &["b1"], None)], &["a1", "b2"]));
            assert!(!now["b1"].0, "taken elsewhere");
            assert!(now["a2"].0, "the rest as they are");

            // A move that takes nothing looks the same: the mover see-through where it goes.
            let now = seen(&mut play(vec![to("a3", &[], None)], &["a1", "a3"]));
            assert!(now["a1"].0 && now["a1"].1);
            assert!(now.values().all(|(shown, ..)| *shown));

            // Played: the position comes back without the piece taken, and nothing is hidden
            // or see-through any more.
            let mut app = play(vec![to("a2", &["a2"], None)], &["a1", "a2"]);
            {
                let mut watch = app.world_mut().resource_mut::<WatchStatus>();
                let mut table =
                    grid_table("g", &[("a2", &[("q", "white")]), ("b1", &[("q", "black")])]);
                table.state.move_seq = 2;
                watch.table = Some(table);
                watch.turn = None;
            }
            for _ in 0..3 {
                app.update();
            }
            let now = seen(&mut app);
            assert!(
                now.values().all(|(shown, ghost, _)| *shown && !*ghost),
                "{now:?}"
            );
            let mut hidden = app.world_mut().query_filtered::<(), With<Taken>>();
            assert_eq!(hidden.iter(app.world()).count(), 0);
        }

        #[test]
        fn a_target_aimed_at_with_no_piece_in_the_look_has_nothing_put_on_it() {
            use crate::net::api::{Gesture, LegalSelection, Selections};
            use crate::play::Turn;

            // Fist's pin: a guard steps, then captures an enemy beside it where it stands. The
            // selection aims at the enemy, and nothing is put there: no stone, held or seen.
            let mut app = with_looks();
            let cells: &[(&str, &[(&str, &str)])] = &[
                ("a1", &[("yellow", "white")]),
                ("b3", &[("yellow", "black")]),
            ];
            app.world_mut().resource_mut::<WatchStatus>().table = Some(grid_table("fist", cells));
            app.update();
            let step = |aim: Option<&str>| {
                let mut gestures = vec![Gesture::pos("a1"), Gesture::pos("a2")];
                gestures.extend(aim.map(Gesture::pos));
                LegalSelection {
                    notation: format!("a1-a2{}", aim.map(|a| format!("x{a}")).unwrap_or_default()),
                    action: "move".into(),
                    to: Some("a2".into()),
                    from: Some("a1".into()),
                    piece: Some("yellow".into()),
                    aim: aim.map(Into::into),
                    gestures,
                    // As the server says it (API 1.10): a pin takes the piece it aims at.
                    captures: aim.map(|a| vec![a.into()]).unwrap_or_default(),
                    converts_to: Default::default(),
                    path: Vec::new(),
                }
            };
            let answer = |options: Vec<LegalSelection>| Selections {
                seat: 1,
                ply: 3,
                made: vec![],
                options,
                complete: false,
                may_end: false,
                state: None,
            };
            let counts = |app: &mut App| {
                let mut ghosts = app.world_mut().query_filtered::<(), With<Ghost>>();
                let mut held = app.world_mut().query_filtered::<(), With<Held>>();
                (
                    ghosts.iter(app.world()).count(),
                    held.iter(app.world()).count(),
                )
            };
            let click = |app: &mut App, at: &str| {
                let mut watch = app.world_mut().resource_mut::<WatchStatus>();
                watch.turn.as_mut().unwrap().gesture(&Gesture::pos(at));
                app.update();
            };

            // Stepped, it may stop there or pin: over the enemy, nothing is shown on it.
            let mut turn = Turn::new(1);
            turn.answered(answer(vec![step(None), step(Some("b3"))]));
            app.world_mut().resource_mut::<WatchStatus>().turn = Some(turn);
            app.update();
            click(&mut app, "a1");
            click(&mut app, "a2");
            // The piece it may pin is lit red: a click there takes it.
            let mut q = app
                .world_mut()
                .query_filtered::<(&Cell, Option<&Tone>), With<Lit>>();
            let lit: Vec<(String, Option<Tone>)> = q
                .iter(app.world())
                .map(|(c, t)| (c.id.clone(), t.copied()))
                .collect();
            assert_eq!(lit, [("b3".to_string(), Some(Tone::Take))]);
            app.world_mut().resource_mut::<Hovering>().0 = Some("b3".into());
            app.update();
            assert_eq!(counts(&mut app), (0, 0), "nothing over the piece pinned");
            // Pinned: the move made shows nothing on it either.
            let enemy = |app: &mut App| {
                let mut q = app
                    .world_mut()
                    .query::<(&PieceAt, Option<&Visibility>, Has<Taken>)>();
                q.iter(app.world())
                    .find(|(at, ..)| at.cell == "b3")
                    .map(|(_, v, taken)| (v != Some(&Visibility::Hidden), taken))
                    .unwrap()
            };
            let (shown, taken) = enemy(&mut app);
            assert!(!taken, "not taken before the pin is chosen");
            click(&mut app, "b3");
            assert_eq!(counts(&mut app), (0, 0), "nothing on it once chosen");
            // The piece pinned is not drawn until the move is played: what it takes.
            assert_eq!(enemy(&mut app), (false, true));
            // Taken back: there again.
            {
                let mut watch = app.world_mut().resource_mut::<WatchStatus>();
                assert!(watch.turn.as_mut().unwrap().back());
            }
            app.update();
            assert_eq!(enemy(&mut app), (shown, false));

            // Where every move goes on to pin, nothing is held under the pointer for it.
            let mut turn = Turn::new(1);
            turn.answered(answer(vec![step(Some("b3"))]));
            app.world_mut().resource_mut::<WatchStatus>().turn = Some(turn);
            app.world_mut().resource_mut::<Hovering>().0 = None;
            app.update();
            click(&mut app, "a1");
            click(&mut app, "a2");
            assert_eq!(counts(&mut app), (0, 0), "nothing held to aim");
        }

        #[test]
        fn a_dragged_piece_is_held_under_the_pointer_and_carried_from_there_where_it_is_let_go() {
            use crate::drag::{Drag, Press};
            use crate::net::api::{Gesture, LegalSelection, Selections};
            use bevy::picking::pointer::PointerId;

            let mut app = app();
            app.insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
                Duration::from_millis(16),
            ));
            let cells: &[(&str, &[(&str, &str)])] = &[("a1", &[("stone", "white")])];
            app.world_mut().resource_mut::<WatchStatus>().table = Some(grid_table("g", cells));
            app.update();
            let step = |to: &str| LegalSelection {
                notation: format!("a1-{to}"),
                action: "step".into(),
                from: Some("a1".into()),
                to: Some(to.into()),
                gestures: vec![Gesture::pos("a1"), Gesture::pos(to)],
                ..Default::default()
            };
            let mut turn = Turn::new(1);
            turn.answered(Selections {
                seat: 1,
                ply: 3,
                made: vec![],
                options: vec![step("a2"), step("b2")],
                complete: false,
                may_end: false,
                state: None,
            });
            turn.gesture(&Gesture::pos("a1"));
            app.world_mut().resource_mut::<WatchStatus>().turn = Some(turn);
            app.update();
            let piece = |app: &mut App| {
                let mut q =
                    app.world_mut()
                        .query::<(&PieceAt, Option<&Carry>, Has<Held>, &Pickable, &Transform)>();
                let (_, carry, held, pick, t) = q.single(app.world()).unwrap();
                (carry.copied(), held, *pick, *t)
            };
            let (carry, held, pick, _) = piece(&mut app);
            assert!(
                matches!(carry, Some(Carry::Held { .. })),
                "lifted by a click"
            );
            assert!(!held && pick == Pickable::default());

            // Dragged: under the pointer, out of picking's way.
            app.world_mut().resource_mut::<Drag>().0 = Some(Press {
                pointer: PointerId::Mouse,
                spot: "a1".into(),
                before: None,
                left: true,
                carrying: true,
                beside: None,
            });
            let under = Vec3::new(0.01, SURFACE, 0.02);
            app.world_mut().resource_mut::<PointerOnBoard>().0 = Some((under, under + Vec3::Y));
            for _ in 0..30 {
                app.update();
            }
            let (_, held, pick, t) = piece(&mut app);
            assert!(held && pick == Pickable::IGNORE);
            assert!(t.translation.xz().distance(under.xz()) < 1e-3, "{t:?}");

            // Let go on b2: the click there, and carried from under the pointer.
            app.world_mut().resource_mut::<Drag>().0 = None;
            app.world_mut()
                .resource_mut::<WatchStatus>()
                .turn
                .as_mut()
                .unwrap()
                .gesture(&Gesture::pos("b2"));
            app.update();
            let (carry, held, pick, _) = piece(&mut app);
            assert!(matches!(carry, Some(Carry::Put(_))));
            assert!(!held && pick == Pickable::default());
            let mut q = app.world_mut().query::<&crate::hand::Travel>();
            let trip = q.single(app.world()).unwrap();
            assert!(
                trip.from.translation.xz().distance(under.xz()) < 1e-3,
                "from where it was held: {trip:?}"
            );
        }

        #[test]
        fn a_seats_pieces_of_a_toon_material_are_drawn_toon_and_their_see_through_ones_are_not() {
            let mut app = app();
            let look = Appearance::parse(&format!(
                "format = {}\ngames = [\"t-toon\"]\n[board]\non = \"table\"\n\
                 [seats.white]\npieces = \"lacquer\"\n\
                 [materials.lacquer]\ntint = [0.8, 0.2, 0.1]\nshading = \"toon\"\n",
                appearance::FORMAT
            ))
            .unwrap();
            assert!(look.problems().is_empty(), "{:?}", look.problems());
            app.insert_resource(Appearances(vec![look]));
            let cells: &[(&str, &[(&str, &str)])] =
                &[("a1", &[("stone", "white")]), ("b2", &[("stone", "black")])];
            app.world_mut().resource_mut::<WatchStatus>().table = Some(grid_table("t-toon", cells));
            app.update();
            let mut pieces = app
                .world_mut()
                .query::<(&PieceAt, &MeshMaterial3d<StandardMaterial>)>();
            let drawn: HashMap<String, AssetId<StandardMaterial>> = pieces
                .iter(app.world())
                .map(|(at, m)| (at.piece.color.clone(), m.id()))
                .collect();
            let toons = app.world().resource::<Toons>();
            assert!(toons.draws_toon(drawn["white"]), "the look's toon material");
            assert!(
                !toons.draws_toon(drawn["black"]),
                "the standard look's paint"
            );
            // Each seat's see-through material is a copy of its own, drawn as any other.
            let mut kits = app.world_mut().query::<&Kit>();
            let kit = kits.single(app.world()).unwrap();
            let toons = app.world().resource::<Toons>();
            let ghosts: Vec<_> = kit
                .dress
                .iter()
                .filter(|(_, (_, see_through))| *see_through)
                .map(|(id, _)| *id)
                .collect();
            assert!(!ghosts.is_empty());
            assert!(ghosts.iter().all(|id| !toons.draws_toon(*id)));
        }

        /// A made-up game of cups on the table, each with a ball on it or not, whose cup's look
        /// says how high what stands on it rests (`rests_at`), or does not.
        fn with_cups(rests_at: Option<f32>) -> App {
            let mut app = app();
            app.insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
                Duration::from_millis(16),
            ));
            let rests = rests_at.map_or(String::new(), |r| format!("rests_at = {r}\n"));
            let look = Appearance::parse(&format!(
                "format = {}\ngames = [\"t-cups\"]\n[board]\non = \"table\"\n\
                 [pieces.cup]\nmodel = \"models/ring.glb\"\nstands = \"upright\"\n{rests}\
                 [pieces.ball]\nmodel = \"models/stone.glb\"\nstands = \"upright\"\n",
                appearance::FORMAT
            ))
            .unwrap();
            assert!(look.problems().is_empty(), "{:?}", look.problems());
            app.insert_resource(Appearances(vec![look]));
            let cells: &[(&str, &[(&str, &str)])] = &[
                ("a1", &[("cup", "sand"), ("ball", "white")]),
                ("b2", &[("cup", "sand")]),
            ];
            app.world_mut().resource_mut::<WatchStatus>().table = Some(grid_table("t-cups", cells));
            app.update();
            app
        }

        #[test]
        fn a_piece_on_one_whose_look_says_where_it_rests_stands_there_put_carried_and_dragged() {
            use crate::drag::{Drag, Press};
            use crate::net::api::{Gesture, LegalSelection, Selections};
            use bevy::picking::pointer::PointerId;

            let (low, high) = assets::model_span("models/ring.glb").unwrap();
            let (ball, _) = assets::model_span("models/stone.glb").unwrap();
            let cup = high - low;
            // With the key, a little under half the cup's height; without, the whole of it, as
            // before.
            for (rests_at, on) in [(Some(cup * 0.4), cup * 0.4), (None, cup)] {
                for dragged in [false, true] {
                    let mut app = with_cups(rests_at);
                    let mut kits = app.world_mut().query::<&Kit>();
                    let (surface, scale) = kits
                        .single(app.world())
                        .map(|k| (k.surface, k.scale))
                        .unwrap();
                    // Where the ball's middle is when its foot is on a cup.
                    let on_cup = surface + (on - ball) * scale;
                    let the_ball = |app: &mut App| {
                        let mut q =
                            app.world_mut()
                                .query::<(&PieceAt, Option<&Carry>, Option<&Rest>, Has<Held>)>();
                        let (at, carry, rest, held) = q
                            .iter(app.world())
                            .find(|(at, ..)| at.piece.piece == "ball")
                            .unwrap();
                        (at.under, carry.copied(), rest.copied(), held)
                    };
                    // At rest, on the cup's `rests`.
                    let (under, _, rest, _) = the_ball(&mut app);
                    assert_eq!(under, (on * 1e6).round() as u32, "{rests_at:?}");
                    let rest = rest.unwrap().0.translation.y;
                    assert!((rest - on_cup).abs() < 1e-6, "{rest} for {on_cup}");
                    // The unseen cell of a cup alone is raised to where a ball would rest, so it
                    // is lit there.
                    app.update();
                    let mut cells = app.world_mut().query::<(&Cell, &Transform)>();
                    let raised = cells
                        .iter(app.world())
                        .find(|(c, _)| c.id == "b2")
                        .map(|(_, t)| t.translation.y)
                        .unwrap();
                    assert!((raised - cell_height(on, scale)).abs() < 1e-6, "{raised}");

                    // Picked up: lifted over where it rests.
                    let step = LegalSelection {
                        notation: "a1-b2".into(),
                        action: "step".into(),
                        from: Some("a1".into()),
                        to: Some("b2".into()),
                        gestures: vec![Gesture::pos("a1"), Gesture::pos("b2")],
                        ..Default::default()
                    };
                    let mut turn = Turn::new(1);
                    turn.answered(Selections {
                        seat: 1,
                        ply: 3,
                        made: vec![],
                        options: vec![step],
                        complete: false,
                        may_end: false,
                        state: None,
                    });
                    turn.gesture(&Gesture::pos("a1"));
                    app.world_mut().resource_mut::<WatchStatus>().turn = Some(turn);
                    app.update();
                    let (_, carry, rest, _) = the_ball(&mut app);
                    let Some(Carry::Held { lift, .. }) = carry else {
                        panic!("not lifted: {carry:?}");
                    };
                    assert!(lift > 0.0);
                    assert!((rest.unwrap().0.translation.y - on_cup).abs() < 1e-6);

                    if dragged {
                        app.world_mut().resource_mut::<Drag>().0 = Some(Press {
                            pointer: PointerId::Mouse,
                            spot: "a1".into(),
                            before: None,
                            left: true,
                            carrying: true,
                            beside: None,
                        });
                        let under = Vec3::new(0.01, SURFACE, 0.02);
                        app.world_mut().resource_mut::<PointerOnBoard>().0 =
                            Some((under, under + Vec3::Y));
                        app.update();
                        assert!(the_ball(&mut app).3, "held under the pointer");
                        app.world_mut().resource_mut::<Drag>().0 = None;
                    }
                    // Put on the other cup, by a click or let go there: carried to its `rests`.
                    app.world_mut()
                        .resource_mut::<WatchStatus>()
                        .turn
                        .as_mut()
                        .unwrap()
                        .gesture(&Gesture::pos("b2"));
                    app.update();
                    let (_, carry, ..) = the_ball(&mut app);
                    let Some(Carry::Put(put)) = carry else {
                        panic!("not put down: {carry:?}");
                    };
                    assert!(
                        (put.translation.y - on_cup).abs() < 1e-6,
                        "{} for {on_cup}, dragged {dragged}",
                        put.translation.y
                    );
                }
            }
        }

        /// A made-up game with two kinds of piece of one model, `big`, which its look gives a
        /// size or does not, and `plain`, which it never does: each with a ball on it, each
        /// alone, and each seat with two of each left to place.
        fn with_sizes(size: Option<f32>) -> App {
            use crate::net::api::PieceDef;
            let mut app = app();
            app.insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
                Duration::from_millis(16),
            ));
            let size = size.map_or(String::new(), |s| format!("size = {s}\n"));
            let look = Appearance::parse(&format!(
                "format = {}\ngames = [\"t-sizes\"]\n\
                 [pieces.big]\nmodel = \"models/ring.glb\"\nstands = \"upright\"\n{size}\
                 [pieces.plain]\nmodel = \"models/ring.glb\"\nstands = \"upright\"\n\
                 [pieces.cup]\nmodel = \"models/ring.glb\"\nstands = \"upright\"\n{size}\
                 rests_at = 0.001\n\
                 [pieces.ball]\nmodel = \"models/stone.glb\"\nstands = \"upright\"\n",
                appearance::FORMAT
            ))
            .unwrap();
            assert!(look.problems().is_empty(), "{:?}", look.problems());
            app.insert_resource(Appearances(vec![look]));
            let cells: &[(&str, &[(&str, &str)])] = &[
                ("a1", &[("big", "white"), ("ball", "white")]),
                ("b1", &[("plain", "white"), ("ball", "white")]),
                ("a3", &[("big", "white")]),
                ("b3", &[("plain", "white")]),
            ];
            let mut table = grid_table("t-sizes", cells);
            table.info.pieces = ["big", "plain"]
                .map(|id| PieceDef {
                    id: id.into(),
                    pool: id.into(),
                    ..Default::default()
                })
                .to_vec();
            table.info.reserves = [("big", 2), ("plain", 2)]
                .map(|(k, v)| (k.to_string(), v))
                .into();
            table.state.state.reserves = serde_json::json!({
                "white": {"big": 2, "plain": 2},
                "black": {"big": 2, "plain": 2},
            });
            table.game.seats = vec![crate::net::api::GameSeat {
                seat: 1,
                color: "white".into(),
                name: "Ana".into(),
                bot: String::new(),
                yours: true,
            }];
            app.world_mut().resource_mut::<WatchStatus>().table = Some(table);
            app.update();
            app
        }

        /// What the board draws a kind of piece with, as numbers.
        fn numbers(app: &mut App, id: &str) -> (f32, f32, f32, f32, Vec3, Vec3) {
            let mut kits = app.world_mut().query::<&Kit>();
            let kind = kits.single(app.world()).unwrap().piece(id).clone();
            (
                kind.size,
                kind.foot,
                kind.height,
                kind.rests,
                kind.low,
                kind.high,
            )
        }

        #[test]
        fn a_piece_is_as_large_as_its_look_says_and_without_a_size_as_its_model_is() {
            let (low, high) = assets::model_span("models/ring.glb").unwrap();
            let (lo, hi) = assets::model_bounds("models/ring.glb").unwrap();
            // The model's own numbers, exactly: what a piece was drawn with before a look
            // could say a size.
            let as_made = (1.0, low, high - low, high - low, lo, hi);
            let mut plain = with_sizes(None);
            assert_eq!(numbers(&mut plain, "plain"), as_made);
            assert_eq!(numbers(&mut plain, "big"), as_made, "no size said");
            let (.., cup_rests, _, _) = numbers(&mut plain, "cup");
            assert_eq!(cup_rests, 0.001, "as its look says of the model");

            let mut sized = with_sizes(Some(2.0));
            assert_eq!(numbers(&mut sized, "plain"), as_made, "another's size");
            let (size, foot, height, rests, box_low, box_high) = numbers(&mut sized, "big");
            assert_eq!(size, 2.0);
            // Twice as tall and twice as wide, its foot twice as far under it, and what
            // stands on it twice as high.
            assert_eq!(foot, 2.0 * low);
            assert_eq!(height, 2.0 * (high - low));
            assert_eq!(rests, 2.0 * (high - low));
            assert_eq!((box_low, box_high), (2.0 * lo, 2.0 * hi));
            // Where what stands on it rests is said of the model, and is as much higher.
            let (.., cup_rests, _, _) = numbers(&mut sized, "cup");
            assert_eq!(cup_rests, 0.002);
            // The tallest piece, which the arcs of the last move rise over, is the large one.
            let mut footings = sized.world_mut().query::<(&Footing, &Kit)>();
            let (footing, kit) = footings.single(sized.world()).unwrap();
            let (stone_low, stone_high) = assets::model_span(look::PIECE_MODEL).unwrap();
            let tallest = (2.0 * (high - low)).max(stone_high - stone_low);
            assert_eq!(footing.tallest, tallest * kit.scale);
            assert!(2.0 * (high - low) > high - low + 1e-4 && tallest > high - low);
            // A point is lit round what stands on it as much wider as that is larger.
            let reach = |o: Outline| o.corners.iter().map(|c| c.length()).fold(0.0, f32::max);
            let (small, large) = (
                reach(point_outline(0.03, Some((0.01, 1.0)))),
                reach(point_outline(0.03, Some((0.01, 2.0)))),
            );
            assert!((small - 0.03 * ON_POINT_LIT).abs() < 1e-7, "{small}");
            assert!((large - 2.0 * small).abs() < 1e-7, "{large}");
        }

        #[test]
        fn pieces_of_one_model_stand_side_by_side_each_at_its_size_at_rest_lifted_and_dragged() {
            use crate::drag::{Drag, Press};
            use crate::net::api::{Gesture, LegalSelection, Selections};
            use bevy::picking::pointer::PointerId;

            let (low, high) = assets::model_span("models/ring.glb").unwrap();
            let (ball, _) = assets::model_span("models/stone.glb").unwrap();
            for said in [None, Some(2.0)] {
                let size = said.unwrap_or(1.0);
                // The piece alone on its cell, and the one under a ball: which, how large,
                // and whether it is dragged where it goes.
                for (alone, under_ball, id, large, dragged) in [
                    ("a3", "a1", "big", size, false),
                    ("a3", "a1", "big", size, true),
                    ("b3", "b1", "plain", 1.0, false),
                    ("b3", "b1", "plain", 1.0, true),
                ] {
                    let mut app = with_sizes(said);
                    let mut kits = app.world_mut().query::<&Kit>();
                    let (surface, scale) = kits
                        .single(app.world())
                        .map(|k| (k.surface, k.scale))
                        .unwrap();
                    let piece = |app: &mut App, cell: &str, layer: usize| {
                        let mut q = app.world_mut().query::<(
                            &PieceAt,
                            &Transform,
                            Option<&Carry>,
                            Option<&Rest>,
                            Option<&Held>,
                        )>();
                        let (at, t, carry, rest, held) = q
                            .iter(app.world())
                            .find(|(at, ..)| at.cell == cell && at.layer == layer)
                            .unwrap_or_else(|| panic!("nothing at {cell} {layer}"));
                        (at.clone(), *t, carry.copied(), rest.copied(), held.copied())
                    };
                    // At rest: on its foot on the board, as large as it is. Written as it was
                    // before a look could say a size, so a piece without one is where it was
                    // to the last bit.
                    let on_board = surface + (0.0 - low * large * 1.0) * scale;
                    let (at, t, _, rest, _) = piece(&mut app, alone, 0);
                    assert_eq!(at.piece.piece, id);
                    assert_eq!(t.scale, Vec3::splat(scale * large), "{id} {said:?}");
                    assert_eq!(t.translation.y, on_board, "{id} {said:?}");
                    assert_eq!(rest.unwrap().0, t);
                    if large == 1.0 {
                        assert_eq!(t.scale, Vec3::splat(scale));
                        assert_eq!(t.translation.y, surface + (0.0 - low * 1.0) * scale);
                    }
                    // What stands on it is as much higher, and no larger for it.
                    let top = (high - low) * large;
                    let (on, t, ..) = piece(&mut app, under_ball, 1);
                    assert_eq!(on.piece.piece, "ball");
                    assert_eq!(on.under, (top * 1e6).round() as u32);
                    assert_eq!(t.scale, Vec3::splat(scale));
                    let on_it = surface + (top - ball) * scale;
                    assert!(
                        (t.translation.y - on_it).abs() < 1e-6,
                        "{}",
                        t.translation.y
                    );

                    // Picked up: lifted over where it rests as far as any piece is (a stack
                    // in hand keeps together), no smaller or larger for it.
                    let step = LegalSelection {
                        notation: format!("{alone}-c2"),
                        action: "step".into(),
                        from: Some(alone.into()),
                        to: Some("c2".into()),
                        gestures: vec![Gesture::pos(alone), Gesture::pos("c2")],
                        ..Default::default()
                    };
                    let mut turn = Turn::new(1);
                    turn.answered(Selections {
                        seat: 1,
                        ply: 3,
                        made: vec![],
                        options: vec![step],
                        complete: false,
                        may_end: false,
                        state: None,
                    });
                    turn.gesture(&Gesture::pos(alone));
                    app.world_mut().resource_mut::<WatchStatus>().turn = Some(turn);
                    app.update();
                    let (_, _, carry, rest, _) = piece(&mut app, alone, 0);
                    assert_eq!(
                        carry,
                        Some(Carry::Held {
                            lift: LIFT * scale,
                            scale
                        })
                    );
                    let rest = rest.unwrap().0;
                    assert_eq!(rest.translation.y, on_board);
                    assert_eq!(rest.scale, Vec3::splat(scale * large));

                    if dragged {
                        app.world_mut().resource_mut::<Drag>().0 = Some(Press {
                            pointer: PointerId::Mouse,
                            spot: alone.into(),
                            before: None,
                            left: true,
                            carrying: true,
                            beside: None,
                        });
                        let under = Vec3::new(0.01, SURFACE, 0.02);
                        app.world_mut().resource_mut::<PointerOnBoard>().0 =
                            Some((under, under + Vec3::Y));
                        app.update();
                        // Under the pointer, its foot (as far under it as it is large) a
                        // lift over the board.
                        let (.., held) = piece(&mut app, alone, 0);
                        let held = held.expect("held under the pointer");
                        assert_eq!(held.board, surface);
                        let wanted = (LIFT - low * large) * scale;
                        assert!((held.lift - wanted).abs() < 1e-7, "{} {wanted}", held.lift);
                        app.update();
                        let (_, t, ..) = piece(&mut app, alone, 0);
                        assert_eq!(t.scale, Vec3::splat(scale * large), "dragged as large");
                        app.world_mut().resource_mut::<Drag>().0 = None;
                    }
                    // Put on the empty cell, by a click or let go there: carried to stand on
                    // its foot there, as large as it is, across as high over it as it is
                    // large (`hand::travel` reads how large it is drawn).
                    app.world_mut()
                        .resource_mut::<WatchStatus>()
                        .turn
                        .as_mut()
                        .unwrap()
                        .gesture(&Gesture::pos("c2"));
                    app.update();
                    let (_, _, carry, ..) = piece(&mut app, alone, 0);
                    let Some(Carry::Put(put)) = carry else {
                        panic!("not put down: {carry:?}");
                    };
                    assert_eq!(put.translation.y, on_board, "{id} {said:?} {dragged}");
                    assert_eq!(put.scale, Vec3::splat(scale * large));
                    let from = put.with_translation(put.translation - Vec3::X * 0.03);
                    let across = crate::hand::travel(from, put, crate::hand::ACROSS).unwrap();
                    let over = on_board + LIFT * scale * large;
                    assert!((across.translation.y - over).abs() < 1e-6, "{across:?}");
                }
            }
        }

        #[test]
        fn a_larger_piece_takes_more_room_in_a_supply_and_is_clicked_on_its_larger_box() {
            use bevy::camera::primitives::MeshAabb;
            let (lo, hi) = assets::model_bounds("models/ring.glb").unwrap();
            // Each seat's pieces left to place, by pool: where, how large, and the box a click
            // is found on, in the table's space (its own are the first seat's).
            let lines = |app: &mut App| {
                let mut q = app
                    .world_mut()
                    .query::<(&InSupply, &Transform, Option<&SimplifiedMesh>)>();
                let found: Vec<(InSupply, Transform, Option<Handle<Mesh>>)> = q
                    .iter(app.world())
                    .map(|(s, t, m)| (s.clone(), *t, m.map(|m| m.0.clone())))
                    .collect();
                let meshes = app.world().resource::<Assets<Mesh>>();
                let mut out: Vec<(InSupply, Transform, Option<Vec3>)> = found
                    .into_iter()
                    .filter(|(s, ..)| s.color == "white")
                    .map(|(s, t, hit)| {
                        let size = hit.map(|h| {
                            let aabb = meshes.get(&h).unwrap().get_aabb().unwrap();
                            Vec3::from(aabb.max() - aabb.min()) * t.scale
                        });
                        (s, t, size)
                    })
                    .collect();
                out.sort_by(|a, b| (&a.0.pool, a.0.index).cmp(&(&b.0.pool, b.0.index)));
                out
            };
            let apart = |line: &[(InSupply, Transform, Option<Vec3>)], pool: &str| {
                let of: Vec<Vec3> = line
                    .iter()
                    .filter(|(s, ..)| s.pool == pool)
                    .map(|(_, t, _)| t.translation)
                    .collect();
                assert_eq!(of.len(), 2, "{pool}");
                of[0].distance(of[1])
            };
            let mut plain = with_sizes(None);
            let mut sized = with_sizes(Some(2.0));
            let scale = {
                let mut kits = sized.world_mut().query::<&Kit>();
                kits.single(sized.world()).unwrap().scale
            };
            let (before, after) = (lines(&mut plain), lines(&mut sized));
            assert_eq!(before.len(), 4);
            assert_eq!(after.len(), 4);
            // Without a size, both kinds are as the model: the same box, the same step.
            for (s, t, hit) in &before {
                assert_eq!(t.scale, Vec3::splat(scale), "{s:?}");
                let hit = hit.expect("its own are clicked on a box");
                assert!(hit.distance((hi - lo) * scale) < 1e-6, "{s:?} {hit}");
            }
            assert!((apart(&before, "big") - apart(&before, "plain")).abs() < 1e-6);
            // With one, the large kind's are twice as large, twice as far apart, stand twice
            // as high over the table, and are clicked on a box twice the size; the other
            // kind's are as they were.
            for ((s, t, hit), (_, was, was_hit)) in after.iter().zip(&before) {
                let large = if s.pool == "big" { 2.0 } else { 1.0 };
                assert_eq!(t.scale, Vec3::splat(scale * large), "{s:?}");
                let (hit, was_hit) = (hit.unwrap(), was_hit.unwrap());
                assert!(hit.distance(was_hit * large) < 1e-6, "{s:?} {hit}");
                assert!(
                    (t.translation.y - was.translation.y * large).abs() < 1e-6,
                    "{s:?} {} {}",
                    t.translation.y,
                    was.translation.y
                );
            }
            // As much further apart as each is longer along the line.
            let along = |large: f32| {
                crate::supply::Stance::of(lo * large, hi * large, scale, Default::default()).along
            };
            let further = apart(&after, "big") - apart(&before, "big");
            assert!(along(2.0) > along(1.0) + 1e-4);
            assert!(
                (further - (along(2.0) - along(1.0))).abs() < 1e-6,
                "{further}"
            );
            assert!((apart(&after, "plain") - apart(&before, "plain")).abs() < 1e-6);
        }

        #[test]
        fn a_jumper_stands_on_its_landing_and_hovers_there_once_it_may_jump_on() {
            use crate::net::api::{Gesture, LegalSelection, Selections};

            let mut app = app();
            let cells: &[(&str, &[(&str, &str)])] = &[
                ("a1", &[("stone", "white")]),
                ("b2", &[("stone", "black")]),
                ("c2", &[("stone", "black")]),
            ];
            app.world_mut().resource_mut::<WatchStatus>().table = Some(grid_table("g", cells));
            app.update();
            let act = |v: &str| Gesture {
                kind: "action".into(),
                value: v.into(),
            };
            // Each jump's piece captured or spared (the first leg's either way).
            let jump = |legs: &[(&str, &str)]| {
                let mut gestures = vec![Gesture::pos("a1")];
                for (land, choice) in legs {
                    gestures.extend([Gesture::pos(land), act(choice)]);
                }
                gestures.push(act("end"));
                LegalSelection {
                    notation: "jump".into(),
                    action: "jump".into(),
                    from: Some("a1".into()),
                    to: legs.last().map(|(l, _)| l.to_string()),
                    path: legs.iter().map(|(l, _)| l.to_string()).collect(),
                    gestures,
                    ..Default::default()
                }
            };
            let mut turn = Turn::new(1);
            turn.answered(Selections {
                seat: 1,
                ply: 3,
                made: vec![],
                options: vec![
                    jump(&[("c3", "capture")]),
                    jump(&[("c3", "spare")]),
                    jump(&[("c3", "capture"), ("c1", "capture")]),
                ],
                complete: false,
                may_end: false,
                state: None,
            });
            turn.gesture(&Gesture::pos("a1"));
            turn.gesture(&Gesture::pos("c3"));
            app.world_mut().resource_mut::<WatchStatus>().turn = Some(turn);
            app.update();
            let jumper = |app: &mut App| {
                let mut q = app.world_mut().query::<(&PieceAt, Option<&Carry>, &Spot)>();
                q.iter(app.world())
                    .find(|(at, ..)| at.cell == "a1")
                    .map(|(_, carry, spot)| (carry.copied(), spot.0.clone()))
                    .unwrap()
            };
            let layout = Layout::new(&grid_table("g", cells).info.board.positions);
            // Landed: it stands on c3 while what happens to the piece jumped is asked.
            let (carry, spot) = jumper(&mut app);
            let Some(Carry::Put(put)) = carry else {
                panic!("not standing on its landing: {carry:?}");
            };
            assert_eq!(put.translation.xz(), layout.centres["c3"].xz());
            assert_eq!(spot, "c3");
            // Captured: it may jump on, so it hovers over c3, a press there its own.
            app.world_mut()
                .resource_mut::<WatchStatus>()
                .turn
                .as_mut()
                .unwrap()
                .gesture(&act("capture"));
            app.update();
            let (carry, spot) = jumper(&mut app);
            let Some(Carry::Over { at, .. }) = carry else {
                panic!("not lifted over c3: {carry:?}");
            };
            assert_eq!(at.translation.xz(), layout.centres["c3"].xz());
            assert!(at.translation.y > put.translation.y);
            assert_eq!(spot, "c3");
        }

        /// A made-up game whose look lights the positions of its `remove` selections, and marks
        /// three positions: one plainly, one in a material of its own, one ringed too.
        fn with_own_look(id: &str) -> App {
            let mut app = app();
            let look = Appearance::parse(&format!(
                "format = {}\ngames = [\"{id}\"]\n[play]\nlit = [\"remove\"]\n\
                 [board.marks]\n\"{id}\" = [\"a3\", {{ at = \"b3\", material = \"chalk\" }}, \
                 {{ at = \"c3\", material = \"chalk\", ring = \"gold\" }}]\n\
                 [materials.chalk]\ntint = [0.9, 0.9, 0.9]\n\
                 [materials.gold]\ntint = [1.0, 0.8, 0.4]\nmetallic = 1.0\n",
                appearance::FORMAT
            ))
            .unwrap();
            assert!(look.problems().is_empty(), "{:?}", look.problems());
            app.insert_resource(Appearances(vec![look]));
            app
        }

        /// The positions lit now, in order.
        fn lit_now(app: &mut App) -> Vec<String> {
            let mut q = app.world_mut().query_filtered::<&Cell, With<Lit>>();
            let mut out: Vec<String> = q.iter(app.world()).map(|c| c.id.clone()).collect();
            out.sort();
            out
        }

        #[test]
        fn what_a_look_always_lights_is_lit_with_the_legal_moves_off() {
            use crate::net::api::{Gesture, LegalSelection, Selections};
            use crate::play::Turn;

            let act = |action: &str, at: &str| LegalSelection {
                notation: format!("{action}{at}"),
                action: action.into(),
                to: Some(at.into()),
                gestures: vec![Gesture::pos(at)],
                ..Default::default()
            };
            let turn = || {
                let mut turn = Turn::new(1);
                turn.answered(Selections {
                    seat: 1,
                    ply: 3,
                    made: vec![],
                    options: vec![act("remove", "a1"), act("remove", "b1"), act("place", "c2")],
                    complete: false,
                    may_end: false,
                    state: None,
                });
                turn
            };
            for (id, mut app, wanted) in [
                ("ring-pull", with_own_look("ring-pull"), &["a1", "b1"][..]),
                ("plain-pull", with_own_look("ring-pull"), &[][..]),
            ] {
                app.world_mut().resource_mut::<WatchStatus>().table = Some(grid_table(id, &[]));
                app.update();
                app.world_mut().resource_mut::<WatchStatus>().turn = Some(turn());
                app.update();
                assert_eq!(lit_now(&mut app), wanted, "{id}, the legal moves off");
                app.world_mut().resource_mut::<ShowLegalMoves>().0 = true;
                app.update();
                assert_eq!(lit_now(&mut app), ["a1", "b1", "c2"], "{id}, on");
            }
        }

        #[test]
        fn where_a_look_says_positions_asked_for_are_lit_with_the_legal_moves_off() {
            use crate::net::api::{Gesture, LegalSelection, Selections};
            use crate::play::Turn;

            let at = |action: &str, gestures: Vec<Gesture>, to: Option<&str>| LegalSelection {
                notation: format!("{action}{}", to.unwrap_or_default()),
                action: action.into(),
                to: to.map(Into::into),
                gestures,
                ..Default::default()
            };
            let turn = |options: Vec<LegalSelection>| {
                let mut turn = Turn::new(1);
                turn.answered(Selections {
                    seat: 1,
                    ply: 3,
                    made: vec![],
                    options,
                    complete: false,
                    may_end: false,
                    state: None,
                });
                turn
            };
            // A god's Gate, once the sacrifice is made: a click on one is all the turn asks.
            let gates = || {
                turn(vec![
                    at("awaken", vec![Gesture::pos("a1")], Some("a1")),
                    at("awaken", vec![Gesture::pos("c2")], Some("c2")),
                ])
            };
            // The start of a turn: a click on a position, or Pass.
            let open = || {
                turn(vec![
                    at("place", vec![Gesture::pos("b1")], Some("b1")),
                    at(
                        "pass",
                        vec![Gesture {
                            kind: "action".into(),
                            value: "pass".into(),
                        }],
                        None,
                    ),
                ])
            };
            let look = |asked: bool| {
                Appearance::parse(&format!(
                    "format = {}\ngames = [\"asking\"]\n[play]\nasked = {asked}\n",
                    appearance::FORMAT
                ))
                .unwrap()
            };
            for (asked, wanted) in [(true, &["a1", "c2"][..]), (false, &[][..])] {
                let mut app = app();
                app.insert_resource(Appearances(vec![look(asked)]));
                app.world_mut().resource_mut::<WatchStatus>().table =
                    Some(grid_table("asking", &[]));
                app.update();
                app.world_mut().resource_mut::<WatchStatus>().turn = Some(gates());
                app.update();
                assert_eq!(lit_now(&mut app), wanted, "asked = {asked}");
                assert_eq!(
                    app.world().resource::<TableOptions>().legal_moves,
                    !asked,
                    "the player's setting is offered only where the look says nothing"
                );
                app.world_mut().resource_mut::<WatchStatus>().turn = Some(open());
                // Where the look says what is lit, the player's setting changes nothing.
                app.world_mut().resource_mut::<ShowLegalMoves>().0 = asked;
                app.update();
                assert!(
                    lit_now(&mut app).is_empty(),
                    "asked = {asked}: Pass is a choice too"
                );
            }
        }

        /// The escape menu offers the wood, the coordinates and the legal moves lit only where
        /// the board watched has a use for them: a board of cells all three, a map of stone that
        /// says what is lit none (its picture's areas are in no rows to name, and nothing of it
        /// is the board's wood).
        #[test]
        fn the_table_offers_only_the_options_its_board_has_a_use_for() {
            let mut cells = app();
            cells.insert_resource(Appearances(vec![]));
            assert_eq!(
                *cells.world().resource::<TableOptions>(),
                TableOptions::default()
            );
            cells.world_mut().resource_mut::<WatchStatus>().table = Some(grid_table("cells", &[]));
            cells.update();
            assert_eq!(
                *cells.world().resource::<TableOptions>(),
                TableOptions::default()
            );

            let mut map = app();
            let stone = areas::MADE_UP
                .replace("on = \"areas\"", "on = \"areas\"\nmaterial = \"stone\"")
                .replace("[board.areas]", "[play]\nasked = true\n\n[board.areas]")
                + "\n[materials.stone]\ntint = [0.5, 0.5, 0.5]\n";
            map.insert_resource(Appearances(vec![Appearance::parse(&stone).unwrap()]));
            map.world_mut().resource_mut::<WatchStatus>().table =
                Some(map_table(&["hook", "isles"], &[]));
            map.update();
            assert_eq!(
                *map.world().resource::<TableOptions>(),
                TableOptions {
                    wood: false,
                    coordinates: false,
                    legal_moves: false,
                }
            );
            map.world_mut().resource_mut::<WatchStatus>().table = None;
            map.update();
            assert_eq!(
                *map.world().resource::<TableOptions>(),
                TableOptions::default(),
                "with no board, all of them"
            );
        }

        /// A picture's layers lie over it, the last on top, never picked; *Game Options*
        /// offers each label once, and hiding one hides every layer of it.
        #[test]
        fn a_pictures_layers_lie_over_it_and_hide_by_their_label() {
            let mut map = app();
            let layered = areas::MADE_UP.replace(
                "[board.areas.at.hook]",
                "[[board.areas.layers]]\nmaterial = \"words\"\nlabel = \"Words\"\n\n\
                 [[board.areas.layers]]\nmaterial = \"marks\"\nlabel = \"Marks\"\n\n\
                 [[board.areas.layers]]\nmaterial = \"words\"\nlabel = \"Words\"\n\n\
                 [board.areas.at.hook]",
            ) + "\n[materials.words]\nalbedo = \"textures/cards/back_albedo.jpg\"\nopacity = 1.0\n\
                 \n[materials.marks]\nalbedo = \"textures/cards/back_albedo.jpg\"\nopacity = 1.0\n";
            let look = Appearance::parse(&layered).unwrap();
            assert!(look.problems().is_empty(), "{:?}", look.problems());
            map.insert_resource(Appearances(vec![look]));
            map.world_mut().resource_mut::<WatchStatus>().table =
                Some(map_table(&["hook", "isles"], &[]));
            map.update();
            map.update();
            assert_eq!(
                map.world().resource::<MapLayers>().offered,
                ["Words", "Marks"]
            );
            let layers = |app: &mut App| {
                let mut q = app
                    .world_mut()
                    .query::<(&LayerOf, &Transform, &Visibility, &Pickable, &Mesh3d)>();
                let meshes = app.world().resource::<Assets<Mesh>>();
                let mut out: Vec<(String, f32, Visibility, bool)> = q
                    .iter(app.world())
                    .map(|(of, _, shown, pick, mesh)| {
                        let at = meshes.get(&mesh.0).unwrap();
                        let Some(bevy::mesh::VertexAttributeValues::Float32x3(p)) =
                            at.attribute(Mesh::ATTRIBUTE_POSITION)
                        else {
                            panic!("positions");
                        };
                        (of.0.clone(), p[0][1], *shown, *pick == Pickable::IGNORE)
                    })
                    .collect();
                out.sort_by(|a, b| a.1.total_cmp(&b.1));
                out
            };
            let drawn = layers(&mut map);
            let labels: Vec<&str> = drawn.iter().map(|l| l.0.as_str()).collect();
            assert_eq!(
                labels,
                ["Words", "Marks", "Words"],
                "in order, the last on top"
            );
            assert!(drawn.iter().all(|l| l.3), "never picked");
            assert!(drawn.windows(2).all(|w| w[0].1 < w[1].1));
            map.world_mut().resource_mut::<MapLayers>().flip("Words");
            map.update();
            let shown: Vec<(String, Visibility)> =
                layers(&mut map).into_iter().map(|l| (l.0, l.2)).collect();
            assert_eq!(
                shown,
                [
                    ("Words".to_string(), Visibility::Hidden),
                    ("Marks".to_string(), Visibility::Inherited),
                    ("Words".to_string(), Visibility::Hidden)
                ]
            );
            map.world_mut().resource_mut::<WatchStatus>().table = None;
            map.update();
            assert!(map.world().resource::<MapLayers>().offered.is_empty());
            assert!(
                !map.world().resource::<MapLayers>().shows("Words"),
                "for the run"
            );
        }

        /// The pieces on the map are a layer too, the last offered: hidden, none is seen, nor a
        /// part of one, though each is still where it was; and shown again, all are.
        #[test]
        fn the_pieces_on_a_map_hide_by_their_layers_label() {
            use bevy::camera::visibility::VisibilityPlugin;
            let mut map = app();
            map.init_asset::<bevy::mesh::skinning::SkinnedMeshInverseBindposes>()
                .add_plugins(VisibilityPlugin);
            let look = areas::MADE_UP.replace(
                "[board.areas.at.hook]",
                "[board.areas.pieces]\nlabel = \"Men\"\nicon = \"men.png\"\n\n\
                 [board.areas.at.hook]",
            );
            let look = Appearance::parse(&look).unwrap();
            assert!(look.problems().is_empty(), "{:?}", look.problems());
            map.insert_resource(Appearances(vec![look]));
            map.world_mut().resource_mut::<WatchStatus>().table = Some(map_table(
                &["hook", "isles"],
                &[("hook", &[("man", "red")]), ("isles", &[("man", "red")])],
            ));
            for _ in 0..3 {
                map.update();
            }
            let layers = map.world().resource::<MapLayers>();
            assert_eq!(layers.offered, ["Men"]);
            assert_eq!(layers.pieces.as_deref(), Some("Men"));
            let seen = |app: &mut App| -> (usize, usize) {
                let mut q = app.world_mut().query_filtered::<Entity, With<PieceAt>>();
                let all: Vec<Entity> = q.iter(app.world()).collect();
                let mut parts = Vec::new();
                for piece in &all {
                    parts.push(*piece);
                    let mut at = parts.len() - 1;
                    while at < parts.len() {
                        if let Some(children) = app.world().get::<Children>(parts[at]) {
                            parts.extend(children.iter());
                        }
                        at += 1;
                    }
                }
                let shown = parts
                    .iter()
                    .filter_map(|e| app.world().get::<InheritedVisibility>(*e))
                    .filter(|v| v.get())
                    .count();
                (all.len(), shown)
            };
            let (pieces, shown) = seen(&mut map);
            assert_eq!(pieces, 2);
            assert!(shown >= 2);
            map.world_mut().resource_mut::<MapLayers>().flip("Men");
            map.update();
            assert_eq!(seen(&mut map), (2, 0));
            map.world_mut().resource_mut::<MapLayers>().flip("Men");
            map.update();
            map.update();
            assert_eq!(seen(&mut map), (2, shown));
        }

        /// Where the look says ice may come, an area's sheet of ice is frost along its rim; the
        /// view's badge ices it over whole, creeping in from the rim once the board is built,
        /// and its going takes it back out to the rim. An area the look leaves out has ice only
        /// while the view marks it.
        #[test]
        fn an_area_ices_over_by_the_views_badge_and_is_frost_along_its_rim_until_then() {
            use crate::ice::{CREEP, IceMaterial, Sheet};
            let mut map = app();
            crate::ice::draw_in_test(&mut map);
            let iced = areas::MADE_UP.replace(
                "[board.areas.at.hook]",
                "[board.areas.ice]\nbadge = \"frozen\"\nareas = [\"hook\"]\n\
                 sound = \"sounds/thump.ogg\"\n\n[board.areas.at.hook]",
            );
            let look = Appearance::parse(&iced).unwrap();
            assert!(look.problems().is_empty(), "{:?}", look.problems());
            map.insert_resource(Appearances(vec![look]));
            let mut table = map_table(&["hook", "isles"], &[]);
            table.state.state.ext = serde_json::json!({"view": {"badges": {"isles": ["frozen"]}}});
            map.world_mut().resource_mut::<WatchStatus>().table = Some(table);
            map.update();
            map.update();
            let sheets = |app: &mut App| {
                let mut q = app
                    .world_mut()
                    .query::<(&Name, &Sheet, &MeshMaterial3d<IceMaterial>, &Pickable)>();
                let materials = app.world().resource::<Assets<IceMaterial>>();
                let mut out: Vec<(String, f32, f32, bool)> = q
                    .iter(app.world())
                    .map(|(name, s, m, pick)| {
                        let reach = materials.get(&m.0).unwrap().extension.reach;
                        let spot = name.as_str().trim_start_matches("Ice ").to_string();
                        (spot, s.to, reach.w, *pick == Pickable::IGNORE)
                    })
                    .collect();
                out.sort_by(|a, b| a.0.cmp(&b.0).then(a.2.total_cmp(&b.2)));
                out
            };
            let s = |spot: &str, to: f32, now: f32| (spot.to_string(), to, now, true);
            // The hook's rim frosted, the isles' two polygons iced over whole as the board is
            // built: no creeping.
            assert_eq!(
                sheets(&mut map),
                [
                    s("hook", 0.0, 0.0),
                    s("isles", 1.0, 1.0),
                    s("isles", 1.0, 1.0)
                ]
            );
            // The hook ices over and the isles thaw: each creeps from where it was, heard as a
            // move does it.
            assert!(heard(&mut map).is_empty());
            {
                let mut status = map.world_mut().resource_mut::<WatchStatus>();
                let table = status.table.as_mut().unwrap();
                table.state.state.ext =
                    serde_json::json!({"view": {"badges": {"hook": ["frozen"]}}});
                table.played = Some((2, default()));
            }
            map.update();
            assert_eq!(heard(&mut map), ["sounds/thump.ogg"]);
            let now = sheets(&mut map);
            assert_eq!(
                now.len(),
                1,
                "the isles have no ice the look gives them: {now:?}"
            );
            assert_eq!((now[0].0.as_str(), now[0].1), ("hook", 1.0));
            assert!(now[0].2 < 0.5, "it has only begun: {now:?}");
            let mut q = map.world_mut().query::<&mut Sheet>();
            for mut sheet in q.iter_mut(map.world_mut()) {
                sheet.hurry(CREEP);
            }
            map.update();
            assert_eq!(sheets(&mut map), [s("hook", 1.0, 1.0)]);
            // Another watch takes it all away.
            map.world_mut().resource_mut::<WatchStatus>().table = None;
            map.update();
            assert!(sheets(&mut map).is_empty());
        }

        /// An area the view marks burnt away has a pit in each of its polygons: open and cooled
        /// on the board as it is built, opening from its middle once a move burns it, heard then,
        /// lighting what is near; and closed again, its sheet gone, where the mark is taken back.
        #[test]
        fn an_area_burns_away_by_the_views_badge_and_closes_where_that_is_taken_back() {
            use crate::pit::{Mouth, OPENS, PitMaterial};
            let mut map = app();
            crate::pit::draw_in_test(&mut map);
            let burnt = areas::MADE_UP.replace(
                "[board.areas.at.hook]",
                "[board.areas.pit]\nbadge = \"burnt\"\n\
                 sound = \"sounds/thump.ogg\"\n\n[board.areas.at.hook]",
            );
            let look = Appearance::parse(&burnt).unwrap();
            assert!(look.problems().is_empty(), "{:?}", look.problems());
            map.insert_resource(Appearances(vec![look]));
            let badges = |list: serde_json::Value| serde_json::json!({"view": {"badges": list}});
            let mut table = map_table(&["hook", "isles"], &[]);
            table.state.state.ext = badges(serde_json::json!({"isles": ["burnt"]}));
            map.world_mut().resource_mut::<WatchStatus>().table = Some(table);
            map.update();
            map.update();
            // Each pit, how far it is going to open and has, how hot it is, and whether it is
            // out of a click's way.
            let pits = |app: &mut App| {
                let mut q = app
                    .world_mut()
                    .query::<(&Name, &Mouth, &MeshMaterial3d<PitMaterial>, &Pickable)>();
                let materials = app.world().resource::<Assets<PitMaterial>>();
                let mut out: Vec<(String, f32, f32, f32, bool)> = q
                    .iter(app.world())
                    .map(|(name, m, material, pick)| {
                        let now = materials.get(&material.0).unwrap().extension.now;
                        let spot = name.as_str().trim_start_matches("Pit ").to_string();
                        (spot, m.to, now.x, now.y, *pick == Pickable::IGNORE)
                    })
                    .collect();
                out.sort_by(|a, b| a.0.cmp(&b.0).then(a.2.total_cmp(&b.2)));
                out
            };
            let found = pits(&mut map);
            assert_eq!(found.len(), 2, "one in each of the isles: {found:?}");
            for (spot, to, open, hot, out_of_the_way) in &found {
                assert_eq!((spot.as_str(), *to, *open), ("isles", 1.0, 1.0));
                assert!(*hot < 0.5 && *out_of_the_way, "{found:?}");
            }
            let lamps = |app: &mut App| {
                let mut q = app.world_mut().query::<(&Name, &PointLight)>();
                q.iter(app.world())
                    .filter(|(name, _)| name.as_str() == "The pit's light")
                    .map(|(_, light)| light.intensity)
                    .collect::<Vec<f32>>()
            };
            assert!(lamps(&mut map).iter().all(|lumens| *lumens > 0.0));
            assert_eq!(lamps(&mut map).len(), 2);
            assert!(heard(&mut map).is_empty());
            // A move burns the hook, too: it opens from nothing, at its hottest, and is heard.
            let burn = |app: &mut App, list: serde_json::Value, seq: u64| {
                let mut status = app.world_mut().resource_mut::<WatchStatus>();
                let table = status.table.as_mut().unwrap();
                table.state.state.ext = badges(list);
                table.played = Some((seq, default()));
            };
            burn(
                &mut map,
                serde_json::json!({"isles": ["burnt"], "hook": ["burnt"]}),
                2,
            );
            map.update();
            assert_eq!(heard(&mut map), ["sounds/thump.ogg"]);
            let found = pits(&mut map);
            assert_eq!(
                (found.len(), found[0].0.as_str(), found[0].1),
                (3, "hook", 1.0)
            );
            assert!(found[0].2 < 0.5 && found[0].3 == 1.0, "{found:?}");
            let hurry = |app: &mut App| {
                let mut q = app.world_mut().query::<&mut Mouth>();
                for mut mouth in q.iter_mut(app.world_mut()) {
                    mouth.hurry(OPENS);
                }
            };
            hurry(&mut map);
            map.update();
            assert_eq!(pits(&mut map)[0].2, 1.0);
            // An earlier position without it: it closes, its sheet kept until it has, and then
            // gone, with its light.
            burn(&mut map, serde_json::json!({"isles": ["burnt"]}), 3);
            map.update();
            let found = pits(&mut map);
            assert_eq!((found.len(), found[0].1), (3, 0.0), "{found:?}");
            hurry(&mut map);
            map.update();
            map.update();
            let found = pits(&mut map);
            assert!(found.iter().all(|p| p.0 == "isles"), "{found:?}");
            assert_eq!((found.len(), lamps(&mut map).len()), (2, 2));
            assert!(heard(&mut map).is_empty(), "closing makes no sound");
            // Another watch takes it all away.
            map.world_mut().resource_mut::<WatchStatus>().table = None;
            map.update();
            assert!(pits(&mut map).is_empty() && lamps(&mut map).is_empty());
        }

        #[test]
        fn a_mark_is_a_dot_of_its_own_material_and_may_have_a_ring() {
            let named = |app: &mut App| {
                let mut q = app.world_mut().query::<&Name>();
                let mut out: Vec<String> = q
                    .iter(app.world())
                    .map(|n| n.as_str().to_string())
                    .filter(|n| n.starts_with("Mark"))
                    .collect();
                out.sort();
                out
            };
            let mut app = with_own_look("ring-pull");
            app.world_mut().resource_mut::<WatchStatus>().table =
                Some(grid_table("ring-pull", &[]));
            app.update();
            assert_eq!(
                named(&mut app),
                ["Mark's ring of gold", "Marks", "Marks of chalk"]
            );
            // A game whose look marks nothing has no marks.
            let mut app = with_own_look("ring-pull");
            app.world_mut().resource_mut::<WatchStatus>().table =
                Some(grid_table("plain-pull", &[]));
            app.update();
            assert!(named(&mut app).is_empty());
        }

        #[test]
        fn a_mark_groups_by_material_and_rings_only_where_it_says() {
            let mark = |at: &str, material: Option<&str>, ring: Option<&str>| Mark {
                at: at.into(),
                material: material.map(Into::into),
                ring: ring.map(Into::into),
            };
            let marks = [
                mark("a1", None, None),
                mark("b1", Some("chalk"), None),
                mark("c1", Some("chalk"), Some("gold")),
                mark("z9", None, Some("gold")),
            ];
            let at = |id: &str| match id {
                "a1" => Some(Vec2::new(0.0, 0.0)),
                "b1" => Some(Vec2::new(1.0, 0.0)),
                "c1" => Some(Vec2::new(2.0, 0.0)),
                _ => None,
            };
            let (dots, rings) = mark_groups(&marks, at);
            assert_eq!(dots[&None], [Vec2::new(0.0, 0.0)]);
            assert_eq!(
                dots[&Some("chalk".to_string())],
                [Vec2::new(1.0, 0.0), Vec2::new(2.0, 0.0)]
            );
            assert_eq!(dots.len(), 2);
            assert_eq!(
                rings["gold"],
                [Vec2::new(2.0, 0.0)],
                "not a position the board has"
            );
            assert_eq!(rings.len(), 1);
        }

        #[test]
        fn every_like_piece_of_a_store_is_lit_and_the_one_taken_is_the_one_that_moves() {
            use crate::net::api::{Gesture, LegalSelection, Selections};
            use crate::play::Turn;

            let mut app = with_looks();
            let white: &[(&str, &str)] = &[("pebble", "white")];
            let cells: &[(&str, &[(&str, &str)])] = &[("a3", white), ("b3", white), ("c3", white)];
            let mut table = grid_table("pebble-store", cells);
            table.info.board.regions = [(
                "row".to_string(),
                vec!["a3".into(), "b3".into(), "c3".into()],
            )]
            .into();
            app.world_mut().resource_mut::<WatchStatus>().table = Some(table);
            app.world_mut().resource_mut::<ShowLegalMoves>().0 = true;
            app.update();
            // The server names the row's first pebble only, whichever is meant.
            let take = |to: &str| LegalSelection {
                notation: format!("P{to}"),
                action: "place".into(),
                from: Some("a3".into()),
                to: Some(to.into()),
                gestures: vec![Gesture::pos("a3"), Gesture::pos(to)],
                ..Default::default()
            };
            let mut turn = Turn::new(1);
            turn.answered(Selections {
                seat: 1,
                ply: 3,
                made: vec![],
                options: vec![take("a1"), take("b1")],
                complete: false,
                may_end: false,
                state: None,
            });
            app.world_mut().resource_mut::<WatchStatus>().turn = Some(turn);
            app.update();
            let lit = |app: &mut App| {
                let mut q = app.world_mut().query_filtered::<&Cell, With<Lit>>();
                let mut out: Vec<String> = q.iter(app.world()).map(|c| c.id.clone()).collect();
                out.sort();
                out
            };
            assert_eq!(lit(&mut app), ["a3", "b3", "c3"], "every pebble of the row");
            let pebbles = |app: &mut App| {
                let mut q = app.world_mut().query::<(&PieceAt, Option<&Carry>, &Spot)>();
                let mut out: Vec<(String, Option<Carry>, String)> = q
                    .iter(app.world())
                    .map(|(at, carry, spot)| (at.cell.clone(), carry.copied(), spot.0.clone()))
                    .collect();
                out.sort_by(|a, b| a.0.cmp(&b.0));
                out
            };

            // The middle one taken: it is lifted, a click on it a click on the one named.
            app.world_mut()
                .resource_mut::<WatchStatus>()
                .turn
                .as_mut()
                .unwrap()
                .take_alike("a3", "b3");
            app.update();
            let now = pebbles(&mut app);
            assert!(now[0].1.is_none() && now[2].1.is_none(), "{now:?}");
            assert!(matches!(now[1].1, Some(Carry::Held { .. })), "{now:?}");
            assert_eq!(now[1].2, "a3");
            assert_eq!(lit(&mut app), ["a1", "b1"]);

            // Put on a1: the middle one goes there, the move the one the server listed.
            let mut watch = app.world_mut().resource_mut::<WatchStatus>();
            let turn = watch.turn.as_mut().unwrap();
            turn.gesture(&Gesture::pos("a1"));
            assert_eq!(turn.made_notations(), ["Pa1"]);
            app.update();
            let now = pebbles(&mut app);
            let layout = Layout::new(&grid_table("pebble-store", cells).info.board.positions);
            let Some(Carry::Put(put)) = now[1].1 else {
                panic!("not put down: {now:?}");
            };
            assert_eq!(put.translation.xz(), layout.centres["a1"].xz());
            assert!(now[0].1.is_none() && now[2].1.is_none(), "{now:?}");
        }

        #[test]
        fn a_piece_picked_up_is_held_then_put_where_it_goes_and_its_arrow_shown_where_it_lands() {
            use crate::net::api::{Gesture, LegalSelection, Selections};
            use crate::play::Turn;

            let mut app = with_looks();
            app.insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
                Duration::from_millis(16),
            ));
            let cells: &[(&str, &[(&str, &str)])] = &[("a1", &[("queen", "white")])];
            app.world_mut().resource_mut::<WatchStatus>().table =
                Some(grid_table("amazons", cells));
            app.update();
            let shoot = |to: &str, aim: &str| LegalSelection {
                notation: format!("a1-{to}/{aim}"),
                action: "move".into(),
                to: Some(to.into()),
                from: Some("a1".into()),
                piece: None,
                aim: Some(aim.into()),
                gestures: vec![Gesture::pos("a1"), Gesture::pos(to), Gesture::pos(aim)],
                captures: Vec::new(),
                converts_to: Default::default(),
                path: Vec::new(),
            };
            let mut turn = Turn::new(1);
            turn.answered(Selections {
                seat: 1,
                ply: 3,
                made: vec![],
                options: vec![shoot("a2", "a3"), shoot("a2", "a1"), shoot("b2", "c3")],
                complete: false,
                may_end: false,
                state: None,
            });
            let click = |app: &mut App, at: &str| {
                let mut watch = app.world_mut().resource_mut::<WatchStatus>();
                watch.turn.as_mut().unwrap().gesture(&Gesture::pos(at));
                app.update();
            };
            app.world_mut().resource_mut::<WatchStatus>().turn = Some(turn);
            app.update();
            let mut kits = app.world_mut().query::<&Kit>();
            let kit = kits.single(app.world()).unwrap();
            let arrow = kit.pieces["arrow"].clone();
            let queen = |app: &mut App| {
                let mut q = app.world_mut().query::<(&PieceAt, Option<&Carry>, &Spot)>();
                let (_, carry, spot) = q.single(app.world()).unwrap();
                (carry.copied(), spot.0.clone())
            };
            let lit = |app: &mut App| {
                let mut q = app.world_mut().query_filtered::<&Cell, With<Lit>>();
                let mut out: Vec<String> = q.iter(app.world()).map(|c| c.id.clone()).collect();
                out.sort();
                out
            };
            assert_eq!(queen(&mut app), (None, "a1".into()));
            assert!(
                lit(&mut app).is_empty(),
                "nothing is lit before a piece is picked up"
            );

            // Picked up: held over its space, and where it may go lit.
            click(&mut app, "a1");
            assert!(matches!(queen(&mut app).0, Some(Carry::Held { .. })));
            assert_eq!(lit(&mut app), ["a2", "b2"]);

            // Put down: standing where it goes, a click on it a click there, and what it may
            // shoot at lit, the space it left among them.
            click(&mut app, "a2");
            let layout = Layout::new(&grid_table("amazons", cells).info.board.positions);
            let (carry, spot) = queen(&mut app);
            let Some(Carry::Put(put)) = carry else {
                panic!("not put down: {carry:?}");
            };
            assert_eq!(put.translation.xz(), layout.centres["a2"].xz());
            assert_eq!(spot, "a2");
            // Carried there once: a change elsewhere (the pointer moving) does not set it off
            // again.
            let mut q = app.world_mut().query::<(&PieceAt, &crate::hand::Travel)>();
            assert_eq!(q.iter(app.world()).count(), 1, "on its way");
            for _ in 0..30 {
                app.update();
            }
            app.world_mut().resource_mut::<Hovering>().0 = Some("a3".into());
            app.update();
            let mut q = app
                .world_mut()
                .query::<(&PieceAt, &crate::hand::Travel, &Transform)>();
            let (_, trip, t) = q.single(app.world()).unwrap();
            assert!(trip.secs > crate::hand::ACROSS + crate::hand::LOWER);
            assert_eq!(*t, put, "and there it stays");
            app.world_mut().resource_mut::<Hovering>().0 = None;
            app.update();
            assert_eq!(lit(&mut app), ["a1", "a3"]);
            // Where an arrow lands is lit plainly: it takes nothing.
            let mut tones = app.world_mut().query_filtered::<&Tone, With<Lit>>();
            assert!(tones.iter(app.world()).all(|t| *t == Tone::Plain));

            // Nothing is held for the arrow, and the pointer stays a hand; over a space it may
            // land on, a see-through one lies there, on the board the queen left.
            let mut held = app.world_mut().query_filtered::<(), With<Held>>();
            assert_eq!(held.iter(app.world()).count(), 0, "no arrow held");
            app.world_mut().resource_mut::<Hovering>().0 = Some("a1".into());
            app.update();
            let mut ghosts = app.world_mut().query_filtered::<(
                &Mesh3d,
                &MeshMaterial3d<StandardMaterial>,
                &Transform,
            ), With<Ghost>>();
            let (mesh, material, t) = ghosts.single(app.world()).unwrap();
            assert_eq!(mesh.0, arrow.mesh);
            assert_eq!(Some(&material.0), arrow.ghost.as_ref());
            assert!(
                (t.translation.y - (SURFACE - arrow.foot)).abs() < 2e-4,
                "on the board"
            );

            // Shot: nothing more is held, and the arrow waits to be confirmed.
            app.world_mut().resource_mut::<Hovering>().0 = None;
            click(&mut app, "a1");
            {
                let mut watch = app.world_mut().resource_mut::<WatchStatus>();
                let turn = watch.turn.as_mut().unwrap();
                turn.answered(Selections {
                    complete: true,
                    may_end: false,
                    state: None,
                    ..Selections {
                        seat: 1,
                        ply: 3,
                        made: vec![],
                        options: vec![],
                        complete: false,
                        may_end: false,
                        state: None,
                    }
                });
            }
            app.update();
            let mut held = app.world_mut().query_filtered::<(), With<Held>>();
            assert_eq!(held.iter(app.world()).count(), 0);
            let mut ghosts = app.world_mut().query_filtered::<(), With<Ghost>>();
            assert_eq!(ghosts.iter(app.world()).count(), 1);
            assert!(matches!(queen(&mut app).0, Some(Carry::Put(_))));

            // Sent: the arrow is shown solid at once, in its own red, without waiting for the
            // server.
            let sent = app
                .world_mut()
                .resource_mut::<WatchStatus>()
                .turn
                .as_mut()
                .unwrap()
                .submit();
            assert!(sent.is_some());
            app.update();
            let mut q = app
                .world_mut()
                .query_filtered::<&MeshMaterial3d<StandardMaterial>, With<Sent>>();
            let solid = q.single(app.world()).unwrap();
            assert_eq!(Some(&solid.0), arrow.material.as_ref());

            // Played: each piece is where it was shown, neither dropped in again.
            let mut watch = app.world_mut().resource_mut::<WatchStatus>();
            watch.turn = None;
            watch.table.as_mut().unwrap().apply(&Event::Move {
                by: None,
                impulse: 0,
                made_for: false,
                played: Default::default(),
                seq: 2,
                state: stacks(
                    2,
                    &[("a2", &[("queen", "white")]), ("a1", &[("arrow", "white")])],
                ),
            });
            app.update();
            assert_eq!(
                pieces(&mut app),
                [("a1".to_string(), false), ("a2".to_string(), false)]
            );
        }

        /// Blooms on a 3×3 grid, Warm (red, yellow) against Cool (blue, black), a capture's
        /// count of four winning, with these stones (each a cell and a color) and counts.
        fn captures_table(stones: &[(&str, &str)], warm: u32, cool: u32) -> Table {
            let mut table = grid_table("blooms", &[]);
            table.info.seats = [
                (1, "red", ["red", "yellow"]),
                (2, "blue", ["blue", "black"]),
            ]
            .map(|(seat, word, colors)| SeatDef {
                seat,
                color: word.into(),
                label: word.into(),
                colors: colors.map(String::from).to_vec(),
            })
            .to_vec();
            table.info.pieces = ["red", "yellow", "blue", "black"]
                .map(|c| crate::net::api::PieceDef {
                    id: c.into(),
                    color: c.into(),
                    ..Default::default()
                })
                .to_vec();
            table.info.counters = vec![crate::net::api::Counter {
                id: "captured".into(),
                label: "Captured".into(),
                max: 4,
            }];
            table.state = captures_state(1, stones, warm, cool);
            table
        }

        fn captures_state(seq: u64, stones: &[(&str, &str)], warm: u32, cool: u32) -> GameState {
            let cells: Vec<(&str, &[(&str, &str)])> = stones
                .iter()
                .map(|(cell, color)| {
                    let one: &[(&str, &str)] = match *color {
                        "red" => &[("red", "red")],
                        "yellow" => &[("yellow", "yellow")],
                        "blue" => &[("blue", "blue")],
                        _ => &[("black", "black")],
                    };
                    (*cell, one)
                })
                .collect();
            let mut state = stacks(seq, &cells);
            state.state.reserves = serde_json::json!({
                "red": {"captured": warm},
                "blue": {"captured": cool},
            });
            state
        }

        fn in_trays(app: &mut App) -> Vec<(InTray, String, Transform)> {
            let mut q = app.world_mut().query::<(&InTray, &Name, &Rest)>();
            let mut out: Vec<_> = q
                .iter(app.world())
                .map(|(t, n, r)| (*t, n.to_string(), r.0))
                .collect();
            out.sort_by_key(|(t, ..)| (t.seat, t.index));
            out
        }

        #[test]
        fn stones_captured_are_carried_one_after_another_to_their_captors_tray() {
            let mut app = with_looks();
            app.insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
                Duration::from_millis(16),
            ));
            let before = [("a1", "blue"), ("b1", "black"), ("c3", "red")];
            app.world_mut().resource_mut::<WatchStatus>().table =
                Some(captures_table(&before, 0, 0));
            app.update();
            let mut trays = app.world_mut().query::<&Name>();
            let count = trays
                .iter(app.world())
                .filter(|n| n.starts_with("Tray of seat"))
                .count();
            assert_eq!(count, 2, "a tray for each seat");
            assert!(in_trays(&mut app).is_empty());

            // Warm plays b2 and captures a1 and b1.
            let after = [("b2", "yellow"), ("c3", "red")];
            let mut watch = app.world_mut().resource_mut::<WatchStatus>();
            watch.table.as_mut().unwrap().apply(&Event::Move {
                by: None,
                impulse: 0,
                made_for: false,
                played: Default::default(),
                seq: 2,
                state: captures_state(2, &after, 2, 0),
            });
            app.update();
            let held = in_trays(&mut app);
            assert_eq!(held.len(), 2, "{held:?}");
            assert!(held.iter().all(|(t, ..)| t.seat == 0), "Warm's tray");
            assert!(held[0].1.starts_with("blue") && held[1].1.starts_with("black"));
            // In front of Warm (the player's side, +z), beyond the board, in two squares.
            let (first, second) = (held[0].2.translation, held[1].2.translation);
            assert!(first.z > 0.04 && first.y < BOARD_HEIGHT, "{first}");
            assert!(first.distance(second) > 0.01);
            let mut q = app.world_mut().query::<(&InTray, &Route, &Carry)>();
            let mut routes: Vec<(usize, Route)> = q
                .iter(app.world())
                .map(|(t, r, c)| {
                    assert!(matches!(c, Carry::Put(_)));
                    (t.index, *r)
                })
                .collect();
            routes.sort_by_key(|(i, _)| *i);
            assert_eq!(routes[0].1.lands, Some(Cue::Capture));
            assert!(routes[1].1.delay > routes[0].1.delay, "one after another");
            // Nothing else changed: two stones left on the board.
            let mut on_board = app.world_mut().query::<&PieceAt>();
            assert_eq!(on_board.iter(app.world()).count(), 2);

            // In a second or so both are in the tray.
            for _ in 0..80 {
                app.update();
            }
            let mut q = app.world_mut().query::<(&InTray, &Transform, &Rest)>();
            for (_, t, rest) in q.iter(app.world()) {
                assert_eq!(*t, rest.0);
            }

            // Taken back: the last one out.
            let mut watch = app.world_mut().resource_mut::<WatchStatus>();
            watch.table.as_mut().unwrap().apply(&Event::State {
                reason: "undo".into(),
                state: captures_state(3, &after, 1, 0),
                seats: vec![],
                lobby: false,
                host_seat: None,
            });
            app.update();
            app.update();
            let held = in_trays(&mut app);
            assert_eq!(held.len(), 1);
            assert_eq!(held[0].0.index, 0);
        }

        #[test]
        fn a_game_opened_with_captures_made_has_them_in_the_trays_already() {
            let mut app = with_looks();
            app.world_mut().resource_mut::<WatchStatus>().table =
                Some(captures_table(&[("b2", "red")], 3, 1));
            app.update();
            app.update();
            let held = in_trays(&mut app);
            let names: Vec<(usize, &str)> = held
                .iter()
                .map(|(t, n, _)| (t.seat, n.split(' ').next().unwrap()))
                .collect();
            assert_eq!(
                names,
                [(0, "blue"), (0, "black"), (0, "blue"), (1, "red")],
                "the other seat's colors by turns"
            );
            // Lying in them, not on their way.
            let mut q = app
                .world_mut()
                .query_filtered::<(), (With<InTray>, With<Carry>)>();
            assert_eq!(q.iter(app.world()).count(), 0);
        }

        #[test]
        fn a_tray_is_made_of_the_boards_wood_and_changes_with_it() {
            let mut app = with_looks();
            app.world_mut().resource_mut::<WatchStatus>().table =
                Some(captures_table(&[("b2", "red")], 0, 0));
            app.update();
            let mut q = app
                .world_mut()
                .query::<(&Name, &MeshMaterial3d<StandardMaterial>)>();
            let tray = q
                .iter(app.world())
                .find(|(n, _)| n.as_str() == "Tray of seat 1")
                .map(|(_, m)| m.0.clone())
                .expect("a tray");
            let mut kits = app.world_mut().query::<&Kit>();
            let kit = kits.single(app.world()).unwrap();
            let rebuilt = kit.woodwork.iter().find(|(h, _)| *h == tray);
            assert!(
                rebuilt.is_some_and(|(_, spec)| spec.is_board_wood()),
                "built again when another wood is chosen"
            );
        }

        /// Tak on a 3×3 grid: white (this client's) and black, flat and standing stones from
        /// one pool and the capstone from another, with these stacks and what each seat has
        /// left (stones, capstones).
        fn tak_table(
            cells: &[(&str, &[(&str, &str)])],
            white: (u32, u32),
            black: (u32, u32),
        ) -> Table {
            use crate::net::api::PieceDef;
            let mut table = grid_table("tak-5x5", cells);
            table.info.pieces = [
                ("cap", "cap", false),
                ("flat", "stone", true),
                ("wall", "stone", false),
            ]
            .map(|(id, pool, coverable)| PieceDef {
                id: id.into(),
                pool: pool.into(),
                coverable,
                ..Default::default()
            })
            .to_vec();
            table.info.reserves = [("stone", 3), ("cap", 1)]
                .map(|(k, v)| (k.to_string(), v))
                .into();
            table.state.state.reserves = serde_json::json!({
                "white": {"stone": white.0, "cap": white.1},
                "black": {"stone": black.0, "cap": black.1},
            });
            table.game.seats = vec![crate::net::api::GameSeat {
                seat: 1,
                color: "white".into(),
                name: "Ana".into(),
                bot: String::new(),
                yours: true,
            }];
            table.state.ply = 4;
            table
        }

        fn tak_turn(options: Vec<crate::net::api::LegalSelection>) -> Turn {
            let mut turn = Turn::new(1);
            turn.answered(crate::net::api::Selections {
                seat: 1,
                ply: 4,
                made: vec![],
                options,
                complete: false,
                may_end: false,
                state: None,
            });
            turn
        }

        fn option(
            gestures: &[(&str, &str)],
            from: Option<&str>,
        ) -> crate::net::api::LegalSelection {
            crate::net::api::LegalSelection {
                notation: "m".into(),
                action: "x".into(),
                to: None,
                from: from.map(Into::into),
                piece: gestures
                    .iter()
                    .find(|(k, _)| *k == "piece")
                    .map(|(_, v)| v.to_string()),
                aim: None,
                gestures: gestures
                    .iter()
                    .map(|(k, v)| Gesture {
                        kind: k.to_string(),
                        value: v.to_string(),
                    })
                    .collect(),
                captures: Vec::new(),
                converts_to: Default::default(),
                path: Vec::new(),
            }
        }

        fn supply(app: &mut App) -> Vec<(String, String, usize, Option<String>)> {
            let mut q = app.world_mut().query::<(&InSupply, Option<&Choice>)>();
            let mut out: Vec<_> = q
                .iter(app.world())
                .map(|(s, c)| {
                    (
                        s.color.clone(),
                        s.pool.clone(),
                        s.index,
                        c.map(|c| c.0.value.clone()),
                    )
                })
                .collect();
            out.sort();
            out
        }

        #[test]
        fn a_piece_of_a_supply_says_its_kind_and_how_many_the_position_shown_has_left() {
            use bevy::ecs::system::RunSystemOnce;
            let mut app = with_looks();
            app.world_mut().resource_mut::<WatchStatus>().table =
                Some(tak_table(&[], (3, 1), (2, 0)));
            app.update();
            let mut q = app
                .world_mut()
                .query::<(Entity, &InSupply, Has<Pickable>)>();
            let mut own: Vec<(Entity, String)> = q
                .iter(app.world())
                .filter(|(_, _, pick)| *pick)
                .map(|(e, s, _)| (e, format!("{}/{}", s.color, s.pool)))
                .collect();
            own.sort_by(|a, b| a.1.cmp(&b.1));
            own.dedup_by(|a, b| a.1 == b.1);
            assert_eq!(own.len(), 2, "its two pools");
            let mut said = |entity: Entity| {
                app.world_mut()
                    .run_system_once(move |watch: Res<WatchStatus>, supplies: Supplies| {
                        supplies.of(watch.table.as_ref().unwrap(), entity)
                    })
                    .unwrap()
            };
            for (entity, source) in own {
                let (of, kind, left) = said(entity).unwrap();
                assert_eq!(of, source);
                let wanted = match source.as_str() {
                    "white/stone" => ("flat", 3),
                    _ => ("cap", 1),
                };
                assert_eq!((kind.as_str(), left), wanted, "{source}");
            }
            assert_eq!(said(Entity::PLACEHOLDER), None);
        }

        #[test]
        fn each_seat_has_what_it_has_left_beside_the_board_and_a_click_takes_from_its_own() {
            let mut app = with_looks();
            app.world_mut().resource_mut::<WatchStatus>().table =
                Some(tak_table(&[], (3, 1), (2, 0)));
            app.update();
            let shown = supply(&mut app);
            let count = |color: &str, pool: &str| {
                shown.iter().filter(|s| s.0 == color && s.1 == pool).count()
            };
            assert_eq!(
                [
                    count("white", "stone"),
                    count("white", "cap"),
                    count("black", "stone"),
                    count("black", "cap")
                ],
                [3, 1, 2, 0]
            );
            // The player's own take a flat stone, or the capstone; the other seat's nothing.
            for (color, pool, _, choice) in &shown {
                let wanted = match (color.as_str(), pool.as_str()) {
                    ("white", "stone") => Some("flat"),
                    ("white", "cap") => Some("cap"),
                    _ => None,
                };
                assert_eq!(choice.as_deref(), wanted, "{color} {pool}");
            }
            // Beside the board, not on it.
            let mut q = app.world_mut().query::<(&InSupply, &Transform)>();
            for (piece, t) in q.iter(app.world()) {
                assert!(t.translation.x.abs() > 0.06, "{piece:?} {}", t.translation);
            }
            use bevy::camera::primitives::MeshAabb;
            // The player's own are clicked on a box of their model's size, not on the model's
            // own triangles, which a ray passes through where they are smallest.
            let flat = assets::model_bounds("models/tak/flat.glb").unwrap();
            let mut q = app
                .world_mut()
                .query::<(&InSupply, Option<&SimplifiedMesh>)>();
            let boxes: Vec<(String, String, Option<Handle<Mesh>>)> = q
                .iter(app.world())
                .map(|(s, m)| (s.color.clone(), s.pool.clone(), m.map(|m| m.0.clone())))
                .collect();
            for (color, pool, hit) in &boxes {
                assert_eq!(hit.is_some(), color == "white", "{color} {pool}");
                if let (Some(hit), "stone") = (hit, pool.as_str()) {
                    let meshes = app.world().resource::<Assets<Mesh>>();
                    let aabb = meshes.get(hit).unwrap().get_aabb().unwrap();
                    let (lo, hi) = (aabb.min(), aabb.max());
                    assert!(Vec3::from(lo).distance(flat.0) < 1e-6, "{lo:?}");
                    assert!(Vec3::from(hi).distance(flat.1) < 1e-6, "{hi:?}");
                }
            }

            // A flat stone taken: one fewer in the line, the stone in hand over its place; the
            // wheel makes it a standing stone.
            let options = vec![
                option(&[("piece", "flat"), ("pos", "a1")], None),
                option(&[("piece", "wall"), ("pos", "a1")], None),
                option(&[("piece", "cap"), ("pos", "a1")], None),
            ];
            let mut watch = app.world_mut().resource_mut::<WatchStatus>();
            watch.turn = Some(tak_turn(options));
            watch.turn.as_mut().unwrap().gesture(&Gesture {
                kind: "piece".into(),
                value: "flat".into(),
            });
            app.update();
            let shown = supply(&mut app);
            assert_eq!(
                shown
                    .iter()
                    .filter(|s| s.0 == "white" && s.1 == "stone")
                    .count(),
                2
            );
            let mut q = app.world_mut().query::<(&FromBowl, &Carry, &Rest)>();
            let (held, carry, rest) = q.single(app.world()).unwrap();
            assert_eq!(
                (held.source.as_str(), held.piece.as_str()),
                ("white/stone", "flat")
            );
            assert!(matches!(carry, Carry::Held { .. }));
            assert!(
                rest.0.translation.x > 0.06,
                "over the supply: {}",
                rest.0.translation
            );
            let pools: HashMap<String, String> =
                [("flat", "stone"), ("wall", "stone"), ("cap", "cap")]
                    .map(|(a, b)| (a.to_string(), b.to_string()))
                    .into();
            let mut watch = app.world_mut().resource_mut::<WatchStatus>();
            watch.turn.as_mut().unwrap().wheel(true, &pools);
            app.update();
            let mut q = app.world_mut().query::<&FromBowl>();
            assert_eq!(q.single(app.world()).unwrap().piece, "wall");
        }

        #[test]
        fn a_stack_is_lifted_some_put_back_and_each_dropped_carried_where_it_goes() {
            let mut app = with_looks();
            let two: &[(&str, &str)] = &[("flat", "black"), ("flat", "white")];
            app.world_mut().resource_mut::<WatchStatus>().table =
                Some(tak_table(&[("b2", two)], (3, 1), (2, 0)));
            app.update();
            let options = vec![
                option(&[("pos", "b2"), ("count", "1"), ("pos", "b3")], Some("b2")),
                option(
                    &[("pos", "b2"), ("count", "2"), ("pos", "b3"), ("pos", "b3")],
                    Some("b2"),
                ),
                option(
                    &[("pos", "b2"), ("count", "2"), ("pos", "b3"), ("pos", "b1")],
                    Some("b2"),
                ),
            ];
            let mut watch = app.world_mut().resource_mut::<WatchStatus>();
            watch.turn = Some(tak_turn(options));
            watch.turn.as_mut().unwrap().gesture(&Gesture::pos("b2"));
            app.update();
            let carried = |app: &mut App| {
                let mut q = app.world_mut().query::<(&PieceAt, Option<&Carry>)>();
                let mut out: Vec<(usize, Option<Carry>)> = q
                    .iter(app.world())
                    .map(|(at, c)| (at.layer, c.copied()))
                    .collect();
                out.sort_by_key(|(l, _)| *l);
                out
            };
            let both = carried(&mut app);
            assert!(
                both.iter()
                    .all(|(_, c)| matches!(c, Some(Carry::Held { .. }))),
                "{both:?}"
            );
            // Dragged, the stack is held whole under the pointer, as it stands.
            use crate::drag::{Drag, Press};
            app.world_mut().resource_mut::<Drag>().0 = Some(Press {
                pointer: bevy::picking::pointer::PointerId::Mouse,
                spot: "b2".into(),
                before: None,
                left: true,
                carrying: true,
                beside: None,
            });
            app.update();
            let held = |app: &mut App| {
                let mut q = app.world_mut().query::<(&PieceAt, &Held)>();
                let mut out: Vec<(usize, f32)> = q
                    .iter(app.world())
                    .map(|(at, h)| (at.layer, h.lift))
                    .collect();
                out.sort_by_key(|(l, _)| *l);
                out
            };
            let lifts = held(&mut app);
            assert_eq!(lifts.len(), 2, "{lifts:?}");
            assert!(
                lifts[1].1 > lifts[0].1 + 0.003,
                "one on the other: {lifts:?}"
            );
            app.world_mut().resource_mut::<Drag>().0 = None;
            app.update();
            assert!(held(&mut app).is_empty());
            // The wheel leaves the bottom one on the board.
            let pools = HashMap::new();
            let mut watch = app.world_mut().resource_mut::<WatchStatus>();
            watch.turn.as_mut().unwrap().wheel(false, &pools);
            app.update();
            let one = carried(&mut app);
            assert_eq!(one[0].1, None);
            assert!(matches!(one[1].1, Some(Carry::Held { .. })));
            // Both again, then one dropped on b3: carried there; the other held over it, above.
            let mut watch = app.world_mut().resource_mut::<WatchStatus>();
            let turn = watch.turn.as_mut().unwrap();
            turn.wheel(true, &pools);
            turn.gesture(&Gesture::pos("b3"));
            app.update();
            let dropped = carried(&mut app);
            let (Some(Carry::Put(put)), Some(Carry::Over { at, .. })) =
                (dropped[0].1, dropped[1].1)
            else {
                panic!("{dropped:?}");
            };
            let b3 = Layout::new(
                &app.world()
                    .resource::<WatchStatus>()
                    .table
                    .as_ref()
                    .unwrap()
                    .info
                    .board
                    .positions,
            )
            .centres["b3"];
            assert!(put.translation.xz().distance(b3.xz()) < 0.003);
            assert!(at.translation.xz().distance(b3.xz()) < 0.003);
            assert!(
                at.translation.y > put.translation.y + 0.005,
                "held above it"
            );
        }

        #[test]
        fn a_unit_whose_moves_do_not_click_it_is_lifted_over_its_hex_and_carried() {
            let mut app = with_looks();
            let mut table = grid_table(
                "courtfall-1.0.0",
                &[("a1", &[("queen", "white")]), ("c3", &[("queen", "black")])],
            );
            table.game.seats = vec![crate::net::api::GameSeat {
                seat: 1,
                color: "white".into(),
                name: "Ana".into(),
                bot: String::new(),
                yours: true,
            }];
            app.world_mut().resource_mut::<WatchStatus>().table = Some(table);
            let act = |hex: &str, action: &str| {
                let mut o = option(&[("pos", hex), ("action", action)], Some("a1"));
                o.to = Some(hex.into());
                o.piece = Some("queen".into());
                o
            };
            let mut turn = tak_turn(vec![
                act("b1", "move"),
                act("b2", "move"),
                act("c3", "strike"),
            ]);
            turn.gesture(&Gesture::pos("a1"));
            assert_eq!(turn.lifted(), Some("a1"));
            app.world_mut().resource_mut::<WatchStatus>().turn = Some(turn);
            app.update();
            let queen = |app: &mut App| {
                let mut q = app
                    .world_mut()
                    .query::<(&PieceAt, Has<Held>, Option<&Carry>, &Pickable, &Spot)>();
                q.iter(app.world())
                    .find(|(at, ..)| at.cell == "a1")
                    .map(|(_, held, carry, pick, spot)| {
                        (
                            held,
                            carry.copied(),
                            *pick == Pickable::IGNORE,
                            spot.0.clone(),
                        )
                    })
                    .unwrap()
            };
            let lifted = |carry: Option<Carry>| matches!(carry, Some(Carry::Held { .. }));
            // Lifted over its hex, as a piece clicked is, and nothing under the pointer: a click
            // on it is a click on its hex.
            let (held, carry, ignored, spot) = queen(&mut app);
            assert!(!held && lifted(carry) && !ignored && spot == "a1");
            let ghosts = |app: &mut App| {
                let mut q = app.world_mut().query_filtered::<&Transform, With<Ghost>>();
                q.iter(app.world())
                    .map(|t| t.translation)
                    .collect::<Vec<_>>()
            };
            // Over an empty hex it may go to, a see-through queen there; over the unit it would
            // strike, none.
            app.world_mut().resource_mut::<Hovering>().0 = Some("b2".into());
            app.update();
            assert_eq!(ghosts(&mut app).len(), 1);
            app.world_mut().resource_mut::<Hovering>().0 = Some("c3".into());
            app.update();
            assert!(ghosts(&mut app).is_empty());
            // Still over its hex as the pointer moves.
            let (held, carry, ..) = queen(&mut app);
            assert!(!held && lifted(carry));
            // Moved: carried from over its hex to where it goes.
            app.world_mut().resource_mut::<Hovering>().0 = None;
            let mut watch = app.world_mut().resource_mut::<WatchStatus>();
            watch.turn.as_mut().unwrap().gesture(&Gesture::pos("b2"));
            app.update();
            let (held, carry, ignored, spot) = queen(&mut app);
            assert!(!held && !ignored && spot == "b2");
            let Some(Carry::Put(put)) = carry else {
                panic!("{carry:?}")
            };

            // Its second action, from where the first put it: picked up there, the same piece,
            // and carried on from there.
            let then = |hex: &str| {
                let mut o = option(&[("pos", hex), ("action", "move")], Some("b2"));
                o.to = Some(hex.into());
                o.piece = Some("queen".into());
                o
            };
            let mut watch = app.world_mut().resource_mut::<WatchStatus>();
            let turn = watch.turn.as_mut().unwrap();
            let made = turn.made.iter().map(|s| s.notation.clone()).collect();
            turn.answered(crate::net::api::Selections {
                seat: 1,
                ply: 4,
                made,
                options: vec![then("c2"), then("c1")],
                complete: false,
                may_end: true,
                state: None,
            });
            turn.gesture(&Gesture::pos("b2"));
            assert_eq!(turn.lifted(), Some("b2"));
            app.update();
            // The piece on a1, now on b2: lifted over b2, where it stands.
            match queen(&mut app) {
                (false, Some(Carry::Over { at, .. }), false, spot) => {
                    assert!(at.translation.xz().distance(put.translation.xz()) < 1e-6);
                    assert!(at.translation.y > put.translation.y);
                    assert_eq!(spot, "b2");
                }
                other => panic!("{other:?}"),
            }
            let mut watch = app.world_mut().resource_mut::<WatchStatus>();
            watch.turn.as_mut().unwrap().gesture(&Gesture::pos("c2"));
            app.update();
            let layout = Layout::new(
                &app.world()
                    .resource::<WatchStatus>()
                    .table
                    .as_ref()
                    .unwrap()
                    .info
                    .board
                    .positions,
            );
            match queen(&mut app) {
                (false, Some(Carry::Put(to)), false, _) => {
                    assert!(to.translation.xz().distance(layout.centres["c2"].xz()) < 1e-6);
                }
                other => panic!("{other:?}"),
            }
        }

        #[test]
        fn tints_are_tiles_and_a_stamp_and_the_drafts_stock_waits_beside_the_board() {
            let mut app = with_looks();
            let mut table = grid_table(
                "courtfall-1.0.0",
                &[("a1", &[("queen", "white")]), ("c1", &[("queen", "black")])],
            );
            table.state.state.ext = serde_json::json!({"view": {
                "tints": {"a1": "green", "b2": "eye", "c3": "zone-1"},
                "tiles_left": {"green": 2, "blue": 1, "red": 0},
            }});
            app.world_mut().resource_mut::<WatchStatus>().table = Some(table);
            app.update();
            let tinted = |app: &mut App| {
                let mut q = app.world_mut().query::<(&TintAt, Has<Cell>)>();
                let mut all: Vec<(String, String, bool)> = q
                    .iter(app.world())
                    .map(|(t, lit)| (t.cell.clone(), t.key.clone(), lit))
                    .collect();
                all.sort();
                all
            };
            // A tile on the green hex, lit as a cell is; a stamp on the Eye; a zone, which the
            // look does not draw, nothing.
            assert_eq!(
                tinted(&mut app),
                [
                    ("a1".to_string(), "green".to_string(), true),
                    ("b2".to_string(), "eye".to_string(), false)
                ]
            );
            // A unit on a tile stands on it.
            let (low, high) = assets::model_span("models/tile_hex.glb").unwrap();
            let shown = drawn(&mut app);
            let on_tile = shown[&("a1".to_string(), 0)].1.translation.y;
            let on_board = shown[&("c1".to_string(), 0)].1.translation.y;
            assert!((on_tile - on_board - (high - low)).abs() < 1e-6);
            let stock = |app: &mut App| {
                let mut q = app.world_mut().query::<(&InStock, &Transform)>();
                let mut all: Vec<(String, usize, Transform)> = q
                    .iter(app.world())
                    .map(|(s, t)| (s.kind.clone(), s.index, *t))
                    .collect();
                all.sort_by(|a, b| (&a.0, a.1).cmp(&(&b.0, b.1)));
                all
            };
            // The tiles still to draft, beside the board on the table, as many as are left.
            let left = stock(&mut app);
            let kinds: Vec<_> = left.iter().map(|(k, i, _)| (k.as_str(), *i)).collect();
            assert_eq!(kinds, [("blue", 0), ("green", 0), ("green", 1)]);
            assert!(left.iter().all(|(.., t)| t.translation.x < -0.05));
            assert!(left.iter().all(|(.., t)| t.translation.y < SURFACE));

            // Over a hex any of the tiles may be laid on: nothing under the pointer, since which
            // is not chosen yet.
            let lay = |kind: &str| {
                let mut o = option(&[("pos", "c2"), ("action", &format!("tile-{kind}"))], None);
                o.to = Some("c2".into());
                o.piece = Some(kind.into());
                o
            };
            app.world_mut().resource_mut::<WatchStatus>().turn =
                Some(tak_turn(vec![lay("green"), lay("blue")]));
            app.world_mut().resource_mut::<Hovering>().0 = Some("c2".into());
            app.update();
            let mut q = app.world_mut().query_filtered::<(), With<Ghost>>();
            assert_eq!(q.iter(app.world()).count(), 0, "no stone under the pointer");
            app.world_mut().resource_mut::<Hovering>().0 = None;

            // A tile taken from the stock: lifted over its place there, one fewer in the stock,
            // and only the hexes it may go on lit.
            let from_stock = |app: &mut App| {
                let mut q = app
                    .world_mut()
                    .query::<(&FromStock, Has<Held>, Option<&Carry>, &Mesh3d, &Rest)>();
                q.iter(app.world())
                    .map(|(f, held, carry, mesh, rest)| {
                        (f.clone(), held, carry.copied(), mesh.0.clone(), rest.0)
                    })
                    .collect::<Vec<_>>()
            };
            let mut lay_c1 = lay("green");
            lay_c1.to = Some("c1".into());
            lay_c1.gestures[0] = Gesture::pos("c1");
            app.world_mut().resource_mut::<WatchStatus>().turn =
                Some(tak_turn(vec![lay("green"), lay("blue"), lay_c1]));
            app.update();
            let mut q = app.world_mut().query::<(&InStock, &TakeToPlace)>();
            let takes: Vec<(String, Vec<Gesture>)> = q
                .iter(app.world())
                .map(|(s, t)| (s.kind.clone(), t.0.clone()))
                .collect();
            assert_eq!(takes.len(), 3, "each piece the player may take: {takes:?}");
            let green = takes.iter().find(|(k, _)| k == "green").unwrap().1.clone();
            let mut watch = app.world_mut().resource_mut::<WatchStatus>();
            let turn = watch.turn.as_mut().unwrap();
            assert_eq!(turn.take_to_place(&green), crate::play::Outcome::Changed);
            assert_eq!(
                turn.targets().into_iter().collect::<Vec<_>>(),
                ["c1", "c2"],
                "where a green tile may go"
            );
            app.update();
            let held = from_stock(&mut app);
            assert_eq!(held.len(), 1);
            assert_eq!(held[0].0.kind, "green");
            assert!(!held[0].1, "not under the pointer");
            assert!(matches!(held[0].2, Some(Carry::Held { .. })), "lifted");
            let place = left
                .iter()
                .find(|(k, i, _)| k == "green" && *i == 1)
                .unwrap()
                .2;
            assert!(
                held[0].4.translation.distance(place.translation) < 1e-6,
                "over the place it was taken from"
            );
            let server = app.world().resource::<AssetServer>();
            assert!(
                server
                    .get_path(held[0].3.id())
                    .is_some_and(|p| p.path().ends_with("tile_hex.glb"))
            );
            let kinds: Vec<_> = stock(&mut app).into_iter().map(|(k, ..)| k).collect();
            assert_eq!(
                kinds,
                ["blue", "green"],
                "the one in hand is out of the stock"
            );
            // Still in hand as the pointer goes over the board (the move shown again).
            app.world_mut().resource_mut::<Hovering>().0 = Some("c1".into());
            app.update();
            app.world_mut().resource_mut::<Hovering>().0 = None;
            app.update();
            assert_eq!(
                from_stock(&mut app).len(),
                1,
                "not taken for an aimed piece"
            );
            // Over a hex it may go on, a see-through tile there; over one it may not, none.
            let ghosts = |app: &mut App| {
                let mut q = app
                    .world_mut()
                    .query_filtered::<(&Transform, &Mesh3d), With<TileGhost>>();
                q.iter(app.world())
                    .map(|(t, m)| (t.translation, m.0.clone()))
                    .collect::<Vec<_>>()
            };
            app.world_mut().resource_mut::<Hovering>().0 = Some("c2".into());
            app.update();
            let shown = ghosts(&mut app);
            assert_eq!(shown.len(), 1);
            let layout = Layout::new(
                &app.world()
                    .resource::<WatchStatus>()
                    .table
                    .as_ref()
                    .unwrap()
                    .info
                    .board
                    .positions,
            );
            assert!(shown[0].0.xz().distance(layout.centres["c2"].xz()) < 1e-6);
            assert_eq!(shown[0].1, held[0].3, "the tile in hand's model");
            // In place of the cell's light there; the others it may go on still lit.
            let lit = |app: &mut App, id: &str| {
                let mut q = app.world_mut().query_filtered::<&Cell, With<Lit>>();
                q.iter(app.world()).any(|c| c.id == id)
            };
            assert!(!lit(&mut app, "c2"));
            assert!(lit(&mut app, "c1"));
            app.world_mut().resource_mut::<Hovering>().0 = Some("c1".into());
            app.update();
            let moved = ghosts(&mut app);
            assert_eq!(moved.len(), 1, "it follows the pointer");
            assert!(moved[0].0.xz().distance(layout.centres["c1"].xz()) < 1e-6);
            app.world_mut().resource_mut::<Hovering>().0 = Some("b2".into());
            app.update();
            assert!(ghosts(&mut app).is_empty(), "the Eye: not a target");
            app.world_mut().resource_mut::<Hovering>().0 = Some("b3".into());
            app.update();
            assert!(ghosts(&mut app).is_empty(), "nor where no green may go");
            app.world_mut().resource_mut::<Hovering>().0 = None;
            app.update();
            assert!(ghosts(&mut app).is_empty());
            // Laid with a click on a hex it may go on: carried there, not shown see-through.
            let mut watch = app.world_mut().resource_mut::<WatchStatus>();
            let turn = watch.turn.as_mut().unwrap();
            assert_eq!(turn.gesture(&Gesture::pos("c2")), crate::play::Outcome::Ask);
            assert_eq!(
                (turn.made[0].to.as_deref(), turn.made[0].piece.as_deref()),
                (Some("c2"), Some("green"))
            );
            app.update();
            let carried = from_stock(&mut app);
            assert_eq!(carried.len(), 1);
            assert_eq!(carried[0].0.cell.as_deref(), Some("c2"));
            assert!(!carried[0].1);
            assert!(matches!(carried[0].2, Some(Carry::Put(_))));
            let mut q = app.world_mut().query_filtered::<(), With<Ghost>>();
            assert_eq!(q.iter(app.world()).count(), 0);

            // Chosen on the panel instead (the hex, then the tile's button): carried from the
            // stock, and one fewer there.
            let mut turn = tak_turn(vec![lay("blue")]);
            turn.gesture(&Gesture::pos("c2"));
            turn.gesture(&Gesture {
                kind: "action".into(),
                value: "tile-blue".into(),
            });
            app.world_mut().resource_mut::<WatchStatus>().turn = Some(turn);
            app.update();
            let kinds: Vec<_> = stock(&mut app).into_iter().map(|(k, ..)| k).collect();
            assert_eq!(kinds, ["green", "green"]);
            let carried = from_stock(&mut app);
            assert_eq!(carried.len(), 1);
            assert_eq!(
                (carried[0].0.kind.as_str(), carried[0].0.cell.as_deref()),
                ("blue", Some("c2"))
            );
            let mut q = app.world_mut().query_filtered::<(), With<Ghost>>();
            assert_eq!(q.iter(app.world()).count(), 0);

            // Laid: the hex is tinted, and the stock as the view now counts it.
            let mut watch = app.world_mut().resource_mut::<WatchStatus>();
            watch.turn = None;
            let table = watch.table.as_mut().unwrap();
            table.state.state.ext = serde_json::json!({"view": {
                "tints": {"a1": "green", "b2": "eye", "c2": "blue"},
                "tiles_left": {"green": 2, "blue": 0, "red": 0},
            }});
            app.update();
            assert_eq!(tinted(&mut app).len(), 3);
            assert_eq!(stock(&mut app).len(), 2);
            assert!(
                from_stock(&mut app).is_empty(),
                "laid: the hex's own tile now"
            );
            // Once the draft is over the view counts nothing, and the stock is gone.
            let mut watch = app.world_mut().resource_mut::<WatchStatus>();
            let table = watch.table.as_mut().unwrap();
            table.state.state.ext = serde_json::json!({"view": {
                "tints": {"a1": "green", "c2": "blue"},
            }});
            app.update();
            assert!(stock(&mut app).is_empty());
            assert_eq!(tinted(&mut app).len(), 2, "the Eye covered");
        }

        #[test]
        fn fendos_pawns_in_stock_its_fences_and_a_fence_taken_from_the_bowl_and_put_down() {
            use crate::net::api::PieceDef;
            let mut app = with_looks();
            let mut table = grid_table("fendo", &[("b2", &[("piece", "white")])]);
            table.info.seats[1].color = "orange".into();
            table.info.pieces = vec![PieceDef {
                id: "piece".into(),
                pool: "piece".into(),
                coverable: true,
                ..Default::default()
            }];
            table.state.state.ext = serde_json::json!({"view": {
                "walls": [["a1", "b1"]],
                "seats": {
                    "1": {"counters": [{"id": "stock", "value": 2}]},
                    "2": {"counters": [{"id": "stock", "value": 1}]},
                },
            }});
            table.game.seats = vec![crate::net::api::GameSeat {
                seat: 1,
                color: "white".into(),
                name: "Ana".into(),
                bot: String::new(),
                yours: true,
            }];
            app.world_mut().resource_mut::<WatchStatus>().table = Some(table);
            app.update();
            // Each seat's pawns in stock beside the board; a click on the player's adds one.
            let shown = supply(&mut app);
            let white: Vec<_> = shown.iter().filter(|s| s.0 == "white").collect();
            assert_eq!(white.len(), 2);
            assert!(white.iter().all(|s| s.3.as_deref() == Some("add")));
            assert_eq!(shown.iter().filter(|s| s.0 == "orange").count(), 1);
            // The bowl both take fences from, and the position's fence between a1 and b1.
            let mut q = app.world_mut().query::<&TakeUp>();
            let sides: Vec<Gesture> = q.single(app.world()).unwrap().0.clone();
            assert_eq!(sides.len(), 4);
            let mut q = app.world_mut().query::<(&WallAt, &Transform)>();
            let (wall, at) = q.single(app.world()).unwrap();
            assert_eq!(wall.0, "a1|b1");
            let layout = Layout::new(
                &app.world()
                    .resource::<WatchStatus>()
                    .table
                    .as_ref()
                    .unwrap()
                    .info
                    .board
                    .positions,
            );
            let between = (layout.centres["a1"] + layout.centres["b1"]) / 2.0;
            assert!(at.translation.xz().distance(between.xz()) < 1e-5);

            // Over an empty square before a pawn is taken: nothing shown; with one in hand, a
            // see-through pawn, not the generic stone.
            let adds = vec![
                option(&[("action", "add"), ("pos", "a3")], None),
                option(&[("action", "add"), ("pos", "c3")], None),
            ];
            let mut adds: Vec<_> = adds
                .into_iter()
                .map(|mut o| {
                    o.to = Some(o.gestures[1].value.clone());
                    o
                })
                .collect();
            // And the piece's own move, so adding is a choice, not one made for the player.
            adds.push(option(&[("pos", "b2"), ("action", "fence-n")], Some("b2")));
            app.world_mut().resource_mut::<WatchStatus>().turn = Some(tak_turn(adds));
            app.world_mut().resource_mut::<Hovering>().0 = Some("a3".into());
            app.update();
            let mut q = app.world_mut().query_filtered::<(), With<Ghost>>();
            assert_eq!(q.iter(app.world()).count(), 0, "no stone under the pointer");
            let mut watch = app.world_mut().resource_mut::<WatchStatus>();
            watch.turn.as_mut().unwrap().gesture(&Gesture {
                kind: "action".into(),
                value: "add".into(),
            });
            app.update();
            let pawn = assets::path("models/chess/pawn.glb");
            let mut q = app.world_mut().query_filtered::<&Mesh3d, With<Ghost>>();
            let ghost = q.single(app.world()).unwrap().0.clone();
            let server = app.world().resource::<AssetServer>();
            assert_eq!(
                server.get_path(ghost.id()).map(|p| p.path().to_path_buf()),
                server
                    .get_path(
                        server
                            .load::<Mesh>(
                                GltfAssetLabel::Primitive {
                                    mesh: 0,
                                    primitive: 0
                                }
                                .from_asset(pawn)
                            )
                            .id()
                    )
                    .map(|p| p.path().to_path_buf())
            );
            app.world_mut().resource_mut::<Hovering>().0 = None;

            // The piece on b2 stays, a fence taken: it waits, the sides it may go on lit.
            let options = vec![
                option(&[("pos", "b2"), ("action", "fence-n")], Some("b2")),
                option(&[("pos", "b2"), ("action", "fence-e")], Some("b2")),
            ];
            let mut watch = app.world_mut().resource_mut::<WatchStatus>();
            watch.turn = Some(tak_turn(options));
            let turn = watch.turn.as_mut().unwrap();
            turn.gesture(&Gesture::pos("b2"));
            turn.take_up(&sides);
            app.update();
            // Lifted over the bowl, as a stone taken from one is, and nothing under the pointer.
            let mut q = app
                .world_mut()
                .query::<(&HeldFence, &Carry, &Rest, Has<Held>)>();
            let (fence, carry, rest, held) = q.single(app.world()).unwrap();
            assert_eq!(fence.0, None);
            assert!(matches!(carry, Carry::Held { .. }) && !held);
            let rest = *rest;
            // The bowl, and the fence in hand, whose click puts it back as the bowl's does.
            let mut bowl = app
                .world_mut()
                .query_filtered::<&Transform, (With<TakeUp>, Without<HeldFence>)>();
            let bowl = bowl.single(app.world()).unwrap().translation;
            let mut q = app.world_mut().query::<(&HeldFence, &TakeUp)>();
            assert_eq!(q.single(app.world()).unwrap().1.0.len(), sides.len());
            assert!(
                rest.0.translation.xz().distance(bowl.xz()) < 1e-5,
                "over the bowl: {} {bowl}",
                rest.0.translation
            );
            // Where it may go is not lit: nothing of the board is.
            let mut q = app.world_mut().query_filtered::<(), With<Lit>>();
            assert_eq!(q.iter(app.world()).count(), 0, "the sides are not lit");
            // The pointer near b2's east side aims there: a see-through fence on it.
            let layout_now = layout.clone();
            let east = (layout_now.centres["b2"] + layout_now.centres["c2"]) / 2.0;
            let surface = Vec3::Y * SURFACE;
            app.world_mut().resource_mut::<PointerOnBoard>().0 =
                Some((east + surface, east + surface + Vec3::Y));
            app.update();
            assert_eq!(
                app.world()
                    .resource::<SideAim>()
                    .choice
                    .as_ref()
                    .map(|c| c.value.as_str()),
                Some("fence-e")
            );
            let mut q = app
                .world_mut()
                .query_filtered::<(&Transform, &Visibility), With<FenceGhost>>();
            let (ghost, shown) = q.single(app.world()).unwrap();
            assert_eq!(*shown, Visibility::Inherited);
            assert!(ghost.translation.xz().distance(east.xz()) < 1e-5);
            // Far from every side: aimed nowhere.
            let far = layout_now.centres["a3"] + surface;
            app.world_mut().resource_mut::<PointerOnBoard>().0 = Some((far, far + Vec3::Y));
            app.update();
            assert_eq!(app.world().resource::<SideAim>().choice, None);
            // Put on the east side: carried to the side b2 shares with c2.
            let mut watch = app.world_mut().resource_mut::<WatchStatus>();
            watch.turn.as_mut().unwrap().gesture(&Gesture {
                kind: "action".into(),
                value: "fence-e".into(),
            });
            app.update();
            let mut q = app.world_mut().query::<(&HeldFence, &Carry)>();
            let (held, carry) = q.single(app.world()).unwrap();
            assert_eq!(held.0.as_deref(), Some("b2|c2"));
            let Carry::Put(to) = carry else {
                panic!("{carry:?}")
            };
            let side = (layout.centres["b2"] + layout.centres["c2"]) / 2.0;
            assert!(to.translation.xz().distance(side.xz()) < 1e-5);
        }

        #[test]
        fn a_stone_held_by_itself_waits_over_its_bowl_or_where_there_is_none_is_not_held() {
            // Go, with its bowls, and a game with no look of its own.
            for (id, bowl) in [("go-9x9", true), ("g", false)] {
                let mut app = with_looks();
                let mut table = grid_table(id, &[]);
                table.game.seats = vec![crate::net::api::GameSeat {
                    seat: 1,
                    color: "white".into(),
                    name: "Ana".into(),
                    bot: String::new(),
                    yours: true,
                }];
                app.world_mut().resource_mut::<WatchStatus>().table = Some(table);
                app.update();
                let mut options: Vec<_> = ["a1", "b2"]
                    .iter()
                    .map(|c| {
                        let mut o = option(&[("piece", "stone"), ("pos", c)], None);
                        o.to = Some(c.to_string());
                        o
                    })
                    .collect();
                options.push(option(&[("action", "pass")], None));
                app.world_mut().resource_mut::<WatchStatus>().turn = Some(tak_turn(options));
                app.update();
                // Nothing under the pointer: the pointer stays a hand.
                let mut q = app.world_mut().query_filtered::<(), With<Held>>();
                assert_eq!(q.iter(app.world()).count(), 0, "{id}: nothing held");
                let mut q = app.world_mut().query::<(Entity, &FromBowl, &Carry)>();
                let waiting: Vec<_> = q
                    .iter(app.world())
                    .map(|(e, f, c)| (e, f.clone(), *c))
                    .collect();
                if !bowl {
                    assert!(waiting.is_empty(), "{id}: no bowl, nothing held");
                    // Over a point a click places on, the see-through stone there says where.
                    app.world_mut().resource_mut::<Hovering>().0 = Some("b2".into());
                    app.update();
                    let mut q = app.world_mut().query_filtered::<(), With<Ghost>>();
                    assert_eq!(q.iter(app.world()).count(), 1, "{id}");
                    continue;
                }
                let [(stone, from, carry)] = waiting.as_slice() else {
                    panic!("{id}: a stone over its bowl: {waiting:?}")
                };
                assert_eq!((from.piece.as_str(), from.cell.as_deref()), ("stone", None));
                assert!(matches!(carry, Carry::Held { .. }), "{id}: lifted");
                let mut bowls = app.world_mut().query::<(&crate::bowls::Bowl, &Transform)>();
                let over = bowls
                    .iter(app.world())
                    .find(|(b, _)| b.0 == from.source)
                    .map(|(_, t)| t.translation)
                    .expect("its bowl");
                let rest = app.world().get::<Rest>(*stone).unwrap().0.translation;
                assert!(rest.xz().distance(over.xz()) < 1e-5, "{id}: over its bowl");
                // Clicked where it waits: nothing to put back, nothing done.
                let before = app.world().resource::<WatchStatus>().turn.clone();
                click_on(&mut app, *stone);
                assert_eq!(app.world().resource::<WatchStatus>().turn, before, "{id}");
                assert!(app.world().get_entity(*stone).is_ok(), "{id}: still there");
                // Placed on b2: carried there from over the bowl, solid, no ghost over it.
                let mut watch = app.world_mut().resource_mut::<WatchStatus>();
                let outcome = watch.turn.as_mut().unwrap().gesture(&Gesture::pos("b2"));
                assert_eq!(outcome, crate::play::Outcome::Ask, "{id}");
                app.update();
                let mut q = app.world_mut().query::<(Entity, &FromBowl, &Carry)>();
                let (placed, put, carry) = q.single(app.world()).unwrap();
                assert_eq!(placed, *stone, "{id}: the one that waited");
                assert_eq!(put.cell.as_deref(), Some("b2"), "{id}");
                assert!(matches!(carry, Carry::Put(_)), "{id}");
                let mut q = app.world_mut().query_filtered::<(), With<Ghost>>();
                assert_eq!(
                    q.iter(app.world()).count(),
                    0,
                    "{id}: no see-through stone on it"
                );
            }
        }

        #[test]
        fn a_game_that_counts_nothing_has_no_trays() {
            let mut app = with_looks();
            app.world_mut().resource_mut::<WatchStatus>().table = Some(table());
            app.update();
            let mut trays = app.world_mut().query::<&Name>();
            assert!(
                !trays
                    .iter(app.world())
                    .any(|n| n.starts_with("Tray of seat"))
            );
        }

        #[test]
        fn a_stone_is_taken_from_its_bowl_waits_over_it_and_is_carried_to_its_cell() {
            use crate::net::api::{LegalSelection, PieceDef, Selections};
            use crate::play::{Choice, Turn};

            let mut app = with_looks();
            app.insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
                Duration::from_millis(16),
            ));
            let mut table = grid_table("blooms", &[]);
            table.info.seats = [
                (1, "red", ["red", "yellow"]),
                (2, "blue", ["blue", "black"]),
            ]
            .map(|(seat, word, colors)| SeatDef {
                seat,
                color: word.into(),
                label: word.into(),
                colors: colors.map(String::from).to_vec(),
            })
            .to_vec();
            table.info.pieces = ["red", "yellow", "blue", "black"]
                .map(|c| PieceDef {
                    id: c.into(),
                    color: c.into(),
                    ..Default::default()
                })
                .to_vec();
            table.game.seats = vec![crate::net::api::GameSeat {
                seat: 1,
                color: "red".into(),
                name: "Ana".into(),
                bot: String::new(),
                yours: true,
            }];
            app.world_mut().resource_mut::<WatchStatus>().table = Some(table);
            app.update();

            // A bowl for each color, each taking a stone of its own.
            let mut q = app
                .world_mut()
                .query::<(&crate::bowls::Bowl, Option<&Choice>)>();
            let mut bowls: Vec<(String, String)> = q
                .iter(app.world())
                .map(|(b, c)| {
                    (
                        b.0.clone(),
                        c.map(|c| c.0.value.clone()).unwrap_or_default(),
                    )
                })
                .collect();
            bowls.sort();
            assert_eq!(
                bowls,
                [
                    ("black", "black"),
                    ("blue", "blue"),
                    ("red", "red"),
                    ("yellow", "yellow")
                ]
                .map(|(a, b)| (a.to_string(), b.to_string()))
            );

            let place = |piece: &str, cell: &str| LegalSelection {
                notation: format!("{piece}{cell}"),
                action: "place".into(),
                to: Some(cell.into()),
                from: None,
                piece: Some(piece.into()),
                aim: None,
                gestures: vec![
                    Gesture {
                        kind: "piece".into(),
                        value: piece.into(),
                    },
                    Gesture::pos(cell),
                ],
                captures: Vec::new(),
                converts_to: Default::default(),
                path: Vec::new(),
            };
            let mut turn = Turn::new(1);
            turn.answered(Selections {
                seat: 1,
                ply: 3,
                made: vec![],
                options: vec![
                    place("red", "a1"),
                    place("red", "b2"),
                    place("yellow", "a1"),
                ],
                complete: false,
                may_end: false,
                state: None,
            });
            turn.gesture(&Gesture {
                kind: "piece".into(),
                value: "red".into(),
            });
            app.world_mut().resource_mut::<WatchStatus>().turn = Some(turn);
            app.update();
            // Clicked where it waits, it goes back, as a click on its bowl puts it back.
            let mut q = app.world_mut().query::<(Entity, &FromBowl)>();
            let (waiting, _) = q.single(app.world()).unwrap();
            click_on(&mut app, waiting);
            let turn = || app.world().resource::<WatchStatus>().turn.as_ref().unwrap();
            assert_eq!(turn().in_hand(), None, "put back");
            assert!(turn().gestures.is_empty());
            let mut q = app.world_mut().query::<&FromBowl>();
            assert_eq!(
                q.iter(app.world()).count(),
                0,
                "nothing waits over the bowl"
            );
            let mut watch = app.world_mut().resource_mut::<WatchStatus>();
            watch.turn.as_mut().unwrap().gesture(&Gesture {
                kind: "piece".into(),
                value: "red".into(),
            });
            app.update();
            let mut q = app
                .world_mut()
                .query::<(Entity, &FromBowl, &Carry, &Transform)>();
            let (held, from, carry, t) = q.single(app.world()).unwrap();
            assert_eq!((from.source.as_str(), from.cell.as_deref()), ("red", None));
            assert!(matches!(carry, Carry::Held { .. }));
            assert!(
                t.translation.x.abs() > 0.03,
                "beside the board, over its bowl"
            );
            // This seat's bowls, and the stone where it waits, may be pressed to carry it.
            let mut q = app
                .world_mut()
                .query_filtered::<&crate::bowls::Bowl, With<crate::drag::Source>>();
            assert_eq!(q.iter(app.world()).count(), 4, "each with a choice");
            let pick = |app: &mut App| {
                let e = app.world().entity(held);
                (
                    e.contains::<crate::drag::Source>(),
                    e.contains::<Held>(),
                    e.get::<Pickable>().copied(),
                )
            };
            assert_eq!(pick(&mut app), (true, false, Some(Pickable::default())));

            // Dragged from there: held under the pointer, out of picking's way.
            use crate::drag::{Beside, Drag, Press, Takes};
            app.world_mut().resource_mut::<Drag>().0 = Some(Press {
                pointer: bevy::picking::pointer::PointerId::Mouse,
                spot: String::new(),
                before: None,
                left: true,
                carrying: true,
                beside: Some(Beside {
                    entity: held,
                    takes: Takes::InHand,
                }),
            });
            let under = Vec3::new(0.01, SURFACE, 0.02);
            app.world_mut().resource_mut::<PointerOnBoard>().0 = Some((under, under + Vec3::Y));
            for _ in 0..30 {
                app.update();
            }
            assert_eq!(pick(&mut app), (true, true, Some(Pickable::IGNORE)));
            let t = *app.world().entity(held).get::<Transform>().unwrap();
            assert!(t.translation.xz().distance(under.xz()) < 1e-3, "{t:?}");
            app.world_mut().resource_mut::<Drag>().0 = None;

            // Placed: the same stone, carried to the cell, solid; nothing see-through there.
            {
                let mut watch = app.world_mut().resource_mut::<WatchStatus>();
                let turn = watch.turn.as_mut().unwrap();
                turn.gesture(&Gesture::pos("a1"));
                turn.answered(Selections {
                    seat: 1,
                    ply: 3,
                    made: vec!["reda1".into()],
                    options: vec![],
                    complete: true,
                    may_end: false,
                    state: None,
                });
            }
            app.update();
            let mut q = app.world_mut().query::<(Entity, &FromBowl, &Carry)>();
            let (placed, from, carry) = q.single(app.world()).unwrap();
            assert_eq!(placed, held, "the one in hand goes on");
            assert_eq!(from.cell.as_deref(), Some("a1"));
            let carry = *carry;
            // From under the pointer, where it was let go; a click on it now is on its cell.
            assert_eq!(pick(&mut app), (false, false, None));
            let trip = app
                .world()
                .entity(held)
                .get::<crate::hand::Travel>()
                .unwrap();
            assert!(trip.from.translation.xz().distance(under.xz()) < 1e-3);
            let Carry::Put(to) = carry else {
                panic!("not put down")
            };
            let layout = Layout::new(&grid_table("blooms", &[]).info.board.positions);
            assert_eq!(to.translation.xz(), layout.centres["a1"].xz());
            let mut ghosts = app.world_mut().query_filtered::<(), With<Ghost>>();
            assert_eq!(ghosts.iter(app.world()).count(), 0);

            // Played: the stone the server reports is where it was set down, not dropped again,
            // and the one from the bowl is gone.
            let mut watch = app.world_mut().resource_mut::<WatchStatus>();
            watch.turn = None;
            watch.table.as_mut().unwrap().apply(&Event::Move {
                by: None,
                impulse: 0,
                made_for: false,
                played: Default::default(),
                seq: 2,
                state: stacks(2, &[("a1", &[("red", "red")])]),
            });
            app.update();
            assert_eq!(pieces(&mut app), [("a1".to_string(), false)]);
            let mut q = app.world_mut().query::<&FromBowl>();
            assert_eq!(q.iter(app.world()).count(), 0);
        }

        #[test]
        fn a_game_whose_look_says_so_has_a_chessboard() {
            let mut app = with_looks();
            app.world_mut().resource_mut::<WatchStatus>().table = Some(grid_table("amazons", &[]));
            app.update();
            let mut q = app
                .world_mut()
                .query::<(&Cell, &MeshMaterial3d<StandardMaterial>)>();
            let rest: HashMap<String, Handle<StandardMaterial>> = q
                .iter(app.world())
                .map(|(c, m)| (c.id.clone(), m.0.clone()))
                .collect();
            assert_eq!(rest["a1"], rest["b2"]);
            assert_eq!(rest["a1"], rest["c1"]);
            assert_ne!(rest["a1"], rest["a2"]);
            assert_ne!(rest["a1"], rest["b1"]);
            let mut borders = app.world_mut().query::<&Name>();
            assert!(borders.iter(app.world()).any(|n| n.as_str() == "Border"));

            // Any other game's cells are all the board's wood.
            let mut app = with_looks();
            app.world_mut().resource_mut::<WatchStatus>().table =
                Some(grid_table("breakthrough", &[]));
            app.update();
            let mut q = app
                .world_mut()
                .query_filtered::<&MeshMaterial3d<StandardMaterial>, With<Cell>>();
            let materials: std::collections::HashSet<_> =
                q.iter(app.world()).map(|m| m.0.clone()).collect();
            assert_eq!(materials.len(), 1);
            let mut borders = app.world_mut().query::<&Name>();
            assert!(!borders.iter(app.world()).any(|n| n.as_str() == "Border"));
        }

        /// Two boards of 3×3 side by side, as the API gives Alice chess's two of 8×8: board A
        /// files a to c, board B d to f.
        fn two_boards(id: &str) -> Table {
            let mut t = grid_table(id, &[]);
            t.info.board.positions = (0..18)
                .map(|i| {
                    let (x, y) = (i % 6, i / 6);
                    let id = format!("{}{}", (b'a' + x as u8) as char, 3 - y);
                    pos(&id, x as f32, y as f32)
                })
                .collect();
            t.info.board.boards = ["abc", "def"]
                .map(|files| BoardPart {
                    positions: t
                        .info
                        .board
                        .positions
                        .iter()
                        .filter(|p| files.contains(&p.id[..1]))
                        .map(|p| p.id.clone())
                        .collect(),
                })
                .to_vec();
            t
        }

        #[test]
        fn a_game_on_two_boards_has_two_boards_apart() {
            let mut app = with_looks();
            app.world_mut().resource_mut::<WatchStatus>().table = Some(two_boards("chess-alice"));
            app.update();
            let mut q = app.world_mut().query::<&Name>();
            let names: Vec<String> = q.iter(app.world()).map(|n| n.to_string()).collect();
            let count = |name: &str| names.iter().filter(|n| *n == name).count();
            assert_eq!(count("Board"), 2, "a slab for each board");
            assert_eq!(count("Border"), 2, "an inlay round each board");
            let mut q = app
                .world_mut()
                .query::<(&Cell, &Transform, &MeshMaterial3d<StandardMaterial>)>();
            let cells: HashMap<String, (Vec3, Handle<StandardMaterial>)> = q
                .iter(app.world())
                .map(|(c, t, m)| (c.id.clone(), (t.translation, m.0.clone())))
                .collect();
            // A cell apart on each board, and the space between the boards.
            let step = cells["b1"].0.x - cells["a1"].0.x;
            assert!((step - PITCH).abs() < 1e-5, "{step}");
            let across = cells["d1"].0.x - cells["c1"].0.x;
            assert!(
                (across - (1.0 + BOARDS_APART) * PITCH).abs() < 1e-5,
                "{across}"
            );
            // Each board's near left corner is dark, though board A is three squares wide.
            assert_eq!(cells["a1"].1, cells["d1"].1);
            assert_ne!(cells["b1"].1, cells["d1"].1);
            // What stands round the board keeps clear of both.
            let outline = &app.world().resource::<BoardOutline>().0;
            let xs = outline.iter().map(|p| p.x);
            let (lo, hi) = xs.fold((f32::MAX, f32::MIN), |(l, h), x| (l.min(x), h.max(x)));
            assert!(lo < cells["a1"].0.x && hi > cells["f1"].0.x, "{lo} {hi}");
        }

        #[test]
        fn a_piece_passing_to_the_other_board_sinks_into_a_portal_and_rises_from_another() {
            let mut app = with_looks();
            app.add_plugins(crate::portal::PortalSystems)
                .init_asset::<crate::portal::PortalMaterial>();
            app.insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
                Duration::from_millis(50),
            ));
            let mut t = two_boards("chess-alice");
            t.state = stacks(1, &[("a1", &[("rook", "white")])]);
            app.world_mut().resource_mut::<WatchStatus>().table = Some(t);
            app.update();
            let centre = |app: &mut App, id: &str| {
                let mut q = app.world_mut().query::<(&Cell, &Transform)>();
                q.iter(app.world())
                    .find(|(c, _)| c.id == id)
                    .map(|(_, t)| t.translation)
                    .unwrap()
            };
            let (b2, e2) = (centre(&mut app, "b2"), centre(&mut app, "e2"));
            let portals = |app: &mut App| {
                let mut q = app
                    .world_mut()
                    .query_filtered::<&Transform, With<crate::portal::Portal>>();
                let mut xs: Vec<f32> = q.iter(app.world()).map(|t| t.translation.x).collect();
                xs.sort_by(f32::total_cmp);
                xs
            };
            assert!(
                portals(&mut app).is_empty(),
                "a board just built plays nothing"
            );

            // The rook goes a1 to b2 on board A, and passes to e2 on board B.
            let mut watch = app.world_mut().resource_mut::<WatchStatus>();
            watch.table.as_mut().unwrap().apply(&Event::Move {
                by: None,
                impulse: 0,
                made_for: false,
                played: Default::default(),
                seq: 2,
                state: stacks(2, &[("e2", &[("rook", "white")])]),
            });
            app.update();
            let mut q = app
                .world_mut()
                .query::<(Entity, &PieceAt, &Transform, Has<Passing>)>();
            let (rook, at, start, passing) = q.single(app.world()).unwrap();
            assert_eq!(at.cell, "e2");
            assert!(passing);
            // It comes down onto b2, the square of board A it moved to.
            assert!((start.translation.x - b2.x).abs() < 1e-5, "{start:?}");
            assert!(start.translation.y > SURFACE + 0.01, "over it");
            let depth = app.world().get::<Passing>(rook).unwrap().depth;
            assert!(depth > 0.02, "a rook's height, and a little more: {depth}");
            let xs = portals(&mut app);
            assert_eq!(xs.len(), 2, "a portal on each square");
            assert!((xs[0] - b2.x).abs() < 1e-5 && (xs[1] - e2.x).abs() < 1e-5);

            // Sunk, then hidden while under, and risen on e2 at last.
            let mut lowest = f32::MAX;
            let mut hidden = false;
            for _ in 0..40 {
                app.update();
                let t = app.world().get::<Transform>(rook).unwrap();
                lowest = lowest.min(t.translation.y);
                hidden |= app.world().get::<Visibility>(rook) == Some(&Visibility::Hidden);
            }
            assert!(hidden);
            assert!(app.world().get::<Passing>(rook).is_none());
            let rest = app.world().get::<Rest>(rook).unwrap().0;
            assert!(
                (rest.translation.y - depth - lowest).abs() < 1e-5,
                "its whole height under the board's top: {lowest}"
            );
            assert!((rest.translation.x - e2.x).abs() < 1e-5);
            assert_eq!(*app.world().get::<Transform>(rook).unwrap(), rest);
            assert!(portals(&mut app).is_empty(), "both closed and gone");

            // Back to b2 (board A's twin is board B's e2), and another move at once: it is
            // done there at once, the portals gone.
            let mut watch = app.world_mut().resource_mut::<WatchStatus>();
            watch.table.as_mut().unwrap().apply(&Event::Move {
                by: None,
                impulse: 0,
                made_for: false,
                played: Default::default(),
                seq: 3,
                state: stacks(3, &[("b2", &[("rook", "white")])]),
            });
            app.update();
            assert_eq!(portals(&mut app).len(), 2);
            let mut watch = app.world_mut().resource_mut::<WatchStatus>();
            watch.table.as_mut().unwrap().apply(&Event::Move {
                by: None,
                impulse: 0,
                made_for: false,
                played: Default::default(),
                seq: 4,
                state: stacks(
                    4,
                    &[("b2", &[("rook", "white")]), ("c3", &[("pawn", "black")])],
                ),
            });
            app.update();
            app.update();
            let mut q = app
                .world_mut()
                .query::<(&PieceAt, &Transform, Has<Passing>, Option<&Rest>)>();
            let (_, t, passing, rest) = q
                .iter(app.world())
                .find(|(at, ..)| at.cell == "b2")
                .unwrap();
            assert!(!passing);
            assert_eq!(Some(*t), rest.map(|r| r.0));
            assert!((t.translation.x - b2.x).abs() < 1e-5);
            assert!(portals(&mut app).is_empty());
        }

        #[test]
        fn a_piece_new_on_a_board_of_a_game_whose_look_says_nothing_comes_down_as_usual() {
            let mut app = with_looks();
            // A game on two boards with no look of its own.
            let mut t = two_boards("two-boards");
            t.state = stacks(1, &[("a1", &[("stone", "white")])]);
            app.world_mut().resource_mut::<WatchStatus>().table = Some(t);
            app.update();
            let mut watch = app.world_mut().resource_mut::<WatchStatus>();
            watch.table.as_mut().unwrap().apply(&Event::Move {
                by: None,
                impulse: 0,
                made_for: false,
                played: Default::default(),
                seq: 2,
                state: stacks(2, &[("e2", &[("stone", "white")])]),
            });
            app.update();
            assert_eq!(pieces(&mut app), [("e2".to_string(), true)], "dropping");
            let mut q = app.world_mut().query_filtered::<(), With<Passing>>();
            assert_eq!(q.iter(app.world()).count(), 0);
        }

        #[test]
        fn a_past_position_and_the_game_again_after_it_stand_at_once() {
            let mut app = with_looks();
            let mut t = two_boards("two-boards");
            t.state = stacks(2, &[("e2", &[("stone", "white")])]);
            app.world_mut().resource_mut::<WatchStatus>().table = Some(t);
            app.update();
            let mut watch = app.world_mut().resource_mut::<WatchStatus>();
            let table = watch.table.as_mut().unwrap();
            assert!(table.begin_look());
            table.look_at(1, stacks(1, &[("a1", &[("stone", "white")])]));
            app.update();
            assert_eq!(pieces(&mut app), [("a1".to_string(), false)]);
            let mut watch = app.world_mut().resource_mut::<WatchStatus>();
            assert!(watch.table.as_mut().unwrap().end_look());
            app.update();
            assert_eq!(pieces(&mut app), [("e2".to_string(), false)]);
        }

        fn pieces(app: &mut App) -> Vec<(String, bool)> {
            let mut q = app.world_mut().query::<(&PieceAt, Option<&Dropping>)>();
            let mut out: Vec<_> = q
                .iter(app.world())
                .map(|(p, d)| (p.cell.clone(), d.is_some()))
                .collect();
            out.sort();
            out
        }

        /// Each piece of two sides shown, by its cell: its upper half's material and its lower
        /// half's, and the piece.
        fn sides(
            app: &mut App,
        ) -> HashMap<String, (AssetId<StandardMaterial>, AssetId<StandardMaterial>, Entity)>
        {
            let mut materials = app.world_mut().query::<&MeshMaterial3d<StandardMaterial>>();
            let halves: Vec<(String, Entity, Entity)> = app
                .world_mut()
                .query::<(Entity, &PieceAt, &Sides)>()
                .iter(app.world())
                .map(|(e, at, sides)| (at.cell.clone(), e, sides.under))
                .collect();
            halves
                .into_iter()
                .map(|(cell, piece, under)| {
                    let upper = materials.get(app.world(), piece).unwrap().0.id();
                    let lower = materials.get(app.world(), under).unwrap().0.id();
                    (cell, (upper, lower, piece))
                })
                .collect()
        }

        #[test]
        fn a_disc_lies_its_seats_side_up_and_one_that_changes_hands_is_turned_over() {
            let mut app = with_looks();
            app.insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
                Duration::from_millis(50),
            ));
            let cells: &[(&str, &[(&str, &str)])] = &[
                ("a1", &[("disc", "black")]),
                ("b1", &[("disc", "white")]),
                ("c3", &[("disc", "white")]),
            ];
            app.world_mut().resource_mut::<WatchStatus>().table =
                Some(grid_table("othello", cells));
            app.update();
            app.update();
            let shown = sides(&mut app);
            assert_eq!(shown.len(), 3, "each disc dressed: {shown:?}");
            let (black, white) = (shown["a1"], shown["b1"]);
            // The same two materials, the other way up: the dark side up on a black disc.
            assert_ne!(black.0, black.1);
            assert_eq!((black.0, black.1), (white.1, white.0));
            assert_eq!(shown["c3"].0, white.0);
            // The lower half is picked as the piece is.
            let under = app.world().get::<Sides>(black.2).unwrap().under;
            assert!(app.world().get::<Pickable>(under).is_some());

            // Black plays c1, which turns b1 over.
            let mut watch = app.world_mut().resource_mut::<WatchStatus>();
            watch.table.as_mut().unwrap().apply(&Event::Move {
                by: None,
                impulse: 0,
                made_for: false,
                played: Default::default(),
                seq: 2,
                state: stacks(
                    2,
                    &[
                        ("a1", &[("disc", "black")]),
                        ("b1", &[("disc", "black")]),
                        ("c1", &[("disc", "black")]),
                        ("c3", &[("disc", "white")]),
                    ],
                ),
            });
            app.update();
            app.update();
            let shown = sides(&mut app);
            let turned = shown["b1"];
            assert_eq!(turned.2, white.2, "the same disc, not another put down");
            assert_eq!(
                (turned.0, turned.1),
                (black.0, black.1),
                "its color's side up"
            );
            let rest = app.world().get::<Flipping>(turned.2).unwrap().rest;
            assert!(app.world().get::<Rest>(turned.2).is_none());
            // Until it goes over, it lies upside down: its old side up.
            let at = *app.world().get::<Transform>(turned.2).unwrap();
            assert!((at.rotation * Vec3::Y).y < -0.99);
            // Over by now, and where it lies, with its new side up.
            let mut highest = at.translation.y;
            for _ in 0..30 {
                app.update();
                let t = app.world().get::<Transform>(turned.2).unwrap();
                highest = highest.max(t.translation.y);
            }
            assert!(
                highest > rest.translation.y + 0.01,
                "raised as it went over"
            );
            assert!(app.world().get::<Flipping>(turned.2).is_none());
            assert_eq!(app.world().get::<Rest>(turned.2).unwrap().0, rest);
            let at = app.world().get::<Transform>(turned.2).unwrap();
            assert!((at.rotation * Vec3::Y).distance(Vec3::Y) < 1e-5);
            // The others were left as they were.
            assert_eq!(sides(&mut app)["c3"], shown["c3"]);
            assert_eq!(sides(&mut app)["a1"].2, black.2);
        }

        /// A rigged disc of two sides (#177): its lower half bound to its skeleton, which a turn
        /// over leaves as it was; it stands as it turns, and plays `turns` as it lands.
        #[test]
        fn a_rigged_disc_turns_over_with_its_skeleton_and_plays_its_turns_as_it_lands() {
            let mut app = app();
            app.init_asset::<AnimationClip>()
                .init_asset::<AnimationGraph>()
                .init_asset::<bevy::mesh::skinning::SkinnedMeshInverseBindposes>()
                .add_plugins(rig::RigPlugin)
                .insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
                    Duration::from_millis(50),
                ));
            let look = Appearance::parse(
                r#"
games = ["t-rigged-sides"]

[pieces.disc]
model = "models/rigged_disc.glb"
stands = "upright"
sides = { light = "light", dark = "dark" }
up = { black = "dark", white = "light" }
clips = { stands = "idle", turns = "turns" }

[materials.light]
tint = [0.9, 0.88, 0.82]

[materials.dark]
tint = [0.05, 0.05, 0.06]
"#,
            )
            .unwrap();
            assert!(look.problems().is_empty(), "{:?}", look.problems());
            app.insert_resource(Appearances(vec![look]));
            let cells: &[(&str, &[(&str, &str)])] =
                &[("a1", &[("disc", "black")]), ("b1", &[("disc", "white")])];
            app.world_mut().resource_mut::<WatchStatus>().table =
                Some(grid_table("t-rigged-sides", cells));
            for _ in 0..3 {
                app.update();
            }
            let (_, _, disc) = sides(&mut app)["b1"];
            let skin = |app: &App, e: Entity| {
                app.world()
                    .get::<bevy::mesh::skinning::SkinnedMesh>(e)
                    .map(|s| s.joints.clone())
            };
            let under = app.world().get::<Sides>(disc).unwrap().under;
            let joints = skin(&app, disc).expect("the disc is dressed with its skeleton");
            assert_eq!(joints.len(), 3);
            assert_eq!(
                skin(&app, under).as_ref(),
                Some(&joints),
                "its lower half is bound to the same skeleton"
            );
            let mesh = app.world().get::<Mesh3d>(disc).unwrap().id();
            let main = |app: &App| {
                app.world()
                    .get::<AnimationTransitions>(disc)
                    .and_then(AnimationTransitions::get_main_animation)
            };
            let rigs = app.world().resource::<Rigs>();
            let (stands, turns) = (
                rigs.node(mesh, rig::STANDS).unwrap(),
                rigs.node(mesh, rig::TURNS).unwrap(),
            );
            assert_eq!(main(&app), Some(stands));

            // Black plays c1, which turns b1 over.
            let mut watch = app.world_mut().resource_mut::<WatchStatus>();
            watch.table.as_mut().unwrap().apply(&Event::Move {
                by: None,
                impulse: 0,
                made_for: false,
                played: Default::default(),
                seq: 2,
                state: stacks(
                    2,
                    &[
                        ("a1", &[("disc", "black")]),
                        ("b1", &[("disc", "black")]),
                        ("c1", &[("disc", "black")]),
                    ],
                ),
            });
            app.update();
            app.update();
            assert!(app.world().get::<Flipping>(disc).is_some(), "turning over");
            // Its new side's materials, its skeleton as it was: it stands as it goes over.
            assert_eq!(skin(&app, disc).as_ref(), Some(&joints));
            assert_eq!(skin(&app, under).as_ref(), Some(&joints));
            assert_eq!(main(&app), Some(stands));
            let mut landed = false;
            for _ in 0..30 {
                app.update();
                if app.world().get::<Flipping>(disc).is_none() {
                    landed = true;
                    break;
                }
            }
            assert!(landed, "over by now");
            app.update();
            assert_eq!(main(&app), Some(turns), "its turns, as it lands");
            assert!(app.world().get::<rig::Play>(disc).is_none());
            assert_eq!(skin(&app, under).as_ref(), Some(&joints));
        }

        /// A piece put on the board by an action its look says it rises by comes up out of a
        /// portal opened where it arrives, playing its `rises`; the piece of its color there with
        /// a `calls` clip plays it as the move is shown, and one elsewhere does not.
        #[test]
        fn a_piece_called_up_rises_out_of_a_portal_and_the_one_where_it_rises_calls_it() {
            let mut app = app();
            app.init_asset::<AnimationClip>()
                .init_asset::<AnimationGraph>()
                .init_asset::<bevy::mesh::skinning::SkinnedMeshInverseBindposes>()
                .init_asset::<crate::portal::PortalMaterial>()
                .add_plugins((rig::RigPlugin, crate::portal::PortalSystems))
                .insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
                    Duration::from_millis(50),
                ));
            let look = Appearance::parse(
                r#"
games = ["t-rises"]

[pieces.keeper]
model = "models/rigged_disc.glb"
clips = { stands = "idle", calls = "turns" }

[pieces.beast]
model = "models/rigged_pawn.glb"
clips = { stands = "idle", rises = "arrive" }
rises = ["call"]
"#,
            )
            .unwrap();
            assert!(look.problems().is_empty(), "{:?}", look.problems());
            app.insert_resource(Appearances(vec![look]));
            let cells: &[(&str, &[(&str, &str)])] = &[
                ("a1", &[("keeper", "white")]),
                ("b1", &[("keeper", "white")]),
            ];
            app.world_mut().resource_mut::<WatchStatus>().table =
                Some(grid_table("t-rises", cells));
            for _ in 0..3 {
                app.update();
            }
            let pieces = |app: &mut App| {
                let mut q = app.world_mut().query::<(Entity, &PieceAt)>();
                q.iter(app.world())
                    .map(|(e, at)| ((at.cell.clone(), at.piece.piece.clone()), e))
                    .collect::<HashMap<_, _>>()
            };
            let found = pieces(&mut app);
            let (keeper, other) = (
                found[&("a1".to_string(), "keeper".to_string())],
                found[&("b1".to_string(), "keeper".to_string())],
            );
            let main = |app: &App, e: Entity| {
                app.world()
                    .get::<AnimationTransitions>(e)
                    .and_then(AnimationTransitions::get_main_animation)
            };
            let node = |app: &App, e: Entity, moment: &str| {
                let mesh = app.world().get::<Mesh3d>(e).unwrap().id();
                app.world().resource::<Rigs>().node(mesh, moment)
            };

            // White calls a beast up onto a1, where its keeper stands.
            let mut watch = app.world_mut().resource_mut::<WatchStatus>();
            watch.table.as_mut().unwrap().apply(&Event::Move {
                by: None,
                impulse: 0,
                made_for: false,
                played: crate::net::api::Played {
                    action: "call".into(),
                    piece: "beast".into(),
                    color: "white".into(),
                    to: "a1".into(),
                    ..Default::default()
                },
                seq: 2,
                state: stacks(
                    2,
                    &[
                        ("a1", &[("keeper", "white"), ("beast", "white")]),
                        ("b1", &[("keeper", "white")]),
                    ],
                ),
            });
            app.update();
            let beast = pieces(&mut app)[&("a1".to_string(), "beast".to_string())];
            let rising = app.world().get::<Rising>(beast).cloned().expect("rising");
            let start = *app.world().get::<Transform>(beast).unwrap();
            assert!(
                (rising.rest.translation.y - rising.depth - start.translation.y).abs() < 1e-5,
                "its whole height under where it will stand"
            );
            assert_eq!(
                app.world().get::<Visibility>(beast),
                Some(&Visibility::Hidden)
            );
            let mut q = app
                .world_mut()
                .query_filtered::<&Transform, With<crate::portal::Portal>>();
            let portals: Vec<Vec3> = q.iter(app.world()).map(|t| t.translation).collect();
            assert_eq!(portals.len(), 1);
            assert!((portals[0].xz() - rising.rest.translation.xz()).length() < 1e-5);
            app.update();
            app.update();
            assert_eq!(
                main(&app, keeper),
                node(&app, keeper, rig::CALLS),
                "its keeper calls"
            );
            assert_ne!(
                main(&app, other),
                node(&app, other, rig::CALLS),
                "not the other"
            );

            let mut rose = false;
            for _ in 0..60 {
                app.update();
                rose |= main(&app, beast).is_some()
                    && main(&app, beast) == node(&app, beast, rig::RISES);
            }
            assert!(rose, "it played its rises");
            assert!(app.world().get::<Rising>(beast).is_none());
            assert_eq!(app.world().get::<Rest>(beast).unwrap().0, rising.rest);
            assert_eq!(*app.world().get::<Transform>(beast).unwrap(), rising.rest);
            assert_eq!(
                app.world().get::<Visibility>(beast),
                Some(&Visibility::Inherited)
            );
            let mut q = app
                .world_mut()
                .query_filtered::<(), With<crate::portal::Portal>>();
            assert_eq!(q.iter(app.world()).count(), 0, "closed and gone");
        }

        /// A grid of a keeper on a1, after its seat called a beast up there whose look has it
        /// rise out of a sea.
        fn with_a_beast_out_of_a_sea(still_pieces: bool) -> App {
            with_a_beast_that_awakens(
                still_pieces,
                r#"sea = { water = [0.1, 0.3, 0.3], sounds = { gathers = "sounds/cheer.ogg", wakes = "sounds/thump.ogg" } }"#,
            )
        }

        /// The same, its look having it awaken in this.
        fn with_a_beast_that_awakens(still_pieces: bool, element: &str) -> App {
            let mut app = app();
            app.init_asset::<AnimationClip>()
                .init_asset::<AnimationGraph>()
                .init_asset::<bevy::mesh::skinning::SkinnedMeshInverseBindposes>()
                .init_asset::<crate::portal::PortalMaterial>()
                .add_plugins((
                    rig::RigPlugin,
                    crate::portal::PortalSystems,
                    crate::sea::SeaSystems,
                ))
                .insert_resource(crate::graphics::Graphics {
                    still_pieces,
                    ..default()
                })
                .insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
                    Duration::from_millis(50),
                ));
            let look = Appearance::parse(&format!(
                r#"
games = ["t-sea"]

[pieces.keeper]
model = "models/rigged_disc.glb"

[pieces.beast]
model = "models/rigged_pawn.glb"
clips = {{ stands = "idle", rises = "arrive" }}
rises = ["call"]
{element}
"#
            ))
            .unwrap();
            assert!(look.problems().is_empty(), "{:?}", look.problems());
            app.insert_resource(Appearances(vec![look]));
            app.world_mut().resource_mut::<WatchStatus>().table =
                Some(grid_table("t-sea", &[("a1", &[("keeper", "white")])]));
            for _ in 0..3 {
                app.update();
            }
            play(
                &mut app,
                2,
                "call",
                "a1",
                &[("a1", &[("keeper", "white"), ("beast", "white")])],
            );
            app.update();
            app
        }

        /// White plays `action` with a beast to `to`, leaving these pieces.
        fn play(
            app: &mut App,
            seq: u64,
            action: &str,
            to: &str,
            cells: &[(&str, &[(&str, &str)])],
        ) {
            let mut watch = app.world_mut().resource_mut::<WatchStatus>();
            watch.table.as_mut().unwrap().apply(&Event::Move {
                by: None,
                impulse: 0,
                made_for: false,
                played: crate::net::api::Played {
                    action: action.into(),
                    piece: "beast".into(),
                    color: "white".into(),
                    to: to.into(),
                    ..Default::default()
                },
                seq,
                state: stacks(seq, cells),
            });
        }

        fn beast(app: &mut App) -> Entity {
            let mut q = app.world_mut().query::<(Entity, &PieceAt)>();
            q.iter(app.world())
                .find(|(_, at)| at.piece.piece == "beast")
                .map(|(e, _)| e)
                .unwrap()
        }

        fn how_many<C: Component>(app: &mut App) -> usize {
            app.world_mut().query::<&C>().iter(app.world()).count()
        }

        /// The look's own sounds, and whether the portal's, since last asked.
        fn heard_of_the_sea(app: &mut App) -> (Vec<String>, bool) {
            let own = app
                .world_mut()
                .resource_mut::<Messages<crate::sounds::Own>>()
                .drain()
                .map(|o| o.0)
                .collect();
            let rise = app
                .world_mut()
                .resource_mut::<Messages<crate::sounds::Cue>>()
                .drain()
                .any(|c| c == crate::sounds::Cue::Rise);
            (own, rise)
        }

        #[test]
        fn a_piece_whose_look_has_a_sea_rises_out_of_it_and_the_sea_goes() {
            let mut app = with_a_beast_out_of_a_sea(false);
            let beast = beast(&mut app);
            let rest = app.world().get::<Rising>(beast).unwrap().rest;
            assert_eq!(how_many::<crate::portal::Portal>(&mut app), 0);
            let mut q = app.world_mut().query::<(&crate::sea::Rising, &Transform)>();
            let (sea, foot) = q.single(app.world()).unwrap();
            assert_eq!(sea.cell, "a1");
            assert!(sea.reach > 0.0 && sea.tall > sea.reach);
            assert!(foot.translation.xz().distance(rest.translation.xz()) < 1e-5);

            let (mut own, mut portal, mut secs) = (Vec::new(), false, 0.0);
            let mut hear = |app: &mut App| {
                let (some, rise) = heard_of_the_sea(app);
                own.extend(some);
                portal |= rise;
            };
            // Nothing of it is seen before the sea has come.
            while secs < crate::sea::RISE_AT - 0.2 {
                app.update();
                secs += 0.05;
                hear(&mut app);
                assert_eq!(
                    app.world().get::<Visibility>(beast),
                    Some(&Visibility::Hidden)
                );
            }
            // Raised as it wakes.
            while secs < crate::sea::WAKES + 0.1 {
                app.update();
                secs += 0.05;
                hear(&mut app);
            }
            assert!(app.world().get::<Rising>(beast).is_none());
            assert_eq!(*app.world().get::<Transform>(beast).unwrap(), rest);
            assert_eq!(how_many::<crate::sea::Rising>(&mut app), 1, "still a storm");
            while secs < crate::sea::LENGTH + 0.2 {
                app.update();
                secs += 0.05;
                hear(&mut app);
            }
            assert_eq!(how_many::<crate::sea::Rising>(&mut app), 0, "it has passed");
            assert_eq!(own, ["sounds/cheer.ogg", "sounds/thump.ogg"]);
            assert!(!portal, "a sea sounds as its look says, not as a portal");
        }

        #[test]
        fn another_move_cuts_a_sea_short_and_the_piece_stands_where_it_should() {
            let mut app = with_a_beast_out_of_a_sea(false);
            for _ in 0..60 {
                app.update();
            }
            let risen = beast(&mut app);
            let rest = app.world().get::<Rising>(risen).unwrap().rest;
            app.world_mut()
                .resource_mut::<Messages<crate::sounds::Hush>>()
                .clear();
            play(
                &mut app,
                3,
                "wait",
                "",
                &[("a1", &[("keeper", "white"), ("beast", "white")])],
            );
            // A message is there for two frames.
            let mut hushed: Vec<String> = Vec::new();
            for _ in 0..3 {
                app.update();
                let mut said = app
                    .world_mut()
                    .resource_mut::<Messages<crate::sounds::Hush>>();
                hushed.extend(said.drain().map(|h| h.0));
            }
            assert!(app.world().get::<Rising>(risen).is_none());
            assert_eq!(
                app.world().get::<Rest>(risen).unwrap().0.translation,
                rest.translation
            );
            assert_eq!(hushed, ["sounds/cheer.ogg", "sounds/thump.ogg"]);
            assert_eq!(how_many::<crate::sea::Rising>(&mut app), 1, "it fades");
            for _ in 0..24 {
                app.update();
            }
            assert_eq!(how_many::<crate::sea::Rising>(&mut app), 0);
        }

        #[test]
        fn with_still_pieces_a_piece_comes_by_a_portal_and_not_out_of_its_sea() {
            let mut app = with_a_beast_out_of_a_sea(true);
            assert_eq!(how_many::<crate::sea::Rising>(&mut app), 0);
            assert_eq!(how_many::<crate::portal::Portal>(&mut app), 1);
        }

        #[test]
        fn a_piece_whose_look_has_a_blizzard_awakens_in_it_with_its_eyes_where_it_stands() {
            let mut app = with_a_beast_that_awakens(
                false,
                "blizzard = { eyes = [[0.0, 0.03, 0.01]], sounds = { gathers = \"sounds/cheer.ogg\", laughs = \"sounds/thump.ogg\" } }",
            );
            let beast = beast(&mut app);
            let rest = app.world().get::<Rising>(beast).unwrap().rest;
            assert_eq!(how_many::<crate::portal::Portal>(&mut app), 0);
            let mut q = app.world_mut().query::<&crate::sea::Rising>();
            let scene = q.single(app.world()).unwrap();
            let eye = rest.rotation * (rest.scale * Vec3::new(0.0, 0.03, 0.01));
            assert!(scene.eyes[0].distance(eye) < 1e-6, "{:?}", scene.eyes);
            assert!(scene.sleeps());
            let mut heard = heard_of_the_sea(&mut app).0;
            let mut secs = 0.0;
            while secs < crate::blizzard::RISE_AT - 0.2 {
                app.update();
                secs += 0.05;
                assert_eq!(
                    app.world().get::<Visibility>(beast),
                    Some(&Visibility::Hidden),
                    "at {secs}"
                );
            }
            let mut portal = false;
            while secs < crate::blizzard::CLEARS {
                app.update();
                secs += 0.05;
                let (more, rose) = heard_of_the_sea(&mut app);
                heard.extend(more);
                portal |= rose;
            }
            // Before the snow opens it stands where it is to, and it has laughed.
            assert!(app.world().get::<Rising>(beast).is_none());
            assert_eq!(*app.world().get::<Transform>(beast).unwrap(), rest);
            assert_eq!(heard, ["sounds/cheer.ogg", "sounds/thump.ogg"]);
            assert!(!portal, "a blizzard sounds as its look says");
            while secs < crate::blizzard::LENGTH + 0.2 {
                app.update();
                secs += 0.05;
            }
            assert_eq!(how_many::<crate::sea::Rising>(&mut app), 0, "it has passed");
        }

        #[test]
        fn a_piece_whose_look_is_icebound_comes_up_as_the_ice_bursts() {
            let mut app = with_a_beast_that_awakens(
                false,
                "icebound = { sounds = { forms = \"sounds/cheer.ogg\", cracks = \"sounds/thump.ogg\" } }",
            );
            let beast = beast(&mut app);
            let rest = app.world().get::<Rising>(beast).unwrap().rest;
            assert_eq!(how_many::<crate::portal::Portal>(&mut app), 0);
            assert_eq!(how_many::<crate::sea::Rising>(&mut app), 1);
            let mut heard = heard_of_the_sea(&mut app).0;
            let mut secs = 0.0;
            while secs < crate::icebound::BURSTS - 0.2 {
                app.update();
                secs += 0.05;
                heard.extend(heard_of_the_sea(&mut app).0);
                assert_eq!(
                    app.world().get::<Visibility>(beast),
                    Some(&Visibility::Hidden),
                    "at {secs}"
                );
            }
            // As it forms, and at each crack.
            assert_eq!(
                heard,
                [
                    "sounds/cheer.ogg",
                    "sounds/thump.ogg",
                    "sounds/thump.ogg",
                    "sounds/thump.ogg"
                ]
            );
            while secs < crate::icebound::THAWS {
                app.update();
                secs += 0.05;
            }
            assert!(app.world().get::<Rising>(beast).is_none());
            assert_eq!(*app.world().get::<Transform>(beast).unwrap(), rest);
            while secs < crate::icebound::LENGTH + 0.2 {
                app.update();
                secs += 0.05;
            }
            assert_eq!(how_many::<crate::sea::Rising>(&mut app), 0, "it has gone");
        }

        #[test]
        fn a_piece_whose_look_has_an_umbra_comes_up_out_of_the_dark_before_the_great_eye_opens() {
            let mut app = with_a_beast_that_awakens(
                false,
                "umbra = { eye = [0.0, 0.03, 0.01], sounds = { gathers = \"sounds/cheer.ogg\", wakes = \"sounds/thump.ogg\" } }",
            );
            let beast = beast(&mut app);
            let rest = app.world().get::<Rising>(beast).unwrap().rest;
            assert_eq!(how_many::<crate::portal::Portal>(&mut app), 0);
            let mut q = app.world_mut().query::<&crate::sea::Rising>();
            let scene = q.single(app.world()).unwrap();
            let eye = rest.rotation * (rest.scale * Vec3::new(0.0, 0.03, 0.01));
            assert!(scene.eyes[0].distance(eye) < 1e-6, "{:?}", scene.eyes);
            let mut heard = heard_of_the_sea(&mut app).0;
            let mut secs = 0.0;
            while secs < crate::umbra::RISE_AT - 0.2 {
                app.update();
                secs += 0.05;
                heard.extend(heard_of_the_sea(&mut app).0);
                assert_eq!(
                    app.world().get::<Visibility>(beast),
                    Some(&Visibility::Hidden),
                    "at {secs}"
                );
            }
            assert_eq!(heard, ["sounds/cheer.ogg"]);
            while secs < crate::umbra::WAKES + 0.1 {
                app.update();
                secs += 0.05;
                heard.extend(heard_of_the_sea(&mut app).0);
            }
            // It stands where it is to as the eye opens behind it.
            assert!(app.world().get::<Rising>(beast).is_none());
            assert_eq!(*app.world().get::<Transform>(beast).unwrap(), rest);
            assert_eq!(heard, ["sounds/cheer.ogg", "sounds/thump.ogg"]);
            while secs < crate::umbra::LENGTH + 0.2 {
                app.update();
                secs += 0.05;
            }
            assert_eq!(how_many::<crate::sea::Rising>(&mut app), 0, "it has gone");
        }

        #[test]
        fn a_piece_whose_look_has_a_mire_heaves_itself_up_out_of_it_and_bellows() {
            let mut app = with_a_beast_that_awakens(
                false,
                "mire = { maw = [0.0, 0.03, 0.01], sounds = { gathers = \"sounds/cheer.ogg\", rises = \"sounds/groan.ogg\", wakes = \"sounds/thump.ogg\" } }",
            );
            let beast = beast(&mut app);
            let rest = app.world().get::<Rising>(beast).unwrap().rest;
            assert_eq!(how_many::<crate::portal::Portal>(&mut app), 0);
            // Its maw is where it will be once it stands there.
            let mut q = app.world_mut().query::<&crate::sea::Rising>();
            let scene = q.single(app.world()).unwrap();
            let maw = rest.rotation * (rest.scale * Vec3::new(0.0, 0.03, 0.01));
            assert!(scene.eyes[0].distance(maw) < 1e-6, "{:?}", scene.eyes);
            let mut heard = heard_of_the_sea(&mut app).0;
            let mut secs = 0.0;
            let mut on = |app: &mut App, heard: &mut Vec<String>, until: f32| {
                while secs < until {
                    app.update();
                    secs += 0.05;
                    heard.extend(heard_of_the_sea(app).0);
                }
            };
            on(&mut app, &mut heard, crate::mire::RISE_AT - 0.2);
            assert_eq!(
                app.world().get::<Visibility>(beast),
                Some(&Visibility::Hidden)
            );
            assert_eq!(heard, ["sounds/cheer.ogg"]);
            // Halfway up it is on its way; and it stands there before it bellows.
            let half = crate::mire::RISE_AT + crate::mire::RISE / 2.0;
            on(&mut app, &mut heard, half);
            let at = app.world().get::<Transform>(beast).unwrap().translation.y;
            assert!(at < rest.translation.y - 0.01, "{at}");
            assert_eq!(heard, ["sounds/cheer.ogg", "sounds/groan.ogg"]);
            on(&mut app, &mut heard, crate::mire::WAKES + 0.1);
            assert!(app.world().get::<Rising>(beast).is_none());
            assert_eq!(*app.world().get::<Transform>(beast).unwrap(), rest);
            assert_eq!(heard[2..], ["sounds/thump.ogg"]);
            on(&mut app, &mut heard, crate::mire::LENGTH + 0.2);
            assert_eq!(how_many::<crate::sea::Rising>(&mut app), 0, "it has gone");
        }

        #[test]
        fn a_piece_whose_look_has_a_masque_or_an_abyss_comes_up_and_wakes_to_its_sounds() {
            use crate::{abyss, masque};
            for (scene, rise_at, rise, wakes, closes, length) in [
                (
                    "masque",
                    masque::RISE_AT,
                    masque::RISE,
                    masque::WAKES,
                    masque::CLOSES,
                    masque::LENGTH,
                ),
                (
                    "abyss",
                    abyss::RISE_AT,
                    abyss::RISE,
                    abyss::WAKES,
                    abyss::CLOSES,
                    abyss::LENGTH,
                ),
            ] {
                let mut app = with_a_beast_that_awakens(
                    false,
                    &format!(
                        "{scene} = {{ eyes = [[0.0, 0.03, 0.01]], sounds = {{ gathers = \"sounds/cheer.ogg\", rises = \"sounds/groan.ogg\", wakes = \"sounds/thump.ogg\", closes = \"sounds/tick.ogg\" }} }}"
                    ),
                );
                let beast = beast(&mut app);
                let rest = app.world().get::<Rising>(beast).unwrap().rest;
                assert_eq!(how_many::<crate::portal::Portal>(&mut app), 0, "{scene}");
                let mut q = app.world_mut().query::<&crate::sea::Rising>();
                let there = q.single(app.world()).unwrap();
                let eye = rest.rotation * (rest.scale * Vec3::new(0.0, 0.03, 0.01));
                assert!(there.eyes[0].distance(eye) < 1e-6, "{:?}", there.eyes);
                let mut heard = heard_of_the_sea(&mut app).0;
                let mut secs = 0.0;
                let mut on = |app: &mut App, heard: &mut Vec<String>, until: f32| {
                    while secs < until {
                        app.update();
                        secs += 0.05;
                        heard.extend(heard_of_the_sea(app).0);
                    }
                };
                // Nothing of it is seen until it comes up.
                on(&mut app, &mut heard, rise_at - 0.2);
                let seen = app.world().get::<Visibility>(beast);
                assert_eq!(seen, Some(&Visibility::Hidden), "{scene}");
                assert_eq!(heard, ["sounds/cheer.ogg"], "{scene}");
                on(&mut app, &mut heard, rise_at + rise / 2.0);
                let at = app.world().get::<Transform>(beast).unwrap().translation.y;
                assert!(at < rest.translation.y - 0.01, "{scene}: {at}");
                assert_eq!(heard[1..], ["sounds/groan.ogg"], "{scene}");
                on(&mut app, &mut heard, wakes + 0.1);
                assert!(app.world().get::<Rising>(beast).is_none(), "{scene}");
                assert_eq!(*app.world().get::<Transform>(beast).unwrap(), rest);
                assert_eq!(heard[2..], ["sounds/thump.ogg"], "{scene}");
                on(&mut app, &mut heard, closes + 0.1);
                assert_eq!(heard[3..], ["sounds/tick.ogg"], "{scene}");
                on(&mut app, &mut heard, length + 0.2);
                assert_eq!(how_many::<crate::sea::Rising>(&mut app), 0, "{scene}");
            }
        }

        /// A game whose beast breaks up through the ground (`breach.rs`), in the first of two stages:
        /// it goes from a1 to c3, where a keeper stands on a tower; and neither does in the end.
        fn with_a_beast_that_breaks_out(still_pieces: bool) -> App {
            let mut app = app();
            app.init_asset::<AnimationClip>()
                .init_asset::<AnimationGraph>()
                .init_asset::<bevy::mesh::skinning::SkinnedMeshInverseBindposes>()
                .add_plugins((
                    rig::RigPlugin,
                    crate::sea::SeaSystems,
                    crate::breach::BreachSystems,
                    crate::stages::StagesPlugin,
                ))
                .insert_resource(crate::graphics::Graphics {
                    still_pieces,
                    ..default()
                })
                .insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
                    Duration::from_millis(50),
                ));
            let look = Appearance::parse(
                r#"
games = ["t-breach"]
[board]
gather = "crowd"
[pieces.keeper]
model = "models/rigged_pawn.glb"
clips = { taken = "arrive" }
[pieces.tower]
model = "models/chess/rook.glb"
[pieces.beast]
model = "models/rigged_pawn.glb"
clips = { stands = "idle", dives = "spin", breaches = "arrive" }
breach = { maw = [0.0, 0.03, 0.01], sounds = { rumbles = "sounds/groan.ogg", bursts = "sounds/thump.ogg", swallows = "sounds/cheer.ogg", closes = "sounds/tick.ogg" } }
[badges.tower]
piece = "tower"
"#,
            )
            .unwrap();
            assert!(look.problems().is_empty(), "{:?}", look.problems());
            app.insert_resource(Appearances(vec![look]));
            let badges = serde_json::json!({"view": {"badges": {"c3": ["tower"]}}});
            let mut table = grid_table(
                "t-breach",
                &[("a1", &[("beast", "grey")]), ("c3", &[("keeper", "white")])],
            );
            table.state.state.ext = badges;
            app.world_mut().resource_mut::<WatchStatus>().table = Some(table);
            for _ in 0..3 {
                app.update();
            }
            let mut end = stacks(2, &[("a1", &[]), ("c3", &[("beast", "grey")])]);
            end.state.ext = serde_json::json!({"view": {"badges": {}, "stages": [
                {"at": ["c3"], "piece": "beast", "color": "grey", "from": "a1", "to": "c3",
                 "cells": {"c3": [{"piece": "beast", "color": "grey"},
                    {"piece": "keeper", "color": "white"}]},
                 "view": {"badges": {"c3": ["tower"]}}},
            ]}});
            let mut watch = app.world_mut().resource_mut::<WatchStatus>();
            watch.table.as_mut().unwrap().apply(&Event::Move {
                by: None,
                impulse: 0,
                made_for: false,
                played: crate::net::api::Played::default(),
                seq: 2,
                state: end,
            });
            app
        }

        /// Where each piece of a kind stands, and whether it is seen.
        fn seen_at(app: &mut App, kind: &str) -> Vec<(String, bool)> {
            app.world_mut()
                .query::<(&PieceAt, Option<&Visibility>)>()
                .iter(app.world())
                .filter(|(at, _)| at.piece.piece == kind)
                .map(|(at, seen)| (at.cell.clone(), seen != Some(&Visibility::Hidden)))
                .collect()
        }

        #[test]
        fn a_piece_that_breaks_out_of_the_ground_destroys_what_is_there_as_it_does() {
            use crate::breach;
            let mut app = with_a_beast_that_breaks_out(false);
            heard_of_the_sea(&mut app);
            app.update();
            let mut secs = 0.0;
            let mut heard = Vec::new();
            let on = |app: &mut App, heard: &mut Vec<String>, secs: &mut f32, until: f32| {
                while *secs < until {
                    app.update();
                    *secs += 0.05;
                    heard.extend(heard_of_the_sea(app).0);
                }
            };
            on(&mut app, &mut heard, &mut secs, 0.2);
            // It goes under where it was, and is unseen where it goes, with nothing carried across.
            let mut q = app.world_mut().query::<(&PieceAt, Entity)>();
            let find = |app: &App, q: &mut QueryState<(&PieceAt, Entity)>, kind: &str| {
                q.iter(app.world())
                    .find(|(at, _)| at.piece.piece == kind)
                    .map(|(at, e)| (at.cell.clone(), e))
            };
            let (cell, beast) = find(&app, &mut q, "beast").unwrap();
            assert_eq!(cell, "c3");
            assert_eq!(
                app.world().get::<Visibility>(beast),
                Some(&Visibility::Hidden)
            );
            assert_eq!(how_many::<crate::breach::Diving>(&mut app), 1);
            assert_eq!(how_many::<crate::travel::Traveller>(&mut app), 0);
            assert_eq!(how_many::<BadgeAt>(&mut app), 1);
            let (_, keeper) = find(&app, &mut q, "keeper").unwrap();
            let stood = app.world().get::<Transform>(keeper).unwrap().translation;
            // The table waits, longer than any stage is shown, and what is there with it.
            on(&mut app, &mut heard, &mut secs, breach::BURSTS - 0.15);
            assert!(
                app.world()
                    .resource::<WatchStatus>()
                    .table
                    .as_ref()
                    .unwrap()
                    .staged()
                    .is_some()
            );
            assert!(find(&app, &mut q, "keeper").is_some());
            assert_eq!(how_many::<crate::breach::Diving>(&mut app), 0);
            assert_eq!(heard, ["sounds/groan.ogg"]);
            // It bursts out, and the tower goes; the keeper is thrown up.
            on(&mut app, &mut heard, &mut secs, breach::BURSTS + 0.4);
            assert!(
                app.world()
                    .resource::<WatchStatus>()
                    .table
                    .as_ref()
                    .unwrap()
                    .staged()
                    .is_none()
            );
            assert_eq!(how_many::<BadgeAt>(&mut app), 0);
            assert!(find(&app, &mut q, "keeper").is_none());
            assert_eq!(
                app.world().get::<Visibility>(beast),
                Some(&Visibility::Inherited)
            );
            let thrown = app.world().get::<Transform>(keeper).unwrap().translation;
            assert!(thrown.y > stood.y + 0.01, "{thrown} from {stood}");
            assert!(app.world().get::<Leaving>(keeper).is_none());
            assert_eq!(heard[1..], ["sounds/thump.ogg"]);
            // And swallowed; and the beast stands where it rests in the end.
            on(&mut app, &mut heard, &mut secs, breach::GULPS + 0.15);
            assert!(app.world().get_entity(keeper).is_err());
            assert_eq!(heard[2..], ["sounds/cheer.ogg"]);
            on(&mut app, &mut heard, &mut secs, breach::LENGTH + 1.0);
            assert_eq!(heard[3..], ["sounds/tick.ogg"]);
            assert_eq!(how_many::<crate::sea::Rising>(&mut app), 0);
            let (_, still_there) = find(&app, &mut q, "beast").unwrap();
            assert_eq!(still_there, beast);
            assert!(app.world().get::<Breaching>(beast).is_none());
            let rest = app.world().get::<Rest>(beast).unwrap().0;
            let at = *app.world().get::<Transform>(beast).unwrap();
            assert!(at.translation.distance(rest.translation) < 1e-4);
        }

        #[test]
        fn a_breach_left_behind_is_cut_short() {
            let mut app = with_a_beast_that_breaks_out(false);
            for _ in 0..20 {
                app.update();
            }
            assert_eq!(how_many::<Breaching>(&mut app), 1);
            // All of it is asked for at once: a click.
            let mut watch = app.world_mut().resource_mut::<WatchStatus>();
            watch.table.as_mut().unwrap().end_stages();
            for _ in 0..3 {
                app.update();
            }
            assert_eq!(how_many::<Breaching>(&mut app), 0);
            assert_eq!(seen_at(&mut app, "beast"), [("c3".to_string(), true)]);
            for _ in 0..30 {
                app.update();
            }
            assert_eq!(how_many::<crate::sea::Rising>(&mut app), 0);
        }

        #[test]
        fn with_still_pieces_no_piece_breaks_out_of_the_ground() {
            let mut app = with_a_beast_that_breaks_out(true);
            for _ in 0..3 {
                app.update();
            }
            assert_eq!(how_many::<crate::sea::Rising>(&mut app), 0);
            assert_eq!(how_many::<Breaching>(&mut app), 0);
            assert_eq!(how_many::<Diving>(&mut app), 0);
            // It is there at once, as any piece is.
            assert_eq!(seen_at(&mut app, "beast"), [("c3".to_string(), true)]);
        }

        /// A rigged app whose pawns fall (`taken`) and fight (`fights`), with a clock that moves
        /// 50 ms a frame.
        fn with_falling_pawns(id: &str, cells: &[(&str, &[(&str, &str)])]) -> App {
            let mut app = app();
            app.init_asset::<AnimationClip>()
                .init_asset::<AnimationGraph>()
                .init_asset::<bevy::mesh::skinning::SkinnedMeshInverseBindposes>()
                .add_plugins(rig::RigPlugin)
                .insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
                    Duration::from_millis(50),
                ));
            let look = Appearance::parse(&format!(
                r#"
games = ["{id}"]

[pieces.pawn]
model = "models/rigged_pawn.glb"
clips = {{ stands = "idle", taken = "arrive", fights = "spin" }}
"#
            ))
            .unwrap();
            assert!(look.problems().is_empty(), "{:?}", look.problems());
            app.insert_resource(Appearances(vec![look]));
            app.world_mut().resource_mut::<WatchStatus>().table = Some(grid_table(id, cells));
            for _ in 0..3 {
                app.update();
            }
            app
        }

        fn pieces_at(app: &mut App) -> HashMap<(String, String), Entity> {
            let mut q = app.world_mut().query::<(Entity, &PieceAt)>();
            q.iter(app.world())
                .map(|(e, at)| ((at.cell.clone(), at.piece.color.clone()), e))
                .collect()
        }

        fn main_clip(app: &App, e: Entity) -> Option<AnimationNodeIndex> {
            app.world()
                .get::<AnimationTransitions>(e)
                .and_then(AnimationTransitions::get_main_animation)
        }

        fn clip_node(app: &App, e: Entity, moment: &str) -> Option<AnimationNodeIndex> {
            let mesh = app.world().get::<Mesh3d>(e).unwrap().id();
            app.world().resource::<Rigs>().node(mesh, moment)
        }

        /// A piece taken off the table plays its `taken` where it stood, nothing of the game's
        /// any longer, then shrinks away and is gone; one that only moved is not taken.
        #[test]
        fn a_piece_taken_off_the_table_falls_where_it_stood_and_then_goes() {
            let cells: &[(&str, &[(&str, &str)])] = &[
                ("a1", &[("pawn", "white")]),
                ("b1", &[("pawn", "white")]),
                ("c1", &[("pawn", "black")]),
            ];
            let mut app = with_falling_pawns("t-falls", cells);
            let found = pieces_at(&mut app);
            let (mover, victim) = (
                found[&("b1".to_string(), "white".to_string())],
                found[&("c1".to_string(), "black".to_string())],
            );
            let rest = *app.world().get::<Transform>(victim).unwrap();

            // White takes c1 from b1.
            let mut watch = app.world_mut().resource_mut::<WatchStatus>();
            watch.table.as_mut().unwrap().apply(&Event::Move {
                by: None,
                impulse: 0,
                made_for: false,
                played: Default::default(),
                seq: 2,
                state: stacks(
                    2,
                    &[("a1", &[("pawn", "white")]), ("c1", &[("pawn", "white")])],
                ),
            });
            app.update();
            app.update();
            assert!(
                app.world().get_entity(mover).is_err(),
                "the piece that moved is not taken off: it is drawn where it went"
            );
            assert!(app.world().get::<Leaving>(victim).is_some(), "falling");
            assert!(app.world().get::<PieceAt>(victim).is_none());
            assert_eq!(app.world().get::<Pickable>(victim), Some(&Pickable::IGNORE));
            assert_eq!(main_clip(&app, victim), clip_node(&app, victim, rig::TAKEN));
            assert_eq!(pieces_at(&mut app).len(), 2);
            let mut shrank = false;
            for _ in 0..120 {
                app.update();
                if app.world().get_entity(victim).is_err() {
                    break;
                }
                let t = app.world().get::<Transform>(victim).unwrap();
                shrank |= t.scale.x < rest.scale.x * 0.9;
            }
            assert!(shrank, "it shrinks away");
            assert!(app.world().get_entity(victim).is_err(), "and is gone");
        }

        #[test]
        fn a_piece_leaving_is_whole_while_it_falls_then_shrinks_and_goes() {
            assert_eq!(going(0.0, 1.0), Some(1.0));
            assert_eq!(going(1.0, 1.0), Some(1.0));
            let half = going(1.0 + GOING / 2.0, 1.0).unwrap();
            assert!((half - 0.5).abs() < 1e-4, "{half}");
            assert!(going(1.0 + GOING * 0.999, 1.0).unwrap() >= 0.01);
            assert_eq!(going(1.0 + GOING * 1.01, 1.0), None);
            assert_eq!(
                going(GOING * 1.01, 0.0),
                None,
                "with no fall, it only shrinks"
            );
        }

        /// The pieces where a battle's dice are thrown fight, both sides', and nobody elsewhere;
        /// a throw seen at rest (a game opened mid-battle) is not thrown.
        #[test]
        fn the_pieces_where_a_battles_dice_are_thrown_fight() {
            let cells: &[(&str, &[(&str, &str)])] = &[
                ("a1", &[("pawn", "white"), ("pawn", "black")]),
                ("b1", &[("pawn", "white")]),
            ];
            let mut app = with_falling_pawns("t-fights", cells);
            let found = pieces_at(&mut app);
            let (white, black, away) = (
                found[&("a1".to_string(), "white".to_string())],
                found[&("a1".to_string(), "black".to_string())],
                found[&("b1".to_string(), "white".to_string())],
            );
            let battle = crate::battle::Battle {
                area: "a1".into(),
                area_name: "a1".into(),
                by: None,
                part: Some("dice".into()),
                resolved: false,
                sides: Vec::new(),
                abilities: Vec::new(),
                earlier: None,
            };
            let mut follow = crate::battle::Follow::default();
            follow.battle = Some(battle);
            follow.visible = true;
            follow.thrown = Some((vec![vec![6]], f64::NEG_INFINITY));
            app.insert_resource(follow.clone());
            app.update();
            app.update();
            for e in [white, black, away] {
                assert_ne!(
                    main_clip(&app, e),
                    clip_node(&app, e, rig::FIGHTS),
                    "at rest"
                );
            }
            follow.thrown = Some((vec![vec![6], vec![2]], 1.5));
            app.insert_resource(follow);
            app.update();
            app.update();
            for e in [white, black] {
                assert_eq!(main_clip(&app, e), clip_node(&app, e, rig::FIGHTS));
            }
            assert_ne!(main_clip(&app, away), clip_node(&app, away, rig::FIGHTS));
        }

        /// A game with no board (`board.on = "table"`) whose pieces have a part of their own:
        /// the die's pips, inked.
        fn with_table_look() -> App {
            let mut app = app();
            let look = Appearance::parse(
                r#"
games = ["t-table"]

[board]
on = "table"

[pieces.die]
model = "models/die.glb"
stands = "fitted"
parts = { pips = "ink" }

[materials.ink]
tint = [0.1, 0.2, 0.6]
"#,
            )
            .unwrap();
            assert!(look.problems().is_empty(), "{:?}", look.problems());
            app.insert_resource(Appearances(vec![look]));
            app
        }

        #[test]
        fn a_bag_on_its_tray_stands_in_the_middle_with_each_kind_in_a_socket_and_counted() {
            use crate::net::api::PieceDef;
            let mut app = app();
            app.add_plugins(crate::bag_tray::BagTrayPlugin);
            let look = Appearance::parse(
                r#"
games = ["t-bag"]

[pieces.ember]
model = "models/disc_large.glb"

[bag]
material = "cloth"
cord = "cloth"

[bag.tray]
model = "models/bowl.glb"
parts = ["cloth"]
floor = 0.003
sockets = [{ piece = "ember", at = [0.05, 0.0], count = [0.08, 0.0] }]

[materials.cloth]
tint = [0.7, 0.6, 0.4]
"#,
            )
            .unwrap();
            assert!(look.problems().is_empty(), "{:?}", look.problems());
            app.insert_resource(Appearances(vec![look]));
            let mut table = grid_table("t-bag", &[]);
            table.info.pieces = vec![PieceDef {
                id: "ember".into(),
                pool: "ember".into(),
                ..Default::default()
            }];
            table.info.reserves = [("ember".to_string(), 0)].into();
            table.state.state.ext = serde_json::json!({ "view": { "supply": [{ "piece": "ember", "color": "red", "count": 17 }] } });
            app.world_mut().resource_mut::<WatchStatus>().table = Some(table);
            app.update();
            app.update();
            let named = |app: &mut App, name: &str| {
                let mut q = app.world_mut().query::<(&Name, &Transform)>();
                q.iter(app.world())
                    .find(|(n, _)| n.as_str() == name)
                    .map(|(_, t)| *t)
                    .unwrap_or_else(|| panic!("no {name}"))
            };
            let tray = named(&mut app, "Bag's tray");
            let bag = named(&mut app, "Bag");
            assert!(tray.translation.x < -0.04, "beside the board: {tray:?}");
            // The bag in its middle, on its top, half its size.
            assert!(bag.translation.xz().distance(tray.translation.xz()) < 1e-5);
            assert!(bag.translation.y > 0.0);
            let scale = named(&mut app, "Bag's tray: cloth").scale.x;
            assert!((bag.scale.x - scale * 0.5).abs() < 1e-5, "{bag:?}");
            // The ember in its socket (the tray's children are placed from its middle), and its
            // count beside it, cut with what the bag holds.
            let ember = named(&mut app, "Tray's ember");
            assert!(
                ember
                    .translation
                    .xz()
                    .distance(Vec2::new(0.05 * scale, 0.0))
                    < 1e-5,
                "{ember:?}"
            );
            let count = named(&mut app, "Tray's count of ember");
            assert!(
                count
                    .translation
                    .xz()
                    .distance(Vec2::new(0.08 * scale, 0.0))
                    < 1e-5
            );
            let mut counts = app
                .world_mut()
                .query::<(&crate::bag_tray::TrayCount, &crate::bag_tray::Cut)>();
            let cut: Vec<_> = counts
                .iter(app.world())
                .map(|(c, n)| (c.piece.clone(), n.0))
                .collect();
            assert_eq!(cut, [("ember".to_string(), 17)]);
        }

        #[test]
        fn what_a_seat_draws_comes_out_of_the_bag_to_a_pile_at_its_side() {
            use crate::net::api::PieceDef;
            let mut app = app();
            // Time stands still: on a busy machine what was drawn is otherwise on its way before
            // it is looked at.
            app.insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
                std::time::Duration::ZERO,
            ));
            let look = Appearance::parse(
                r#"
games = ["t-bag"]

[pieces.ember]
model = "models/disc_large.glb"

[pieces.drop]
model = "models/disc_large.glb"

[bag]
material = "cloth"
cord = "cloth"
hold = 3

[materials.cloth]
tint = [0.7, 0.6, 0.4]
"#,
            )
            .unwrap();
            assert!(look.problems().is_empty(), "{:?}", look.problems());
            app.insert_resource(Appearances(vec![look]));
            // Each seat starts with none of either kind: what it holds, it drew.
            let mut table = grid_table("t-bag", &[]);
            table.info.pieces = ["drop", "ember"]
                .map(|id| PieceDef {
                    id: id.into(),
                    pool: id.into(),
                    ..Default::default()
                })
                .to_vec();
            table.info.reserves = [("drop", 0), ("ember", 0)]
                .map(|(k, v)| (k.to_string(), v))
                .into();
            let holds = |ember: u32, drop: u32| {
                serde_json::json!({
                    "white": {"ember": ember, "drop": drop},
                    "black": {"ember": 0, "drop": 0},
                })
            };
            table.state.state.reserves = holds(1, 0);
            app.world_mut().resource_mut::<WatchStatus>().table = Some(table);
            app.update();
            let mut bags = app.world_mut().query::<(&Name, &Transform)>();
            let bag = bags
                .iter(app.world())
                .find(|(n, _)| n.as_str() == "Bag")
                .map(|(_, t)| t.translation)
                .expect("a bag beside the board");
            assert!(bag.x < -0.04 && bag.y.abs() < 1e-4, "{bag}");
            // What a seat holds when the game is opened lies in its pile: nobody saw it drawn.
            let piles = |app: &mut App| {
                let mut q = app
                    .world_mut()
                    .query::<(&InSupply, &Transform, Option<&Rest>, Option<&Route>)>();
                let mut out: Vec<_> = q
                    .iter(app.world())
                    .map(|(s, t, rest, route)| {
                        (
                            (s.pool.clone(), s.index),
                            *t,
                            rest.map(|r| r.0),
                            route.copied(),
                        )
                    })
                    .collect();
                out.sort_by(|a, b| a.0.cmp(&b.0));
                out
            };
            let first = piles(&mut app);
            assert_eq!(first.len(), 1);
            let (ember, lies, rest, _) = &first[0];
            assert_eq!(*ember, ("ember".to_string(), 0));
            assert!(rest.is_none(), "it was not carried");
            assert!(lies.translation.x > 0.04, "at the first seat's right hand");
            // Two more embers and a drop drawn: each sets off from the bag's mouth, small, one
            // after another, for its pile, an ember on the one before.
            let mut watch = app.world_mut().resource_mut::<WatchStatus>();
            watch.table.as_mut().unwrap().state.state.reserves = holds(3, 1);
            app.update();
            let now = piles(&mut app);
            let drawn: Vec<_> = now.iter().filter(|p| p.2.is_some()).collect();
            assert_eq!(now.len(), 4);
            assert_eq!(
                drawn.iter().map(|p| p.0.clone()).collect::<Vec<_>>(),
                [("drop", 0), ("ember", 1), ("ember", 2)].map(|(p, i)| (p.to_string(), i))
            );
            let mut delays: Vec<f32> = drawn.iter().map(|p| p.3.unwrap().delay).collect();
            delays.sort_by(f32::total_cmp);
            assert!(delays[0] == 0.0 && delays[1] > 0.0 && delays[2] > delays[1]);
            for (_, at, rest, _) in &drawn {
                let rest = rest.unwrap();
                assert!(
                    at.translation.xz().distance(bag.xz()) < 1e-6,
                    "from the bag"
                );
                assert!(at.translation.y > 0.05, "out of its mouth");
                assert!(at.scale.x < rest.scale.x, "small as it comes out");
                assert!(rest.translation.x > 0.04, "for the seat's side");
            }
            // The pile: one place, each ember the height of one over the last.
            let ember = |i: usize| {
                let p = now
                    .iter()
                    .find(|p| p.0 == ("ember".to_string(), i))
                    .unwrap();
                p.2.map_or(p.1.translation, |r| r.translation)
            };
            assert!(ember(1).xz().distance(ember(0).xz()) < 1e-6);
            let step = ember(1).y - ember(0).y;
            assert!(step > 0.002 && (ember(2).y - ember(1).y - step).abs() < 1e-6);
            // One laid, and its laying taken back before the move is sent: it lies in its pile
            // again without leaving the bag a second time.
            let mut watch = app.world_mut().resource_mut::<WatchStatus>();
            watch.table.as_mut().unwrap().state.state.reserves = holds(2, 1);
            app.update();
            app.update();
            assert_eq!(piles(&mut app).len(), 3);
        }

        /// The made-up picture board (`areas::MADE_UP`): a picture 8 by 8 lying 0.8 m across.
        fn with_map_look() -> App {
            let mut app = app();
            let look = Appearance::parse(areas::MADE_UP).unwrap();
            assert!(look.problems().is_empty(), "{:?}", look.problems());
            app.insert_resource(Appearances(vec![look]));
            app
        }

        /// Its game, with these positions as the server gives a board of no shape: in a row.
        fn map_table(positions: &[&str], cells: &[(&str, &[(&str, &str)])]) -> Table {
            let mut t = grid_table("t-map", cells);
            t.info.board.kind = "explicit".into();
            t.info.board.positions = positions
                .iter()
                .enumerate()
                .map(|(i, id)| pos(id, i as f32, 0.0))
                .collect();
            t
        }

        /// The meshes drawn under a name, each with its material.
        fn named(app: &mut App, name: &str) -> Vec<(Handle<Mesh>, Handle<StandardMaterial>)> {
            let mut q = app
                .world_mut()
                .query::<(&Name, &Mesh3d, &MeshMaterial3d<StandardMaterial>)>();
            q.iter(app.world())
                .filter(|(n, ..)| n.as_str() == name)
                .map(|(_, mesh, material)| (mesh.0.clone(), material.0.clone()))
                .collect()
        }

        /// Where a point of the made-up picture is on the table.
        fn on_map(x: f32, y: f32) -> Vec2 {
            (Vec2::new(x, y) / 8.0 - 0.5) * 0.8
        }

        /// What a ray straight down on the table at `at` meets of the board's positions: each
        /// cell (an area, or a round space) with a face of its mesh under the point, as it is
        /// drawn, that a click is found on.
        fn cells_under(app: &mut App, at: Vec2) -> Vec<(Entity, String)> {
            use bevy::mesh::{Indices, VertexAttributeValues};
            let mut q = app
                .world_mut()
                .query_filtered::<(Entity, &Spot, &Mesh3d, &Transform), (With<Cell>, With<Pickable>)>();
            let found: Vec<(Entity, String, Handle<Mesh>, Transform)> = q
                .iter(app.world())
                .map(|(e, spot, mesh, t)| (e, spot.0.clone(), mesh.0.clone(), *t))
                .collect();
            let meshes = app.world().resource::<Assets<Mesh>>();
            let mut out: Vec<(Entity, String)> = found
                .into_iter()
                .filter(|(_, _, mesh, t)| {
                    let mesh = meshes.get(mesh).expect("its mesh");
                    let Some(VertexAttributeValues::Float32x3(positions)) =
                        mesh.attribute(Mesh::ATTRIBUTE_POSITION)
                    else {
                        panic!("positions");
                    };
                    let Some(Indices::U32(indices)) = mesh.indices() else {
                        panic!("indices");
                    };
                    indices.chunks(3).any(|i| {
                        let [a, b, c] = [0, 1, 2]
                            .map(|k| t.transform_point(Vec3::from_array(positions[i[k] as usize])));
                        // A face looking up, the point within its three sides.
                        (b - a).cross(c - a).y > 0.0
                            && [(a, b), (b, c), (c, a)]
                                .iter()
                                .all(|(u, v)| (v.xz() - u.xz()).perp_dot(at - u.xz()) <= 0.0)
                    })
                })
                .map(|(e, id, ..)| (e, id))
                .collect();
            out.sort_by(|a, b| a.1.cmp(&b.1));
            out
        }

        /// A made-up game round the 3 by 3 grid for the first `n` of five seats, each with a
        /// label of its own.
        fn seated(id: &str, n: usize) -> Table {
            let mut t = grid_table(id, &[("b2", &[("stone", "green")])]);
            t.info.seats = [
                ("green", "Moss Wardens"),
                ("blue", "Tide Singers"),
                ("red", "Ember Court"),
                ("yellow", "Gilded Reed"),
                ("white", "Pale Orchard"),
            ]
            .iter()
            .take(n)
            .enumerate()
            .map(|(i, (word, label))| SeatDef {
                seat: i as u32 + 1,
                color: word.to_string(),
                label: label.to_string(),
                colors: vec![],
            })
            .collect();
            t
        }

        /// Sits this client in seat `mine` of the table (none: it only watches).
        fn sit(t: &mut Table, mine: Option<u32>) {
            t.game.seats = t
                .info
                .seats
                .iter()
                .map(|s| crate::net::api::GameSeat {
                    seat: s.seat,
                    color: s.color.clone(),
                    name: format!("Player {}", s.seat),
                    bot: String::new(),
                    yours: Some(s.seat) == mine,
                })
                .collect();
        }

        /// How far from `way` (x, z) a piece `at` looks across the table, in radians.
        fn off_from(at: &Transform, way: Vec2) -> f32 {
            let looks = (at.rotation * Vec3::NEG_Z).xz();
            looks.angle_to(way).abs()
        }

        /// Where `entity` is on the table: its place in its parent's, and theirs, up to the
        /// board's root (no `TransformPlugin` here to say it).
        fn on_table(app: &App, mut entity: Entity) -> Transform {
            let mut at = *app.world().get::<Transform>(entity).unwrap();
            while let Some(of) = app.world().get::<ChildOf>(entity) {
                entity = of.parent();
                let parent = app.world().get::<Transform>(entity).copied();
                at = parent.unwrap_or_default().mul_transform(at);
            }
            at
        }

        /// The way a seat's pieces look across the board from its place at the table, the
        /// seat at `front` in front (`facings`): `seat` and `front` its index and that one's
        /// among `n`.
        fn across(seat: usize, front: usize, n: usize) -> Vec2 {
            let turn = TAU * ((seat + n - front) % n) as f32 / n as f32;
            Vec2::new(-turn.sin(), -turn.cos())
        }

        /// A made-up game round the 3 by 3 grid for `n` of `seated`'s seats, this client in
        /// seat `mine` (none: it watches), whose look sits the player's seat in front of the
        /// board: on each cell, as a stack or where the look's `board` says a crowd, a figure
        /// of one seat's, a knight of the next's and a figure of the one after. A figure looks
        /// at the seat in front, whoever's it is (`stands = "front"`); a knight across the
        /// board from its own seat's side, as a chess knight does.
        fn facing(n: usize, mine: Option<u32>, board: &str) -> (Appearance, Table) {
            let look = Appearance::parse(&format!(
                "format = {}\ngames = [\"t-front\"]\n[board]\nfront = \"viewer\"\n{board}\n\
                 [pieces.figure]\nmodel = \"models/chess/king.glb\"\nstands = \"front\"\n\
                 [pieces.knight]\nmodel = \"models/chess/knight.glb\"\nstands = \"forward\"\n",
                appearance::FORMAT
            ))
            .unwrap();
            assert!(look.problems().is_empty(), "{:?}", look.problems());
            let mut t = seated("t-front", n);
            let colors: Vec<String> = t.info.seats.iter().map(|s| s.color.clone()).collect();
            let cells: Vec<(String, Vec<(&str, &str)>)> = (0..9u8)
                .map(|i| {
                    let cell = format!("{}{}", (b'a' + i % 3) as char, 3 - i / 3);
                    let of = |k: usize| colors[(i as usize + k) % n].as_str();
                    (
                        cell,
                        vec![("figure", of(0)), ("knight", of(1)), ("figure", of(2))],
                    )
                })
                .collect();
            let cells: Vec<(&str, &[(&str, &str)])> = cells
                .iter()
                .map(|(cell, stack)| (cell.as_str(), stack.as_slice()))
                .collect();
            t.state = stacks(1, &cells);
            sit(&mut t, mine);
            (look, t)
        }

        /// Each piece on the board, and where it rests: its kind, the index of its color's
        /// seat, and its place.
        fn resting(app: &mut App, colors: &[String]) -> Vec<(String, usize, Transform)> {
            let mut q = app
                .world_mut()
                .query::<(&PieceAt, &Transform, Option<&Rest>)>();
            q.iter(app.world())
                .map(|(at, t, rest)| {
                    let seat = colors.iter().position(|c| *c == at.piece.color).unwrap();
                    (at.piece.piece.clone(), seat, rest.map_or(*t, |r| r.0))
                })
                .collect()
        }

        #[test]
        fn every_figure_looks_at_the_seat_in_front_wherever_the_player_sits() {
            use crate::net::api::{Gesture, LegalSelection, Selections};
            use crate::play::Turn;
            for board in ["", "gather = \"crowd\""] {
                for n in 3..=5 {
                    // The player in the second seat, in the last, and watching.
                    for mine in [Some(2), Some(n as u32), None] {
                        let (look, table) = facing(n, mine, board);
                        let colors: Vec<String> =
                            table.info.seats.iter().map(|s| s.color.clone()).collect();
                        let mut app = app();
                        app.insert_resource(Appearances(vec![look]));
                        app.world_mut().resource_mut::<WatchStatus>().table = Some(table);
                        app.update();
                        // In front, the player's seat, or the first for one who watches.
                        let front = mine.map_or(0, |m| m as usize - 1);
                        let pieces = resting(&mut app, &colors);
                        assert!(pieces.len() >= 2 * 9, "{board:?}, {n} seats: {pieces:?}");
                        for (kind, seat, at) in &pieces {
                            // A figure looks at the player's side of the table, whoever's
                            // it is; a knight across the board from its own seat's side.
                            let way = match kind.as_str() {
                                "figure" => Vec2::Y,
                                _ => across(*seat, front, n),
                            };
                            let off = off_from(at, way);
                            assert!(
                                off <= FORWARD_OFF + 1e-4,
                                "{board:?}, {n} seats, the player in {mine:?}: a {kind} \
                                 of seat {seat} looks {off} off {way}"
                            );
                        }
                        // Not all alike: a figure looks at the seat in front give or take.
                        let figures: Vec<f32> = pieces
                            .iter()
                            .filter(|(kind, ..)| kind == "figure")
                            .map(|(.., at)| (at.rotation * Vec3::NEG_Z).x)
                            .collect();
                        assert!(figures.iter().any(|x| (x - figures[0]).abs() > 1e-3));
                    }
                }
            }

            // The player sits in another seat: the board is laid again from there, the
            // knights from their seats' new places, every figure still looking at the
            // player's side; and one the player's move puts down, see-through, looks there too.
            let (look, mut table) = facing(4, Some(2), "");
            let colors: Vec<String> = table.info.seats.iter().map(|s| s.color.clone()).collect();
            let mut app = app();
            app.insert_resource(Appearances(vec![look]));
            app.world_mut().resource_mut::<WatchStatus>().table = Some(table.clone());
            app.update();
            sit(&mut table, Some(3));
            app.world_mut().resource_mut::<WatchStatus>().table = Some(table.clone());
            app.update();
            for (kind, seat, at) in resting(&mut app, &colors) {
                let way = match kind.as_str() {
                    "figure" => Vec2::Y,
                    _ => across(seat, 2, 4),
                };
                assert!(
                    off_from(&at, way) <= FORWARD_OFF + 1e-4,
                    "a {kind} of {seat}"
                );
            }
            let place = |to: &str| LegalSelection {
                notation: format!("figure {to}"),
                action: "place".into(),
                to: Some(to.into()),
                piece: Some("figure".into()),
                gestures: vec![Gesture::pos(to)],
                ..Default::default()
            };
            let mut turn = Turn::new(table.state.move_seq);
            turn.answered(Selections {
                seat: 3,
                ply: 3,
                made: vec![],
                options: vec![place("a1"), place("c3")],
                complete: false,
                may_end: false,
                state: None,
            });
            app.world_mut().resource_mut::<WatchStatus>().turn = Some(turn);
            for over in ["a1", "c3"] {
                app.world_mut().resource_mut::<Hovering>().0 = Some(over.into());
                app.update();
                let mut ghosts = app.world_mut().query_filtered::<&Transform, With<Ghost>>();
                let shown: Vec<Transform> = ghosts.iter(app.world()).copied().collect();
                assert_eq!(shown.len(), 1, "over {over}");
                let off = off_from(&shown[0], Vec2::Y);
                assert!(off <= FORWARD_OFF + 1e-4, "over {over}: {off}");
            }
        }

        /// A made-up game of three seats whose look sits the player's seat in front: each
        /// seat's emblem with a figure standing on it, and a pen beside it where what the seat
        /// holds stands, the figures looking at the seat in front and a pawn at its pen's own
        /// seat, as anything in a pen does.
        fn facing_pens(mine: Option<u32>) -> (Appearance, Table) {
            let look = Appearance::parse(&format!(
                r#"
                format = {}
                games = ["t-pens-front"]
                [board]
                margin = 4.0
                front = "viewer"
                [pieces.dais]
                model = "models/ring.glb"
                [pieces.pen]
                model = "models/ring.glb"
                [pieces.figure]
                model = "models/chess/king.glb"
                stands = "front"
                [pieces.pawn]
                model = "models/chess/pawn.glb"
                stands = "upright"
                [emblems.seats.green]
                base = "dais"
                piece = "figure"
                [emblems.seats.blue]
                base = "dais"
                piece = "figure"
                [emblems.seats.red]
                base = "dais"
                piece = "figure"
                [captives]
                detail = "held"
                pen = "pen"
                at = [-0.04, -0.01]
                floor = 0.002
                room = [0.2, 0.06]
                "#,
                appearance::FORMAT
            ))
            .unwrap();
            assert!(look.problems().is_empty(), "{:?}", look.problems());
            let mut t = seated("t-pens-front", 3);
            let held = |pieces: serde_json::Value| {
                serde_json::json!({"details": [
                    {"id": "held", "label": "Held", "kind": "pieces", "pieces": pieces}]})
            };
            t.state.state.ext = serde_json::json!({"view": {"seats": {
                "1": held(serde_json::json!([{"piece": "figure", "color": "blue", "count": 2},
                                             {"piece": "pawn", "color": "red", "count": 1}])),
                "2": held(serde_json::json!([{"piece": "figure", "color": "red", "count": 1},
                                             {"piece": "pawn", "color": "green", "count": 1}])),
                "3": held(serde_json::json!([{"piece": "figure", "color": "green", "count": 3}])),
            }}});
            sit(&mut t, mine);
            (look, t)
        }

        #[test]
        fn a_figure_on_an_emblem_or_in_a_pen_looks_at_the_seat_in_front_and_looked_at_the_player() {
            use crate::captives::Floor;
            for mine in [Some(2), Some(3), None] {
                let (look, table) = facing_pens(mine);
                let front = mine.map_or(0, |m| m as usize - 1);
                let mut app = app();
                app.insert_resource(Appearances(vec![look]));
                app.world_mut().resource_mut::<WatchStatus>().table = Some(table);
                app.update();
                app.update();
                // The figure on each seat's emblem.
                let mut q = app.world_mut().query::<(Entity, &Name)>();
                let named: Vec<(Entity, String)> = q
                    .iter(app.world())
                    .map(|(e, n)| (e, n.to_string()))
                    .collect();
                let on_emblems: Vec<Entity> = named
                    .iter()
                    .filter(|(_, n)| n == "Emblem's figure")
                    .map(|(e, _)| *e)
                    .collect();
                assert_eq!(on_emblems.len(), 3);
                for entity in on_emblems {
                    let off = off_from(&on_table(&app, entity), Vec2::Y);
                    assert!(
                        off < 1e-3,
                        "the player in {mine:?}: an emblem's figure {off} off"
                    );
                }
                // What stands in each pen: its figures looking at the seat in front, on the
                // table, and a pawn at its pen's own seat, which is towards +z on its floor.
                let mut q = app.world_mut().query::<(&Floor, &Children)>();
                let floors: Vec<(u32, Vec<Entity>)> = q
                    .iter(app.world())
                    .map(|(f, c)| (f.seat, c.to_vec()))
                    .collect();
                let mut stood = 0;
                for (seat, children) in floors {
                    for captive in children {
                        let kind = app.world().get::<OfKind>(captive).unwrap().0.clone();
                        let own = *app.world().get::<Transform>(captive).unwrap();
                        let at = match kind.as_str() {
                            "figure" => on_table(&app, captive),
                            _ => own,
                        };
                        let off = off_from(&at, Vec2::Y);
                        assert!(
                            off < 1e-3,
                            "the player in {mine:?}: a {kind} in seat {seat}'s pen {off} off"
                        );
                        // In the pen of a seat that is not in front, a figure does not look
                        // at the pen's seat.
                        if kind == "figure" && seat as usize - 1 != front {
                            assert!(off_from(&own, Vec2::Y) > 0.5, "seat {seat}'s pen");
                        }
                        stood += 1;
                    }
                }
                assert_eq!(stood, 8, "the player in {mine:?}");
                // Looked at, a pen stands large facing the player, the camera there: every
                // piece in it too, whatever its look says.
                app.world_mut()
                    .insert_resource(crate::captives::Shown(Some(3)));
                app.update();
                let mut q = app
                    .world_mut()
                    .query_filtered::<(&Name, &Transform), With<RenderLayers>>();
                let looked: Vec<Transform> = q
                    .iter(app.world())
                    .filter(|(n, _)| n.starts_with("Captive"))
                    .map(|(_, t)| *t)
                    .collect();
                assert_eq!(looked.len(), 3);
                for at in looked {
                    assert!(off_from(&at, Vec2::Y) < 1e-5, "{at:?}");
                }
            }
        }

        #[test]
        fn a_figure_in_a_tray_or_a_seats_supply_looks_at_the_seat_in_front() {
            use crate::net::api::PieceDef;
            let figures = |id: &str, kinds: &[&str]| {
                let mut toml = format!(
                    "format = {}\ngames = [\"{id}\"]\n[board]\nfront = \"viewer\"\n",
                    appearance::FORMAT
                );
                for kind in kinds {
                    toml += &format!(
                        "[pieces.{kind}]\nmodel = \"models/chess/king.glb\"\nstands = \"front\"\n"
                    );
                }
                let look = Appearance::parse(&toml).unwrap();
                assert!(look.problems().is_empty(), "{:?}", look.problems());
                look
            };
            // Captured, in the captor's tray: Cool's, the player's, and Warm's across the table.
            let mut table = captures_table(&[("b2", "red")], 3, 2);
            table.info.id = "t-trays-front".into();
            sit(&mut table, Some(2));
            let mut trays = app();
            let look = figures("t-trays-front", &["red", "yellow", "blue", "black"]);
            trays.insert_resource(Appearances(vec![look]));
            trays.world_mut().resource_mut::<WatchStatus>().table = Some(table);
            trays.update();
            trays.update();
            let held = in_trays(&mut trays);
            assert_eq!(held.len(), 5);
            assert!(
                held.iter().any(|(t, ..)| t.seat == 0) && held.iter().any(|(t, ..)| t.seat == 1)
            );
            for (tray, name, at) in held {
                let off = off_from(&at, Vec2::Y);
                assert!(off <= FORWARD_OFF + 1e-4, "{name} in tray {tray:?}: {off}");
            }
            // Still to place, in a line on each seat's side, the player's in the third.
            for n in 3..=5 {
                let mut table = seated("t-supply-front", n);
                table.info.pieces.push(PieceDef {
                    id: "cap".into(),
                    pool: "cap".into(),
                    ..Default::default()
                });
                table.info.reserves = [("cap".to_string(), 3)].into();
                table.state.state.reserves = table
                    .info
                    .seats
                    .iter()
                    .map(|s| (s.color.clone(), serde_json::json!({"cap": 3})))
                    .collect::<serde_json::Map<_, _>>()
                    .into();
                sit(&mut table, Some(3));
                let mut app = app();
                let look = figures("t-supply-front", &["cap"]);
                app.insert_resource(Appearances(vec![look]));
                app.world_mut().resource_mut::<WatchStatus>().table = Some(table);
                app.update();
                let mut q = app.world_mut().query::<(&InSupply, &Transform)>();
                let laid: Vec<(InSupply, Transform)> =
                    q.iter(app.world()).map(|(s, t)| (s.clone(), *t)).collect();
                assert_eq!(laid.len(), n * 3, "{n} seats");
                for (piece, at) in laid {
                    let off = off_from(&at, Vec2::Y);
                    assert!(off <= FORWARD_OFF + 1e-4, "{n} seats: {piece:?} {off} off");
                    assert!((at.rotation * Vec3::Y).distance(Vec3::Y) < 1e-5, "upright");
                }
            }
        }

        /// Each seat's board of words on the table, in seat order: whose it is, where it
        /// lies, and its parts by name, each with its mesh and material.
        type Laid = (
            crate::seat_boards::SeatBoard,
            Transform,
            Vec<(String, Handle<Mesh>, Handle<StandardMaterial>)>,
        );

        fn seat_boards(app: &mut App) -> Vec<Laid> {
            use crate::seat_boards::SeatBoard;
            let mut q = app
                .world_mut()
                .query_filtered::<(Entity, &SeatBoard, &Transform), Without<Pickable>>();
            let mut boards: Vec<(Entity, SeatBoard, Transform)> = q
                .iter(app.world())
                .map(|(e, board, at)| (e, board.clone(), *at))
                .collect();
            boards.sort_by_key(|(_, board, _)| board.seat);
            let mut parts = app.world_mut().query_filtered::<(
                &ChildOf,
                &Name,
                &Mesh3d,
                &MeshMaterial3d<StandardMaterial>,
            ), Without<Pickable>>();
            boards
                .into_iter()
                .map(|(entity, board, at)| {
                    let of = parts
                        .iter(app.world())
                        .filter(|(parent, ..)| parent.parent() == entity)
                        .map(|(_, name, mesh, material)| {
                            (name.to_string(), mesh.0.clone(), material.0.clone())
                        })
                        .collect();
                    (board, at, of)
                })
                .collect()
        }

        #[test]
        fn a_game_whose_look_has_seat_boards_has_one_before_each_seat_with_its_label() {
            use crate::seat_boards::{GAP, SIZE};
            let look = Appearance::parse(
                "games = [\"t-seats\"]\n[seat_boards]\nlines = [\"Player board\"]\n\
                 [seats.yellow]\npaint = [0.8, 0.65, 0.15]",
            )
            .unwrap();
            assert!(look.problems().is_empty(), "{:?}", look.problems());
            let mut app = app();
            app.insert_resource(Appearances(vec![look.clone()]));
            app.world_mut().resource_mut::<WatchStatus>().table = Some(seated("t-seats", 5));
            app.update();
            let boards = seat_boards(&mut app);
            // One for each seat, saying its seat's label as the server gives it.
            let labels: Vec<&str> = boards.iter().map(|(b, ..)| b.label.as_str()).collect();
            assert_eq!(
                labels,
                [
                    "Moss Wardens",
                    "Tide Singers",
                    "Ember Court",
                    "Gilded Reed",
                    "Pale Orchard"
                ]
            );
            let outline = app.world().resource::<BoardOutline>().0.clone();
            let materials = app.world().resource::<Assets<StandardMaterial>>();
            let mut line_meshes = Vec::new();
            let mut label_meshes = Vec::new();
            for (i, (board, at, parts)) in boards.iter().enumerate() {
                // On the table, on the line from its middle to the seat, turned to read from
                // there, its far side beyond the game's board.
                let turn = std::f32::consts::TAU * i as f32 / 5.0;
                let back = Vec2::new(turn.sin(), turn.cos());
                let out = at.translation.xz().dot(back);
                assert_eq!(at.translation.y, 0.0);
                assert!(
                    (at.translation.xz() - back * out).length() < 1e-5,
                    "{board:?}"
                );
                assert!((at.rotation * Vec3::Z).xz().distance(back) < 1e-5);
                let reach = outline.iter().fold(0.0f32, |z, p| z.max(p.dot(back)));
                assert!(out - SIZE.y / 2.0 >= reach + GAP - 1e-5, "{board:?}");
                // Its edge, a band in its seat's paint, and two lines of words engraved: its
                // label, and the look's line.
                let named = |name: &str| -> Vec<_> {
                    parts.iter().filter(|(n, ..)| n.as_str() == name).collect()
                };
                assert_eq!(named("Seat board's edge").len(), 1);
                assert_eq!(named("Seat board's rule").len(), 1);
                let [(_, _, band)] = named("Seat board's band")[..] else {
                    panic!("one band: {board:?}");
                };
                let seat = &seated("t-seats", 5).info.seats[i];
                let paint = appearance::seat_paint(Some(&look), &seat.color, seat.seat);
                assert_eq!(materials.get(band).unwrap().base_color, paint, "{board:?}");
                let [(_, label, ink), (_, line, _)] = named("Seat board's words")[..] else {
                    panic!("two lines of words: {board:?}");
                };
                assert!(
                    materials.get(ink).unwrap().base_color_texture.is_some(),
                    "the engraving's atlas"
                );
                label_meshes.push(label.clone());
                line_meshes.push(line.clone());
            }
            // The look's line is the same on every board; each label is its own.
            assert!(line_meshes.iter().all(|m| *m == line_meshes[0]));
            label_meshes.dedup();
            assert_eq!(label_meshes.len(), 5);
            // The yellow seat's band is the paint its look gives it.
            let (_, _, parts) = &boards[3];
            let band = parts
                .iter()
                .find(|(n, ..)| n == "Seat board's band")
                .unwrap();
            assert_eq!(
                materials.get(&band.2).unwrap().base_color,
                Color::srgb(0.8, 0.65, 0.15)
            );
            // What else stands beside the board keeps clear of them, and the camera frames
            // them all: the first seat's nearer the player, the others to the sides and away.
            assert_eq!(app.world().resource::<BesideBoard>().0.len(), 5);
            let places: Vec<(Vec2, f32)> = boards
                .iter()
                .enumerate()
                .map(|(i, (_, at, _))| {
                    (at.translation.xz(), std::f32::consts::TAU * i as f32 / 5.0)
                })
                .collect();
            let (front, beside, far) = crate::seat_boards::reach(&places, SIZE);
            let built: Vec<BoardBuilt> = app
                .world_mut()
                .resource_mut::<Messages<BoardBuilt>>()
                .drain()
                .collect();
            assert_eq!(built.len(), 1);
            assert!((built[0].size.x - 2.0 * beside).abs() < 1e-5, "{built:?}");
            assert!((built[0].size.y - front - far).abs() < 1e-5, "{built:?}");
            assert!((built[0].middle.y - (front - far) / 2.0).abs() < 1e-5);

            // Two seats: one on the player's side, one across the table.
            app.world_mut().resource_mut::<WatchStatus>().table = Some({
                let mut two = seated("t-seats", 2);
                two.room_code = "CD34EF".into();
                two
            });
            app.update();
            let boards = seat_boards(&mut app);
            assert_eq!(boards.len(), 2);
            assert!(boards[0].1.translation.z > 0.0 && boards[1].1.translation.z < 0.0);
            assert!(boards[0].1.translation.x.abs() < 1e-6);
        }

        #[test]
        fn a_game_whose_look_does_not_ask_has_no_seat_boards() {
            // The same game with no look, and with a look that says nothing of them.
            for look in [None, Some("games = [\"t-seats\"]\n[board]\nmargin = 1")] {
                let mut app = app();
                if let Some(look) = look {
                    let look = Appearance::parse(look).unwrap();
                    app.insert_resource(Appearances(vec![look]));
                }
                app.world_mut().resource_mut::<WatchStatus>().table = Some(seated("t-seats", 5));
                app.update();
                assert!(seat_boards(&mut app).is_empty());
                assert!(app.world().resource::<BesideBoard>().0.is_empty());
                let built: Vec<BoardBuilt> = app
                    .world_mut()
                    .resource_mut::<Messages<BoardBuilt>>()
                    .drain()
                    .collect();
                assert_eq!(built[0].middle, Vec2::ZERO, "framed as it always was");
            }
        }

        /// A look with a board of slate, a wide margin, and emblems for two of its colors: a
        /// dais sunk into the board for each, and a sign on the first's.
        const EMBLEMS: &str = r#"
            games = ["t-emblems"]
            [board]
            margin = 4.0
            material = "slate"
            [materials.slate]
            tint = [0.1, 0.1, 0.12]
            [pieces.dais]
            model = "models/ring.glb"
            rests_at = 0.003
            [pieces.sign]
            model = "models/stone.glb"
            size = 1.5
            [emblems]
            size = 2.0
            sunk = 0.001
            light = 0.02
            [emblems.seats.green]
            base = "dais"
            piece = "sign"
            [emblems.seats.blue]
            base = "dais"
            [seats.green]
            paint = [0.2, 0.6, 0.3]
        "#;

        /// Each seat's emblem on the board, in seat order: whose it is and its light, where
        /// it lies, and what is drawn of it, each by its kind with where it stands.
        type Set = (crate::emblems::Emblem, Transform, Vec<(String, Transform)>);

        fn emblems(app: &mut App) -> Vec<Set> {
            use crate::emblems::Emblem;
            let mut q = app.world_mut().query::<(Entity, &Emblem, &Transform)>();
            let mut found: Vec<(Entity, Emblem, Transform)> = q
                .iter(app.world())
                .map(|(e, emblem, at)| (e, *emblem, *at))
                .collect();
            found.sort_by_key(|(_, emblem, _)| emblem.seat);
            let mut parts = app
                .world_mut()
                .query::<(&ChildOf, &OfKind, &Transform, &Mesh3d)>();
            found
                .into_iter()
                .map(|(entity, emblem, at)| {
                    // The base (the tests' looks' `dais`) first, whatever order the query has.
                    let mut of: Vec<(String, Transform)> = parts
                        .iter(app.world())
                        .filter(|(parent, ..)| parent.parent() == entity)
                        .map(|(_, kind, t, _)| (kind.0.clone(), *t))
                        .collect();
                    of.sort_by_key(|(kind, _)| kind != "dais");
                    (emblem, at, of)
                })
                .collect()
        }

        /// What the board's slab is painted, by its top's material.
        fn slab_paint(app: &mut App) -> Color {
            let mut q = app
                .world_mut()
                .query::<(&Name, &MeshMaterial3d<StandardMaterial>)>();
            let handle = q
                .iter(app.world())
                .find(|(name, _)| name.as_str() == "Board")
                .map(|(_, material)| material.0.clone())
                .expect("the slab");
            let materials = app.world().resource::<Assets<StandardMaterial>>();
            materials.get(&handle).unwrap().base_color
        }

        #[test]
        fn a_game_whose_look_has_emblems_has_one_set_into_the_margin_on_each_seats_side() {
            let look = Appearance::parse(EMBLEMS).unwrap();
            assert!(look.problems().is_empty(), "{:?}", look.problems());
            let mut app = app();
            app.insert_resource(Appearances(vec![look]));
            app.world_mut().resource_mut::<WatchStatus>().table = Some(seated("t-emblems", 4));
            app.update();
            let sets = emblems(&mut app);
            // One for each seat whose color the look names, and none for the others.
            let seats: Vec<u32> = sets.iter().map(|(emblem, ..)| emblem.seat).collect();
            assert_eq!(seats, [1, 2]);
            let outline = app.world().resource::<BoardOutline>().0.clone();
            let (pitch, scale) = {
                let mut kits = app.world_mut().query_filtered::<&Kit, With<BoardRoot>>();
                let kit = kits.single(app.world()).unwrap();
                (kit.layout.pitch, kit.scale)
            };
            let by = scale * 2.0;
            let (ring_low, _) = assets::model_span("models/ring.glb").unwrap();
            let (stone_low, _) = assets::model_span("models/stone.glb").unwrap();
            for (i, (emblem, at, parts)) in sets.iter().enumerate() {
                // In the middle of its seat's side (it reaches as far either way), turned to
                // be read from beyond that side, half way across the margin: two pitches short
                // of the board's edge.
                let turn = std::f32::consts::TAU * i as f32 / 4.0;
                let back = Vec2::new(turn.sin(), turn.cos());
                let out = at.translation.xz().dot(back);
                assert_eq!(at.translation.y, 0.0);
                assert_eq!(at.scale, Vec3::ONE, "its light is drawn in metres");
                assert!((at.translation.xz() - back * out).length() < 1e-5);
                assert!((at.rotation * Vec3::Z).xz().distance(back) < 1e-5);
                let reach = outline.iter().fold(0.0f32, |z, p| z.max(p.dot(back)));
                assert!((reach - out - pitch * 2.0).abs() < 1e-5, "{emblem:?}");
                // Its light: round its base as the look says, drawn as large, on the board.
                assert!((emblem.radius - 0.02 * by).abs() < 1e-7);
                assert_eq!(emblem.top, BOARD_HEIGHT);
                // Its base, twice the size it is on the board, a millimetre of the model
                // under the board's top.
                let (kind, base) = &parts[0];
                assert_eq!(kind, "dais");
                assert_eq!(base.scale, Vec3::splat(by));
                let foot = base.translation.y + ring_low * by;
                assert!((BOARD_HEIGHT - foot - 0.001 * by).abs() < 1e-6, "{foot}");
                assert_eq!(base.translation.xz(), Vec2::ZERO);
                // The first seat's sign in the middle of it, where the base says what is on
                // it rests; the second's look names none.
                match (i, &parts[1..]) {
                    (0, [(kind, sign)]) => {
                        // Half as large again as its model, as its look says: it may fill
                        // more of the base than a piece of the base's own scale would.
                        assert_eq!(kind, "sign");
                        assert_eq!(sign.scale, Vec3::splat(by * 1.5));
                        let stands = sign.translation.y + stone_low * 1.5 * by;
                        assert!((stands - foot - 0.003 * by).abs() < 1e-6, "{stands}");
                        assert_eq!(sign.translation.xz(), Vec2::ZERO);
                    }
                    (1, []) => {}
                    other => panic!("{other:?}"),
                }
            }
            // In its seat's paint: the look's, or the standard look's.
            assert_eq!(sets[0].0.paint, Color::srgb(0.2, 0.6, 0.3));
            assert_eq!(sets[1].0.paint, look::seat_paint("blue", 2));
            // And the board itself is of the look's material, not the wood.
            assert_eq!(slab_paint(&mut app), Color::srgb(0.1, 0.1, 0.12));
        }

        /// A look with five seats' emblems on a small board, a slab, a pen and a lamp beside
        /// each: more than the board's sides have room for at full size.
        const ROUND: &str = r#"
            games = ["t-round"]
            [board]
            margin = 4.0
            [pieces.dais]
            model = "models/ring.glb"
            [pieces.slab]
            model = "models/ring.glb"
            [pieces.tile]
            model = "models/stone.glb"
            [pieces.pen]
            model = "models/ring.glb"
            [pieces.lamp]
            model = "models/stone.glb"
            size = 0.5
            [emblems]
            reach = [-0.06, 0.03]
            [emblems.seats.green]
            base = "dais"
            [emblems.seats.blue]
            base = "dais"
            [emblems.seats.red]
            base = "dais"
            [emblems.seats.yellow]
            base = "dais"
            [emblems.seats.white]
            base = "dais"
            [slates]
            sockets = "places"
            offered = "tiles"
            slate = "slab"
            tablet = "tile"
            at = [-0.04, 0.02]
            places = [[0.0, 0.0]]
            floor = 0.002
            socket_words = [0.009, 0.006]
            face = 0.001
            tablet_words = [0.008, 0.005]
            [captives]
            detail = "held"
            pen = "pen"
            at = [-0.04, -0.02]
            floor = 0.002
            room = [0.02, 0.01]
            [tallies]
            [[tallies.counters]]
            counter = "gold"
            piece = "lamp"
            at = [0.02, 0.0]
        "#;

        #[test]
        fn every_seats_things_lie_square_to_a_side_of_the_slab_however_many_the_seats() {
            use crate::emblems::Emblem;
            let look = Appearance::parse(ROUND).unwrap();
            assert!(look.problems().is_empty(), "{:?}", look.problems());
            let mut app = app();
            app.insert_resource(Appearances(vec![look]));
            app.world_mut().resource_mut::<WatchStatus>().table = Some(seated("t-round", 5));
            app.update();
            let slab = app.world().resource::<BoardOutline>().0.clone();
            let (edge, pieces) = {
                let mut kits = app.world_mut().query_filtered::<&Kit, With<BoardRoot>>();
                let kit = kits.single(app.world()).unwrap();
                let pieces: HashMap<String, (Vec3, Vec3, f32)> = kit
                    .pieces
                    .iter()
                    .map(|(id, k)| (id.clone(), (k.low, k.high, k.size)))
                    .collect();
                (kit.edge.clone(), pieces)
            };
            let mut q = app.world_mut().query::<(Entity, &Emblem, &Transform)>();
            let mut emblems: Vec<(Entity, u32, Transform)> = q
                .iter(app.world())
                .map(|(e, emblem, at)| (e, emblem.seat, *at))
                .collect();
            emblems.sort_by_key(|(_, seat, _)| *seat);
            assert_eq!(emblems.len(), 5);
            let mut parts = app
                .world_mut()
                .query::<(&ChildOf, &OfKind, &Transform, &Mesh3d)>();
            // Each seat's things, as boxes on the table (the board is square to the table, so
            // they are too), and how large its base is drawn.
            let mut boxes: Vec<(u32, Rect)> = Vec::new();
            let mut drawn = Vec::new();
            for (entity, seat, at) in &emblems {
                let back = (at.rotation * Vec3::Z).xz();
                // Read from outside a side of the board: its way out is one of the four.
                let side = [Vec2::Y, Vec2::X, Vec2::NEG_Y, Vec2::NEG_X]
                    .iter()
                    .position(|way| way.distance(back) < 1e-5)
                    .unwrap_or_else(|| panic!("seat {seat} square to a side: {back}"));
                // Before the player, at the right, two across, at the left, as they sit.
                let wanted = match seat {
                    1 => 0,
                    2 => 1,
                    3 | 4 => 2,
                    _ => 3,
                };
                assert_eq!(side, wanted, "seat {seat}");
                let laid: Vec<(String, Transform)> = parts
                    .iter(app.world())
                    .filter(|(of, ..)| of.parent() == *entity)
                    .map(|(_, kind, t, _)| (kind.0.clone(), *t))
                    .collect();
                let kinds: BTreeSet<&str> = laid.iter().map(|(k, _)| k.as_str()).collect();
                assert_eq!(kinds, BTreeSet::from(["dais", "lamp", "pen", "slab"]));
                for (kind, t) in &laid {
                    let (low, high, size) = pieces[kind];
                    if kind == "dais" {
                        drawn.push(t.scale.x / size);
                    }
                    let corners = [
                        (low.x, low.z),
                        (high.x, low.z),
                        (high.x, high.z),
                        (low.x, high.z),
                    ]
                    .map(|(x, z)| {
                        let local = t.translation + Vec3::new(x, 0.0, z) / size * t.scale;
                        (at.translation + at.rotation * local).xz()
                    });
                    for c in corners {
                        // On the slab, and beyond the playing area: in the margin.
                        assert!(
                            crate::tallies::within(&slab, c),
                            "seat {seat}'s {kind}: {c}"
                        );
                        assert!(
                            !crate::tallies::within(&edge, c),
                            "seat {seat}'s {kind}: {c}"
                        );
                    }
                    let (lo, hi) = corners.iter().fold(
                        (Vec2::splat(f32::INFINITY), Vec2::splat(f32::NEG_INFINITY)),
                        |(lo, hi), c| (lo.min(*c), hi.max(*c)),
                    );
                    boxes.push((*seat, Rect::from_corners(lo, hi)));
                }
            }
            // No seat's things over another's.
            for (i, (seat, a)) in boxes.iter().enumerate() {
                for (other, b) in &boxes[i + 1..] {
                    if seat != other {
                        assert!(a.intersect(*b).is_empty(), "seats {seat} and {other}");
                    }
                }
            }
            // Smaller than the look says, where the sides have too little room, and alike.
            assert!(
                drawn.iter().all(|d| (d - drawn[0]).abs() < 1e-6),
                "{drawn:?}"
            );
            assert!(drawn[0] < 1.0 && drawn[0] > 0.2, "{drawn:?}");
        }

        #[test]
        fn a_game_whose_look_says_nothing_of_them_has_no_emblems_and_a_board_of_wood() {
            let wood = {
                let mut app = app();
                app.world_mut().resource_mut::<WatchStatus>().table = Some(seated("t-emblems", 4));
                app.update();
                assert!(emblems(&mut app).is_empty());
                slab_paint(&mut app)
            };
            let mut app = app();
            let look = Appearance::parse("games = [\"t-emblems\"]\n[board]\nmargin = 4").unwrap();
            app.insert_resource(Appearances(vec![look]));
            app.world_mut().resource_mut::<WatchStatus>().table = Some(seated("t-emblems", 4));
            app.update();
            assert!(emblems(&mut app).is_empty());
            assert_eq!(slab_paint(&mut app), wood);
            assert_ne!(wood, Color::srgb(0.1, 0.1, 0.12));
        }

        /// The emblems' look with what each seat has beside its emblem: a lamp and a number
        /// for its gold, and its coins in stacks of two, which a seat that is told what each
        /// is worth may look at.
        fn tallies_look() -> Appearance {
            let said = format!(
                "{}{}",
                EMBLEMS.replace("t-emblems", "t-tallies"),
                r#"
            [pieces.lamp]
            model = "models/stone.glb"
            size = 0.5
            [pieces.coin]
            model = "models/ring.glb"
            [pieces.coin-two]
            model = "models/ring.glb"
            [tallies]
            figures = 0.01
            cut = [0.3, 0.4, 0.7]
            rim = true
            [[tallies.counters]]
            counter = "gold"
            piece = "lamp"
            at = [0.03, -0.01]
            [[tallies.piles]]
            counter = "coins"
            piece = "coin"
            at = [0.03, 0.02]
            most = 2
            values = "worth"
            shown = "open"
            faces = { 2 = "coin-two" }
            [[tallies.piles]]
            counter = "coins"
            piece = "coin"
            at = [0.0, 0.2]
            "#
            );
            let look = Appearance::parse(&said).unwrap();
            assert!(look.problems().is_empty(), "{:?}", look.problems());
            look
        }

        /// The game of `tallies_look` for two seats, the first's coins known to this client, on
        /// a board long enough for each seat's things to lie along its side at full size.
        fn tallied(coins: &[i64]) -> Table {
            let mut t = seated("t-tallies", 2);
            t.info.board.positions = (0..27)
                .map(|i| {
                    let id = format!("{}{}", (b'a' + i % 9) as char, 3 - i / 9);
                    pos(&id, (i % 9) as f32, (i / 9) as f32)
                })
                .collect();
            t.state.state.ext = serde_json::json!({"view": {"seats": {
                "1": {"counters": [
                    {"id": "gold", "label": "Gold", "value": 7},
                    {"id": "coins", "label": "Coins", "value": coins.len()}],
                    "worth": coins},
                "2": {"counters": [
                    {"id": "gold", "label": "Gold", "value": 0},
                    {"id": "coins", "label": "Coins", "value": 1}]},
            }}});
            t
        }

        /// What `piles` finds.
        type Piles = BTreeMap<(u32, usize), Vec<(usize, bool, bool, Transform)>>;

        /// Each pile's pieces, by the pile's seat and which of the look's it is: each one's
        /// place in the pile, whether a click looks at it and takes one, and where it lies.
        fn piles(app: &mut App) -> Piles {
            use crate::tallies::{Pile, Token};
            let mut found: Piles = app
                .world_mut()
                .query::<&Pile>()
                .iter(app.world())
                .map(|pile| ((pile.seat, pile.pile), Vec::new()))
                .collect();
            let mut q = app
                .world_mut()
                .query::<(&Token, &ChildOf, &Transform, Has<Pickable>, &OfKind)>();
            let tokens: Vec<_> = q
                .iter(app.world())
                .map(|(token, of, at, picked, kind)| {
                    assert_eq!(kind.0, "coin");
                    (*token, of.parent(), *at, picked)
                })
                .collect();
            for (token, parent, at, picked) in tokens {
                let pile = *app.world().get::<Pile>(parent).expect("a pile's own");
                found.get_mut(&(pile.seat, pile.pile)).unwrap().push((
                    token.index,
                    token.looks,
                    picked,
                    at,
                ));
            }
            found.values_mut().for_each(|all| all.sort_by_key(|t| t.0));
            found
        }

        #[test]
        fn what_each_seat_has_is_counted_beside_its_emblem_as_its_look_says() {
            use crate::tallies::Tally;
            let mut app = app();
            app.insert_resource(Appearances(vec![tallies_look()]));
            app.world_mut().resource_mut::<WatchStatus>().table = Some(tallied(&[2, 1, 2]));
            app.update();
            let scale = {
                let mut kits = app.world_mut().query_filtered::<&Kit, With<BoardRoot>>();
                kits.single(app.world()).unwrap().scale
            };
            // As much larger than on the board as the emblems are, and a metre of the look
            // that much on the table (the base's model at its own size).
            let by = scale * 2.0;
            let (stone_low, stone_high) = assets::model_span("models/stone.glb").unwrap();
            let emblem_of = |app: &App, entity: Entity| {
                let parent = app.world().get::<ChildOf>(entity).unwrap().parent();
                app.world()
                    .get::<crate::emblems::Emblem>(parent)
                    .unwrap()
                    .seat
            };
            // Each seat's gold: where its number is engraved in the board, under the seat's
            // emblem, every seat's in the one cut the board's coordinates are made with
            // (`tallies::count` cuts the number itself: its own test).
            type Number = (Entity, Tally, Transform, Handle<StandardMaterial>);
            let mut numbers: Vec<Number> = app
                .world_mut()
                .query::<(
                    Entity,
                    &Tally,
                    &Transform,
                    &MeshMaterial3d<StandardMaterial>,
                )>()
                .iter(app.world())
                .map(|(e, tally, at, ink)| (e, tally.clone(), *at, ink.0.clone()))
                .collect();
            numbers.sort_by_key(|n| n.1.seat);
            assert_eq!(numbers.len(), 2);
            assert_eq!(numbers[0].3, numbers[1].3);
            {
                let materials = app.world().resource::<Assets<StandardMaterial>>();
                let ink = materials.get(&numbers[0].3).unwrap();
                assert!(ink.normal_map_texture.is_some(), "a cut, not a print");
                assert_eq!(ink.base_color, Color::srgb(0.3, 0.4, 0.7), "tinted as said");
                assert_eq!(ink.alpha_mode, AlphaMode::Blend);
            }
            let (stone_lo, stone_hi) = assets::model_bounds("models/stone.glb").unwrap();
            let lamp_right = 0.03 * by + (stone_hi.x - stone_lo.x) / 2.0 * 0.5 * by;
            for (entity, tally, at, _) in &numbers {
                assert_eq!(emblem_of(&app, *entity), tally.seat);
                assert_eq!(tally.counter, "gold");
                // A figure's cell as large as the look says, lying flat, read from the seat.
                assert!((at.scale.x - 0.01 * by).abs() < 1e-7, "{at:?}");
                assert_eq!(at.rotation, Quat::IDENTITY);
                // It begins just clear of its piece's right side, level with the piece, and
                // lies on the board, a hair over it.
                assert!(at.translation.x > lamp_right, "{at:?}");
                assert!(at.translation.x < lamp_right + 0.01 * by);
                assert!((at.translation.z + 0.01 * by).abs() < 0.001 * by);
                assert!((at.translation.y - BOARD_HEIGHT - 0.0002).abs() < 1e-6);
                // A line round it in its seat's paint, under the cut and over the board.
                let mut rims = app
                    .world_mut()
                    .query::<(&crate::tallies::Rim, &ChildOf, &Transform)>();
                let (rim, _, under) = rims
                    .iter(app.world())
                    .find(|(_, of, _)| of.parent() == *entity)
                    .expect("its rim");
                let paint = match tally.seat {
                    1 => Color::srgb(0.2, 0.6, 0.3),
                    _ => look::seat_paint("blue", 2),
                };
                assert_eq!(rim.paint, paint);
                let lies = under.translation.y * at.scale.y;
                assert!(lies < 0.0 && lies > -0.0002, "{lies}");
            }
            // Its piece, nobody's, standing on the board where the look puts it from the
            // emblem's middle: to the seat's right, and towards the board.
            let mut lamps = app
                .world_mut()
                .query::<(Entity, &OfKind, &Transform)>()
                .iter(app.world())
                .filter(|(_, kind, _)| kind.0 == "lamp")
                .map(|(e, _, at)| (e, *at))
                .collect::<Vec<_>>();
            lamps.sort_by_key(|(e, _)| emblem_of(&app, *e));
            assert_eq!(lamps.len(), 2);
            for (_, at) in &lamps {
                assert!(at.translation.xz().distance(Vec2::new(0.03, -0.01) * by) < 1e-6);
                assert_eq!(at.scale, Vec3::splat(by * 0.5));
                let foot = at.translation.y + stone_low * 0.5 * by;
                assert!((foot - BOARD_HEIGHT).abs() < 1e-6, "{foot}");
            }
            assert!(stone_high > stone_low);
            // The first seat's three coins, in stacks of two: two on one another, the third
            // beside them; this client is told what each is worth, so a click looks at them.
            let found = piles(&mut app);
            let (ring_low, ring_high) = assets::model_span("models/ring.glb").unwrap();
            let thick = (ring_high - ring_low) * by;
            let mine = &found[&(1, 0)];
            assert_eq!(mine.len(), 3);
            for (index, looks, picked, _) in mine {
                assert!(*looks && *picked, "coin {index}");
            }
            let (first, second, third) = (mine[0].3, mine[1].3, mine[2].3);
            assert!(
                (first.translation.y + ring_low * by).abs() < 1e-6,
                "on the board"
            );
            assert!((second.translation.y - first.translation.y - thick).abs() < 1e-6);
            assert!(second.translation.xz().distance(first.translation.xz()) > 0.0);
            assert_ne!(second.rotation, first.rotation);
            assert!((third.translation.y - first.translation.y).abs() < 1e-6);
            assert!(third.translation.x > first.translation.x + 0.01 * by);
            assert_eq!(first.scale, Vec3::splat(by));
            // The second seat's one coin only shows: nobody here knows what it is worth.
            assert_eq!(found[&(2, 0)].len(), 1);
            assert!(!found[&(2, 0)][0].1 && !found[&(2, 0)][0].2);
            // A pile the look puts beyond the board's edge lies on the table, and one that
            // names no list of worths is never looked at.
            let far = &found[&(1, 1)];
            assert_eq!(far.len(), 3);
            assert!(far.iter().all(|(_, looks, picked, _)| !looks && !picked));
            let pile_at = |app: &mut App, seat: u32, pile: usize| {
                let mut q = app
                    .world_mut()
                    .query::<(&crate::tallies::Pile, &Transform)>();
                q.iter(app.world())
                    .find(|(p, _)| (p.seat, p.pile) == (seat, pile))
                    .map(|(_, at)| *at)
                    .unwrap()
            };
            assert_eq!(pile_at(&mut app, 1, 0).translation.y, BOARD_HEIGHT);
            assert_eq!(pile_at(&mut app, 1, 1).translation.y, 0.0);
            // One spent: the pile is as the position has it.
            app.world_mut().resource_mut::<WatchStatus>().table = Some(tallied(&[1, 2]));
            app.update();
            app.update();
            let found = piles(&mut app);
            assert_eq!(found[&(1, 0)].len(), 2);
            assert_eq!(found[&(2, 0)].len(), 1);
        }

        #[test]
        fn pieces_a_seat_has_turned_face_up_lie_as_their_worths_and_anybody_may_look() {
            use crate::tallies::{Pile, Token};
            let mut app = app();
            app.insert_resource(Appearances(vec![tallies_look()]));
            // The second seat, not this client's to know the hidden worths of, has turned
            // three coins face up (two with a face of their own) and holds one more.
            let mut table = tallied(&[]);
            table.state.state.ext["view"]["seats"]["2"]["open"] = serde_json::json!([2, 7, 2]);
            app.world_mut().resource_mut::<WatchStatus>().table = Some(table.clone());
            app.update();
            let theirs = |app: &mut App| {
                let pile = app
                    .world_mut()
                    .query::<(Entity, &Pile)>()
                    .iter(app.world())
                    .find(|(_, p)| (p.seat, p.pile) == (2, 0))
                    .map(|(e, _)| e)
                    .unwrap();
                let mut q = app
                    .world_mut()
                    .query::<(&Token, &ChildOf, &OfKind, Has<Pickable>, &Transform)>();
                let mut found: Vec<(usize, String, bool, bool, Transform)> = q
                    .iter(app.world())
                    .filter(|(_, of, ..)| of.parent() == pile)
                    .map(|(t, _, kind, picked, at)| (t.index, kind.0.clone(), t.looks, picked, *at))
                    .collect();
                found.sort_by_key(|t| t.0);
                found
            };
            let found = theirs(&mut app);
            // In stacks of two: the three face up, each as its worth's piece (or as it lies,
            // where the look has none for it), then the one face down in a stack of its own.
            let kinds: Vec<(usize, &str)> = found.iter().map(|t| (t.0, t.1.as_str())).collect();
            assert_eq!(
                kinds,
                [(0, "coin-two"), (1, "coin"), (2, "coin-two"), (4, "coin")]
            );
            // Anybody may look: every piece of the pile takes the click.
            assert!(
                found
                    .iter()
                    .all(|(_, _, looks, picked, _)| *looks && *picked)
            );
            let (first, down) = (found[0].4, found[3].4);
            assert!(
                (down.translation.y - first.translation.y).abs() < 1e-6,
                "on the board"
            );
            assert!(down.translation.x > found[2].4.translation.x + 0.005);
            // One more turned up: the pile is laid again as the position has it.
            table.state.state.ext["view"]["seats"]["2"]["open"] = serde_json::json!([2, 7, 2, 2]);
            table.state.state.ext["view"]["seats"]["2"]["counters"][1]["value"] = 0.into();
            app.world_mut().resource_mut::<WatchStatus>().table = Some(table);
            app.update();
            app.update();
            let kinds: Vec<(usize, String)> =
                theirs(&mut app).into_iter().map(|t| (t.0, t.1)).collect();
            let wanted = [
                (0, "coin-two"),
                (1, "coin"),
                (2, "coin-two"),
                (3, "coin-two"),
            ];
            assert_eq!(kinds.len(), wanted.len());
            for ((at, kind), wanted) in kinds.iter().zip(wanted) {
                assert_eq!((*at, kind.as_str()), wanted);
            }
        }

        #[test]
        fn a_pile_looked_at_is_laid_piece_by_piece_on_the_spreads_stage() {
            use crate::spread::{self, Model, Stage};
            let mut app = app();
            app.insert_resource(Appearances(vec![tallies_look()]));
            app.world_mut().resource_mut::<WatchStatus>().table = Some(tallied(&[2, 1]));
            app.update();
            let stages = |app: &mut App| {
                let mut q = app.world_mut().query::<&Stage>();
                q.iter(app.world()).copied().collect::<Vec<_>>()
            };
            assert!(stages(&mut app).is_empty());
            app.world_mut().resource_mut::<crate::tallies::Looked>().0 =
                vec!["coin-two".into(), "coin".into()];
            app.update();
            let scale = {
                let mut kits = app.world_mut().query_filtered::<&Kit, With<BoardRoot>>();
                kits.single(app.world()).unwrap().scale
            };
            let [stage] = stages(&mut app)[..] else {
                panic!("one stage");
            };
            assert_eq!(stage.count, 2);
            let (lo, hi) = assets::model_bounds("models/ring.glb").unwrap();
            assert!((stage.radius - (hi.x - lo.x).max(hi.z - lo.z) / 2.0 * scale).abs() < 1e-6);
            // Each by itself under its own node, side by side, on the spread's layer.
            let mut models: Vec<(usize, Entity, Transform)> = app
                .world_mut()
                .query::<(&Model, Entity, &Transform)>()
                .iter(app.world())
                .map(|(model, e, at)| (model.0, e, *at))
                .collect();
            models.sort_by_key(|m| m.0);
            assert_eq!(models.len(), 2);
            let mut q = app
                .world_mut()
                .query::<(&OfKind, &ChildOf, &RenderLayers, &Transform)>();
            for ((i, node, at), wanted) in models.iter().zip(["coin-two", "coin"]) {
                assert!((at.translation - stage.at(*i)).length() < 1e-6);
                let (kind, _, layers, piece) = q
                    .iter(app.world())
                    .find(|(_, of, ..)| of.parent() == *node)
                    .expect("its piece");
                assert_eq!(kind.0, wanted);
                assert_eq!(*layers, RenderLayers::layer(spread::LAYER));
                assert_eq!(piece.scale, Vec3::splat(scale));
            }
            // Put back: the stage goes.
            app.world_mut()
                .resource_mut::<crate::tallies::Looked>()
                .0
                .clear();
            app.update();
            assert!(stages(&mut app).is_empty());
        }

        /// A look with a slab of three places beside each emblem, and tablets to lie in them.
        const SLATES: &str = r#"
            games = ["t-slates"]
            [board]
            margin = 4.0
            [pieces.dais]
            model = "models/ring.glb"
            [pieces.slab]
            model = "models/ring.glb"
            [pieces.tile]
            model = "models/stone.glb"
            [emblems.seats.green]
            base = "dais"
            [emblems.seats.blue]
            base = "dais"
            [slates]
            sockets = "places"
            offered = "tiles"
            slate = "slab"
            tablet = "tile"
            at = [-0.04, 0.0]
            places = [[-0.01, 0.0], [0.0, 0.0], [0.01, 0.0]]
            floor = 0.002
            socket_words = [0.009, 0.006]
            face = 0.001
            tablet_words = [0.008, 0.005]
        "#;

        /// Two seats, the first with a tablet in its second place.
        fn slated(first: serde_json::Value) -> Table {
            let mut t = seated("t-slates", 2);
            t.state.state.ext = serde_json::json!({"view": {"seats": {
                "1": {"places": [
                    first,
                    {"words": "Pay 6.", "done": true,
                     "tablet": {"title": "Hide", "words": "It hides.", "color": "blue"}},
                    {"words": "Win."}]},
                "2": {"places": [{"words": "Wait."}]},
            }}});
            t
        }

        /// What each place of each slab holds as the board laid it: by seat and place, the
        /// kinds of the pieces in it and how many words are written in it, and its children.
        /// What a place holds: the kinds of the pieces in it, how many words are written in
        /// it, and its children.
        type InPlace = (Vec<String>, usize, Vec<Entity>);

        fn places(app: &mut App) -> BTreeMap<(u32, usize), InPlace> {
            use crate::slates::Place;
            let mut q = app
                .world_mut()
                .query::<(Entity, &Place, Option<&Children>)>();
            let found: Vec<(Entity, Place, Vec<Entity>)> = q
                .iter(app.world())
                .map(|(e, place, children)| {
                    (e, *place, children.map(|c| c.to_vec()).unwrap_or_default())
                })
                .collect();
            let mut out = BTreeMap::new();
            for (_, place, children) in found {
                let mut kinds = Vec::new();
                let mut words = 0;
                let mut all = children.clone();
                while let Some(e) = all.pop() {
                    let entity = app.world().entity(e);
                    if let Some(kind) = entity.get::<OfKind>() {
                        kinds.push(kind.0.clone());
                    }
                    if entity.get::<Name>().is_some_and(|n| n.as_str() == "Words") {
                        words += 1;
                    }
                    if let Some(more) = entity.get::<Children>() {
                        all.extend(more.iter());
                    }
                }
                out.insert((place.seat, place.index), (kinds, words, children));
            }
            out
        }

        #[test]
        fn each_seats_slab_lies_beside_its_emblem_its_places_holding_what_the_view_says() {
            use crate::emblems::Emblem;
            use crate::slates::{Holds, Slate};
            let look = Appearance::parse(SLATES).unwrap();
            assert!(look.problems().is_empty(), "{:?}", look.problems());
            let mut app = app();
            app.insert_resource(Appearances(vec![look]));
            app.world_mut().resource_mut::<WatchStatus>().table =
                Some(slated(serde_json::json!({"words": "Pay 4."})));
            app.update();
            app.update();
            // A slab under each seat's emblem, to the seat's left, which a click looks at.
            let mut q = app
                .world_mut()
                .query::<(&Slate, &ChildOf, &Transform, Has<Pickable>)>();
            let mut slates: Vec<(Slate, Entity, Transform, bool)> = q
                .iter(app.world())
                .map(|(s, of, at, picks)| (*s, of.parent(), *at, picks))
                .collect();
            slates.sort_by_key(|s| s.0.seat);
            assert_eq!(slates.len(), 2);
            for (slate, emblem, at, picks) in &slates {
                assert_eq!(app.world().get::<Emblem>(*emblem).unwrap().seat, slate.seat);
                assert!(at.translation.x < 0.0 && at.translation.z.abs() < 1e-6);
                assert!(picks);
            }
            let laid = places(&mut app);
            // Three places for each, whatever the view lists.
            assert_eq!(laid.len(), 6);
            // Words in each place the view names, a tablet with its words in the second.
            assert_eq!(laid[&(1, 0)].0, Vec::<String>::new());
            assert_eq!(laid[&(1, 0)].1, 1);
            assert_eq!(laid[&(1, 1)].0, ["tile"]);
            assert_eq!(laid[&(1, 1)].1, 1);
            assert_eq!((laid[&(2, 0)].1, laid[&(2, 1)].1), (1, 0));
            let mut holds = app.world_mut().query::<(&crate::slates::Place, &Holds)>();
            let second = holds
                .iter(app.world())
                .find(|(p, _)| (p.seat, p.index) == (1, 1))
                .map(|(_, h)| h.clone())
                .unwrap();
            assert_eq!(second.tablet.unwrap().color, "blue");
            // A tablet earned since lies in the first place; the second is left as it was.
            let before = laid[&(1, 1)].2.clone();
            app.world_mut().resource_mut::<WatchStatus>().table = Some(slated(serde_json::json!(
                {"words": "Pay 4.", "done": true, "tablet": {"title": "Grab", "words": "It grabs."}}
            )));
            app.update();
            app.update();
            let laid = places(&mut app);
            assert_eq!(laid[&(1, 0)].0, ["tile"]);
            assert_eq!(laid[&(1, 1)].2, before);
        }

        /// A made-up game with two seats' emblems and a pen beside each, its room 200 mm by 60
        /// on the pen's model, where the pieces of each seat's detail `held` stand.
        const PENS: &str = r#"
            format = 28
            games = ["t-pens"]
            [board]
            margin = 4.0
            [pieces.dais]
            model = "models/ring.glb"
            [pieces.pen]
            model = "models/ring.glb"
            [pieces.pawn]
            model = "models/chess/pawn.glb"
            stands = "upright"
            [pieces.king]
            model = "models/chess/king.glb"
            stands = "upright"
            [emblems.seats.green]
            base = "dais"
            [emblems.seats.blue]
            base = "dais"
            [captives]
            detail = "held"
            pen = "pen"
            at = [-0.04, -0.01]
            floor = 0.002
            room = [0.2, 0.06]
        "#;

        /// Two seats, the first holding `pawns` of the second's pawns and a king of its own
        /// color, the second nothing.
        fn penned(pawns: u32) -> Table {
            let mut t = seated("t-pens", 2);
            t.state.state.ext = serde_json::json!({"view": {"seats": {
                "1": {"details": [
                    {"id": "pool", "label": "Pool", "kind": "pieces",
                     "pieces": [{"piece": "pawn", "color": "green", "count": 7}]},
                    {"id": "held", "label": "Held", "kind": "pieces",
                     "pieces": [{"piece": "pawn", "color": "blue", "count": pawns},
                                {"piece": "king", "color": "green", "count": 1}]}]},
                "2": {"details": []},
            }}});
            t
        }

        /// What stands in each seat's pen, by seat: each piece's kind, the material it wears,
        /// and where it stands on the pen's floor.
        fn in_pens(
            app: &mut App,
        ) -> BTreeMap<u32, Vec<(String, AssetId<StandardMaterial>, Transform)>> {
            use crate::captives::Floor;
            let mut q = app.world_mut().query::<(&Floor, Option<&Children>)>();
            let floors: Vec<(u32, Vec<Entity>)> = q
                .iter(app.world())
                .map(|(f, c)| (f.seat, c.map(|c| c.to_vec()).unwrap_or_default()))
                .collect();
            let mut out = BTreeMap::new();
            for (seat, children) in floors {
                let stood = children
                    .into_iter()
                    .filter_map(|e| {
                        let entity = app.world().entity(e);
                        Some((
                            entity.get::<OfKind>()?.0.clone(),
                            entity.get::<MeshMaterial3d<StandardMaterial>>()?.0.id(),
                            *entity.get::<Transform>()?,
                        ))
                    })
                    .collect();
                out.insert(seat, stood);
            }
            out
        }

        #[test]
        fn each_seats_pen_lies_beside_its_emblem_what_it_holds_standing_in_it() {
            use crate::captives::{Floor, Pen};
            use crate::emblems::Emblem;
            let look = Appearance::parse(PENS).unwrap();
            assert!(look.problems().is_empty(), "{:?}", look.problems());
            let mut app = app();
            app.insert_resource(Appearances(vec![look]));
            app.world_mut().resource_mut::<WatchStatus>().table = Some(penned(2));
            app.update();
            app.update();
            // A pen under each seat's emblem, to its left and away from the seat, which a click
            // looks at.
            let mut q = app
                .world_mut()
                .query::<(&Pen, &ChildOf, &Transform, Has<Pickable>)>();
            let mut pens: Vec<(Pen, Entity, Transform, bool)> = q
                .iter(app.world())
                .map(|(p, of, at, picks)| (*p, of.parent(), *at, picks))
                .collect();
            pens.sort_by_key(|p| p.0.seat);
            assert_eq!(pens.len(), 2);
            for (pen, emblem, at, picks) in &pens {
                assert_eq!(app.world().get::<Emblem>(*emblem).unwrap().seat, pen.seat);
                assert!(at.translation.x < 0.0 && at.translation.z < 0.0, "{at:?}");
                assert!(picks);
            }
            let laid = in_pens(&mut app);
            assert!(laid[&2].is_empty());
            let first = &laid[&1];
            let kinds: Vec<&str> = first.iter().map(|(k, ..)| k.as_str()).collect();
            assert_eq!(kinds, ["pawn", "pawn", "king"]);
            // Each in its own color, facing the seat, within the room, and as large against the
            // pen as on the board: they fit.
            let materials = {
                let mut q = app.world_mut().query::<&Kit>();
                let kit = q.single(app.world()).unwrap();
                (kit.materials["blue"].id(), kit.materials["green"].id())
            };
            assert_eq!(first[0].1, materials.0);
            assert_eq!(first[2].1, materials.1);
            for (kind, _, at) in first {
                let facing = at.rotation * Vec3::NEG_Z;
                assert!(facing.z > 0.99, "{kind} faces the seat: {facing:?}");
                assert!(at.translation.x.abs() <= 0.1 && at.translation.z.abs() <= 0.03);
            }
            // The emblems and the pen at their models' size: the look says no other.
            let unit = 1.0;
            let pawn = |app: &mut App| {
                let mut q = app.world_mut().query::<&Kit>();
                q.single(app.world()).unwrap().pieces["pawn"].size
            };
            let full = pawn(&mut app) / unit;
            assert!(
                (first[0].2.scale.x - full).abs() < 1e-6,
                "{:?}",
                first[0].2.scale
            );
            // Many more taken since: all smaller together, still within the room and apart.
            app.world_mut().resource_mut::<WatchStatus>().table = Some(penned(30));
            app.update();
            app.update();
            let laid = in_pens(&mut app);
            let first = &laid[&1];
            assert_eq!(first.len(), 31);
            assert!(first.iter().all(|(_, _, at)| at.scale.x < full - 1e-6));
            let (_, floor) = {
                let mut q = app.world_mut().query::<(&Floor, Entity)>();
                q.iter(app.world())
                    .find(|(f, _)| f.seat == 1)
                    .map(|(f, e)| (f.clone(), e))
                    .unwrap()
            };
            assert!(app.world().get::<Children>(floor).is_some());
            for (i, (_, _, a)) in first.iter().enumerate() {
                assert!(a.translation.x.abs() <= 0.1 && a.translation.z.abs() <= 0.03);
                for (_, _, b) in &first[..i] {
                    assert!(a.translation.xz().distance(b.translation.xz()) > 1e-4);
                }
            }
        }

        #[test]
        fn a_pool_is_laid_for_the_seat_the_look_names_and_holds_what_its_detail_says() {
            use crate::pools::{Bed, Pool, Standing};
            let look = PENS.replace("[captives]", "[pool]").replace(
                r#"pen = "pen""#,
                r#"rim = "pen"
                seats = ["green"]
                level = 0.003
                deep = 0.001
                water = [0.22, 0.08]
                color = [0.0, 0.2, 0.2]
                light = [0.5, 1.0, 0.9]"#,
            );
            let look = look.replace("floor = 0.002", "").replace("-0.04", "0.09");
            let look = Appearance::parse(&look).unwrap();
            assert!(look.problems().is_empty(), "{:?}", look.problems());
            let mut app = app();
            app.insert_resource(Appearances(vec![look]));
            let empty = {
                let mut t = penned(0);
                t.state.state.ext = serde_json::json!({});
                t
            };
            app.world_mut().resource_mut::<WatchStatus>().table = Some(empty);
            app.update();
            app.update();
            let pool = |app: &mut App| {
                let mut q = app.world_mut().query::<(&Pool, &Transform)>();
                let (pool, at) = q.single(app.world()).expect("the one seat's");
                (pool.clone(), *at)
            };
            let (laid, at) = pool(&mut app);
            assert_eq!((laid.seat, laid.holds.len()), (1, 0));
            assert!(
                at.translation.y < BOARD_HEIGHT && at.scale.x < 1e-3,
                "{at:?}"
            );
            // What the detail holds stands in it, each in its own color, coming up.
            let standing = |app: &mut App| {
                let mut q = app.world_mut().query::<(Entity, &Standing, &ChildOf)>();
                let mut all: Vec<_> = q
                    .iter(app.world())
                    .map(|(e, s, of)| {
                        assert!(app.world().get::<Bed>(of.parent()).is_some());
                        (
                            e,
                            s.held.piece.clone(),
                            s.held.color.clone(),
                            s.from.scale.x < s.to.scale.x,
                        )
                    })
                    .collect();
                all.sort_by(|a, b| (&a.1, a.0).cmp(&(&b.1, b.0)));
                all
            };
            app.world_mut().resource_mut::<WatchStatus>().table = Some(penned(1));
            app.update();
            app.update();
            let first = standing(&mut app);
            let kinds: Vec<_> = first
                .iter()
                .map(|(_, k, c, up)| (&**k, &**c, *up))
                .collect();
            assert_eq!(kinds, [("king", "green", true), ("pawn", "blue", true)]);
            assert_eq!(pool(&mut app).0.feet.len(), 2);
            // Another comes: those there already are the same ones.
            app.world_mut().resource_mut::<WatchStatus>().table = Some(penned(2));
            app.update();
            app.update();
            let more = standing(&mut app);
            assert_eq!(more.len(), 3);
            assert!(
                first
                    .iter()
                    .all(|(e, ..)| more.iter().any(|(m, ..)| m == e))
            );
            // And all go.
            let mut gone = penned(0);
            gone.state.state.ext = serde_json::json!({});
            app.world_mut().resource_mut::<WatchStatus>().table = Some(gone);
            app.update();
            app.update();
            assert!(standing(&mut app).is_empty() && pool(&mut app).0.holds.is_empty());
        }

        #[test]
        fn a_pen_looked_at_is_laid_with_what_it_holds_facing_the_player() {
            use crate::spread::{self, Model, Stage};
            let mut app = app();
            app.insert_resource(Appearances(vec![Appearance::parse(PENS).unwrap()]));
            app.world_mut().resource_mut::<WatchStatus>().table = Some(penned(2));
            app.update();
            app.world_mut()
                .insert_resource(crate::captives::Shown(Some(1)));
            app.update();
            let mut q = app.world_mut().query::<&Stage>();
            let stages: Vec<Stage> = q.iter(app.world()).copied().collect();
            assert_eq!(stages.len(), 1);
            assert_eq!(stages[0].count, 1);
            let mut q = app.world_mut().query_filtered::<Entity, With<Model>>();
            let model = q.single(app.world()).unwrap();
            let (mut kinds, mut all) = (Vec::new(), vec![model]);
            while let Some(e) = all.pop() {
                let entity = app.world().entity(e);
                if let Some(kind) = entity.get::<OfKind>() {
                    kinds.push(kind.0.clone());
                    assert_eq!(
                        entity.get::<RenderLayers>(),
                        Some(&RenderLayers::layer(spread::LAYER))
                    );
                    assert!(entity.get::<Pickable>().is_none(), "only shown");
                }
                if let Some(more) = entity.get::<Children>() {
                    all.extend(more.iter());
                }
            }
            kinds.sort();
            assert_eq!(kinds, ["king", "pawn", "pawn", "pen"]);
            // Put back: nothing spread.
            app.world_mut()
                .insert_resource(crate::captives::Shown(None));
            app.update();
            let mut q = app.world_mut().query::<&Stage>();
            assert_eq!(q.iter(app.world()).count(), 0);
        }

        #[test]
        fn a_slab_looked_at_and_the_tablets_offered_are_laid_facing_the_player() {
            use crate::slates::{Offer, Shown};
            use crate::spread::{self, Model, Stage};
            let mut app = app();
            app.insert_resource(Appearances(vec![Appearance::parse(SLATES).unwrap()]));
            app.world_mut().resource_mut::<WatchStatus>().table =
                Some(slated(serde_json::json!({"words": "Pay 4."})));
            app.update();
            let stages = |app: &mut App| {
                let mut q = app.world_mut().query::<&Stage>();
                q.iter(app.world()).copied().collect::<Vec<_>>()
            };
            // Kinds and words under each thing spread, by its place.
            let spread = |app: &mut App| {
                let mut q = app.world_mut().query::<(Entity, &Model)>();
                let mut models: Vec<(usize, Entity)> =
                    q.iter(app.world()).map(|(e, m)| (m.0, e)).collect();
                models.sort();
                models
                    .into_iter()
                    .map(|(_, e)| {
                        let (mut kinds, mut words, mut layered) = (Vec::new(), 0, true);
                        let mut all = vec![e];
                        while let Some(e) = all.pop() {
                            let entity = app.world().entity(e);
                            if let Some(kind) = entity.get::<OfKind>() {
                                kinds.push(kind.0.clone());
                                layered &= entity.get::<RenderLayers>()
                                    == Some(&RenderLayers::layer(spread::LAYER));
                            }
                            if entity.get::<Name>().is_some_and(|n| n.as_str() == "Words") {
                                words += 1;
                            }
                            if let Some(more) = entity.get::<Children>() {
                                all.extend(more.iter());
                            }
                        }
                        kinds.sort();
                        (kinds, words, layered)
                    })
                    .collect::<Vec<_>>()
            };
            app.world_mut().insert_resource(Shown::Slate(1));
            app.update();
            assert_eq!(stages(&mut app).len(), 1);
            assert_eq!(stages(&mut app)[0].count, 1);
            // The slab, a tablet in its second place, and words in all three.
            assert_eq!(
                spread(&mut app),
                [(vec!["slab".into(), "tile".into()], 3, true)]
            );
            let tablet = |title: &str, color: &str| crate::net::api::Tablet {
                title: title.into(),
                words: "Does it.".into(),
                color: color.into(),
            };
            let offer = |value: &str, tablet| Offer {
                choice: Gesture {
                    kind: "action".into(),
                    value: value.into(),
                },
                tablet,
            };
            app.world_mut().insert_resource(Shown::Offered(vec![
                offer("pick-a", tablet("A", "blue")),
                offer("pick-b", tablet("B", "")),
            ]));
            app.update();
            let [stage] = stages(&mut app)[..] else {
                panic!("one stage");
            };
            assert_eq!(stage.count, 2);
            let tile = (vec!["tile".to_string()], 1, true);
            assert_eq!(spread(&mut app), [tile.clone(), tile]);
            // Each stands turned to face the camera that draws them.
            let mut q = app.world_mut().query::<(&ChildOf, &Transform)>();
            let models: Vec<Entity> = app
                .world_mut()
                .query_filtered::<Entity, With<Model>>()
                .iter(app.world())
                .collect();
            let turned = q
                .iter(app.world())
                .filter(|(of, _)| models.contains(&of.parent()))
                .map(|(_, at)| at.rotation)
                .collect::<Vec<_>>();
            assert_eq!(turned.len(), 2);
            for rotation in turned {
                let up = rotation * Vec3::Y;
                let towards = Vec3::new(0.0, spread::TILT.cos(), spread::TILT.sin());
                assert!(up.dot(towards) > 0.9999, "{up}");
            }
            app.world_mut().insert_resource(Shown::Nothing);
            app.update();
            assert!(stages(&mut app).is_empty());
        }

        /// A look whose game's two orders are shown as wheels: a dial for each, what lies on
        /// it resting 2 mm up, and a piece for two of its colors, four tenths as large as on
        /// the board.
        const WHEELS: &str = r#"
            games = ["t-wheels"]
            [pieces.dial]
            model = "models/ring.glb"
            rests_at = 0.002
            [pieces.back]
            model = "models/ring.glb"
            rests_at = 0.002
            size = 1.5
            [pieces.sign]
            model = "models/stone.glb"
            size = 0.5
            [pieces.mark]
            model = "models/stone.glb"
            size = 0.5
            [wheels]
            order = "ways"
            radius = 0.008
            size = 0.4
            [wheels.seats]
            green = "sign"
            red = "mark"
            [wheels.choices.left]
            base = "dial"
            [wheels.choices.right]
            base = "back"
            way = "counter-clockwise"
        "#;

        /// The wheels of `WHEELS` as `wheels::read` would show them for three seats in the
        /// order 2, 3, 1 and back.
        fn two_wheels() -> Vec<crate::wheels::Wheel> {
            use crate::appearance::Way;
            use crate::wheels::{Seated, Wheel};
            let seated = |order: [u32; 3]| {
                order
                    .iter()
                    .map(|&seat| {
                        let color = ["green", "blue", "red"][seat as usize - 1];
                        Seated {
                            seat,
                            color: color.into(),
                            piece: match color {
                                "green" => Some("sign".to_string()),
                                "red" => Some("mark".to_string()),
                                _ => None,
                            },
                        }
                    })
                    .collect()
            };
            let wheel = |value: &str, base: &str, way, order| Wheel {
                choice: Gesture {
                    kind: "action".into(),
                    value: value.into(),
                },
                label: value.into(),
                hint: String::new(),
                base: base.into(),
                way,
                seats: seated(order),
                emblem: false,
            };
            vec![
                wheel("left", "dial", Way::Clockwise, [2, 3, 1]),
                wheel("right", "back", Way::CounterClockwise, [2, 1, 3]),
            ]
        }

        /// Each wheel laid, in order: where its node is, and its pieces by kind with where
        /// each lies and its layers.
        type LaidWheel = (Transform, Vec<(String, Transform, RenderLayers)>);

        fn wheels_laid(app: &mut App) -> Vec<LaidWheel> {
            use crate::spread::Model;
            let mut q = app.world_mut().query::<(Entity, &Model, &Transform)>();
            let mut found: Vec<(Entity, usize, Transform)> = q
                .iter(app.world())
                .map(|(e, model, at)| (e, model.0, *at))
                .collect();
            found.sort_by_key(|(_, i, _)| *i);
            let mut parts = app
                .world_mut()
                .query::<(&ChildOf, &OfKind, &Transform, &RenderLayers)>();
            found
                .into_iter()
                .map(|(entity, _, at)| {
                    let mut of: Vec<_> = parts
                        .iter(app.world())
                        .filter(|(parent, ..)| parent.parent() == entity)
                        .map(|(_, kind, t, layers)| (kind.0.clone(), *t, layers.clone()))
                        .collect();
                    // The wheel first, whatever order the query finds them in (a piece
                    // dressed with parts moves to another archetype).
                    of.sort_by_key(|(kind, ..)| kind != "dial" && kind != "back");
                    (at, of)
                })
                .collect()
        }

        #[test]
        fn the_wheels_shown_are_laid_under_the_board_with_each_seats_piece_in_order() {
            use crate::spread::{self, Stage};
            use crate::wheels::Shown;
            let look = Appearance::parse(WHEELS).unwrap();
            assert!(look.problems().is_empty(), "{:?}", look.problems());
            let mut app = app();
            app.insert_resource(Appearances(vec![look]));
            app.world_mut().resource_mut::<WatchStatus>().table = Some(seated("t-wheels", 3));
            app.update();
            assert!(
                wheels_laid(&mut app).is_empty(),
                "nothing shown, nothing laid"
            );
            app.world_mut().resource_mut::<Shown>().0 = two_wheels();
            app.update();
            let (root, scale) = {
                let mut kits = app
                    .world_mut()
                    .query_filtered::<(Entity, &Kit), With<BoardRoot>>();
                let (root, kit) = kits.single(app.world()).unwrap();
                (root, kit.scale)
            };
            // A stage under the board, far under the table, on the wheels' own layer; as
            // wide as the larger of the two.
            let (stage, at, of, handed) = {
                let mut q = app
                    .world_mut()
                    .query::<(&Stage, &Transform, &ChildOf, &Propagate<RenderLayers>)>();
                let (stage, at, of, handed) = q.single(app.world()).unwrap();
                (*stage, *at, of.parent(), handed.0.clone())
            };
            let layer = RenderLayers::layer(spread::LAYER);
            assert_eq!((of, handed), (root, layer.clone()));
            assert!(at.translation.y < -1.0);
            let (ring_low, _) = assets::model_span("models/ring.glb").unwrap();
            let (stone_low, _) = assets::model_span("models/stone.glb").unwrap();
            let ring = {
                let (low, high) = assets::model_bounds("models/ring.glb").unwrap();
                (high.x - low.x).max(high.z - low.z)
            };
            assert_eq!(stage.count, 2);
            assert!((stage.radius - ring * 1.5 / 2.0 * scale).abs() < 1e-6);
            let laid = wheels_laid(&mut app);
            assert_eq!(laid.len(), 2);
            // Side by side about the stage's middle.
            assert!(laid[0].0.translation.x < 0.0);
            assert!((laid[0].0.translation.x + laid[1].0.translation.x).abs() < 1e-6);
            for ((node, parts), (size, clockwise)) in laid.iter().zip([(1.0, true), (1.5, false)]) {
                assert_eq!(node.translation, stage.at(!clockwise as usize));
                assert!(parts.iter().all(|(_, _, layers)| *layers == layer));
                // Its base, as large as on the board, its foot on the stage.
                let (kind, base, _) = &parts[0];
                assert_eq!(kind, if clockwise { "dial" } else { "back" });
                assert_eq!(base.scale, Vec3::splat(scale * size));
                assert!((base.translation.y + ring_low * size * scale).abs() < 1e-6);
                // The pieces of the two seats whose color the look names; the first seat's
                // place, at the top, is left empty. The orders are each other's reverse from
                // that seat, so on both wheels each seat lies where it sits: the one a third
                // of the way round clockwise at the lower right.
                let out = 0.008 * size * scale;
                let third = std::f32::consts::TAU / 3.0;
                let lower = |side: f32| Vec2::new(side * third.sin(), -third.cos()) * out;
                let at = |wanted: &str| {
                    let mut of = parts[1..].iter().filter(|(kind, ..)| kind == wanted);
                    let (Some((_, at, _)), None) = (of.next(), of.next()) else {
                        panic!("one {wanted}: {parts:?}");
                    };
                    *at
                };
                assert_eq!(parts.len(), 3);
                let (sign, mark) = (at("sign"), at("mark"));
                assert!(
                    mark.translation.xz().distance(lower(1.0)) < 1e-6,
                    "{mark:?}"
                );
                assert!(
                    sign.translation.xz().distance(lower(-1.0)) < 1e-6,
                    "{sign:?}"
                );
                // Each four tenths of what it is on the board (half its model), lying where
                // the base says what is on it rests.
                for piece in [sign, mark] {
                    assert!((piece.scale.x - scale * 0.5 * 0.4).abs() < 1e-7);
                    let foot = piece.translation.y + stone_low * 0.5 * 0.4 * scale;
                    assert!((foot - 0.002 * size * scale).abs() < 1e-6, "{foot}");
                }
            }
            // Nothing shown any more: the stage and all on it are gone.
            app.world_mut().resource_mut::<Shown>().0.clear();
            app.update();
            assert!(wheels_laid(&mut app).is_empty());
            let mut stages = app.world_mut().query::<&Stage>();
            assert_eq!(stages.iter(app.world()).count(), 0);
        }

        #[test]
        fn a_seats_board_lies_beyond_its_seats_tray() {
            // A game that counts what each seat captures has a tray before each seat: the
            // board of words lies beyond it, and neither on the other.
            let look = Appearance::parse("games = [\"t-seats\"]\n[seat_boards]").unwrap();
            let mut table = seated("t-seats", 2);
            table.info.counters = vec![crate::net::api::Counter {
                id: "captured".into(),
                label: "Captured".into(),
                max: 5,
            }];
            let plain = {
                let mut app = app();
                app.insert_resource(Appearances(vec![look.clone()]));
                app.world_mut().resource_mut::<WatchStatus>().table = Some(seated("t-seats", 2));
                app.update();
                seat_boards(&mut app)[0].1.translation.z
            };
            let mut app = app();
            app.insert_resource(Appearances(vec![look]));
            app.world_mut().resource_mut::<WatchStatus>().table = Some(table);
            app.update();
            let boards = seat_boards(&mut app);
            let beside = app.world().resource::<BesideBoard>().0.clone();
            assert_eq!(beside.len(), 4, "two trays and two boards");
            let tray = beside[0];
            assert!(tray.min.y > 0.0, "the first seat's tray, before it");
            let near = boards[0].1.translation.z - crate::seat_boards::SIZE.y / 2.0;
            assert!((near - tray.max.y - crate::seat_boards::GAP).abs() < 1e-5);
            assert!(
                boards[0].1.translation.z > plain + 0.01,
                "farther out than without"
            );
        }

        #[test]
        fn at_more_than_two_seats_each_supply_lies_on_its_own_seats_side() {
            // A made-up game of 3, 4 and 5 seats, each keeping stones and capstones to place,
            // with a board of words before each seat.
            use crate::net::api::PieceDef;
            let look = Appearance::parse("games = [\"t-seats\"]\n[seat_boards]").unwrap();
            for n in 3..=5 {
                let mut table = seated("t-seats", n);
                table
                    .info
                    .pieces
                    .extend(
                        [("cap", "cap"), ("flat", "stone")].map(|(id, pool)| PieceDef {
                            id: id.into(),
                            pool: pool.into(),
                            coverable: id == "flat",
                            ..Default::default()
                        }),
                    );
                table.info.reserves = [("stone", 9), ("cap", 1)]
                    .map(|(k, v)| (k.to_string(), v))
                    .into();
                table.state.state.reserves = table
                    .info
                    .seats
                    .iter()
                    .map(|s| (s.color.clone(), serde_json::json!({"stone": 9, "cap": 1})))
                    .collect::<serde_json::Map<_, _>>()
                    .into();
                let mut app = app();
                app.insert_resource(Appearances(vec![look.clone()]));
                app.world_mut().resource_mut::<WatchStatus>().table = Some(table.clone());
                app.update();
                let outline = app.world().resource::<BoardOutline>().0.clone();
                let boards = seat_boards(&mut app);
                assert_eq!(boards.len(), n);
                let mut q = app.world_mut().query::<(&InSupply, &Transform)>();
                let pieces: Vec<(InSupply, Vec2)> = q
                    .iter(app.world())
                    .map(|(s, t)| (s.clone(), t.translation.xz()))
                    .collect();
                assert_eq!(pieces.len(), n * 10, "{n} seats");
                let share = std::f32::consts::PI / n as f32;
                for (piece, at) in &pieces {
                    let i = table
                        .info
                        .seats
                        .iter()
                        .position(|s| s.color == piece.color)
                        .unwrap();
                    let turn = std::f32::consts::TAU * i as f32 / n as f32;
                    let back = Vec2::new(turn.sin(), turn.cos());
                    let right = Vec2::new(turn.cos(), -turn.sin());
                    // Within its own seat's share of the table round the middle: nearer its
                    // seat's line than the lines half way to its neighbours.
                    let (out, across) = (at.dot(back), at.dot(right));
                    assert!(
                        out > 0.0 && across.abs() < out * share.tan(),
                        "{n} seats: {piece:?} at {at} is not on its own seat's side"
                    );
                    // Off the game's board, before it, and nearer it than its own seat's board.
                    let near = outline.iter().fold(0.0f32, |z, p| z.max(p.dot(back)));
                    assert!(out > near, "{n} seats: {piece:?} at {at} on the board");
                    let board = boards[i].1.translation.xz();
                    let board_near = board.dot(back) - crate::seat_boards::SIZE.y / 2.0;
                    assert!(
                        out < board_near,
                        "{n} seats: {piece:?} beyond its seat's board"
                    );
                    // Beside its own seat's board, not another's: nearer its own than any.
                    let mine = at.distance(board);
                    for (j, (_, other, _)) in boards.iter().enumerate().filter(|(j, _)| *j != i) {
                        assert!(
                            at.distance(other.translation.xz()) > mine,
                            "{n} seats: {piece:?} at {at} nearer seat {j}'s board than its own"
                        );
                    }
                }
            }
        }

        #[test]
        fn a_picture_board_is_a_picture_on_a_slab_with_each_positions_pieces_where_its_area_says() {
            use bevy::mesh::VertexAttributeValues;
            let mut app = with_map_look();
            let cells: &[(&str, &[(&str, &str)])] = &[
                ("hook", &[("stone", "white")]),
                ("isles", &[("stone", "black")]),
                ("shoal", &[("stone", "white")]),
            ];
            app.world_mut().resource_mut::<WatchStatus>().table =
                Some(map_table(&["hook", "isles", "shoal"], cells));
            app.update();
            // A slab of the board's wood, and on it the picture: no lines, no cells cut.
            assert!(named(&mut app, "Lines").is_empty());
            let [(slab, wood)] = &named(&mut app, "Board")[..] else {
                panic!("one slab");
            };
            let [(picture, shows)] = &named(&mut app, "Picture")[..] else {
                panic!("one picture");
            };
            let materials = app.world().resource::<Assets<StandardMaterial>>();
            assert!(
                materials.get(shows).unwrap().base_color_texture.is_some(),
                "the look's picture"
            );
            assert_ne!(shows, wood, "on the board's wood, not in place of it");
            let meshes = app.world().resource::<Assets<Mesh>>();
            let span = |mesh: &Handle<Mesh>| {
                let Some(VertexAttributeValues::Float32x3(positions)) = meshes
                    .get(mesh)
                    .unwrap()
                    .attribute(Mesh::ATTRIBUTE_POSITION)
                else {
                    panic!("positions");
                };
                positions.iter().fold(
                    (Vec3::splat(f32::INFINITY), Vec3::splat(f32::NEG_INFINITY)),
                    |(lo, hi), p| (lo.min(Vec3::from_array(*p)), hi.max(Vec3::from_array(*p))),
                )
            };
            // The picture as large as the look lays it, wider than a board of cells is ever
            // made, lying just on the slab's top, under where the pieces stand.
            let (lo, hi) = span(picture);
            assert!(lo.distance(Vec3::new(-0.4, BOARD_HEIGHT + PICTURE_LIFT, -0.4)) < 1e-6);
            assert!(hi.distance(Vec3::new(0.4, BOARD_HEIGHT + PICTURE_LIFT, 0.4)) < 1e-6);
            assert!(hi.x - lo.x > MAX_SIZE && hi.y < SURFACE);
            // The wood reaches round it, on every side.
            let (wood_lo, wood_hi) = span(slab);
            assert!(wood_lo.x < lo.x - 0.005 && wood_hi.x > hi.x + 0.005);
            assert!(wood_lo.z < lo.z - 0.005 && wood_hi.z > hi.z + 0.005);
            assert_eq!(wood_hi.y, BOARD_HEIGHT);

            // Each position's pieces stand where its area says, at their models' own size.
            let shown = drawn(&mut app);
            let stands = |cell: &str| shown[&(cell.to_string(), 0)].1;
            let on = |cell: &str| stands(cell).translation.xz();
            assert!(
                on("hook").distance(on_map(1.0, 1.0)) < 1e-6,
                "{}",
                on("hook")
            );
            assert!(
                on("isles").distance(on_map(6.5, 1.0)) < 1e-6,
                "{}",
                on("isles")
            );
            let stone = assets::model_span(look::PIECE_MODEL).unwrap();
            for cell in ["hook", "isles", "shoal"] {
                let at = stands(cell);
                // A stone lies loose, a few parts in a hundred larger or smaller than its
                // model: its foot is on the picture.
                assert!((at.scale.x - 1.0).abs() < 0.05, "{cell}: {}", at.scale);
                assert!((at.translation.y + stone.0 * at.scale.y - SURFACE).abs() < 1e-6);
            }
            let mut footing = app.world_mut().query::<&Footing>();
            assert_eq!(footing.single(app.world()).unwrap().pitch, PITCH);
            // The position the look gives no area: beyond the picture's far side, in the
            // middle, on the slab, which reaches round it too.
            let spare = on("shoal");
            assert!(
                spare.x.abs() < 1e-6 && spare.y < -0.4 - 0.3 * PITCH,
                "{spare}"
            );
            assert!(wood_lo.z < spare.y - 0.3 * PITCH);
            let outline = &app.world().resource::<BoardOutline>().0;
            assert!(outline.iter().any(|p| p.y < spare.y - 0.3 * PITCH));
            assert!(outline.iter().any(|p| p.x > 0.4) && outline.iter().any(|p| p.x < -0.4));

            // The camera is told of the whole of it.
            let built: Vec<BoardBuilt> = app
                .world_mut()
                .resource_mut::<Messages<BoardBuilt>>()
                .drain()
                .collect();
            assert_eq!(built.len(), 1);
            assert!(
                built[0].size.x >= 0.8 && built[0].size.y >= 0.8,
                "{:?}",
                built[0]
            );
            assert!(
                crate::camera::OrbitCamera::radius_to_frame(built[0].size)
                    > crate::camera::OrbitCamera::radius_to_frame(Vec2::splat(MAX_SIZE)),
                "framed from farther back than any board of cells"
            );
        }

        #[test]
        fn a_pictures_areas_have_no_ring_for_the_last_move_and_a_board_of_points_has() {
            let cells: &[(&str, &[(&str, &str)])] = &[("hook", &[("stone", "white")])];
            let mut table = map_table(&["hook", "isles"], cells);
            table.last_move = Some("hook".into());
            let mut pictured = with_map_look();
            pictured.world_mut().resource_mut::<WatchStatus>().table = Some(table.clone());
            pictured.update();
            assert!(named(&mut pictured, "Last move").is_empty());
            // The same board without the look's picture: its points, the last one ringed.
            let mut plain = app();
            plain.world_mut().resource_mut::<WatchStatus>().table = Some(table);
            plain.update();
            // Built, then shown.
            plain
                .world_mut()
                .resource_mut::<WatchStatus>()
                .set_changed();
            plain.update();
            let mut rings = plain
                .world_mut()
                .query_filtered::<&Visibility, With<LastMoveMark>>();
            let shown: Vec<&Visibility> = rings.iter(plain.world()).collect();
            assert_eq!(shown, [&Visibility::Inherited]);
        }

        #[test]
        fn a_track_is_cut_into_the_margin_a_number_in_each_space_and_its_end_piece_past_them() {
            use bevy::mesh::VertexAttributeValues;
            let mut app = app();
            let look = Appearance::parse(&format!(
                "{}\n[pieces.mark]\nmodel = \"{}\"\n\n[track]\nview = \"steps\"\n\
                 spaces = \"costs\"\nat = \"marker\"\nend = \"mark\"\nsize = 0.03\n\
                 gap = 0.005\nsunk = 0.004\nrim = [0.8, 0.8, 0.7]\nmarker = [0.0, 0.0, 0.0]\n\
                 lit = [1.0, 0.7, 0.2]\n",
                areas::MADE_UP.replace("on = \"areas\"", "on = \"areas\"\nmargin = 3"),
                look::PIECE_MODEL
            ))
            .unwrap();
            assert!(look.problems().is_empty(), "{:?}", look.problems());
            app.insert_resource(Appearances(vec![look]));
            let cells: &[(&str, &[(&str, &str)])] = &[("hook", &[("stone", "white")])];
            let mut table = map_table(&["hook", "isles"], cells);
            table.state.state.ext = serde_json::json!({
                "view": {"steps": {"costs": [5, 6, 7], "marker": 1}}
            });
            app.world_mut().resource_mut::<WatchStatus>().table = Some(table);
            app.update();
            // In a margin wide enough for them: four spaces, the last for the end piece, each
            // with its walls and floor.
            for k in 0..4 {
                assert_eq!(named(&mut app, &format!("Track's space {k}")).len(), 1);
            }
            assert!(named(&mut app, "Track's space 4").is_empty());
            for n in [5, 6, 7] {
                assert_eq!(named(&mut app, &format!("Track's number {n}")).len(), 1);
            }
            assert_eq!(named(&mut app, "Track's mark").len(), 1);
            let mut rims = app
                .world_mut()
                .query_filtered::<(), (With<crate::tallies::Rim>, Without<crate::track::Lit>)>();
            assert_eq!(rims.iter(app.world()).count(), 3);
            // Each number the track's, by its space, with its own line and its lit one (in the
            // look's paint, brighter, hidden until the marker stands there: `track::mark`).
            let mut numbers = app
                .world_mut()
                .query::<(&crate::track::Number, &ChildOf, &Children)>();
            let mut spaces: Vec<usize> = Vec::new();
            for (number, parent, children) in numbers.iter(app.world()) {
                assert!(app.world().get::<crate::track::Track>(parent.0).is_some());
                let lines: Vec<(crate::tallies::Rim, bool)> = children
                    .iter()
                    .filter_map(|c| {
                        let rim = app.world().get::<crate::tallies::Rim>(c)?;
                        Some((*rim, app.world().get::<crate::track::Lit>(c).is_some()))
                    })
                    .collect();
                let rim = |r: f32, g: f32, b: f32, bright: f32| crate::tallies::Rim {
                    paint: Color::srgb(r, g, b),
                    bright,
                };
                assert_eq!(
                    lines,
                    [
                        (rim(0.8, 0.8, 0.7, 1.0), false),
                        (rim(1.0, 0.7, 0.2, crate::track::LIT), true)
                    ]
                );
                spaces.push(number.0);
            }
            spaces.sort();
            assert_eq!(spaces, [0, 1, 2]);
            // The marker's place in each, and the track that knows where the view says it is.
            let mut places = app
                .world_mut()
                .query::<(&crate::track::Space, &Transform)>();
            let mut at: Vec<(usize, Vec3)> = places
                .iter(app.world())
                .map(|(s, t)| (s.0, t.translation))
                .collect();
            at.sort_by_key(|(k, _)| *k);
            assert_eq!(at.len(), 4);
            // Along the far side's margin, left to right, 35 mm apart.
            for pair in at.windows(2) {
                assert!((pair[1].1.x - pair[0].1.x - 0.035).abs() < 1e-5, "{at:?}");
                assert!((pair[1].1.z - pair[0].1.z).abs() < 1e-6);
            }
            assert!(at[0].1.z < -0.4);
            // The slab's top has none of its surface over a space.
            let [(top, _)] = &named(&mut app, "Board")[..] else {
                panic!("one top");
            };
            let meshes = app.world().resource::<Assets<Mesh>>();
            let mesh = meshes.get(top).unwrap();
            let Some(VertexAttributeValues::Float32x3(p)) =
                mesh.attribute(Mesh::ATTRIBUTE_POSITION)
            else {
                panic!("positions");
            };
            let Some(bevy::mesh::Indices::U32(indices)) = mesh.indices() else {
                panic!("indices");
            };
            for t in indices.chunks(3) {
                let middle = t
                    .iter()
                    .map(|&i| Vec2::new(p[i as usize][0], p[i as usize][2]))
                    .sum::<Vec2>()
                    / 3.0;
                for (_, c) in &at {
                    assert!(
                        middle.distance(c.xz()) > 0.015 * 0.9,
                        "{middle} over a space"
                    );
                }
            }
        }

        #[test]
        fn a_sunk_picture_lies_in_a_hollow_with_its_pieces_and_the_rest_stay_on_the_top() {
            use bevy::mesh::VertexAttributeValues;
            const SUNK: f32 = 0.025;
            let mut app = app();
            let look = Appearance::parse(&areas::MADE_UP.replace(
                "canvas = [8, 8]",
                &format!("canvas = [8, 8]\nsunk = {SUNK}"),
            ))
            .unwrap();
            app.insert_resource(Appearances(vec![look]));
            let cells: &[(&str, &[(&str, &str)])] = &[
                ("hook", &[("stone", "white")]),
                ("isles", &[("stone", "black")]),
                ("shoal", &[("stone", "white")]),
            ];
            app.world_mut().resource_mut::<WatchStatus>().table =
                Some(map_table(&["hook", "isles", "shoal"], cells));
            app.update();
            let floor = BOARD_HEIGHT - SUNK;
            let [(picture, _)] = &named(&mut app, "Picture")[..] else {
                panic!("one picture");
            };
            // The top round it, the hollow's walls up to it and its floor under the picture,
            // all of the board's material.
            let [(top, wood)] = &named(&mut app, "Board")[..] else {
                panic!("one slab");
            };
            let [(hollow, walls)] = &named(&mut app, "Board's hollow")[..] else {
                panic!("one hollow");
            };
            let meshes = app.world().resource::<Assets<Mesh>>();
            let span = |mesh: &Handle<Mesh>| {
                let Some(VertexAttributeValues::Float32x3(positions)) = meshes
                    .get(mesh)
                    .unwrap()
                    .attribute(Mesh::ATTRIBUTE_POSITION)
                else {
                    panic!("positions");
                };
                positions.iter().fold(
                    (Vec3::splat(f32::INFINITY), Vec3::splat(f32::NEG_INFINITY)),
                    |(lo, hi), p| (lo.min(Vec3::from_array(*p)), hi.max(Vec3::from_array(*p))),
                )
            };
            // The picture as large as before, on the hollow's floor.
            let (lo, hi) = span(picture);
            assert!(lo.distance(Vec3::new(-0.4, floor + PICTURE_LIFT, -0.4)) < 1e-6);
            assert!(hi.distance(Vec3::new(0.4, floor + PICTURE_LIFT, 0.4)) < 1e-6);
            assert_eq!(walls, wood);
            let (top_lo, top_hi) = span(top);
            assert_eq!((top_lo.y, top_hi.y), (BOARD_HEIGHT, BOARD_HEIGHT));
            let (hollow_lo, hollow_hi) = span(hollow);
            // Its walls round the picture, and its lip rounded over as the slab's edge is, out
            // to where the top is cut round it.
            let lip = RIM_RADIUS;
            assert!(hollow_lo.distance(Vec3::new(-0.4 - lip, floor, -0.4 - lip)) < 1e-6);
            assert!(hollow_hi.distance(Vec3::new(0.4 + lip, BOARD_HEIGHT, 0.4 + lip)) < 1e-6);
            // An area's pieces stand in the hollow, as much lower; the position beside the
            // picture keeps the top.
            let stone = assets::model_span(look::PIECE_MODEL).unwrap();
            let shown = drawn(&mut app);
            let foot = |cell: &str| {
                let at = shown[&(cell.to_string(), 0)].1;
                at.translation.y + stone.0 * at.scale.y
            };
            for cell in ["hook", "isles"] {
                assert!((foot(cell) - (SURFACE - SUNK)).abs() < 1e-6, "{cell}");
            }
            assert!((foot("shoal") - SURFACE).abs() < 1e-6);
            // A click on an area lands on it down there.
            let mut areas = app.world_mut().query::<(&Cell, &Transform)>();
            let hook = areas
                .iter(app.world())
                .find(|(c, _)| c.id == "hook")
                .unwrap()
                .1;
            assert_eq!(hook.translation.y, floor);
        }

        #[test]
        fn a_click_anywhere_inside_an_areas_outline_is_its_positions_and_nowhere_else() {
            use crate::highlight::Trace;
            use bevy::picking::backend::HitData;
            use bevy::picking::events::{Pointer, PointerPress};
            use bevy::picking::pointer::{
                Location, PointerAction, PointerButton, PointerId, PointerInput,
            };
            let mut app = with_map_look();
            app.add_plugins(crate::drag::DragPlugin)
                .insert_resource(crate::net::Net::for_test().0)
                .init_resource::<bevy::picking::hover::HoverMap>();
            let mut table = map_table(&["hook", "isles", "shoal"], &[]);
            table.game.seats = vec![crate::net::api::GameSeat {
                seat: 1,
                color: "white".into(),
                name: "Ana".into(),
                bot: String::new(),
                yours: true,
            }];
            app.world_mut().resource_mut::<WatchStatus>().table = Some(table);
            app.update();

            // A polygon each: the hook's one, the isles' two, and the round space of the
            // position with no area. None for the area of a position the game does not have.
            let mut q = app.world_mut().query::<(&Cell, &Outline, &Name)>();
            let mut cells: Vec<(String, Trace, String)> = q
                .iter(app.world())
                .map(|(c, o, n)| (c.id.clone(), o.trace, n.to_string()))
                .collect();
            cells.sort_by(|a, b| a.0.cmp(&b.0));
            assert_eq!(
                cells,
                [
                    ("hook", Trace::Area, "Area hook"),
                    ("isles", Trace::Area, "Area isles"),
                    ("isles", Trace::Area, "Area isles"),
                    ("shoal", Trace::Space, "Cell shoal"),
                ]
                .map(|(id, trace, name)| (id.to_string(), trace, name.to_string()))
            );

            let under = |app: &mut App, x: f32, y: f32| -> Vec<String> {
                cells_under(app, on_map(x, y))
                    .into_iter()
                    .map(|(_, id)| id)
                    .collect()
            };
            // Both arms of the hook and its corner; its notch, inside the box round it, is
            // nobody's.
            for (x, y) in [(3.5, 0.5), (0.5, 3.5), (1.0, 1.0), (1.9, 3.9), (3.9, 1.9)] {
                assert_eq!(under(&mut app, x, y), ["hook"], "({x}, {y})");
            }
            assert!(under(&mut app, 3.0, 3.0).is_empty(), "the hook's notch");
            assert!(
                under(&mut app, 2.1, 2.1).is_empty(),
                "just inside its notch"
            );
            // Either polygon of the isles, and not the water between them or beside them.
            assert_eq!(under(&mut app, 5.5, 1.0), ["isles"]);
            assert_eq!(under(&mut app, 7.0, 4.0), ["isles"]);
            assert!(under(&mut app, 7.0, 2.5).is_empty());
            assert!(under(&mut app, 5.5, 4.0).is_empty());
            // The area of a position the game does not have takes no click, though the look
            // draws one there; nor does the picture where no area is.
            assert!(under(&mut app, 1.0, 7.0).is_empty(), "nowhere");
            assert!(under(&mut app, 6.0, 7.0).is_empty(), "open picture");
            // The round space beyond the picture is its position's.
            let spare = drawn_centre(&mut app, "shoal");
            assert_eq!(
                cells_under(&mut app, spare)
                    .into_iter()
                    .map(|(_, id)| id)
                    .collect::<Vec<_>>(),
                ["shoal"]
            );

            // A click there (a press and a release on what the pointer is over) is the
            // position's gesture, whichever of an area's polygons it lands on, far from where
            // its pieces stand.
            let nowhere = Location {
                target: bevy::camera::NormalizedRenderTarget::None {
                    width: 1,
                    height: 1,
                },
                position: Vec2::ZERO,
            };
            let click = |app: &mut App, at: Vec2| {
                let options = ["hook", "isles", "shoal"]
                    .iter()
                    .map(|c| {
                        let mut o = option(&[("pos", c)], None);
                        o.to = Some(c.to_string());
                        o.notation = format!("to {c}");
                        o
                    })
                    .collect();
                app.world_mut().resource_mut::<WatchStatus>().turn = Some(tak_turn(options));
                app.update();
                let [(entity, id)] = &cells_under(app, at)[..] else {
                    panic!("one position under {at}");
                };
                // The pointer over it, as `play::on_over` has it from the entity's `Spot`.
                app.world_mut().resource_mut::<Hovering>().0 = Some(id.clone());
                app.world_mut().trigger(PointerPress {
                    entity: *entity,
                    pointer: Pointer::new(PointerId::Mouse, nowhere.clone()),
                    button: PointerButton::Primary,
                    hit: HitData::new(Entity::PLACEHOLDER, 0.0, None, None),
                    count: 1,
                });
                app.update();
                app.world_mut().write_message(PointerInput::new(
                    PointerId::Mouse,
                    nowhere.clone(),
                    PointerAction::Release(PointerButton::Primary),
                ));
                app.update();
                // The one gesture is the whole selection, which is made.
                let watch = app.world().resource::<WatchStatus>();
                watch.turn.as_ref().expect("a turn").made_notations()
            };
            assert_eq!(click(&mut app, on_map(0.5, 3.5)), ["to hook"]);
            assert_eq!(click(&mut app, on_map(7.5, 4.5)), ["to isles"]);
            assert_eq!(click(&mut app, on_map(5.5, 0.5)), ["to isles"]);
            assert_eq!(click(&mut app, spare), ["to shoal"]);
        }

        /// A made-up game whose pieces stand side by side at a position, chessmen of the
        /// client's own, with these lines more of its look's `[board]`.
        fn with_crowd_look(board: &str) -> App {
            let mut app = app();
            let look = Appearance::parse(&format!(
                "format = {}\ngames = [\"t-crowd\"]\n[board]\ngather = \"crowd\"\n{board}\n\
                 [pieces.king]\nmodel = \"models/chess/king.glb\"\nstands = \"upright\"\n\
                 [pieces.rook]\nmodel = \"models/chess/rook.glb\"\nstands = \"upright\"\n\
                 [pieces.pawn]\nmodel = \"models/chess/pawn.glb\"\nstands = \"upright\"\n",
                appearance::FORMAT
            ))
            .unwrap();
            assert!(look.problems().is_empty(), "{:?}", look.problems());
            app.insert_resource(Appearances(vec![look]));
            app
        }

        /// A model standing at a position: the piece it is, how many it stands for, where it
        /// rests (or is, while it drops in), the number over it, and whether it is dropping.
        struct Stood {
            entity: Entity,
            piece: (String, String),
            many: u32,
            rest: Transform,
            counted: Option<Counted>,
            dropping: bool,
            on_badge: bool,
        }

        /// The models standing at `cell`, in the order of their colors and kinds.
        fn stood_at(app: &mut App, cell: &str) -> Vec<Stood> {
            let mut q = app.world_mut().query::<(
                Entity,
                &PieceAt,
                &Transform,
                Option<&Rest>,
                Option<&Counted>,
                Has<Dropping>,
            )>();
            let mut out: Vec<Stood> = q
                .iter(app.world())
                .filter(|(_, at, ..)| at.cell == cell)
                .map(|(entity, at, transform, rest, counted, dropping)| Stood {
                    entity,
                    piece: (at.piece.color.clone(), at.piece.piece.clone()),
                    many: at.many,
                    rest: rest.map_or(*transform, |r| r.0),
                    counted: counted.copied(),
                    dropping,
                    on_badge: at.on_badge,
                })
                .collect();
            out.sort_by(|a, b| (&a.piece, a.on_badge).cmp(&(&b.piece, b.on_badge)));
            out
        }

        /// How far a model of the client's reaches from its middle, and how low and how high.
        fn reach_of(model: &str) -> (f32, f32, f32) {
            let (low, high) = assets::model_bounds(model).unwrap();
            let across = low.xz().abs().max(high.xz().abs()).max_element();
            (across, low.y, high.y)
        }

        /// How far each of these models reaches, by its kind.
        fn chess_reach(stood: &Stood) -> (f32, f32, f32) {
            reach_of(&format!("models/chess/{}.glb", stood.piece.1))
        }

        /// No two of them overlap, as large as they are drawn, and each stands on the board.
        fn side_by_side(stood: &[Stood]) {
            for (i, a) in stood.iter().enumerate() {
                let (reach, low, _) = chess_reach(a);
                let scale = a.rest.scale.x;
                assert!(
                    (a.rest.translation.y + low * scale - SURFACE).abs() < 1e-6,
                    "{:?} stands on the board",
                    a.piece
                );
                for b in &stood[..i] {
                    let between = a.rest.translation.xz().distance(b.rest.translation.xz());
                    let need = reach * scale + chess_reach(b).0 * b.rest.scale.x;
                    assert!(
                        between >= need,
                        "{:?} and {:?}: {between} apart, {need} across",
                        a.piece,
                        b.piece
                    );
                }
            }
        }

        /// Nine pieces of three colors in one cell, as a server might list them, and one
        /// alone in another.
        const NINE: &[(&str, &[(&str, &str)])] = &[
            (
                "b2",
                &[
                    ("pawn", "black"),
                    ("king", "white"),
                    ("pawn", "white"),
                    ("pawn", "grey"),
                    ("pawn", "black"),
                    ("rook", "black"),
                    ("pawn", "white"),
                    ("pawn", "grey"),
                    ("pawn", "white"),
                ],
            ),
            ("a1", &[("king", "black")]),
        ];

        #[test]
        fn the_pieces_at_a_position_of_a_crowd_stand_side_by_side_each_a_model_of_its_own() {
            let mut app = with_crowd_look("");
            app.world_mut().resource_mut::<WatchStatus>().table = Some(grid_table("t-crowd", NINE));
            app.update();
            // A model for each piece, none standing for several, none with a number.
            let stood = stood_at(&mut app, "b2");
            let said: Vec<(&str, &str, u32, Option<u32>)> = stood
                .iter()
                .map(|s| {
                    (
                        s.piece.0.as_str(),
                        s.piece.1.as_str(),
                        s.many,
                        s.counted.map(|c| c.count),
                    )
                })
                .collect();
            assert_eq!(
                said,
                [
                    ("black", "pawn", 1, None),
                    ("black", "pawn", 1, None),
                    ("black", "rook", 1, None),
                    ("grey", "pawn", 1, None),
                    ("grey", "pawn", 1, None),
                    ("white", "king", 1, None),
                    ("white", "pawn", 1, None),
                    ("white", "pawn", 1, None),
                    ("white", "pawn", 1, None),
                ]
            );
            // Side by side on the board, none on another, all as small as one another: nine
            // do not fit a cell at their full size, so they are as small as a crowd may be,
            // and reach beyond the cell.
            side_by_side(&stood);
            let middle = drawn_centre(&mut app, "b2");
            let out = |s: &Stood| {
                s.rest.translation.xz().distance(middle) + chess_reach(s).0 * s.rest.scale.x
            };
            for s in &stood {
                assert!(
                    (s.rest.scale.x - crowd::LEAST).abs() < 1e-4,
                    "{:?}",
                    s.piece
                );
            }
            assert!(stood.iter().any(|s| out(s) > 0.5 * PITCH));
            // Each touches another: they stand together.
            for (i, a) in stood.iter().enumerate() {
                let touches = stood.iter().enumerate().any(|(j, b)| {
                    let between = a.rest.translation.xz().distance(b.rest.translation.xz());
                    let apart = chess_reach(a).0 + chess_reach(b).0 + crowd::GAP;
                    i != j && (between - apart * crowd::LEAST).abs() < 1e-4
                });
                assert!(touches, "{:?}", a.piece);
            }
            // One alone stands in the middle of its cell, as small as every other piece of the
            // board, so that each is as large against another as their models are.
            let alone = stood_at(&mut app, "a1");
            let [king] = &alone[..] else {
                panic!("one king")
            };
            assert!(
                king.rest
                    .translation
                    .xz()
                    .distance(drawn_centre(&mut app, "a1"))
                    < 1e-6
            );
            assert!((king.rest.scale.x - crowd::LEAST).abs() < 1e-4);
            assert_eq!((king.many, king.counted), (1, None));

            // The same pieces listed another way round stand as they did: nothing is moved.
            let mut turned: Vec<(&str, &str)> = NINE[0].1.to_vec();
            turned.reverse();
            let again: &[(&str, &[(&str, &str)])] =
                &[("b2", turned.as_slice()), ("a1", &[("king", "black")])];
            app.world_mut()
                .resource_mut::<WatchStatus>()
                .table
                .as_mut()
                .unwrap()
                .state = stacks(2, again);
            app.update();
            let after = stood_at(&mut app, "b2");
            assert_eq!(after.len(), 9);
            for (was, now) in stood.iter().zip(&after) {
                assert_eq!((was.entity, was.rest), (now.entity, now.rest));
            }

            // Down to one at b2: every piece of the board fits, at its full size again.
            let two: &[(&str, &[(&str, &str)])] =
                &[("b2", &[("king", "white")]), ("a1", &[("king", "black")])];
            app.world_mut()
                .resource_mut::<WatchStatus>()
                .table
                .as_mut()
                .unwrap()
                .state = stacks(3, two);
            app.update();
            for s in stood_at(&mut app, "b2")
                .iter()
                .chain(&stood_at(&mut app, "a1"))
            {
                assert_eq!(s.rest.scale.x, 1.0, "{:?}", s.piece);
            }
        }

        #[test]
        fn like_pieces_drawn_as_a_die_are_each_a_die_of_their_own() {
            let mut app = with_crowd_look("[pieces.token]\nmodel = \"models/die.glb\"\ndie = true");
            let four: &[(&str, &str)] = &[("token", "white"); 4];
            let seven: &[(&str, &str)] = &[("token", "black"); 7];
            let mut both = four.to_vec();
            both.extend(seven);
            app.world_mut().resource_mut::<WatchStatus>().table =
                Some(grid_table("t-crowd", &[("b2", both.as_slice())]));
            app.update();
            let stood = stood_at(&mut app, "b2");
            assert_eq!(stood.len(), 11);
            assert!(stood.iter().all(|s| s.many == 1 && s.counted.is_none()));
        }

        #[test]
        fn the_camera_is_aimed_at_a_position_or_a_piece_where_the_board_draws_it() {
            use crate::camera::OrbitCamera;
            use bevy::ecs::system::RunSystemOnce;
            let mut app = with_crowd_look("");
            app.add_plugins(TransformPlugin)
                .init_resource::<ButtonInput<KeyCode>>()
                .add_systems(Update, crate::aim::centre_on_pointer);
            app.world_mut().resource_mut::<WatchStatus>().table = Some(grid_table("t-crowd", NINE));
            app.update();
            app.update();
            let found = |app: &mut App, kind: Option<&'static str>, at: &'static str| {
                app.world_mut()
                    .run_system_once(move |places: Places| match kind {
                        Some(k) => places.piece(Some(k), at),
                        None => places.position(at),
                    })
                    .unwrap()
            };
            // A position: its middle, on the board.
            let (b2, pitch) = found(&mut app, None, "b2").expect("b2");
            assert!(b2.xz().distance(drawn_centre(&mut app, "b2")) < 1e-6);
            assert!((b2.y - SURFACE).abs() < 1e-6);
            assert!((pitch - PITCH).abs() < 1e-6);
            assert!(found(&mut app, None, "z9").is_none());
            // A piece: where it stands, halfway up it.
            let king = stood_at(&mut app, "b2")
                .into_iter()
                .find(|s| s.piece.1 == "king")
                .unwrap();
            let (at, tall) = found(&mut app, Some("king"), "b2").expect("the king");
            assert!(at.xz().distance(king.rest.translation.xz()) < 1e-5);
            assert!(at.y > SURFACE && tall > 0.0 && at.y < SURFACE + tall);
            assert!(found(&mut app, Some("king"), "a1").is_some(), "a black one");
            assert!(found(&mut app, Some("rook"), "a1").is_none());
            // What stands at a position, side by side: as wide as the crowd is drawn, and no
            // less than one of it, the smallest of the board no larger than that.
            let (across, tall, least) = app
                .world_mut()
                .run_system_once(|places: Places, watch: Res<WatchStatus>| {
                    let table = watch.table.as_ref().unwrap();
                    let (across, tall) = places.crowd(table, "b2").unwrap();
                    (across, tall, places.least(table).unwrap())
                })
                .unwrap();
            assert!(tall >= king.rest.scale.y * 0.01 && across > least * 0.5);
            assert!(least > 0.0 && least <= tall + 1e-6, "{least} {tall}");

            // F, over a position: the camera looks at it, from where it was.
            let camera = app.world_mut().spawn(OrbitCamera::default()).id();
            app.world_mut().resource_mut::<Hovering>().0 = Some("a1".into());
            app.world_mut()
                .resource_mut::<ButtonInput<KeyCode>>()
                .press(KeyCode::KeyF);
            app.update();
            let orbit = *app.world().get::<OrbitCamera>(camera).unwrap();
            let (a1, _) = found(&mut app, None, "a1").unwrap();
            assert_eq!(orbit.focus, a1);
            assert_eq!(
                (orbit.yaw, orbit.pitch, orbit.radius),
                (
                    OrbitCamera::default().yaw,
                    OrbitCamera::default().pitch,
                    OrbitCamera::default().radius
                )
            );
        }

        #[test]
        fn a_crowd_is_made_smaller_only_as_far_as_fits_its_position_where_the_look_allows() {
            let mut app = with_crowd_look("crowd_least = 0.3");
            app.world_mut().resource_mut::<WatchStatus>().table = Some(grid_table("t-crowd", NINE));
            app.update();
            let stood = stood_at(&mut app, "b2");
            side_by_side(&stood);
            let middle = drawn_centre(&mut app, "b2");
            let scale = stood[0].rest.scale.x;
            assert!(scale > 0.3 && scale < crowd::LEAST, "{scale}");
            // Inside the cell, and as large as fits it: the one farthest out reaches its side.
            let mut farthest: f32 = 0.0;
            for s in &stood {
                assert!((s.rest.scale.x - scale).abs() < 1e-4);
                let out =
                    s.rest.translation.xz().distance(middle) + chess_reach(s).0 * s.rest.scale.x;
                farthest = farthest.max(out);
            }
            assert!((farthest - 0.5 * PITCH).abs() < 1e-4, "{farthest}");
            // Two are either side of the cell's middle, only as small as the two need.
            let pair: &[(&str, &[(&str, &str)])] =
                &[("b2", &[("pawn", "white"), ("pawn", "black")])];
            let mut app = with_crowd_look("crowd_least = 0.3");
            app.world_mut().resource_mut::<WatchStatus>().table = Some(grid_table("t-crowd", pair));
            app.update();
            let stood = stood_at(&mut app, "b2");
            let pawn = reach_of("models/chess/pawn.glb").0;
            let fits = 0.5 * PITCH / (2.0 * pawn + crowd::GAP / 2.0);
            assert!(fits > scale && fits < 1.0, "{fits}");
            assert!((stood[0].rest.scale.x - fits).abs() < 1e-3);
            let middle = drawn_centre(&mut app, "b2");
            let either = stood[0].rest.translation.xz() + stood[1].rest.translation.xz();
            assert!((either / 2.0).distance(middle) < 1e-5);
            side_by_side(&stood);
            // Without the look saying so, the same pieces are a stack, one on the other.
            let mut app = self::app();
            app.world_mut().resource_mut::<WatchStatus>().table = Some(grid_table("t-crowd", pair));
            app.update();
            let stood = stood_at(&mut app, "b2");
            assert!(
                stood[0]
                    .rest
                    .translation
                    .xz()
                    .distance(stood[1].rest.translation.xz())
                    < 1e-6
            );
            assert!((stood[0].rest.translation.y - stood[1].rest.translation.y).abs() > 0.001);
        }

        #[test]
        fn one_that_joins_or_leaves_a_crowd_moves_the_others_where_they_stand_and_no_more() {
            let mut app = with_crowd_look("");
            let cells: &[(&str, &[(&str, &str)])] = &[
                (
                    "b2",
                    &[
                        ("king", "white"),
                        ("pawn", "white"),
                        ("pawn", "white"),
                        ("pawn", "white"),
                        ("pawn", "black"),
                        ("pawn", "black"),
                    ],
                ),
                ("a1", &[("king", "black")]),
            ];
            app.world_mut().resource_mut::<WatchStatus>().table =
                Some(grid_table("t-crowd", cells));
            app.update();
            let before = stood_at(&mut app, "b2");
            let a1 = stood_at(&mut app, "a1");
            assert_eq!(before.len(), 6);
            assert!(
                before.iter().chain(&a1).all(|s| !s.dropping),
                "built at rest"
            );

            // A white pawn goes from b2 to a1, and a black one leaves the board.
            let cells: &[(&str, &[(&str, &str)])] = &[
                (
                    "b2",
                    &[
                        ("king", "white"),
                        ("pawn", "white"),
                        ("pawn", "white"),
                        ("pawn", "black"),
                    ],
                ),
                ("a1", &[("king", "black"), ("pawn", "white")]),
            ];
            app.world_mut()
                .resource_mut::<WatchStatus>()
                .table
                .as_mut()
                .unwrap()
                .state = stacks(2, cells);
            app.update();
            let after = stood_at(&mut app, "b2");
            // Four of the six models stay, the same ones, going where they now stand: none is
            // dropped in again, and none stands for more than itself.
            assert_eq!(after.len(), 4);
            for now in &after {
                let was = before.iter().find(|b| b.entity == now.entity);
                assert_eq!(was.map(|b| &b.piece), Some(&now.piece));
                assert!(!now.dropping && now.many == 1 && now.counted.is_none());
            }
            side_by_side(&after);
            // Where the pawn went, the king that stood alone makes room, the same model
            // going aside to where it rests now, and the pawn is dropped in beside it.
            let joined = stood_at(&mut app, "a1");
            let [king, pawn] = &joined[..] else {
                panic!("two at a1")
            };
            assert_eq!((king.entity, king.dropping), (a1[0].entity, false));
            assert_ne!(king.rest, a1[0].rest);
            assert!(pawn.dropping && pawn.many == 1);
            let middle = drawn_centre(&mut app, "a1");
            let between = king
                .rest
                .translation
                .xz()
                .distance(pawn.rest.translation.xz());
            let apart = chess_reach(king).0 + chess_reach(pawn).0 + crowd::GAP;
            assert!(
                (between - apart * king.rest.scale.x).abs() < 1e-4,
                "{between}"
            );
            assert!(king.rest.translation.xz().distance(middle) > 0.001);
            assert_eq!(king.rest.scale, pawn.rest.scale, "as small as one another");

            // The king's color leaves b2 altogether: the two that stay are centred again,
            // the same models gone where they now rest.
            let cells: &[(&str, &[(&str, &str)])] = &[(
                "b2",
                &[("pawn", "white"), ("pawn", "white"), ("pawn", "black")],
            )];
            app.world_mut()
                .resource_mut::<WatchStatus>()
                .table
                .as_mut()
                .unwrap()
                .state = stacks(3, cells);
            app.update();
            let last = stood_at(&mut app, "b2");
            assert_eq!(last.len(), 3);
            // After: the black pawn, the white king, the two white pawns.
            assert_eq!(last[0].entity, after[0].entity);
            let whites: BTreeSet<Entity> = after[2..].iter().map(|s| s.entity).collect();
            assert_eq!(
                last[1..].iter().map(|s| s.entity).collect::<BTreeSet<_>>(),
                whites
            );
            assert_ne!(last[0].rest, after[0].rest);
            assert!(
                app.world().get_entity(after[1].entity).is_err(),
                "the king is gone"
            );
            side_by_side(&last);
        }

        #[test]
        fn what_the_move_being_built_puts_on_a_crowd_stands_where_it_will_once_played() {
            use crate::net::api::{Gesture, LegalSelection, Selections};
            use crate::play::Turn;

            let cells: &[(&str, &[(&str, &str)])] =
                &[("b2", &[("king", "white")]), ("c3", &[("pawn", "white")])];
            // The position once a pawn is played on `cell`.
            let played = |cell: &str| {
                let with: Vec<(&str, Vec<(&str, &str)>)> = cells
                    .iter()
                    .map(|(at, stack)| {
                        let mut stack = stack.to_vec();
                        if *at == cell {
                            stack.push(("pawn", "white"));
                        }
                        (*at, stack)
                    })
                    .collect();
                let with: Vec<(&str, &[(&str, &str)])> =
                    with.iter().map(|(at, s)| (*at, s.as_slice())).collect();
                let mut after = with_crowd_look("");
                let mut table = grid_table("t-crowd", &with);
                white_is_yours(&mut table);
                after.world_mut().resource_mut::<WatchStatus>().table = Some(table);
                after.update();
                after
            };

            let mut app = with_crowd_look("");
            let mut table = grid_table("t-crowd", cells);
            white_is_yours(&mut table);
            let seq = table.state.move_seq;
            app.world_mut().resource_mut::<WatchStatus>().table = Some(table);
            app.update();
            let alone = stood_at(&mut app, "b2").remove(0).rest;
            let place = |to: &str| LegalSelection {
                notation: format!("pawn {to}"),
                action: "place".into(),
                to: Some(to.into()),
                piece: Some("pawn".into()),
                gestures: vec![Gesture::pos(to)],
                ..Default::default()
            };
            let mut turn = Turn::new(seq);
            turn.answered(Selections {
                seat: 1,
                ply: 3,
                made: vec![],
                options: vec![place("b2"), place("c3")],
                complete: false,
                may_end: false,
                state: None,
            });
            app.world_mut().resource_mut::<WatchStatus>().turn = Some(turn);
            let ghost = |app: &mut App, over: &str| -> Transform {
                app.world_mut().resource_mut::<Hovering>().0 = Some(over.into());
                app.update();
                let mut ghosts = app.world_mut().query_filtered::<&Transform, With<Ghost>>();
                let shown: Vec<Transform> = ghosts.iter(app.world()).copied().collect();
                assert_eq!(shown.len(), 1, "over {over}");
                shown[0]
            };
            // As near as a piece's place is kept (to a micrometre, its size to 1e-4).
            let near = |a: &Transform, b: &Transform| {
                a.translation.distance(b.translation) < 1e-5 && (a.scale - b.scale).length() < 1e-4
            };
            for cell in ["b2", "c3"] {
                // The pawn see-through where it will stand, and the one there already where it
                // will then stand, not where it stands now: nothing overlaps.
                let pawn = ghost(&mut app, cell);
                let then = stood_at(&mut played(cell), cell);
                let now = stood_at(&mut app, cell);
                assert_eq!(now.len(), 1, "{cell}: the one there, the ghost apart");
                let (theirs, put): (Vec<&Stood>, Vec<&Stood>) = then.iter().partition(|s| {
                    s.piece == now[0].piece
                        && s.rest.translation.distance(now[0].rest.translation) < 1e-5
                });
                assert_eq!(
                    theirs.len(),
                    1,
                    "{cell}: the one there stands where it will"
                );
                assert!(
                    put.iter().any(|s| near(&s.rest, &pawn)),
                    "{cell}: the ghost stands where the pawn will"
                );
            }
            // The pointer gone, the king stands alone in its middle again.
            app.world_mut().resource_mut::<Hovering>().0 = None;
            app.update();
            assert!(near(&stood_at(&mut app, "b2")[0].rest, &alone));
        }

        /// A seat that is this client's, playing white, for a table of `with_crowd_look`.
        fn white_is_yours(table: &mut Table) {
            table.game.seats = vec![crate::net::api::GameSeat {
                seat: 1,
                color: "white".into(),
                name: "Ana".into(),
                bot: String::new(),
                yours: true,
            }];
        }

        #[test]
        fn one_of_a_crowd_the_move_being_built_moves_stands_where_it_went_alone() {
            use crate::net::api::{Gesture, LegalSelection, Selections};
            use crate::play::Turn;

            let mut app = with_crowd_look("");
            let cells: &[(&str, &[(&str, &str)])] = &[(
                "c3",
                &[
                    ("pawn", "white"),
                    ("pawn", "white"),
                    ("king", "white"),
                    ("pawn", "white"),
                ],
            )];
            let mut table = grid_table("t-crowd", cells);
            white_is_yours(&mut table);
            let seq = table.state.move_seq;
            app.world_mut().resource_mut::<WatchStatus>().table = Some(table);
            app.update();
            let go = |to: &str| LegalSelection {
                notation: format!("pawn c3-{to}"),
                action: "go".into(),
                from: Some("c3".into()),
                to: Some(to.into()),
                piece: Some("pawn".into()),
                gestures: vec![Gesture::pos("c3"), Gesture::piece("pawn"), Gesture::pos(to)],
                ..Default::default()
            };
            let mut turn = Turn::new(seq);
            turn.answered(Selections {
                seat: 1,
                ply: 3,
                made: vec![],
                options: vec![go("b2"), go("a1")],
                complete: false,
                may_end: false,
                state: None,
            });
            let many = |app: &mut App, cell: &str| -> Vec<(String, u32, Option<u32>)> {
                stood_at(app, cell)
                    .into_iter()
                    .map(|s| (s.piece.1, s.many, s.counted.map(|c| c.count)))
                    .collect()
            };
            let carried = |app: &mut App| {
                let mut q = app.world_mut().query_filtered::<(), With<Carry>>();
                q.iter(app.world()).count()
            };
            let pawns = |n: usize| {
                let mut out = vec![("king".to_string(), 1, None)];
                out.extend(std::iter::repeat_n(("pawn".to_string(), 1, None), n));
                out
            };
            // Picked up: nothing of the crowd is lifted.
            turn.gesture(&Gesture::pos("c3"));
            turn.gesture(&Gesture::piece("pawn"));
            app.world_mut().resource_mut::<WatchStatus>().turn = Some(turn.clone());
            app.update();
            assert_eq!(carried(&mut app), 0);
            assert_eq!(many(&mut app, "c3"), pawns(3));
            // Put down: one pawn stands where it went, and two stay.
            turn.gesture(&Gesture::pos("b2"));
            assert_eq!(turn.made_notations(), ["pawn c3-b2"]);
            app.world_mut().resource_mut::<WatchStatus>().turn = Some(turn);
            app.update();
            app.update();
            assert_eq!(carried(&mut app), 0, "the whole crowd is not carried");
            assert_eq!(many(&mut app, "c3"), pawns(2));
            assert_eq!(many(&mut app, "b2"), [("pawn".into(), 1, None)]);
            // Taken back: as the position has it again.
            app.world_mut().resource_mut::<WatchStatus>().turn = None;
            app.update();
            assert!(many(&mut app, "b2").is_empty());
            assert_eq!(many(&mut app, "c3"), pawns(3));
        }

        #[test]
        fn one_of_a_crowd_the_server_previews_taken_off_is_drawn_no_more_until_taken_back() {
            use crate::net::api::{Gesture, LegalSelection, Position, Selections};
            use crate::play::Turn;

            let mut app = with_crowd_look("");
            let cells: &[(&str, &[(&str, &str)])] = &[(
                "c3",
                &[
                    ("pawn", "white"),
                    ("king", "white"),
                    ("pawn", "black"),
                    ("rook", "black"),
                ],
            )];
            let mut table = grid_table("t-crowd", cells);
            white_is_yours(&mut table);
            let seq = table.state.move_seq;
            let now = table.state.state.cells.clone();
            app.world_mut().resource_mut::<WatchStatus>().table = Some(table);
            app.update();
            // A choice that names a kind and no position (which of one's own a battle kills).
            let lose = |piece: &str| LegalSelection {
                notation: format!("lose {piece}"),
                action: "lose".into(),
                piece: Some(piece.into()),
                gestures: vec![Gesture::piece(piece)],
                ..Default::default()
            };
            let mut turn = Turn::new(seq);
            turn.answered(Selections {
                seat: 1,
                ply: 3,
                made: vec![],
                options: vec![lose("pawn"), lose("king")],
                complete: false,
                may_end: false,
                state: None,
            });
            let at = |app: &mut App| -> Vec<(String, String)> {
                stood_at(app, "c3").into_iter().map(|s| s.piece).collect()
            };
            let all = at(&mut app);
            assert_eq!(all.len(), 4);
            // Chosen, and the server asked: nothing is known to go yet.
            turn.gesture(&Gesture::piece("pawn"));
            assert_eq!(turn.made_notations(), ["lose pawn"]);
            app.world_mut().resource_mut::<WatchStatus>().turn = Some(turn.clone());
            app.update();
            assert_eq!(at(&mut app), all);
            // The server's preview has the white pawn gone: it is drawn no more.
            let mut after = now.clone();
            after.get_mut("c3").unwrap().remove(0);
            turn.answered(Selections {
                seat: 1,
                ply: 3,
                made: vec!["lose pawn".into()],
                options: vec![lose("king"), lose("pawn")],
                complete: false,
                may_end: false,
                state: Some(Position {
                    cells: after,
                    ..Position::default()
                }),
            });
            app.world_mut().resource_mut::<WatchStatus>().turn = Some(turn.clone());
            app.update();
            app.update();
            let pair = |c: &str, k: &str| (c.to_string(), k.to_string());
            assert_eq!(
                at(&mut app),
                [
                    pair("black", "pawn"),
                    pair("black", "rook"),
                    pair("white", "king")
                ]
            );
            // Taken back: as the position has it again.
            assert!(turn.back());
            app.world_mut().resource_mut::<WatchStatus>().turn = Some(turn);
            app.update();
            app.update();
            assert_eq!(at(&mut app), all);
        }

        #[test]
        fn take_previewed_takes_no_more_at_a_position_than_it_has_fewer() {
            let p = |piece: &str, color: &str| PieceOnBoard {
                piece: piece.into(),
                color: color.into(),
            };
            let marked = |s: &[PieceOnBoard]| s.iter().map(|p| (p.clone(), false)).collect();
            // The client moved a white pawn off "a" where the server moved the king: alike in
            // number, so nothing is taken.
            let known = BTreeMap::from([("a".to_string(), vec![p("king", "white")])]);
            let preview = BTreeMap::from([("a".to_string(), vec![p("pawn", "white")])]);
            let mut cells = BTreeMap::from([("a".to_string(), marked(&known["a"]))]);
            take_previewed(&mut cells, &known, &preview);
            assert_eq!(cells["a"].len(), 1);
            // One gone of two alike: the one not moved there, the last first.
            let known = BTreeMap::from([(
                "a".to_string(),
                vec![p("pawn", "white"), p("king", "white"), p("pawn", "white")],
            )]);
            let preview = BTreeMap::from([(
                "a".to_string(),
                vec![p("pawn", "white"), p("king", "white")],
            )]);
            let mut cells = BTreeMap::from([(
                "a".to_string(),
                vec![
                    (p("pawn", "white"), false),
                    (p("king", "white"), false),
                    (p("pawn", "white"), true),
                ],
            )]);
            take_previewed(&mut cells, &known, &preview);
            assert_eq!(
                cells["a"],
                [(p("king", "white"), false), (p("pawn", "white"), true)]
            );
        }

        #[test]
        fn a_crowds_piece_a_move_takes_is_the_last_there_of_its_kind_and_the_movers_color() {
            let p = |piece: &str, color: &str| PieceOnBoard {
                piece: piece.into(),
                color: color.into(),
            };
            let cells = BTreeMap::from([(
                "a".to_string(),
                vec![
                    p("pawn", "white"),
                    p("pawn", "black"),
                    p("king", "white"),
                    p("pawn", "black"),
                ],
            )]);
            let moved = |piece: Option<&'static str>| {
                [Moved {
                    from: "a",
                    to: "b",
                    piece,
                }]
            };
            let after = crowd_after(&cells, &moved(Some("pawn")), "white");
            assert_eq!(
                after["a"],
                [p("pawn", "black"), p("king", "white"), p("pawn", "black")]
            );
            assert_eq!(after["b"], [p("pawn", "white")]);
            // Of another color where the mover has none of the kind there.
            let after = crowd_after(&cells, &moved(Some("pawn")), "red");
            assert_eq!(after["b"], [p("pawn", "black")]);
            assert_eq!(after["a"].len(), 3);
            // The last of any kind where the selection names none; nothing where there is none.
            assert_eq!(
                crowd_after(&cells, &moved(None), "white")["b"],
                [p("king", "white")]
            );
            assert_eq!(crowd_after(&cells, &moved(Some("rook")), "white"), cells);
        }

        #[test]
        fn a_crowds_piece_a_move_takes_elsewhere_is_marked_moved_where_it_went() {
            let p = |piece: &str| PieceOnBoard {
                piece: piece.into(),
                color: "white".into(),
            };
            let cells = BTreeMap::from([
                ("a".to_string(), vec![p("pawn"), p("pawn"), p("king")]),
                ("b".to_string(), vec![p("pawn")]),
            ]);
            let step = |from: &'static str, to: &'static str, piece: &'static str| Moved {
                from,
                to,
                piece: Some(piece),
            };
            // A pawn to b, the king stepping off where it stands, and the pawn on from b to c.
            let after = crowd_after_marked(
                &cells,
                &[step("a", "b", "pawn"), step("a", "a", "king")],
                "white",
            );
            assert_eq!(after["a"], [(p("pawn"), false), (p("king"), false)]);
            assert_eq!(after["b"], [(p("pawn"), false), (p("pawn"), true)]);
            let on = crowd_after_marked(
                &cells,
                &[step("a", "b", "pawn"), step("b", "c", "pawn")],
                "white",
            );
            assert_eq!(on["b"], [(p("pawn"), false)]);
            assert_eq!(on["c"], [(p("pawn"), true)]);
        }

        #[test]
        fn a_piece_put_down_is_shown_as_the_look_names_it_where_its_selection_does_not() {
            use crate::net::api::{Gesture, LegalSelection, Selections};
            use crate::play::Turn;

            let ghost = |names: bool| {
                let panel = if names {
                    "[[action_panel.icons]]\nactions = [\"hire\"]\npieces = { hire = \"pawn\" }"
                } else {
                    ""
                };
                let mut app = with_crowd_look(panel);
                let mut table = grid_table("t-crowd", &[("c3", &[("king", "white")])]);
                white_is_yours(&mut table);
                let seq = table.state.move_seq;
                app.world_mut().resource_mut::<WatchStatus>().table = Some(table);
                app.update();
                let act = Gesture {
                    kind: "action".into(),
                    value: "hire".into(),
                };
                let mut turn = Turn::new(seq);
                turn.answered(Selections {
                    seat: 1,
                    ply: 3,
                    made: vec![],
                    options: vec![LegalSelection {
                        notation: "hire c3".into(),
                        action: "hire".into(),
                        to: Some("c3".into()),
                        gestures: vec![act.clone(), Gesture::pos("c3")],
                        ..Default::default()
                    }],
                    complete: false,
                    may_end: false,
                    state: None,
                });
                turn.gesture(&act);
                turn.gesture(&Gesture::pos("c3"));
                assert_eq!(turn.made_notations(), ["hire c3"]);
                app.world_mut().resource_mut::<WatchStatus>().turn = Some(turn);
                app.update();
                let mut kits = app.world_mut().query::<&Kit>();
                let pawn = kits.single(app.world()).unwrap().pieces["pawn"]
                    .mesh
                    .clone();
                let mut ghosts = app.world_mut().query_filtered::<&Mesh3d, With<Ghost>>();
                let shown: Vec<Handle<Mesh>> =
                    ghosts.iter(app.world()).map(|m| m.0.clone()).collect();
                (shown, pawn)
            };
            // The look's action panel says a hire is a pawn: shown so, see-through.
            let (shown, pawn) = ghost(true);
            assert_eq!(shown, [pawn]);
            // Nothing names it: nothing, not the client's own stone among the look's pieces.
            assert!(ghost(false).0.is_empty());
        }

        #[test]
        fn the_pieces_in_an_area_stand_within_the_room_it_has_round_where_they_stand() {
            let mut app = app();
            // The hook's room is 2 cm here; the isles' is not said, and is what its outline
            // leaves round where its pieces stand: 10 cm.
            let look = Appearance::parse(
                &areas::MADE_UP
                    .replace("on = \"areas\"", "on = \"areas\"\ngather = \"crowd\"")
                    .replace("room = 1", "room = 0.2"),
            )
            .unwrap();
            assert!(look.problems().is_empty(), "{:?}", look.problems());
            app.insert_resource(Appearances(vec![look]));
            let three: &[(&str, &str)] =
                &[("stone", "white"), ("stone", "black"), ("stone", "grey")];
            let cells: &[(&str, &[(&str, &str)])] =
                &[("hook", three), ("isles", three), ("shoal", three)];
            app.world_mut().resource_mut::<WatchStatus>().table =
                Some(map_table(&["hook", "isles", "shoal"], cells));
            app.update();
            let (stone, low, _) = reach_of(look::PIECE_MODEL);
            // Round where each area says, three models side by side on the picture.
            let round = |app: &mut App, cell: &str| -> (f32, f32) {
                let stood = stood_at(app, cell);
                assert_eq!(stood.len(), 3, "{cell}");
                let middle = drawn_centre(app, cell);
                let mut farthest: f32 = 0.0;
                for (i, a) in stood.iter().enumerate() {
                    let scale = a.rest.scale.x;
                    assert!((a.rest.translation.y + low * scale - SURFACE).abs() < 1e-6);
                    farthest =
                        farthest.max(a.rest.translation.xz().distance(middle) + stone * scale);
                    for b in &stood[..i] {
                        let between = a.rest.translation.xz().distance(b.rest.translation.xz());
                        assert!(
                            between >= stone * (scale + b.rest.scale.x),
                            "{cell}: {between}"
                        );
                    }
                }
                (farthest, stood[0].rest.scale.x)
            };
            assert!(drawn_centre(&mut app, "hook").distance(on_map(1.0, 1.0)) < 1e-6);
            // Every stone of the board as small as the position with least room needs: the
            // one with no area, which has its round space's room, and is as small as a crowd
            // may be. A stone lies loose, a few parts in a hundred larger or smaller than its
            // model.
            let (out, scale) = round(&mut app, "shoal");
            assert!(out > 0.3 * PITCH);
            assert!((scale - crowd::LEAST).abs() < 0.03, "{scale}");
            let (out, scale) = round(&mut app, "hook");
            assert!(out <= 0.02 * 1.03, "inside the hook's room: {out}");
            assert!((scale - crowd::LEAST).abs() < 0.03, "{scale}");
            let (out, scale) = round(&mut app, "isles");
            assert!(out < 0.1, "{out}");
            assert!((scale - crowd::LEAST).abs() < 0.03, "{scale}");
        }

        /// A made-up game whose view marks positions with a tower, one seat's or another's:
        /// two pieces of one model (a ring of the client's own), its trim in a paint of the
        /// seat's, and a mark the look does not draw. A tower carries the piece of its seat
        /// whose kind the view's `keepers` names. With these lines of its `[board]`.
        fn with_badge_look(board: &str) -> App {
            let mut app = app();
            let look = Appearance::parse(&format!(
                "format = {}\ngames = [\"t-badges\"]\n[board]\n{board}\n\
                 [pieces.king]\nmodel = \"models/chess/king.glb\"\nstands = \"upright\"\n\
                 [pieces.pawn]\nmodel = \"models/chess/pawn.glb\"\nstands = \"upright\"\n\
                 [pieces.tower-red]\nmodel = \"models/ring.glb\"\nstands = \"fitted\"\n\
                 material = \"stone\"\nparts = {{ trim = \"red\" }}\n\
                 [pieces.tower-blue]\nmodel = \"models/ring.glb\"\nstands = \"fitted\"\n\
                 material = \"stone\"\nparts = {{ trim = \"blue\" }}\n\
                 [badges.tower-red]\npiece = \"tower-red\"\n\
                 carries = {{ kinds = \"keepers\", color = \"white\" }}\n\
                 [badges.tower-blue]\npiece = \"tower-blue\"\n\
                 carries = {{ kinds = \"keepers\", color = \"black\" }}\n\
                 [pieces.drift]\nmodel = \"models/chess/rook.glb\"\nstands = \"upright\"\n\
                 [badges.drift]\npiece = \"drift\"\ncovers = \"tower-red\"\n\
                 [materials.stone]\ntint = [0.4, 0.4, 0.4]\n\
                 [materials.red]\ntint = [0.8, 0.1, 0.1]\n\
                 [materials.blue]\ntint = [0.1, 0.1, 0.8]\n",
                appearance::FORMAT
            ))
            .unwrap();
            assert!(look.problems().is_empty(), "{:?}", look.problems());
            app.insert_resource(Appearances(vec![look]));
            app
        }

        /// A table of the made-up game, its view marking these positions with these badges.
        fn badged(cells: &[(&str, &[(&str, &str)])], badges: serde_json::Value) -> Table {
            let mut table = grid_table("t-badges", cells);
            table.state.state.ext = serde_json::json!({"view": {"badges": badges}});
            table
        }

        /// The badges drawn as pieces: where, its key, the model, and where it rests.
        fn badges_drawn(app: &mut App) -> Vec<(String, String, Entity, Transform)> {
            let mut q = app
                .world_mut()
                .query::<(Entity, &BadgeAt, &Rest, &Spot, Has<Pickable>)>();
            let mut out: Vec<(String, String, Entity, Transform)> = q
                .iter(app.world())
                .map(|(entity, at, rest, spot, pickable)| {
                    assert_eq!(spot.0, at.cell, "a click on it is one on its position");
                    assert!(pickable);
                    (at.cell.clone(), at.key.clone(), entity, rest.0)
                })
                .collect();
            out.sort_by(|a, b| (&a.0, &a.1).cmp(&(&b.0, &b.1)));
            out
        }

        #[test]
        fn a_badge_the_look_draws_as_a_piece_stands_first_in_its_positions_crowd() {
            let mut app = with_badge_look("gather = \"crowd\"");
            let cells: &[(&str, &[(&str, &str)])] = &[
                ("b2", &[("king", "white"), ("pawn", "black")]),
                ("a1", &[("king", "black")]),
            ];
            let marks = serde_json::json!({
                "b2": ["tower-red", "burnt", "tower-red"],
                "c3": ["tower-blue"],
            });
            app.world_mut().resource_mut::<WatchStatus>().table = Some(badged(cells, marks));
            app.update();
            app.update();
            // One model for each badge the look draws, and none for the mark it does not.
            let towers = badges_drawn(&mut app);
            let said: Vec<(&str, &str)> = towers
                .iter()
                .map(|(cell, key, ..)| (cell.as_str(), key.as_str()))
                .collect();
            assert_eq!(said, [("b2", "tower-red"), ("c3", "tower-blue")]);
            let (ring, low, _) = reach_of("models/ring.glb");
            let (red, blue) = (towers[0].3, towers[1].3);
            // Alone on its position, where nothing stands: in the middle, as large as every
            // piece of the board, on the board, never turned.
            let middle = drawn_centre(&mut app, "c3");
            assert!(blue.translation.xz().distance(middle) < 1e-6);
            assert!((blue.scale.x - red.scale.x).abs() < 1e-6);
            assert!((blue.translation.y + low * blue.scale.x - SURFACE).abs() < 1e-6);
            assert_eq!(blue.rotation, Quat::IDENTITY);
            // With pieces: one of their crowd, as small as they are, none of them on it.
            let stood = stood_at(&mut app, "b2");
            assert_eq!(stood.len(), 2);
            side_by_side(&stood);
            assert!((red.translation.y + low * red.scale.x - SURFACE).abs() < 1e-6);
            for piece in &stood {
                assert!((piece.rest.scale.x - red.scale.x).abs() < 1e-6, "one size");
                let between = piece.rest.translation.xz().distance(red.translation.xz());
                let need = (ring + chess_reach(piece).0) * red.scale.x;
                assert!(between >= need, "{:?}: {between} of {need}", piece.piece);
            }
            // It stands first, so the pieces stand round it: no nearer the middle than it.
            let middle = drawn_centre(&mut app, "b2");
            let out = |at: Vec3| at.xz().distance(middle);
            assert!(
                stood
                    .iter()
                    .all(|s| out(s.rest.translation) > out(red.translation))
            );
            // A position without a badge: its piece as large as every other.
            let alone = stood_at(&mut app, "a1");
            assert!((alone[0].rest.scale.x - red.scale.x).abs() < 1e-6);

            // Each is its own kind of the one model: its trim in its own paint.
            let trim = |app: &App, tower: Entity| {
                let parts = &app.world().get::<Parts>(tower).expect("dressed").0;
                assert_eq!(parts.len(), 1);
                let made = app
                    .world()
                    .get::<MeshMaterial3d<StandardMaterial>>(parts[0])
                    .unwrap();
                let materials = app.world().resource::<Assets<StandardMaterial>>();
                materials.get(&made.0).unwrap().base_color.to_srgba()
            };
            let (red_trim, blue_trim) = (trim(&app, towers[0].2), trim(&app, towers[1].2));
            assert!(red_trim.red > red_trim.blue, "{red_trim:?}");
            assert!(blue_trim.blue > blue_trim.red, "{blue_trim:?}");

            // A piece leaves: the same model, moved to where it now stands in the crowd.
            let cells: &[(&str, &[(&str, &str)])] =
                &[("b2", &[("king", "white")]), ("a1", &[("king", "black")])];
            let state = stacks(2, cells);
            let mut watch = app.world_mut().resource_mut::<WatchStatus>();
            let table = watch.table.as_mut().unwrap();
            let ext = table.state.state.ext.clone();
            table.state = state;
            table.state.state.ext = ext;
            app.update();
            let now = badges_drawn(&mut app);
            assert_eq!(now.len(), 2);
            assert_eq!(now[0].2, towers[0].2, "not made again");
            assert_ne!(now[0].3.translation, red.translation, "moved");
            assert!(
                now[1].3.translation.xz().distance(blue.translation.xz()) < 1e-6,
                "the other is where it was"
            );

            // The view marks the position otherwise: the one is gone, the other's is made.
            let mut watch = app.world_mut().resource_mut::<WatchStatus>();
            let table = watch.table.as_mut().unwrap();
            table.state.state.ext = serde_json::json!({"view": {"badges": {"b2": ["tower-blue"]}}});
            app.update();
            app.update();
            let last = badges_drawn(&mut app);
            assert_eq!(last.len(), 1);
            assert_eq!(
                (last[0].0.as_str(), last[0].1.as_str()),
                ("b2", "tower-blue")
            );
            let last_trim = trim(&app, last[0].2);
            assert!(last_trim.blue > last_trim.red, "{last_trim:?}");
        }

        /// A made-up game whose view marks positions with a shrine, a rigged piece with a clip
        /// and a sound for coming and for going, and with a well, which has neither: this many
        /// marked as it is opened. Its clock moves 50 ms a frame.
        fn with_shrines(marks: serde_json::Value) -> App {
            let mut app = app();
            app.init_asset::<AnimationClip>()
                .init_asset::<AnimationGraph>()
                .init_asset::<bevy::mesh::skinning::SkinnedMeshInverseBindposes>()
                .add_plugins(rig::RigPlugin)
                .insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
                    Duration::from_millis(50),
                ));
            let look = Appearance::parse(
                r#"
games = ["t-badges"]

[board]
gather = "crowd"

[pieces.shrine]
model = "models/rigged_pawn.glb"
clips = { arrives = "arrive", taken = "spin" }

[pieces.well]
model = "models/ring.glb"

[badges.shrine]
piece = "shrine"
sounds = { arrives = "sounds/thump.ogg", taken = "sounds/taken.ogg" }

[badges.well]
piece = "well"
"#,
            )
            .unwrap();
            assert!(look.problems().is_empty(), "{:?}", look.problems());
            app.insert_resource(Appearances(vec![look]));
            app.world_mut().resource_mut::<WatchStatus>().table = Some(badged(&[], marks));
            for _ in 0..3 {
                app.update();
            }
            app
        }

        /// The position with these badges, told as a move's (`seq`), or read, with none.
        fn marked(app: &mut App, seq: Option<u64>, marks: serde_json::Value) {
            let mut state = stacks(seq.unwrap_or(1), &[]);
            state.state.ext = serde_json::json!({"view": {"badges": marks}});
            let mut watch = app.world_mut().resource_mut::<WatchStatus>();
            let table = watch.table.as_mut().unwrap();
            match seq {
                Some(seq) => {
                    table.apply(&Event::Move {
                        by: None,
                        impulse: 0,
                        made_for: false,
                        played: Default::default(),
                        seq,
                        state,
                    });
                }
                None => table.state = state,
            }
            app.update();
        }

        /// The look's own sounds asked for since this was last called.
        fn heard(app: &mut App) -> Vec<String> {
            app.world_mut()
                .resource_mut::<Messages<crate::sounds::Own>>()
                .drain()
                .map(|own| own.0)
                .collect()
        }

        /// One that covers another's piece stands on the floor where that one does, and the
        /// crowd stands as it would without; where that one is not, it is not drawn.
        #[test]
        fn a_badges_piece_that_covers_anothers_stands_where_it_does_and_takes_no_room() {
            let cells: &[(&str, &[(&str, &str)])] =
                &[("b2", &[("king", "white"), ("pawn", "black")])];
            let stood = |marks: serde_json::Value| {
                let mut app = with_badge_look("gather = \"crowd\"");
                app.world_mut().resource_mut::<WatchStatus>().table = Some(badged(cells, marks));
                app.update();
                app.update();
                let mut q = app.world_mut().query::<(&PieceAt, &Rest)>();
                let mut pieces: Vec<(String, Transform)> = q
                    .iter(app.world())
                    .map(|(at, rest)| (at.piece.piece.clone(), rest.0))
                    .collect();
                pieces.sort_by(|a, b| a.0.cmp(&b.0));
                (badges_drawn(&mut app), pieces)
            };
            let (bare, crowd) = stood(serde_json::json!({"b2": ["tower-red"]}));
            let (both, round) =
                stood(serde_json::json!({"b2": ["drift", "tower-red"], "a1": ["drift"]}));
            assert_eq!(round, crowd, "the crowd stands as it did");
            let keys: Vec<(&str, &str)> = both.iter().map(|b| (&*b.0, &*b.1)).collect();
            assert_eq!(keys, [("b2", "drift"), ("b2", "tower-red")]);
            let (drift, tower) = (both[0].3.translation, both[1].3.translation);
            assert_eq!(bare[0].3.translation, tower);
            assert!((drift.xz() - tower.xz()).length() < 1e-5, "{drift} {tower}");
            assert_eq!(both[0].3.scale, both[1].3.scale);
        }

        /// One its look has figures for, by position, has them before its foot, and only there.
        #[test]
        fn a_badges_piece_has_what_its_look_writes_before_it() {
            let mut app = app();
            let look = Appearance::parse(&format!(
                "{}\n[pieces.book]\nmodel = \"models/chess/rook.glb\"\nstands = \"upright\"\n\
                 [badges.book]\npiece = \"book\"\nlabels = {{ hook = \"1-2\" }}\n",
                areas::MADE_UP.replace("format = 7", &format!("format = {}", appearance::FORMAT))
            ))
            .unwrap();
            assert!(look.problems().is_empty(), "{:?}", look.problems());
            app.insert_resource(Appearances(vec![look]));
            let mut table = map_table(&["hook", "isles"], &[]);
            table.state.state.ext =
                serde_json::json!({"view": {"badges": {"hook": ["book"], "isles": ["book"]}}});
            app.world_mut().resource_mut::<WatchStatus>().table = Some(table);
            app.update();
            app.update();
            let mut kits = app.world_mut().query::<&Kit>();
            let ground = kits.single(app.world()).unwrap().surface;
            let mut q = (app.world_mut()).query::<(&BadgeAt, &Rest, Option<&Tagged>)>();
            let mut said: Vec<(&str, f32, Option<&Tagged>)> = (q.iter(app.world()))
                .map(|(at, rest, tagged)| (at.cell.as_str(), rest.0.translation.y, tagged))
                .collect();
            said.sort_by_key(|(cell, ..)| *cell);
            let [("hook", origin, Some(tagged)), ("isles", _, None)] = said[..] else {
                panic!("{said:?}");
            };
            assert_eq!(tagged.says, "1-2");
            // Small, clear of the piece, and just off the ground.
            let over = origin + tagged.rise - ground;
            assert!((TAG_LEAST..=TAG_MOST).contains(&tagged.size));
            assert!(tagged.out > tagged.size, "{tagged:?}");
            assert!(over > 0.2 * tagged.size && over < tagged.size, "{over}");
        }

        /// One with a place of its own on the picture lies there at its full size, and the crowd
        /// stands as it would without; on an area it has no place on, it is one of the crowd.
        #[test]
        fn a_badges_piece_with_a_place_of_its_own_lies_there_and_takes_no_room() {
            let three: &[(&str, &str)] =
                &[("stone", "white"), ("stone", "black"), ("stone", "grey")];
            let stood = |badges: serde_json::Value| {
                let mut app = app();
                let look = Appearance::parse(&format!(
                    "{}\n[pieces.book]\nmodel = \"models/chess/rook.glb\"\nstands = \"upright\"\n\
                     [badges.book]\npiece = \"book\"\nat = {{ hook = [3.5, 0.5] }}\n",
                    areas::MADE_UP
                        .replace("format = 7", &format!("format = {}", appearance::FORMAT))
                        .replace("on = \"areas\"", "on = \"areas\"\ngather = \"crowd\"")
                        .replace("room = 1", "room = 0.2"),
                ))
                .unwrap();
                assert!(look.problems().is_empty(), "{:?}", look.problems());
                app.insert_resource(Appearances(vec![look]));
                let mut table = map_table(&["hook", "isles"], &[("hook", three), ("isles", three)]);
                table.state.state.ext = serde_json::json!({"view": {"badges": badges}});
                app.world_mut().resource_mut::<WatchStatus>().table = Some(table);
                app.update();
                app.update();
                let crowd = |app: &mut App| -> Vec<Transform> {
                    let stones = stood_at(app, "hook");
                    stones.iter().map(|s| s.rest).collect()
                };
                (crowd(&mut app), badges_drawn(&mut app))
            };
            let (bare, none) = stood(serde_json::json!({}));
            assert!(none.is_empty());
            let (round, own) = stood(serde_json::json!({"hook": ["book"]}));
            assert_eq!(round, bare, "the crowd stands as it did");
            let there = own[0].3;
            assert!(
                (there.translation.xz() - on_map(3.5, 0.5)).length() < 1e-5,
                "{there:?}"
            );
            // Among the others, and as small as they are, where it has no place.
            let (_, among) = stood(serde_json::json!({"isles": ["book"]}));
            assert_eq!(among[0].0, "isles");
            let (small, full) = (among[0].3.scale.x, there.scale.x);
            assert!(small < 0.8 * full, "{small} {full}");
        }

        #[test]
        fn a_badges_piece_comes_and_goes_by_its_clips_and_is_heard_as_a_move_does_it() {
            let mut app = with_shrines(serde_json::json!({"a1": ["shrine"]}));
            let shrine = |app: &mut App, cell: &str| {
                let found = badges_drawn(app);
                found.iter().find(|b| b.0 == cell).map(|b| b.2)
            };
            // There as the game is opened: at rest, and nothing is heard.
            let first = shrine(&mut app, "a1").unwrap();
            assert_ne!(main_clip(&app, first), None, "dressed");
            assert_ne!(main_clip(&app, first), clip_node(&app, first, rig::ARRIVES));
            assert!(heard(&mut app).is_empty());

            // A move puts two more there, and a well: each shrine comes, from the first frame it
            // is drawn, with no other clip to fade from; heard once.
            let marks = serde_json::json!({
                "a1": ["shrine"], "b2": ["shrine"], "c3": ["shrine"], "c1": ["well"],
            });
            marked(&mut app, Some(2), marks.clone());
            for cell in ["b2", "c3"] {
                let new = shrine(&mut app, cell).unwrap();
                let arrives = clip_node(&app, new, rig::ARRIVES);
                assert!(arrives.is_some());
                assert_eq!(main_clip(&app, new), arrives, "{cell}");
                let player = app.world().get::<AnimationPlayer>(new).unwrap();
                assert_eq!(player.playing_animations().count(), 1, "{cell}");
            }
            assert_ne!(
                main_clip(&app, first),
                clip_node(&app, first, rig::ARRIVES),
                "the one that stood there does not come again"
            );
            assert_eq!(heard(&mut app), ["sounds/thump.ogg"]);

            // A move takes one off, and the well: the shrine falls where it stood, nothing of
            // the game's any longer, then is gone; the well is gone at once.
            let going = shrine(&mut app, "b2").unwrap();
            let well = shrine(&mut app, "c1").unwrap();
            let marks = serde_json::json!({"a1": ["shrine"], "c3": ["shrine"]});
            marked(&mut app, Some(3), marks);
            app.update();
            assert_eq!(heard(&mut app), ["sounds/taken.ogg"]);
            assert!(app.world().get_entity(well).is_err());
            assert_eq!(badges_drawn(&mut app).len(), 2);
            assert!(app.world().get::<Leaving>(going).is_some());
            assert!(app.world().get::<Spot>(going).is_none());
            assert_eq!(app.world().get::<Pickable>(going), Some(&Pickable::IGNORE));
            assert_eq!(main_clip(&app, going), clip_node(&app, going, rig::TAKEN));
            for _ in 0..120 {
                app.update();
            }
            assert!(app.world().get_entity(going).is_err(), "and is gone");

            // A position read rather than told: there and gone at once, and silent.
            let last = shrine(&mut app, "c3").unwrap();
            let marks = serde_json::json!({"a1": ["shrine"], "b1": ["shrine"]});
            marked(&mut app, None, marks);
            assert!(app.world().get_entity(last).is_err());
            let read = shrine(&mut app, "b1").unwrap();
            assert_ne!(main_clip(&app, read), clip_node(&app, read, rig::ARRIVES));
            assert!(heard(&mut app).is_empty());
        }

        #[test]
        fn with_still_pieces_a_badges_piece_is_heard_and_does_not_play_its_clips() {
            let mut app = with_shrines(serde_json::json!({}));
            app.insert_resource(crate::graphics::Graphics {
                still_pieces: true,
                ..default()
            });
            marked(&mut app, Some(2), serde_json::json!({"b2": ["shrine"]}));
            let new = badges_drawn(&mut app)[0].2;
            assert_ne!(main_clip(&app, new), clip_node(&app, new, rig::ARRIVES));
            assert_eq!(heard(&mut app), ["sounds/thump.ogg"]);
        }

        #[test]
        fn a_piece_that_goes_onto_a_tower_or_steps_off_it_where_it_stands_does_so_at_once() {
            use crate::net::api::{Gesture, LegalSelection, Selections};
            use crate::play::Turn;

            let mut app = with_badge_look("gather = \"crowd\"");
            let cells: &[(&str, &[(&str, &str)])] = &[("b2", &[("pawn", "white")])];
            let view = |tower: &str, keepers: serde_json::Value| serde_json::json!({"view": {"badges": {"b2": [tower]}, "keepers": keepers}});
            let mut table = grid_table("t-badges", cells);
            white_is_yours(&mut table);
            table.state.state.ext = view("tower-blue", serde_json::json!({}));
            let seq = table.state.move_seq;
            // The position the server previews after it: the tower is the pawn's seat's, and
            // the pawn keeps it.
            let mut after = table.state.state.clone();
            after.ext = view("tower-red", serde_json::json!({"b2": "pawn"}));
            app.world_mut().resource_mut::<WatchStatus>().table = Some(table);
            app.update();
            let shown = |app: &mut App| -> (Vec<(String, bool)>, usize, bool) {
                let towers = badges_drawn(app)
                    .into_iter()
                    .map(|t| t.1)
                    .collect::<Vec<_>>();
                assert_eq!(towers.len(), 1);
                let on = stood_at(app, "b2")
                    .iter()
                    .map(|s| s.on_badge)
                    .collect::<Vec<_>>();
                assert_eq!(on.len(), 1, "the one pawn there is");
                let mut ghosts = app.world_mut().query_filtered::<(), With<Ghost>>();
                let mut faint = app.world_mut().query_filtered::<(), With<Arriving>>();
                let faint = faint.iter(app.world()).count() > 0;
                (
                    vec![(towers[0].clone(), on[0])],
                    ghosts.iter(app.world()).count(),
                    faint,
                )
            };
            let standing = (vec![("tower-blue".to_string(), false)], 0, false);
            assert_eq!(shown(&mut app), standing);

            let piece = Gesture {
                kind: "piece".into(),
                value: "pawn".into(),
            };
            let mut turn = Turn::new(seq);
            let mut answer = Selections {
                seat: 1,
                ply: 3,
                made: vec![],
                options: vec![LegalSelection {
                    notation: "keep b2".into(),
                    action: "keep".into(),
                    piece: Some("pawn".into()),
                    to: Some("b2".into()),
                    gestures: vec![Gesture::pos("b2"), piece.clone(), Gesture::pos("b2")],
                    ..Default::default()
                }],
                complete: false,
                may_end: false,
                state: None,
            };
            turn.answered(answer.clone());
            for g in [Gesture::pos("b2"), piece, Gesture::pos("b2")] {
                turn.gesture(&g);
            }
            assert_eq!(turn.made_notations(), ["keep b2"]);
            answer.made = vec!["keep b2".into()];
            answer.options = vec![];
            answer.complete = true;
            answer.state = Some(after);
            turn.answered(answer);
            app.world_mut().resource_mut::<WatchStatus>().turn = Some(turn);
            app.update();
            app.update();
            let kept = (vec![("tower-red".to_string(), true)], 0, false);
            assert_eq!(shown(&mut app), kept, "on it, solid, and no second one");

            // Taken back, it stands beside the tower again.
            app.world_mut().resource_mut::<WatchStatus>().turn = None;
            app.update();
            app.update();
            assert_eq!(shown(&mut app), standing);
        }

        #[test]
        fn a_badges_piece_carries_the_piece_the_view_names_and_the_rest_stand_round_it() {
            let mut app = with_badge_look("gather = \"crowd\"");
            let cells: &[(&str, &[(&str, &str)])] = &[
                (
                    "b2",
                    &[
                        ("pawn", "white"),
                        ("king", "white"),
                        ("pawn", "white"),
                        ("pawn", "white"),
                        ("pawn", "black"),
                    ],
                ),
                ("a1", &[("king", "black")]),
                ("c3", &[("pawn", "white")]),
            ];
            let view = |keepers: serde_json::Value| {
                serde_json::json!({"view": {
                    "badges": {"b2": ["tower-red"], "a1": ["tower-blue"], "c3": ["tower-red"]},
                    "keepers": keepers,
                }})
            };
            let mut table = grid_table("t-badges", cells);
            table.state.state.ext = view(serde_json::json!({"b2": "pawn", "a1": "king"}));
            app.world_mut().resource_mut::<WatchStatus>().table = Some(table);
            app.update();
            app.update();
            let towers = badges_drawn(&mut app);
            assert_eq!(towers.len(), 3);
            let tower = |cell: &str| towers.iter().find(|t| t.0 == cell).unwrap().3;
            let (_, _, ring_top) = reach_of("models/ring.glb");
            // On `tower`: in its middle, its foot on the tower's top, as small as it is.
            let on = |piece: &Stood, tower: Transform| {
                let (_, low, _) = chess_reach(piece);
                let scale = tower.scale.x;
                assert!((piece.rest.scale.x - scale).abs() < 1e-6);
                let aside = piece.rest.translation.xz().distance(tower.translation.xz());
                assert!(aside < 1e-6, "{aside} from the middle");
                let foot = piece.rest.translation.y + low * scale;
                let top = tower.translation.y + ring_top * scale;
                assert!((foot - top).abs() < 1e-6, "{foot} on {top}");
            };

            // One white pawn of the three is on the tower; the two others stand beside it,
            // each a model of its own.
            let stood = stood_at(&mut app, "b2");
            let said: Vec<(&str, &str, u32, bool, Option<u32>)> = stood
                .iter()
                .map(|s| {
                    let count = s.counted.map(|c| c.count);
                    (
                        s.piece.0.as_str(),
                        s.piece.1.as_str(),
                        s.many,
                        s.on_badge,
                        count,
                    )
                })
                .collect();
            assert_eq!(
                said,
                [
                    ("black", "pawn", 1, false, None),
                    ("white", "king", 1, false, None),
                    ("white", "pawn", 1, false, None),
                    ("white", "pawn", 1, false, None),
                    ("white", "pawn", 1, true, None),
                ]
            );
            on(&stood[4], tower("b2"));
            let round: Vec<Stood> = stood_at(&mut app, "b2")
                .into_iter()
                .filter(|s| !s.on_badge)
                .collect();
            side_by_side(&round);
            let (ring, ..) = reach_of("models/ring.glb");
            for piece in &round {
                let between = piece
                    .rest
                    .translation
                    .xz()
                    .distance(tower("b2").translation.xz());
                let need = (ring + chess_reach(piece).0) * tower("b2").scale.x;
                assert!(between >= need, "{:?}: {between} of {need}", piece.piece);
            }
            let layers = |app: &mut App| {
                let mut q = app.world_mut().query::<&PieceAt>();
                let mut all: Vec<(bool, usize)> = q
                    .iter(app.world())
                    .filter(|at| at.cell == "b2" && at.piece.piece == "pawn")
                    .filter(|at| at.piece.color == "white")
                    .map(|at| (at.on_badge, at.layer))
                    .collect();
                all.sort();
                all
            };
            assert_eq!(layers(&mut app), [(false, 2), (false, 3), (true, 0)]);

            // The only piece of its position: on the tower, which stands in the middle, as
            // large as every piece of the board.
            let alone = stood_at(&mut app, "a1");
            assert_eq!(alone.len(), 1);
            assert!(alone[0].on_badge);
            on(&alone[0], tower("a1"));
            let middle = drawn_centre(&mut app, "a1");
            assert!(tower("a1").translation.xz().distance(middle) < 1e-6);
            assert!((tower("a1").scale.x - tower("b2").scale.x).abs() < 1e-6);
            // A position the view names no kind for: its piece stands beside its tower.
            let beside = stood_at(&mut app, "c3");
            assert_eq!(beside.len(), 1);
            assert!(!beside[0].on_badge);
            assert!(
                beside[0]
                    .rest
                    .translation
                    .xz()
                    .distance(tower("c3").translation.xz())
                    > ring
            );

            // The view names none at b2 any more: the one on the tower is gone, and three
            // stand beside it, the two that stood there the same models.
            let pawns = |stood: &[Stood], on_badge: bool| -> BTreeSet<Entity> {
                stood
                    .iter()
                    .filter(|s| s.piece == ("white".into(), "pawn".into()))
                    .filter(|s| s.on_badge == on_badge && s.many == 1)
                    .map(|s| s.entity)
                    .collect()
            };
            let beside = pawns(&stood, false);
            let mut watch = app.world_mut().resource_mut::<WatchStatus>();
            watch.table.as_mut().unwrap().state.state.ext = view(serde_json::json!({"a1": "king"}));
            app.update();
            let after = stood_at(&mut app, "b2");
            assert!(pawns(&after, true).is_empty());
            assert_eq!(pawns(&after, false).len(), 3);
            assert!(pawns(&after, false).is_superset(&beside));
            // Named again: one of them is on the tower, two beside it.
            let mut watch = app.world_mut().resource_mut::<WatchStatus>();
            watch.table.as_mut().unwrap().state.state.ext =
                view(serde_json::json!({"b2": "pawn", "a1": "king"}));
            app.update();
            let again = stood_at(&mut app, "b2");
            assert_eq!(pawns(&again, false).len(), 2);
            assert_eq!(pawns(&again, true).len(), 1);
            // A kind the position has none of, or of another color's alone: none on it.
            let mut watch = app.world_mut().resource_mut::<WatchStatus>();
            watch.table.as_mut().unwrap().state.state.ext =
                view(serde_json::json!({"b2": "rook", "a1": "pawn"}));
            app.update();
            assert!(stood_at(&mut app, "b2").iter().all(|s| !s.on_badge));
            assert!(stood_at(&mut app, "a1").iter().all(|s| !s.on_badge));
        }

        #[test]
        fn a_badges_piece_lies_under_a_stack_which_stands_on_it() {
            let mut app = with_badge_look("");
            let cells: &[(&str, &[(&str, &str)])] = &[
                ("b2", &[("pawn", "white"), ("pawn", "black")]),
                ("a1", &[("pawn", "white"), ("pawn", "black")]),
            ];
            let marks = serde_json::json!({"b2": ["tower-red", "tower-blue"]});
            app.world_mut().resource_mut::<WatchStatus>().table = Some(badged(cells, marks));
            app.update();
            let towers = badges_drawn(&mut app);
            assert_eq!(towers.len(), 2);
            let (_, low, high) = reach_of("models/ring.glb");
            let thick = high - low;
            // Listed by key: blue, then red.
            let (blue, red) = (towers[0].3, towers[1].3);
            // In the middle of the position, the first on the board and the next on it (the
            // view's order: red, then blue).
            let middle = drawn_centre(&mut app, "b2");
            assert!(red.translation.xz().distance(middle) < 1e-6);
            assert!(blue.translation.xz().distance(middle) < 1e-6);
            assert!((red.translation.y + low - SURFACE).abs() < 1e-6);
            assert!((blue.translation.y - red.translation.y - thick).abs() < 1e-6);
            // The stack stands on both, each of its pieces as much higher as they are thick.
            let shown = drawn(&mut app);
            for layer in 0..2 {
                let on = shown[&("b2".to_string(), layer)].1.translation.y;
                let off = shown[&("a1".to_string(), layer)].1.translation.y;
                assert!((on - off - 2.0 * thick).abs() < 1e-6, "{layer}: {on} {off}");
            }
        }

        /// Where a position's pieces stand on the table, as the board was built.
        fn drawn_centre(app: &mut App, cell: &str) -> Vec2 {
            let mut kits = app.world_mut().query::<&Kit>();
            kits.single(app.world()).unwrap().layout.centres[cell].xz()
        }

        #[test]
        fn a_lit_area_is_lit_along_each_of_its_outlines_and_a_plate_is_drawn_where_the_look_says() {
            use crate::highlight::Trace;
            let mut app = with_map_look();
            // This time the game has the position the look draws as a plate, and not the one
            // it gives no area.
            let mut table = map_table(&["hook", "isles", "nowhere"], &[]);
            table.game.seats = vec![crate::net::api::GameSeat {
                seat: 1,
                color: "white".into(),
                name: "Ana".into(),
                bot: String::new(),
                yours: true,
            }];
            app.world_mut().resource_mut::<WatchStatus>().table = Some(table);
            app.update();
            let mut q = app.world_mut().query::<(
                &Cell,
                &MeshMaterial3d<StandardMaterial>,
                &Outline,
                &Transform,
            )>();
            let cells: Vec<(String, Handle<StandardMaterial>, Outline, Transform)> = q
                .iter(app.world())
                .map(|(c, m, o, t)| (c.id.clone(), m.0.clone(), o.clone(), *t))
                .collect();
            assert_eq!(cells.len(), 4, "no round space: every position has an area");
            let materials = app.world().resource::<Assets<StandardMaterial>>();
            for (id, material, outline, at) in &cells {
                let made = materials.get(material).unwrap();
                // Unseen over the picture, but the plate, which is the look's material.
                if id == "nowhere" {
                    assert_eq!(made.base_color, Color::srgb(0.2, 0.2, 0.25));
                } else {
                    assert_eq!(made.base_color.alpha(), 0.0, "{id}");
                }
                // Its outline is its polygon on the table, at the height its mesh is drawn:
                // where a cell's top would be, which is where the pieces stand.
                assert_eq!(outline.trace, Trace::Area);
                assert!((at.translation.y + outline.top - SURFACE).abs() < 1e-7);
                assert!(
                    at.translation.xz().length() < 1e-9,
                    "in the board's own space"
                );
            }
            let outline_of = |id: &str| -> Vec<Vec<Vec2>> {
                let mut found: Vec<Vec<Vec2>> = cells
                    .iter()
                    .filter(|(c, ..)| c == id)
                    .map(|(_, _, o, _)| o.corners.clone())
                    .collect();
                found.sort_by(|a, b| a[0].y.total_cmp(&b[0].y));
                found
            };
            let corners = |list: &[[f32; 2]]| -> Vec<Vec2> {
                list.iter().map(|[x, y]| on_map(*x, *y)).collect()
            };
            assert_eq!(
                outline_of("isles"),
                [
                    corners(&[[5.0, 0.0], [8.0, 0.0], [8.0, 2.0], [5.0, 2.0]]),
                    corners(&[[6.0, 3.0], [8.0, 3.0], [8.0, 5.0], [6.0, 5.0]]),
                ]
            );
            // A click may be taken on the isles: both its polygons are lit, and nothing else.
            let mut to_isles = option(&[("pos", "isles")], None);
            to_isles.to = Some("isles".into());
            app.world_mut().resource_mut::<WatchStatus>().turn = Some(tak_turn(vec![to_isles]));
            app.world_mut().resource_mut::<ShowLegalMoves>().0 = true;
            app.update();
            assert_eq!(lit_now(&mut app), ["isles", "isles"]);
        }

        #[test]
        fn a_game_with_no_board_has_its_cells_unseen_on_the_table_and_raised_by_a_stack() {
            let mut app = with_table_look();
            let cells: &[(&str, &[(&str, &str)])] = &[
                ("a1", &[("die", "white")]),
                ("b1", &[("die", "white"), ("die", "black")]),
            ];
            app.world_mut().resource_mut::<WatchStatus>().table =
                Some(grid_table("t-table", cells));
            app.update();
            app.update();
            let mut names = app.world_mut().query::<&Name>();
            assert!(
                !names
                    .iter(app.world())
                    .any(|n| n.as_str() == "Board" || n.as_str() == "Lines"),
                "no slab and no lines"
            );
            let mut q = app.world_mut().query::<(
                &Cell,
                &Transform,
                &MeshMaterial3d<StandardMaterial>,
                Has<Pickable>,
            )>();
            let shown: HashMap<String, (f32, Handle<StandardMaterial>, bool)> = q
                .iter(app.world())
                .map(|(c, t, m, p)| (c.id.clone(), (t.translation.y, m.0.clone(), p)))
                .collect();
            assert_eq!(shown.len(), 9, "a cell for every position");
            assert!(shown.values().all(|(_, _, pickable)| *pickable));
            let materials = app.world().resource::<Assets<StandardMaterial>>();
            let (_, unseen, _) = &shown["c3"];
            assert!(materials.get(unseen).unwrap().base_color.alpha() == 0.0);
            // On the table where nothing stands; on the top of a die, or of two.
            let (low, high) = assets::model_span("models/die.glb").unwrap();
            let die = high - low;
            let (empty, one, two) = (shown["c3"].0, shown["a1"].0, shown["b1"].0);
            assert!((empty - CELL_LIFT).abs() < 1e-6, "{empty}");
            assert!(
                one > die * 0.9 && one < die * 1.1,
                "{one} for a die {die} tall"
            );
            assert!((two - CELL_LIFT - 2.0 * (one - CELL_LIFT)).abs() < 1e-5);
        }

        #[test]
        fn a_part_of_a_pieces_own_is_drawn_on_every_seats_piece_in_its_material() {
            let mut app = with_table_look();
            let cells: &[(&str, &[(&str, &str)])] =
                &[("a1", &[("die", "white")]), ("c3", &[("die", "black")])];
            app.world_mut().resource_mut::<WatchStatus>().table =
                Some(grid_table("t-table", cells));
            app.update();
            app.update();
            let shown = drawn(&mut app);
            let (white, black) = (&shown[&("a1".into(), 0)], &shown[&("c3".into(), 0)]);
            assert_ne!(white.3, black.3, "each in its seat's material");
            let part = |app: &App, piece: Entity| {
                let children = &app.world().get::<Parts>(piece).expect("dressed").0;
                assert_eq!(children.len(), 1);
                let child = children[0];
                assert!(
                    app.world().get::<Pickable>(child).is_some(),
                    "picked as the piece"
                );
                (
                    app.world().get::<Mesh3d>(child).unwrap().0.clone(),
                    app.world()
                        .get::<MeshMaterial3d<StandardMaterial>>(child)
                        .unwrap()
                        .0
                        .clone(),
                )
            };
            let (white_part, black_part) = (part(&app, white.4), part(&app, black.4));
            assert_eq!(white_part, black_part, "the same ink on both");
            assert_ne!(white_part.0, white.2, "its own part of the model");
            let ink = app
                .world()
                .resource::<Assets<StandardMaterial>>()
                .get(&white_part.1)
                .unwrap()
                .base_color
                .to_srgba();
            assert!(ink.blue > ink.red && ink.alpha == 1.0, "{ink:?}");
        }

        #[test]
        fn a_part_a_seat_gives_a_material_is_that_seats_and_any_other_is_of_the_pieces_own() {
            let mut app = app();
            let look = Appearance::parse(
                r#"
games = ["t-table"]

[pieces.die]
model = "models/die.glb"
stands = "fitted"

[seats.white]
parts = { pips = "gilt" }

[materials.gilt]
tint = [1.0, 0.8, 0.4]
metallic = 1.0
"#,
            )
            .unwrap();
            assert!(look.problems().is_empty(), "{:?}", look.problems());
            app.insert_resource(Appearances(vec![look]));
            let cells: &[(&str, &[(&str, &str)])] =
                &[("a1", &[("die", "white")]), ("c3", &[("die", "black")])];
            app.world_mut().resource_mut::<WatchStatus>().table =
                Some(grid_table("t-table", cells));
            app.update();
            app.update();
            let shown = drawn(&mut app);
            let (white, black) = (&shown[&("a1".into(), 0)], &shown[&("c3".into(), 0)]);
            let part = |piece: Entity| {
                let children = &app.world().get::<Parts>(piece).expect("dressed").0;
                assert_eq!(children.len(), 1);
                app.world()
                    .get::<MeshMaterial3d<StandardMaterial>>(children[0])
                    .unwrap()
                    .0
                    .clone()
            };
            let (white_part, black_part) = (part(white.4), part(black.4));
            assert_ne!(white_part, white.3, "the seat's own for the part");
            let materials = app.world().resource::<Assets<StandardMaterial>>();
            let gilt = materials.get(&white_part).unwrap();
            assert_eq!(gilt.metallic, 1.0);
            assert_eq!(gilt.base_color.alpha(), 1.0);
            assert_eq!(black_part, black.3, "nothing said: as the piece itself");
        }

        #[test]
        fn a_part_a_seat_gives_a_material_is_that_seats_on_a_piece_of_a_material_of_its_own() {
            let mut app = app();
            let look = Appearance::parse(
                r#"
games = ["t-table"]

[pieces.die]
model = "models/die.glb"
stands = "fitted"
material = "bone"

[seats.white]
parts = { pips = "gilt" }

[seats.black]
parts = { pips = "jet" }

[materials.bone]
tint = [0.9, 0.88, 0.8]

[materials.gilt]
tint = [1.0, 0.8, 0.4]

[materials.jet]
tint = [0.05, 0.05, 0.06]
"#,
            )
            .unwrap();
            assert!(look.problems().is_empty(), "{:?}", look.problems());
            app.insert_resource(Appearances(vec![look]));
            let cells: &[(&str, &[(&str, &str)])] =
                &[("a1", &[("die", "white")]), ("c3", &[("die", "black")])];
            app.world_mut().resource_mut::<WatchStatus>().table =
                Some(grid_table("t-table", cells));
            app.update();
            app.update();
            let shown = drawn(&mut app);
            let (white, black) = (&shown[&("a1".into(), 0)], &shown[&("c3".into(), 0)]);
            let part = |piece: Entity| {
                let children = &app.world().get::<Parts>(piece).expect("dressed").0;
                assert_eq!(children.len(), 1);
                app.world()
                    .get::<MeshMaterial3d<StandardMaterial>>(children[0])
                    .unwrap()
                    .0
                    .clone()
            };
            let materials = app.world().resource::<Assets<StandardMaterial>>();
            let paint =
                |m: &Handle<StandardMaterial>| materials.get(m).unwrap().base_color.to_srgba();
            // The piece itself is of its own material on both seats' pieces.
            for piece in [white, black] {
                let own = paint(&piece.3);
                assert!(
                    (own.red - 0.9).abs() < 0.01 && (own.blue - 0.8).abs() < 0.01,
                    "{own:?}"
                );
            }
            // Its part is each seat's.
            let (gilt, jet) = (paint(&part(white.4)), paint(&part(black.4)));
            assert!(
                (gilt.red - 1.0).abs() < 0.01 && (gilt.blue - 0.4).abs() < 0.01,
                "{gilt:?}"
            );
            assert!(jet.red < 0.1 && jet.blue < 0.1, "{jet:?}");
            // Wherever else a piece of it is drawn (the supply, a hand, the move being built),
            // in its color word's copy of its own material, solid or see-through, which the
            // part's dressing knows as that seat's.
            let mut kits = app.world_mut().query::<&Kit>();
            let kit = kits.single(app.world()).unwrap();
            let die = kit.piece("die");
            let materials = app.world().resource::<Assets<StandardMaterial>>();
            for (word, see_through) in [("white", false), ("black", false), ("white", true)] {
                let worn = if see_through {
                    kit.wears_see_through(die, word)
                } else {
                    kit.wears(die, word)
                };
                let seat = kit.dress.get(&worn.id());
                assert_eq!(seat, Some(&(word.to_string(), see_through)));
                let made = materials.get(&die.parts[0].material(&worn, seat)).unwrap();
                let alpha = made.base_color.alpha();
                assert_eq!(alpha < 1.0, see_through, "{word}: {alpha}");
                let red = made.base_color.to_srgba().red;
                assert_eq!(red > 0.5, word == "white", "{word}: {red}");
            }
            // A color word whose look gives its parts nothing wears the piece's own, as before.
            assert_eq!(kit.wears(die, "green"), die.material.clone().unwrap());
        }

        #[test]
        fn a_table_is_built_framed_and_follows_the_moves() {
            let mut app = app();
            app.world_mut().resource_mut::<WatchStatus>().table = Some(table());
            app.update();
            let built: Vec<BoardBuilt> = app
                .world_mut()
                .resource_mut::<Messages<BoardBuilt>>()
                .drain()
                .collect();
            assert_eq!(built.len(), 1, "the camera is told about the new board");
            assert_eq!(
                pieces(&mut app),
                [("a1".to_string(), false)],
                "the position as it was, not dropping"
            );

            let mut watch = app.world_mut().resource_mut::<WatchStatus>();
            let t = watch.table.as_mut().unwrap();
            t.apply(&Event::Move {
                by: None,
                impulse: 0,
                made_for: false,
                played: Default::default(),
                seq: 2,
                state: state(2, &["a1", "b2"]),
            });
            app.update();
            assert_eq!(
                pieces(&mut app),
                [("a1".to_string(), false), ("b2".to_string(), true)],
                "only the new stone drops in"
            );
            assert!(
                app.world_mut()
                    .resource_mut::<Messages<BoardBuilt>>()
                    .drain()
                    .next()
                    .is_none(),
                "the same board is not built again"
            );

            app.world_mut().resource_mut::<WatchStatus>().table = None;
            app.update();
            assert!(pieces(&mut app).is_empty(), "the board goes with the game");
            let mut roots = app.world_mut().query::<&BoardRoot>();
            assert_eq!(roots.iter(app.world()).count(), 0);
        }

        /// A made-up game of rings and discs on a grid's points, played by white: a move of
        /// a ring leaves a disc where it stood, and each seat's rings removed are its score,
        /// kept on dots, three wanted.
        fn with_rings_look(cells: &[(&str, &[(&str, &str)])]) -> App {
            let mut app = app();
            let look = Appearance::parse(
                r#"
games = ["t-rings"]

[board]
on = "points"
margin = 2.0

[pieces.ring]
model = "models/ring.glb"
stands = "upright"
leaves = "disc"

[pieces.disc]
model = "models/disc.glb"
stands = "upright"
sides = { light = "light", dark = "dark" }
up = { black = "dark", white = "light" }

[materials.light]
tint = [0.9, 0.88, 0.82]

[materials.dark]
tint = [0.05, 0.05, 0.05]

[score]
counter = "rings"
piece = "ring"
"#,
            )
            .unwrap();
            assert!(look.problems().is_empty(), "{:?}", look.problems());
            app.insert_resource(Appearances(vec![look]));
            let mut table = grid_table("t-rings", cells);
            table.game.seats = vec![crate::net::api::GameSeat {
                seat: 1,
                color: "white".into(),
                name: "Ana".into(),
                bot: String::new(),
                yours: true,
            }];
            table.state.state.ext = rings_removed(0, 0);
            app.world_mut().resource_mut::<WatchStatus>().table = Some(table);
            app.update();
            app
        }

        /// The view's count of each seat's rings removed.
        fn rings_removed(white: u32, black: u32) -> serde_json::Value {
            let seat =
                |n: u32| serde_json::json!({"counters": [{"id": "rings", "value": n, "max": 3}]});
            serde_json::json!({"view": {"seats": {"1": seat(white), "2": seat(black)}}})
        }

        #[test]
        fn the_rings_a_seat_removes_go_on_the_dots_at_its_right_hand() {
            let mut app = with_rings_look(&[
                ("a1", &[("ring", "white")]),
                ("b2", &[("disc", "white")]),
                ("c3", &[("ring", "black")]),
            ]);
            let mut names = app.world_mut().query::<&Name>();
            assert!(
                names
                    .iter(app.world())
                    .any(|n| n.as_str() == "Score's dots")
            );
            assert!(in_trays(&mut app).is_empty());
            // White removes its ring on a1 (with a row, gone with it): its count is one.
            let mut watch = app.world_mut().resource_mut::<WatchStatus>();
            let mut after = stacks(2, &[("c3", &[("ring", "black")])]);
            after.state.ext = rings_removed(1, 0);
            watch.table.as_mut().unwrap().apply(&Event::Move {
                by: None,
                impulse: 0,
                made_for: false,
                played: Default::default(),
                seq: 2,
                state: after,
            });
            app.update();
            let held = in_trays(&mut app);
            assert_eq!(held.len(), 1, "the ring, not the disc: {held:?}");
            let (at, name, rest) = &held[0];
            assert_eq!((at.seat, at.index), (0, 0));
            assert!(name.starts_with("ring"), "{name}");
            // At the right hand of white (who sits at +z), beyond the points, on the board's
            // margin: the first dot, the nearest white.
            let layout = Layout::new(&grid_table("t-rings", &[]).info.board.positions);
            let right = layout
                .centres
                .values()
                .map(|c| c.x)
                .fold(f32::MIN, f32::max);
            let p = rest.translation;
            assert!(p.x > right + layout.pitch && p.z > 0.0, "{p}");
            assert!(
                p.y >= BOARD_HEIGHT - 1e-4,
                "on the board, not the table: {p}"
            );
            // It lands on its dot cheered, as a win is.
            let mut q = app.world_mut().query_filtered::<&Route, With<InTray>>();
            assert_eq!(q.single(app.world()).unwrap().lands, Some(Cue::Win));
        }

        #[test]
        fn a_ring_is_lifted_over_its_space_and_leaves_its_disc_where_it_stood() {
            let mut app =
                with_rings_look(&[("a1", &[("ring", "white")]), ("c3", &[("ring", "black")])]);
            let step = |to: &str| {
                let mut o = option(&[("pos", "a1"), ("pos", to)], Some("a1"));
                o.to = Some(to.into());
                o
            };
            app.world_mut().resource_mut::<WatchStatus>().turn =
                Some(tak_turn(vec![step("a3"), step("b1")]));
            app.update();
            // Before the ring is picked up nothing is held (no bowl of discs to wait over), and
            // nothing is under the pointer.
            let mut q = app.world_mut().query::<&FromBowl>();
            assert_eq!(q.iter(app.world()).count(), 0, "no disc held");
            let mut q = app.world_mut().query_filtered::<(), With<Held>>();
            assert_eq!(q.iter(app.world()).count(), 0);
            // Over the ring it may move, the disc it would leave, see-through in the ring; over
            // the other seat's, none.
            let ghosts = |app: &mut App| {
                let mut q = app.world_mut().query_filtered::<&Name, With<Ghost>>();
                q.iter(app.world())
                    .map(|n| n.to_string())
                    .collect::<Vec<_>>()
            };
            app.world_mut().resource_mut::<Hovering>().0 = Some("a1".into());
            app.update();
            assert_eq!(ghosts(&mut app), ["disc to leave on a1"]);
            app.world_mut().resource_mut::<Hovering>().0 = Some("c3".into());
            app.update();
            assert!(ghosts(&mut app).is_empty());
            app.world_mut().resource_mut::<Hovering>().0 = None;
            // The ring picked up: the disc is put where it stood, the ring lifted over it.
            let mut watch = app.world_mut().resource_mut::<WatchStatus>();
            watch.turn.as_mut().unwrap().gesture(&Gesture::pos("a1"));
            app.update();
            let mut q = app.world_mut().query::<(&FromBowl, &Carry, Has<Held>)>();
            let (left, carry, held) = q.single(app.world()).unwrap();
            assert_eq!(
                (left.piece.as_str(), left.cell.as_deref()),
                ("disc", Some("a1"))
            );
            assert!(matches!(carry, Carry::Put(_)) && !held);
            let mut q = app
                .world_mut()
                .query::<(&PieceAt, Option<&Carry>, Has<Held>)>();
            let (ring, carry, held) = q
                .iter(app.world())
                .find(|(at, ..)| at.cell == "a1")
                .expect("the ring");
            assert_eq!(ring.piece.piece, "ring");
            assert!(
                matches!(carry, Some(Carry::Held { .. })) && !held,
                "over a1"
            );
            // Put down on a3: carried there, the disc staying on a1.
            let mut watch = app.world_mut().resource_mut::<WatchStatus>();
            let outcome = watch.turn.as_mut().unwrap().gesture(&Gesture::pos("a3"));
            assert_eq!(outcome, crate::play::Outcome::Ask);
            app.update();
            let mut q = app.world_mut().query::<(&PieceAt, &Carry, Has<Held>)>();
            let (_, carry, held) = q
                .iter(app.world())
                .find(|(at, ..)| at.piece.piece == "ring" && at.cell == "a1")
                .expect("the ring");
            assert!(matches!(carry, Carry::Put(to) if to.translation.distance(
                Layout::new(&grid_table("t-rings", &[]).info.board.positions).centres["a3"]
                    .with_y(to.translation.y)
            ) < 1e-5));
            assert!(!held);
            let mut q = app.world_mut().query::<&FromBowl>();
            assert_eq!(q.single(app.world()).unwrap().cell.as_deref(), Some("a1"));
            // Back to the start: nothing left on a1, and nothing held.
            let mut watch = app.world_mut().resource_mut::<WatchStatus>();
            let turn = watch.turn.as_mut().unwrap();
            turn.back();
            turn.back();
            app.update();
            let mut q = app.world_mut().query::<&FromBowl>();
            assert_eq!(q.iter(app.world()).count(), 0);
        }

        #[test]
        fn the_line_pointed_at_is_lit_whole_and_only_it() {
            let discs: Vec<(String, [(&str, &str); 1])> = ["a1", "a2", "a3", "b1", "b2", "b3"]
                .iter()
                .map(|c| (c.to_string(), [("disc", "white")]))
                .collect();
            let cells: Vec<(&str, &[(&str, &str)])> =
                discs.iter().map(|(c, d)| (c.as_str(), &d[..])).collect();
            let mut app = with_rings_look(&cells);
            let line = |col: &str| crate::net::api::LegalSelection {
                notation: format!("row:{col}1-{col}3"),
                captures: (1..=3).map(|i| format!("{col}{i}")).collect(),
                ..option(
                    &[("pos", &format!("{col}1")), ("pos", &format!("{col}3"))],
                    None,
                )
            };
            app.world_mut().resource_mut::<WatchStatus>().turn =
                Some(tak_turn(vec![line("a"), line("b")]));
            app.update();
            let lit = |app: &mut App| {
                let mut q = app.world_mut().query_filtered::<&Cell, With<Lit>>();
                let mut out: Vec<String> = q.iter(app.world()).map(|c| c.id.clone()).collect();
                out.sort();
                out
            };
            assert!(lit(&mut app).is_empty(), "nothing pointed at, nothing lit");
            let centre =
                Layout::new(&grid_table("t-rings", &[]).info.board.positions).centres["b2"]
                    .with_y(BOARD_HEIGHT);
            app.world_mut().resource_mut::<Hovering>().0 = Some("b2".into());
            app.world_mut().resource_mut::<PointerOnBoard>().0 = Some((centre, centre + Vec3::Y));
            app.update();
            app.update();
            assert_eq!(
                app.world()
                    .resource::<LineAim>()
                    .0
                    .as_ref()
                    .map(|o| o.notation.as_str()),
                Some("row:b1-b3")
            );
            assert_eq!(lit(&mut app), ["b1", "b2", "b3"]);
            // Over a disc no line takes, nothing.
            app.world_mut().resource_mut::<Hovering>().0 = Some("c2".into());
            app.update();
            app.update();
            assert_eq!(app.world().resource::<LineAim>().0, None);
            assert!(lit(&mut app).is_empty());
        }

        #[test]
        fn a_disc_the_move_being_built_turns_over_is_shown_turned_until_it_is_taken_back() {
            let mut app = with_rings_look(&[
                ("a1", &[("ring", "white")]),
                ("a2", &[("disc", "black")]),
                ("c3", &[("ring", "black")]),
            ]);
            let mut jump = option(&[("pos", "a1"), ("pos", "a3")], Some("a1"));
            jump.to = Some("a3".into());
            let mut turn = tak_turn(vec![jump]);
            turn.gesture(&Gesture::pos("a1"));
            assert_eq!(turn.gesture(&Gesture::pos("a3")), crate::play::Outcome::Ask);
            // The server's preview: the disc jumped is white's now.
            let mut preview = stacks(
                2,
                &[
                    ("a1", &[("disc", "white")]),
                    ("a2", &[("disc", "white")]),
                    ("a3", &[("ring", "white")]),
                    ("c3", &[("ring", "black")]),
                ],
            )
            .state;
            preview.ext = rings_removed(0, 0);
            turn.answered(crate::net::api::Selections {
                seat: 1,
                ply: 4,
                made: vec!["m".into()],
                options: vec![],
                complete: true,
                may_end: false,
                state: Some(preview),
            });
            app.world_mut().resource_mut::<WatchStatus>().turn = Some(turn);
            app.update();
            let color_at = |app: &mut App, cell: &str| {
                let mut q = app.world_mut().query::<(&PieceAt, Has<Flipping>)>();
                q.iter(app.world())
                    .find(|(at, _)| at.cell == cell)
                    .map(|(at, flipping)| (at.piece.color.clone(), flipping))
                    .unwrap()
            };
            assert_eq!(
                color_at(&mut app, "a2"),
                ("white".into(), true),
                "turned over"
            );
            assert_eq!(color_at(&mut app, "c3").0, "black", "the rest as they are");
            // Taken back: turned back.
            let mut watch = app.world_mut().resource_mut::<WatchStatus>();
            watch.turn.as_mut().unwrap().back();
            app.update();
            assert_eq!(color_at(&mut app, "a2"), ("black".into(), true));
        }

        #[test]
        fn a_disc_turned_over_and_then_taken_stays_turned_and_is_hidden() {
            let mut app = with_rings_look(&[
                ("a1", &[("ring", "white")]),
                ("a2", &[("disc", "black")]),
                ("c3", &[("ring", "black")]),
            ]);
            let mut jump = option(&[("pos", "a1"), ("pos", "a3")], Some("a1"));
            jump.to = Some("a3".into());
            let mut turn = tak_turn(vec![jump]);
            turn.gesture(&Gesture::pos("a1"));
            turn.gesture(&Gesture::pos("a3"));
            let preview = |cells: &[(&str, &[(&str, &str)])]| {
                let mut p = stacks(2, cells).state;
                p.ext = rings_removed(0, 0);
                p
            };
            // The jump turns a2 white, and the move goes on: the line a2 is in is removed.
            let mut line = option(&[("pos", "a2")], None);
            line.captures = vec!["a2".into()];
            let answer = |made: &[&str], options, complete, state| crate::net::api::Selections {
                seat: 1,
                ply: 4,
                made: made.iter().map(|m| m.to_string()).collect(),
                options,
                complete,
                may_end: false,
                state,
            };
            turn.answered(answer(
                &["m"],
                vec![line],
                false,
                Some(preview(&[
                    ("a1", &[("disc", "white")]),
                    ("a2", &[("disc", "white")]),
                    ("a3", &[("ring", "white")]),
                ])),
            ));
            app.world_mut().resource_mut::<WatchStatus>().turn = Some(turn);
            app.update();
            let mut watch = app.world_mut().resource_mut::<WatchStatus>();
            let turn = watch.turn.as_mut().unwrap();
            assert_eq!(turn.gesture(&Gesture::pos("a2")), crate::play::Outcome::Ask);
            app.update();
            // The move is whole: the server previews nothing more. The disc on a2 is still
            // white, as the last preview to have it had it, and hidden, as it goes.
            let mut watch = app.world_mut().resource_mut::<WatchStatus>();
            let turn = watch.turn.as_mut().unwrap();
            turn.answered(answer(&["m", "m"], vec![], true, None));
            app.update();
            app.update();
            let mut q = app
                .world_mut()
                .query::<(&PieceAt, Option<&Visibility>, Has<Taken>)>();
            let (at, vis, taken) = q
                .iter(app.world())
                .find(|(at, ..)| at.cell == "a2")
                .unwrap();
            assert_eq!(at.piece.color, "white");
            assert!(taken);
            assert_eq!(vis, Some(&Visibility::Hidden));
        }

        /// A whole move whose last selection removes a piece it does not capture (a line the
        /// end of the impulse takes off, bingle#447): from the position after it that the server
        /// sends (API 1.37), the piece is hidden as a captured one is, until *Play*; back, it is
        /// seen again. With no such position it stays, as before.
        #[test]
        fn a_piece_the_whole_move_removes_is_hidden_before_play() {
            for sent in [true, false] {
                let mut app = with_rings_look(&[
                    ("a1", &[("ring", "white")]),
                    ("a2", &[("disc", "black")]),
                    ("c3", &[("ring", "black")]),
                ]);
                let mut jump = option(&[("pos", "a1"), ("pos", "a3")], Some("a1"));
                jump.to = Some("a3".into());
                let mut turn = tak_turn(vec![jump]);
                turn.gesture(&Gesture::pos("a1"));
                assert_eq!(turn.gesture(&Gesture::pos("a3")), crate::play::Outcome::Ask);
                let mut after = stacks(
                    2,
                    &[
                        ("a1", &[("disc", "white")]),
                        ("a3", &[("ring", "white")]),
                        ("c3", &[("ring", "black")]),
                    ],
                )
                .state;
                after.ext = rings_removed(0, 0);
                turn.answered(crate::net::api::Selections {
                    seat: 1,
                    ply: 4,
                    made: vec!["m".into()],
                    options: vec![],
                    complete: true,
                    may_end: false,
                    state: sent.then_some(after),
                });
                app.world_mut().resource_mut::<WatchStatus>().turn = Some(turn);
                app.update();
                app.update();
                let hidden = |app: &mut App, cell: &str| {
                    let mut q = app
                        .world_mut()
                        .query::<(&PieceAt, Option<&Visibility>, Has<Taken>)>();
                    let (_, vis, taken) = q
                        .iter(app.world())
                        .find(|(at, ..)| at.cell == cell)
                        .unwrap();
                    taken && vis == Some(&Visibility::Hidden)
                };
                assert_eq!(hidden(&mut app, "a2"), sent, "sent: {sent}");
                assert!(!hidden(&mut app, "c3"), "what stays is drawn");
                if sent {
                    let mut watch = app.world_mut().resource_mut::<WatchStatus>();
                    assert!(watch.turn.as_mut().unwrap().back());
                    app.update();
                    assert!(!hidden(&mut app, "a2"), "taken back");
                }
            }
        }
    }

    fn hex3_with_goals() -> GameInfo {
        let regions = [
            ("top", ["a1", "b1", "c1"]),
            ("bottom", ["a3", "b3", "c3"]),
            ("left", ["a1", "a2", "a3"]),
            ("right", ["c1", "c2", "c3"]),
        ];
        let goal = |seat, a: &str, b: &str| Goal {
            kind: "connect".into(),
            seat: Some(seat),
            regions: vec![vec![a.into(), b.into()]],
            of: vec![],
        };
        GameInfo {
            id: "g".into(),
            name: "A game".into(),
            seats: vec![],
            board: Board {
                kind: "hex".into(),
                positions: hex3(),
                boards: vec![],
                regions: regions
                    .iter()
                    .map(|(n, cells)| (n.to_string(), cells.map(String::from).to_vec()))
                    .collect(),
            },
            actions: vec![],
            goals: vec![goal(1, "top", "bottom"), goal(2, "left", "right")],
            pieces: vec![],
            counters: vec![],
            opening: None,
            reserves: Default::default(),
            cards: None,
            engine: String::new(),
            clients: Vec::new(),
            endings: Default::default(),
            start: None,
            preview: Default::default(),
            sample_view: None,
            display: None,
        }
    }

    #[test]
    fn each_edge_of_a_hex_board_is_marked_once_in_its_seats_color() {
        let info = hex3_with_goals();
        let layout = Layout::new(&info.board.positions);
        let strips = goal_strips(&info, &layout, CellShape::Hexagon);
        let of = |region: &str| -> Vec<&GoalStrip> {
            strips.iter().filter(|s| s.region == region).collect()
        };
        // Two sides of each cell face off the board, and every one is marked once. The side
        // between two edges at each obtuse corner goes to the first edge by name: bottom rather
        // than left, right rather than top.
        assert_eq!(strips.len(), 22);
        assert_eq!(of("top").len(), 5);
        assert_eq!(of("bottom").len(), 6);
        assert_eq!(of("left").len(), 5);
        assert_eq!(of("right").len(), 6);
        for (i, a) in strips.iter().enumerate() {
            for b in &strips[i + 1..] {
                assert!(a.centre.distance(b.centre) > 1e-5, "a side twice: {a:?}");
            }
        }
        assert!(
            of("top")
                .iter()
                .all(|s| s.normal.y < 0.0 && s.seat == Some(1))
        );
        assert!(
            of("bottom")
                .iter()
                .all(|s| s.normal.y > 0.0 && s.seat == Some(1))
        );
        assert!(
            of("left")
                .iter()
                .all(|s| s.normal.x < 0.0 && s.seat == Some(2))
        );
        assert!(
            of("right")
                .iter()
                .all(|s| s.normal.x > 0.0 && s.seat == Some(2))
        );
        // Outside the cells, just beyond their sides.
        let a1 = layout.centres["a1"];
        let top_of_a1 = strips
            .iter()
            .find(|s| s.region == "top" && s.centre.distance(a1) < PITCH)
            .unwrap();
        let out = top_of_a1.centre.distance(a1);
        assert!(out > PITCH / 2.0 && out < PITCH * 0.7, "{out}");
    }

    #[test]
    fn the_slabs_edges_go_to_the_goals_they_run_along() {
        let info = hex3_with_goals();
        let layout = Layout::new(&info.board.positions);
        let strips = goal_strips(&info, &layout, CellShape::Hexagon);
        let centres: Vec<Vec2> = layout
            .centres
            .values()
            .map(|c| Vec2::new(c.x, c.z))
            .collect();
        let corners = slab::cell_corners(CellShape::Hexagon, layout.pitch);
        let points: Vec<Vec2> = centres
            .iter()
            .flat_map(|c| corners.iter().map(move |k| *c + *k))
            .collect();
        let outline = slab::grown(&slab::hull(&points), layout.pitch * MARGIN, 6);
        let owners: Vec<_> = (0..outline.len())
            .map(|i| rim_owner(&outline, i, &strips))
            .collect();
        // Along the far edge (facing -Z), seat 1's; along the left (facing left and a little
        // towards the player, as the rows shift right), seat 2's. Round a corner, the region it
        // faces more.
        let left = Vec2::new(-0.866_025_4, 0.5);
        for (i, owner) in owners.iter().enumerate() {
            let (a, n) = outline[i];
            if n.distance(Vec2::NEG_Y) < 0.05 {
                assert_eq!(*owner, Some(Some(1)), "far edge at {a}");
            }
            if n.distance(left) < 0.05 {
                assert_eq!(*owner, Some(Some(2)), "left edge at {a}");
            }
        }
        assert!(owners.iter().all(|o| o.is_some()), "{owners:?}");
    }

    #[test]
    fn a_square_board_has_one_strip_per_cell_along_each_edge() {
        let mut info = hex3_with_goals();
        info.board.kind = "grid".into();
        info.board.positions = (0..3)
            .flat_map(|y| {
                (0..3).map(move |x| {
                    let id = format!("{}{}", (b'a' + x as u8) as char, y + 1);
                    pos(&id, x as f32, y as f32)
                })
            })
            .collect();
        let layout = Layout::new(&info.board.positions);
        let strips = goal_strips(&info, &layout, CellShape::of(&info.board));
        for region in ["top", "bottom", "left", "right"] {
            assert_eq!(
                strips.iter().filter(|s| s.region == region).count(),
                3,
                "{region}"
            );
        }
        let top = strips.iter().find(|s| s.region == "top").unwrap();
        assert!((top.normal - Vec2::new(0.0, -1.0)).length() < 1e-4);
    }

    #[test]
    fn goals_this_client_does_not_know_or_shared_by_every_seat() {
        let mut info = hex3_with_goals();
        let layout = Layout::new(&info.board.positions);
        info.goals[0].kind = "surround".into();
        info.goals[1].seat = None;
        let strips = goal_strips(&info, &layout, CellShape::Hexagon);
        // The surround goal is not known; the other, every seat's, marks nothing.
        assert!(strips.is_empty(), "{strips:?}");
        info.goals.clear();
        assert!(goal_strips(&info, &layout, CellShape::Hexagon).is_empty());
    }

    #[test]
    fn an_empty_board_lays_out_nothing() {
        assert!(Layout::new(&[]).centres.is_empty());
    }

    /// A board of `files` (letters from `a`) and `ranks`, its files from layout x `from`, as one
    /// of a game's boards.
    fn files(from: usize, files: usize, ranks: usize) -> Vec<BoardPosition> {
        (0..files * ranks)
            .map(|i| {
                let (x, y) = (from + i % files, i / files);
                pos(
                    &format!("{}{}", (b'a' + x as u8) as char, ranks - y),
                    x as f32,
                    y as f32,
                )
            })
            .collect()
    }

    fn board_of(boards: &[&[BoardPosition]]) -> Board {
        Board {
            kind: "grid".into(),
            positions: boards.iter().flat_map(|b| b.iter().cloned()).collect(),
            boards: boards
                .iter()
                .map(|b| BoardPart {
                    positions: b.iter().map(|p| p.id.clone()).collect(),
                })
                .collect(),
            ..Default::default()
        }
    }

    #[test]
    fn a_position_has_its_twin_at_the_same_place_on_the_other_board() {
        // Alice chess's: board A files a to h, board B i to p, laid with no gap between.
        let board = board_of(&[&files(0, 8, 8), &files(8, 8, 8)]);
        assert_eq!(twin(&board, "e4", 1).as_deref(), Some("m4"));
        assert_eq!(twin(&board, "m4", 0).as_deref(), Some("e4"));
        assert_eq!(twin(&board, "a8", 1).as_deref(), Some("i8"));
        assert_eq!(
            twin(&board, "e4", 0).as_deref(),
            Some("e4"),
            "its own board's"
        );
        assert_eq!(twin(&board, "e4", 2), None, "no such board");
        assert_eq!(twin(&board, "z9", 1), None);
    }

    #[test]
    fn a_piece_new_on_one_board_passed_from_its_twin_where_its_color_left_another() {
        let board = board_of(&[&files(0, 8, 8), &files(8, 8, 8)]);
        // A white knight g1 to f3 on board A, which passes to n3 on board B.
        let left = [("g1", "white")];
        assert_eq!(
            passes_from(&board, "n3", "white", &left).as_deref(),
            Some("f3")
        );
        // Castling: the king and the rook each from their own square.
        let left = [("e1", "white"), ("h1", "white")];
        assert_eq!(
            passes_from(&board, "o1", "white", &left).as_deref(),
            Some("g1")
        );
        assert_eq!(
            passes_from(&board, "n1", "white", &left).as_deref(),
            Some("f1")
        );
        // Not when only the other seat's piece left (one captured), nor from its own board.
        assert_eq!(passes_from(&board, "n3", "white", &[("f3", "black")]), None);
        assert_eq!(passes_from(&board, "n3", "white", &[("m1", "white")]), None);
        // A game on one board has no other.
        let one = Board {
            boards: vec![],
            ..board.clone()
        };
        assert_eq!(passes_from(&one, "n3", "white", &[("g1", "white")]), None);
    }

    #[test]
    fn boards_side_by_side_are_laid_apart_each_as_large_as_one_alone() {
        // Two boards of 12 files: together 24 would be made smaller to fit, each alone is not.
        let (a, b) = (files(0, 12, 8), files(12, 12, 8));
        let layout = Layout::of(&board_of(&[&a, &b]), None);
        assert_eq!(layout.pitch, Layout::new(&a).pitch);
        assert!(layout.pitch > Layout::new(&[a.clone(), b.clone()].concat()).pitch);
        assert_eq!(layout.parts.len(), 2);
        assert_eq!(layout.parts[1].len(), 96);
        let gap = layout.centres["m1"].x - layout.centres["l1"].x;
        assert!(
            (gap - (1.0 + BOARDS_APART) * layout.pitch).abs() < 1e-5,
            "{gap}"
        );
        // Centred on the origin, the space between them too.
        assert!((layout.centres["a1"].x + layout.centres["x1"].x).abs() < 1e-5);
        let width = (24.0 + BOARDS_APART) * layout.pitch;
        assert!((layout.size.x - width).abs() < 1e-5, "{}", layout.size.x);

        // One board, or none listed, is laid out as its positions are.
        let one = Layout::of(
            &Board {
                boards: vec![],
                ..board_of(&[&a, &b])
            },
            None,
        );
        assert_eq!(one, Layout::new(&[a.clone(), b.clone()].concat()));
        assert_eq!(one.parts.len(), 1);
    }

    #[test]
    fn a_position_on_no_board_listed_is_a_board_of_its_own() {
        let (a, b) = (files(0, 2, 2), files(2, 2, 2));
        let mut board = board_of(&[&a, &b]);
        board.positions.push(pos("z9", 9.0, 0.0));
        let parts = parts(&board);
        assert_eq!(parts.len(), 3);
        assert_eq!(
            parts[2].iter().map(|p| p.id.as_str()).collect::<Vec<_>>(),
            ["z9"]
        );
    }

    #[test]
    fn the_cell_shape_comes_from_the_board_kind() {
        let board = |kind: &str| Board {
            kind: kind.into(),
            positions: vec![],
            boards: vec![],
            regions: Default::default(),
        };
        assert_eq!(CellShape::of(&board("hex")), CellShape::Hexagon);
        assert_eq!(CellShape::of(&board("grid")), CellShape::Square);
        assert_eq!(CellShape::of(&board("explicit")), CellShape::Spot);
        assert_eq!(CellShape::of(&board("something-new")), CellShape::Spot);
    }

    #[test]
    fn the_lines_round_the_outside_are_as_thick_as_those_between_cells() {
        let pitch = PITCH;
        for shape in [CellShape::Square, CellShape::Hexagon] {
            // How far a cell's corners reach from its middle along x, at a scale.
            let reach = |scale: f32| {
                slab::cell_corners(shape, pitch * scale)
                    .iter()
                    .fold(0.0f32, |m, c| m.max(c.x))
            };
            // Across a flat side, along x for both (a hexagon's points are to the far and near
            // sides): neighbours there are a pitch apart.
            assert!((reach(1.0) - pitch / 2.0).abs() < 1e-7);
            let between = pitch - 2.0 * reach(CELL_SCALE);
            let outside = reach(LINE_SCALE) - reach(CELL_SCALE);
            assert!(
                (between - outside).abs() < 1e-7,
                "{shape:?}: {between} {outside}"
            );
            assert!(between > 0.0);
        }
    }

    #[test]
    fn a_hexagon_cell_touches_its_neighbours_across_flat_sides() {
        let mesh = CellShape::Hexagon.mesh(1.0, 1.0, 0.1);
        let Some(bevy::mesh::VertexAttributeValues::Float32x3(points)) =
            mesh.attribute(Mesh::ATTRIBUTE_POSITION)
        else {
            panic!("the mesh has positions");
        };
        let (lo, hi) = points.iter().map(|p| Vec3::from_array(*p)).fold(
            (Vec3::splat(f32::INFINITY), Vec3::splat(f32::NEG_INFINITY)),
            |(lo, hi), p| (lo.min(p), hi.max(p)),
        );
        let size = hi - lo;
        assert!(
            (size.x - 1.0).abs() < 1e-4,
            "flat sides one pitch apart: {size}"
        );
        assert!(
            (size.z - 2.0 / 3f32.sqrt()).abs() < 1e-4,
            "points far and near: {size}"
        );
        assert!(lo.y.abs() < 1e-5 && (hi.y - 0.1).abs() < 1e-5);
    }
}

#[cfg(test)]
mod warm_tests {
    use super::*;
    use crate::net::Target;

    fn app() -> App {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default(), WarmBoardsPlugin))
            .init_asset::<Mesh>()
            .init_asset::<StandardMaterial>()
            .init_asset::<Image>()
            .insert_resource(Appearances::built_in())
            .init_resource::<BoardWood>()
            .init_resource::<Toons>()
            .init_resource::<Rigs>()
            .init_resource::<Outlines>()
            .init_resource::<WatchStatus>();
        app
    }

    /// A camera lit by a sky whose maps have loaded.
    fn sky(app: &mut App) {
        let mut images = app.world_mut().resource_mut::<Assets<Image>>();
        let (diffuse_map, specular_map) =
            (images.add(Image::default()), images.add(Image::default()));
        app.world_mut().spawn((
            Camera3d::default(),
            EnvironmentMapLight {
                diffuse_map,
                specular_map,
                ..default()
            },
        ));
    }

    fn warm(app: &mut App) -> Vec<(Handle<Mesh>, StandardMaterial)> {
        let world = app.world_mut();
        let mut parts = world.query::<(&Mesh3d, &MeshMaterial3d<StandardMaterial>, &ChildOf)>();
        let mut wholes = world.query::<(Entity, &Warm, &Transform)>();
        let wholes: Vec<Entity> = wholes
            .iter(world)
            .filter(|(_, w, t)| **w == Warm::Boards && t.scale.max_element() < 1.0e-3)
            .map(|(e, ..)| e)
            .collect();
        let materials = world.resource::<Assets<StandardMaterial>>();
        parts
            .iter(world)
            .filter(|(.., parent)| wholes.contains(&parent.parent()))
            .map(|(mesh, material, _)| {
                (mesh.0.clone(), materials.get(&material.0).unwrap().clone())
            })
            .collect()
    }

    #[test]
    fn a_warm_board_is_made_of_a_boards_own_wood_and_pieces_between_games() {
        let mut app = app();
        app.world_mut().resource_mut::<WatchStatus>().target = Some(Target::Room("AB12CD".into()));
        app.update();
        app.update();
        assert!(warm(&mut app).is_empty(), "not while a game is open");

        app.world_mut().resource_mut::<WatchStatus>().target = None;
        app.update();
        app.update();
        assert!(warm(&mut app).is_empty(), "not before the sky's light");

        sky(&mut app);
        app.update();
        app.update();
        let found = warm(&mut app);
        // The board's wood, on a mesh with the second set of coordinates its relief is read
        // from: a pipeline of its own, which a stone's mesh would not have warmed.
        let meshes = app.world().resource::<Assets<Mesh>>();
        assert!(found.iter().any(|(mesh, m)| {
            m.normal_map_channel == bevy::mesh::UvChannel::Uv1
                && meshes
                    .get(mesh)
                    .is_some_and(|mesh| mesh.attribute(Mesh::ATTRIBUTE_UV_1).is_some())
        }));
        // And no mesh of one is without them: the pipeline's shader would not parse.
        for (mesh, m) in &found {
            if m.normal_map_channel != bevy::mesh::UvChannel::Uv1 {
                continue;
            }
            let Some(mesh) = meshes.get(mesh) else {
                continue; // a model, loaded from a file a test does not wait for
            };
            assert!(
                mesh.attribute(Mesh::ATTRIBUTE_UV_1).is_some(),
                "a mesh whose wood reads the second set of coordinates has none"
            );
        }
        // Pieces of more than one kind of material, but each kind once on each mesh.
        let kinds: Vec<_> = found
            .iter()
            .map(|(mesh, m)| (mesh.id(), bevy::pbr::StandardMaterialKey::from(m).bits()))
            .collect();
        assert!(kinds.len() > 2, "{}", kinds.len());
        assert!(
            kinds
                .iter()
                .enumerate()
                .all(|(i, k)| !kinds[..i].contains(k)),
            "each once"
        );
        assert!(found.iter().all(|(_, m)| m.alpha_mode == AlphaMode::Opaque));

        // Not again when the player opens a game and leaves it.
        let before = found.len();
        app.world_mut().resource_mut::<WatchStatus>().target = Some(Target::Room("AB12CD".into()));
        app.update();
        app.world_mut().resource_mut::<WatchStatus>().target = None;
        app.update();
        assert_eq!(warm(&mut app).len(), before);
    }
    /// A look's board of its own (a slab of stone, a picture) is warmed with
    /// the meshes it is drawn on: else it is black the moment the game opens, pieces and all
    /// over it, as long as the pipelines take.
    #[test]
    fn a_warm_board_is_made_of_what_each_look_makes_its_board_of() {
        let look = areas::MADE_UP.replace("on = \"areas\"", "on = \"areas\"\nmaterial = \"stone\"")
            + "\n[materials.stone]\ntint = [0.31, 0.32, 0.33]\n";
        let mut app = app();
        app.insert_resource(Appearances(vec![
            crate::appearance::Appearance::parse(&look).unwrap(),
        ]));
        sky(&mut app);
        app.update();
        app.update();
        let found = warm(&mut app);
        let meshes = app.world().resource::<Assets<Mesh>>();
        let tinted = |rgb: [f32; 3]| {
            let paint = Color::srgb(rgb[0], rgb[1], rgb[2]);
            found.iter().any(|(mesh, m)| {
                m.base_color == paint
                    && meshes
                        .get(mesh)
                        .is_some_and(|mesh| mesh.attribute(Mesh::ATTRIBUTE_UV_1).is_some())
            })
        };
        assert!(
            tinted([0.31, 0.32, 0.33]),
            "the slab of stone, on the slab's mesh"
        );
        // The picture, on the picture's own mesh: one quad, no second coordinates.
        assert!(found.iter().any(|(mesh, m)| {
            m.base_color_texture.is_some()
                && meshes.get(mesh).is_some_and(|mesh| {
                    mesh.count_vertices() == 4 && mesh.attribute(Mesh::ATTRIBUTE_UV_1).is_none()
                })
        }));
    }

    #[test]
    fn a_looks_board_materials_are_each_named_once() {
        let look = crate::appearance::Appearance::parse(
            r#"
format = 7
games = ["g"]
[board]
material = "stone"
squares = ["stone", "dark"]
border = "trim"
[board.regions]
keep = "dark"
[materials.stone]
tint = [0.3, 0.3, 0.3]
[materials.dark]
tint = [0.1, 0.1, 0.1]
[materials.trim]
tint = [0.9, 0.8, 0.2]
"#,
        )
        .unwrap();
        let tints: Vec<_> = board_materials(&look).iter().map(|m| m.tint).collect();
        assert_eq!(
            tints,
            [
                Some([0.3, 0.3, 0.3]),
                Some([0.1, 0.1, 0.1]),
                Some([0.9, 0.8, 0.2])
            ]
        );
        assert!(
            board_materials(&crate::appearance::Appearance::parse("games = [\"g\"]").unwrap())
                .is_empty()
        );
        let pictured = crate::appearance::Appearance::parse(areas::MADE_UP).unwrap();
        let plates: Vec<_> = board_materials(&pictured).iter().map(|m| m.tint).collect();
        assert_eq!(plates, [Some([0.2, 0.2, 0.25])], "an area's plate");
    }
}
