//! What each seat has, counted on the table beside its emblem, for a game whose look has
//! `[tallies]` (look format 23) and `[emblems]`. Nothing here names a game or says what is
//! counted: the look names counters of the view (`ext.view.seats.<seat>.counters`) and the
//! piece that stands for each, and the server says how many.
//!
//! - **A counter as a piece and a number**: the piece stands beside the emblem where the look
//!   puts it, and the counter's number is engraved in the board beside it, in the cut the
//!   board's coordinates are engraved with (`coordinates.rs`), read from the seat's side;
//!   where the look says, with a line round it in the seat's paint ([`Rim`]).
//! - **A counter as a pile**: that many of a piece lying in stacks side by side, each stack
//!   no more than the look says, the pieces of one a little askew ([`lies`]).
//! - **A pile whose pieces the seat may look at**: where the view lists what each is worth
//!   (to the seat that may know: [`worths`]), a click on the pile spreads them over the
//!   darkened window (`spread.rs`), each as the piece the look gives its worth; the pointer
//!   over one lifts it, and any click puts them back. **In a headset they come through the air instead**, with
//!   what they come to over them ([`Aloft`], `tokens_aloft.rs`).
//! - **Pieces turned face up**: where the view lists what those a seat has shown are worth
//!   (to everybody), they lie in the pile as their worths' pieces, before those face down
//!   ([`Heap`]), and anybody's click looks at them.
//!
//! Where things lie is said from the emblem's middle as its seat sees it, so every seat's are
//! laid alike. The board lays the pieces (`board.rs`, which knows them: a [`Tally`] for each
//! number, a [`Pile`] for each pile, a [`Token`] for each piece of one); [`figures`], [`lies`],
//! [`worths`], [`faces`] and [`within`] have no Bevy systems in them. A seat's own pile only
//! takes a click; the rest only show.

use std::collections::HashMap;
use std::f32::consts::TAU;

use bevy::camera::primitives::Aabb;
use bevy::mesh::MeshTag;
use bevy::picking::events::PointerClick;
use bevy::prelude::*;

use crate::appearance::{Appearances, StacksLook};
use crate::coordinates;
use crate::cursor::{Sense, Takes, Under};
use crate::flame::Burning;
use crate::net::WatchStatus;
use crate::net::api::Position;
use crate::spread::{self, Item, Open, Spread};
use crate::toon::Toons;

pub struct TalliesPlugin;

impl Plugin for TalliesPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Asked>()
            .init_resource::<Looked>()
            .init_resource::<Aloft>()
            .init_resource::<WatchStatus>()
            .add_systems(
                Update,
                (
                    count,
                    burn,
                    line,
                    follow.after(spread::Waited).before(spread::Draw),
                ),
            )
            .add_systems(Update, sense.in_set(Sense));
    }
}

/// What a piece looked at is labelled where some of its pile lie face up and others do not.
pub const FACE_DOWN: &str = "Face down";
pub const FACE_UP: &str = "Face up";

/// The tallies' name for their spread (`spread::Spread::who`).
pub const WHO: &str = "tallies";

/// How far apart two stacks of a pile are, against a piece's width.
pub const APART: f32 = 1.3;

/// How far a piece of a stack lies off the one under it, against its width, and how much it
/// is turned from it.
const ASKEW: f32 = 0.11;
const TURNED: f32 = 0.38;

/// A counter's number engraved beside its piece: whose, and which counter of the view. The
/// board puts it where the figures begin, lying on what they are cut into, as large as a
/// figure's cell and with the cut they are engraved with; `count` gives it its number's mesh.
#[derive(Component, Debug, Clone, PartialEq, Eq)]
pub struct Tally {
    pub seat: u32,
    pub counter: String,
}

/// The number a tally is engraved with now.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct Cut(pub u32);

/// A line round a tally's number, in its seat's paint made light, so that a dark cut reads
/// on a dark board: a child of the [`Tally`], lying just under its cut, drawn with the same mesh in the
/// glyphs' rims (`coordinates::rim_image`). The board lays it where the look says `rim`;
/// `line` gives it its material and `count` its number's mesh. A track's lit number has one
/// too (`track.rs`), brighter.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct Rim {
    pub paint: Color,
    /// How bright it is against its paint made light (`coordinates::rim`): 1 for a line as
    /// every number's, more for one that glows where the camera blooms.
    pub bright: f32,
}

/// A number's figures set as type is, from where they begin: each one's glyph of the
/// engraving atlas with the offset of its middle from the first one's left side, in cells
/// (`coordinates::lying` makes them one mesh). A number begins at the same place however
/// many figures it has.
pub fn figures(number: u32) -> Vec<(usize, f32)> {
    let (glyphs, width) = coordinates::words(&number.to_string());
    glyphs
        .into_iter()
        .map(|(glyph, at)| (glyph, at + width / 2.0))
        .collect()
}

/// A pile's place beside a seat's emblem: whose, and which of the look's piles. Its pieces
/// are its children.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct Pile {
    pub seat: u32,
    pub pile: usize,
}

/// A piece of a pile, by its place among the pile's stacks ([`lies`]), and whether a click on
/// it looks at the pile.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct Token {
    pub index: usize,
    pub looks: bool,
}

/// The pile the player has asked to look at: whose, and which of the look's.
#[derive(Resource, Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Asked(pub Option<(u32, usize)>);

/// The pile being looked at, as the board lays it on the spread's stage: the piece each of
/// its pieces is shown as, in the view's order. Empty while none is.
#[derive(Resource, Debug, Default, Clone, PartialEq, Eq)]
pub struct Looked(pub Vec<String>);

