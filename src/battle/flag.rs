//! A flag planted where a battle is fought, for a game whose look has `[battle.flag]` (look format 105): it
//! drops into the battle's position as the battle begins and strikes the ground with a sound, stands there with
//! the emblems of both seats on it while the battle's card is up, and is drawn up and away once it is over. So
//! it is seen on the board, from any side of it and with the card out of sight, where the battle is and whose.
//! Nothing here names a game.
//!
//! The board plants it (`board::plant_flag`, which knows its pieces and what stands there): [`spot`] says where,
//! behind what stands there and clear of it, for the dice are thrown before it (`battle::arrange`). A battle a
//! game was opened in the middle of has its flag standing already.
//!
//! [`spot`] and [`pose`] have no systems in them.

use std::f32::consts::{PI, TAU};

use bevy::prelude::*;

use crate::sounds::Own;

/// How long it falls, how long it shivers once it has struck, and how long it takes to be gone, in seconds; and
/// from how high it falls, against its own height.
const FALLS: f32 = 0.30;
const SHIVERS: f32 = 0.9;
const LEAVES: f32 = 0.35;
const FROM: f32 = 2.6;
/// How far it leans as it strikes, and how often it goes to and fro in a second.
const LEANS: f32 = 0.16;
const SWINGS: f32 = 4.5;

/// The flag of the battle under way: where it stands, how tall it is there, how long since it was let go of,
/// and, once the battle is over, how long since that.
#[derive(Component, Debug, Clone, PartialEq)]
pub struct Flag {
    /// The battle's position, and the color words of its two sides.
    pub of: (String, [String; 2]),
    pub stands: Transform,
    pub tall: f32,
    pub secs: f32,
    pub gone: Option<f32>,
    /// As it strikes the ground.
    pub sound: Option<String>,
}

impl Flag {
    /// One let go of over where it stands, or, `at_once`, standing there.
    pub fn new(
        of: (String, [String; 2]),
        stands: Transform,
        tall: f32,
        sound: Option<String>,
        at_once: bool,
    ) -> Self {
        Flag {
            of,
            stands,
            tall,
            secs: if at_once { FALLS + SHIVERS } else { 0.0 },
            gone: None,
            sound,
        }
    }
}

/// How it is `secs` after it was let go of, against how it stands: how high over the ground, against its
/// height, and how it leans.
pub fn pose(secs: f32) -> (f32, Quat) {
    let fallen = (secs / FALLS).clamp(0.0, 1.0);
    let since = (secs - FALLS).max(0.0);
    let left = (1.0 - since / SHIVERS).clamp(0.0, 1.0);
    let swing = if secs < FALLS {
        fallen * LEANS
    } else {
        LEANS * left * left * (TAU * SWINGS * since).cos()
    };
    // Faster and faster, as anything let go of.
    (
        FROM * (1.0 - fallen * fallen),
        Quat::from_rotation_z(swing) * Quat::from_rotation_x(0.4 * swing),
    )
}

/// Where a flag whose foot is `foot` across from its middle stands (x, z) at a position with `room` round its
/// `middle`: clear of what stands there (`standing`, boxes) and on the position's own ground (`inside`), as near
/// the middle as that leaves, and behind what stands there, rather than beside it or before it. Where there is
/// no such place, the one that is covered the least.
pub fn spot(
    middle: Vec2,
    room: f32,
    foot: f32,
    standing: &[Rect],
    inside: impl Fn(Vec2) -> bool,
) -> Vec2 {
    const ROUND: usize = 16;
    const OUT: usize = 9;
    let step = (room * 1.8 / OUT as f32).max(foot * 0.5);
    let covered = |at: Vec2| -> f32 {
        let own = Rect::from_center_half_size(at, Vec2::splat(foot));
        (standing.iter().map(|b| b.intersect(own)))
            .filter(|b| !b.is_empty())
            .map(|b| b.width() * b.height())
            .sum()
    };
    // Straight behind first (-y here), then to either side by turns, and before the rest.
    let ways = (0..ROUND).map(|i| {
        let off = i.div_ceil(2) as f32 * TAU / ROUND as f32;
        let turn = -PI / 2.0 + if i % 2 == 1 { off } else { -off };
        (Vec2::from_angle(turn), off)
    });
    let mut best: Option<(f32, f32, Vec2)> = None;
    for (way, off) in ways {
        for k in 0..=OUT {
            let out = step * k as f32;
            let at = middle + way * out;
            if !inside(at) {
                break;
            }
            // A step to the front costs as much as one and a half further out.
            let far = out + off / PI * room * 1.5;
            let one = (covered(at), far, at);
            if best.is_none_or(|b| (one.0, one.1) < (b.0, b.1)) {
                best = Some(one);
            }
        }
    }
    best.map_or(middle, |(.., at)| at)
}

