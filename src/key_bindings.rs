//! What every key, mouse button and gesture the client reads does, for the escape menu's *Key
//! Bindings* page (under *Settings*): read-only, grouped as a player looks for them. In a
//! headset, what the controllers do too (`vr.rs`'s `BINDINGS`, as suggested to the runtime).
//!
//! **A key or button read anywhere is listed here**, and nothing is listed that nothing reads:
//! a test reads the client's code for the keys and buttons it names and compares them with
//! [`GROUPS`]. Keys that only hold another back (Ctrl, Alt, the system key: a shortcut is not
//! a key of the game's) are not bindings.

use bevy::prelude::*;

/// A line of the page: what is pressed, in a player's words, and what it does; and the keys and
/// buttons it stands for, by which the test keeps the list honest.
#[derive(Debug)]
pub struct Binding {
    pub keys: &'static str,
    pub does: &'static str,
    // Read by the test that keeps the list to what the code reads.
    #[cfg_attr(not(test), allow(dead_code))]
    pub codes: &'static [KeyCode],
    #[cfg_attr(not(test), allow(dead_code))]
    pub buttons: &'static [MouseButton],
}

/// A group of lines, under its heading.
#[derive(Debug)]
pub struct Group {
    pub name: &'static str,
    pub bindings: &'static [Binding],
}

const fn line(keys: &'static str, does: &'static str) -> Binding {
    Binding {
        keys,
        does,
        codes: &[],
        buttons: &[],
    }
}

const fn keys(keys: &'static str, does: &'static str, codes: &'static [KeyCode]) -> Binding {
    Binding {
        keys,
        does,
        codes,
        buttons: &[],
    }
}

const fn mouse(
    keys: &'static str,
    does: &'static str,
    codes: &'static [KeyCode],
    buttons: &'static [MouseButton],
) -> Binding {
    Binding {
        keys,
        does,
        codes,
        buttons,
    }
}

/// How many of [`GROUPS`] stand in the page's first column where it has two (the hands' and
/// the camera's); the rest stand in the second.
pub const FIRST_COLUMN: usize = 2;

/// Every key and gesture of the keyboard and mouse, in the page's order.
pub const GROUPS: &[Group] = &[
    Group {
        name: "Playing",
        bindings: &[
            mouse(
                "Click",
                "Pick up a piece, put it down, choose what is lit",
                &[],
                &[MouseButton::Left],
            ),
            line(
                "Drag",
                "Carry a piece to where it goes, or a glowing die to the unit that takes it; turn a globe",
            ),
            keys(
                "Enter",
                "Play the move built, or end the turn where only that is left",
                &[KeyCode::Enter, KeyCode::NumpadEnter],
            ),
            mouse(
                "Backspace, right-click",
                "Take back the last choice, or put down what is in hand",
                &[KeyCode::Backspace],
                &[MouseButton::Right],
            ),
            line(
                "Wheel, with a piece in hand",
                "How many of a stack to carry, another kind of piece, the side a wall goes on",
            ),
            line(
                "Any key or click",
                "Show at once the moves that wait to be shown, a deal or a trick",
            ),
        ],
    },
    Group {
        name: "The camera",
        bindings: &[
            keys(
                "Right-drag, arrow keys",
                "Turn round the table",
                &[
                    KeyCode::ArrowLeft,
                    KeyCode::ArrowRight,
                    KeyCode::ArrowUp,
                    KeyCode::ArrowDown,
                ],
            ),
            mouse(
                "Middle-drag, Shift and right-drag, W A S D",
                "Slide across the table",
                &[
                    KeyCode::ShiftLeft,
                    KeyCode::ShiftRight,
                    KeyCode::KeyW,
                    KeyCode::KeyA,
                    KeyCode::KeyS,
                    KeyCode::KeyD,
                ],
                &[MouseButton::Middle],
            ),
            line("Wheel", "Closer and further; over a panel, scroll it"),
            line(
                "Double-click an area of a map",
                "Bring the camera to it; once there, back to the whole board",
            ),
            line(
                "Ctrl and wheel",
                "Zoom a map in its board, about the place under the pointer",
            ),
            line("Ctrl and middle-drag", "Move a zoomed map in its board"),
            line(
                "Ctrl and double-click",
                "Zoom a map into the area, the camera staying; once there, the whole map",
            ),
            keys("F", "Look at the place under the pointer", &[KeyCode::KeyF]),
            keys(
                "G",
                "The free camera, begun or ended: fly anywhere, look any way",
                &[KeyCode::KeyG],
            ),
            keys(
                "Flying: W A S D, Q, E",
                "Move, down and up; with Shift faster. Right-drag or arrow keys: look",
                &[KeyCode::KeyQ, KeyCode::KeyE],
            ),
        ],
    },
    Group {
        name: "Panels",
        bindings: &[
            keys("T", "The game's chat, open or closed", &[KeyCode::KeyT]),
            keys("H", "The game's moves, open or closed", &[KeyCode::KeyH]),
            keys(
                "M",
                "The panel on the right, hidden or shown",
                &[KeyCode::KeyM],
            ),
            keys(
                "Page Up, Page Down, End",
                "In the moves: an earlier move, a later one, the game now",
                &[KeyCode::PageUp, KeyCode::PageDown, KeyCode::End],
            ),
            keys(
                "V, held",
                "Talk in the voice chat, with push to talk on",
                &[KeyCode::KeyV],
            ),
            line("Enter, in a field", "Send what is written, or the form"),
            line("Tab", "The next field of a form"),
        ],
    },
    Group {
        name: "The table",
        bindings: &[
            keys(
                "C",
                "The coordinates along the board's edges, shown or not",
                &[KeyCode::KeyC],
            ),
            keys(
                "L",
                "Light every place a click would be taken on, or not",
                &[KeyCode::KeyL],
            ),
            keys(
                "Home",
                "In a headset: sit at the table again",
                &[KeyCode::Home],
            ),
        ],
    },
    Group {
        name: "The menu",
        bindings: &[
            keys(
                "Esc",
                "This menu, and back a page; first, let go of a field, a past move, a seat's card \
                 or the free camera",
                &[KeyCode::Escape],
            ),
            keys("F5", "Connect to the server again", &[KeyCode::F5]),
        ],
    },
];

