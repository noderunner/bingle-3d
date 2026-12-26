//! The main screen as a headset's player has it, on the screen before them (`vr_panels.rs`): pressed with a
//! controller's beam at arm's length and more, so everything pressed is large and well apart, and what does not
//! fit is on another page, turned with a wide button at either side, in place of a list that is scrolled.
//!
//! It does what the window's does, by the same [`Action`]s, and shows the same games:
//!
//! - **A head** of one line: the lists, the game the player may go on with (`goes_on`), and the menu. The global
//!   chat, which is typed in, is the window's alone (`global_chat.rs`).
//! - **The games to start**, eight to a page: a card's picture and its name.
//! - **A game picked**: its picture, and *Play* the largest thing there.
//! - **The games being played**, five to a page.
//! - **The new game's form and the test rooms** are the window's, written larger ([`PAGE`]).
//!
//! [`Pages`] and `goes_on` have no Bevy systems in them.

use super::*;

/// The screen's edge, the gap between things, and the button at either side that turns the page.
const EDGE: f32 = 20.0;
const GAP: f32 = 12.0;
const TURNS: f32 = 64.0;
/// How many cards stand side by side and how many rows of them there are; a card's picture.
const ACROSS: usize = 4;
const DOWN: usize = 2;
const CARD: f32 = 203.0;
const PICTURE: f32 = 181.0;
/// How many games being played are on a page.
const ROWS: usize = 5;

/// How large a button is: its type, and what is about that.
/// How many times as large a page is written that is laid out as the window's: the new game's form, and the
/// test rooms.
pub(super) const PAGE: f32 = 1.3;
/// The account's line, over the head.
pub(super) const STATUS: Size = Size::new(18.0, 16.0, 8.0);
const TAB: Size = Size::new(21.0, 22.0, 13.0);
const PLAY: Size = Size::new(32.0, 64.0, 20.0);
const MORE: Size = Size::new(19.0, 20.0, 13.0);

/// The panel, over the whole of the screen; its title is left out for the room.
pub(super) fn fit(node: &mut Node) {
    (node.left, node.right, node.top, node.bottom) = (px(0), px(0), px(0), px(0));
    node.max_width = auto();
    node.padding = UiRect::all(px(EDGE));
}

/// Things shown so many at a time.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Pages {
    /// The one shown, and how many there are: one at the least.
    shown: usize,
    count: usize,
    each: usize,
}

impl Pages {
    /// Those of `things`, `each` to a page, with the page `asked` for shown, or the last where there are not
    /// so many.
    fn of(things: usize, each: usize, asked: usize) -> Self {
        let count = things.div_ceil(each).max(1);
        Pages {
            shown: asked.min(count - 1),
            count,
            each,
        }
    }

    /// Those of the page shown.
    fn on<'a, T>(&self, things: &'a [T]) -> &'a [T] {
        let from = (self.shown * self.each).min(things.len());
        &things[from..(from + self.each).min(things.len())]
    }

    fn before(&self) -> Option<usize> {
        self.shown.checked_sub(1)
    }

    fn after(&self) -> Option<usize> {
        (self.shown + 1 < self.count).then_some(self.shown + 1)
    }
}

/// The game the player may go on with, and what it is called: of those they have a seat in, one being played
/// before one that waits for players.
pub(super) fn goes_on(own: &[OwnGame]) -> Option<(String, String)> {
    let of = |status: &str| own.iter().find(|g| g.status == status);
    let game = of("active").or_else(|| of("waiting"))?;
    Some((plain_name(&game.name).to_string(), game.room_code.clone()))
}

/// What stands in the head.
pub(super) struct Head<'a> {
    pub screen: &'a MainScreen,
    /// How many games are listed as being played, and whether the server lays positions.
    pub active: usize,
    pub arranges: bool,
    pub own: &'a [OwnGame],
}

