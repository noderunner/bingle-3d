//! A pile of a seat's that is looked at (`tallies.rs`), brought through the air to a player in a headset, in place
//! of being spread over the window: a flat picture hung before them.
//!
//! - **A click on the pile** sends its tokens off one after another, from where they lie to where what an action
//!   button does is told (`slab_tooltip.rs`), growing and turning over as they come. There they stand side by side
//!   with the faces they are looked at by, leaning back to the player's eyes and following them softly ([`lay`]).
//! - **Over them stands one more token**, once the last has come: what they come to together, on a piece of the
//!   look's own ([`crate::appearance::StacksLook::total`], else the pile's), in the paint of the seat whose they
//!   are.
//! - **What comes** is what still counts: those that lie face down, and what they are worth only this client is
//!   told. The ones turned up already lie on the table for everybody to read, and stay there; they come where
//!   they are all there is to look at (`tallies::Heap::brought`).
//! - **Any click, anywhere, sends them back** the way they came. So does a choice made on a slate in the same place
//!   (`wheel_slate.rs`), and none come while there is one. What a button does is not told meanwhile, nor, where
//!   they stand across the board, what a hand has moved. They throw no shadow: it would lie on the board.
//! - A token with no face of its own for what it is worth has that written on it, as the total has.
//!
//! The board lays the pieces (`board::fill_coins`, a [`Coin`] for each); a token of the pile is not drawn while the
//! one that stands for it is out. `--vr-ui` has them in the window too, for the mouse.
//!
//! [`lay`], [`share`], [`between`] and [`cell`] have no Bevy systems in them.

use bevy::light::{NotShadowCaster, NotShadowReceiver};
use bevy::picking::pointer::{PointerAction, PointerButton, PointerInput};
use bevy::prelude::*;

use crate::banners::BannerShowing;
use crate::board::BoardOutline;
use crate::camera::OrbitCamera;
use crate::coordinates;
use crate::counts::flat;
use crate::cursor::{Sense, Takes, Under as UnderPointer};
use crate::moved_slate::stands_at;
use crate::panel_art::ease_out;
use crate::ray_pointer::OfInterface;
use crate::slab_buttons::{self, Under};
use crate::slab_tooltip::{ACROSS, ActionTips, foot_over};
use crate::sounds::Cue;
use crate::spread::{self, Left};
use crate::stone_slate::{Eyes, leaning, stood};
use crate::tallies::{Aloft, Brought, Pile, Token, WHO};
use crate::vr_panels::InHeadset;
use crate::wheels::OnSlate;

/// How wide all of them are together at the most, how large one is at the most and the total's, and how much
/// room there is between the total and those under it, in metres.
const WIDE: f32 = 0.31;
const LARGE: f32 = 0.066;
const TOTAL: f32 = 0.1;
const UNDER_TOTAL: f32 = 0.008;
/// A token's share of its row, against its own width.
const APART: f32 = 1.1;
/// The most in a row, the most in one row alone, and the most that come: the rest stay in the pile.
const ROW: usize = 6;
const ROW_ALONE: usize = 5;
pub const MOST: usize = 4 * ROW;

/// How long one flies, how long after the one before it sets off, and how long the total takes to grow, in
/// seconds; how much faster they go back; and how high over the straight way they fly, against its length.
const FLIES: f32 = 0.55;
const AFTER: f32 = 0.06;
const GROWS: f32 = 0.22;
const BACK: f32 = 1.5;
const ARC: f32 = 0.16;
/// How fast they follow the eyes (a share of the way a second), as the slates do.
const FOLLOWS: f32 = 7.0;

/// The room a number has on a token's face, against the token's width: within the rings of a look's own. How tall
/// a figure is in its cell, and how large a cell is at the most.
const CLEAR: f32 = 0.35;
const FIGURE: f32 = 0.41;
const LARGEST: f32 = 0.62;
/// How wide the line round it is and how far over that it lies, in cells; how far over the token's face it is,
/// against its width; and the paints of both.
const LINE: f32 = 0.06;
const LAYER: f32 = 0.02;
const OVER: f32 = 0.012;
const PALE: Color = Color::srgb(1.0, 0.97, 0.9);
const DARK: Color = Color::srgb(0.02, 0.015, 0.025);

pub struct TokensAloftPlugin;

