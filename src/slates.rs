//! A slab beside each seat's emblem with places cut in it, for a game whose look has
//! `[slates]` (look format 25) and `[emblems]`. Nothing here names a game or says what a place
//! is: the look names the view's list of a seat's places and the pieces the slab and a tablet
//! are (`SlatesLook`); the server says what each place's words are, whether it is done, and
//! what tablet lies in it.
//!
//! - **On the table**: each seat's slab lies beside its emblem, where the look puts it from
//!   the emblem's middle as the seat sees it, read from the seat's side. In each place its
//!   words are written on the floor (`inscriptions.rs`), and where the view says a tablet lies
//!   in it, the tablet does, its rim in the paint of the color the view gives it (nobody's,
//!   its own material), its title and words written on its face. The board lays them
//!   (`board.rs`: a [`Slate`] for each slab, a [`Place`] for each place).
//! - **Looked at by anybody**: a click on a slab shows it large over the darkened window
//!   (`spread.rs`), turned to face the player; any click puts it back. **Not in a headset** ([`ByHand`]): there it
//!   is a thing that is picked up with the grip, drawn larger by its edges and let go of (`slates/in_hand.rs`), and
//!   a click on it does nothing but what its places do.
//! - **A place that makes a choice**: where the view says what choices a place stands for
//!   (a requirement taken as an action, the ability of the tablet lying in it: `Socket::choices`)
//!   and the turn being played offers one of them next, the place is lit on the player's own
//!   slab ([`Lamp`], `highlight::Lit`), on the table and on the slab looked at, and a click on
//!   it there makes that choice, instead of looking at the slab, and sends the move once it is
//!   whole (`Turn::send_with`): at once where the choice is all of it (a requirement paid),
//!   else once the player has made the rest (where it falls). Where it offers several of them
//!   (an enemy to give to), they are tablets to choose among, as those a choice offers are.
//!   Nothing a place stands for is ever chosen for the player, even where it is all the turn
//!   offers (`choices`: the turn's `keep`).
//! - **Tablets to choose among**: where the view lists the tablets a choice offers
//!   (`offered`), by the value of the action each is chosen with, and those are all the turn
//!   offers (no click on the board beside them), they are shown large side by side, standing
//!   to face the player; the pointer over one lifts it and lights the ground under it in the
//!   paint of the seat being played. A click makes its choice, as its button on the panel
//!   would, and the move is sent once it is whole (`Turn::send_with`): at once where the choice
//!   is all of it, else once the player has made the rest. *Look at the table first* takes them
//!   away for the turn: the choices are still on the panel.
//!
//! [`offers`], [`choosable`] and [`within`] have no Bevy systems in it.

pub mod in_hand;

use bevy::picking::events::PointerClick;
use bevy::prelude::*;

use crate::appearance::{Appearances, SlatesLook};
use crate::browser::colors;
use crate::cursor::{Locate, Located, Sense, Takes, Under, asked};
use crate::highlight::{Lit, Outline};
use crate::moment::Waits;
use crate::net::api::{GameInfo, Gesture, Position, Tablet};
use crate::net::{Net, WatchStatus};
use crate::play::{self, Outcome, Turn};
use crate::sounds::Cue;
use crate::spread::{self, Item, Open, Spread};

pub struct SlatesPlugin;

impl Plugin for SlatesPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(in_hand::InHandPlugin)
            .init_resource::<Asked>()
            .init_resource::<Shown>()
            .init_resource::<Dismissed>()
            .init_resource::<Among>()
            .init_resource::<ByHand>()
            .init_resource::<WatchStatus>()
            .add_message::<Clicked>()
            .add_message::<spread::Picked>()
            .add_message::<spread::Left>()
            .add_message::<Cue>()
            .add_systems(
                Update,
                (
                    (choose, heed, offer)
                        .chain()
                        .in_set(spread::Waited)
                        .before(spread::Draw),
                    look.after(spread::Waited).before(spread::Draw),
                    light,
                ),
            )
            .add_systems(
                Update,
                (sense.in_set(Sense), locate.in_set(Locate).run_if(asked)),
            );
    }
}

/// The name of the spread of tablets to choose among (`spread::Spread::who`).
pub const OFFERED: &str = "tablets";

/// The name of the spread of a slab looked at.
pub const LOOKED: &str = "slate";

/// The words of the button that takes the tablets away for this turn.
const LOOK_FIRST: &str = "Look at the table first";

/// A seat's slab on the table: whose; and in its model's own metres what of its x and z it covers, read from its
/// +z side, and how high its top is. Its places are under it.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct Slate {
    pub seat: u32,
    pub covers: Rect,
    pub top: f32,
}

/// A place of a seat's slab, by its place in the view's list: what is written in it and what
/// lies in it are its children, which the board keeps as the view says.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct Place {
    pub seat: u32,
    pub index: usize,
}

/// Where a place of a seat's slab is lit and found by a click: whose, which, and whether it is
/// of the slab looked at over the window (`looked`) or of the one on the table. Its `Outline`,
/// in its own space, is the place's, which a click within makes its choice.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct Lamp {
    pub seat: u32,
    pub index: usize,
    pub looked: bool,
}

/// A click on a seat's slab on the table: whose, and where it was made in the world (none
/// where the picking did not say).
#[derive(Message, Debug, Clone, Copy, PartialEq)]
pub struct Clicked {
    pub seat: u32,
    pub at: Option<Vec3>,
}

/// Choices a click on a place stands for, several of them, shown as tablets to choose among
/// until one is chosen or the turn moves on.
#[derive(Resource, Debug, Default, Clone, PartialEq, Eq)]
pub struct Among(pub Vec<Offer>);

