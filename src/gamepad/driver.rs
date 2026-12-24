//! Reads the controllers of this machine for Bevy, in place of Bevy's own plugin for it. That one
//! panics, and the client ends, where a word comes from a controller it has not met; gilrs, below
//! it, does where a device that has just gone does not answer. Neither is worth a game: here
//!
//! - what is said of a controller that is not there is passed over;
//! - where gilrs gives up, everything is let go of and it is started anew a moment later.
//!
//! The gilrs-core under it is our copy (`vendor/gilrs-core`): the published one loses some of what a
//! controller says through Steam on Windows, and a button let go of stays down.

use std::collections::HashMap;
use std::panic::{AssertUnwindSafe, catch_unwind};

use bevy::input::InputSystems;
use bevy::input::gamepad::{
    GamepadConnection, GamepadConnectionEvent, RawGamepadAxisChangedEvent,
    RawGamepadButtonChangedEvent, RawGamepadEvent,
};
use bevy::platform::cell::SyncCell;
use bevy::prelude::*;
use gilrs::ev::{Code, filter::axis_dpad_to_button};
use gilrs::{EventType, Filter, Gilrs, GilrsBuilder};

pub struct DriverPlugin;

impl Plugin for DriverPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(Driver {
            gilrs: None,
            pads: Pads::default(),
            start: Some(0.0),
        })
        .add_systems(PreUpdate, read.before(InputSystems));
    }
}

/// How long after gilrs has given up it is started anew, in seconds.
const AGAIN: f32 = 1.0;

#[derive(Resource)]
struct Driver {
    gilrs: Option<SyncCell<Gilrs>>,
    pads: Pads,
    /// How long until gilrs is started, if it is to be, in seconds.
    start: Option<f32>,
}

/// What is heard of a controller.
#[derive(Clone, Debug, PartialEq)]
enum Said {
    Here {
        name: String,
        vendor_id: Option<u16>,
        product_id: Option<u16>,
    },
    Gone,
    Button(GamepadButton, f32),
    Axis(GamepadAxis, f32),
}

/// The controllers met, by gilrs's number: each has its entity from then on, and is there or not.
#[derive(Default)]
struct Pads(HashMap<usize, (Entity, bool)>);

impl Pads {
    /// What Bevy is to be told of something heard.
    fn hear(
        &mut self,
        id: usize,
        said: Said,
        new: impl FnOnce() -> Entity,
    ) -> Vec<RawGamepadEvent> {
        let known = self.0.get(&id).copied();
        let gone = |pad| GamepadConnectionEvent::new(pad, GamepadConnection::Disconnected).into();
        match (said, known) {
            (
                Said::Here {
                    name,
                    vendor_id,
                    product_id,
                },
                _,
            ) => {
                let pad = known.map_or_else(new, |(pad, _)| pad);
                self.0.insert(id, (pad, true));
                let here = GamepadConnection::Connected {
                    name,
                    vendor_id,
                    product_id,
                };
                // One that came back before it was heard to go holds nothing any more.
                let before = known.filter(|(_, there)| *there).map(|_| gone(pad));
                let here = GamepadConnectionEvent::new(pad, here).into();
                before.into_iter().chain([here]).collect()
            }
            (Said::Gone, Some((pad, true))) => {
                self.0.insert(id, (pad, false));
                vec![gone(pad)]
            }
            (Said::Button(button, value), Some((pad, true))) => {
                vec![RawGamepadButtonChangedEvent::new(pad, button, value).into()]
            }
            (Said::Axis(axis, value), Some((pad, true))) => {
                vec![RawGamepadAxisChangedEvent::new(pad, axis, value).into()]
            }
            // Not there, as far as is known.
            _ => vec![],
        }
    }

    /// Lets go of every one, as another gilrs numbers them anew.
    fn leave(&mut self) -> Vec<RawGamepadEvent> {
        let there = self.0.drain().filter(|(_, (_, there))| *there);
        there
            .map(|(_, (pad, _))| {
                GamepadConnectionEvent::new(pad, GamepadConnection::Disconnected).into()
            })
            .collect()
    }
}