impl Plugin for TokensAloftPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Aloft>()
            .init_resource::<Out>()
            .init_resource::<InHeadset>()
            .init_resource::<slab_buttons::Preview>()
            .init_resource::<ActionTips>()
            .init_resource::<BannerShowing>()
            .init_resource::<BoardOutline>()
            .init_resource::<OnSlate>()
            .add_message::<PointerInput>()
            .add_message::<Left>()
            .add_message::<Cue>()
            .add_systems(
                Update,
                (
                    (choose, send_back).before(spread::Waited),
                    (bring, fly, hide)
                        .chain()
                        .after(spread::Draw)
                        .after(slab_buttons::Lies),
                    number,
                    sense.in_set(Sense),
                ),
            );
    }
}

/// How a pile's tokens stand before the player, face on, about the middle of all of it, in metres.
#[derive(Debug, Clone, PartialEq)]
pub struct Laid {
    /// Each one's middle, and how wide it is.
    pub at: Vec<Vec2>,
    pub across: f32,
    /// The total's middle.
    pub total: Vec2,
    /// The whole of it.
    pub size: Vec2,
}

/// How `count` tokens stand: in a row, or in as many as they need, a shorter last one in the middle under the
/// others, and the total over them.
pub fn lay(count: usize) -> Laid {
    let count = count.clamp(1, MOST);
    let rows = if count <= ROW_ALONE {
        1
    } else {
        count.div_ceil(ROW).max(2)
    };
    let columns = count.div_ceil(rows);
    let across = (WIDE / (columns as f32 * APART)).min(LARGE);
    let pitch = across * APART;
    let tall = rows as f32 * pitch + UNDER_TOTAL + TOTAL;
    let at = (0..count)
        .map(|i| {
            let (row, column) = (i / columns, i % columns);
            let in_row = columns.min(count - row * columns);
            Vec2::new(
                (column as f32 - (in_row as f32 - 1.0) / 2.0) * pitch,
                (rows as f32 - row as f32 - 0.5) * pitch - tall / 2.0,
            )
        })
        .collect();
    Laid {
        at,
        across,
        total: Vec2::new(0.0, (tall - TOTAL) / 2.0),
        size: Vec2::new((columns as f32 * pitch).max(TOTAL), tall),
    }
}

/// How far the `i`th token has come, `out` seconds after the first set off: 0 in the pile to 1 before the player.
pub fn share(out: f32, i: usize) -> f32 {
    ((out - i as f32 * AFTER) / FLIES).clamp(0.0, 1.0)
}

/// How far the total has grown over `count` tokens, and when all of it is done.
fn grown(out: f32, count: usize) -> f32 {
    ((out - (all_out(count) - GROWS)) / GROWS).clamp(0.0, 1.0)
}

fn all_out(count: usize) -> f32 {
    count.saturating_sub(1) as f32 * AFTER + FLIES + GROWS
}

/// Where a token is on its way from the pile to the player, `share` of it gone: slow at both ends, a little over
/// the straight way, and growing by as much of its size at every step.
pub fn between(from: Transform, to: Transform, share: f32) -> Transform {
    let t = share * share * (3.0 - 2.0 * share);
    let high = from.translation.distance(to.translation) * ARC * 4.0 * t * (1.0 - t);
    let (small, large) = (from.scale.x.max(1e-6), to.scale.x.max(1e-6));
    Transform {
        translation: from.translation.lerp(to.translation, t) + Vec3::Y * high,
        rotation: from.rotation.slerp(to.rotation, t),
        scale: Vec3::splat(small * (large / small).powf(t)),
    }
}

/// A token in the air, one unit wide, about its middle, its face up: the board lays the piece in it
/// (`board::fill_coins`).
#[derive(Component, Debug, Clone, PartialEq, Eq)]
pub struct Coin {
    pub piece: String,
    /// The piece at its back, for one that shows another face where it lies.
    pub back: Option<String>,
    /// The color word of the seat it is worn as, for one in a seat's paint.
    pub color: String,
    /// The number written on its face.
    pub says: Option<i64>,
}

/// How the board laid a [`Coin`]: where in it the piece is that lies face up on the table (the one at its back,
/// where it has one), and how high over the coin's middle its own face is.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct Filled {
    pub lies: Transform,
    pub face: f32,
}

