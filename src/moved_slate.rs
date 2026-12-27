//! What a hand has moved (`grasp.rs`), told on a slate of stone that stands past the board's far edge, across
//! from the player (`stone_slate.rs`): a line for all the figures of one kind that went the same way, with their
//! portrait as the codex has it (what one costs, how strong it is), how many they are, and where from and where
//! to; and in the corner under those what the moves have cost so far, by the status board's picture of what that
//! is (`grasp/told.rs`).
//!
//! - **For which games**: only for one whose look has `[action_panel]`, where a move is made of many pieces moved
//!   for something that is spent. In any other the board shows the one piece moved, and says all there is to say.
//! - **What there is to say of a kind is on one line, and never on two**: its words are as large as the longest
//!   has room for ([`Laid`]). Past [`MOST`] lines the first ones make way, and the foot says how many did.
//! - **Where**: its foot is beyond the far edge and over the slab's top, and it leans back to face the player's
//!   eyes ([`stands`]): so it hides nothing of the board from them, and is out of the hands' way. It is far off,
//!   so it is large, and so is what is written on it.
//! - **When**: from the first figure put down, once the server has said what that comes to, for as long as the
//!   moves are being made; one taken back, it tells of the one before. A banner, which hangs over the far side
//!   too, has the place to itself while it shows (`vr_panels.rs`); and so have what a button does and the tokens of
//!   a pile looked at, for a player who has those across the board and not over the buttons (`slab_tooltip.rs`,
//!   `tokens_aloft.rs`).
//!
//! [`stands`], [`stands_so`], [`stands_at`] and [`Laid`] have no Bevy systems in them.

use bevy::prelude::*;

use crate::action_panel::Now;
use crate::appearance::{Appearances, StatusLook};
use crate::banners::BannerShowing;
use crate::board::BoardOutline;
use crate::codex::Library;
use crate::drag::LetGoOf;
use crate::fonts::UiFonts;
use crate::grasp::told::{Moves, Spent, Went, told};
use crate::net::WatchStatus;
use crate::panel_art::{BONE, GOLD};
use crate::play::Stage;
use crate::ray_pointer::Panel;
use crate::slab_tooltip::{ActionTips, Load, Showing, Writing, page};
use crate::status_board::card::{PIECE, draw_piece};
use crate::status_board::card_sheet::{Reader, Tile};
use crate::stone_slate::{self, Coming, Eyes, Made, Making, Places, Shape, leaning};
use crate::tallies::Aloft;

/// The slate: a face 0.79 by 0.35 metres. A player sits a metre and more from it, twice as far as from the
/// slate over the buttons, and its words are the larger for it.
const SHAPE: Shape = Shape {
    pixels: UVec2::new(960, 430),
    metres: 0.00082,
    scale: 1.5,
    grain: 4.0,
};
/// In the face's own pixels: the room round what is on it, between its lines, and between the parts of a line.
const PAD: f32 = 26.0;
const APART: f32 = 12.0;
const BETWEEN: f32 = 20.0;
/// The most lines it has, and how tall one is at the most.
const MOST: usize = 5;
const TALLEST: f32 = 84.0;
/// How large a line's words are at the most, and its count; a line of words' height against their size, and the
/// width of a character of theirs, and of a count's.
const LARGEST: f32 = 40.0;
const COUNT: f32 = 40.0;
const LINE: f32 = 1.25;
const CHARACTER: f32 = 0.54;
const DIGIT: f32 = 0.62;
/// How tall its foot is, with the picture in the corner; and how large the number beside that is, and the words
/// at the other end.
const FOOT: f32 = 58.0;
const TOTAL: f32 = 46.0;
const NOTE: f32 = 28.0;

/// How far past the board's far edge its foot is, and how far over the slab, in metres.
const BEYOND: f32 = 0.04;
const OVER: f32 = 0.05;

pub struct MovedSlatePlugin;

