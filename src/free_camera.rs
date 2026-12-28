//! The free camera: the player leaves the table's camera (`camera.rs`) and flies one of their
//! own, anywhere about the place the table stands in and looking any way, then goes back. **G**
//! begins and ends it, as a controller's button does (`gamepad.rs`); Esc ends it too.
//!
//! It goes where it looks: ahead and back, sideways, and straight up and down. The nearer the
//! table, the slower, so that a stick held all the way goes gently among the pieces and still
//! crosses a garden in a few seconds. Nothing stops it but the place's bounds
//! (`environment::CameraLimits::roam`): no floor is flown through, but a wall or a tree is.
//!
//! The table's camera goes on meanwhile as it would (a new board is framed, another seat's play
//! followed), only unseen: the camera's transform is written here after it, each frame. Ended,
//! the camera is carried back to wherever that one is. What is looked at is in focus, found by
//! casting a ray at what can be picked, else at the table's top or the floor.
//!
//! The panels stay, and so does the pointer: the game is played from there as from the table.
//! `Flight`, `step`, `slowed`, `landed` and `far_off` have no Bevy systems in them.

use std::f32::consts::{FRAC_PI_2, TAU};

use bevy::input::mouse::AccumulatedMouseMotion;
use bevy::input_focus::InputFocus;
use bevy::picking::Pickable;
use bevy::picking::mesh_picking::ray_cast::{MeshRayCast, MeshRayCastSettings, RayCastVisibility};
use bevy::post_process::dof::DepthOfField;
use bevy::prelude::*;

use crate::camera::{OrbitCamera, Orbited, Room, Steer};
use crate::environment::{BoardStand, Chosen, DrawnAt, Environments, Roam};
use crate::escape_menu::{self, EscapeMenu};
use crate::fonts::UiFonts;
use crate::front::Front;
use crate::table_size::TableSize;

pub struct FreeCameraPlugin;

impl Plugin for FreeCameraPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<FreeCamera>()
            .init_resource::<Steer>()
            .add_systems(
                Update,
                (toggle_on_key, fly, sharpen, tell).chain().after(Orbited),
            );
    }
}

/// The free camera: whether the player flies it, and where it is.
#[derive(Resource, Debug, Default, Clone, PartialEq)]
pub struct FreeCamera {
    wanted: bool,
    flight: Option<Flight>,
    landing: Option<Landing>,
    /// What is said over the table as it begins: how it is flown, and how it ends.
    says: String,
    /// The pointer is kept in the middle of the view by a controller's sticks (`gamepad.rs`):
    /// it shows only over what a click there does something to (`cursor.rs`).
    pub parked: bool,
}

impl FreeCamera {
    /// Whether the player flies it now: the table's camera takes nothing from them then.
    pub fn flies(&self) -> bool {
        self.wanted
    }

    /// Begins, saying `says` (how it is flown on what the player holds), or ends.
    pub fn toggle(&mut self, says: &str) {
        self.wanted = !self.wanted;
        self.says = says.to_string();
        self.parked = false;
    }

    /// Ends: back to the table's camera. Whether there was a flight to end.
    pub fn land(&mut self) -> bool {
        self.parked = false;
        std::mem::take(&mut self.wanted)
    }
}

/// How it is flown with the keys and the mouse.
const BY_KEYS: &str = "Free camera   ·   W A S D, Q, E: move   ·   Shift: faster   ·   \
                       Right-drag: look   ·   G or Esc: back to the table";

/// Where a free camera is, which way it looks and how it moves.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Flight {
    pub at: Vec3,
    /// Round the vertical axis; 0 looks towards -Z, and more turns left.
    pub yaw: f32,
    /// Above level.
    pub pitch: f32,
    velocity: Vec3,
    /// How far off what it looks at is, in metres.
    focus: f32,
}