/// Whether a pile looked at is brought through the air (`tokens_aloft.rs`, which says so) and not spread over
/// the window; and then what is to be there.
#[derive(Resource, Debug, Default, Clone, PartialEq)]
pub struct Aloft {
    pub on: bool,
    /// Whether something else has the place they would come to: none are brought meanwhile.
    pub taken: bool,
    /// Whether the press that sent the last of them back is all the player has done since: the click it ends in
    /// asks for no pile, though it is on one.
    pub sent_back: bool,
    pub asked: Option<Brought>,
}

/// A pile brought through the air: whose, which of the look's, what comes of it, what that is worth together
/// and on which piece that is written, in the color word and the paint of the seat.
#[derive(Debug, Clone, PartialEq)]
pub struct Brought {
    pub seat: u32,
    pub pile: usize,
    pub tokens: Vec<InAir>,
    pub total: i64,
    pub total_on: String,
    pub color: String,
}

/// A piece of a pile in the air: its place among the pile's stacks ([`lies`]), the piece it lies there as, the
/// one it is looked at as, and its worth where that does not show it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InAir {
    pub index: usize,
    pub lies: String,
    pub piece: String,
    pub says: Option<i64>,
}

/// Where piece `index` of a pile lies from the pile's place, and how it is turned: in stacks
/// of `most` side by side towards +x, each piece `thick` over the one under it, a little off
/// it and turned from it, so a stack reads as so many pieces. For pieces `width` across.
pub fn lies(index: usize, most: usize, width: f32, thick: f32) -> (Vec3, f32) {
    let most = most.max(1);
    let (stack, layer) = (index / most, index % most);
    // Each layer off the stack's middle another way round, the first square on it.
    let way = layer as f32 * TAU * 0.382;
    let off = if layer == 0 { 0.0 } else { ASKEW * width };
    (
        Vec3::new(
            stack as f32 * width * APART + way.cos() * off,
            layer as f32 * thick,
            way.sin() * off,
        ),
        layer as f32 * TURNED,
    )
}

/// What each piece of seat `seat`'s pile is worth, where the view says so: as many numbers
/// as the seat has pieces, in the view's order. Empty where it does not (another seat's, to
/// this client), or says of more or fewer than there are.
pub fn worths(pile: &StacksLook, position: &Position, seat: u32) -> Vec<i64> {
    let Some(list) = &pile.values else {
        return Vec::new();
    };
    let values = position.view_seat_numbers(seat, list);
    let count = position.view_counter(seat, &pile.counter).unwrap_or(0) as usize;
    if values.len() == count {
        values
    } else {
        Vec::new()
    }
}

/// A seat's pile as the position has it: what each piece lying face up is worth (the view's
/// `shown` list, which everybody is told), how many lie face down (its counter), and what
/// each of those is worth where this client is told ([`worths`]), else nothing.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Heap {
    pub up: Vec<i64>,
    pub down: usize,
    pub known: Vec<i64>,
}

/// Seat `seat`'s pile of the look's, as the position has it.
pub fn heap(pile: &StacksLook, position: &Position, seat: u32) -> Heap {
    Heap {
        up: pile
            .shown
            .as_ref()
            .map_or_else(Vec::new, |list| position.view_seat_numbers(seat, list)),
        down: position
            .view_counter(seat, &pile.counter)
            .map_or(0, |n| n as usize),
        known: worths(pile, position, seat),
    }
}

impl Heap {
    /// Each piece as it lies: its place among the stacks ([`lies`]) and the piece it is. Those
    /// face up first, each as its worth's piece, then those face down in stacks of their own,
    /// so that none lies on a face.
    pub fn laid(&self, pile: &StacksLook) -> Vec<(usize, String)> {
        let first_down = self.first_down(pile);
        faces(pile, &self.up)
            .into_iter()
            .enumerate()
            .chain((0..self.down).map(|i| (first_down + i, pile.piece.clone())))
            .collect()
    }

    /// The place among the stacks of the first that lies face down.
    fn first_down(&self, pile: &StacksLook) -> usize {
        self.up.len().div_ceil(pile.stack()) * pile.stack()
    }

    /// What comes through the air as it is looked at there, and what that is worth together: those face down,
    /// which are the ones that still count for something, where this client is told; else those face up, which
    /// otherwise stay where everybody reads them.
    pub fn brought(&self, pile: &StacksLook) -> (Vec<InAir>, i64) {
        let down = !self.known.is_empty();
        let (worths, first) = if down {
            (&self.known, self.first_down(pile))
        } else {
            (&self.up, 0)
        };
        let tokens = (worths.iter().zip(faces(pile, worths)).enumerate())
            .map(|(i, (worth, piece))| InAir {
                index: first + i,
                lies: if down {
                    pile.piece.clone()
                } else {
                    piece.clone()
                },
                says: (piece == pile.piece).then_some(*worth),
                piece,
            })
            .collect();
        (tokens, worths.iter().sum())
    }

    /// What a look at it shows: what each piece is worth whose worth this client is told,
    /// those still face down first, which are the ones that still count for something. Empty
    /// where it is told of none: nothing to look at.
    pub fn seen(&self) -> Vec<i64> {
        self.known.iter().chain(&self.up).copied().collect()
    }

    /// What is said of the `i`th of those `seen`, where some lie face up and some do not:
    /// which of the two it is, in the look's words for one face up, where it has any.
    pub fn lies<'a>(&self, pile: &'a StacksLook, i: usize) -> Option<&'a str> {
        let mixed = !self.up.is_empty() && !self.known.is_empty();
        let up = i >= self.known.len();
        if up {
            pile.turned.as_deref().or(mixed.then_some(FACE_UP))
        } else {
            mixed.then_some(FACE_DOWN)
        }
    }

    /// The heading of a look at it: `label`, and what those face down are worth together, in
    /// the look's words for it (`{}` the number), where this client is told.
    pub fn heading(&self, pile: &StacksLook, label: &str) -> String {
        match &pile.sum {
            Some(words) if !self.known.is_empty() => {
                let sum: i64 = self.known.iter().sum();
                format!("{label} · {}", words.replace("{}", &sum.to_string()))
            }
            _ => label.to_string(),
        }
    }
}