/// What a place shows now, as the board last laid it: its words, and the tablet lying in it.
#[derive(Component, Debug, Clone, Default, PartialEq, Eq)]
pub struct Holds {
    pub words: String,
    pub tablet: Option<Tablet>,
}

/// A tablet a choice offers: the choice, and the tablet the view says it is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Offer {
    pub choice: Gesture,
    pub tablet: Tablet,
}

/// Whether the player has hands to pick a slab up with (`slates/in_hand.rs`), so that a click on one does not
/// show it over the window.
#[derive(Resource, Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct ByHand(pub bool);

/// The slab the player has asked to look at: whose.
#[derive(Resource, Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Asked(pub Option<u32>);

/// What is spread over the window now, as the board lays it on the spread's stage.
#[derive(Resource, Debug, Default, Clone, PartialEq, Eq)]
pub enum Shown {
    #[default]
    Nothing,
    /// A seat's slab, looked at.
    Slate(u32),
    /// The tablets a choice offers, in the server's order.
    Offered(Vec<Offer>),
}

/// The player has taken this turn's tablets away, to look at the table.
#[derive(Resource, Debug, Default, PartialEq, Eq)]
struct Dismissed(bool);

/// The tablets this turn is shown as: one for each choice it offers, in the server's order,
/// when every choice it offers is an action whose value the view lists a tablet for and no
/// click on the board is offered beside them. None otherwise, and none where the look names no
/// such list.
pub fn offers(look: &SlatesLook, position: &Position, turn: &Turn) -> Vec<Offer> {
    let Some(map) = &look.offered else {
        return Vec::new();
    };
    let choices = turn.choices();
    if choices.is_empty() || choices.len() > spread::MOST || !turn.targets().is_empty() {
        return Vec::new();
    }
    let tablets = position.view_tablets(map);
    let mut out = Vec::new();
    for choice in choices {
        let Some(tablet) = (choice.kind == "action")
            .then(|| tablets.get(&choice.value))
            .flatten()
        else {
            return Vec::new();
        };
        out.push(Offer {
            tablet: tablet.clone(),
            choice,
        });
    }
    out
}

/// The choices the turn being played offers next that each place of the slab stands for, place
/// by place, as the view lists them (`Position::view_sockets`): the actions any selection still
/// open is made by next, in the order the turn offers them. A place that stands for none, or a
/// turn that offers none of them (waiting for the server, or nothing chosen by an action), has
/// none.
pub fn choosable(
    look: &SlatesLook,
    position: &Position,
    turn: &Turn,
    seat: u32,
) -> Vec<Vec<Gesture>> {
    let next = turn.next_gestures();
    position
        .view_sockets(seat, &look.sockets)
        .into_iter()
        .map(|socket| {
            let mut out: Vec<Gesture> = Vec::new();
            for (_, g) in &next {
                if g.kind == "action" && socket.choices.contains(&g.value) && !out.contains(g) {
                    out.push((*g).clone());
                }
            }
            out
        })
        .collect()
}

/// Every choice the places of `seat`'s slab stand for, as the view lists them: the player makes
/// each themselves, even where it is all the turn offers (the turn's `keep`).
pub fn choices(look: &SlatesLook, position: &Position, seat: u32) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for socket in position.view_sockets(seat, &look.sockets) {
        for c in socket.choices {
            if !out.contains(&c) {
                out.push(c);
            }
        }
    }
    out
}

/// Whether a point in a place's own space lies within its outline, seen from above: within the
/// box round its corners.
pub fn within(outline: &Outline, at: Vec3) -> bool {
    let (low, high) = outline
        .corners
        .iter()
        .fold((Vec2::MAX, Vec2::MIN), |(l, h), c| (l.min(*c), h.max(*c)));
    low.x <= at.x && at.x <= high.x && low.y <= at.z && at.z <= high.y
}

/// Tablets for choices a place stands for, to choose among: each the choice's label and what it
/// does (the definition's words), its rim in the paint of `color`.
pub fn among(info: &GameInfo, choices: &[Gesture], color: &str) -> Vec<Offer> {
    choices
        .iter()
        .map(|choice| Offer {
            tablet: Tablet {
                title: crate::game_panel::choice_label(info, choice),
                words: info
                    .actions
                    .iter()
                    .find(|a| a.id == choice.value)
                    .map(|a| a.hint.clone())
                    .unwrap_or_default(),
                color: color.to_string(),
                on: None,
            },
            choice: choice.clone(),
        })
        .collect()
}

/// A click on a seat's slab on the table: a place's choice where it makes one, else a look at
/// the slab (`choose`).
pub fn ask(seat: u32) -> impl Fn(On<PointerClick>, MessageWriter<Clicked>) {
    move |click, mut clicked| {
        if click.button == PointerButton::Primary {
            clicked.write(Clicked {
                seat,
                at: click.hit.position,
            });
        }
    }
}

/// The seat being played and the choices each place of its slab makes now, where this client
/// plays the turn and the game's look has slates.
fn playing(
    watching: &WatchStatus,
    appearances: Option<&Appearances>,
) -> Option<(u32, Vec<Vec<Gesture>>)> {
    let table = watching.table.as_ref().filter(|t| t.to_play())?;
    let look = appearances?.for_game(&table.info.id)?.slates.as_ref()?;
    let seat = table.yours()?.seat;
    let turn = watching.turn.as_ref()?;
    Some((seat, choosable(look, &table.state.state, turn, seat)))
}

