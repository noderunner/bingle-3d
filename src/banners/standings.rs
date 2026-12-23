//! How a game ended, on a banner of its own (`[banner.end]`, look format 73): the look's scene
//! along the top, its lights in the winner's paint, who won and how, and under that every seat in
//! the order it finished, with what the view counts of it and its tokens, each with what it was
//! worth. It stands until the player clicks its button.
//!
//! **The order** ([`order`]): who won, whatever they won by; then the seats that could have won
//! (the look's `qualify`: a counter at its most), by what the look ranks by; then the others, the
//! same way, under the look's words for what they lacked. Seats that are level share a place.
//!
//! [`Standings::of`] and [`order`] have no Bevy systems in them.

use bevy::picking::Pickable;
use bevy::prelude::*;

use super::art::{self, Kit};
use super::{Faded, ok_button};
use crate::appearance::{EndLook, TokenLook};
use crate::panel_art::{BONE, GOLD, INK, made_light_color};
use crate::table::{Table, ending_words};

/// How wide it is, at a window 1080 pixels tall.
pub const WIDTH: f32 = 880.0;
/// The words' sizes there: who won, how, a column's name, a seat's label, its player, a number.
const TITLE: f32 = 42.0;
const UNDER: f32 = 16.5;
const HEAD: f32 = 12.5;
const LABEL: f32 = 20.0;
const PLAYER: f32 = 12.5;
const NUMBER: f32 = 23.0;
/// How large a token is drawn, and the number on it.
const TOKEN: f32 = 33.0;
const WORTH: f32 = 15.5;
/// A row's height with one line of tokens, and what parts it from the next.
const ROW: f32 = 45.0;
const ROW_GAP: f32 = 4.0;
/// The columns: the place, the emblem, the name and each number. The tokens have the rest.
const PLACE: f32 = 40.0;
const EMBLEM: f32 = 40.0;
const NAME: f32 = 214.0;
const VALUE: f32 = 96.0;
/// How far in from the card's sides its rows are, and from a row's sides its columns.
const SIDE: f32 = 44.0;
const IN: f32 = 10.0;
/// Under the button.
const FOOT: f32 = 30.0;

/// How the game ended.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Standings {
    /// Who won ("Green wins"), and how, in the game's words.
    pub title: String,
    pub how: Option<String>,
    /// What the winner's ranked number is made of, in the view's words.
    pub made_of: Option<String>,
    /// What the numbers are, a column each.
    pub heads: Vec<String>,
    /// What is said over the seats that could not have won.
    pub apart: String,
    pub rows: Vec<Row>,
}

/// A seat's place.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Row {
    pub place: usize,
    pub seat: u32,
    pub color: String,
    pub label: String,
    /// Who sits there, where that is not the label.
    pub player: Option<String>,
    pub won: bool,
    pub qualified: bool,
    /// Its picture and its number, one for each column.
    pub values: Vec<(Option<String>, String)>,
    pub tokens: Vec<Token>,
}

/// A token, by its picture: one worth what is written on it, or how many of a kind.
#[derive(Debug, Clone, PartialEq)]
pub enum Token {
    Worth(String, i64),
    Count(String, u32),
}

/// What a seat is placed by.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Merit {
    pub seat: u32,
    pub won: bool,
    pub qualified: bool,
    pub rank: i64,
}

/// The seats in the order they finished, each with its place.
pub fn order(mut seats: Vec<Merit>) -> Vec<(usize, Merit)> {
    let by = |m: &Merit| std::cmp::Reverse((m.won, m.qualified, m.rank));
    seats.sort_by_key(by);
    let mut out: Vec<(usize, Merit)> = Vec::new();
    for (n, merit) in seats.into_iter().enumerate() {
        let level = out.last().filter(|(_, m)| by(m) == by(&merit));
        let place = level.map_or(n + 1, |(place, _)| *place);
        out.push((place, merit));
    }
    out
}

