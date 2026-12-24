//! The test room's panel, where the game's panel would be: what may be put, set and fought, what a
//! piece can be seen doing, and the positions kept. In the interface's plain buttons whatever the
//! game's look, for it is a tool. [`sheet`] says what is on it, plain data with no Bevy systems in it;
//! it is drawn again only when that changes, and never while one of its buttons is held down, whose
//! click would be lost.

use bevy::input::ButtonState;
use bevy::input::keyboard::{Key, KeyboardInput};
use bevy::input_focus::tab_navigation::{TabGroup, TabIndex};
use bevy::input_focus::{AutoFocus, FocusedInput, InputFocus};
use bevy::prelude::*;
use bevy::text::EditableText;
use bevy::ui::Pressed;
use bevy::ui_widgets::ScrollArea;
use bevy::window::PrimaryWindow;

use super::{Page, RoomAct, TestRoom, Tool, offered};
use crate::appearance::Appearances;
use crate::browser::{Action, button, buttons, chip, colors, dotted_chip, line, seat_dot};
use crate::families::plain_name;
use crate::fonts::UiFonts;
use crate::game_panel::{MARGIN, WIDTH};
use crate::net::WatchStatus;
use crate::net::api::{ArrangeSetting, ArrangeThing, GameInfo, PieceOnBoard};
use crate::sign_in::text_field;

pub struct PanelPlugin;

impl Plugin for PanelPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Drawn>()
            .add_systems(Startup, spawn_panel)
            .add_systems(Update, (keep_name, fit_panel, draw).chain());
    }
}

#[derive(Component)]
struct RoomPanel;

/// The field a position's name is typed in, and which [`TestRoom::named`] it shows.
#[derive(Component)]
struct NameField(u32);

/// What is on the panel now.
#[derive(Resource, Debug, Default)]
struct Drawn(Option<Vec<Row>>);

/// A line of the panel.
#[derive(Debug, Clone, PartialEq)]
enum Row {
    Title(String),
    Heading(String),
    Words(String, Tone),
    Buttons(Vec<Press>),
    /// A number, one of a kind of piece in an area or a value, with what makes it one less and one more.
    Steps {
        dot: Option<Color>,
        /// What a click on its name does, if anything, and whether that is so already.
        name: (String, Option<(RoomAct, bool)>),
        value: String,
        less: Vec<(String, RoomAct)>,
        more: Vec<(String, RoomAct)>,
    },
    /// Where a position's name is typed: another field for each name given it (`TestRoom::named`).
    Name(u32),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Tone {
    Quiet,
    Warns,
}

/// A button: chosen or not where it is one of several.
#[derive(Debug, Clone, PartialEq)]
struct Press {
    label: String,
    dot: Option<Color>,
    chosen: Option<bool>,
    does: Action,
}

impl Press {
    fn new(label: impl Into<String>, act: RoomAct) -> Press {
        Press {
            label: label.into(),
            dot: None,
            chosen: None,
            does: Action::Room(act),
        }
    }

    fn chip(label: impl Into<String>, act: RoomAct, chosen: bool) -> Press {
        Press {
            chosen: Some(chosen),
            ..Press::new(label, act)
        }
    }

    fn dotted(self, dot: Option<Color>) -> Press {
        Press { dot, ..self }
    }
}

/// From this on a value is stepped by five too.
const BY_FIVE: i64 = 20;

const PAGES: [(&str, Page); 5] = [
    ("Pieces", Page::Pieces),
    ("Values", Page::Values),
    ("Battles", Page::Battles),
    ("Animations", Page::Animations),
    ("Saved", Page::Saved),
];

/// Who is who at the table the room is laid on.
struct Table<'a> {
    info: &'a GameInfo,
    appearances: &'a Appearances,
}