fn read(
    mut commands: Commands,
    time: Res<Time<Real>>,
    mut driver: ResMut<Driver>,
    mut events: MessageWriter<RawGamepadEvent>,
    mut connections: MessageWriter<GamepadConnectionEvent>,
) {
    let Driver {
        gilrs,
        pads,
        start: wait,
    } = &mut *driver;
    let mut tell = |said: Vec<RawGamepadEvent>| {
        for event in said {
            if let RawGamepadEvent::Connection(connection) = &event {
                connections.write(connection.clone());
            }
            events.write(event);
        }
    };
    if let Some(left) = wait {
        *left -= time.delta_secs();
        if *left <= 0.0 {
            *wait = None;
            let Some((fresh, here)) = start() else {
                return;
            };
            for (id, said) in here {
                tell(pads.hear(id, said, || commands.spawn_empty().id()));
            }
            *gilrs = Some(SyncCell::new(fresh));
        }
    }
    let Some(reads) = gilrs else {
        return;
    };
    let Ok(heard) = catch_unwind(AssertUnwindSafe(|| listen(reads.get()))) else {
        warn!("controllers: reading them failed, and is started anew");
        // Its thread may take as long as it likes to end.
        let broken = gilrs.take();
        std::thread::spawn(move || drop(broken));
        tell(pads.leave());
        *wait = Some(AGAIN);
        return;
    };
    for (id, said) in heard {
        tell(pads.hear(id, said, || commands.spawn_empty().id()));
    }
}

/// Starts gilrs, and finds the controllers that are there.
fn start() -> Option<(Gilrs, Vec<(usize, Said)>)> {
    let begun = catch_unwind(|| {
        // As Bevy has it: its own settings say what a stick at rest is.
        let gilrs = GilrsBuilder::new()
            .with_default_filters(false)
            .set_update_state(false)
            .build()
            .map_err(|e| warn!("controllers: {e}"))
            .ok()?;
        let here = gilrs.gamepads().map(|(id, pad)| (id.into(), here(&pad)));
        let here = here.collect();
        Some((gilrs, here))
    });
    begun.ok().flatten()
}

fn here(pad: &gilrs::Gamepad) -> Said {
    Said::Here {
        name: pad.name().to_string(),
        vendor_id: pad.vendor_id(),
        product_id: pad.product_id(),
    }
}

fn listen(gilrs: &mut Gilrs) -> Vec<(usize, Said)> {
    let mut heard = vec![];
    while let Some(event) = gilrs.next_event().filter_ev(&axis_dpad_to_button, gilrs) {
        gilrs.update(&event);
        let said = match event.event {
            EventType::Connected => here(&gilrs.gamepad(event.id)),
            EventType::Disconnected => Said::Gone,
            EventType::ButtonChanged(b, value, code) => Said::Button(button(b, code), value),
            EventType::AxisChanged(a, value, code) => match axis(a, code) {
                Some(axis) => Said::Axis(axis, value),
                None => continue,
            },
            _ => continue,
        };
        heard.push((event.id.into(), said));
    }
    gilrs.inc();
    heard
}

fn button(button: gilrs::Button, code: Code) -> GamepadButton {
    use gilrs::Button as B;
    match button {
        B::South => GamepadButton::South,
        B::East => GamepadButton::East,
        B::North => GamepadButton::North,
        B::West => GamepadButton::West,
        B::C => GamepadButton::C,
        B::Z => GamepadButton::Z,
        B::LeftTrigger => GamepadButton::LeftTrigger,
        B::LeftTrigger2 => GamepadButton::LeftTrigger2,
        B::RightTrigger => GamepadButton::RightTrigger,
        B::RightTrigger2 => GamepadButton::RightTrigger2,
        B::Select => GamepadButton::Select,
        B::Start => GamepadButton::Start,
        B::Mode => GamepadButton::Mode,
        B::LeftThumb => GamepadButton::LeftThumb,
        B::RightThumb => GamepadButton::RightThumb,
        B::DPadUp => GamepadButton::DPadUp,
        B::DPadDown => GamepadButton::DPadDown,
        B::DPadLeft => GamepadButton::DPadLeft,
        B::DPadRight => GamepadButton::DPadRight,
        B::Unknown => GamepadButton::Other(code.into_u32()),
    }
}