impl Plugin for MovedSlatePlugin {
    fn build(&self, app: &mut App) {
        if !app.is_plugin_added::<stone_slate::StoneSlatePlugin>() {
            app.add_plugins(stone_slate::StoneSlatePlugin);
        }
        add_systems(app);
    }
}

fn add_systems(app: &mut App) {
    app.init_resource::<Now>()
        .init_resource::<crate::action_panel::Pictures>()
        .init_resource::<BoardOutline>()
        .init_resource::<BannerShowing>()
        .init_resource::<Moved>()
        .init_resource::<ActionTips>()
        .init_resource::<Showing>()
        .init_resource::<Aloft>()
        .add_message::<LetGoOf>()
        .add_systems(Startup, make)
        .add_systems(
            Update,
            (tell, write, stand).chain().after(crate::drag::Dragging),
        );
}

/// Where the slate stands beyond a board of this outline (x, z), for `eyes`; nowhere with no board.
pub fn stands(outline: &[Vec2], eyes: Vec3) -> Option<Transform> {
    stands_so(SHAPE, 1.0, outline, eyes)
}

/// The same for a slate of another shape, drawn `large` times its size.
pub fn stands_so(shape: Shape, large: f32, outline: &[Vec2], eyes: Vec3) -> Option<Transform> {
    Some(stands_at(shape.whole() * large, outline, eyes)?.with_scale(Vec3::splat(large)))
}

/// The same for anything of this size, in metres.
pub fn stands_at(size: Vec2, outline: &[Vec2], eyes: Vec3) -> Option<Transform> {
    let far = outline.iter().map(|p| p.y).reduce(f32::min)?;
    let (left, right) = outline
        .iter()
        .fold((f32::MAX, f32::MIN), |(l, r), p| (l.min(p.x), r.max(p.x)));
    let foot = Vec3::new((left + right) / 2.0, OVER, far - BEYOND);
    let mut at = leaning(foot, size.y, eyes);
    // Turned to somebody at a side, its nearer end would be over the board: it stands further off for them.
    let half = size / 2.0;
    let near = [-half.x, half.x].map(|x| (at.rotation * Vec3::new(x, -half.y, 0.0)).z);
    let over = at.translation.z + near[0].max(near[1]) - foot.z;
    at.translation.z -= over.max(0.0);
    Some(at)
}

/// A line of it: the tile of what went, how many, and which way.
#[derive(Debug, Clone, PartialEq)]
struct Line {
    tile: Tile,
    count: usize,
    way: String,
}

impl Line {
    /// How many, where that is more than one.
    fn counted(&self) -> String {
        match self.count {
            0 | 1 => String::new(),
            n => format!("\u{d7}{n}"),
        }
    }
}

/// How its lines lie: how tall each is, how large its tile is against the card's own, how wide the counts are
/// (with none, nothing), and how large all the words are.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Laid {
    tall: f32,
    scale: f32,
    counts: f32,
    words: f32,
}

impl Laid {
    /// These lines, over the foot.
    fn of(lines: &[Line]) -> Self {
        let n = lines.len().max(1) as f32;
        let room = SHAPE.pixels.y as f32 - 2.0 * PAD - FOOT - APART;
        let tall = ((room - (n - 1.0) * APART) / n).min(TALLEST);
        let scale = tall / PIECE.y;
        let longest =
            |characters: fn(&Line) -> usize| lines.iter().map(characters).max().unwrap_or(0) as f32;
        let counts = longest(|l| l.counted().chars().count()) * DIGIT * COUNT;
        let mut wide = SHAPE.pixels.x as f32 - 2.0 * PAD - PIECE.x * scale - BETWEEN;
        if counts > 0.0 {
            wide -= counts + BETWEEN;
        }
        let characters = longest(|l| l.way.chars().count()).max(1.0);
        Laid {
            tall,
            scale,
            counts,
            words: (wide / (characters * CHARACTER))
                .min(LARGEST)
                .min(tall / LINE),
        }
    }
}

