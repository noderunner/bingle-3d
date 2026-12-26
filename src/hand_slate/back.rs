//! The button that goes back (B, or Y), while the player is at the slate in the hand: it goes a step back in what
//! is read there, and takes back nothing of the move they are building.
//!
//! - **They are at it** ([`AtSlate`]) while it is up and their head is turned to it ([`is_looked_at`]), or the
//!   beam of either hand is on it. The eyes go to a thing before the head does, so a head turned a little past its
//!   edge is turned to it still.
//! - **A step** ([`step`]) is what a click on the slate's own way back would be: from a page of the book to the
//!   one before it, from the first to the seat's card, from the card to the board; then the voice chat's
//!   panel is put away, and the chat's or the history's tab left for the seats'. **With nothing left to go back
//!   from it does nothing**: a press too many must not take back a choice.
//!
//! `vr.rs` reads the button and [`AtSlate`]. [`is_looked_at`] has no Bevy systems in it.

use bevy::prelude::*;

use super::{HandSlate, SHAPE, TheSlate, prompt};
use crate::game_panel::SeatCards;
use crate::ray_pointer::{Panel, RayPointer};
use crate::side::OnFace;
use crate::status_board::card::Reading;
use crate::status_board::chat_page::More;
use crate::status_board::{Tab, Tabs, Turner};
use crate::vr_hud::HudHead;

/// How far past the slate's edge the head may be turned, in radians.
const PAST: f32 = 0.14;

/// Whether the player is at the slate: looks at it, or points at it.
#[derive(Resource, Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct AtSlate(pub bool);

/// A step back in what is read on the slate is asked for.
#[derive(Message, Debug, Clone, Copy, PartialEq, Eq)]
pub struct StepBack;

pub(super) fn add(app: &mut App) {
    app.init_resource::<AtSlate>()
        .add_message::<StepBack>()
        .add_systems(Update, (attend, step));
}

/// Whether a head there is turned to a slate that stands at `slate`, or to the section over it: to its face, and
/// not to its back.
fn is_looked_at(head: Transform, slate: &GlobalTransform) -> bool {
    let to_slate = slate.affine().inverse();
    let eyes = to_slate.transform_point3(head.translation);
    let way = to_slate.transform_vector3(*head.forward());
    if eyes.z <= 0.0 || way.z >= -1e-6 {
        return false;
    }
    let at = eyes + way * (eyes.z / -way.z);
    let half = SHAPE.whole() / 2.0;
    let top = half.y + prompt::OVER.tablet().y;
    let nearest = Vec3::new(at.x.clamp(-half.x, half.x), at.y.clamp(-half.y, top), 0.0);
    (nearest - eyes).angle_between(way) <= PAST
}

fn attend(
    slate: Option<Res<TheSlate>>,
    (open, face): (Res<HandSlate>, Res<OnFace>),
    head: Option<Res<HudHead>>,
    places: Query<&GlobalTransform>,
    panels: Query<&Panel>,
    beams: Query<&RayPointer>,
    mut at: ResMut<AtSlate>,
) {
    let up = slate.filter(|_| open.open && face.0.is_some());
    let is = up.is_some_and(|slate| {
        let pointed = (panels.get(slate.made.hung.quad))
            .is_ok_and(|panel| beams.iter().any(|beam| beam.is_on(panel)));
        let looked = (head.and_then(|h| h.0))
            .zip(places.get(slate.made.node).ok())
            .is_some_and(|(head, slate)| is_looked_at(head, slate));
        pointed || looked
    });
    at.set_if_neq(AtSlate(is));
}