/// Which of those out a coin is: a token of the pile, by its place among them, or what they come to.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
enum Which {
    Token(usize),
    Total,
}

/// What is out, or on its way: the pile, how long ago the first of it set off, and where they stand.
#[derive(Resource, Debug, Default, Clone, PartialEq)]
struct Out {
    pile: Option<Brought>,
    out: f32,
    at: Option<Transform>,
}

/// They are brought through the air in a headset, and in the window where what a headset has is looked at there;
/// not where a choice is made on a slate meanwhile.
fn choose(
    preview: Res<slab_buttons::Preview>,
    headset: Res<InHeadset>,
    (tips, banner, wheels): (Res<ActionTips>, Res<BannerShowing>, Res<OnSlate>),
    mut aloft: ResMut<Aloft>,
) {
    let on = preview.0 || headset.0;
    let taken = !are_across(*tips, *banner) && wheels.asked.is_some();
    if (aloft.on, aloft.taken) != (on, taken) {
        (aloft.on, aloft.taken) = (on, taken);
    }
}

/// Whether they stand past the board's far edge: where the player has what a button does told, and no banner
/// hangs there.
fn are_across(tips: ActionTips, banner: BannerShowing) -> bool {
    tips == ActionTips::Across && !banner.0
}

/// Any click sends back what has set off.
fn send_back(
    mut inputs: MessageReader<PointerInput>,
    out: Res<Out>,
    mut aloft: ResMut<Aloft>,
    mut left: MessageWriter<Left>,
) {
    let pressed = inputs
        .read()
        .any(|i| matches!(i.action, PointerAction::Press(PointerButton::Primary)));
    if !pressed {
        return;
    }
    let sends = aloft.asked.is_some() && out.out > 0.0;
    if sends {
        left.write(Left(WHO));
    }
    if aloft.sent_back != sends {
        aloft.sent_back = sends;
    }
}

/// Makes a coin for each token asked for, and lets them set off, or go back and be gone.
fn bring(
    mut commands: Commands,
    aloft: Res<Aloft>,
    time: Res<Time>,
    mut out: ResMut<Out>,
    coins: Query<Entity, With<Which>>,
    mut cues: MessageWriter<Cue>,
) {
    let passed = time.delta_secs();
    let made = match &aloft.asked {
        Some(asked) if out.pile.as_ref() == Some(asked) => false,
        Some(asked) => {
            // The same pile with other tokens in it stays where it is.
            let same = (out.pile.as_ref())
                .is_some_and(|was| (was.seat, was.pile) == (asked.seat, asked.pile));
            if !same {
                (out.out, out.at) = (0.0, None);
                cues.write(Cue::Lift);
            }
            out.pile = Some(asked.clone());
            true
        }
        None if out.pile.is_none() => return,
        None => false,
    };
    let count = out.pile.as_ref().map_or(0, |p| p.tokens.len());
    if aloft.asked.is_some() {
        out.out = (out.out + passed).min(all_out(count));
    } else {
        out.out -= passed * BACK;
        if out.out <= 0.0 {
            *out = Out::default();
            cues.write(Cue::Put);
        }
    }
    if !made && out.pile.is_some() {
        return;
    }
    for coin in &coins {
        commands.entity(coin).despawn();
    }
    let Some(pile) = &out.pile else {
        return;
    };
    let tokens = pile.tokens.iter().enumerate().map(|(i, token)| {
        let coin = Coin {
            piece: token.piece.clone(),
            back: (token.lies != token.piece).then(|| token.lies.clone()),
            color: String::new(),
            says: token.says,
        };
        (Which::Token(i), coin)
    });
    let total = Coin {
        piece: pile.total_on.clone(),
        back: None,
        color: pile.color.clone(),
        says: Some(pile.total),
    };
    for (which, coin) in tokens.chain([(Which::Total, total)]) {
        commands.spawn((
            Name::new(format!("{} in the air", coin.piece)),
            which,
            coin,
            OfInterface,
            // Unseen until `fly` has put it where it is.
            Transform::from_scale(Vec3::ZERO),
            Visibility::default(),
        ));
    }
}

