//! The plaque over the action panel that says what the turn asks, where the game's panel stands
//! aside while the game is played (`game_panel::Aside`): what the game's panel said of the
//! player's turn (`game_panel::turn_words`: a problem with the move first, in a warning's paint,
//! then what the player is asked, in the game's words where it has them, the move so far, what
//! an action chosen asks next), or, while another seat plays, what the server says that seat is
//! asked, quieter: its paint and label, "is asked:" and the server's words in quotation marks,
//! for they are written to that seat and its "you" is not the player; or where they are long,
//! its label and "to play" alone (`of_another`). A spectator has the plaque alone, where the
//! panel would stand. While the server is asked what may be played next, it keeps what it said,
//! so it does not blink between two selections.
//!
//! It stands centred over the bar, its bottom over whatever stands highest over the bar's top
//! edge (the crest, or the ledge while a row of choices is open: it rises and falls with it),
//! over the plain card where the look has no bar, and alone a margin over the window's bottom
//! where no panel shows. It fades in rising a little, and out. It only shows: nothing of
//! it is picked, and clicks pass through it to the table.
//!
//! It is drawn in the look's own art where the bar's look has a `plaque` (format 49: cut in
//! nine, `plaque_cut`; its words `plaque_inset` in from its edges, lettered in `plaque_ink` in the
//! bar's `face`), else as a plain dark box. Its sizes are at a window 1080 pixels tall and follow
//! the bar's scale. [`scale`], [`lift`] and [`of_another`] have no Bevy systems in them.

use bevy::picking::Pickable;
use bevy::prelude::*;
use bevy::window::PrimaryWindow;

use super::{ActionBar, Now, Pictures, bar};
use crate::appearance::{Appearances, BarLook, Face};
use crate::browser::colors;
use crate::fonts::UiFonts;
use crate::game_panel;
use crate::net::WatchStatus;
use crate::panel_art::{INK, ease_out, sliced};
use crate::play::Stage;
use crate::spread;

/// The words' type and the type of a problem with the move, at a window 1080 pixels tall.
pub const TYPE: f32 = 17.0;
pub const PROBLEM_TYPE: f32 = 15.0;
/// The plaque's least width, and the most where the bar is narrower (or there is none).
pub const LEAST: f32 = 240.0;
pub const WIDEST: f32 = 560.0;
/// How far over what stands highest over the bar it stands.
pub const OVER: f32 = 6.0;
/// How far it rises as it fades in.
pub const RISE: f32 = 6.0;
/// The longest the server's words for another seat are said in quotation marks (two lines of
/// the plaque at the most, with the seat's label); longer, only whose turn it is.
pub const QUOTED_LONGEST: usize = 80;
/// The dot in the paint of the seat on impulse, before its label, and the room after it.
pub const DOT: f32 = 12.0;
pub const DOT_GAP: f32 = 8.0;
/// How fast it fades in and out (`bar::approach`).
pub const FADE_RATE: f32 = 14.0;
/// How bright its art is drawn while another seat plays, as the bar's frame then, and a little
/// colder; and the plain box's ground.
const QUIET: f32 = 0.72;
const QUIET_COLD: f32 = 0.3;
const PLAIN: Color = Color::srgba(0.07, 0.08, 0.10, 0.92);
/// A line's height against its type's size (Bevy's).
const LINE: f32 = 1.2;
/// The room between the plaque's edges and its words without a look of its own.
const PLAIN_INSET: [f32; 4] = [24.0, 10.0, 24.0, 10.0];

/// How tall a plaque of one line is at scale 1: a line of its words and the room over and under
/// them.
pub fn one_line(look: Option<&BarLook>) -> f32 {
    let inset = look.map_or(PLAIN_INSET, |l| l.plaque_inset);
    TYPE * LINE + inset[1] + inset[3]
}

/// What the plaque says now: nothing where the game's panel shows, or where nothing is asked.
#[derive(Resource, Debug, Default, Clone, PartialEq)]
pub struct Asked(pub Option<Asking>);

