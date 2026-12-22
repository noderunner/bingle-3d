//! What a game's look puts in the room its board stands in (`[environment] inlay` and `sitter`):
//! a piece of the game's, drawn as large as the floor and sunk in it, whose light is the color
//! of the seat to play; and a figure in the seat of everyone but the player, in their color, who
//! breathes there and now and then does something else.
//!
//! `scene.rs` puts them where the place has room for them (`environment::Pedestal`), with the
//! pedestal and the seats, and takes them away with those.

use std::collections::BTreeMap;

use bevy::ecs::system::SystemParam;
use bevy::prelude::*;

use crate::emblems::lit_seat;
use crate::environment::{Laid, Sitter};
use crate::graphics::Graphics;
use crate::net::WatchStatus;
use crate::outline::Shelled;
use crate::rig::{self, Rigs};
use crate::toon::Toons;
use crate::{props, showcase};

pub struct SittersPlugin;

impl Plugin for SittersPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, (light, stir));
    }
}

/// A piece that is the room's, dressed as it is made: not one of the board's, whose systems
/// know theirs by their meshes.
#[derive(Component, Debug, Clone, Copy)]
pub struct OfRoom;

/// What a figure is made with.
#[derive(SystemParam)]
pub struct Figures<'w> {
    server: Res<'w, AssetServer>,
    materials: ResMut<'w, Assets<StandardMaterial>>,
    toons: ResMut<'w, Toons>,
    rigs: ResMut<'w, Rigs>,
}

impl Figures<'_> {
    /// A material as it is made, if it is.
    pub fn of(&self, material: &Handle<StandardMaterial>) -> Option<StandardMaterial> {
        self.materials.get(material).cloned()
    }

    /// A copy of a material, its own color gone over to a player's paint by `share`; and what it
    /// reflects and the light it has of its own, if they have a color.
    pub fn painted(
        &mut self,
        of: &Handle<StandardMaterial>,
        paint: Color,
        share: f32,
    ) -> Option<Handle<StandardMaterial>> {
        let mut made = self.materials.get(of)?.clone();
        let own = made.base_color.to_linear();
        let paint = paint.to_linear();
        made.base_color = own.mix(&paint, share).into();
        if made.specular_tint != Color::WHITE {
            let pale = paint.mix(&LinearRgba::WHITE, PALER);
            made.specular_tint = made.specular_tint.to_linear().mix(&pale, share).into();
        }
        let glow = made.emissive;
        let most = glow.red.max(glow.green).max(glow.blue);
        made.emissive = glow.mix(&(paint * most), share);
        Some(self.materials.add(made))
    }
}

/// How much paler than a paint what a painted thing reflects is tinted.
const PALER: f32 = 0.25;

/// How a light in the floor looks: its color, and what it gives off.
type Lit = (LinearRgba, LinearRgba);

/// A part of the piece in the floor that is lit for the seat to play: in what way for each, and
/// while nobody is.
#[derive(Component)]
struct FloorLight {
    rest: Lit,
    seats: BTreeMap<u32, Lit>,
}

/// How long the floor's light takes to go most of the way (all but a third) to another color.
const TURNS: f32 = 0.35;

/// Lays a piece in the floor under `root`, with no line round it. Its parts after the first are
/// lit for the seat to play as that seat's piece's are.
pub fn lay(
    commands: &mut Commands,
    figures: &mut Figures,
    root: Entity,
    piece: &Laid,
    seats: &BTreeMap<u32, Laid>,
) {
    let shown = &piece.shown;
    for (i, name) in crate::assets::model_parts(&shown.model).iter().enumerate() {
        let of = |shown: &showcase::Shown| {
            let own = shown.parts.iter().find(|(part, _)| part == name);
            own.map_or_else(|| shown.material.clone(), |(_, spec)| spec.clone())
        };
        let made = of(shown).build(&figures.server);
        let look = |spec: &crate::look::MaterialSpec| -> Lit {
            let built = spec.build(&figures.server);
            (built.base_color.to_linear(), built.emissive)
        };
        let light = (i > 0).then(|| FloorLight {
            rest: look(&of(shown)),
            seats: seats
                .iter()
                .map(|(s, l)| (*s, look(&of(&l.shown))))
                .collect(),
        });
        let mut part = commands.spawn((
            Name::new(format!("Inlay: {name}")),
            Mesh3d(props::part(&figures.server, &shown.model, i)),
            MeshMaterial3d(figures.materials.add(made)),
            Transform::default(),
            Shelled,
            OfRoom,
            ChildOf(root),
        ));
        if let Some(light) = light {
            part.insert(light);
        }
    }
}