impl Standings {
    /// How the game at this table ended, if it is over.
    pub fn of(table: &Table, look: &EndLook) -> Option<Standings> {
        if !table.finished() {
            return None;
        }
        let (state, position) = (&table.state, &table.state.state);
        let won = |seat| state.winner_seat == Some(seat) || state.drawn_seats.contains(&seat);
        let merits = table.info.seats.iter().map(|d| {
            let most = position.view_counter_max(d.seat, &look.qualify);
            let has = position.view_counter(d.seat, &look.qualify);
            Merit {
                seat: d.seat,
                won: won(d.seat),
                qualified: has.zip(most).is_some_and(|(has, most)| has >= most),
                rank: (position.view_count(d.seat, &look.rank)).map_or(0, |(_, n)| n),
            }
        });
        let rows: Vec<Row> = (order(merits.collect()).into_iter())
            .map(|(place, merit)| row(table, look, place, merit))
            .collect();
        let winners: Vec<&str> = (rows.iter().filter(|r| r.won))
            .map(|r| r.label.as_str())
            .collect();
        let title = match winners.as_slice() {
            [] if state.all_lost => (look.lost.clone()).unwrap_or_else(|| "Everybody lost".into()),
            [] => "The game is over".into(),
            [one] => format!("{one} wins"),
            [all @ .., last] => format!("{} and {last} share the victory", all.join(", ")),
        };
        let how = ending_words(&table.info.endings, &state.end_reason, &state.end_detail);
        let made_of = (state.winner_seat)
            .and_then(|seat| position.view_counter_note(seat, &look.rank))
            .map(str::to_string);
        let first = table.info.seats.first().map_or(1, |d| d.seat);
        let heads = look.values.iter().map(|v| {
            let label = position.view_count(first, &v.counter).map(|(l, _)| l);
            label.unwrap_or(&v.counter).to_string()
        });
        Some(Standings {
            title,
            how,
            made_of,
            heads: heads.collect(),
            apart: look.apart.clone(),
            rows,
        })
    }

    /// How tall it is at 1, its scene's line `line` down it.
    fn tall(&self, line: f32) -> f32 {
        let apart = self.rows.iter().any(|r| !r.qualified) as u8 as f32;
        let rows: f32 = self.rows.iter().map(|r| r.tall() + ROW_GAP).sum();
        let words = TITLE * 1.3 + UNDER * 2.8 + HEAD * 2.2 + apart * HEAD * 2.4;
        line + words + rows + 74.0 + FOOT
    }

    /// How large it is drawn where a banner is `s` large, in a room this wide and this tall: all
    /// of it is in the window.
    pub fn scale(&self, s: f32, line: f32, room: Vec2) -> f32 {
        s.min(room.x / WIDTH).min(room.y / self.tall(line)).max(0.4)
    }
}

impl Row {
    /// How tall it is at 1: its tokens wrap.
    fn tall(&self) -> f32 {
        let numbers = self.values.len() as f32 * VALUE;
        let room = WIDTH - 2.0 * (SIDE + IN) - PLACE - EMBLEM - NAME - numbers;
        let in_line = (room / (TOKEN + 4.0)).floor().max(1.0) as usize;
        let lines = self.tokens.len().div_ceil(in_line).max(1) as f32;
        ROW.max(lines * (TOKEN + 3.0) + 8.0)
    }
}

/// What the seat placed so has.
fn row(table: &Table, look: &EndLook, place: usize, merit: Merit) -> Row {
    let position = &table.state.state;
    let seat = merit.seat;
    let label = table.seat_label(seat);
    let player = table.player(seat);
    let def = table.info.seats.iter().find(|d| d.seat == seat);
    let values = look.values.iter().map(|v| {
        let number = position.view_count(seat, &v.counter).map(|(_, n)| n);
        let most = position.view_counter_max(seat, &v.counter);
        let words = match (number, most.filter(|_| v.of_most)) {
            (None, _) => "–".into(),
            (Some(n), Some(most)) => format!("{n}/{most}"),
            (Some(n), None) => n.to_string(),
        };
        (v.icon.clone(), words)
    });
    let tokens = look.tokens.iter().flat_map(|t| match t {
        TokenLook {
            worth: Some(key), ..
        } => {
            let all = &position.ext["view"]["seats"][seat.to_string()][key.as_str()];
            let mut worth: Vec<i64> = (all.as_array().into_iter().flatten())
                .filter_map(|n| n.as_i64())
                .collect();
            worth.sort_by_key(|n| std::cmp::Reverse(*n));
            let token = |n| Token::Worth(t.picture.clone(), n);
            worth.into_iter().map(token).collect::<Vec<_>>()
        }
        TokenLook {
            counter: Some(id), ..
        } => {
            let n = position.view_counter(seat, id).unwrap_or(0);
            let some = (n > 0).then(|| Token::Count(t.picture.clone(), n));
            some.into_iter().collect()
        }
        _ => Vec::new(),
    });
    Row {
        place,
        seat,
        color: def.map(|d| d.color.clone()).unwrap_or_default(),
        player: (player != label).then_some(player),
        label,
        won: merit.won,
        qualified: merit.qualified,
        values: values.collect(),
        tokens: tokens.collect(),
    }
}