/// What it says.
#[derive(Debug, Clone, PartialEq)]
struct Said {
    lines: Vec<Line>,
    /// How many lines there were before those.
    before: usize,
    spent: Option<Spent>,
    /// What the tiles are drawn in, and the paint of whoever plays.
    look: StatusLook,
    paint: Color,
}

impl Said {
    fn of(moves: Moves, tile: impl Fn(&Went) -> Tile, look: StatusLook, paint: Color) -> Self {
        let before = moves.went.len().saturating_sub(MOST);
        let line = |went: &Went| Line {
            tile: tile(went),
            count: went.count,
            way: format!("{} \u{2192} {}", went.from, went.to),
        };
        Said {
            lines: moves.went[before..].iter().map(line).collect(),
            before,
            spent: moves.spent,
            look,
            paint,
        }
    }
}

/// Whether a hand has moved something this impulse, whether there is something to tell of that, and what: the
/// last of it, once it is over, while the slate goes.
#[derive(Resource, Debug, Default, Clone, PartialEq)]
struct Moved {
    by_hand: bool,
    on: bool,
    said: Option<Said>,
}

/// Keeps what the moves have come to, as the server has it: of a game whose look has an action panel.
fn tell(
    mut let_go: MessageReader<LetGoOf>,
    watch: Option<Res<WatchStatus>>,
    now: Res<Now>,
    (appearances, library): (Option<Res<Appearances>>, Option<Res<Library>>),
    mut moved: ResMut<Moved>,
) {
    let put_down = let_go.read().filter(|l| l.to.is_some()).count() > 0;
    let Some(watch) = watch.filter(|w| put_down || w.is_changed()) else {
        return;
    };
    let mut next = moved.clone();
    next.by_hand |= put_down;
    let made = (watch.table.as_ref()).zip(watch.turn.as_ref().filter(|t| !t.made.is_empty()));
    match made {
        // Until the server has said what a move comes to, the ones before it are told.
        Some((table, turn)) if matches!(turn.stage, Stage::Choosing | Stage::Ready) => {
            let game = &table.info.id;
            let look = appearances.as_ref().and_then(|a| a.for_game(game));
            let panel = look.and_then(|l| l.action_panel.as_ref());
            let moves = panel.and_then(|panel| told(table, turn, Some(panel)));
            let said = moves.filter(|_| next.by_hand).map(|moves| {
                let status = look.and_then(|l| l.status.clone()).unwrap_or_default();
                let reader = appearances.as_ref().map(|appearances| Reader {
                    table,
                    shown: turn.preview().unwrap_or(&table.state.state),
                    book: (library.as_ref())
                        .zip(status.card.codex.as_ref())
                        .and_then(|(l, file)| l.of(game, file))
                        .map(|book| &**book),
                    look: &status,
                    appearances,
                });
                let mine = table.yours().map_or("", |s| s.color.as_str());
                let tile = |went: &Went| {
                    let color = went.color.as_deref().unwrap_or(mine);
                    let of_the_codex = reader
                        .as_ref()
                        .and_then(|r| r.piece_tile(&went.piece, color));
                    // A game with no codex: the portrait, and what players call it.
                    of_the_codex.unwrap_or_else(|| Tile {
                        to: None,
                        name: went.label.clone(),
                        portrait: (appearances.as_ref())
                            .and_then(|a| a.piece_picture(game, &went.piece, color))
                            .map(String::from),
                        cost: None,
                        strength: None,
                        pips: None,
                        captors: Vec::new(),
                    })
                };
                let paint = now.0.as_ref().map_or(Color::WHITE, |n| n.paint);
                Said::of(moves, tile, status.clone(), paint)
            });
            next.on = said.is_some();
            next.said = said.or(next.said);
        }
        Some(_) => {}
        // All taken back, or the impulse is over.
        None => (next.by_hand, next.on) = (false, false),
    }
    moved.set_if_neq(next);
}

