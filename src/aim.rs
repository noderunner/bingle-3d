//! Aiming the camera at a place on the board rather than at a point in metres: for pictures a
//! script takes, and for a player.
//!
//! - `--center-on POSITION[,POSITION...]` ([`StartAim`]): each time a board is put on the table,
//!   the camera looks at these positions (a position's id, as the server names it: `e4`,
//!   `east-africa`), or at a piece standing at one (`PIECE@POSITION`: the first of that kind
//!   there, halfway up it), from as far as frames them all with a little of the board round
//!   them. With `--view`, its angles, and its distance unless that is 0. A piece that is not
//!   there yet (the board is put down before its pieces) is waited for, a few seconds at most.
//! - **F** centres the camera on the position under the pointer, keeping its angle and its
//!   distance; from the free camera (`free_camera.rs`), it goes back to the table looking there.
//! - `--no-panels` ([`NoPanels`]): every panel hidden, for a picture of the table alone.
//!
//! The camera itself, and how it is moved by hand, is `camera.rs`.

use bevy::input_focus::InputFocus;
use bevy::prelude::*;

use crate::board::{BoardBuilt, Places};
use crate::camera::{Closest, OrbitCamera, Reach};
use crate::free_camera::FreeCamera;
use crate::play::Hovering;

pub struct AimPlugin;

impl Plugin for AimPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<StartAim>()
            .init_resource::<NoPanels>()
            .init_resource::<Hovering>()
            .init_resource::<Waiting>()
            .add_systems(
                Update,
                (arm, aim_start, centre_on_pointer)
                    .chain()
                    .after(crate::camera::frame_board),
            )
            .add_systems(PostUpdate, hide_panels);
    }
}

/// One thing `--center-on` names: a position, or a piece of a kind standing at one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Target {
    pub piece: Option<String>,
    pub at: String,
}

/// What the camera looks at each time a board is put on the table (`--center-on`), and from
/// where: degrees round the table and above it, and metres from it (0: as far as frames
/// them), as `--view` gives them.
#[derive(Resource, Debug, Clone, Default, PartialEq)]
pub struct StartAim {
    pub targets: Vec<Target>,
    pub view: Option<(f32, f32, f32)>,
}

impl StartAim {
    /// `--center-on`'s list: positions and `PIECE@POSITION`s, by commas.
    pub fn targets(text: &str) -> Result<Vec<Target>, String> {
        text.split(',')
            .map(|item| {
                let item = item.trim();
                let wrong = || format!("{item:?} is not a POSITION nor a PIECE@POSITION");
                let (piece, at) = match item.split_once('@') {
                    Some((piece, at)) => (Some(piece), at),
                    None => (None, item),
                };
                if at.is_empty() || piece.is_some_and(str::is_empty) || at.contains('@') {
                    return Err(wrong());
                }
                Ok(Target {
                    piece: piece.map(Into::into),
                    at: at.into(),
                })
            })
            .collect()
    }
}

/// Every panel hidden, for this run (`--no-panels`).
#[derive(Resource, Debug, Clone, Copy, Default, PartialEq)]
pub struct NoPanels(pub bool);

/// Frames since a board was put down whose `--center-on` is not yet found; none once it is, or
/// given up on.
#[derive(Resource, Debug, Default)]
struct Waiting(Option<u32>);

/// How many frames a target not yet on the board is waited for: a few seconds, at the pace a
/// script's software renderer draws.
const WAIT: u32 = 600;

/// A new board on the table: `--center-on` is looked for on it.
fn arm(mut built: MessageReader<BoardBuilt>, aim: Res<StartAim>, mut waiting: ResMut<Waiting>) {
    if built.read().last().is_some() && !aim.targets.is_empty() {
        waiting.0 = Some(0);
    }
}