impl Table<'_> {
    /// The paint of a color, where it is anybody's.
    fn paint(&self, color: &str) -> Option<Color> {
        let seat = self.seat_of(color);
        (!color.is_empty()).then(|| {
            self.appearances
                .seat_paint(&self.info.id, color, seat.unwrap_or(1))
        })
    }

    fn seat_of(&self, color: &str) -> Option<u32> {
        let seats = &mut self.info.seats.iter();
        Some(seats.find(|s| s.played().any(|c| c == color))?.seat)
    }

    /// What a color is called: its seat's label; or, where no seat plays it, the heading all of its
    /// things are under, if it is one.
    fn whose(&self, color: &str, things: &[ArrangeThing]) -> String {
        if let Some(seat) = self.seat_of(color) {
            return self.seat_name(seat);
        }
        let mut groups = things.iter().filter(|t| t.color == color).map(|t| &t.group);
        match groups.next() {
            Some(first) if !first.is_empty() && groups.all(|g| g == first) => first.clone(),
            _ if color.is_empty() => "Nobody's".into(),
            _ => color.to_string(),
        }
    }

    fn seat_name(&self, seat: u32) -> String {
        let def = self.info.seats.iter().find(|s| s.seat == seat);
        def.map_or_else(|| format!("Seat {seat}"), |d| plain_name(&d.label).into())
    }

    fn seat_paint(&self, seat: u32) -> Option<Color> {
        let def = self.info.seats.iter().find(|s| s.seat == seat)?;
        let color = def.played().next()?;
        Some(self.appearances.seat_paint(&self.info.id, color, seat))
    }

    /// What a position is called.
    fn place(&self, id: &str) -> String {
        let at = self.info.board.positions.iter().find(|p| p.id == id);
        at.map(|p| p.name.as_str())
            .filter(|name| !name.is_empty())
            .unwrap_or(id)
            .to_string()
    }
}

/// What the panel says; nothing while no room is open.
fn sheet(room: &TestRoom, table: &Table) -> Vec<Row> {
    let Some(laid) = &room.laid else {
        return Vec::new();
    };
    let mut out = vec![
        Row::Title(format!("Test room: {}", plain_name(&table.info.name))),
        Row::Buttons(vec![
            Press::new("Undo", RoomAct::Undo),
            Press::new("Redo", RoomAct::Redo),
            Press::new("Empty the board", RoomAct::Clear),
            Press::new("Start again", RoomAct::StartAgain),
            Press::new("Another map…", RoomAct::AnotherMap),
            Press {
                does: Action::Back,
                ..Press::new("Leave", RoomAct::Undo)
            },
        ]),
        Row::Buttons(
            PAGES
                .iter()
                .map(|(label, page)| Press::chip(*label, RoomAct::Page(*page), room.page == *page))
                .collect(),
        ),
    ];
    if let Some(problem) = &room.problem {
        out.push(Row::Words(problem.clone(), Tone::Warns));
    }
    match room.page {
        Page::Pieces => pieces(room, table, &mut out),
        Page::Values => values(room, &laid.kit.settings, laid.seat, table, &mut out),
        Page::Battles => battles(room, table, &mut out),
        Page::Animations => animations(room, table, &mut out),
        Page::Saved => positions(room, table, &mut out),
    }
    out
}

fn quiet(words: impl Into<String>) -> Row {
    Row::Words(words.into(), Tone::Quiet)
}

fn pieces(room: &TestRoom, table: &Table, out: &mut Vec<Row>) {
    let things = room.kit().map_or(&[][..], |k| &k.things);
    let mut whose: Vec<&str> = Vec::new();
    for thing in things {
        if !whose.contains(&thing.color.as_str()) {
            whose.push(&thing.color);
        }
    }
    let chosen = room.whose.as_deref().filter(|w| whose.contains(w));
    let Some(chosen) = chosen.or(whose.first().copied()) else {
        out.push(quiet("There is nothing to put on this board."));
        return;
    };
    out.push(Row::Buttons(vec![
        Press::chip(
            "Choose and move",
            RoomAct::Tool(Tool::Choose),
            room.tool == Tool::Choose,
        ),
        Press::chip(
            "Take off",
            RoomAct::Tool(Tool::TakeOff),
            room.tool == Tool::TakeOff,
        ),
    ]));
    let held = |t: &&ArrangeThing| matches!(&room.tool, Tool::Put { thing, color } if *thing == t.id && *color == t.color);
    out.push(quiet(match (&room.tool, things.iter().find(held)) {
        (Tool::TakeOff, _) => "Click what to take off the board.".to_string(),
        (_, Some(thing)) => format!("Click the board to put down: {}.", thing.label),
        _ => "Click an area to choose it. Drag a piece to move it.".into(),
    }));
    area(room, table, out);
    out.push(Row::Heading("Put on the board".into()));
    out.push(Row::Buttons(
        whose
            .iter()
            .map(|c| {
                let act = RoomAct::Whose(c.to_string());
                Press::chip(table.whose(c, things), act, *c == chosen).dotted(table.paint(c))
            })
            .collect(),
    ));
    let mut groups: Vec<(&str, Vec<Press>)> = Vec::new();
    for thing in things.iter().filter(|t| t.color == chosen) {
        let label = match thing.left {
            Some(left) => format!("{} ({left})", thing.label),
            None => thing.label.clone(),
        };
        let put = Tool::Put {
            thing: thing.id.clone(),
            color: thing.color.clone(),
        };
        let press = Press::chip(label, RoomAct::Tool(put.clone()), room.tool == put);
        match groups.iter_mut().find(|(g, _)| *g == thing.group) {
            Some((_, list)) => list.push(press),
            None => groups.push((&thing.group, vec![press])),
        }
    }
    // One heading says nothing the chip over it does not.
    let alone = groups.len() == 1;
    for (group, list) in groups {
        if !group.is_empty() && !alone {
            out.push(quiet(group));
        }
        out.push(Row::Buttons(list));
    }
}