/// Puts each coin where it is on its way.
#[expect(
    clippy::too_many_arguments,
    reason = "a Bevy system takes what it reads as parameters"
)]
fn fly(
    mut out: ResMut<Out>,
    (tips, banner, outline): (Res<ActionTips>, Res<BannerShowing>, Res<BoardOutline>),
    row: Under,
    eyes: Eyes,
    time: Res<Time>,
    piles: Query<(&Pile, &GlobalTransform, Option<&Children>)>,
    tokens: Query<(&Token, &GlobalTransform)>,
    // The eyes are cameras.
    mut coins: Query<(&Which, &Filled, &mut Transform), Without<OrbitCamera>>,
) {
    let Some(pile) = &out.pile else {
        return;
    };
    let count = pile.tokens.len();
    let laid = lay(count);
    let wanted = eyes.at().and_then(|eyes| {
        let across = are_across(*tips, *banner)
            .then(|| stands_at(laid.size * ACROSS, &outline.0, eyes.translation))
            .flatten();
        match across {
            Some(at) => Some(at.with_scale(Vec3::splat(ACROSS))),
            None => row.row_or_margin().map(|row| {
                let large = 1.0 / row.size;
                leaning(foot_over(row), laid.size.y * large, eyes.translation)
                    .with_scale(Vec3::splat(large))
            }),
        }
    });
    let at = match (out.at, wanted) {
        (Some(at), Some(wanted)) => {
            let share = 1.0 - (-FOLLOWS * time.delta_secs()).exp();
            Transform {
                translation: at.translation.lerp(wanted.translation, share),
                rotation: at.rotation.slerp(wanted.rotation, share),
                scale: at.scale.lerp(wanted.scale, share),
            }
        }
        (at, wanted) => match at.or(wanted) {
            Some(at) => at,
            None => return,
        },
    };
    let before = |place: Vec2, across: f32| {
        at * Transform::from_translation(place.extend(0.0))
            .with_rotation(stood())
            .with_scale(Vec3::splat(across))
    };
    let home = (piles.iter()).find(|(p, ..)| (p.seat, p.pile) == (pile.seat, pile.pile));
    for (which, filled, mut place) in &mut coins {
        let wanted = match *which {
            Which::Total => {
                let share = ease_out(grown(out.out, count));
                before(laid.total, TOTAL * share.max(1e-4))
            }
            Which::Token(i) => {
                let (Some(token), Some(&there)) = (pile.tokens.get(i), laid.at.get(i)) else {
                    continue;
                };
                let to = before(there, laid.across);
                // From where the token it stands for lies, or from about the pile where that is gone.
                let lies = home.map(|(_, pile, children)| {
                    let children = children.into_iter().flatten();
                    let own = (children.filter_map(|c| tokens.get(*c).ok()))
                        .find(|(t, _)| t.index == token.index);
                    match own {
                        Some((_, at)) => {
                            let coin = at.affine() * filled.lies.compute_affine().inverse();
                            Transform::from_matrix(Mat4::from(coin))
                        }
                        None => Transform {
                            scale: to.scale / 4.0,
                            ..pile.compute_transform()
                        },
                    }
                });
                between(lies.unwrap_or(to), to, share(out.out, i))
            }
        };
        place.set_if_neq(wanted);
    }
    out.at = Some(at);
}

/// A token of the pile is not drawn while the one that stands for it is out.
fn hide(
    out: Res<Out>,
    piles: Query<&Pile>,
    mut tokens: Query<(&Token, &ChildOf, &mut Visibility)>,
) {
    for (token, of, mut seen) in &mut tokens {
        let gone = out.pile.as_ref().is_some_and(|pile| {
            let ours =
                (piles.get(of.parent())).is_ok_and(|p| (p.seat, p.pile) == (pile.seat, pile.pile));
            let which = pile.tokens.iter().position(|t| t.index == token.index);
            ours && which.is_some_and(|i| share(out.out, i) > 0.0)
        });
        seen.set_if_neq(if gone {
            Visibility::Hidden
        } else {
            Visibility::Inherited
        });
    }
}

/// How large a cell of a number `wide` cells across is, for all of it to have room on a token's face, against the
/// token's width.
fn cell(wide: f32) -> f32 {
    (CLEAR / Vec2::new(wide, FIGURE).length()).min(LARGEST)
}