/// Just short of straight up and down, where yaw would stop meaning anything.
const MAX_PITCH: f32 = FRAC_PI_2 - 0.02;
/// Metres a second at the table and far from it, and how much of the distance to the table each
/// second takes between.
const SLOWEST: f32 = 0.22;
const FASTEST: f32 = 2.6;
const BY_DISTANCE: f32 = 0.8;
/// How soon it goes as fast as it is asked to (the share left after a second is `e^-RATE`).
const RATE: f32 = 9.0;
/// How many times faster with Shift held, or a controller's button for it.
pub const FASTER: f32 = 3.0;
/// Radians turned a second with a stick or an arrow key, and per pixel dragged.
const LOOK_SPEED: f32 = 2.0;
const DRAG_SPEED: f32 = 0.004;

impl Flight {
    /// From where a camera is, looking the way it looks.
    pub fn from(camera: &Transform, focus: f32) -> Flight {
        let ahead = camera.forward();
        Flight {
            at: camera.translation,
            yaw: (-ahead.x).atan2(-ahead.z),
            pitch: ahead.y.clamp(-1.0, 1.0).asin().clamp(-MAX_PITCH, MAX_PITCH),
            velocity: Vec3::ZERO,
            focus,
        }
    }

    pub fn transform(&self) -> Transform {
        Transform::from_translation(self.at).with_rotation(Quat::from_euler(
            EulerRot::YXZ,
            self.yaw,
            self.pitch,
            0.0,
        ))
    }

    /// `dt` seconds on: turned by `look` (radians to the right, and up), and moved as `go` asks
    /// (right, up, and ahead where it looks, each from -1 to 1), at `speed` metres a second.
    pub fn step(&mut self, look: Vec2, go: Vec3, speed: f32, dt: f32, roam: Roam) {
        self.yaw = (self.yaw - look.x).rem_euclid(TAU);
        self.pitch = (self.pitch + look.y).clamp(-MAX_PITCH, MAX_PITCH);
        let facing = self.transform();
        let wanted = facing.right() * go.x + Vec3::Y * go.y + facing.forward() * go.z;
        let wanted = wanted.clamp_length_max(1.0) * speed;
        self.velocity = wanted + (self.velocity - wanted) * (-RATE * dt).exp();
        if go == Vec3::ZERO && self.velocity.length() < 0.001 {
            self.velocity = Vec3::ZERO;
        }
        self.at = roam.within(self.at + self.velocity * dt);
    }
}

/// How fast it goes at `at`, in metres a second: slowly among the pieces, faster the further
/// from the table's top.
pub fn slowed(at: Vec3) -> f32 {
    const HALF: f32 = 0.45;
    let off = Vec3::new(
        (at.x.abs() - HALF).max(0.0),
        at.y,
        (at.z.abs() - HALF).max(0.0),
    );
    (SLOWEST + BY_DISTANCE * off.length()).min(FASTEST)
}

/// On the way back to the table's camera: from where, and how long since.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Landing {
    from: Transform,
    secs: f32,
}

/// How long the way back takes, in seconds.
const LANDS: f32 = 0.7;

/// Where a camera on its way back from `from` to `to` is, `secs` seconds after it set off; none
/// once it is there.
pub fn landed(from: &Transform, to: &Transform, secs: f32) -> Option<Transform> {
    let t = secs / LANDS;
    (t < 1.0).then(|| {
        let t = t * t * (3.0 - 2.0 * t);
        Transform::from_translation(from.translation.lerp(to.translation, t))
            .with_rotation(from.rotation.slerp(to.rotation, t))
    })
}

/// **G** begins the flight and ends it, over a game's table.
fn toggle_on_key(
    keys: Res<ButtonInput<KeyCode>>,
    focus: Option<Res<InputFocus>>,
    (menu, front): (Option<Res<EscapeMenu>>, Option<Res<Front>>),
    mut free: ResMut<FreeCamera>,
) {
    // The table is not there to be flown about.
    if front.is_some_and(|f| f.shown) {
        if free.flies() || free.landing.is_some() {
            *free = FreeCamera::default();
        }
        return;
    }
    let typing = focus.is_some_and(|f| f.get().is_some());
    if keys.just_pressed(KeyCode::KeyG) && !typing && escape_menu::closed(menu.as_deref()) {
        free.toggle(BY_KEYS);
    }
}