/// Goes a step back.
fn step(
    mut asked: MessageReader<StepBack>,
    reading: Option<ResMut<Reading>>,
    cards: Option<ResMut<SeatCards>>,
    (tabs, more): (Option<Res<Tabs>>, Option<ResMut<More>>),
    mut turner: Turner,
) {
    if asked.read().count() == 0 {
        return;
    }
    if let (Some(mut reading), Some(mut cards)) = (reading, cards)
        && reading.step_back(&mut cards)
    {
        return;
    }
    // The rest of the voice chat, over the chat's page.
    if let Some(mut more) = more.filter(|m| m.0) {
        more.0 = false;
        return;
    }
    if tabs.is_some_and(|tabs| tabs.chosen != Tab::Seats) {
        turner.turn_to(Tab::Seats);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::net::{LookBack, Net, WatchStatus};

    #[test]
    fn a_slate_is_looked_at_by_a_head_turned_to_it_and_never_from_behind() {
        let slate = GlobalTransform::from(
            Transform::from_xyz(-0.1, 1.1, -0.4).with_rotation(Quat::from_rotation_x(-0.4)),
        );
        let eyes = Vec3::new(0.0, 1.3, 0.0);
        let looking = |to: Vec3| Transform::from_translation(eyes).looking_at(to, Vec3::Y);
        let on = |x: f32, y: f32| slate.transform_point(Vec3::new(x, y, 0.0));
        let half = SHAPE.whole() / 2.0;
        for at in [
            on(0.0, 0.0),
            on(-half.x, -half.y),
            on(half.x, half.y),
            // The section over it, and a little past its edge.
            on(0.0, half.y + 0.03),
            on(half.x + 0.03, 0.0),
        ] {
            assert!(is_looked_at(looking(at), &slate), "{at}");
        }
        for at in [
            on(half.x + 0.25, 0.0),
            on(0.0, -half.y - 0.25),
            eyes + Vec3::Z,
        ] {
            assert!(!is_looked_at(looking(at), &slate), "{at}");
        }
        let behind = Transform::from_translation(slate.transform_point(Vec3::new(0.0, 0.0, -0.4)));
        assert!(!is_looked_at(
            behind.looking_at(slate.translation(), Vec3::Y),
            &slate
        ));
    }

    #[test]
    fn a_step_back_puts_away_what_is_read_and_then_leaves_the_tab_and_no_move() {
        let (net, _) = Net::for_test();
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .insert_resource(net)
            .init_resource::<WatchStatus>()
            .init_resource::<LookBack>()
            .init_resource::<crate::chat::GameChat>()
            .init_resource::<crate::history::Page>()
            .init_resource::<SeatCards>()
            .init_resource::<More>()
            .init_resource::<Tabs>()
            .insert_resource(Reading::on_screen("R", 1))
            .add_message::<StepBack>()
            .add_systems(Update, step);
        app.world_mut().resource_mut::<SeatCards>().toggle("R", 1);
        app.world_mut().resource_mut::<More>().0 = true;
        app.world_mut().resource_mut::<Tabs>().chosen = Tab::Chat;
        app.world_mut().resource_mut::<crate::chat::GameChat>().open = true;
        let now = |app: &App| {
            let world = app.world();
            (
                world.resource::<SeatCards>().open_in("R").is_some(),
                world.resource::<More>().0,
                world.resource::<crate::chat::GameChat>().open,
            )
        };
        app.update();
        assert_eq!(now(&app), (true, true, true), "nothing by itself");
        let mut back = || {
            app.world_mut().write_message(StepBack);
            app.update();
            now(&app)
        };
        assert_eq!(back(), (false, true, true), "the card");
        // Off the screen once it is closed, as the board says of it.
        app.world_mut().insert_resource(Reading::default());
        let mut back = || {
            app.world_mut().write_message(StepBack);
            app.update();
            now(&app)
        };
        assert_eq!(back(), (false, false, true), "the voice chat's panel");
        assert_eq!(back(), (false, false, false), "the chat's tab");
        app.world_mut().resource_mut::<Tabs>().chosen = Tab::Seats;
        app.world_mut().write_message(StepBack);
        app.update();
        assert_eq!(now(&app), (false, false, false), "and there it stays");
    }
}