/// Lights the places of the player's own slab that make a choice the turn offers, on the table
/// and on the slab looked at.
fn light(
    mut commands: Commands,
    watching: Res<WatchStatus>,
    appearances: Option<Res<Appearances>>,
    lamps: Query<(Entity, &Lamp, Has<Lit>)>,
) {
    if lamps.is_empty() {
        return;
    }
    let now = playing(&watching, appearances.as_deref());
    for (entity, lamp, lit) in &lamps {
        let wanted = now.as_ref().is_some_and(|(seat, places)| {
            *seat == lamp.seat && places.get(lamp.index).is_some_and(|c| !c.is_empty())
        });
        if wanted && !lit {
            commands.entity(entity).insert(Lit);
        } else if !wanted && lit {
            commands.entity(entity).remove::<Lit>();
        }
    }
}

/// A click on a place of the player's own slab, on the table or on it looked at: its choice
/// made, or several of them offered as tablets. A click on the table anywhere else on a slab
/// looks at it, but where it is taken in the hand for that.
#[allow(clippy::too_many_arguments)]
fn choose(
    mut clicked: MessageReader<Clicked>,
    mut picked: MessageReader<spread::Picked>,
    lamps: Query<(&Lamp, &Outline, &GlobalTransform)>,
    lens: Query<(&GlobalTransform, &Projection), With<spread::Lens>>,
    appearances: Option<Res<Appearances>>,
    net: Option<Res<Net>>,
    mut watching: ResMut<WatchStatus>,
    (mut asked, mut among, by_hand): (ResMut<Asked>, ResMut<Among>, Res<ByHand>),
    mut cues: MessageWriter<Cue>,
) {
    // Where each click landed: the seat's slab, whether it was looked at, and the place.
    let mut clicks: Vec<(u32, Option<usize>, bool)> = Vec::new();
    for click in clicked.read() {
        let place = click.at.and_then(|at| {
            lamps
                .iter()
                .find(|(lamp, outline, place)| {
                    lamp.seat == click.seat
                        && !lamp.looked
                        && within(outline, place.affine().inverse().transform_point3(at))
                })
                .map(|(lamp, _, _)| lamp.index)
        });
        clicks.push((click.seat, place, false));
    }
    for pick in picked.read().filter(|p| p.who == LOOKED) {
        let ray = pick.at.and_then(|at| {
            let (eye, projection) = lens.iter().next()?;
            spread::ray(eye, projection, at)
        });
        let place = ray.and_then(|ray| {
            lamps.iter().find_map(|(lamp, outline, place)| {
                if !lamp.looked {
                    return None;
                }
                let inverse = place.affine().inverse();
                let (from, way) = (
                    inverse.transform_point3(ray.origin),
                    inverse.transform_vector3(*ray.direction),
                );
                if way.y.abs() < 1e-6 {
                    return None;
                }
                let hit = from - way * (from.y / way.y);
                within(outline, hit).then_some((lamp.seat, lamp.index))
            })
        });
        if let Some((seat, index)) = place {
            clicks.push((seat, Some(index), true));
        }
    }
    let now = playing(&watching, appearances.as_deref());
    for (seat, place, looked) in clicks {
        let choices = now
            .as_ref()
            .filter(|(mine, _)| *mine == seat)
            .and_then(|(_, places)| places.get(place?))
            .cloned()
            .unwrap_or_default();
        match (choices.as_slice(), &net) {
            ([], _) | (_, None) => {
                if !looked && !by_hand.0 {
                    asked.0 = Some(seat);
                }
            }
            ([one], Some(net)) => {
                if play::send_with(net, &mut watching, one) != Outcome::Ignored {
                    cues.write(Cue::Choose);
                }
            }
            (several, Some(_)) => {
                let Some(table) = watching.table.as_ref() else {
                    continue;
                };
                let color = table
                    .info
                    .seats
                    .iter()
                    .find(|s| s.seat == seat)
                    .map_or("", |s| s.color.as_str());
                among.0 = self::among(&table.info, several, color);
                cues.write(Cue::Choose);
            }
        }
    }
}

/// What the player did with the tablets offered: a click on one makes its choice; the button
/// under them takes them away for this turn.
fn heed(
    mut picked: MessageReader<spread::Picked>,
    mut left: MessageReader<spread::Left>,
    shown: Res<Shown>,
    net: Option<Res<Net>>,
    mut watching: ResMut<WatchStatus>,
    (mut dismissed, mut among): (ResMut<Dismissed>, ResMut<Among>),
    mut cues: MessageWriter<Cue>,
) {
    for pick in picked.read().filter(|p| p.who == OFFERED) {
        let (Shown::Offered(offers), Some(net)) = (&*shown, &net) else {
            continue;
        };
        let Some(offer) = offers.get(pick.item) else {
            continue;
        };
        if play::send_with(net, &mut watching, &offer.choice) != Outcome::Ignored {
            cues.write(Cue::Choose);
        }
    }
    if left.read().any(|l| l.0 == OFFERED) {
        // Several choices of a place taken away: only they go.
        if among.0.is_empty() {
            dismissed.0 = true;
        }
        among.0.clear();
    }
}