/// The piece each of a pile's pieces is shown as when looked at or lying face up, by its
/// worth: the look's for that worth, or the piece as it lies face down.
pub fn faces(pile: &StacksLook, worths: &[i64]) -> Vec<String> {
    worths
        .iter()
        .map(|worth| {
            pile.faces
                .get(&worth.to_string())
                .unwrap_or(&pile.piece)
                .clone()
        })
        .collect()
}

/// Whether `point` is inside `outline`, a closed outline on the table (x, z): on the board,
/// for what lies beside an emblem.
pub fn within(outline: &[Vec2], point: Vec2) -> bool {
    let n = outline.len();
    let mut inside = false;
    for i in 0..n {
        let (a, b) = (outline[i], outline[(i + 1) % n]);
        if (a.y > point.y) != (b.y > point.y)
            && point.x < a.x + (point.y - a.y) / (b.y - a.y) * (b.x - a.x)
        {
            inside = !inside;
        }
    }
    inside
}

/// A counter's piece whose part that burns (`flame.rs`) burns as strong as the seat's count,
/// its fullest at `full` (the look's `burns`): the board puts it on the piece, and `burn`
/// keeps that part's size and tag as the position drawn has it.
#[derive(Component, Debug, Clone, PartialEq, Eq)]
pub struct Burns {
    pub seat: u32,
    pub counter: String,
    pub full: u32,
}

/// How strong a part's flame was last made (`burn`), so it is made again only on a change.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
struct Burnt(Burning);

/// Gives each part that burns of a counter's piece ([`Burns`]) its flame's strength: its tag,
/// which the shader reads, and its size, about its model's root (the bottom of its bounds).
fn burn(
    mut commands: Commands,
    watch: Res<WatchStatus>,
    toons: Option<Res<Toons>>,
    pieces: Query<(&Burns, &Children)>,
    parts: Query<(&MeshMaterial3d<StandardMaterial>, &Aabb, Option<&Burnt>)>,
) {
    let Some(table) = &watch.table else {
        return;
    };
    for (burns, children) in &pieces {
        let count = table
            .state
            .state
            .view_count(burns.seat, &burns.counter)
            .map_or(0, |(_, n)| n.clamp(0, u32::MAX as i64) as u32);
        let burning = Burning::of(count, burns.full);
        for child in children {
            let Ok((material, bounds, burnt)) = parts.get(*child) else {
                continue;
            };
            if !toons.as_ref().is_some_and(|t| t.burns(material.id()))
                || burnt.is_some_and(|b| b.0 == burning)
            {
                continue;
            }
            commands.entity(*child).try_insert((
                MeshTag::with_type::<Burns>(burning.tag),
                burning.transform(bounds.min().y),
                Burnt(burning),
            ));
        }
    }
}

/// Keeps each counter's number engraved as the position drawn has it: nought where the view
/// has no such counter.
fn count(
    mut commands: Commands,
    watch: Res<WatchStatus>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut made: Local<HashMap<u32, Handle<Mesh>>>,
    tallies: Query<(Entity, &Tally, Option<&Cut>, Option<&Children>)>,
    rims: Query<(), With<Rim>>,
) {
    let Some(table) = &watch.table else {
        return;
    };
    for (entity, tally, cut, children) in &tallies {
        let now = table
            .state
            .state
            .view_count(tally.seat, &tally.counter)
            .map_or(0, |(_, n)| n.clamp(0, u32::MAX as i64) as u32);
        if cut.is_some_and(|cut| cut.0 == now) {
            continue;
        }
        let mesh = made
            .entry(now)
            .or_insert_with(|| meshes.add(coordinates::lying(&figures(now))))
            .clone();
        for rim in children
            .into_iter()
            .flatten()
            .filter(|c| rims.contains(**c))
        {
            commands.entity(*rim).insert(Mesh3d(mesh.clone()));
        }
        commands.entity(entity).insert((Mesh3d(mesh), Cut(now)));
    }
}

/// Gives each rim what it is drawn with: the glyphs' rims, made once, in its paint (one
/// material a paint).
fn line(
    mut commands: Commands,
    mut images: ResMut<Assets<Image>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut atlas: Local<Option<Handle<Image>>>,
    mut made: Local<Vec<(Rim, Handle<StandardMaterial>)>>,
    rims: Query<(Entity, &Rim), Without<MeshMaterial3d<StandardMaterial>>>,
) {
    for (entity, rim) in &rims {
        if atlas.is_none() {
            let Some(image) = coordinates::rim_image() else {
                return;
            };
            *atlas = Some(images.add(image));
        }
        let Some(image) = atlas.clone() else { return };
        let material = match made.iter().find(|(made, _)| made == rim) {
            Some((_, material)) => material.clone(),
            None => {
                let material = materials.add(coordinates::rim(image, rim.paint, rim.bright));
                made.push((*rim, material.clone()));
                material
            }
        };
        commands.entity(entity).insert(MeshMaterial3d(material));
    }
}

/// What a click on a seat's own pile does: asks to look at it.
pub fn ask(seat: u32, pile: usize) -> impl Fn(On<PointerClick>, ResMut<Asked>, Option<Res<Aloft>>) {
    move |click, mut asked, aloft| {
        let sends_back = aloft.is_some_and(|a| a.sent_back);
        if click.button == PointerButton::Primary && !sends_back {
            asked.0 = Some((seat, pile));
        }
    }
}