/// Moves the free camera as the player asks, or carries it back, and puts the window's camera
/// there in place of the table's.
#[expect(
    clippy::too_many_arguments,
    reason = "a system takes each input it reads as a parameter"
)]
fn fly(
    time: Res<Time<Real>>,
    keys: Res<ButtonInput<KeyCode>>,
    buttons: Res<ButtonInput<MouseButton>>,
    motion: Res<AccumulatedMouseMotion>,
    steer: Res<Steer>,
    (focus, menu): (Option<Res<InputFocus>>, Option<Res<EscapeMenu>>),
    (places, chosen): (Option<Res<Environments>>, Option<Res<Chosen>>),
    (stand, size): (Option<Res<BoardStand>>, Option<Res<TableSize>>),
    mut free: ResMut<FreeCamera>,
    mut cameras: Query<(&OrbitCamera, &mut Transform)>,
) {
    if !free.wanted && free.flight.is_none() && free.landing.is_none() {
        return;
    }
    let Some((orbit, mut camera)) = cameras.iter_mut().next() else {
        return;
    };
    let dt = time.delta_secs().min(0.1);
    if !free.wanted {
        if let Some(flight) = free.flight.take() {
            free.landing = Some(Landing {
                from: flight.transform(),
                secs: 0.0,
            });
        }
        let home = orbit.transform();
        let on_the_way = free.landing.as_mut().and_then(|landing| {
            landing.secs += dt;
            landed(&landing.from, &home, landing.secs)
        });
        if on_the_way.is_none() {
            free.landing = None;
        }
        camera.set_if_neq(on_the_way.unwrap_or(home));
        return;
    }
    // Begun again on the way back: from where that is.
    let from = match (free.flight, free.landing.take()) {
        (Some(flight), _) => flight,
        (None, Some(landing)) => {
            let home = orbit.transform();
            let now = landed(&landing.from, &home, landing.secs).unwrap_or(home);
            Flight::from(&now, orbit.radius)
        }
        (None, None) => Flight::from(&orbit.transform(), orbit.radius),
    };
    let mut flight = from;
    // Behind the escape menu it hangs where it is.
    if escape_menu::closed(menu.as_deref()) {
        let typing = focus.is_some_and(|f| f.get().is_some());
        let key = |k: KeyCode| if keys.pressed(k) && !typing { 1.0 } else { 0.0 };
        let mut look = Vec2::new(
            key(KeyCode::ArrowRight) - key(KeyCode::ArrowLeft),
            key(KeyCode::ArrowUp) - key(KeyCode::ArrowDown),
        ) + steer.look;
        look *= LOOK_SPEED * dt;
        if buttons.pressed(MouseButton::Right) {
            look += Vec2::new(motion.delta.x, -motion.delta.y) * DRAG_SPEED;
        }
        let go = Vec3::new(
            key(KeyCode::KeyD) - key(KeyCode::KeyA) + steer.go.x,
            key(KeyCode::KeyE) - key(KeyCode::KeyQ) + steer.closer,
            key(KeyCode::KeyW) - key(KeyCode::KeyS) + steer.go.y,
        );
        let fast = !typing && keys.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight]);
        let pace = match (fast, steer.pace) {
            (true, _) => FASTER,
            (false, pace) if pace > 0.0 => pace,
            _ => 1.0,
        };
        let place = places
            .as_deref()
            .zip(chosen.as_deref())
            .and_then(|(places, chosen)| Some((places.chosen(chosen)?, stand.as_deref())));
        let roam = place.map_or_else(Roam::default, |(place, stand)| {
            // A place drawn smaller about a large board ends the sooner.
            let table = size.as_ref().map_or_else(default, |s| s.measure());
            let room = place
                .pedestal
                .as_ref()
                .zip(stand.and_then(|s| s.0.as_ref()))
                .map_or_else(DrawnAt::default, |(said, stand)| stand.room(said, table));
            place.camera.roam.drawn(room)
        });
        flight.step(look, go, slowed(flight.at) * pace, dt, roam);
    }
    free.flight = Some(flight);
    camera.set_if_neq(flight.transform());
}