/// What a headset's controllers do, as the client suggests them; the runtime may map a
/// controller otherwise, and lets the player change it.
pub const CONTROLLERS: Group = Group {
    name: "Controllers",
    bindings: &[
        line("Trigger", "Click what the hand points at"),
        line(
            "Trigger held, pointing at a globe over the board",
            "Turn it with the hand",
        ),
        line(
            "Grip or trigger held, a hand on a figure that may move, or on a glowing die",
            "Pick it up and carry it; let go where it is to stand, or on the unit that takes the die",
        ),
        line(
            "Grip held, a hand on any figure while nothing is asked",
            "Pick it up to look at it; let go, and it is back where it stood",
        ),
        line(
            "Grip held, a hand on the slab beside a seat's emblem",
            "Pick it up to read it; let go, and it is back where it lay",
        ),
        line(
            "Grip held, a hand on a globe over the board",
            "Carry it, and turn it; let go, and it hangs there",
        ),
        line(
            "The same with both hands, pulled apart or together",
            "Make the globe larger or smaller",
        ),
        line(
            "Either grip tapped twice, pointing at a globe",
            "Have it hang where it did at first",
        ),
        line(
            "Grip held, pointing at a figure, a slab or a globe from afar; then the hand yanked back or up",
            "Have it fly into the hand",
        ),
        line(
            "Grip held, a hand on a corner of the board or of the slate, or on an edge of a slab in the other \
             hand, then moved",
            "Make the table, the slate or the slab larger or smaller",
        ),
        line("A or X (the lower face button)", "Play the move built"),
        line(
            "B or Y (the upper face button)",
            "Take back the last choice",
        ),
        line(
            "The same, looking at the slate in the left hand",
            "Go back in what is read on it",
        ),
        line("Left stick", "Walk ahead or back, slide sideways"),
        line(
            "Right stick",
            "Turn, rise or sink; pointing at a panel, scroll it",
        ),
        line("Left stick, pressed", "Sit at the table again"),
        line("Right stick pressed, or the right Menu button", "This menu"),
        line("Left Menu or View button", "The headset's menu"),
        line(
            "Both grips held, hands pulled apart or together",
            "Zoom a map in its board",
        ),
        line(
            "Both grips held, one hand moved",
            "Move a zoomed map in its board",
        ),
        line(
            "Either grip tapped twice, an area of a map pointed at",
            "Zoom in on that area; on the same one again, the whole map",
        ),
        line(
            "Right bumper on the Steam Frame, right trackpad pressed on an Index controller",
            "Change between the action buttons on the board and what the seats have there, which also change \
             by themselves as it is your turn or another's",
        ),
        line(
            "Left bumper on the Steam Frame, left trackpad pressed on an Index controller",
            "Bring up the slate in the left hand, with the game's menu on it, or put it away",
        ),
        line(
            "Left or right on the Steam Frame's directional pad",
            "While the slate is up, turn its tabs",
        ),
        line(
            "Right Y on the Steam Frame, else the left grip let go",
            "Show or hide the HUD",
        ),
    ],
};

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;
    use std::path::{Path, PathBuf};

    /// Keys that only hold others back while they are down.
    const HOLDING: [&str; 6] = [
        "ControlLeft",
        "ControlRight",
        "AltLeft",
        "AltRight",
        "SuperLeft",
        "SuperRight",
    ];

    fn files(dir: &Path, out: &mut Vec<PathBuf>) {
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                files(&path, out);
            } else if path.extension().is_some_and(|e| e == "rs") {
                out.push(path);
            }
        }
    }

    /// A file's code without its tests: up to a `#[cfg(test)]` that a module follows.
    fn without_tests(text: &str) -> &str {
        let mut at = 0;
        for line in text.split_inclusive('\n') {
            let rest = &text[at + line.len()..];
            if line.trim() == "#[cfg(test)]" && rest.trim_start().starts_with("mod ") {
                return &text[..at];
            }
            at += line.len();
        }
        text
    }

    /// The names after `prefix` in `text`: `KeyCode::KeyC` is `KeyC`.
    fn named(text: &str, prefix: &str, out: &mut BTreeSet<String>) {
        for (at, _) in text.match_indices(prefix) {
            let name: String = text[at + prefix.len()..]
                .chars()
                .take_while(|c| c.is_ascii_alphanumeric())
                .collect();
            if !name.is_empty() {
                out.insert(name);
            }
        }
    }

    fn debug_names<T: std::fmt::Debug>(all: impl Iterator<Item = T>) -> BTreeSet<String> {
        all.map(|x| format!("{x:?}")).collect()
    }

    #[test]
    fn every_key_and_button_the_client_reads_is_listed_and_nothing_more() {
        let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let mut paths = Vec::new();
        files(&src, &mut paths);
        let (mut codes, mut buttons) = (BTreeSet::new(), BTreeSet::new());
        let mut wheel = false;
        for path in &paths {
            let name = path.file_name().unwrap().to_string_lossy();
            // The headset's keyboard sends keys; this file lists them.
            if name == "vr_keyboard.rs" || name == "key_bindings.rs" {
                continue;
            }
            let text = std::fs::read_to_string(path).unwrap();
            let code = without_tests(&text);
            named(code, "KeyCode::", &mut codes);
            named(code, "MouseButton::", &mut buttons);
            // A picking pointer's primary button is the left one.
            if code.contains("PointerButton::Primary") {
                buttons.insert("Left".to_string());
            }
            wheel |= code.contains("AccumulatedMouseScroll");
        }
        for holding in HOLDING {
            codes.remove(holding);
        }
        let all = || GROUPS.iter().flat_map(|g| g.bindings.iter());
        let listed_codes = debug_names(all().flat_map(|b| b.codes.iter()));
        let listed_buttons = debug_names(all().flat_map(|b| b.buttons.iter()));
        assert_eq!(codes, listed_codes, "the keys read, and the keys listed");
        assert_eq!(
            buttons, listed_buttons,
            "the buttons read, and those listed"
        );
        assert!(wheel, "the wheel is read");
        assert!(all().any(|b| b.keys.starts_with("Wheel")), "and listed");
    }

    #[test]
    fn a_test_module_is_cut_off_and_an_item_for_tests_is_not() {
        let text = "a\n#[cfg(test)]\nfn for_test() {}\nb\n#[cfg(test)]\nmod tests {\nc\n}\n";
        assert_eq!(
            without_tests(text),
            "a\n#[cfg(test)]\nfn for_test() {}\nb\n"
        );
        let mut found = BTreeSet::new();
        named("KeyCode::KeyT, KeyCode::F5)", "KeyCode::", &mut found);
        assert_eq!(found, BTreeSet::from(["KeyT".into(), "F5".into()]));
    }

    #[test]
    fn every_line_says_what_is_pressed_and_what_it_does() {
        for group in GROUPS.iter().chain([&CONTROLLERS]) {
            assert!(!group.bindings.is_empty(), "{}", group.name);
            for b in group.bindings {
                assert!(!b.keys.is_empty() && !b.does.is_empty(), "{b:?}");
            }
        }
    }

    /// Both columns hold groups, and about as many lines each, so neither runs on alone.
    #[test]
    fn the_two_columns_share_the_groups() {
        let (first, second) = GROUPS.split_at(FIRST_COLUMN);
        assert!(!first.is_empty() && !second.is_empty());
        let lines =
            |groups: &[Group]| -> usize { groups.iter().map(|g| 1 + g.bindings.len()).sum() };
        assert!(
            lines(first).abs_diff(lines(second)) <= 4,
            "{} lines and {}",
            lines(first),
            lines(second)
        );
    }
}