/// Spreads the pile asked for over the window while the view says what its pieces are worth,
/// and puts it back when the player has done with it, or when another spread (a choice the
/// turn waits for) takes the window. Or has it brought through the air ([`Aloft`]).
fn follow(
    mut left: MessageReader<spread::Left>,
    watch: Res<WatchStatus>,
    appearances: Option<Res<Appearances>>,
    mut asked: ResMut<Asked>,
    mut looked: ResMut<Looked>,
    mut open: ResMut<Open>,
    mut aloft: ResMut<Aloft>,
) {
    let another = open.0.as_ref().is_some_and(|s| s.who != WHO) || aloft.on && aloft.taken;
    if left.read().any(|l| l.0 == WHO) || another {
        asked.set_if_neq(Asked(None));
    }
    let mut brought = None;
    let now = (|| {
        let (seat, pile) = asked.0?;
        let table = watch.table.as_ref()?;
        let all = appearances.as_ref()?;
        let look = all.for_game(&table.info.id)?.tallies.as_ref()?;
        let said = look.piles.get(pile)?;
        let position = &table.state.state;
        let heap = heap(said, position, seat);
        let worth = heap.seen();
        if worth.is_empty() {
            return None;
        }
        let pieces = faces(said, &worth);
        let of = table.info.seats.iter().find(|s| s.seat == seat)?;
        if aloft.on {
            let (tokens, total) = heap.brought(said);
            brought = Some(Brought {
                seat,
                pile,
                tokens,
                total,
                total_on: said.total.as_ref().unwrap_or(&said.piece).clone(),
                color: of.color.clone(),
            });
            return None;
        }
        let title = position
            .view_count(seat, &said.counter)
            .map_or(String::new(), |(label, _)| heap.heading(said, label));
        let items = worth
            .iter()
            .zip(&pieces)
            .enumerate()
            .map(|(i, (worth, piece))| {
                // One with no face of its own for what it is worth says so in words; and
                // where some lie face up and some do not, each says which.
                let said_worth = (*piece == said.piece).then(|| worth.to_string());
                let lies = heap.lies(said, i).map(String::from);
                Item {
                    label: said_worth
                        .into_iter()
                        .chain(lies)
                        .collect::<Vec<_>>()
                        .join(" · "),
                    ..default()
                }
            })
            .collect();
        Some((
            pieces,
            Spread {
                who: WHO,
                title,
                items,
                paint: all.seat_paint(&table.info.id, &of.color, of.seat),
                leave: None,
                any_click_ends: true,
                tray: false,
            },
        ))
    })();
    match now {
        Some((pieces, wanted)) => {
            looked.set_if_neq(Looked(pieces));
            if open.0.as_ref() != Some(&wanted) {
                open.0 = Some(wanted);
            }
        }
        None => {
            if brought.is_none() {
                asked.set_if_neq(Asked(None));
            }
            looked.set_if_neq(Looked(Vec::new()));
            if open.0.as_ref().is_some_and(|s| s.who == WHO) {
                open.0 = None;
            }
        }
    }
    if aloft.asked != brought {
        aloft.asked = brought;
    }
}