/// Lets each fall, strike and shiver, and draws one whose battle is over up and away.
pub fn wave(
    mut commands: Commands,
    time: Res<Time>,
    mut flags: Query<(Entity, &mut Flag, &mut Transform)>,
    mut own: MessageWriter<Own>,
) {
    for (entity, mut flag, mut at) in &mut flags {
        let before = flag.secs;
        if before >= FALLS + SHIVERS && flag.gone.is_none() {
            continue;
        }
        flag.secs += time.delta_secs();
        if before < FALLS && flag.secs >= FALLS {
            own.write_batch(flag.sound.clone().map(Own));
        }
        let (high, leans) = pose(flag.secs);
        let mut now = flag.stands;
        now.translation.y += high * flag.tall;
        now.rotation = leans * now.rotation;
        if let Some(gone) = &mut flag.gone {
            *gone += time.delta_secs();
            let left = (1.0 - *gone / LEAVES).clamp(0.0, 1.0);
            if left <= 0.0 {
                commands.entity(entity).despawn();
                continue;
            }
            now.translation.y += (1.0 - left * left) * flag.tall;
            now.scale *= left.max(1e-3);
        }
        at.set_if_neq(now);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ANYWHERE: fn(Vec2) -> bool = |_| true;

    #[test]
    fn it_stands_behind_what_stands_there_and_clear_of_it() {
        let middle = Vec2::new(0.1, -0.2);
        assert_eq!(
            spot(middle, 0.04, 0.004, &[], ANYWHERE),
            middle,
            "nothing there"
        );
        let crowd = [
            Rect::from_center_half_size(middle, Vec2::splat(0.008)),
            Rect::from_center_half_size(middle + Vec2::new(0.018, 0.0), Vec2::splat(0.008)),
        ];
        let at = spot(middle, 0.04, 0.004, &crowd, ANYWHERE);
        let own = Rect::from_center_half_size(at, Vec2::splat(0.004));
        assert!(crowd.iter().all(|b| b.intersect(own).is_empty()), "{at}");
        assert!(at.y < middle.y && at.distance(middle) < 0.04, "{at}");
    }

    #[test]
    fn it_stands_on_the_position_s_own_ground() {
        // The ground ends right behind what stands there, and to its left.
        let thing = [Rect::from_center_half_size(Vec2::ZERO, Vec2::splat(0.01))];
        let inside = |p: Vec2| p.y > -0.012 && p.x > -0.012;
        let at = spot(Vec2::ZERO, 0.03, 0.004, &thing, inside);
        assert!(inside(at) && at.x > 0.0, "{at}");
        // Where all of it is covered it still stands within it.
        let all = [Rect::from_center_half_size(Vec2::ZERO, Vec2::splat(1.0))];
        assert!(inside(spot(Vec2::ZERO, 0.03, 0.004, &all, inside)));
    }

    #[test]
    fn it_falls_strikes_and_comes_to_rest() {
        assert_eq!(pose(0.0).0, FROM);
        assert!(pose(0.1).0 > pose(0.2).0);
        assert_eq!(pose(FALLS).0, 0.0);
        let lean = |secs: f32| pose(secs).1.to_axis_angle().1;
        assert!(lean(FALLS + 0.02) > 0.1, "it shivers");
        assert!(lean(FALLS + SHIVERS) < 1e-3, "and stands still");
    }

    #[test]
    fn it_is_heard_as_it_strikes_and_is_gone_after_the_battle() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .add_message::<Own>()
            .add_systems(Update, wave)
            .insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
                std::time::Duration::from_millis(50),
            ));
        let of = ("a".to_string(), ["red".to_string(), "blue".to_string()]);
        let mut plant = |at_once| {
            let stands = Transform::from_xyz(1.0, 0.0, 0.0);
            let sound = Some("strikes.ogg".to_string());
            let flag = Flag::new(of.clone(), stands, 0.05, sound, at_once);
            app.world_mut().spawn((flag, stands)).id()
        };
        let [dropped, standing] = [plant(false), plant(true)];
        let mut heard = 0;
        for _ in 0..40 {
            app.update();
            let mut said = app.world_mut().resource_mut::<Messages<Own>>();
            heard += said.drain().count();
        }
        assert_eq!(heard, 1, "the one that was dropped");
        for flag in [dropped, standing] {
            assert_eq!(
                app.world().get::<Transform>(flag).unwrap().translation.x,
                1.0
            );
            app.world_mut().get_mut::<Flag>(flag).unwrap().gone = Some(0.0);
        }
        for _ in 0..10 {
            app.update();
        }
        let mut left = app.world_mut().query::<&Flag>();
        assert_eq!(left.iter(app.world()).count(), 0);
    }
}