pub(super) fn head(area: &mut ChildSpawnerCommands, f: &UiFonts, of: &Head) {
    let games = |view: GamesView| of.screen.games == view;
    area.spawn(Node {
        column_gap: px(10),
        align_items: AlignItems::Center,
        ..default()
    })
    .with_children(|row| {
        let active = format!("Active ({})", of.active);
        let mut lists = vec![("New game", GamesView::New), (&active, GamesView::Active)];
        if of.arranges {
            lists.push(("Test Room", GamesView::TestRoom));
        }
        for (label, view) in lists {
            row.spawn(button_of(
                f,
                label,
                Action::ShowGames(view),
                games(view),
                None,
                TAB,
            ));
        }
        // What is pressed most by whoever has a game under way stands by itself at the end.
        row.spawn(Node {
            flex_grow: 1.0,
            ..default()
        });
        if let Some((name, code)) = goes_on(of.own) {
            row.spawn(button_of(
                f,
                &format!("Resume {name}"),
                Action::Watch(code),
                true,
                None,
                TAB,
            ));
        }
        let menu = Action::Menu(crate::escape_menu::MenuAction::Open);
        row.spawn(button_of(f, "Menu", menu, false, None, TAB))
            .insert(crate::escape_menu::acts());
    });
}

/// What is on a page, between the buttons that turn it, and under it a dot for each page there is.
fn paged(
    area: &mut ChildSpawnerCommands,
    f: &UiFonts,
    pages: Pages,
    fill: impl FnOnce(&mut ChildSpawnerCommands),
) {
    let several = pages.count > 1;
    area.spawn(Node {
        flex_grow: 1.0,
        min_height: px(0),
        column_gap: px(GAP),
        ..default()
    })
    .with_children(|row| {
        if several {
            turn(row, f, "‹", pages.before());
        }
        row.spawn(Node {
            flex_grow: 1.0,
            flex_basis: px(0),
            min_width: px(0),
            flex_direction: FlexDirection::Column,
            row_gap: px(GAP),
            ..default()
        })
        .with_children(fill);
        if several {
            turn(row, f, "›", pages.after());
        }
    });
    if several {
        area.spawn(Node {
            justify_content: JustifyContent::Center,
            column_gap: px(10),
            flex_shrink: 0.0,
            ..default()
        })
        .with_children(|dots| {
            for page in 0..pages.count {
                let paint = if page == pages.shown {
                    colors::TEXT
                } else {
                    colors::DISABLED
                };
                dots.spawn((
                    Node {
                        width: px(9),
                        height: px(9),
                        border_radius: BorderRadius::all(px(4.5)),
                        ..default()
                    },
                    BackgroundColor(paint),
                    Pickable::IGNORE,
                ));
            }
        });
    }
}

/// The button at a side that turns to `page`, as tall as the page is; dim, and nothing to press, where there is
/// none that way.
fn turn(row: &mut ChildSpawnerCommands, f: &UiFonts, sign: &str, page: Option<usize>) {
    let mut side = row.spawn((
        Node {
            width: px(TURNS),
            flex_shrink: 0.0,
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            border_radius: BorderRadius::all(px(12)),
            ..default()
        },
        children![(
            Text::new(sign),
            f.semibold(56.0),
            TextColor(if page.is_some() {
                colors::TEXT
            } else {
                colors::DISABLED
            }),
            Pickable::IGNORE,
        )],
    ));
    match page {
        Some(page) => side.insert((
            Button,
            Action::ShowPage(page),
            Chosen(false),
            Hovered::default(),
            BackgroundColor(colors::BUTTON),
            observe(on_activate),
        )),
        None => side.insert(BackgroundColor(colors::BLANK)),
    };
}