/// The tablets the turn being played offers, spread over the window for it: those of a place
/// clicked, while the turn still offers them all, else those the view lists for its choices.
fn offer(
    watching: Res<WatchStatus>,
    appearances: Option<Res<Appearances>>,
    waits: Waits,
    (mut dismissed, mut among): (ResMut<Dismissed>, ResMut<Among>),
    mut shown: ResMut<Shown>,
    mut open: ResMut<Open>,
) {
    // Not before the move shown last has been seen.
    let waits = waits.now().spread_waits();
    let table = watching.table.as_ref().filter(|t| t.to_play() && !waits);
    if !among.0.is_empty() {
        let next = watching
            .turn
            .as_ref()
            .filter(|_| table.is_some())
            .map(|t| t.next_gestures())
            .unwrap_or_default();
        if !among
            .0
            .iter()
            .all(|o| next.iter().any(|(_, g)| **g == o.choice))
        {
            among.0.clear();
        }
    }
    let now = if among.0.is_empty() {
        (|| {
            let look = appearances.as_ref()?.for_game(&table?.info.id)?;
            Some(offers(
                look.slates.as_ref()?,
                &table?.state.state,
                watching.turn.as_ref()?,
            ))
        })()
        .unwrap_or_default()
    } else {
        among.0.clone()
    };
    if now.is_empty() && dismissed.0 {
        dismissed.0 = false;
    }
    let now = if dismissed.0 { Vec::new() } else { now };
    if now.is_empty() {
        if matches!(*shown, Shown::Offered(_)) {
            shown.set_if_neq(Shown::Nothing);
        }
        if open.0.as_ref().is_some_and(|s| s.who == OFFERED) {
            open.0 = None;
        }
        return;
    }
    let paint = table
        .and_then(|t| {
            let seat = t.yours()?;
            Some(
                appearances
                    .as_ref()?
                    .seat_paint(&t.info.id, &seat.color, seat.seat),
            )
        })
        .unwrap_or(colors::TEXT);
    let wanted = Spread {
        who: OFFERED,
        // What the turn asks, of the move being built once something is chosen (the game
        // panel's words).
        title: table
            .and(watching.shown())
            .and_then(|p| p.impulse_words())
            .unwrap_or_default()
            .to_string(),
        items: now
            .iter()
            .map(|offer| Item {
                paint: None,
                label: offer.tablet.title.clone(),
                hint: offer.tablet.words.clone(),
                on_it: true,
            })
            .collect(),
        paint,
        leave: Some(LOOK_FIRST.to_string()),
        any_click_ends: false,
        tray: false,
    };
    shown.set_if_neq(Shown::Offered(now));
    // The turn waits for them: they come before whatever else is spread.
    if open.0.as_ref() != Some(&wanted) {
        open.0 = Some(wanted);
    }
}

/// Shows the slab asked for over the window, and puts it back when the player has done with
/// it, or when another spread takes the window.
fn look(
    mut left: MessageReader<spread::Left>,
    watching: Res<WatchStatus>,
    appearances: Option<Res<Appearances>>,
    (mut asked, by_hand): (ResMut<Asked>, Res<ByHand>),
    mut shown: ResMut<Shown>,
    mut open: ResMut<Open>,
) {
    let taken = open.0.as_ref().is_some_and(|s| s.who != LOOKED);
    if left.read().any(|l| l.0 == LOOKED) || taken || by_hand.0 {
        asked.set_if_neq(Asked(None));
    }
    let now = (|| {
        let seat = asked.0?;
        let table = watching.table.as_ref()?;
        let all = appearances.as_ref()?;
        all.for_game(&table.info.id)?.slates.as_ref()?;
        let of = table.info.seats.iter().find(|s| s.seat == seat)?;
        let spread = Spread {
            who: LOOKED,
            title: table.seat_label(seat),
            items: vec![Item::default()],
            paint: all.seat_paint(&table.info.id, &of.color, of.seat),
            leave: None,
            any_click_ends: true,
            tray: false,
        };
        Some((seat, spread))
    })();
    match now {
        Some((seat, wanted)) => {
            shown.set_if_neq(Shown::Slate(seat));
            if open.0.as_ref() != Some(&wanted) {
                open.0 = Some(wanted);
            }
        }
        None => {
            asked.set_if_neq(Asked(None));
            if matches!(*shown, Shown::Slate(_)) {
                shown.set_if_neq(Shown::Nothing);
            }
            if open.0.as_ref().is_some_and(|s| s.who == LOOKED) {
                open.0 = None;
            }
        }
    }
}

/// Says that a click on a slab does something: it looks at it.
fn sense(
    (under, by_hand): (Res<Under>, Res<ByHand>),
    slates: Query<(), With<Slate>>,
    mut takes: ResMut<Takes>,
) {
    if under.ui || by_hand.0 {
        return;
    }
    if under.chain.iter().any(|e| slates.contains(*e)) {
        takes.set_if_neq(Takes(true));
    }
}

/// Says where the places of the slabs on the table are that make a choice (`cursor::Locate`):
/// those lit.
fn locate(lamps: Query<(&Lamp, &GlobalTransform), With<Lit>>, mut located: ResMut<Located>) {
    let lit = lamps.iter().filter(|(lamp, _)| !lamp.looked);
    located.at.extend(lit.map(|(_, at)| at.translation()));
}

/// A square lying flat for words to be written on, `size` across and from top to bottom,
/// facing up, its middle at the origin, the top of its picture away from whoever reads it
/// (towards -z): the picture's corners where its texture coordinates say.
pub fn words_mesh(size: Vec2) -> Mesh {
    use bevy::asset::RenderAssetUsages;
    use bevy::mesh::{Indices, PrimitiveTopology};
    let (x, z) = (size.x / 2.0, size.y / 2.0);
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    )
    .with_inserted_attribute(
        Mesh::ATTRIBUTE_POSITION,
        vec![[-x, 0.0, -z], [x, 0.0, -z], [x, 0.0, z], [-x, 0.0, z]],
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0.0, 1.0, 0.0]; 4])
    .with_inserted_attribute(
        Mesh::ATTRIBUTE_UV_0,
        vec![[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]],
    )
    .with_inserted_indices(Indices::U32(vec![0, 3, 2, 0, 2, 1]))
}