/// What stands in the area chosen, with one more or one fewer of each.
fn area(room: &TestRoom, table: &Table, out: &mut Vec<Row>) {
    let (Some(at), Some(laid)) = (&room.at, &room.laid) else {
        return;
    };
    out.push(Row::Heading(table.place(at)));
    let mut kinds: Vec<(PieceOnBoard, usize)> = Vec::new();
    for piece in room.here() {
        match kinds.iter_mut().find(|(p, _)| *p == piece) {
            Some((_, n)) => *n += 1,
            None => kinds.push((piece, 1)),
        }
    }
    let marks = laid.state.badges().remove(at).unwrap_or_default();
    let steps = |thing: &ArrangeThing, value: String, name: Option<(RoomAct, bool)>| {
        let (id, color) = (thing.id.clone(), thing.color.clone());
        let fewer = RoomAct::Fewer {
            thing: id.clone(),
            color: color.clone(),
        };
        let more = RoomAct::More { thing: id, color };
        Row::Steps {
            dot: table.paint(&thing.color),
            name: (thing.label.clone(), name),
            value,
            less: vec![("−".into(), fewer)],
            more: vec![("+".into(), more)],
        }
    };
    let before = out.len();
    for (piece, n) in kinds {
        if let Some(thing) = room.thing_of(&piece) {
            let chosen = room.actor.as_ref() == Some(&piece);
            let act = (RoomAct::Actor(piece), chosen);
            out.push(steps(thing, n.to_string(), Some(act)));
        }
    }
    for thing in marks.iter().filter_map(|m| room.thing_marked(m)) {
        let mut row = steps(thing, String::new(), None);
        if let Row::Steps { more, .. } = &mut row {
            more.clear();
        }
        out.push(row);
    }
    if out.len() == before {
        out.push(quiet("Nothing is here."));
    }
}

fn values(
    room: &TestRoom,
    settings: &[ArrangeSetting],
    turn: u32,
    table: &Table,
    out: &mut Vec<Row>,
) {
    out.push(Row::Heading("Whose turn it is".into()));
    let seat_chip = |seat: u32, act: RoomAct, chosen: bool| {
        Press::chip(table.seat_name(seat), act, chosen).dotted(table.seat_paint(seat))
    };
    let seats: Vec<u32> = table.info.seats.iter().map(|s| s.seat).collect();
    out.push(Row::Buttons(
        seats
            .iter()
            .map(|s| seat_chip(*s, RoomAct::Turn(*s), *s == turn))
            .collect(),
    ));
    out.push(Row::Heading("Values".into()));
    let mut whose = Vec::new();
    if settings.iter().any(|s| s.seat == 0) {
        whose.push(Press::chip(
            "The game",
            RoomAct::Values(0),
            room.values == 0,
        ));
    }
    let of_a_seat = |seat: &&u32| settings.iter().any(|s| s.seat == **seat);
    whose.extend(
        seats
            .iter()
            .filter(of_a_seat)
            .map(|s| seat_chip(*s, RoomAct::Values(*s), room.values == *s)),
    );
    out.push(Row::Buttons(whose.clone()));
    let mut group = "";
    for setting in settings.iter().filter(|s| s.seat == room.values) {
        if setting.group != group {
            group = &setting.group;
            out.push(quiet(group));
        }
        // What is only on or off stands together, as many to a line as there is room for.
        match (value(setting), out.last_mut()) {
            (Row::Buttons(more), Some(Row::Buttons(row))) if row != &whose => row.extend(more),
            (row, _) => out.push(row),
        }
    }
}