/// A card for each game to start, a page of them.
pub(super) fn gallery(
    area: &mut ChildSpawnerCommands,
    f: &UiFonts,
    families: &[Family],
    chosen: &ChosenMembers,
    pictures: &CardPictures,
    page: usize,
) {
    let pages = Pages::of(families.len(), ACROSS * DOWN, page);
    paged(area, f, pages, |page| {
        for row in pages.on(families).chunks(ACROSS) {
            page.spawn(Node {
                column_gap: px(GAP),
                ..default()
            })
            .with_children(|cards| {
                for family in row {
                    game_card(cards, f, family, chosen, pictures);
                }
            });
        }
    });
}

fn game_card(
    cards: &mut ChildSpawnerCommands,
    f: &UiFonts,
    family: &Family,
    chosen: &ChosenMembers,
    pictures: &CardPictures,
) {
    let def = family
        .member(chosen.0.get(&family.id).map(String::as_str))
        .def;
    cards
        .spawn((
            GameCard,
            Button,
            Action::OpenFamily(family.id.clone()),
            Hovered::default(),
            Node {
                width: px(CARD),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                row_gap: px(4),
                padding: UiRect::all(px(8)),
                border: UiRect::all(px(3)),
                border_radius: BorderRadius::all(px(14)),
                ..default()
            },
            BackgroundColor(colors::BLANK),
            BorderColor::all(colors::BORDER),
            observe(on_activate),
        ))
        .with_children(|card| {
            picture(card, pictures.for_family(family, &def.id), PICTURE);
            // One line, cut off where the name is longer: the cards of a row are as tall as each other.
            card.spawn((
                Node {
                    max_width: percent(100),
                    overflow: Overflow::clip(),
                    ..default()
                },
                Pickable::IGNORE,
                children![(
                    Text::new(family.title.as_str()),
                    f.semibold(19.0),
                    TextLayout::no_wrap(),
                    TextColor(colors::TEXT),
                    Pickable::IGNORE,
                )],
            ));
        });
}

/// A game picked: what it is, and what can be done with it, *Play* before all else.
pub(super) fn setup(
    area: &mut ChildSpawnerCommands,
    f: &UiFonts,
    family: &Family,
    chosen: &ChosenMembers,
    pictures: &CardPictures,
) {
    let def = family
        .member(chosen.0.get(&family.id).map(String::as_str))
        .def;
    area.spawn(Node {
        align_items: AlignItems::Center,
        column_gap: px(18),
        flex_shrink: 0.0,
        ..default()
    })
    .with_children(|row| {
        let all = Action::AllGames;
        row.spawn(button_of(f, "‹  All games", all, false, None, MORE));
        row.spawn(line(f.semibold(32.0), colors::TEXT, &family.title));
        row.spawn(card_meta(f, family));
    });
    area.spawn(Node {
        column_gap: px(24),
        flex_shrink: 0.0,
        ..default()
    })
    .with_children(|row| {
        picture(row, pictures.for_family(family, &def.id), 340.0);
        row.spawn(Node {
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::FlexStart,
            flex_grow: 1.0,
            flex_shrink: 1.0,
            min_width: px(0),
            row_gap: px(16),
            ..default()
        })
        .with_children(|side| {
            let mut actions = setup_actions(family, def).into_iter();
            if let Some((label, action)) = actions.next() {
                side.spawn(button_of(f, label, action, true, None, PLAY));
            }
            side.spawn(buttons()).with_children(|row| {
                for (label, action) in actions {
                    row.spawn(button_of(f, label, action, false, None, MORE));
                }
            });
            if family.members.len() > 1 {
                side.spawn(buttons()).with_children(|row| {
                    for member in &family.members {
                        let choose = Action::ChooseMember {
                            family: family.id.clone(),
                            def_id: member.def.id.clone(),
                        };
                        let is = member.def.id == def.id;
                        row.spawn(button_of(f, &member.label, choose, is, None, MORE));
                    }
                });
            }
            if !def.description.is_empty() {
                side.spawn(line(f.regular(18.0), colors::MUTED, &def.description));
            }
        });
    });
}