/// Writes its number on each coin's face as the board has laid its piece: pale, with a dark line round it, so
/// that it reads on any seat's paint.
fn number(
    mut commands: Commands,
    coins: Query<(Entity, &Coin, &Filled), Added<Filled>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    images: Option<ResMut<Assets<Image>>>,
    mut drawn: Local<Option<[Handle<StandardMaterial>; 2]>>,
) {
    let Some(mut images) = images.filter(|_| !coins.is_empty()) else {
        return;
    };
    let paints = drawn
        .get_or_insert_with(|| {
            [(LINE, DARK), (0.0, PALE)].map(|(by, paint)| {
                materials.add(StandardMaterial {
                    base_color_texture: coordinates::crisp_image(by).map(|i| images.add(i)),
                    alpha_mode: AlphaMode::Blend,
                    ..flat(paint)
                })
            })
        })
        .clone();
    for (coin, of, filled) in &coins {
        let Some(says) = of.says else {
            continue;
        };
        let (glyphs, wide) = coordinates::words(&says.to_string());
        let mesh = meshes.add(coordinates::lying(&glyphs));
        let size = cell(wide);
        for (i, paint) in paints.iter().enumerate() {
            commands.spawn((
                Name::new(format!("{says} on it")),
                Mesh3d(mesh.clone()),
                MeshMaterial3d(paint.clone()),
                Transform::from_xyz(0.0, filled.face + OVER + i as f32 * LAYER * size, 0.0)
                    .with_scale(Vec3::splat(size)),
                NotShadowCaster,
                NotShadowReceiver,
                Pickable::IGNORE,
                ChildOf(coin),
            ));
        }
    }
}