/// Points every camera at `--center-on`, once all of it is on the board.
fn aim_start(
    places: Places,
    aim: Res<StartAim>,
    mut waiting: ResMut<Waiting>,
    (reach, closest): (Res<Reach>, Res<Closest>),
    mut cameras: Query<&mut OrbitCamera>,
) {
    let Some(frames) = waiting.0 else {
        return;
    };
    let found: Option<Vec<(Vec3, f32)>> = aim
        .targets
        .iter()
        .map(|t| match &t.piece {
            // A piece's own height, three times over, round it.
            Some(kind) => places
                .piece(Some(kind), &t.at)
                .map(|(at, tall)| (at, tall * 3.0)),
            // A position, with the positions round it.
            None => places.position(&t.at).map(|(at, pitch)| (at, pitch * 3.0)),
        })
        .collect();
    let Some(found) = found else {
        if frames >= WAIT {
            let names: Vec<String> = aim
                .targets
                .iter()
                .map(|t| match &t.piece {
                    Some(p) => format!("{p}@{}", t.at),
                    None => t.at.clone(),
                })
                .collect();
            warn!(
                "--center-on: not all of {} is on the board",
                names.join(",")
            );
            waiting.0 = None;
        } else {
            waiting.0 = Some(frames + 1);
        }
        return;
    };
    waiting.0 = None;
    let orbit = framing(&found, aim.view, BACK, closest.0, reach.0);
    for mut camera in &mut cameras {
        *camera = orbit;
    }
}

/// How far back a camera pointed by the command line is, against how wide what it frames is.
const BACK: f32 = 1.45;

/// Where the camera is to look from to see these places, each with how wide round it is to be
/// seen: at the middle of them all, from `view`'s angles (or the camera's usual ones) and its
/// distance, or `back` times as far as they are wide, no nearer than `closest` nor further than `reach`.
pub(crate) fn framing(
    found: &[(Vec3, f32)],
    view: Option<(f32, f32, f32)>,
    back: f32,
    closest: f32,
    reach: f32,
) -> OrbitCamera {
    let low = found
        .iter()
        .map(|(at, wide)| *at - Vec3::splat(wide / 2.0))
        .fold(Vec3::INFINITY, Vec3::min);
    let high = found
        .iter()
        .map(|(at, wide)| *at + Vec3::splat(wide / 2.0))
        .fold(Vec3::NEG_INFINITY, Vec3::max);
    let middle = found.iter().map(|(at, _)| *at).sum::<Vec3>() / found.len().max(1) as f32;
    let fits = (high - low).xz().max_element() * back;
    let usual = OrbitCamera::default();
    let (yaw, pitch, radius) = view.unwrap_or((usual.yaw, usual.pitch, 0.0));
    let mut orbit = OrbitCamera {
        focus: middle,
        radius: if radius > 0.0 { radius } else { fits },
        yaw: 0.0,
        pitch: 0.0,
    };
    orbit.orbit_within(yaw, pitch, 1.0, closest, reach);
    orbit
}

/// **F**: the camera looks at the position under the pointer, from where it is. The free camera
/// is left for it.
pub(crate) fn centre_on_pointer(
    keys: Res<ButtonInput<KeyCode>>,
    hovering: Res<Hovering>,
    focus: Option<Res<InputFocus>>,
    menu: Option<Res<crate::escape_menu::EscapeMenu>>,
    (places, zoom): (Places, Option<Res<crate::map_zoom::MapZoom>>),
    mut cameras: Query<&mut OrbitCamera>,
    free: Option<ResMut<FreeCamera>>,
) {
    let typing = focus.is_some_and(|f| f.get().is_some());
    if !keys.just_pressed(KeyCode::KeyF) || typing || !crate::escape_menu::closed(menu.as_deref()) {
        return;
    }
    let Some((at, _)) = hovering.0.as_deref().and_then(|id| places.position(id)) else {
        return;
    };
    // Where it is on the table, on a map drawn larger too.
    let at = zoom.map_or(at, |z| z.on_table(at));
    for mut camera in &mut cameras {
        camera.focus = at;
    }
    if let Some(mut free) = free.filter(|f| f.flies()) {
        free.land();
    }
}