/// The games being played or waiting for players, a page of them.
pub(super) fn games(
    area: &mut ChildSpawnerCommands,
    f: &UiFonts,
    list: &GameList,
    appearances: &Appearances,
    page: usize,
) {
    area.spawn(buttons()).with_children(|row| {
        for (label, action, on) in filters(list) {
            row.spawn(button_of(f, label, action, on, None, MORE));
        }
    });
    if let Some(problem) = &list.problem {
        area.spawn(line(f.regular(17.0), colors::WARN, &problem.message()));
    }
    let rows = rows(list);
    if rows.is_empty() {
        area.spawn(line(f.regular(20.0), colors::MUTED, "None right now."));
    }
    let pages = Pages::of(rows.len(), ROWS, page);
    paged(area, f, pages, |page| {
        for row in pages.on(&rows) {
            page.spawn((
                Node {
                    align_items: AlignItems::Center,
                    justify_content: JustifyContent::SpaceBetween,
                    column_gap: px(GAP),
                    padding: UiRect::axes(px(18), px(9)),
                    border_radius: BorderRadius::all(px(10)),
                    ..default()
                },
                BackgroundColor(colors::BLANK),
            ))
            .with_children(|card| {
                let does = match row {
                    Row::Listed { game, mine } => {
                        let (title, detail) = describe_game(game);
                        let dots = |seat: u32| paints_of(game, seat, appearances);
                        card.spawn(Node {
                            flex_direction: FlexDirection::Column,
                            ..default()
                        })
                        .with_children(|words| {
                            words.spawn(line(f.semibold(20.0), colors::TEXT, &title));
                            let detail = said(f.regular(16.0), colors::MUTED, &detail, &dots, 13.0);
                            words.spawn(detail);
                        });
                        game_button(game, *mine)
                    }
                    Row::OwnOnly(own) => {
                        card.spawn(line(f.semibold(20.0), colors::TEXT, &own_title(own)));
                        Some(("Resume", Action::Watch(own.room_code.clone())))
                    }
                };
                if let Some((label, action)) = does {
                    let own = label == "Resume";
                    card.spawn(button_of(f, label, action, own, None, MORE));
                }
            });
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_page_asked_for_that_is_gone_is_the_last() {
        let things: Vec<u32> = (0..19).collect();
        let first = Pages::of(things.len(), 8, 0);
        assert_eq!(first.on(&things), &things[..8]);
        assert_eq!((first.before(), first.after()), (None, Some(1)));
        let last = Pages::of(things.len(), 8, 7);
        assert_eq!(last.on(&things), &things[16..]);
        assert_eq!((last.before(), last.after()), (Some(1), None));

        let none = Pages::of(0, 8, 3);
        assert_eq!(none.on(&things[..0]), &[] as &[u32]);
        assert_eq!((none.before(), none.after()), (None, None));
        assert_eq!(Pages::of(8, 8, 0).count, 1, "a full page is one");
    }

    #[test]
    fn a_game_under_way_is_gone_on_with_before_one_that_waits() {
        let own = |code: &str, status: &str| OwnGame {
            room_code: code.into(),
            game_def_id: "g".into(),
            name: format!("Game {code}"),
            status: status.into(),
            seats: vec![],
        };
        let games = [
            own("A", "finished"),
            own("B", "waiting"),
            own("C", "active"),
        ];
        assert_eq!(goes_on(&games).unwrap().1, "C");
        assert_eq!(goes_on(&games[..2]).unwrap().1, "B");
        assert_eq!(goes_on(&games[..1]), None);
    }

    /// The cards fill the screen's width between the buttons that turn the page, and no more.
    #[test]
    fn a_row_of_cards_fits_the_screen() {
        let across = ACROSS as f32 * CARD + (ACROSS - 1) as f32 * GAP;
        let room = crate::vr_panels::SCREEN.size.x as f32 - 2.0 * (EDGE + TURNS + GAP);
        assert!(across <= room, "{across} in {room}");
        assert!(room - across < 12.0, "{across} in {room}");
    }
}
