//! A battle's card (`battle.rs`) in a look's art, where the look's `[battle] banner` names the
//! banner whose scene it is drawn under (look format 71): the scene along its top, the battle's
//! name, its parts in a line with the one under way lit, and the two sides face to face, each
//! with its emblem, its dice as they landed and what it takes. It stands in place of both the
//! plain card and that banner, which has none of its own then.
//!
//! It shows how the dice fell as large as a banner, once they lie still, for [`READ`] seconds, and
//! so how the battle ended, with a button where the player confirms it (`battle::Reads`); it is
//! otherwise [`SMALL`]: a battle asks the players for choices on the board, which it stands over.
//! It goes from the one size to the other ([`Size`]), its top edge where it is.

use std::cmp::Ordering;

use bevy::picking::Pickable;
use bevy::prelude::*;
use bevy::ui_render::prelude::MaterialNode;

use super::art::{self, Kit};
use super::ease;
use crate::appearance::SceneLook;
use crate::panel_art::{BONE, GOLD, INK, made_light_color};

/// How large it is while the battle goes on, against a banner.
pub const SMALL: f32 = 0.62;
/// How long it shows how the dice fell as large as a banner, in seconds.
pub const READ: f64 = 2.6;
/// How long it takes to go from one size to the other.
const RESIZE: f32 = 0.22;
/// How wide it is, at a window 1080 tall: a scene's own width, or this where that is less.
const WIDTH: f32 = 700.0;
/// The words' sizes there: the battle's name, its parts, the sides' names and what they take. The
/// smaller card's are not smaller by as much ([`words_at`]).
const TITLE: f32 = 31.0;
const PART: f32 = 15.5;
const SIDE: f32 = 20.0;
const TAKES: f32 = 16.5;
const DIE: f32 = 29.0;
const EMBLEM: f32 = 30.0;
/// How much a seat's name is parted from its emblem, a die from the next, and a part from it.
const GAP: f32 = 6.0;
/// What the best of a die's faces is lit in, the lesser ones, and one that gives nothing.
const BEST: Color = Color::srgb(0.80, 0.16, 0.11);
const LESSER: Color = Color::srgb(0.86, 0.62, 0.22);
const NOTHING: Color = Color::srgba(0.62, 0.58, 0.50, 0.20);

/// What the card shows.
#[derive(Debug, Clone, PartialEq)]
pub struct Fight {
    pub title: String,
    /// The battle's parts, each behind the one under way, that one, or still to come.
    pub parts: Vec<(String, Ordering)>,
    /// The abilities that ask for a choice: whose, its name, and whether the game waits on it.
    pub asks: Vec<(u32, String, bool)>,
    pub sides: Vec<FightSide>,
    /// It is over and waits for the player to say that they read it: it has a button.
    pub ok: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FightSide {
    pub seat: u32,
    pub label: String,
    /// The seat's color, by which the look has its emblem.
    pub color: String,
    /// Its paint, where no seat plays it and so none has one.
    pub paint: Option<Color>,
    /// The dice that lie still: the face, none where its side is blank, its place among those that
    /// give something (0 is the best), and the picture of that side.
    pub dice: Vec<(Option<u8>, Option<usize>, Option<String>)>,
    pub takes: Vec<String>,
}

/// How large the card is drawn, on its way from one size to the other.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Size {
    /// The size it is made at.
    pub at: f32,
    from: f32,
    since: f32,
}

impl Default for Size {
    fn default() -> Self {
        Size {
            at: SMALL,
            from: SMALL,
            since: RESIZE,
        }
    }
}

impl Size {
    /// It is to be `at` this size from now on, coming from where it is.
    pub fn go(&mut self, at: f32) {
        if self.at != at {
            *self = Size {
                at,
                from: self.seen(),
                since: 0.0,
            };
        }
    }

    pub fn step(&mut self, dt: f32) {
        self.since = (self.since + dt).min(RESIZE);
    }

    /// The size it is seen at now.
    fn seen(&self) -> f32 {
        let x = crate::panel_art::ease_out(self.since / RESIZE);
        self.from + (self.at - self.from) * x
    }

    /// What of the size it is made at it is seen at.
    pub fn scale(&self) -> f32 {
        self.seen() / self.at
    }
}

/// How large words are in a card of the size `k` against a banner's.
fn words_at(k: f32) -> f32 {
    k.max(0.78 * k + 0.22)
}