/// Hides every panel, each frame (a panel may be made at any time), while `--no-panels` says.
/// A node at the top of the window's interface, not one drawn into a picture of its own.
type Panel = (With<Node>, Without<ChildOf>, Without<UiTargetCamera>);

/// Hides every panel: each node at the top of the window's interface. A node drawn into a
/// picture of its own (`UiTargetCamera`: words on a tablet, `inscriptions.rs`) is no panel.
fn hide_panels(no: Res<NoPanels>, mut panels: Query<&mut Visibility, Panel>) {
    if !no.0 {
        return;
    }
    for mut visibility in &mut panels {
        visibility.set_if_neq(Visibility::Hidden);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn center_on_reads_positions_and_pieces_at_them() {
        assert_eq!(
            StartAim::targets("east-africa, cultist@arabia").unwrap(),
            [
                Target {
                    piece: None,
                    at: "east-africa".into()
                },
                Target {
                    piece: Some("cultist".into()),
                    at: "arabia".into()
                },
            ]
        );
        for wrong in ["", "e4,", "@e4", "pawn@", "a@b@c"] {
            assert!(StartAim::targets(wrong).is_err(), "{wrong:?}");
        }
    }

    #[test]
    fn places_are_framed_from_their_middle_as_far_as_fits_them_all() {
        let one = framing(&[(Vec3::new(0.1, 0.0, -0.2), 0.06)], None, BACK, 0.02, 3.0);
        assert_eq!(one.focus, Vec3::new(0.1, 0.0, -0.2));
        assert!((one.radius - 0.06 * 1.45).abs() < 1e-5);
        assert_eq!(
            (one.yaw, one.pitch),
            (OrbitCamera::default().yaw, OrbitCamera::default().pitch)
        );
        // Two apart: between them, further back.
        let two = framing(
            &[
                (Vec3::new(-0.2, 0.0, 0.0), 0.06),
                (Vec3::new(0.2, 0.0, 0.0), 0.06),
            ],
            None,
            BACK,
            0.02,
            3.0,
        );
        assert_eq!(two.focus, Vec3::ZERO);
        assert!((two.radius - 0.46 * 1.45).abs() < 1e-5);
        // `--view`'s angles, and its distance where it gives one; never nearer than allowed.
        let turned = framing(&[(Vec3::ZERO, 0.06)], Some((1.0, 0.5, 0.0)), BACK, 0.2, 3.0);
        assert_eq!((turned.yaw, turned.pitch, turned.radius), (1.0, 0.5, 0.2));
        let far = framing(&[(Vec3::ZERO, 0.06)], Some((0.0, 0.5, 1.2)), BACK, 0.2, 3.0);
        assert_eq!(far.radius, 1.2);
    }

    #[test]
    fn no_panels_hides_every_panel_and_nothing_else() {
        let mut app = App::new();
        app.insert_resource(NoPanels(true))
            .add_systems(Update, hide_panels);
        let panel = app
            .world_mut()
            .spawn((Node::default(), Visibility::Visible))
            .id();
        let inside = app
            .world_mut()
            .spawn((Node::default(), Visibility::Visible, ChildOf(panel)))
            .id();
        let piece = app.world_mut().spawn(Visibility::Visible).id();
        let camera = app.world_mut().spawn_empty().id();
        let drawn = app
            .world_mut()
            .spawn((Node::default(), Visibility::Visible, UiTargetCamera(camera)))
            .id();
        app.update();
        let seen = |e: Entity| *app.world().get::<Visibility>(e).unwrap();
        assert_eq!(seen(panel), Visibility::Hidden);
        // What is inside a panel is hidden with it, and keeps its own.
        assert_eq!(seen(inside), Visibility::Visible);
        assert_eq!(seen(piece), Visibility::Visible);
        // Words drawn into a picture of their own are no panel.
        assert_eq!(seen(drawn), Visibility::Visible);
    }
}