/// Draws it, `kit.s` large.
pub(super) fn draw(
    root: &mut ChildSpawnerCommands,
    kit: &mut Kit,
    ended: &Standings,
    look: &EndLook,
    ok: bool,
) {
    let s = kit.s;
    let scene = &look.scene;
    let own = match (scene.paint, kit.art.paint) {
        (Some([r, g, b]), _) | (None, Some([r, g, b])) => Color::srgb(r, g, b),
        (None, None) => GOLD,
    };
    let mut won = ended.rows.iter().filter(|r| r.won);
    let paint = match (won.next(), won.next()) {
        (Some(one), None) => (kit.paint)(one.seat),
        _ => own,
    };
    let (width, line) = (WIDTH * s, scene.line * s);
    let shadow = TextShadow {
        offset: Vec2::splat(1.5 * s),
        color: INK,
    };
    let words = |p: &mut ChildSpawnerCommands, text: &str, font: TextFont, color: Color, node| {
        p.spawn((
            Text::new(text),
            font,
            TextColor(color),
            TextLayout::no_wrap(),
            shadow,
            node,
            Faded::default(),
            Pickable::IGNORE,
        ));
    };
    root.spawn((
        Name::new("Standings"),
        Node {
            width: px(width),
            flex_shrink: 0.0,
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Center,
            padding: UiRect {
                top: px(line),
                bottom: px(FOOT * s),
                left: px(SIDE * s),
                right: px(SIDE * s),
            },
            ..default()
        },
        Pickable::IGNORE,
    ))
    .with_children(|b| {
        art::ground(b, kit, paint, line, None);
        art::scenery(b, kit, scene, paint, width, None);
        let title = ended.title.to_uppercase();
        // A long one is drawn smaller rather than wrapped.
        let size = TITLE * (27.0 / title.chars().count() as f32).clamp(0.5, 1.0);
        let font = kit.face(size * s);
        words(b, &title, font, made_light_color(paint), Node::default());
        let muted = BONE.with_alpha(0.78);
        for (text, font) in [
            (&ended.how, kit.fonts.semibold(UNDER * s)),
            (&ended.made_of, kit.fonts.regular(UNDER * 0.9 * s)),
        ] {
            if let Some(text) = text {
                words(b, text, font, muted, Node::default());
            }
        }
        heads(b, kit, ended, &words);
        let mut apart = false;
        for row in &ended.rows {
            if !row.qualified && !apart && !ended.apart.is_empty() {
                apart = true;
                let node = Node {
                    margin: UiRect::vertical(px(5.0 * s)),
                    ..default()
                };
                let text = ended.apart.to_uppercase();
                let font = kit.fonts.semibold(HEAD * s);
                words(b, &text, font, BONE.with_alpha(0.55), node);
            }
            place(b, kit, row, &words);
        }
        if ok {
            art::ok(b, kit, paint, ok_button(), false);
        }
    });
}

/// Something this wide, its content in its middle.
fn column(width: f32) -> Node {
    Node {
        width: px(width),
        flex_shrink: 0.0,
        align_items: AlignItems::Center,
        justify_content: JustifyContent::Center,
        ..default()
    }
}