/// Draws the card under `scene`, `k` of a banner large, its scene `reach` (0 to 1) of the way out
/// of its middle.
pub(super) fn draw(
    root: &mut ChildSpawnerCommands,
    kit: &mut Kit,
    fight: &Fight,
    scene: &SceneLook,
    k: f32,
    reach: f32,
) {
    let window = kit.s;
    let w = window * words_at(k);
    kit.s = window * k;
    let s = kit.s;
    let paint = match (scene.paint, kit.art.paint) {
        (Some([r, g, b]), _) | (None, Some([r, g, b])) => Color::srgb(r, g, b),
        (None, None) => GOLD,
    };
    let width = scene.size[0].max(WIDTH) * s;
    let line = scene.line * s;
    root.spawn((
        Name::new("Battle"),
        FightCard,
        UiTransform::default(),
        Node {
            width: px(width),
            flex_shrink: 0.0,
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Center,
            row_gap: px(5.0 * w),
            padding: UiRect {
                top: px((line - 4.0 * w).max(0.0)),
                bottom: px(26.0 * w),
                left: px(30.0 * w),
                right: px(30.0 * w),
            },
            ..default()
        },
        Pickable::IGNORE,
    ))
    .with_children(|b| {
        art::ground(b, kit, paint, line, Some(reach));
        art::scenery(b, kit, scene, paint, width, Some(reach));
        let shadow = TextShadow {
            offset: Vec2::splat(1.3 * w),
            color: INK,
        };
        let words = |p: &mut ChildSpawnerCommands, text: &str, font: TextFont, color: Color| {
            p.spawn((
                Text::new(text),
                font,
                TextColor(color),
                TextLayout::no_wrap(),
                shadow,
                Pickable::IGNORE,
            ));
        };
        let font = kit.face(TITLE * w);
        let title = fight.title.to_uppercase();
        words(b, &title, font, made_light_color(paint));
        b.spawn(row(9.0 * w)).with_children(|row| {
            for (n, (part, at)) in fight.parts.iter().enumerate() {
                if n > 0 {
                    let font = kit.fonts.regular(PART * w);
                    words(row, "·", font, BONE.with_alpha(0.35));
                }
                let (font, color) = match at {
                    Ordering::Less => (kit.fonts.regular(PART * w), BONE.with_alpha(0.62)),
                    Ordering::Equal => (kit.fonts.semibold(PART * w), GOLD),
                    Ordering::Greater => (kit.fonts.regular(PART * w), BONE.with_alpha(0.30)),
                };
                words(row, part, font, color);
            }
        });
        for (seat, name, waits) in &fight.asks {
            let color = made_light_color((kit.paint)(*seat));
            let font = if *waits {
                kit.fonts.semibold(TAKES * w)
            } else {
                kit.fonts.regular(TAKES * w)
            };
            let color = color.with_alpha(if *waits { 1.0 } else { 0.6 });
            words(b, name, font, color);
        }
        // The sides face each other, each in its half.
        b.spawn(Node {
            width: percent(100),
            align_items: AlignItems::FlexStart,
            ..default()
        })
        .with_children(|both| {
            for side in &fight.sides {
                both.spawn((
                    Node {
                        width: percent(50),
                        flex_direction: FlexDirection::Column,
                        align_items: AlignItems::Center,
                        row_gap: px(5.0 * w),
                        ..default()
                    },
                    Pickable::IGNORE,
                ))
                .with_children(|half| {
                    half.spawn(row(GAP * w)).with_children(|row| {
                        let status = kit.look.status.as_ref();
                        let emblem = status.and_then(|s| s.emblems.get(&side.color)).cloned();
                        if let Some(emblem) = emblem {
                            row.spawn((
                                square(EMBLEM * w, 0.0),
                                ImageNode::new(kit.picture(&emblem)),
                                Pickable::IGNORE,
                            ));
                        }
                        let color =
                            made_light_color(side.paint.unwrap_or_else(|| (kit.paint)(side.seat)));
                        words(row, &side.label, kit.face(SIDE * w), color);
                    });
                    if !side.dice.is_empty() {
                        half.spawn(Node {
                            // As wide as its half, not as its dice: a hair less than they are, and
                            // the last would wrap, over the words under them.
                            width: percent(100),
                            flex_wrap: FlexWrap::Wrap,
                            justify_content: JustifyContent::Center,
                            row_gap: px(GAP * 0.7 * w),
                            ..row(GAP * 0.7 * w)
                        })
                        .with_children(|row| {
                            for (face, gives, picture) in &side.dice {
                                die(row, kit, *face, *gives, picture.as_deref(), w);
                            }
                        });
                    }
                    if !side.takes.is_empty() {
                        let font = kit.fonts.semibold(TAKES * w);
                        words(half, &side.takes.join("  ·  "), font, BONE);
                    }
                });
            }
        });
        if fight.ok {
            art::ok(b, kit, paint, crate::battle::ok_button(), true);
        }
    });
    kit.s = window;
}