/// Turns the floor's light to the color of the seat to play.
fn light(
    time: Res<Time>,
    watch: Option<Res<WatchStatus>>,
    lights: Query<(&FloorLight, &MeshMaterial3d<StandardMaterial>)>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let seat = watch
        .as_ref()
        .and_then(|w| w.table.as_ref())
        .and_then(lit_seat);
    for (light, material) in &lights {
        let (color, glow) = seat
            .and_then(|s| light.seats.get(&s))
            .unwrap_or(&light.rest);
        let Some(now) = materials.get(&material.0) else {
            continue;
        };
        let (was, gave) = (now.base_color.to_linear(), now.emissive);
        if near(was, *color) && near(gave, *glow) {
            continue;
        }
        let by = 1.0 - (-time.delta_secs() / TURNS).exp();
        let towards = |a: LinearRgba, b: LinearRgba| {
            let mixed = a.mix(&b, by);
            if near(mixed, b) { b } else { mixed }
        };
        if let Some(mut now) = materials.get_mut(&material.0) {
            now.base_color = towards(was, *color).into();
            now.emissive = towards(gave, *glow);
        }
    }
}

/// Whether two colors look alike.
fn near(a: LinearRgba, b: LinearRgba) -> bool {
    let apart = (a.to_vec4() - b.to_vec4()).abs();
    apart.max_element() < 0.002
}

/// Someone who sits at the board: what they do now and then, how long until the next, and how
/// many they have done.
#[derive(Component, Debug, Clone, PartialEq)]
struct Sitting {
    seat: u32,
    gestures: Vec<String>,
    wait: f32,
    done: u32,
}

/// The shortest and the longest they sit still between two gestures, in seconds, from the start
/// of one to the start of the next. No gesture lasts as long as the shortest.
const WAITS: [f32; 2] = [9.0, 26.0];

/// Seats a figure in the seat `seat`, on the point `on` of it.
pub fn sit(
    commands: &mut Commands,
    figures: &mut Figures,
    seat: Entity,
    player: u32,
    who: &Sitter,
    on: Vec3,
) {
    let at = Transform::from_translation(on - Vec3::Y * who.sits_at * who.scale)
        .with_scale(Vec3::splat(who.scale));
    let whole = showcase::stand(
        commands,
        &figures.server,
        &mut figures.materials,
        &mut figures.toons,
        &mut figures.rigs,
        &who.shown,
        at,
        seat,
    );
    commands.entity(whole).insert((
        OfRoom,
        Sitting {
            seat: player,
            gestures: who.gestures.clone(),
            // The first soon, each at a moment of its own.
            wait: chance(player, 0, 0) * WAITS[0],
            done: 0,
        },
    ));
}

/// A number from 0 up to 1 that nobody could guess, the same each time it is asked for: the
/// `which`th of what the `nth` gesture of a player needs.
pub fn chance(player: u32, nth: u32, which: u32) -> f32 {
    let mut x = player
        .wrapping_mul(0x9E37_79B9)
        .wrapping_add(nth.wrapping_mul(0x85EB_CA6B))
        .wrapping_add(which.wrapping_mul(0xC2B2_AE35))
        .wrapping_add(0x27D4_EB2F);
    for (shift, by) in [(16, 0x7FEB_352D_u32), (15, 0x846C_A68B)] {
        x = (x ^ (x >> shift)).wrapping_mul(by);
    }
    ((x ^ (x >> 16)) >> 8) as f32 / (1u32 << 24) as f32
}