/// Over the rows, what each number is.
fn heads(
    b: &mut ChildSpawnerCommands,
    kit: &mut Kit,
    ended: &Standings,
    words: &impl Fn(&mut ChildSpawnerCommands, &str, TextFont, Color, Node),
) {
    let s = kit.s;
    let color = BONE.with_alpha(0.55);
    b.spawn((
        Node {
            width: percent(100),
            padding: UiRect::horizontal(px(IN * s)),
            margin: UiRect::vertical(px(5.0 * s)),
            ..default()
        },
        Pickable::IGNORE,
    ))
    .with_children(|row| {
        row.spawn((column((PLACE + EMBLEM + NAME) * s), Pickable::IGNORE));
        for head in &ended.heads {
            let font = kit.fonts.semibold(HEAD * s);
            row.spawn((column(VALUE * s), Pickable::IGNORE))
                .with_children(|c| words(c, &head.to_uppercase(), font, color, Node::default()));
        }
        if ended.rows.iter().any(|r| !r.tokens.is_empty()) {
            let font = kit.fonts.semibold(HEAD * s);
            let node = Node {
                margin: UiRect::left(px(8.0 * s)),
                ..default()
            };
            words(row, "TOKENS", font, color, node);
        }
    });
}

/// A seat's row.
fn place(
    b: &mut ChildSpawnerCommands,
    kit: &mut Kit,
    row: &Row,
    words: &impl Fn(&mut ChildSpawnerCommands, &str, TextFont, Color, Node),
) {
    let s = kit.s;
    let paint = (kit.paint)(row.seat);
    let light = made_light_color(paint);
    // A seat that could not have won is said in a lower voice.
    let voice = if row.qualified || row.won { 1.0 } else { 0.72 };
    // Its plate is dark whatever of the table is behind it.
    let plate = if row.won { 0.42 } else { 0.15 };
    let plate = Color::srgb(0.045, 0.04, 0.06).mix(&paint, plate);
    b.spawn((
        Node {
            width: percent(100),
            min_height: px(ROW * s),
            flex_shrink: 0.0,
            align_items: AlignItems::Center,
            padding: UiRect::horizontal(px(IN * s)),
            margin: UiRect::bottom(px(ROW_GAP * s)),
            border: UiRect::left(px(3.0 * s)),
            border_radius: BorderRadius::all(px(4.0 * s)),
            ..default()
        },
        BackgroundColor(plate.with_alpha(0.9)),
        BorderColor::all(paint.with_alpha(voice)),
        Faded::default(),
        Pickable::IGNORE,
    ))
    .with_children(|r| {
        let font = kit.face(NUMBER * s);
        let color = if row.won { GOLD } else { BONE };
        r.spawn((column(PLACE * s), Pickable::IGNORE))
            .with_children(|c| {
                let place = row.place.to_string();
                words(c, &place, font, color.with_alpha(voice), Node::default());
            });
        let status = kit.look.status.as_ref();
        let emblem = status.and_then(|s| s.emblems.get(&row.color)).cloned();
        r.spawn((column(EMBLEM * s), Pickable::IGNORE))
            .with_children(|c| match emblem {
                Some(file) => picture(c, kit, &file, 34.0 * s, voice),
                None => {
                    c.spawn((
                        Node {
                            width: px(16.0 * s),
                            height: px(16.0 * s),
                            border_radius: BorderRadius::all(px(8.0 * s)),
                            ..default()
                        },
                        BackgroundColor(paint),
                        Faded::default(),
                        Pickable::IGNORE,
                    ));
                }
            });
        r.spawn((
            Node {
                width: px(NAME * s),
                flex_shrink: 0.0,
                flex_direction: FlexDirection::Column,
                padding: UiRect::left(px(8.0 * s)),
                overflow: Overflow::clip_x(),
                ..default()
            },
            Pickable::IGNORE,
        ))
        .with_children(|c| {
            let font = kit.face(LABEL * s);
            let label = row.label.to_uppercase();
            words(c, &label, font, light.with_alpha(voice), Node::default());
            if let Some(player) = &row.player {
                let font = kit.fonts.regular(PLAYER * s);
                let node = Node {
                    margin: UiRect::top(px(-2.0 * s)),
                    ..default()
                };
                words(c, player, font, BONE.with_alpha(0.6), node);
            }
        });
        for (icon, number) in &row.values {
            r.spawn((
                Node {
                    column_gap: px(6.0 * s),
                    ..column(VALUE * s)
                },
                Pickable::IGNORE,
            ))
            .with_children(|c| {
                if let Some(file) = icon {
                    picture(c, kit, file, 24.0 * s, voice);
                }
                let font = kit.face(NUMBER * s);
                words(c, number, font, BONE.with_alpha(voice), Node::default());
            });
        }
        r.spawn((
            Node {
                flex_grow: 1.0,
                flex_basis: px(0),
                flex_wrap: FlexWrap::Wrap,
                align_items: AlignItems::Center,
                column_gap: px(4.0 * s),
                row_gap: px(3.0 * s),
                padding: UiRect::axes(px(8.0 * s), px(4.0 * s)),
                ..default()
            },
            Pickable::IGNORE,
        ))
        .with_children(|c| {
            for token in &row.tokens {
                let (Token::Worth(file, _) | Token::Count(file, _)) = token;
                let number = match token {
                    Token::Worth(_, n) => n.to_string(),
                    Token::Count(_, n) => format!("×{n}"),
                };
                let on = matches!(token, Token::Worth(..));
                let face = kit.picture(file);
                c.spawn((
                    Node {
                        height: px(TOKEN * s),
                        min_width: px(TOKEN * s),
                        flex_shrink: 0.0,
                        align_items: AlignItems::Center,
                        justify_content: JustifyContent::Center,
                        ..default()
                    },
                    Pickable::IGNORE,
                ))
                .with_children(|t| {
                    // A number on its token, or beside it.
                    t.spawn((
                        Node {
                            width: px(TOKEN * s),
                            height: px(TOKEN * s),
                            position_type: if on {
                                PositionType::Absolute
                            } else {
                                PositionType::Relative
                            },
                            ..default()
                        },
                        ImageNode::new(face).with_color(Color::WHITE.with_alpha(voice)),
                        Faded::default(),
                        Pickable::IGNORE,
                    ));
                    let font = kit.fonts.semibold(WORTH * s);
                    let node = Node {
                        margin: UiRect::left(px(if on { 0.0 } else { 3.0 * s })),
                        ..default()
                    };
                    words(t, &number, font, Color::WHITE, node);
                });
            }
        });
    });
}