/// The slate, the node its words are in, and what is on it.
#[derive(Resource, Debug, Clone)]
struct TheSlate {
    made: Made,
    page: Entity,
    said: Option<Said>,
}

fn make(mut commands: Commands, mut making: Making) {
    let made = stone_slate::make(&mut commands, &mut making, "Slate past the board", SHAPE);
    // Read, never pointed at: a beam goes on through it.
    commands
        .entity(made.hung.quad)
        .remove::<Panel>()
        .insert(Pickable::IGNORE);
    let page = page(&mut commands, made, "What was moved", (PAD, 0.0));
    commands.insert_resource(TheSlate {
        made,
        page,
        said: None,
    });
}

/// Writes it on the slate's face, again only as it changes.
fn write(slate: Option<ResMut<TheSlate>>, moved: Res<Moved>, mut writing: Writing) {
    if let Some(mut slate) = slate
        && let Some(said) = &moved.said
        && slate.said.as_ref() != Some(said)
    {
        writing.draw(slate.made, slate.page, said.paint, |page, fonts, load| {
            write_lines(page, (fonts, load), said);
        });
        slate.said = Some(said.clone());
    }
}

fn write_lines(page: &mut EntityCommands, (fonts, load): (&UiFonts, &mut Load), said: &Said) {
    let laid = Laid::of(&said.lines);
    let words = |text: String, font: TextFont, color: Color| {
        let one_line = TextLayout::no_wrap();
        (Text::new(text), font, TextColor(color), one_line)
    };
    let column = Node {
        flex_direction: FlexDirection::Column,
        justify_content: JustifyContent::Center,
        flex_grow: 1.0,
        row_gap: px(APART),
        ..default()
    };
    page.despawn_related::<Children>().with_children(|page| {
        let whole = Node {
            height: percent(100),
            ..column.clone()
        };
        page.spawn(whole).with_children(|all| {
            // The lines are in the middle of the room over the foot.
            all.spawn(column).with_children(|lines| {
                for line in &said.lines {
                    let row = Node {
                        height: px(laid.tall),
                        column_gap: px(BETWEEN),
                        align_items: AlignItems::Center,
                        flex_shrink: 0.0,
                        ..default()
                    };
                    lines.spawn(row).with_children(|row| {
                        let look = (&said.look, said.paint);
                        draw_piece(row, (fonts, &mut *load), look, (&line.tile, laid.scale));
                        // As wide on every line: the words begin under one another.
                        if laid.counts > 0.0 {
                            row.spawn((
                                words(line.counted(), fonts.semibold(COUNT), GOLD),
                                Node {
                                    width: px(laid.counts),
                                    flex_shrink: 0.0,
                                    ..default()
                                },
                            ));
                        }
                        row.spawn(words(line.way.clone(), fonts.regular(laid.words), BONE));
                    });
                }
            });
            all.spawn(Node {
                height: px(FOOT),
                column_gap: px(APART),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::End,
                flex_shrink: 0.0,
                ..default()
            })
            .with_children(|foot| write_foot(foot, (fonts, load), said, words));
        });
    });
}

/// How many lines are not shown, and in the corner what the moves have cost.
fn write_foot<W: Bundle>(
    foot: &mut ChildSpawnerCommands,
    (fonts, load): (&UiFonts, &mut Load),
    said: &Said,
    words: impl Fn(String, TextFont, Color) -> W,
) {
    if said.before > 0 {
        let before = format!("{} more before these", said.before);
        let node = Node {
            flex_grow: 1.0,
            ..default()
        };
        foot.spawn(node)
            .with_child(words(before, fonts.regular(NOTE), BONE));
    }
    let Some(spent) = &said.spent else {
        return;
    };
    let value = said.look.value(&spent.counter);
    match value.and_then(|v| v.icon.as_deref()) {
        Some(file) => {
            let node = Node {
                width: px(FOOT),
                height: px(FOOT),
                ..default()
            };
            foot.spawn((ImageNode::new(load(file)), node));
        }
        // A look with no picture of it: what the game calls it.
        None => {
            foot.spawn(words(spent.label.clone(), fonts.regular(NOTE), BONE));
        }
    }
    foot.spawn(words(spent.count.to_string(), fonts.semibold(TOTAL), GOLD));
}