/// A value: one that is only on or off is a chip, any other a number to step.
fn value(s: &ArrangeSetting) -> Row {
    let set = |value: i64| RoomAct::Set {
        setting: s.id.clone(),
        seat: s.seat,
        value,
    };
    if s.most == 1 {
        let on = s.value != 0;
        return Row::Buttons(vec![Press::chip(&*s.label, set(i64::from(!on)), on)]);
    }
    let by = |step: i64| set((s.value + step).clamp(0, s.most));
    let mut less = vec![("−".to_string(), by(-1))];
    let mut more = vec![("+".to_string(), by(1))];
    if s.most >= BY_FIVE {
        less.insert(0, ("−5".into(), by(-5)));
        more.push(("+5".into(), by(5)));
    }
    Row::Steps {
        dot: None,
        name: (s.label.clone(), None),
        value: s.value.to_string(),
        less,
        more,
    }
}

fn battles(room: &TestRoom, table: &Table, out: &mut Vec<Row>) {
    let fights = room.kit().map_or(&[][..], |k| &k.fights);
    if room.fought.is_some() {
        out.push(Row::Buttons(vec![Press::new(
            "Fight the last one again",
            RoomAct::FightAgain,
        )]));
    }
    if fights.is_empty() {
        out.push(quiet(
            "No battle can be fought. Put the pieces of two sides in one area.",
        ));
        return;
    }
    out.push(quiet(
        "A battle is played out from here, each choice in it made at random. Undo goes back to before it.",
    ));
    let (mut here, mut elsewhere) = (Vec::new(), Vec::new());
    for fight in fights {
        let press = Press::new(&*fight.label, RoomAct::Fight(fight.id.clone()))
            .dotted(table.seat_paint(fight.seat));
        if room.at.as_deref() == Some(&*fight.at) {
            here.push(press);
        } else {
            elsewhere.push(press);
        }
    }
    if let Some(at) = room.at.as_ref().filter(|_| !here.is_empty()) {
        out.push(Row::Heading(table.place(at)));
        out.push(Row::Buttons(here));
        if !elsewhere.is_empty() {
            out.push(Row::Heading("Elsewhere".into()));
        }
    }
    if !elsewhere.is_empty() {
        out.push(Row::Buttons(elsewhere));
    }
}

fn animations(room: &TestRoom, table: &Table, out: &mut Vec<Row>) {
    let mut kinds: Vec<PieceOnBoard> = Vec::new();
    for piece in room.here() {
        if !kinds.contains(&piece) {
            kinds.push(piece);
        }
    }
    let Some(at) = room.at.as_ref().filter(|_| !kinds.is_empty()) else {
        out.push(quiet("Click a piece on the board to see what it can do."));
        return;
    };
    out.push(Row::Heading(table.place(at)));
    let name = |p: &PieceOnBoard| {
        room.thing_of(p)
            .map_or_else(|| p.piece.clone(), |t| t.label.clone())
    };
    out.push(Row::Buttons(
        kinds
            .iter()
            .map(|p| {
                let chosen = room.actor.as_ref() == Some(p);
                Press::chip(name(p), RoomAct::Actor(p.clone()), chosen)
                    .dotted(table.paint(&p.color))
            })
            .collect(),
    ));
    let scenes = offered(room, table.appearances);
    if scenes.is_empty() {
        out.push(quiet("Choose one of them."));
        return;
    }
    out.push(Row::Heading("Play".into()));
    out.push(Row::Buttons(
        scenes
            .into_iter()
            .map(|(label, scene)| Press::new(label, RoomAct::Scene(scene)))
            .collect(),
    ));
}

fn positions(room: &TestRoom, table: &Table, out: &mut Vec<Row>) {
    out.push(Row::Heading("Play from this position".into()));
    out.push(Row::Buttons(
        table
            .info
            .seats
            .iter()
            .map(|s| {
                let act = RoomAct::PlayAs(s.seat);
                Press::chip(table.seat_name(s.seat), act, room.play_as == s.seat)
                    .dotted(table.seat_paint(s.seat))
            })
            .collect(),
    ));
    out.push(Row::Buttons(vec![
        Press::new("Play bots", RoomAct::Play { alone: false }),
        Press::new("Play every seat", RoomAct::Play { alone: true }),
    ]));
    out.push(Row::Heading("Save this position".into()));
    out.push(Row::Name(room.named));
    out.push(Row::Buttons(vec![Press::new("Save", RoomAct::Save)]));
    if let Some(note) = &room.note {
        out.push(quiet(note));
    }
    kept(room, out);
}