fn axis(axis: gilrs::Axis, code: Code) -> Option<GamepadAxis> {
    use gilrs::Axis as A;
    Some(match axis {
        A::LeftStickX => GamepadAxis::LeftStickX,
        A::LeftStickY => GamepadAxis::LeftStickY,
        A::LeftZ => GamepadAxis::LeftZ,
        A::RightStickX => GamepadAxis::RightStickX,
        A::RightStickY => GamepadAxis::RightStickY,
        A::RightZ => GamepadAxis::RightZ,
        A::Unknown => GamepadAxis::Other(code.into_u32()),
        // Buttons by now (`axis_dpad_to_button`).
        A::DPadX | A::DPadY => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn here() -> Said {
        Said::Here {
            name: "A pad".into(),
            vendor_id: None,
            product_id: None,
        }
    }

    fn of(n: u32) -> Entity {
        Entity::from_raw_u32(n).unwrap()
    }

    /// The controllers told of as there (true) or gone.
    fn connections(events: &[RawGamepadEvent]) -> Vec<(Entity, bool)> {
        let of = |e: &RawGamepadEvent| match e {
            RawGamepadEvent::Connection(c) => Some((c.gamepad, c.connected())),
            _ => None,
        };
        events.iter().filter_map(of).collect()
    }

    #[test]
    fn what_is_said_of_a_controller_that_is_not_there_is_passed_over() {
        let mut pads = Pads::default();
        let new = || -> Entity { panic!("none is met") };
        let press = Said::Button(GamepadButton::South, 1.0);
        assert_eq!(pads.hear(3, Said::Gone, new), []);
        assert_eq!(pads.hear(3, press.clone(), new), []);
        pads.hear(3, here(), || of(1));
        assert_eq!(pads.hear(3, press.clone(), new).len(), 1);
        let gone = pads.hear(3, Said::Gone, new);
        assert_eq!(connections(&gone), [(of(1), false)]);
        assert_eq!(pads.hear(3, Said::Gone, new), [], "told of once");
        assert_eq!(pads.hear(3, press, new), []);
    }

    #[test]
    fn one_that_comes_back_is_the_one_it_was_and_holds_nothing() {
        let mut pads = Pads::default();
        let met = pads.hear(0, here(), || of(1));
        assert_eq!(connections(&met), [(of(1), true)]);
        // Its going was missed.
        let back = pads.hear(0, here(), || of(2));
        assert_eq!(connections(&back), [(of(1), false), (of(1), true)]);
        pads.hear(0, Said::Gone, || of(2));
        let back = pads.hear(0, here(), || of(2));
        assert_eq!(connections(&back), [(of(1), true)]);
    }

    #[test]
    fn gilrs_core_is_ours_which_loses_nothing_steam_says() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let read = |file: &str| {
            let text = std::fs::read_to_string(root.join(file)).unwrap();
            text.replace("\r\n", "\n")
        };
        let lock = read("Cargo.lock");
        let built: Vec<&str> = lock
            .split("[[package]]")
            .filter(|p| p.contains("name = \"gilrs-core\"\n"))
            .collect();
        assert_eq!(built.len(), 1, "one gilrs-core is built");
        // A published one has a source. An upgrade of gilrs can leave the patch unused, and
        // Cargo only warns of it.
        assert!(
            !built[0].contains("source = "),
            "the published gilrs-core is built: vendor/gilrs-core/README.md"
        );
        let reads = read("vendor/gilrs-core/src/platform/windows_wgi/gamepad.rs");
        assert!(
            !reads.contains(".time() =="),
            "a reading is passed over for its time"
        );
    }

    #[test]
    fn all_are_let_go_of_as_they_are_read_anew() {
        let mut pads = Pads::default();
        for n in 1..4 {
            pads.hear(n as usize, here(), || of(n));
        }
        pads.hear(2, Said::Gone, || of(9));
        let left = connections(&pads.leave());
        assert_eq!(left.len(), 2, "one had gone");
        assert!(left.contains(&(of(1), false)) && left.contains(&(of(3), false)));
        assert_eq!(pads.leave(), []);
    }
}