/// Stands the slate past the board, facing the eyes, and shows it or hides it.
fn stand(
    slate: Option<Res<TheSlate>>,
    (moved, outline): (Res<Moved>, Res<BoardOutline>),
    (banner, tips): (Res<BannerShowing>, Res<ActionTips>),
    (tip, aloft): (Res<Showing>, Res<Aloft>),
    (eyes, time): (Eyes, Res<Time>),
    mut coming: Local<Coming>,
    mut places: Places,
) {
    let Some(slate) = slate else {
        return;
    };
    let passed = time.delta_secs();
    let wanted = (eyes.at()).and_then(|eyes| stands(&outline.0, eyes.translation));
    let told = tip.is_seen() || aloft.asked.is_some();
    let taken = banner.0 || *tips == ActionTips::Across && told;
    *coming = coming.step(moved.on && !taken && wanted.is_some(), passed);
    places.put(slate.made, wanted, *coming, passed);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::action_panel::{Showing as Panel, Shown};
    use crate::appearance::Appearance;
    use crate::grasp::told::tests as made;
    use crate::vr_hud::HudHead;
    use crate::vr_panels::InHeadset;
    use bevy::picking::pointer::PointerId;
    use std::time::Duration;

    fn board() -> Vec<Vec2> {
        vec![
            Vec2::new(-0.5, -0.3),
            Vec2::new(0.5, -0.3),
            Vec2::new(0.5, 0.3),
            Vec2::new(-0.5, 0.3),
        ]
    }

    #[test]
    fn it_stands_past_the_far_edge_hides_nothing_of_the_board_and_is_easily_read() {
        assert_eq!(stands(&[], Vec3::Y), None);
        // Sat at the table, leaning over it, standing, and off to a side.
        for eyes in [
            Vec3::new(0.0, 0.45, 0.75),
            Vec3::new(0.0, 0.6, 0.35),
            Vec3::new(0.0, 0.95, 0.7),
            Vec3::new(0.6, 0.5, 0.6),
        ] {
            let at = stands(&board(), eyes).unwrap();
            let half = SHAPE.whole() / 2.0;
            for corner in [-1.0, 1.0]
                .iter()
                .flat_map(|x| [-1.0, 1.0].map(|y| Vec2::new(*x, y)))
            {
                let corner = at.transform_point((corner * half).extend(0.0));
                // On the line from the eyes to it, there is nothing of the board beyond: it is over the
                // table where it is past the edge, and the line comes down on nothing nearer.
                assert!(corner.z < -0.3, "{corner} from {eyes}");
                assert!(corner.y > 0.03, "{corner} from {eyes}");
            }
            // Its face is towards them.
            let to = (eyes - at.translation).normalize();
            assert!((at.rotation * Vec3::Z).dot(to) > 0.95);
            // The words of a long way are larger to them than a finger's nail at arm's length.
            let words =
                Laid::of(&[line(12, 44)]).words * SHAPE.metres / eyes.distance(at.translation);
            assert!(words.to_degrees() > 0.9, "{}", words.to_degrees());
        }
    }

    fn bare(name: &str) -> Tile {
        Tile {
            to: None,
            name: name.into(),
            portrait: None,
            cost: Some("1".into()),
            strength: Some("0".into()),
            pips: None,
            captors: Vec::new(),
        }
    }

    /// A line of so many figures, with words of so many characters.
    fn line(count: usize, characters: usize) -> Line {
        Line {
            tile: bare("ox"),
            count,
            way: "m".repeat(characters),
        }
    }

    #[test]
    fn whatever_there_is_of_them_each_line_is_one_line_of_the_face() {
        for n in 1..=MOST {
            for (count, characters) in [(1, 9), (1, 43), (3, 43), (12, 50), (2, 90)] {
                let mut lines = vec![line(1, 7); n];
                lines[0] = line(count, characters);
                let laid = Laid::of(&lines);
                let all = (laid.tall + APART) * n as f32 + FOOT + 2.0 * PAD;
                assert!(all <= SHAPE.pixels.y as f32 + 0.01, "{n}: {all}");
                assert_eq!(laid.counts > 0.0, count > 1);
                let mut wide = PIECE.x * laid.scale + BETWEEN + 2.0 * PAD;
                if count > 1 {
                    wide += laid.counts + BETWEEN;
                }
                wide += characters as f32 * CHARACTER * laid.words;
                assert!(wide <= SHAPE.pixels.x as f32 + 0.01, "{n}: {wide}");
                assert!(laid.words * LINE <= laid.tall + 0.01);
            }
        }
    }

    #[test]
    fn figures_that_went_the_same_way_are_one_line_and_the_last_of_many_lines_are_shown() {
        let went = |count: usize, to: &str| Went {
            count,
            piece: "ox".into(),
            color: None,
            label: "Plough Ox".into(),
            from: "Low Meadow".into(),
            to: to.into(),
        };
        let said = |went: Vec<Went>| {
            let moves = Moves { went, spent: None };
            let tile = |went: &Went| bare(&went.label);
            Said::of(moves, tile, StatusLook::default(), Color::WHITE)
        };
        let few = said(vec![went(3, "Mill Pond"), went(1, "c3")]);
        let lines: Vec<(String, &str)> = (few.lines.iter())
            .map(|l| (l.counted(), l.way.as_str()))
            .collect();
        let three = ("\u{d7}3".to_string(), "Low Meadow \u{2192} Mill Pond");
        let one = (String::new(), "Low Meadow \u{2192} c3");
        assert_eq!((lines, few.before), (vec![three, one], 0));
        let names: Vec<String> = (0..MOST + 2).map(|n| format!("field {n}")).collect();
        let many = said(names.iter().map(|n| went(1, n)).collect());
        assert_eq!((many.lines.len(), many.before), (MOST, 2));
        assert!(many.lines[0].way.ends_with("field 2"));
    }

    #[test]
    fn what_a_hand_has_put_down_is_told_once_the_server_has_said_what_it_costs() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
                Duration::from_millis(100),
            ))
            .init_resource::<Assets<Mesh>>()
            .init_resource::<Assets<Image>>()
            .init_resource::<Assets<StandardMaterial>>()
            .init_resource::<WatchStatus>()
            .insert_resource(crate::fonts::UiFonts::for_test())
            .insert_resource(InHeadset(true))
            .insert_resource(HudHead(Some(Transform::from_xyz(0.0, 0.45, 0.76))));
        add_systems(&mut app);
        let mut look = Appearance::parse(&format!(
            "format = {}\ngames = [\"g\"]\n",
            crate::appearance::FORMAT
        ))
        .unwrap();
        look.action_panel = Some(made::look());
        app.insert_resource(Appearances(vec![look]));
        app.world_mut().resource_mut::<Now>().0 = Some(Panel {
            shown: Shown::default(),
            paint: Color::srgb(0.1, 0.6, 0.2),
            bar: None,
            marks: Default::default(),
            playing: true,
            seal: Default::default(),
            end: None,
        });
        app.world_mut().resource_mut::<BoardOutline>().0 = board();
        let mut turn = made::turn();
        made::make(&mut turn, 0);
        {
            let mut watch = app.world_mut().resource_mut::<WatchStatus>();
            watch.table = Some(made::table(9));
            watch.turn = Some(turn);
        }
        app.update();
        let slate = app.world().resource::<TheSlate>().made;
        let seen =
            |app: &App| *app.world().get::<Visibility>(slate.node).unwrap() == Visibility::Visible;
        let run = |app: &mut App, frames: usize| (0..frames).for_each(|_| app.update());
        let pointer = PointerId::Mouse;
        let put_down = |app: &mut App, to: Option<&str>| {
            let to = to.map(String::from);
            app.world_mut().write_message(LetGoOf { pointer, to });
        };

        // Put down, and the server asked: nothing yet.
        put_down(&mut app, Some("b2"));
        run(&mut app, 5);
        assert!(!seen(&app));
        let answered = |app: &mut App, grain: i64| {
            let mut watch = app.world_mut().resource_mut::<WatchStatus>();
            made::answered(watch.turn.as_mut().unwrap(), grain);
        };
        answered(&mut app, 8);
        run(&mut app, 5);
        assert!(seen(&app));
        let said = |app: &mut App| -> Vec<String> {
            let mut all: Vec<String> = app
                .world_mut()
                .query::<&Text>()
                .iter(app.world())
                .map(|t| t.0.clone())
                .collect();
            all.sort();
            all
        };
        // Its kind is on its tile, and there is no heading over it.
        let ox = "Low Meadow \u{2192} Mill Pond";
        assert_eq!(said(&mut app), ["1", "Grain", ox, "Plough Ox"]);
        let at = app.world().get::<Transform>(slate.node).unwrap();
        assert!(at.translation.z < -0.3, "past the far edge: {at:?}");

        // It stays, also while the server is asked about the next one, then tells of that too.
        run(&mut app, 100);
        assert!(seen(&app));
        let mut watch = app.world_mut().resource_mut::<WatchStatus>();
        made::make(watch.turn.as_mut().unwrap(), 1);
        put_down(&mut app, Some("c3"));
        run(&mut app, 5);
        assert!(seen(&app) && said(&mut app).contains(&ox.to_string()));
        answered(&mut app, 6);
        run(&mut app, 5);
        let hen = "Mill Pond \u{2192} c3";
        let both = ["3", "Grain", ox, hen, "Plough Ox", "hen"];
        assert_eq!(said(&mut app), both);

        // Out of the way of a banner, and back after it.
        app.world_mut().resource_mut::<BannerShowing>().0 = true;
        run(&mut app, 5);
        assert!(!seen(&app));
        app.world_mut().resource_mut::<BannerShowing>().0 = false;
        run(&mut app, 5);
        assert!(seen(&app));

        // The last one taken back, it tells of the one before; that too, and there is nothing to tell.
        let back = |app: &mut App| {
            let mut watch = app.world_mut().resource_mut::<WatchStatus>();
            let turn = watch.turn.as_mut().unwrap();
            // What it moved is in hand first, then back where it stood.
            let made = turn.made.len();
            while turn.made.len() == made {
                assert!(turn.back());
            }
            run(app, 5);
        };
        back(&mut app);
        assert!(said(&mut app).contains(&"1".to_string()));
        assert!(seen(&app));
        back(&mut app);
        assert!(!seen(&app));
        // Let go of where it may not go, it moved nothing, and nothing is told.
        put_down(&mut app, None);
        run(&mut app, 10);
        assert!(!seen(&app));

        // The same move of a game with no action panel is told by the board alone.
        for panel in [Some(made::look()), None] {
            let told = panel.is_some();
            app.world_mut().resource_mut::<Appearances>().0[0].action_panel = panel;
            let mut turn = made::turn();
            made::make(&mut turn, 0);
            made::answered(&mut turn, 8);
            app.world_mut().resource_mut::<WatchStatus>().turn = Some(turn);
            put_down(&mut app, Some("b2"));
            run(&mut app, 5);
            assert_eq!(seen(&app), told);
        }
    }
}