fn picture(c: &mut ChildSpawnerCommands, kit: &mut Kit, file: &str, across: f32, voice: f32) {
    c.spawn((
        Node {
            width: px(across),
            height: px(across),
            flex_shrink: 0.0,
            ..default()
        },
        ImageNode::new(kit.picture(file)).with_color(Color::WHITE.with_alpha(voice)),
        Faded::default(),
        Pickable::IGNORE,
    ));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn merit(seat: u32, won: bool, qualified: bool, rank: i64) -> Merit {
        Merit {
            seat,
            won,
            qualified,
            rank,
        }
    }

    fn places(seats: Vec<Merit>) -> Vec<(usize, u32)> {
        let placed = order(seats).into_iter();
        placed.map(|(place, m)| (place, m.seat)).collect()
    }

    #[test]
    fn who_could_have_won_is_placed_before_who_has_more() {
        let seats = vec![
            merit(1, false, false, 41),
            merit(2, false, true, 22),
            merit(3, true, true, 30),
            merit(4, false, false, 12),
        ];
        assert_eq!(places(seats), [(1, 3), (2, 2), (3, 1), (4, 4)]);
    }

    #[test]
    fn who_won_is_first_whatever_they_won_by_and_level_seats_share_a_place() {
        let seats = vec![
            merit(1, false, true, 30),
            merit(2, true, false, 5),
            merit(3, false, true, 30),
            merit(4, false, true, 29),
        ];
        assert_eq!(places(seats), [(1, 2), (2, 1), (2, 3), (4, 4)]);
    }

    #[test]
    fn it_is_drawn_smaller_where_the_window_is_too_low_for_it() {
        let ended = Standings {
            rows: vec![Row::default(); 8],
            ..default()
        };
        let whole = ended.scale(1.0, 220.0, vec2(1500.0, 2000.0));
        assert_eq!(whole, 1.0);
        let low = ended.scale(1.0, 220.0, vec2(1500.0, 600.0));
        assert!(low < 1.0 && ended.tall(220.0) * low <= 600.5);
        let narrow = ended.scale(1.0, 220.0, vec2(440.0, 2000.0));
        assert_eq!(narrow, 0.5);
    }
}