/// What the plaque says, and how it is drawn.
#[derive(Debug, Clone, PartialEq)]
pub struct Asking {
    /// A problem with the move, said first.
    pub problem: Option<String>,
    /// What is asked.
    pub words: String,
    /// Whose impulse it is, where it is another seat's: its paint and label, before the words.
    pub seat: Option<(Color, String)>,
    /// The look's bar, whose plaque and lettering it is drawn with; plain without one.
    pub look: Option<BarLook>,
}

/// The plaque's root: a strip across the window as wide as the panel's, the plaque centred in
/// it.
#[derive(Component)]
pub struct PlaqueRoot;

/// The plaque itself, in the root.
#[derive(Component)]
pub struct Plaque;

/// A line of the plaque's words (the problem, or what is asked): no wider than the plaque may
/// be less its sides (`inset`, its padding and border), in pixels ([`place`]). In a percentage
/// of the plaque, the words were reckoned on one line while the plaque's height was found (its
/// width not known yet), and the plaque stayed one line tall as they wrapped onto two.
#[derive(Component, Debug, Clone, Copy)]
pub struct PlaqueLine {
    pub inset: f32,
}

/// How far the plaque is faded in, and what it was last drawn for (and at what scale).
#[derive(Component, Debug, Default)]
pub struct PlaqueState {
    pub shown: f32,
    drawn: Option<(Asking, u32)>,
}

/// A part's own paints, which its fade multiplies.
#[derive(Component, Debug, Default, Clone, Copy)]
pub(super) struct Fades {
    image: Option<Color>,
    background: Option<Color>,
    border: Option<Color>,
    text: Option<Color>,
    shadow: Option<Color>,
}

pub(super) fn spawn_root(mut commands: Commands) {
    commands.spawn((
        Name::new("Action panel's plaque"),
        PlaqueRoot,
        PlaqueState::default(),
        crate::login::MainOnly,
        Pickable::IGNORE,
        Node {
            display: Display::None,
            position_type: PositionType::Absolute,
            left: px(super::LEFT),
            right: px(game_panel::MARGIN),
            bottom: px(super::BOTTOM),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Center,
            ..default()
        },
        UiTransform::default(),
    ));
}

/// What the plaque says of the watch as it is ([`Asked`]); `None` to keep what it says (the
/// server is asked what may be played next).
fn asking(watching: &WatchStatus, appearances: &Appearances) -> Option<Option<Asking>> {
    let Some(table) = watching.table.as_ref() else {
        return Some(None);
    };
    if !game_panel::stands_aside(watching, appearances) {
        return Some(None);
    }
    let look = appearances
        .for_game(&table.info.id)
        .and_then(|l| l.action_panel.as_ref())
        .and_then(|p| p.bar.clone());
    if let Some(turn) = &watching.turn {
        let told = game_panel::turn_words(table, turn, appearances);
        if told.hint.is_empty() && told.problem.is_none() {
            return (turn.stage != Stage::Asking).then_some(None);
        }
        return Some(Some(Asking {
            problem: told.problem,
            words: told.hint,
            seat: None,
            look,
        }));
    }
    let Some(words) = game_panel::asked(table) else {
        return Some(None);
    };
    let seat = table
        .state
        .impulse_seat
        .and_then(|n| table.info.seats.iter().find(|s| s.seat == n));
    let seat = seat.map(|s| {
        let paint = appearances.seat_paint(&table.info.id, &s.color, s.seat);
        (paint, s.label.clone())
    });
    Some(Some(Asking {
        problem: None,
        words: words.to_string(),
        seat,
        look,
    }))
}

/// Reads what the plaque says: nothing while something is spread over the window, which says
/// its own words.
pub(super) fn read(
    watching: Res<WatchStatus>,
    appearances: Option<Res<Appearances>>,
    spread: Res<spread::Open>,
    mut asked: ResMut<Asked>,
) {
    let next = match appearances.as_deref() {
        Some(_) if spread.darkens() => Some(None),
        Some(appearances) => asking(&watching, appearances),
        None => Some(None),
    };
    match next {
        Some(next) => {
            asked.set_if_neq(Asked(next));
        }
        // What another seat was asked is not kept into the player's turn.
        None if asked.0.as_ref().is_some_and(|a| a.seat.is_some()) => {
            asked.set_if_neq(Asked(None));
        }
        None => {}
    }
}