/// The positions kept, each with what may be done with it.
fn kept(room: &TestRoom, out: &mut Vec<Row>) {
    if room.kept.is_empty() {
        out.push(quiet("No position is saved yet."));
        return;
    }
    let mut game = None;
    for (path, kept) in &room.kept {
        if game != Some(&kept.game_name) {
            game = Some(&kept.game_name);
            out.push(Row::Heading(format!("Saved: {}", kept.game_name)));
        }
        let mut row = vec![Press::new(&*kept.name, RoomAct::Load(path.clone()))];
        if room.deleting.as_ref() == Some(path) {
            row.push(Press::new("Delete it", RoomAct::Delete(path.clone())));
            row.push(Press::new("Keep it", RoomAct::Deleting(None)));
        } else {
            row.push(Press::new("Delete…", RoomAct::Deleting(Some(path.clone()))));
        }
        out.push(Row::Buttons(row));
    }
}

/// The main screen's list of the test rooms to open: a game's, by its id and name, and the positions
/// kept.
pub(crate) fn entry(
    area: &mut ChildSpawnerCommands,
    f: &UiFonts,
    games: &[(String, String)],
    room: &TestRoom,
) {
    let mut rows = vec![
        quiet(
            "A board with no game on it: put pieces anywhere, fight battles, play animations, and \
             save a position to play from.",
        ),
        Row::Heading("Open the test room of".into()),
        Row::Buttons(
            games
                .iter()
                .map(|(id, name)| {
                    let (def_id, name) = (id.clone(), name.clone());
                    Press::new(name.clone(), RoomAct::SetUp { def_id, name })
                })
                .collect(),
        ),
    ];
    if room.left.is_some() {
        let back = Press::new("Back to the position you left", RoomAct::Return);
        rows.push(Row::Buttons(vec![back]));
    }
    if let Some(note) = &room.note {
        rows.push(Row::Words(note.clone(), Tone::Warns));
    }
    kept(room, &mut rows);
    for row in &rows {
        draw_row(area, f, row, ("", false));
    }
}

fn spawn_panel(mut commands: Commands) {
    commands.spawn((
        Name::new("Test room"),
        RoomPanel,
        TabGroup::new(0),
        ScrollArea,
        Node {
            display: Display::None,
            position_type: PositionType::Absolute,
            left: px(MARGIN),
            top: px(MARGIN),
            width: px(WIDTH),
            flex_direction: FlexDirection::Column,
            padding: UiRect::all(px(14)),
            row_gap: px(8),
            border_radius: BorderRadius::all(px(10)),
            overflow: Overflow::scroll_y(),
            ..default()
        },
        BackgroundColor(colors::PANEL),
    ));
}

/// It scrolls rather than run past the window; hung in a headset's world it is as tall as it is.
fn fit_panel(
    windows: Query<&Window, With<PrimaryWindow>>,
    panel: Single<(&mut Node, Has<UiTargetCamera>), With<RoomPanel>>,
) {
    let (mut node, hung) = panel.into_inner();
    let wanted = match windows.single() {
        Ok(window) if !hung => px(crate::game_panel::tallest(window.height())),
        _ => Val::Auto,
    };
    if node.max_height != wanted {
        node.max_height = wanted;
    }
}

/// The name typed is kept without drawing the panel again; not over one given since the field was
/// drawn, which the next will show.
fn keep_name(field: Query<(&EditableText, &NameField)>, mut room: ResMut<TestRoom>) {
    let Some((text, _)) = field.single().ok().filter(|(_, f)| f.0 == room.named) else {
        return;
    };
    let typed = text.value().to_string();
    if room.name != typed {
        room.bypass_change_detection().name = typed;
    }
}