/// Says that a click on what is out does something.
fn sense(
    under: Option<Res<UnderPointer>>,
    coins: Query<(), With<Coin>>,
    takes: Option<ResMut<Takes>>,
) {
    if let (Some(under), Some(mut takes)) = (under, takes)
        && !under.ui
        && under.chain.iter().any(|e| coins.contains(*e))
    {
        takes.set_if_neq(Takes(true));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tallies::{Asked, InAir};
    use crate::vr_hud::HudHead;
    use bevy::camera::NormalizedRenderTarget;
    use bevy::picking::pointer::{Location, PointerId};
    use std::time::Duration;

    #[test]
    fn they_stand_side_by_side_with_the_total_over_them_and_none_on_another() {
        for count in 1..=MOST {
            let laid = lay(count);
            assert_eq!(laid.at.len(), count);
            let half = laid.size / 2.0 + 1e-5;
            for (i, a) in laid.at.iter().enumerate() {
                let edge = a.abs() + laid.across / 2.0;
                assert!(edge.x <= half.x && edge.y <= half.y, "{count}: {a}");
                assert!(laid.total.y - TOTAL / 2.0 > a.y + laid.across / 2.0);
                for b in &laid.at[i + 1..] {
                    assert!(a.distance(*b) > laid.across * 1.05, "{count}");
                }
            }
            assert!(laid.size.x <= WIDE + 1e-5 && laid.across <= LARGE);
            // Each row in the middle.
            let sum: f32 = laid.at.iter().map(|a| a.x).sum();
            assert!(sum.abs() < 1e-5, "{count}: {sum}");
            // Each is far larger than it lies on the table, some 10 mm across.
            assert!(laid.across > 0.04, "{count}: {}", laid.across);
        }
        // More than come are laid as the most that do.
        assert_eq!(lay(MOST + 5), lay(MOST));
        assert_eq!(lay(0).at.len(), 1);
    }

    #[test]
    fn they_set_off_one_after_another_and_the_total_comes_last() {
        assert_eq!((share(0.0, 0), share(-1.0, 3)), (0.0, 0.0));
        assert!(share(0.2, 0) > share(0.2, 1));
        for count in [1, 5, MOST] {
            let done = all_out(count);
            assert_eq!(share(done, count - 1), 1.0);
            assert_eq!(grown(done, count), 1.0);
            // Not before the last has come.
            assert!(grown(done - GROWS, count) < 1e-3);
            assert!(share(done - GROWS, count - 1) > 0.999);
            assert!(done < 2.5, "{done}");
        }
    }

    #[test]
    fn one_goes_from_the_pile_to_its_place_a_little_over_the_straight_way() {
        let from = Transform::from_xyz(0.2, 0.0, 0.1).with_scale(Vec3::splat(0.01));
        let to = Transform::from_xyz(0.0, 0.2, 0.4)
            .with_rotation(stood())
            .with_scale(Vec3::splat(0.06));
        for (share, end) in [(0.0, from), (1.0, to)] {
            let at = between(from, to, share);
            assert!(at.translation.distance(end.translation) < 1e-6);
            assert!(at.rotation.angle_between(end.rotation) < 1e-3);
            assert!((at.scale - end.scale).length() < 1e-6);
        }
        let mut large = 0.0;
        for i in 1..10 {
            let share = i as f32 / 10.0;
            let at = between(from, to, share);
            let t = share * share * (3.0 - 2.0 * share);
            assert!(at.translation.y > from.translation.lerp(to.translation, t).y);
            assert!(at.scale.x > large);
            large = at.scale.x;
        }
    }

    #[test]
    fn a_number_has_room_within_the_rings_however_many_figures_it_has() {
        for says in ["0", "7", "12", "36", "108"] {
            let (_, wide) = coordinates::words(says);
            let size = cell(wide);
            assert!(size <= LARGEST);
            let corner = Vec2::new(wide, FIGURE) * size / 2.0;
            assert!(corner.length() <= CLEAR / 2.0 + 1e-5, "{says}");
            // And is read: a figure is a sixth of its token tall, or more.
            assert!(says.len() > 2 || size * FIGURE > 0.16, "{says}: {size}");
        }
    }

    fn app() -> App {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default(), TokensAloftPlugin))
            .init_asset::<Mesh>()
            .init_asset::<StandardMaterial>()
            .init_asset::<Image>()
            .insert_resource(InHeadset(true))
            .insert_resource(HudHead(Some(Transform::from_xyz(0.0, 0.45, 0.76))))
            .insert_resource(BoardOutline(vec![
                Vec2::new(-0.5, -0.3),
                Vec2::new(0.5, 0.3),
            ]))
            .insert_resource(crate::hand::BoardEdge(vec![
                Vec2::new(-0.45, -0.25),
                Vec2::new(0.45, 0.25),
            ]))
            .insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
                Duration::from_millis(50),
            ));
        app
    }

    /// Three of a pile, two with a face for their worth.
    fn brought() -> Brought {
        let token = |index: usize, piece: &str, says| InAir {
            index,
            lies: "coin".into(),
            piece: piece.into(),
            says,
        };
        Brought {
            seat: 1,
            pile: 0,
            tokens: vec![
                token(3, "two", None),
                token(4, "coin", Some(5)),
                token(5, "two", None),
            ],
            total: 9,
            total_on: "sum".into(),
            color: "green".into(),
        }
    }

    /// The board's part: the pile where it lies, and each coin's piece in it.
    fn pile(app: &mut App) -> (Entity, Vec<Entity>) {
        let at = Transform::from_xyz(0.3, 0.02, 0.2);
        let pile = (app.world_mut())
            .spawn((Pile { seat: 1, pile: 0 }, at, Visibility::default()))
            .id();
        let tokens = (0..6).map(|index| {
            let looks = true;
            let at = Transform::from_xyz(index as f32 * 0.01, 0.0, 0.0);
            (app.world_mut())
                .spawn((
                    Token { index, looks },
                    at.with_scale(Vec3::splat(0.64)),
                    Visibility::default(),
                    ChildOf(pile),
                ))
                .id()
        });
        let tokens = tokens.collect();
        (pile, tokens)
    }

    fn fill(app: &mut App) {
        let mut coins = (app.world_mut()).query_filtered::<Entity, (With<Coin>, Without<Filled>)>();
        for coin in coins.iter(app.world()).collect::<Vec<_>>() {
            let lies = Transform::from_scale(Vec3::splat(60.0));
            app.world_mut()
                .entity_mut(coin)
                .insert(Filled { lies, face: 0.1 });
        }
    }

    fn run(app: &mut App, frames: usize) {
        for _ in 0..frames {
            app.update();
            fill(app);
        }
    }

    fn press(app: &mut App) {
        let location = Location {
            target: NormalizedRenderTarget::None {
                width: 1,
                height: 1,
            },
            position: Vec2::ZERO,
        };
        app.world_mut().write_message(PointerInput::new(
            PointerId::Mouse,
            location,
            PointerAction::Press(PointerButton::Primary),
        ));
    }

    fn coins(app: &mut App) -> Vec<(Coin, Transform)> {
        let mut q = app.world_mut().query::<(&Coin, &Transform)>();
        q.iter(app.world()).map(|(c, t)| (c.clone(), *t)).collect()
    }

    #[test]
    fn a_pile_asked_for_comes_before_the_player_with_what_it_comes_to_and_goes_back_at_a_click() {
        let mut app = app();
        let (_, tokens) = pile(&mut app);
        app.update();
        assert!(app.world().resource::<Aloft>().on);
        assert!(coins(&mut app).is_empty());
        app.world_mut().resource_mut::<Aloft>().asked = Some(brought());
        run(&mut app, 3);
        // On the way: still small, and the one it stands for no longer on the table.
        let seen = |app: &App, i: usize| *app.world().get::<Visibility>(tokens[i]).unwrap();
        assert_eq!(seen(&app, 3), Visibility::Hidden);
        assert_eq!(seen(&app, 0), Visibility::Inherited);
        run(&mut app, 60);
        let out = coins(&mut app);
        assert_eq!(out.len(), 4);
        let total = out.iter().find(|(c, _)| c.piece == "sum").unwrap();
        assert_eq!((total.0.says, total.0.color.as_str()), (Some(9), "green"));
        assert!((total.1.scale.x - TOTAL).abs() < 1e-3);
        let eyes = Vec3::new(0.0, 0.45, 0.76);
        for (coin, at) in &out {
            // Their faces are towards the eyes, over the margin on the player's side.
            let face = at.rotation * Vec3::Y;
            assert!(
                face.dot((eyes - at.translation).normalize()) > 0.95,
                "{coin:?}"
            );
            assert!(at.translation.y > 0.04 && (0.1..0.35).contains(&at.translation.z));
            assert!(at.translation.y <= total.1.translation.y);
            // One shows its other face where it lies, and one with no face of its own is written on.
            let turned = coin.piece == "two";
            assert_eq!(coin.back.is_some(), turned);
            assert_eq!(coin.says.is_none(), turned);
        }
        // Each number twice: the line round it, and itself.
        let mut written = (app.world_mut()).query_filtered::<&ChildOf, With<NotShadowReceiver>>();
        assert_eq!(written.iter(app.world()).count(), 4);

        // Any click sends them back.
        press(&mut app);
        app.update();
        let left = app.world().resource::<Messages<Left>>();
        assert_eq!(left.iter_current_update_messages().next(), Some(&Left(WHO)));
        assert!(app.world().resource::<Aloft>().sent_back);
        app.world_mut().resource_mut::<Aloft>().asked = None;
        run(&mut app, 60);
        assert!(coins(&mut app).is_empty());
        assert_eq!(seen(&app, 3), Visibility::Inherited);
        // The next press is one like any other.
        press(&mut app);
        app.update();
        assert!(!app.world().resource::<Aloft>().sent_back);
    }

    #[test]
    fn they_stand_across_the_board_for_a_player_who_has_the_tooltips_there() {
        let mut app = app();
        pile(&mut app);
        app.insert_resource(ActionTips::Across);
        app.world_mut().resource_mut::<Aloft>().asked = Some(brought());
        run(&mut app, 60);
        for (coin, at) in coins(&mut app) {
            assert!(at.translation.z < -0.3, "{coin:?}");
        }
        // A banner has the place: they come to the player's side.
        app.insert_resource(BannerShowing(true));
        run(&mut app, 60);
        for (coin, at) in coins(&mut app) {
            assert!(at.translation.z > 0.1, "{coin:?}");
        }
    }

    #[test]
    fn none_come_while_a_choice_is_made_on_a_slate_in_their_place() {
        let mut app = app();
        app.init_resource::<Asked>();
        app.world_mut().resource_mut::<OnSlate>().asked = Some(spread::Spread {
            who: "wheels",
            title: String::new(),
            items: vec![],
            paint: Color::WHITE,
            leave: None,
            any_click_ends: false,
            tray: false,
        });
        app.update();
        assert!(app.world().resource::<Aloft>().taken);
        // Across the board there is room for both.
        app.insert_resource(ActionTips::Across);
        app.update();
        assert!(!app.world().resource::<Aloft>().taken);
    }
}