/// The scale the plaque is drawn at: the bar's where it shows, else the window's as the bar's
/// would be (`bar::fit`).
pub fn scale(bar: f32, height: f32) -> f32 {
    if bar > 0.0 {
        bar
    } else {
        bar::fit(height, 0.0, &[])
    }
}

/// How far over the bar's bottom the plaque's bottom stands, in logical pixels: over the bar's
/// frame (`frame` tall), what stands highest over its top edge (the crest, `crest` out of it, or
/// the ledge, `ledge` out of it while a row of choices is open), and `OVER`; over the plain card
/// (`card` tall) the same; else nothing, the plaque alone.
pub fn lift(frame: Option<f32>, crest: f32, ledge: f32, card: Option<f32>, s: f32) -> f32 {
    match (frame, card) {
        (Some(frame), _) => frame + crest.max(ledge) + OVER * s,
        (None, Some(card)) => card + OVER * s,
        (None, None) => 0.0,
    }
}

/// Draws the plaque again when what it says or its scale changed.
#[expect(
    clippy::too_many_arguments,
    reason = "a Bevy system takes what it reads as parameters"
)]
pub(super) fn build(
    mut commands: Commands,
    asked: Res<Asked>,
    built: Res<bar::Built>,
    fonts: Option<Res<UiFonts>>,
    server: Option<Res<AssetServer>>,
    windows: Query<&Window, With<PrimaryWindow>>,
    mut pictures: ResMut<Pictures>,
    root: Single<(Entity, &mut PlaqueState), With<PlaqueRoot>>,
) {
    let (root, mut shown) = root.into_inner();
    let Some(asking) = &asked.0 else {
        return;
    };
    let Some(fonts) = fonts.as_deref() else {
        return;
    };
    let height = windows.single().map_or(1080.0, |w| w.height());
    let s = scale(built.scale, height);
    let key = (asking.clone(), (s * 1000.0).round() as u32);
    if shown.drawn.as_ref() == Some(&key) {
        return;
    }
    if shown.drawn.is_none() {
        // New: it fades in.
        shown.shown = 0.0;
    }
    shown.drawn = Some(key);
    let server = server.as_deref();
    let mut picture = |file: &str| pictures.get(server, file);
    commands.entity(root).despawn_related::<Children>();
    spawn_plaque(&mut commands, root, asking, fonts, s, &mut picture);
}