/// The furthest off anything is focused on, in metres: beyond it everything is as sharp.
const FAR: f32 = 6.0;
const NEAR: f32 = 0.08;
/// How fast the focus follows what is looked at.
const FOCUS_RATE: f32 = 7.0;

/// How far off what an eye at `at` looking along `ahead` sees is, where nothing that can be
/// picked is in the way: the table's top, or the floor `floor` metres over it.
pub fn far_off(at: Vec3, ahead: Vec3, floor: f32) -> f32 {
    let to = |height: f32| (ahead.y < -1e-3).then(|| (height - at.y) / ahead.y);
    let on_table = to(0.0).filter(|t| {
        let on = at + ahead * *t;
        *t > 0.0 && on.x.abs().max(on.z.abs()) < 0.8
    });
    on_table
        .or_else(|| to(floor).filter(|t| *t > 0.0))
        .unwrap_or(FAR)
        .clamp(NEAR, FAR)
}

/// What the free camera looks at is in focus; back at the table, what the table's camera is.
fn sharpen(
    time: Res<Time<Real>>,
    mut free: ResMut<FreeCamera>,
    mut ray_cast: MeshRayCast,
    pickable: Query<(), With<Pickable>>,
    mut cameras: Query<(&OrbitCamera, &mut DepthOfField)>,
) {
    if free.flight.is_none() && free.landing.is_none() {
        return;
    }
    let Some((orbit, mut dof)) = cameras.iter_mut().next() else {
        return;
    };
    let Some(flight) = free.bypass_change_detection().flight.as_mut() else {
        dof.focal_distance = orbit.radius;
        return;
    };
    let ahead = flight.transform().forward();
    let settings = MeshRayCastSettings {
        visibility: RayCastVisibility::VisibleInView,
        filter: &|e| pickable.contains(e),
        early_exit_test: &|_| true,
    };
    let hit = ray_cast
        .cast_ray(Ray3d::new(flight.at, ahead), &settings)
        .first()
        .map(|(_, hit)| hit.distance.clamp(NEAR, FAR));
    let to = hit.unwrap_or_else(|| far_off(flight.at, *ahead, -0.8));
    let k = 1.0 - (-FOCUS_RATE * time.delta_secs()).exp();
    flight.focus += (to - flight.focus) * k;
    if (dof.focal_distance - flight.focus).abs() > 1e-4 {
        dof.focal_distance = flight.focus;
    }
}

/// What is said as a flight begins, and how long it has stood.
#[derive(Component)]
struct Told(f32);

/// How long it stands, and how long of that it takes to go, in seconds.
const TOLD: f32 = 6.0;
const FADES: f32 = 0.6;

/// Says how the camera is flown as a flight begins, at the top of the room the panels leave, for
/// a few seconds or until it ends.
fn tell(
    mut commands: Commands,
    time: Res<Time<Real>>,
    free: Res<FreeCamera>,
    (fonts, room): (Option<Res<UiFonts>>, Option<Res<Room>>),
    mut told: Query<(Entity, &mut Told, &Children)>,
    mut inks: Query<(&mut TextColor, &mut BackgroundColor)>,
    mut flew: Local<bool>,
) {
    let flies = free.flies();
    if flies
        && !*flew
        && !free.says.is_empty()
        && let Some(fonts) = fonts
    {
        let room = room.as_deref().copied().unwrap_or_default();
        commands
            .spawn((
                Name::new("Free camera's words"),
                Told(0.0),
                Pickable::IGNORE,
                Node {
                    position_type: PositionType::Absolute,
                    left: px(room.left),
                    right: px(room.right),
                    top: px(12),
                    justify_content: JustifyContent::Center,
                    ..default()
                },
            ))
            .with_child((
                Text::new(free.says.clone()),
                fonts.semibold(15.0),
                TextColor(WORDS),
                TextLayout::justify(Justify::Center),
                Pickable::IGNORE,
                Node {
                    padding: UiRect::axes(px(16), px(8)),
                    border_radius: BorderRadius::all(px(8)),
                    ..default()
                },
                BackgroundColor(PLATE),
            ));
    }
    *flew = flies;
    for (entity, mut told, children) in &mut told {
        told.0 += time.delta_secs();
        // Ended sooner, it goes at once.
        if !flies {
            told.0 = told.0.max(TOLD - FADES);
        }
        if told.0 >= TOLD {
            commands.entity(entity).despawn();
            continue;
        }
        let alpha = ((TOLD - told.0) / FADES).min(1.0);
        for child in children.iter() {
            if let Ok((mut words, mut plate)) = inks.get_mut(child) {
                words.0 = WORDS.with_alpha(alpha);
                plate.0 = PLATE.with_alpha(alpha);
            }
        }
    }
}