#[expect(
    clippy::too_many_arguments,
    reason = "a Bevy system takes what it reads as parameters"
)]
fn draw(
    mut commands: Commands,
    (room, watch): (Res<TestRoom>, Res<WatchStatus>),
    fonts: Res<UiFonts>,
    appearances: Res<Appearances>,
    focus: Option<Res<InputFocus>>,
    panel: Single<(Entity, &mut Node, &mut ScrollPosition), With<RoomPanel>>,
    pressed: Query<(), (With<Pressed>, With<Action>)>,
    typing: Query<(), With<NameField>>,
    mut drawn: ResMut<Drawn>,
    (mut page, mut stale): (Local<Page>, Local<bool>),
) {
    *stale |= room.is_changed() || watch.is_changed();
    if !*stale || !pressed.is_empty() {
        return;
    }
    *stale = false;
    let (panel, mut node, mut scroll) = panel.into_inner();
    let open = room.is_open(watch.id());
    let table = watch.table.as_ref().filter(|_| open);
    let rows = table.map_or_else(Vec::new, |t| {
        let table = Table {
            info: &t.info,
            appearances: &appearances,
        };
        sheet(&room, &table)
    });
    let display = if rows.is_empty() {
        Display::None
    } else {
        Display::Flex
    };
    if node.display != display {
        node.display = display;
    }
    if drawn.0.as_ref() == Some(&rows) {
        return;
    }
    // Another page is read from its top.
    if *page != room.page {
        *page = room.page;
        scroll.0 = Vec2::ZERO;
    }
    let typed = focus
        .and_then(|f| f.get())
        .is_some_and(|entity| typing.contains(entity));
    commands
        .entity(panel)
        .despawn_related::<Children>()
        .with_children(|p| {
            for row in &rows {
                draw_row(p, &fonts, row, (&room.name, typed));
            }
        });
    drawn.0 = Some(rows);
}

fn draw_row(p: &mut ChildSpawnerCommands, f: &UiFonts, row: &Row, (name, typed): (&str, bool)) {
    match row {
        Row::Title(words) => {
            p.spawn(line(f.semibold(17.0), colors::TEXT, words));
        }
        Row::Heading(words) => {
            p.spawn((
                line(f.semibold(14.0), colors::TEXT, words),
                Node {
                    margin: UiRect::top(px(6)),
                    ..default()
                },
            ));
        }
        Row::Words(words, tone) => {
            let paint = match tone {
                Tone::Quiet => colors::MUTED,
                Tone::Warns => colors::WARN,
            };
            p.spawn(line(f.regular(13.0), paint, words));
        }
        Row::Buttons(presses) => {
            p.spawn(buttons()).with_children(|row| {
                for press in presses {
                    let does = press.does.clone();
                    let chosen = press.chosen.unwrap_or(false);
                    row.spawn(dotted_chip(f, &press.label, does, chosen, press.dot));
                }
            });
        }
        Row::Steps {
            dot,
            name: (name, does),
            value,
            less,
            more,
        } => {
            p.spawn(Node {
                column_gap: px(6),
                align_items: AlignItems::Center,
                ..default()
            })
            .with_children(|row| {
                if let Some(dot) = dot {
                    row.spawn(seat_dot(*dot, 12.0));
                }
                row.spawn(Node {
                    flex_grow: 1.0,
                    flex_basis: px(0),
                    ..default()
                })
                .with_children(|cell| match does {
                    Some((act, chosen)) => {
                        cell.spawn(chip(f, name, Action::Room(act.clone()), *chosen));
                    }
                    None => {
                        cell.spawn(line(f.regular(14.0), colors::TEXT, name));
                    }
                });
                for (label, act) in less {
                    row.spawn(button(f, label, Action::Room(act.clone())));
                }
                if !value.is_empty() {
                    row.spawn((
                        line(f.semibold(14.0), colors::TEXT, value),
                        TextLayout::justify(Justify::Center),
                        Node {
                            min_width: px(24),
                            ..default()
                        },
                    ));
                }
                for (label, act) in more {
                    row.spawn(button(f, label, Action::Room(act.clone())));
                }
            });
        }
        Row::Name(given) => {
            let mut field = p.spawn((NameField(*given), text_field(f, name), TabIndex(0)));
            field.observe(on_name_key);
            if typed {
                field.insert(AutoFocus);
            }
        }
    }
}