/// The plaque under `root`, saying `asking`.
fn spawn_plaque(
    commands: &mut Commands,
    root: Entity,
    asking: &Asking,
    fonts: &UiFonts,
    s: f32,
    picture: &mut dyn FnMut(&str) -> Handle<Image>,
) {
    let look = asking.look.as_ref();
    let quiet = asking.seat.is_some();
    let inset = look.map_or(PLAIN_INSET, |l| l.plaque_inset);
    let [left, top, right, bottom] = inset.map(|v| px(v * s));
    let font = |size: f32| match look.map(|l| l.face) {
        Some(Face::Serif) => fonts.serif(size * s),
        Some(Face::Sans) => fonts.semibold(size * s),
        None => fonts.regular(size * s),
    };
    let ink = look.map_or(colors::TEXT, BarLook::plaque_ink);
    let ink = if quiet { quieter(ink) } else { ink };
    let shadow = TextShadow {
        offset: Vec2::splat(1.2 * s),
        color: INK,
    };
    let mut plaque = commands.spawn((
        Name::new("Plaque"),
        Plaque,
        Node {
            min_width: px(LEAST * s),
            // As wide as the bar's frame where it is wider: `place`.
            max_width: px(WIDEST * s),
            padding: UiRect::new(left, right, top, bottom),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Center,
            justify_content: JustifyContent::Center,
            row_gap: px(2.0 * s),
            border_radius: BorderRadius::all(px(10.0 * s)),
            ..default()
        },
        Pickable::IGNORE,
        ChildOf(root),
    ));
    match look.and_then(|l| l.plaque.as_ref().map(|file| (l, file))) {
        Some((look, file)) => {
            let tint = if quiet {
                bar::tone(QUIET, QUIET_COLD, 1.0)
            } else {
                Color::WHITE
            };
            plaque.insert((
                sliced(picture(file), look.plaque_cut, s, tint),
                Fades {
                    image: Some(tint),
                    ..default()
                },
            ));
        }
        None => {
            let rim = if quiet { colors::BORDER } else { BORDER_LIT };
            plaque.insert((
                BackgroundColor(PLAIN),
                BorderColor::all(rim),
                Fades {
                    background: Some(PLAIN),
                    border: Some(rim),
                    ..default()
                },
            ));
            plaque
                .entry::<Node>()
                .and_modify(move |mut n| n.border = UiRect::all(px(1.0 * s)));
        }
    }
    let plaque = plaque.id();
    // Each line of words no wider than the plaque's room, so its words wrap there: a node
    // centred in a column is otherwise as wide as all its words.
    // Its padding, and the plain box's border.
    let art = look.is_some_and(|l| l.plaque.is_some());
    let sides = PlaqueLine {
        inset: (inset[0] + inset[2] + if art { 0.0 } else { 2.0 }) * s,
    };
    let within = Node {
        max_width: px((WIDEST * s - sides.inset).max(0.0)),
        ..default()
    };
    if let Some(problem) = &asking.problem {
        commands.spawn((
            Text::new(problem.clone()),
            within.clone(),
            sides,
            font(PROBLEM_TYPE),
            TextColor(colors::WARN),
            TextLayout::new(Justify::Center, LineBreak::WordBoundary),
            shadow,
            Fades {
                text: Some(colors::WARN),
                shadow: Some(INK),
                ..default()
            },
            Pickable::IGNORE,
            ChildOf(plaque),
        ));
    }
    if asking.words.is_empty() {
        return;
    }
    let line = commands
        .spawn((
            Node {
                flex_direction: FlexDirection::Row,
                align_items: AlignItems::Center,
                column_gap: px(DOT_GAP * s),
                ..within
            },
            sides,
            Pickable::IGNORE,
            ChildOf(plaque),
        ))
        .id();
    let words = match &asking.seat {
        Some((paint, label)) => {
            let dot = DOT * s;
            commands.spawn((
                Node {
                    width: px(dot),
                    height: px(dot),
                    flex_shrink: 0.0,
                    border: UiRect::all(px(1.0 * s)),
                    border_radius: BorderRadius::all(px(dot / 2.0)),
                    ..default()
                },
                BackgroundColor(*paint),
                BorderColor::all(INK),
                Fades {
                    background: Some(*paint),
                    border: Some(INK),
                    ..default()
                },
                Pickable::IGNORE,
                ChildOf(line),
            ));
            of_another(label, &asking.words)
        }
        None => asking.words.clone(),
    };
    commands.spawn((
        Text::new(words),
        font(TYPE),
        TextColor(ink),
        TextLayout::new(Justify::Center, LineBreak::WordBoundary),
        shadow,
        Fades {
            text: Some(ink),
            shadow: Some(INK),
            ..default()
        },
        Pickable::IGNORE,
        ChildOf(line),
    ));
}

/// The plain plaque's rim while it says what the player is asked.
const BORDER_LIT: Color = Color::srgb(0.42, 0.40, 0.36);

/// What the plaque says while another seat plays: the server's words for that seat are written
/// to it (its "you" is that seat, not the player), so they are said as its, after its label and
/// "is asked:", in quotation marks; where they are long, only whose turn it is, its label and
/// "to play".
pub fn of_another(label: &str, words: &str) -> String {
    if words.chars().count() > QUOTED_LONGEST {
        format!("{label} to play")
    } else {
        format!("{label} is asked: \u{201c}{words}\u{201d}")
    }
}

/// Words quieter, while another seat plays: at 72% and colder, halfway to a cold grey (bone
/// becomes about `[0.59, 0.61, 0.67]`).
pub fn quieter(ink: Color) -> Color {
    let ink = ink.to_srgba();
    let cold = Srgba::new(0.52, 0.58, 0.76, 1.0);
    let mix = |a: f32, b: f32| 0.5 * (a * QUIET) + 0.5 * b;
    Color::srgba(
        mix(ink.red, cold.red),
        mix(ink.green, cold.green),
        mix(ink.blue, cold.blue),
        ink.alpha,
    )
}