const WORDS: Color = crate::browser::colors::TEXT;
const PLATE: Color = Color::srgb(0.07, 0.08, 0.10);

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::time::TimeUpdateStrategy;
    use std::time::Duration;

    const EPS: f32 = 1e-4;

    fn flight() -> Flight {
        Flight::from(&OrbitCamera::default().transform(), 0.75)
    }

    /// A second flown, a sixtieth at a time.
    fn a_second(flight: &mut Flight, look: Vec2, go: Vec3, roam: Roam) {
        for _ in 0..60 {
            flight.step(look / 60.0, go, 1.0, 1.0 / 60.0, roam);
        }
    }

    #[test]
    fn it_begins_where_the_tables_camera_is_looking_the_same_way() {
        for orbit in [
            OrbitCamera::default(),
            OrbitCamera {
                yaw: 2.4,
                pitch: 0.3,
                focus: Vec3::new(0.1, 0.0, -0.2),
                radius: 1.3,
            },
            OrbitCamera {
                yaw: 5.0,
                pitch: OrbitCamera::MAX_PITCH,
                ..default()
            },
        ] {
            let from = orbit.transform();
            let to = Flight::from(&from, orbit.radius).transform();
            assert!(from.translation.distance(to.translation) < EPS);
            assert!(from.forward().dot(*to.forward()) > 1.0 - EPS, "{orbit:?}");
            assert!(
                from.right().dot(*to.right()) > 1.0 - EPS,
                "level: {orbit:?}"
            );
        }
    }

    #[test]
    fn it_goes_where_it_looks_and_straight_up() {
        let start = flight();
        let ahead = *start.transform().forward();
        let mut on = start;
        let anywhere = Roam {
            from: [-9.0; 3],
            to: [9.0; 3],
        };
        a_second(&mut on, Vec2::ZERO, Vec3::Z, anywhere);
        let went = on.at - start.at;
        assert!(went.normalize().dot(ahead) > 1.0 - EPS, "ahead: {went}");
        let mut up = start;
        a_second(&mut up, Vec2::ZERO, Vec3::Y, Roam::default());
        let went = up.at - start.at;
        assert!(went.normalize().dot(Vec3::Y) > 1.0 - EPS, "up: {went}");
        // Let go, it comes to rest.
        a_second(&mut up, Vec2::ZERO, Vec3::ZERO, Roam::default());
        assert_eq!(up.velocity, Vec3::ZERO);
    }

    #[test]
    fn it_looks_any_way_and_never_over_backwards() {
        let mut f = flight();
        let ahead = f.transform().forward();
        a_second(&mut f, Vec2::new(0.5, 0.0), Vec3::ZERO, Roam::default());
        assert!(
            f.transform().forward().cross(*ahead).y > 0.0,
            "to look right is to turn right"
        );
        a_second(&mut f, Vec2::new(0.0, 20.0), Vec3::ZERO, Roam::default());
        assert_eq!(f.pitch, MAX_PITCH, "up at the sky");
        a_second(&mut f, Vec2::new(0.0, -20.0), Vec3::ZERO, Roam::default());
        assert_eq!(f.pitch, -MAX_PITCH, "straight down");
    }

    #[test]
    fn it_keeps_within_the_place() {
        let roam = Roam {
            from: [-1.0, 0.1, -1.0],
            to: [1.0, 2.0, 1.0],
        };
        let mut f = flight();
        for _ in 0..20 {
            a_second(&mut f, Vec2::ZERO, Vec3::new(1.0, -1.0, 0.0), roam);
        }
        assert_eq!((f.at.x, f.at.y), (1.0, 0.1));
        let room = DrawnAt {
            by: 0.5,
            raised: 0.2,
        };
        assert_eq!(roam.drawn(room).to, [0.5, 1.1, 0.5]);
    }

    #[test]
    fn it_goes_gently_at_the_table_and_faster_away_from_it() {
        let among = slowed(Vec3::new(0.1, 0.03, 0.2));
        let over = slowed(Vec3::new(0.0, 0.8, 0.6));
        let away = slowed(Vec3::new(8.0, 2.0, 0.0));
        assert!(among < 0.3 && among < over && over < away, "{among} {over}");
        assert_eq!(away, FASTEST);
    }

    #[test]
    fn what_is_looked_at_is_the_table_then_the_floor_then_far_off() {
        let down = Vec3::NEG_Y;
        assert!((far_off(Vec3::Y, down, -0.8) - 1.0).abs() < EPS, "the top");
        let beside = Vec3::new(3.0, 1.0, 0.0);
        assert!((far_off(beside, down, -0.8) - 1.8).abs() < EPS, "the floor");
        assert_eq!(far_off(Vec3::Y, Vec3::X, -0.8), FAR, "level");
    }

    #[test]
    fn it_is_carried_back_and_is_there_at_the_end() {
        let from = Transform::from_xyz(3.0, 1.0, 0.0);
        let to = OrbitCamera::default().transform();
        let at = |s: f32| landed(&from, &to, s).map(|t| t.translation);
        assert_eq!(at(0.0), Some(from.translation));
        let half = at(LANDS / 2.0).unwrap();
        assert!(half.distance(from.translation.midpoint(to.translation)) < EPS);
        assert_eq!(at(LANDS), None, "there");
    }

    /// The camera, the free camera and the keys, a sixtieth of a second a frame.
    fn app() -> (App, Entity) {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(
                16,
            )))
            .init_resource::<ButtonInput<KeyCode>>()
            .init_resource::<ButtonInput<MouseButton>>()
            .init_resource::<AccumulatedMouseMotion>()
            .init_resource::<FreeCamera>()
            .init_resource::<Steer>()
            .add_systems(Update, (toggle_on_key, fly).chain());
        let orbit = OrbitCamera::default();
        let camera = app.world_mut().spawn((orbit, orbit.transform())).id();
        app.update();
        (app, camera)
    }

    fn press(app: &mut App, key: KeyCode) {
        let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
        keys.clear();
        keys.press(key);
        app.update();
        let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
        keys.release(key);
        keys.clear();
    }

    #[test]
    fn g_begins_it_a_stick_flies_it_and_g_goes_back_to_the_table() {
        let (mut app, camera) = app();
        let at = |app: &App| app.world().get::<Transform>(camera).unwrap().translation;
        let home = OrbitCamera::default().transform().translation;
        press(&mut app, KeyCode::KeyG);
        assert!(app.world().resource::<FreeCamera>().flies());
        assert!(at(&app).distance(home) < EPS, "from where it was");
        app.world_mut().resource_mut::<Steer>().go = Vec2::Y;
        for _ in 0..30 {
            app.update();
        }
        assert!(at(&app).distance(home) > 0.05, "flown");
        *app.world_mut().resource_mut::<Steer>() = Steer::default();
        press(&mut app, KeyCode::KeyG);
        assert!(!app.world().resource::<FreeCamera>().flies());
        for _ in 0..60 {
            app.update();
        }
        assert!(at(&app).distance(home) < EPS, "back at the table");
        assert_eq!(app.world().resource::<FreeCamera>().landing, None);
    }

    #[test]
    fn with_no_table_there_is_nowhere_to_fly() {
        let (mut app, _) = app();
        press(&mut app, KeyCode::KeyG);
        app.insert_resource(Front {
            shown: true,
            scene: true,
        });
        app.update();
        assert!(!app.world().resource::<FreeCamera>().flies());
        press(&mut app, KeyCode::KeyG);
        assert!(!app.world().resource::<FreeCamera>().flies());
    }
}