/// What a seat's places show, as the view says, in its order.
pub fn holds(look: &SlatesLook, position: &Position, seat: u32) -> Vec<Holds> {
    position
        .view_sockets(seat, &look.sockets)
        .into_iter()
        .map(|socket| Holds {
            words: socket.words,
            tablet: socket.tablet,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::appearance::Appearance;
    use crate::net::api::{GameInfo, LegalSelection, Selections};
    use crate::spread::tests::shown;

    fn look() -> SlatesLook {
        SlatesLook {
            sockets: "places".into(),
            offered: Some("tiles".into()),
            slate: "slab".into(),
            tablet: "tile".into(),
            at: [-0.05, 0.0],
            places: vec![[-0.03, 0.0], [0.0, 0.0], [0.03, 0.0]],
            floor: 0.004,
            socket_words: [0.029, 0.019],
            face: 0.0018,
            tablet_words: [0.026, 0.016],
            ink: None,
        }
    }

    fn position() -> Position {
        serde_json::from_str(
            r#"{"cells":{},"ext":{"view":{
                "seats":{"2":{"places":[
                    {"words":"Pay 4.","choices":["pay"]},
                    {"words":"Pay 6.","done":true,"tablet":{"title":"Hide","words":"It hides.","color":"blue"},
                     "choices":["hide","give-green"]}
                ]},
                "1":{"places":[{"words":"Win.","choices":["pay"]}]}},
                "tiles":{"pick-a":{"title":"A","words":"Does a.","color":"blue"},
                         "pick-b":{"title":"B","words":"Does b."}}
            }}}"#,
        )
        .unwrap()
    }

    fn sel(action: &str, gestures: &[(&str, &str)]) -> LegalSelection {
        LegalSelection {
            action: action.into(),
            gestures: gestures
                .iter()
                .map(|(kind, value)| Gesture {
                    kind: kind.to_string(),
                    value: value.to_string(),
                })
                .collect(),
            notation: action.into(),
            ..Default::default()
        }
    }

    fn turn(options: Vec<LegalSelection>) -> Turn {
        let mut turn = Turn::new(2);
        turn.answered(Selections {
            seat: 2,
            ply: 1,
            made: vec![],
            options,
            complete: false,
            may_end: false,
            state: None,
        });
        turn
    }

    fn both() -> Vec<LegalSelection> {
        vec![
            sel("pick", &[("action", "pick-b")]),
            sel("pick", &[("action", "pick-a")]),
        ]
    }

    #[test]
    fn a_turn_that_offers_only_the_views_tablets_is_a_tablet_for_each_in_its_order() {
        let offered = offers(&look(), &position(), &turn(both()));
        let titles: Vec<&str> = offered.iter().map(|o| o.tablet.title.as_str()).collect();
        assert_eq!(titles, ["B", "A"]);
        assert_eq!(offered[1].choice.value, "pick-a");
        assert_eq!(offered[1].tablet.color, "blue");
        assert_eq!(offered[0].tablet.words, "Does b.");
    }

    #[test]
    fn a_turn_that_offers_anything_else_is_not_shown_as_tablets() {
        let read = |options| offers(&look(), &position(), &turn(options));
        let mut more = both();
        more.push(sel("pass", &[("action", "pass")]));
        assert!(read(more).is_empty(), "a choice with no tablet");
        let mut more = both();
        more.push(sel("a1", &[("pos", "a1")]));
        assert!(read(more).is_empty(), "a click on the board");
        assert!(read(vec![sel("a1", &[("pos", "a1")])]).is_empty());
        // A look that names no list of them.
        let bare = SlatesLook {
            offered: None,
            ..look()
        };
        assert!(offers(&bare, &position(), &turn(both())).is_empty());
        // A turn waiting for the server.
        let mut asking = turn(both());
        asking.gesture(&Gesture {
            kind: "action".into(),
            value: "pick-a".into(),
        });
        assert!(offers(&look(), &position(), &asking).is_empty());
    }

    #[test]
    fn words_lie_face_up_with_their_tops_away_from_the_reader() {
        use bevy::mesh::VertexAttributeValues;
        let mesh = words_mesh(Vec2::new(0.03, 0.02));
        let Some(VertexAttributeValues::Float32x3(at)) = mesh.attribute(Mesh::ATTRIBUTE_POSITION)
        else {
            panic!("no positions");
        };
        let Some(VertexAttributeValues::Float32x2(uv)) = mesh.attribute(Mesh::ATTRIBUTE_UV_0)
        else {
            panic!("no texture coordinates");
        };
        let Some(bevy::mesh::Indices::U32(indices)) = mesh.indices() else {
            panic!("no indices");
        };
        for corner in indices.chunks(3) {
            let [a, b, c] = [0, 1, 2].map(|k| Vec3::from(at[corner[k] as usize]));
            // Each triangle faces up, so it is drawn from above.
            assert!((b - a).cross(c - a).y > 0.0);
        }
        // The picture's top (v = 0) is away from the reader (-z), its left (u = 0) at -x.
        for (p, t) in at.iter().zip(uv) {
            assert_eq!(p[2] < 0.0, t[1] == 0.0);
            assert_eq!(p[0] < 0.0, t[0] == 0.0);
            assert!((p[0].abs() - 0.015).abs() < 1e-6 && (p[2].abs() - 0.01).abs() < 1e-6);
        }
    }

    #[test]
    fn a_seats_places_show_their_words_or_the_tablet_in_them() {
        let all = holds(&look(), &position(), 2);
        assert_eq!(all.len(), 2);
        assert_eq!((all[0].words.as_str(), &all[0].tablet), ("Pay 4.", &None));
        let hide = all[1].tablet.as_ref().unwrap();
        assert_eq!(
            (hide.title.as_str(), hide.words.as_str()),
            ("Hide", "It hides.")
        );
        assert_eq!(hide.color, "blue");
        assert!(holds(&look(), &position(), 3).is_empty());
    }

    fn app() -> App {
        let mut app = crate::spread::tests::app();
        app.insert_resource(Appearances(vec![
            Appearance::parse(
                r#"
                    games = ["t-slates"]
                    [pieces.d]
                    model = "models/ring.glb"
                    [pieces.slab]
                    model = "models/ring.glb"
                    [pieces.tile]
                    model = "models/ring.glb"
                    [emblems.seats.green]
                    base = "d"
                    [slates]
                    sockets = "places"
                    offered = "tiles"
                    slate = "slab"
                    tablet = "tile"
                    at = [-0.05, 0.0]
                    places = [[-0.03, 0.0], [0.0, 0.0]]
                    floor = 0.004
                    socket_words = [0.029, 0.019]
                    face = 0.0018
                    tablet_words = [0.026, 0.016]
                    "#,
            )
            .unwrap(),
        ]))
        .init_resource::<Under>()
        .init_resource::<Takes>()
        .add_plugins(SlatesPlugin);
        app
    }

    fn info() -> GameInfo {
        use crate::net::api::{Board, SeatDef};
        GameInfo {
            id: "t-slates".into(),
            name: "A game".into(),
            seats: ["green", "blue"]
                .iter()
                .zip(1..)
                .map(|(color, seat)| SeatDef {
                    seat,
                    color: color.to_string(),
                    label: format!("Seat of {color}"),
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
        }
    }

    /// The game being played, this client in its second seat, which is on impulse.
    fn watching(options: Vec<LegalSelection>) -> WatchStatus {
        use crate::net::api::{Game, GameSeat, GameState};
        let table = crate::table::Table::new(crate::net::session::Opened {
            room_code: "AB12CD".into(),
            info: info(),
            game: Game {
                game_def_id: "t-slates".into(),
                status: "active".into(),
                invite_url: String::new(),
                clock: None,
                impulse_deadline: String::new(),
                server_time: String::new(),
                move_time_seconds: None,
                lobby: false,
                host_seat: None,
                reservations: vec![],
                seats: ["green", "blue"]
                    .iter()
                    .zip(1..)
                    .map(|(color, seat)| GameSeat {
                        seat,
                        color: color.to_string(),
                        name: format!("p{seat}"),
                        bot: String::new(),
                        yours: seat == 2,
                    })
                    .collect(),
            },
            state: GameState {
                status: "active".into(),
                impulse_seat: Some(2),
                state: position(),
                ..Default::default()
            },
            bots: vec![],
            factions: Default::default(),
        });
        let mut watch = WatchStatus::default();
        watch.table = Some(table);
        watch.turn = Some(turn(options));
        watch
    }

    #[test]
    fn the_tablets_offered_are_spread_until_one_is_chosen() {
        let mut app = app();
        app.update();
        assert_eq!(shown(&mut app), (Display::None, 0));
        *app.world_mut().resource_mut::<WatchStatus>() = watching(both());
        app.update();
        assert_eq!(shown(&mut app), (Display::Flex, 2));
        let open = app.world().resource::<Open>().0.clone().unwrap();
        assert_eq!(open.who, OFFERED);
        assert_eq!(open.items[0].label, "B");
        assert_eq!(open.items[0].hint, "Does b.");
        assert!(matches!(app.world().resource::<Shown>(), Shown::Offered(o) if o.len() == 2));
        // The choice made: the turn goes on without them.
        let mut watch = app.world_mut().resource_mut::<WatchStatus>();
        let choice = Gesture {
            kind: "action".into(),
            value: "pick-a".into(),
        };
        assert_ne!(
            watch.turn.as_mut().unwrap().gesture(&choice),
            Outcome::Ignored
        );
        app.update();
        assert_eq!(shown(&mut app), (Display::None, 0));
        assert_eq!(*app.world().resource::<Shown>(), Shown::Nothing);
    }

    #[test]
    fn the_tablets_offered_once_something_is_chosen_are_headed_by_what_the_preview_asks() {
        let mut app = app();
        let mut watch = watching(both());
        let mut turn = turn(vec![sel("pay", &[("action", "pay")])]);
        let pay = Gesture {
            kind: "action".into(),
            value: "pay".into(),
        };
        // The one choice is made for the player, or by this click.
        turn.gesture(&pay);
        assert_eq!(turn.stage, crate::play::Stage::Asking);
        let mut preview = position();
        preview.ext["view"]["impulse"] = "Choose a tablet.".into();
        turn.answered(Selections {
            seat: 2,
            ply: 1,
            made: vec!["pay".into()],
            options: both(),
            complete: false,
            may_end: false,
            state: Some(preview),
        });
        watch.turn = Some(turn);
        *app.world_mut().resource_mut::<WatchStatus>() = watch;
        app.update();
        let open = app.world().resource::<Open>().0.clone().unwrap();
        assert_eq!(open.who, OFFERED);
        assert_eq!(open.title, "Choose a tablet.");
    }

    #[test]
    fn the_tablets_may_be_taken_away_to_look_at_the_table_for_this_turn() {
        let mut app = app();
        *app.world_mut().resource_mut::<WatchStatus>() = watching(both());
        app.update();
        app.world_mut().resource_mut::<Open>().0 = None;
        app.world_mut().write_message(spread::Left(OFFERED));
        app.update();
        assert_eq!(shown(&mut app), (Display::None, 0));
        app.update();
        assert_eq!(shown(&mut app).0, Display::None, "for the rest of the turn");
        app.world_mut().resource_mut::<WatchStatus>().turn = None;
        app.update();
        *app.world_mut().resource_mut::<WatchStatus>() = watching(both());
        app.update();
        assert_eq!(shown(&mut app), (Display::Flex, 2));
    }

    #[test]
    fn a_slab_asked_for_is_shown_to_anybody_until_any_click() {
        let mut app = app();
        // Not this client's turn: nothing is offered, but a slab may be looked at.
        let mut watch = watching(vec![]);
        watch.turn = None;
        *app.world_mut().resource_mut::<WatchStatus>() = watch;
        app.world_mut().resource_mut::<Asked>().0 = Some(1);
        app.update();
        assert_eq!(shown(&mut app), (Display::Flex, 1));
        let open = app.world().resource::<Open>().0.clone().unwrap();
        assert_eq!((open.who, open.title.as_str()), (LOOKED, "Seat of green"));
        assert!(open.any_click_ends);
        assert_eq!(*app.world().resource::<Shown>(), Shown::Slate(1));
        // Any click puts it back.
        app.world_mut().resource_mut::<Open>().0 = None;
        app.world_mut().write_message(spread::Left(LOOKED));
        app.update();
        assert_eq!(app.world().resource::<Asked>().0, None);
        assert_eq!(*app.world().resource::<Shown>(), Shown::Nothing);
        assert_eq!(shown(&mut app), (Display::None, 0));
    }

    #[test]
    fn tablets_offered_take_the_window_from_a_slab_looked_at() {
        let mut app = app();
        app.world_mut().resource_mut::<Asked>().0 = Some(1);
        let mut watch = watching(vec![]);
        watch.turn = None;
        *app.world_mut().resource_mut::<WatchStatus>() = watch;
        app.update();
        assert_eq!(
            app.world().resource::<Open>().0.as_ref().unwrap().who,
            LOOKED
        );
        app.world_mut().resource_mut::<WatchStatus>().turn = Some(turn(both()));
        app.update();
        assert_eq!(
            app.world().resource::<Open>().0.as_ref().unwrap().who,
            OFFERED
        );
        assert_eq!(app.world().resource::<Asked>().0, None);
        assert!(matches!(app.world().resource::<Shown>(), Shown::Offered(_)));
    }

    /// What the turn offers: a requirement taken as an action, a tablet's ability, an enemy to
    /// give to, and a click on the board.
    fn places_offered() -> Vec<LegalSelection> {
        vec![
            sel("pay", &[("action", "pay")]),
            sel("move", &[("pos", "a1"), ("pos", "a2")]),
            sel("hide", &[("action", "hide"), ("pos", "a1")]),
            sel("give", &[("action", "give-green")]),
        ]
    }

    #[test]
    fn a_place_stands_for_the_choices_the_view_names_that_the_turn_offers_next() {
        let offered = turn(places_offered());
        let action = |v: &str| Gesture {
            kind: "action".into(),
            value: v.into(),
        };
        assert_eq!(
            choosable(&look(), &position(), &offered, 2),
            [
                vec![action("pay")],
                vec![action("hide"), action("give-green")]
            ]
        );
        // Another seat's places stand for its own choices, which this turn is not.
        assert_eq!(
            choosable(&look(), &position(), &offered, 1),
            [vec![action("pay")]]
        );
        // Once a choice is made, the turn waits for the server: nothing is offered.
        let mut asking = turn(places_offered());
        asking.gesture(&action("pay"));
        assert!(
            choosable(&look(), &position(), &asking, 2)
                .iter()
                .all(Vec::is_empty)
        );
        // A turn that offers none of them.
        let other = turn(vec![sel("pass", &[("action", "pass")])]);
        assert!(
            choosable(&look(), &position(), &other, 2)
                .iter()
                .all(Vec::is_empty)
        );
    }

    #[test]
    fn a_point_is_within_a_place_where_it_lies_inside_its_outline_seen_from_above() {
        let outline = Outline::space(
            vec![
                Vec2::new(-0.02, -0.01),
                Vec2::new(-0.02, 0.01),
                Vec2::new(0.02, 0.01),
                Vec2::new(0.02, -0.01),
            ],
            0.004,
        );
        assert!(within(&outline, Vec3::new(0.019, 0.3, -0.009)));
        assert!(!within(&outline, Vec3::new(0.021, 0.0, 0.0)));
        assert!(!within(&outline, Vec3::new(0.0, 0.0, 0.011)));
    }

    /// A place's light at `x` along the table, as the board lays one.
    fn lamp(app: &mut App, seat: u32, index: usize, x: f32, looked: bool) -> Entity {
        let at = Transform::from_xyz(x, 0.0, 0.0);
        let half = 0.01;
        app.world_mut()
            .spawn((
                Lamp {
                    seat,
                    index,
                    looked,
                },
                Outline::space(
                    vec![
                        Vec2::new(-half, -half),
                        Vec2::new(-half, half),
                        Vec2::new(half, half),
                        Vec2::new(half, -half),
                    ],
                    0.0,
                ),
                at,
                GlobalTransform::from(at),
            ))
            .id()
    }

    fn lit(app: &mut App) -> Vec<(u32, usize)> {
        let world = app.world_mut();
        let mut all: Vec<(u32, usize)> = world
            .query_filtered::<&Lamp, With<Lit>>()
            .iter(world)
            .map(|l| (l.seat, l.index))
            .collect();
        all.sort();
        all
    }

    /// What the player has chosen so far: the selections made, then the gestures towards the
    /// next.
    fn gestures(app: &App) -> Vec<String> {
        let turn = app.world().resource::<WatchStatus>().turn.clone().unwrap();
        let made = turn.made.iter().flat_map(|m| m.gestures.iter());
        made.chain(&turn.gestures)
            .map(|g| g.value.clone())
            .collect()
    }

    #[test]
    fn the_players_places_that_make_a_choice_are_lit_and_a_click_on_one_makes_it() {
        let mut app = app();
        app.insert_resource(crate::net::Net::for_test().0);
        for (seat, index, x) in [(2, 0, 0.0), (2, 1, 0.1), (1, 0, 0.2)] {
            lamp(&mut app, seat, index, x, false);
        }
        *app.world_mut().resource_mut::<WatchStatus>() = watching(places_offered());
        app.update();
        // The other seat's place is not lit: this client does not play it.
        assert_eq!(lit(&mut app), [(2, 0), (2, 1)]);
        // A click within the first place makes its one choice, as its button would.
        app.world_mut().write_message(Clicked {
            seat: 2,
            at: Some(Vec3::new(0.004, 0.002, -0.006)),
        });
        app.update();
        assert_eq!(gestures(&app), ["pay"]);
        assert_eq!(app.world().resource::<Asked>().0, None, "not looked at");
        // Sent once the server says the move is whole, with no *Submit*.
        let whole = Selections {
            seat: 2,
            ply: 1,
            made: vec!["pay".into()],
            options: vec![],
            complete: true,
            may_end: false,
            state: None,
        };
        let mut watch = app.world_mut().resource_mut::<WatchStatus>();
        let turn = watch.turn.as_mut().unwrap();
        assert_eq!(turn.answered(whole), Outcome::Submit);
        app.update();
        assert!(
            lit(&mut app).is_empty(),
            "nothing to choose while the server answers"
        );
    }

    #[test]
    fn a_place_of_several_choices_offers_them_as_tablets_and_elsewhere_a_click_looks() {
        let mut app = app();
        app.insert_resource(crate::net::Net::for_test().0);
        lamp(&mut app, 2, 1, 0.1, false);
        lamp(&mut app, 1, 0, 0.2, false);
        *app.world_mut().resource_mut::<WatchStatus>() = watching(places_offered());
        app.update();
        app.world_mut().write_message(Clicked {
            seat: 2,
            at: Some(Vec3::new(0.1, 0.0, 0.0)),
        });
        app.update();
        assert!(gestures(&app).is_empty());
        let open = app.world().resource::<Open>().0.clone().unwrap();
        assert_eq!(open.who, OFFERED);
        let titles: Vec<&str> = open.items.iter().map(|i| i.label.as_str()).collect();
        assert_eq!(titles, ["Hide", "Give-green"]);
        let Shown::Offered(offers) = app.world().resource::<Shown>().clone() else {
            panic!("not offered");
        };
        assert_eq!(offers[1].choice.value, "give-green");
        assert_eq!(
            offers[1].tablet.color, "blue",
            "the paint of the seat played"
        );
        // One chosen: the turn goes on, and they go.
        app.world_mut().write_message(spread::Picked {
            who: OFFERED,
            item: 1,
            at: None,
        });
        app.update();
        assert_eq!(gestures(&app), ["give-green"]);
        app.update();
        assert!(app.world().resource::<Among>().0.is_empty());
        assert_ne!(
            app.world().resource::<Open>().0.as_ref().map(|o| o.who),
            Some(OFFERED)
        );
        // A click on a slab where no place makes a choice looks at it: between places, or
        // on another seat's.
        for (seat, x) in [(2, 0.5), (1, 0.2)] {
            app.world_mut().resource_mut::<Asked>().0 = None;
            app.world_mut().write_message(Clicked {
                seat,
                at: Some(Vec3::new(x, 0.0, 0.0)),
            });
            app.update();
            assert_eq!(app.world().resource::<Asked>().0, Some(seat));
        }
        // A player with hands picks it up for that, and one looked at as they come is put back.
        app.insert_resource(crate::vr_panels::InHeadset(true));
        app.update();
        assert_eq!(app.world().resource::<Asked>().0, None);
        app.world_mut().write_message(Clicked {
            seat: 1,
            at: Some(Vec3::new(0.2, 0.0, 0.0)),
        });
        app.update();
        assert_eq!(app.world().resource::<Asked>().0, None);
        assert_eq!(*app.world().resource::<Shown>(), Shown::Nothing);
    }

    #[test]
    fn a_click_on_a_place_of_the_slab_looked_at_makes_its_choice() {
        let mut app = app();
        app.insert_resource(crate::net::Net::for_test().0);
        lamp(&mut app, 2, 0, 0.0, true);
        // The camera of the spread, straight down over it, its picture two metres across.
        let eye = Transform::from_xyz(0.0, 10.0, 0.0).looking_at(Vec3::ZERO, Vec3::NEG_Z);
        let mut lens = OrthographicProjection::default_3d();
        lens.area = Rect::new(-1.0, -1.0, 1.0, 1.0);
        app.world_mut().spawn((
            spread::Lens,
            Projection::Orthographic(lens),
            eye,
            GlobalTransform::from(eye),
        ));
        *app.world_mut().resource_mut::<WatchStatus>() = watching(places_offered());
        app.update();
        // Beside the place: nothing is chosen.
        app.world_mut().write_message(spread::Picked {
            who: LOOKED,
            item: 0,
            at: Some(Vec2::new(0.2, 0.5)),
        });
        app.update();
        assert!(gestures(&app).is_empty());
        // In its middle.
        app.world_mut().write_message(spread::Picked {
            who: LOOKED,
            item: 0,
            at: Some(Vec2::new(0.502, 0.498)),
        });
        app.update();
        assert_eq!(gestures(&app), ["pay"]);
    }
}