type Fading<'w> = (
    &'w Fades,
    Option<&'w mut ImageNode>,
    Option<&'w mut BackgroundColor>,
    Option<&'w mut BorderColor>,
    Option<&'w mut TextColor>,
    Option<&'w mut TextShadow>,
);

/// Fades the plaque in as it comes, rising a little, and out as it goes; gone once faded out.
pub(super) fn fade(
    mut commands: Commands,
    time: Res<Time>,
    asked: Res<Asked>,
    built: Res<bar::Built>,
    root: Single<(Entity, &mut PlaqueState, &mut Node, &mut UiTransform), With<PlaqueRoot>>,
    mut parts: Query<Fading>,
) {
    let (root, mut shown, mut node, mut transform) = root.into_inner();
    let want = if asked.0.is_some() { 1.0 } else { 0.0 };
    let was = shown.shown;
    shown.shown = bar::approach(was, want, FADE_RATE, time.delta_secs());
    if want == 0.0 && shown.shown < 0.02 {
        shown.shown = 0.0;
        if shown.drawn.is_some() {
            shown.drawn = None;
            commands.entity(root).despawn_related::<Children>();
        }
        if node.display != Display::None {
            node.display = Display::None;
        }
        return;
    }
    if node.display != Display::Flex {
        node.display = Display::Flex;
    }
    let a = ease_out(shown.shown);
    let s = built.scale.max(0.5);
    let rise = Val2::px(0.0, (1.0 - a) * RISE * s);
    if transform.translation != rise {
        transform.translation = rise;
    }
    if was == shown.shown && !asked.is_changed() {
        return;
    }
    let faded = |c: Color| c.with_alpha(c.alpha() * a);
    for (fades, image, background, border, text, shadow) in &mut parts {
        if let (Some(c), Some(mut image)) = (fades.image, image) {
            image.color = faded(c);
        }
        if let (Some(c), Some(mut background)) = (fades.background, background) {
            background.0 = faded(c);
        }
        if let (Some(c), Some(mut border)) = (fades.border, border) {
            *border = BorderColor::all(faded(c));
        }
        if let (Some(c), Some(mut text)) = (fades.text, text) {
            text.0 = faded(c);
        }
        if let (Some(c), Some(mut shadow)) = (fades.shadow, shadow) {
            shadow.color = faded(c);
        }
    }
}

type BarRootNode<'w> = (&'w Node, &'w UiTransform);
type PlaqueOnly = (
    With<Plaque>,
    Without<PlaqueRoot>,
    Without<bar::BarRoot>,
    Without<ActionBar>,
);
type LineOnly = (
    Without<Plaque>,
    Without<PlaqueRoot>,
    Without<bar::BarRoot>,
    Without<ActionBar>,
);