/// Says that a click on a pile that may be looked at does something.
fn sense(under: Res<Under>, tokens: Query<&Token>, mut takes: ResMut<Takes>) {
    if under.ui {
        return;
    }
    let token = under.chain.iter().find_map(|e| tokens.get(*e).ok());
    if token.is_some_and(|t| t.looks) {
        takes.set_if_neq(Takes(true));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::appearance::Appearance;

    fn pile() -> StacksLook {
        StacksLook {
            counter: "coins".into(),
            piece: "coin".into(),
            at: [0.03, 0.02],
            most: Some(3),
            values: Some("worth".into()),
            shown: None,
            faces: [("2".to_string(), "coin-two".to_string())].into(),
            ..Default::default()
        }
    }

    fn position(view: &str) -> Position {
        serde_json::from_str(&format!(r#"{{"cells":{{}},"ext":{{"view":{view}}}}}"#)).unwrap()
    }

    #[test]
    fn a_stacks_pieces_lie_on_one_another_a_little_askew_and_stacks_side_by_side() {
        let (width, thick) = (0.02, 0.003);
        let (first, turn) = lies(0, 3, width, thick);
        assert_eq!((first, turn), (Vec3::ZERO, 0.0));
        let mut before = first;
        for index in 1..3 {
            let (at, turn) = lies(index, 3, width, thick);
            assert!((at.y - index as f32 * thick).abs() < 1e-7, "on the last");
            let off = Vec2::new(at.x, at.z);
            assert!(off.length() > 0.05 * width && off.length() < 0.2 * width);
            assert!(Vec2::new(before.x, before.z).distance(off) > 0.05 * width);
            assert!(turn > 0.0);
            before = at;
        }
        // The fourth starts the next stack, on the table, clear of the first.
        let (fourth, turn) = lies(3, 3, width, thick);
        assert_eq!((fourth.y, fourth.z, turn), (0.0, 0.0, 0.0));
        assert!(fourth.x > width * (1.0 + 2.0 * ASKEW), "{}", fourth.x);
    }

    #[test]
    fn what_a_piles_pieces_are_worth_is_known_only_where_the_view_says_of_each() {
        let said = pile();
        let mine = position(
            r#"{"seats":{"1":{"counters":[{"id":"coins","label":"Coins","value":3}],"worth":[2,1,2]},
                         "2":{"counters":[{"id":"coins","label":"Coins","value":2}]}}}"#,
        );
        assert_eq!(worths(&said, &mine, 1), [2, 1, 2]);
        assert!(worths(&said, &mine, 2).is_empty(), "another seat's");
        assert!(worths(&said, &mine, 3).is_empty(), "no such seat");
        // A list that is not of as many as the seat has says nothing.
        let short = position(
            r#"{"seats":{"1":{"counters":[{"id":"coins","label":"Coins","value":3}],"worth":[2]}}}"#,
        );
        assert!(worths(&said, &short, 1).is_empty());
        // A pile whose look names no list is never looked at.
        let plain = StacksLook {
            values: None,
            ..said.clone()
        };
        assert!(worths(&plain, &mine, 1).is_empty());
        // Each is shown as its worth's piece, or as it lies where the look has none for it.
        assert_eq!(
            faces(&said, &[2, 1, 2]),
            ["coin-two", "coin", "coin-two"].map(String::from)
        );
    }

    #[test]
    fn pieces_turned_face_up_lie_first_as_their_worths_and_anybody_sees_them() {
        let pile = StacksLook {
            shown: Some("open".into()),
            ..pile()
        };
        // The second seat, whose hidden worths this client is not told: two turned up (one
        // with a face of its own, one without), one still face down.
        let others = position(
            r#"{"seats":{"2":{"counters":[{"id":"coins","label":"Coins","value":1}],"open":[2,5]}}}"#,
        );
        let theirs = heap(&pile, &others, 2);
        assert_eq!((theirs.up.as_slice(), theirs.down), (&[2, 5][..], 1));
        assert!(theirs.known.is_empty());
        assert_eq!(theirs.seen(), [2, 5], "what anybody may look at");
        // In stacks of three: the two face up in the first, the one face down starting the
        // next, so it does not lie on a face.
        let laid = theirs.laid(&pile);
        let wanted = [(0, "coin-two"), (1, "coin"), (3, "coin")];
        assert_eq!(laid.len(), wanted.len());
        for ((at, piece), (wanted_at, wanted_piece)) in laid.iter().zip(wanted) {
            assert_eq!((*at, piece.as_str()), (wanted_at, wanted_piece));
        }
        // A seat's own, told of both: those still face down first, then those face up.
        let own = position(
            r#"{"seats":{"1":{"counters":[{"id":"coins","label":"Coins","value":2}],
                "worth":[1,2],"open":[2,2,2]}}}"#,
        );
        let mine = heap(&pile, &own, 1);
        assert_eq!(mine.seen(), [1, 2, 2, 2, 2]);
        let at: Vec<usize> = mine.laid(&pile).iter().map(|(at, _)| *at).collect();
        assert_eq!(
            at,
            [0, 1, 2, 3, 4],
            "a full stack face up, the next face down"
        );
        // None turned up, or a look that names no such list: as before.
        let plain = heap(
            &StacksLook {
                shown: None,
                ..pile.clone()
            },
            &own,
            1,
        );
        assert!(plain.up.is_empty() && plain.seen() == [1, 2]);
        assert_eq!(heap(&pile, &Position::default(), 1), Heap::default());
    }

    #[test]
    fn a_point_is_within_an_outline_or_not() {
        let square = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)].map(Vec2::from);
        assert!(within(&square, Vec2::new(0.2, -0.7)));
        assert!(!within(&square, Vec2::new(1.2, 0.0)));
        assert!(!within(&square, Vec2::new(0.0, -1.01)));
        assert!(!within(&[], Vec2::ZERO));
    }

    const LOOK: &str = r#"
        games = ["t-tallies"]
        [pieces.base]
        model = "models/ring.glb"
        [pieces.coin]
        model = "models/ring.glb"
        [pieces.coin-two]
        model = "models/ring.glb"
        [emblems.seats.green]
        base = "base"
        [[tallies.piles]]
        counter = "coins"
        piece = "coin"
        at = [0.03, 0.02]
        values = "worth"
        shown = "open"
        faces = { 2 = "coin-two" }
        "#;

    fn app() -> App {
        let look = Appearance::parse(LOOK).unwrap();
        assert!(look.problems().is_empty(), "{:?}", look.problems());
        let mut app = spread::tests::app();
        app.insert_resource(Appearances(vec![look]))
            .init_resource::<crate::wheels::Shown>()
            .init_resource::<Assets<Mesh>>()
            .init_resource::<Assets<Image>>()
            .init_resource::<Assets<StandardMaterial>>()
            .add_plugins((crate::cursor::SensePlugin, TalliesPlugin));
        app
    }

    /// A game of two seats, the first's coins known to this client.
    fn watching(view: &str) -> WatchStatus {
        use crate::net::api::{Board, Game, GameInfo, GameSeat, GameState, SeatDef};
        let seats = ["green", "blue"];
        let table = crate::table::Table::new(crate::net::session::Opened {
            room_code: "AB12CD".into(),
            info: GameInfo {
                id: "t-tallies".into(),
                name: "A game".into(),
                seats: seats
                    .iter()
                    .zip(1..)
                    .map(|(color, seat)| SeatDef {
                        seat,
                        color: color.to_string(),
                        label: String::new(),
                        colors: vec![],
                    })
                    .collect(),
                board: Board {
                    kind: "grid".into(),
                    positions: vec![],
                    boards: vec![],
                    regions: Default::default(),
                },
                ..Default::default()
            },
            game: Game {
                game_def_id: "t-tallies".into(),
                status: "active".into(),
                seats: seats
                    .iter()
                    .zip(1..)
                    .map(|(color, seat)| GameSeat {
                        seat,
                        color: color.to_string(),
                        name: format!("p{seat}"),
                        bot: String::new(),
                        yours: seat == 1,
                    })
                    .collect(),
                ..Default::default()
            },
            state: GameState {
                status: "active".into(),
                impulse_seat: Some(1),
                state: position(view),
                ..Default::default()
            },
            bots: vec![],
            factions: Default::default(),
        });
        let mut watch = WatchStatus::default();
        watch.table = Some(table);
        watch
    }

    const KNOWN: &str = r#"{"seats":{"1":{"counters":[{"id":"coins","label":"Coins","value":3}],"worth":[2,1,2]},
        "2":{"counters":[{"id":"coins","label":"Coins","value":1}]}}}"#;

    #[test]
    fn a_pile_asked_for_is_spread_as_its_worths_until_any_click() {
        let mut app = app();
        *app.world_mut().resource_mut::<WatchStatus>() = watching(KNOWN);
        app.update();
        assert_eq!(spread::tests::shown(&mut app), (Display::None, 0));
        app.world_mut().resource_mut::<Asked>().0 = Some((1, 0));
        app.update();
        assert_eq!(spread::tests::shown(&mut app), (Display::Flex, 3));
        assert_eq!(
            app.world().resource::<Looked>().0,
            ["coin-two", "coin", "coin-two"].map(String::from)
        );
        let open = app.world().resource::<Open>().0.clone().unwrap();
        assert_eq!((open.who, open.title.as_str()), (WHO, "Coins"));
        assert!(open.any_click_ends && open.leave.is_none());
        // One with no face for its worth says it in words.
        let labels: Vec<&str> = open.items.iter().map(|i| i.label.as_str()).collect();
        assert_eq!(labels, ["", "1", ""]);
        // The spread says it was left: the pile is back as it lay.
        app.world_mut().resource_mut::<Open>().0 = None;
        app.world_mut().write_message(spread::Left(WHO));
        app.update();
        assert_eq!(app.world().resource::<Asked>().0, None);
        assert!(app.world().resource::<Looked>().0.is_empty());
        assert_eq!(spread::tests::shown(&mut app), (Display::None, 0));
    }

    #[test]
    fn pieces_turned_face_up_are_spread_for_anybody_and_with_a_seats_own_for_itself() {
        let mut app = app();
        let open = r#""counters":[{"id":"coins","label":"Coins","value":1}],"open":[2,5]"#;
        let view = KNOWN
            .replace(
                r#""counters":[{"id":"coins","label":"Coins","value":1}]"#,
                open,
            )
            .replace(r#""worth":[2,1,2]"#, r#""worth":[2,1,2],"open":[2]"#);
        assert!(view.contains(r#""open":[2,5]"#) && view.contains(r#""open":[2]"#));
        *app.world_mut().resource_mut::<WatchStatus>() = watching(&view);
        // Another seat's: the two it has turned up, not the one it still holds.
        app.world_mut().resource_mut::<Asked>().0 = Some((2, 0));
        app.update();
        assert_eq!(spread::tests::shown(&mut app), (Display::Flex, 2));
        let looked = app.world().resource::<Looked>().0.clone();
        assert_eq!(looked, ["coin-two", "coin"].map(String::from));
        let labels = |app: &App| -> Vec<String> {
            let open = app.world().resource::<Open>().0.clone().unwrap();
            open.items.into_iter().map(|i| i.label).collect()
        };
        assert_eq!(labels(&app), ["", "5"]);
        // This client's own seat: its three, said to be face down, then the one turned up.
        app.world_mut().resource_mut::<Asked>().0 = Some((1, 0));
        app.update();
        assert_eq!(spread::tests::shown(&mut app), (Display::Flex, 4));
        assert_eq!(
            labels(&app),
            ["Face down", "1 · Face down", "Face down", "Face up"]
        );
        // In the look's own words, with what those face down are worth together.
        let mut said = app.world_mut().resource_mut::<Appearances>();
        let pile = &mut said.0[0].tallies.as_mut().unwrap().piles[0];
        pile.turned = Some("Counted".into());
        pile.sum = Some("{} to count".into());
        app.update();
        assert_eq!(labels(&app)[3], "Counted");
        let title = |app: &App| app.world().resource::<Open>().0.clone().unwrap().title;
        assert_eq!(title(&app), "Coins · 5 to count");
        // Another seat's, all of them face up: what they are, and no sum of what is not known.
        app.world_mut().resource_mut::<Asked>().0 = Some((2, 0));
        app.update();
        assert_eq!(labels(&app), ["Counted", "5 · Counted"]);
        assert_eq!(title(&app), "Coins");
    }

    #[test]
    fn what_comes_through_the_air_is_what_still_counts_and_what_that_is_worth() {
        let look = Appearance::parse(LOOK).unwrap();
        let pile = &look.tallies.as_ref().unwrap().piles[0];
        let mut heap = Heap {
            up: vec![2],
            down: 3,
            known: vec![2, 1, 2],
        };
        let (tokens, total) = heap.brought(pile);
        assert_eq!(total, 5);
        // From where they lie, in stacks of their own past those face up, as the pile's piece.
        let laid = heap.laid(pile);
        for (token, i) in tokens.iter().zip(0..) {
            assert_eq!((token.index, token.lies.clone()), laid[1 + i]);
        }
        let of = |tokens: &[InAir]| -> Vec<(String, Option<i64>)> {
            let of = tokens.iter().map(|t| (t.piece.clone(), t.says));
            of.collect()
        };
        let two = ("coin-two".to_string(), None);
        let one = ("coin".to_string(), Some(1));
        assert_eq!(of(&tokens), [two.clone(), one, two.clone()]);
        // All of them face up, those are all there is to look at.
        (heap.down, heap.known) = (0, vec![]);
        let (tokens, total) = heap.brought(pile);
        assert_eq!((of(&tokens), total), (vec![two], 2));
        assert_eq!((tokens[0].index, tokens[0].lies.as_str()), (0, "coin-two"));
        // None known: nothing.
        assert_eq!(Heap::default().brought(pile), (vec![], 0));
    }

    #[test]
    fn a_pile_is_brought_through_the_air_and_not_spread_where_that_is_how_it_is_looked_at() {
        let mut app = app();
        *app.world_mut().resource_mut::<WatchStatus>() = watching(KNOWN);
        app.world_mut().resource_mut::<Aloft>().on = true;
        app.world_mut().resource_mut::<Asked>().0 = Some((1, 0));
        app.update();
        assert_eq!(spread::tests::shown(&mut app), (Display::None, 0));
        let brought = |app: &App| app.world().resource::<Aloft>().asked.clone();
        let now = brought(&app).unwrap();
        assert_eq!((now.seat, now.pile, now.total), (1, 0, 5));
        assert_eq!((now.tokens.len(), now.color.as_str()), (3, "green"));
        // On the pile's own piece where the look has none for it, and else on that.
        assert_eq!(now.total_on, "coin");
        let mut said = app.world_mut().resource_mut::<Appearances>();
        said.0[0].tallies.as_mut().unwrap().piles[0].total = Some("coin-two".into());
        app.update();
        assert_eq!(brought(&app).unwrap().total_on, "coin-two");
        // Sent back, and asked for again.
        app.world_mut().write_message(spread::Left(WHO));
        app.update();
        assert_eq!(brought(&app), None);
        assert_eq!(app.world().resource::<Asked>().0, None);
        // Not while something else has their place, nor one this client is not told of.
        app.world_mut().resource_mut::<Aloft>().taken = true;
        app.world_mut().resource_mut::<Asked>().0 = Some((1, 0));
        app.update();
        assert_eq!(brought(&app), None);
        app.world_mut().resource_mut::<Aloft>().taken = false;
        app.world_mut().resource_mut::<Asked>().0 = Some((2, 0));
        app.update();
        assert_eq!(brought(&app), None);
    }

    #[test]
    fn a_pile_whose_worths_are_not_this_clients_to_know_is_not_spread() {
        let mut app = app();
        *app.world_mut().resource_mut::<WatchStatus>() = watching(KNOWN);
        app.world_mut().resource_mut::<Asked>().0 = Some((2, 0));
        app.update();
        assert_eq!(app.world().resource::<Asked>().0, None);
        assert_eq!(spread::tests::shown(&mut app), (Display::None, 0));
    }

    #[test]
    fn a_spread_of_anothers_comes_first_and_a_pile_gone_is_put_back() {
        let mut app = app();
        *app.world_mut().resource_mut::<WatchStatus>() = watching(KNOWN);
        app.world_mut().resource_mut::<Asked>().0 = Some((1, 0));
        app.update();
        assert_eq!(spread::tests::shown(&mut app).1, 3);
        // The view no longer says: the pieces were spent.
        *app.world_mut().resource_mut::<WatchStatus>() =
            watching(r#"{"seats":{"1":{"counters":[{"id":"coins","label":"Coins","value":0}]}}}"#);
        app.update();
        assert_eq!(app.world().resource::<Asked>().0, None);
        assert_eq!(spread::tests::shown(&mut app), (Display::None, 0));
        // Another's spread takes the window from a pile being looked at.
        *app.world_mut().resource_mut::<WatchStatus>() = watching(KNOWN);
        app.world_mut().resource_mut::<Asked>().0 = Some((1, 0));
        app.update();
        let other = Spread {
            who: "other",
            title: String::new(),
            items: vec![Item::default(); 2],
            paint: Color::WHITE,
            leave: None,
            any_click_ends: false,
            tray: false,
        };
        app.world_mut().resource_mut::<Open>().0 = Some(other.clone());
        app.update();
        assert_eq!(app.world().resource::<Asked>().0, None);
        assert!(app.world().resource::<Looked>().0.is_empty());
        assert_eq!(app.world().resource::<Open>().0, Some(other));
    }

    #[test]
    fn a_counters_number_follows_the_position() {
        let mut app = app();
        *app.world_mut().resource_mut::<WatchStatus>() = watching(KNOWN);
        let number = |seat: u32, counter: &str| Tally {
            seat,
            counter: counter.into(),
        };
        let mine = app.world_mut().spawn(number(1, "coins")).id();
        let none = app.world_mut().spawn(number(2, "absent")).id();
        app.update();
        let cut = |app: &App, e| app.world().get::<Cut>(e).unwrap().0;
        let mesh = |app: &App, e| app.world().get::<Mesh3d>(e).unwrap().0.clone();
        assert_eq!((cut(&app, mine), cut(&app, none)), (3, 0));
        // Engraved with its figures: a square for each, and the same mesh for the same number.
        let squares = |app: &App, e| {
            let meshes = app.world().resource::<Assets<Mesh>>();
            meshes.get(&mesh(app, e)).unwrap().count_vertices() / 4
        };
        assert_eq!((squares(&app, mine), squares(&app, none)), (1, 1));
        let other = app.world_mut().spawn(number(2, "absent")).id();
        let was = mesh(&app, mine);
        app.update();
        assert_eq!(mesh(&app, other), mesh(&app, none));
        assert_eq!(mesh(&app, mine), was, "cut once");
        // One more coin than the view counted: the number is cut again.
        *app.world_mut().resource_mut::<WatchStatus>() =
            watching(&KNOWN.replace("\"value\":3", "\"value\":12"));
        app.update();
        assert_eq!(cut(&app, mine), 12);
        assert_eq!(squares(&app, mine), 2);
    }

    #[test]
    fn a_counters_flame_burns_as_strong_as_its_count_and_smokes_with_none() {
        use crate::flame::{Burning, SMOKE};
        use crate::look::{MaterialSpec, Shading};
        let mut app = app();
        app.init_resource::<Toons>();
        *app.world_mut().resource_mut::<WatchStatus>() = watching(KNOWN);
        let (fire, stone) = app
            .world_mut()
            .resource_scope(|world, mut toons: Mut<Toons>| {
                let server = world.resource::<AssetServer>().clone();
                let mut materials = world.resource_mut::<Assets<StandardMaterial>>();
                let fire = MaterialSpec {
                    shading: Some(Shading::Flame),
                    ..default()
                };
                (
                    toons.add(&mut materials, &server, &fire),
                    toons.add(&mut materials, &server, &MaterialSpec::default()),
                )
            });
        // A brazier, its flame rising from 4 cm up, and its bowl.
        let brazier = |app: &mut App, seat: u32, counter: &str| {
            let piece = app
                .world_mut()
                .spawn(Burns {
                    seat,
                    counter: counter.into(),
                    full: 6,
                })
                .id();
            let part = |app: &mut App, material: &Handle<StandardMaterial>| {
                app.world_mut()
                    .spawn((
                        MeshMaterial3d(material.clone()),
                        Aabb::from_min_max(Vec3::new(-0.01, 0.04, -0.01), Vec3::splat(0.08)),
                        Transform::default(),
                        ChildOf(piece),
                    ))
                    .id()
            };
            (part(app, &fire), part(app, &stone))
        };
        let (flame, bowl) = brazier(&mut app, 1, "coins");
        let (smoke, _) = brazier(&mut app, 2, "absent");
        app.update();
        app.update();
        let tag = |app: &App, e| app.world().get::<MeshTag>(e).map(|t| t.value);
        let at = |app: &App, e| *app.world().get::<Transform>(e).unwrap();
        // Three coins of six: half as strong, rising from where it did.
        assert_eq!(tag(&app, flame), Some(Burning::of(3, 6).tag));
        assert_eq!(at(&app, flame), Burning::of(3, 6).transform(0.04));
        assert_eq!(tag(&app, smoke), Some(SMOKE));
        // What does not burn is left as it is.
        assert_eq!(tag(&app, bowl), None);
        assert_eq!(at(&app, bowl), Transform::default());
        // More than its fullest burns no fuller than it.
        *app.world_mut().resource_mut::<WatchStatus>() =
            watching(&KNOWN.replace("\"value\":3", "\"value\":12"));
        app.update();
        assert_eq!(tag(&app, flame), Some(Burning::of(6, 6).tag));
        assert_eq!(at(&app, flame).scale, Vec3::ONE);
    }

    #[test]
    fn a_numbers_rim_is_its_mesh_again_in_its_seats_paint() {
        let mut app = app();
        *app.world_mut().resource_mut::<WatchStatus>() = watching(KNOWN);
        let (green, blue) = (Color::srgb(0.2, 0.6, 0.3), Color::srgb(0.2, 0.3, 0.8));
        let numbered = |app: &mut App, seat: u32, paint: Color| {
            let tally = app
                .world_mut()
                .spawn(Tally {
                    seat,
                    counter: "coins".into(),
                })
                .id();
            let rim = app
                .world_mut()
                .spawn((Rim { paint, bright: 1.0 }, ChildOf(tally)))
                .id();
            (tally, rim)
        };
        let (mine, my_rim) = numbered(&mut app, 1, green);
        let (_, their_rim) = numbered(&mut app, 2, blue);
        let (_, other_rim) = numbered(&mut app, 2, blue);
        app.update();
        app.update();
        let mesh = |app: &App, e| app.world().get::<Mesh3d>(e).unwrap().0.clone();
        let material = |app: &App, e| {
            let handle = &app.world().get::<MeshMaterial3d<StandardMaterial>>(e);
            handle.unwrap().0.clone()
        };
        // The number's own mesh, so it lies round every figure of it.
        assert_eq!(mesh(&app, my_rim), mesh(&app, mine));
        assert_ne!(mesh(&app, their_rim), mesh(&app, mine), "another number");
        // Flat in the seat's paint, through the glyphs' rims; one material a paint.
        assert_eq!(material(&app, their_rim), material(&app, other_rim));
        assert_ne!(material(&app, my_rim), material(&app, their_rim));
        let materials = app.world().resource::<Assets<StandardMaterial>>();
        let drawn = materials.get(&material(&app, my_rim)).unwrap();
        assert_eq!(
            drawn.base_color,
            coordinates::rim(default(), green, 1.0).base_color
        );
        assert!(drawn.unlit && drawn.alpha_mode == AlphaMode::Blend);
        let images = app.world().resource::<Assets<Image>>();
        assert_eq!(images.len(), 1, "the rims are made once");
        assert!(
            images
                .get(drawn.base_color_texture.as_ref().unwrap())
                .is_some()
        );
        // The number changes: its rim is cut again with it.
        *app.world_mut().resource_mut::<WatchStatus>() =
            watching(&KNOWN.replace("\"value\":3", "\"value\":12"));
        app.update();
        app.update();
        assert_eq!(mesh(&app, my_rim), mesh(&app, mine));
    }

    #[test]
    fn a_numbers_figures_begin_at_the_same_place_however_many_they_are() {
        let one = figures(7);
        let two = figures(71);
        assert_eq!((one.len(), two.len()), (1, 2));
        // The first figure's left side is where the number begins: its middle half its own
        // ink's width on, the same alone or followed by another.
        assert_eq!(one[0], two[0]);
        assert!(one[0].1 > 0.0 && one[0].1 < 0.2, "{one:?}");
        assert!(two[1].1 > two[0].1 + 0.2, "{two:?}");
        assert_eq!(one[0].0, coordinates::glyph('7').unwrap());
        assert_eq!(two[1].0, coordinates::glyph('1').unwrap());
    }

    #[test]
    fn the_pointer_points_at_a_pile_a_click_looks_at_and_at_no_other() {
        let mut app = app();
        app.update();
        let own = app
            .world_mut()
            .spawn(Token {
                index: 0,
                looks: true,
            })
            .id();
        let theirs = app
            .world_mut()
            .spawn(Token {
                index: 0,
                looks: false,
            })
            .id();
        let takes = |app: &mut App, over: Entity, ui: bool| {
            *app.world_mut().resource_mut::<Takes>() = Takes::default();
            *app.world_mut().resource_mut::<Under>() = Under {
                chain: vec![over],
                ui,
            };
            app.world_mut().run_system_once(sense).unwrap();
            app.world().resource::<Takes>().0
        };
        use bevy::ecs::system::RunSystemOnce;
        assert!(takes(&mut app, own, false));
        assert!(!takes(&mut app, theirs, false));
        assert!(!takes(&mut app, own, true));
    }
}