/// The gesture a player does as their `nth`, of so many: any, but never the one before again.
pub fn gesture(player: u32, nth: u32, of: usize) -> usize {
    let pick =
        |n: u32, among: usize| ((chance(player, n, 1) * among as f32) as usize).min(among - 1);
    if of < 2 {
        return 0;
    }
    (0..=nth).fold(0, |before, n| match n {
        0 => pick(0, of),
        // One of the others: those after the last are one further on.
        n => {
            let one = pick(n, of - 1);
            one + usize::from(one >= before)
        }
    })
}

/// Has each who sits do something now and then; none while pieces are to be still.
fn stir(
    mut commands: Commands,
    time: Res<Time>,
    graphics: Option<Res<Graphics>>,
    mut all: Query<(Entity, &mut Sitting, &mut rig::Stand), With<rig::Dressed>>,
) {
    let still = graphics.is_some_and(|g| g.still_pieces);
    for (entity, mut sitting, mut stand) in &mut all {
        stand.set_if_neq(rig::Stand(!still));
        if still || sitting.gestures.is_empty() {
            continue;
        }
        sitting.wait -= time.delta_secs();
        if sitting.wait > 0.0 {
            continue;
        }
        let (seat, nth) = (sitting.seat, sitting.done);
        let which = gesture(seat, nth, sitting.gestures.len());
        commands
            .entity(entity)
            .insert(rig::Play(sitting.gestures[which].clone()));
        sitting.done += 1;
        sitting.wait = WAITS[0] + (WAITS[1] - WAITS[0]) * chance(seat, nth, 2);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_gesture_is_done_twice_running_and_every_one_is_done() {
        for player in 0..8 {
            let done: Vec<usize> = (0..60).map(|n| gesture(player, n, 6)).collect();
            assert!(done.windows(2).all(|w| w[0] != w[1]), "{done:?}");
            assert!((0..6).all(|g| done.contains(&g)), "{done:?}");
        }
        assert_eq!(gesture(3, 9, 1), 0);
        let first: Vec<usize> = (1..=8).map(|p| gesture(p, 0, 6)).collect();
        assert!(first.iter().any(|g| *g != first[0]), "all alike: {first:?}");
    }

    #[test]
    fn those_who_sit_wait_as_long_as_is_said_each_in_their_own_time() {
        let waits: Vec<f32> = (0..8).map(|p| chance(p, 0, 0)).collect();
        assert!(waits.iter().all(|w| (0.0..1.0).contains(w)), "{waits:?}");
        for (i, a) in waits.iter().enumerate() {
            assert!(
                waits[..i].iter().all(|b| (a - b).abs() > 0.005),
                "{waits:?}"
            );
        }
    }

    #[test]
    fn a_sitter_does_one_thing_and_then_waits_and_none_while_pieces_are_still() {
        let mut app = App::new();
        app.init_resource::<Time>().add_systems(Update, stir);
        let who = app
            .world_mut()
            .spawn((
                Sitting {
                    seat: 2,
                    gestures: vec!["nods".into(), "waves".into()],
                    wait: 0.5,
                    done: 0,
                },
                rig::Stand(true),
                rig::Dressed::test(),
            ))
            .id();
        let pass = |app: &mut App, secs: f32| {
            let by = std::time::Duration::from_secs_f32(secs);
            app.world_mut().resource_mut::<Time>().advance_by(by);
            app.update();
            app.world_mut().entity_mut(who).take::<rig::Play>()
        };
        assert!(pass(&mut app, 0.4).is_none());
        let first = pass(&mut app, 0.2).expect("the first");
        assert!(pass(&mut app, WAITS[0] - 0.1).is_none());
        let next = pass(&mut app, WAITS[1]).expect("the next");
        assert_ne!(first, next);
        app.insert_resource(Graphics {
            still_pieces: true,
            ..default()
        });
        assert!(pass(&mut app, 2.0 * WAITS[1]).is_none());
        assert_eq!(app.world().get::<rig::Stand>(who), Some(&rig::Stand(false)));
    }
}