/// Puts the plaque over the panel ([`lift`]), in the panel's strip, no wider than the bar's
/// frame or [`WIDEST`], whichever is the wider.
#[expect(
    clippy::too_many_arguments,
    clippy::type_complexity,
    reason = "a Bevy system takes what it reads as parameters"
)]
pub(super) fn place(
    now: Res<Now>,
    built: Res<bar::Built>,
    motion: Res<bar::BarMotion>,
    windows: Query<&Window, With<PrimaryWindow>>,
    bars: Query<BarRootNode, (With<bar::BarRoot>, Without<PlaqueRoot>)>,
    frames: Query<&ComputedNode, With<bar::Frame>>,
    ledges: Query<&ComputedNode, With<bar::Ledge>>,
    cards: Query<(&Node, &ComputedNode), (With<ActionBar>, Without<PlaqueRoot>)>,
    mut root: Single<&mut Node, (With<PlaqueRoot>, Without<bar::BarRoot>, Without<ActionBar>)>,
    mut plaques: Query<&mut Node, PlaqueOnly>,
    mut lines: Query<(&PlaqueLine, &mut Node), LineOnly>,
) {
    let Ok((bar_node, bar_moved)) = bars.single() else {
        return;
    };
    let height = windows.single().map_or(1080.0, |w| w.height());
    let s = scale(built.scale, height);
    let showing = now.0.as_ref();
    let logical = |c: &ComputedNode| c.size() * c.inverse_scale_factor();
    // The bar's frame and what stands over it, where the bar shows.
    let look = showing.and_then(|n| n.bar.as_ref());
    let frame = look
        .filter(|_| bar_node.display != Display::None)
        .and_then(|_| frames.iter().next().map(logical))
        .filter(|f| f.y > 1.0);
    let crest = look.map_or(0.0, |l| {
        if l.crest.is_some() {
            (bar::CREST / 2.0 + l.crest_rise) * s
        } else {
            0.0
        }
    });
    let up = ease_out(motion.ledge);
    let ledge = match (look, ledges.iter().next().map(logical)) {
        (Some(l), Some(size)) if up > 0.0 => {
            let out = if l.ledge.is_some() {
                size.y - bar::LEDGE_OVER * s
            } else {
                size.y + bar::OVER_BAR * s
            };
            out * up
        }
        _ => 0.0,
    };
    let card = cards
        .iter()
        .find(|(n, _)| n.display != Display::None)
        .map(|(_, c)| logical(c).y)
        .filter(|h| *h > 1.0);
    let mut lifted = lift(frame.map(|f| f.y), crest, ledge, card, s);
    if frame.is_some() {
        // The bar settles a little while another seat plays: it follows.
        if let Val::Px(down) = bar_moved.translation.y {
            lifted -= down;
        }
    }
    let base = match bar_node.bottom {
        Val::Px(b) => b,
        _ => 0.0,
    };
    let (bottom, left, right) = (px(base + lifted), bar_node.left, bar_node.right);
    if root.bottom != bottom {
        root.bottom = bottom;
    }
    if root.left != left {
        root.left = left;
    }
    if root.right != right {
        root.right = right;
    }
    let widest = frame.map_or(0.0, |f| f.x).max(WIDEST * s);
    for mut plaque in &mut plaques {
        if plaque.max_width != px(widest) {
            plaque.max_width = px(widest);
        }
    }
    for (line, mut node) in &mut lines {
        let most = px((widest - line.inset).max(0.0));
        if node.max_width != most {
            node.max_width = most;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_plaque_stands_over_what_stands_highest_over_the_bar() {
        // Over the frame and its crest, OVER apart.
        assert_eq!(lift(Some(104.0), 36.0, 0.0, None, 1.0), 104.0 + 36.0 + OVER);
        // A row open on a ledge taller than the crest: over the ledge.
        assert_eq!(
            lift(Some(104.0), 36.0, 80.0, None, 1.0),
            104.0 + 80.0 + OVER
        );
        // The plain card: over it.
        assert_eq!(lift(None, 0.0, 0.0, Some(80.0), 0.5), 80.0 + OVER * 0.5);
        // No panel: alone, over the line.
        assert_eq!(lift(None, 0.0, 0.0, None, 1.0), 0.0);
    }

    /// Another seat's words are the server's, written to that seat: the plaque says whose they
    /// are and quotes them, or where they are long says only whose turn it is.
    #[test]
    fn another_seats_words_are_said_as_theirs() {
        assert_eq!(
            of_another("East", "You drew a card \u{2014} choose which one."),
            "East is asked: \u{201c}You drew a card \u{2014} choose which one.\u{201d}"
        );
        let most = "x".repeat(QUOTED_LONGEST);
        assert_eq!(
            of_another("East", &most),
            format!("East is asked: \u{201c}{most}\u{201d}")
        );
        let long = "Placed a stone on the far corner for one point; place another there, or send \
                    the move as it is.";
        assert!(long.chars().count() > QUOTED_LONGEST);
        assert_eq!(of_another("East", long), "East to play");
    }

    #[test]
    fn another_seats_words_are_quieter() {
        let quiet = quieter(crate::panel_art::BONE).to_srgba();
        for (got, wanted) in [quiet.red, quiet.green, quiet.blue]
            .into_iter()
            .zip([0.59, 0.61, 0.67])
        {
            assert!((got - wanted).abs() < 0.01, "{quiet:?}");
        }
    }

    #[test]
    fn the_plaque_is_drawn_at_the_bars_scale_or_the_windows() {
        assert_eq!(scale(0.9, 1080.0), 0.9);
        assert_eq!(scale(0.0, 1080.0), 1.0);
        assert_eq!(scale(0.0, 720.0), bar::fit(720.0, 0.0, &[]));
    }
}