/// The card, which grows and shrinks from its top edge.
#[derive(Component)]
pub struct FightCard;

/// How large the card is drawn, and how far its scene has come out of its middle since the battle
/// began.
#[derive(Resource, Debug, Default)]
pub struct Shown {
    pub size: Size,
    motion: art::Motion,
}

impl Shown {
    /// `dt` seconds on, with the card shown or not.
    pub fn step(&mut self, dt: f32, shown: bool) {
        self.motion.step(dt, shown.then_some(None));
        if shown {
            self.size.step(dt);
        } else {
            self.size = Size::default();
        }
    }

    pub fn reach(&self) -> f32 {
        ease(self.motion.reach())
    }
}

/// The card's art that stands: its scenes and its darks.
type Stands<'w, 's, M> = Query<'w, 's, &'static MaterialNode<M>, With<art::Lasting>>;

/// Moves the card from one size to the other and its scene out of its middle.
pub fn come(
    shown: Res<Shown>,
    mut cards: Query<(&mut UiTransform, &ComputedNode), With<FightCard>>,
    (views, darks): (Stands<art::Scene>, Stands<art::Ground>),
    scenes: Option<ResMut<Assets<art::Scene>>>,
    grounds: Option<ResMut<Assets<art::Ground>>>,
    mut last: Local<f32>,
) {
    let scale = shown.size.scale();
    for (mut transform, node) in &mut cards {
        // Scaled about its middle, and moved so that its top stays where it is.
        let height = node.size().y * node.inverse_scale_factor();
        let to = UiTransform {
            scale: Vec2::splat(scale),
            translation: Val2::px(0.0, (scale - 1.0) * height / 2.0),
            ..default()
        };
        transform.set_if_neq(to);
    }
    let reach = shown.reach();
    if *last == reach {
        return;
    }
    *last = reach;
    if let Some(mut scenes) = scenes {
        for node in &views {
            if let Some(mut scene) = scenes.get_mut(&node.0) {
                scene.scene.motion.x = reach;
            }
        }
    }
    if let Some(mut grounds) = grounds {
        for node in &darks {
            if let Some(mut ground) = grounds.get_mut(&node.0) {
                ground.ground.shape.z = reach;
            }
        }
    }
}

fn row(gap: f32) -> Node {
    Node {
        align_items: AlignItems::Center,
        column_gap: px(gap),
        ..default()
    }
}

fn square(across: f32, round: f32) -> Node {
    Node {
        width: px(across),
        height: px(across),
        flex_shrink: 0.0,
        justify_content: JustifyContent::Center,
        align_items: AlignItems::Center,
        border_radius: BorderRadius::all(px(round)),
        ..default()
    }
}

/// A die as it landed: lit as its face means, with that side's picture or its number, or blank as
/// the die is; one that gives nothing is only there to be counted.
fn die(
    row: &mut ChildSpawnerCommands,
    kit: &mut Kit,
    face: Option<u8>,
    gives: Option<usize>,
    picture: Option<&str>,
    w: f32,
) {
    let (fill, ink) = match gives {
        Some(0) => (BEST, Color::srgb(1.0, 0.94, 0.86)),
        Some(_) => (LESSER, Color::srgb(0.13, 0.08, 0.03)),
        None => (NOTHING, BONE.with_alpha(0.55)),
    };
    let across = DIE * w;
    let mut tile = row.spawn((
        square(across, 5.0 * w),
        BackgroundColor(fill),
        Pickable::IGNORE,
    ));
    match (picture, face) {
        (Some(file), _) => {
            let picture = kit.picture(file);
            tile.with_child((
                square(across * 0.86, 0.0),
                ImageNode::new(picture).with_color(ink),
                Pickable::IGNORE,
            ));
        }
        (None, None) => {}
        (None, Some(face)) => {
            tile.with_child((
                Text::new(face.to_string()),
                kit.fonts.semibold(across * 0.58),
                TextColor(ink),
                Pickable::IGNORE,
            ));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_card_goes_from_one_size_to_the_other_without_a_jump() {
        let mut size = Size::default();
        assert_eq!((size.at, size.scale()), (SMALL, 1.0));
        size.go(1.0);
        assert_eq!(size.at, 1.0, "it is made at the size it goes to");
        assert!((size.scale() - SMALL).abs() < 1e-6, "seen as it was");
        size.step(RESIZE / 2.0);
        let half = size.scale();
        assert!(half > SMALL && half < 1.0);
        size.go(SMALL);
        assert!((size.scale() * SMALL - half).abs() < 1e-6, "turned back");
        size.step(1.0);
        assert_eq!(size.scale(), 1.0);
        size.go(SMALL);
        assert_eq!(size.scale(), 1.0, "nothing new");
    }
}