/// Enter in the field keeps the position, as the button under it does.
fn on_name_key(
    mut key: On<FocusedInput<KeyboardInput>>,
    watch: Res<WatchStatus>,
    mut room: ResMut<TestRoom>,
) {
    if key.input.state != ButtonState::Pressed || key.input.logical_key != Key::Enter {
        return;
    }
    key.propagate(false);
    if let Some(table) = &watch.table {
        room.save(plain_name(&table.info.name));
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{laid, opened};
    use super::*;
    use crate::net::Net;
    use crate::test_room::saved::Kept;

    fn info() -> GameInfo {
        crate::table::tests::table(0).info
    }

    fn on(room: &TestRoom) -> Vec<Row> {
        let info = info();
        let appearances = Appearances::default();
        let table = Table {
            info: &info,
            appearances: &appearances,
        };
        sheet(room, &table)
    }

    /// Every button on it, by its words.
    fn presses(rows: &[Row]) -> Vec<(String, Option<bool>)> {
        let of = |row: &Row| match row {
            Row::Buttons(b) => b.iter().map(|p| (p.label.clone(), p.chosen)).collect(),
            _ => Vec::new(),
        };
        rows.iter().flat_map(of).collect()
    }

    fn offers(rows: &[Row], label: &str) -> Option<Option<bool>> {
        let of = |(l, chosen): (String, Option<bool>)| (l == label).then_some(chosen);
        presses(rows).into_iter().find_map(of)
    }

    #[test]
    fn what_may_be_put_is_listed_by_whose_it_is() {
        assert!(on(&TestRoom::default()).is_empty());
        let mut room = opened(laid(2, 0));
        let rows = on(&room);
        assert_eq!(rows[0], Row::Title("Test room: A game".into()));
        assert_eq!(offers(&rows, "Red"), Some(Some(true)), "a seat's label");
        assert_eq!(offers(&rows, "On the map"), Some(Some(false)), "nobody's");
        assert_eq!(offers(&rows, "Rider (3)"), Some(Some(false)));
        assert_eq!(offers(&rows, "Bridge"), None);

        room.whose = Some(String::new());
        room.tool = Tool::Put {
            thing: "bridge".into(),
            color: String::new(),
        };
        let rows = on(&room);
        assert_eq!(offers(&rows, "Bridge"), Some(Some(true)), "no end of them");
        let says = quiet("Click the board to put down: Bridge.");
        assert!(rows.contains(&says), "{rows:?}");
    }

    #[test]
    fn the_area_chosen_says_what_is_there() {
        let mut room = opened(laid(2, 0));
        room.click("ford", None);
        assert!(on(&room).contains(&quiet("Nothing is here.")));
        room.click("mill", None);
        let steps: Vec<_> = on(&room)
            .into_iter()
            .filter_map(|row| match row {
                Row::Steps {
                    name, value, more, ..
                } => Some((name.0, value, more.len())),
                _ => None,
            })
            .collect();
        let rider = ("Rider".to_string(), "2".to_string(), 1);
        // One of a mark at a position is all there may be.
        let bridge = ("Bridge".to_string(), String::new(), 0);
        assert_eq!(steps, [rider, bridge]);
    }

    #[test]
    fn a_value_is_stepped_within_what_it_may_be() {
        let mut room = opened(laid(1, 3));
        room.page = Page::Values;
        let values = |row: &Row| match row {
            Row::Steps { less, more, .. } => less
                .iter()
                .chain(more)
                .map(|(label, act)| match act {
                    RoomAct::Set { value, .. } => (label.clone(), *value),
                    other => panic!("{other:?}"),
                })
                .collect(),
            _ => Vec::new(),
        };
        let steps: Vec<(String, i64)> = on(&room).iter().flat_map(values).collect();
        let steps: Vec<_> = steps.iter().map(|(l, v)| (l.as_str(), *v)).collect();
        assert_eq!(steps, [("−5", 0), ("−", 2), ("+", 4), ("+5", 8)]);
        // Whose turn it is, and whose values: a seat's own are on its own page.
        let rows = on(&room);
        assert_eq!(offers(&rows, "The game"), Some(Some(true)));
        assert_eq!(offers(&rows, "Flag"), None);
        assert_eq!(offers(&rows, "Blue"), Some(Some(true)), "it is their turn");
        room.values = 1;
        assert_eq!(offers(&on(&room), "Flag"), Some(Some(false)));
        // What is on or off stands together, apart from the seats.
        let settings = &mut room.laid.as_mut().unwrap().kit.settings;
        let horn = ArrangeSetting {
            id: "horn".into(),
            label: "Horn".into(),
            ..settings[1].clone()
        };
        settings.push(horn);
        let both =
            |row: &Row| matches!(row, Row::Buttons(b) if b.len() == 2 && b[0].label == "Flag");
        assert!(on(&room).iter().any(both));
    }

    #[test]
    fn the_battles_of_the_area_chosen_come_first() {
        let mut room = opened(laid(1, 0));
        room.page = Page::Battles;
        assert!(offers(&on(&room), "Red attacks Blue").is_some());
        let there = Row::Heading("mill".into());
        assert!(!on(&room).contains(&there));
        room.at = Some("mill".into());
        assert!(on(&room).contains(&there));
        room.laid.as_mut().unwrap().kit.fights.clear();
        let none = |row: &Row| matches!(row, Row::Words(w, _) if w.starts_with("No battle"));
        assert!(on(&room).iter().any(none));
    }

    #[test]
    fn a_position_is_deleted_only_when_asked_twice() {
        let mut room = opened(laid(1, 0));
        room.page = Page::Saved;
        let path = std::path::PathBuf::from("ford.json");
        let kept = Kept::new("The ford", ("g", "A game"), 1, serde_json::Value::Null);
        room.kept = vec![(path.clone(), kept)];
        let rows = on(&room);
        assert!(offers(&rows, "The ford").is_some() && offers(&rows, "Delete…").is_some());
        assert_eq!(offers(&rows, "Delete it"), None);
        room.deleting = Some(path);
        assert!(offers(&on(&room), "Delete it").is_some());
    }

    /// Drawn again only as what it says changes, and never under a button held down.
    #[test]
    fn the_panel_keeps_its_buttons_while_one_is_held() {
        let (net, _requests) = Net::for_test();
        let mut watch = WatchStatus::default();
        let id = watch.start_for_test();
        watch.table = Some(crate::table::tests::table(0));
        let mut room = TestRoom::default();
        room.opened(id, laid(1, 0));
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .insert_resource(net)
            .insert_resource(watch)
            .insert_resource(room)
            .insert_resource(UiFonts::for_test())
            .init_resource::<Appearances>()
            .add_plugins(PanelPlugin);
        app.update();
        let find = |app: &mut App| {
            let mut q = app.world_mut().query::<(Entity, &Action)>();
            let undo = Action::Room(RoomAct::Undo);
            q.iter(app.world())
                .find_map(|(e, a)| (*a == undo).then_some(e))
        };
        let first = find(&mut app).expect("it is drawn");
        // Nothing of it changes: the same buttons.
        app.world_mut().resource_mut::<TestRoom>().asked += 1;
        app.update();
        assert_eq!(find(&mut app), Some(first));
        // It does, with one held down: not until it is let go.
        app.world_mut().entity_mut(first).insert(Pressed);
        app.world_mut().resource_mut::<TestRoom>().page = Page::Values;
        app.update();
        assert_eq!(find(&mut app), Some(first));
        app.world_mut().entity_mut(first).remove::<Pressed>();
        app.update();
        let second = find(&mut app).unwrap();
        assert_ne!(second, first);
        // The field takes what is typed as the name, until another is given.
        app.world_mut().resource_mut::<TestRoom>().page = Page::Saved;
        app.update();
        let fields = |app: &mut App| {
            let mut q = app
                .world_mut()
                .query_filtered::<(Entity, &EditableText), (With<NameField>, With<TabIndex>)>();
            let of = |(e, t): (Entity, &EditableText)| (e, t.value().to_string());
            q.iter(app.world()).map(of).collect::<Vec<_>>()
        };
        let field = fields(&mut app)[0].0;
        let typed = EditableText::new("The ford");
        app.world_mut().entity_mut(field).insert(typed);
        app.update();
        assert_eq!(app.world().resource::<TestRoom>().name, "The ford");
        assert_eq!(fields(&mut app), [(field, "The ford".to_string())]);
        let mut room = app.world_mut().resource_mut::<TestRoom>();
        room.name = "The mill".into();
        room.named += 1;
        app.update();
        assert_eq!(app.world().resource::<TestRoom>().name, "The mill");
        assert_eq!(fields(&mut app)[0].1, "The mill");
        // Another watch: it goes.
        app.world_mut()
            .resource_mut::<WatchStatus>()
            .start_for_test();
        app.update();
        assert_eq!(find(&mut app), None);
    }
}
