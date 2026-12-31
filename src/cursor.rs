//! The pointer, which is the client's own: the system's cursor is never shown over the window. An
//! arrowhead of brushed metal, the same whatever it is over and in every game: a picture the asset
//! pipeline makes (`assets-src/blender/pointer.py`), shown as the topmost node of the interface
//! with its tip, the hot spot, at the pointer.
//!
//! It is hidden while anything is held under the pointer (`hand::Held`: only what a drag holds;
//! what a click picks up waits over where it came from, and the pointer stays), which is the
//! pointer then, wherever the pointer is but over the interface, where a button still wants it.
//! Not by whether the pointer is on the board: that changes from one cell to the next, and it
//! flickered.
//!
//! Whether a click on the table would do something is the table's to say: the board's (`play.rs`)
//! and the cards' (`card_table.rs`) systems in [`Sense`] read what the pointer is over ([`Under`])
//! and write [`Takes`]. The pointer looks the same for it, but in the middle of the free camera's
//! view it shows only there, and a controller's ring too (`gamepad/mark.rs`). Where on the table a
//! click would do something, wherever the pointer is, is said the same way when it is asked
//! ([`Locate`], [`Located`]): a controller's pad takes the pointer there (`gamepad.rs`).

use bevy::picking::Pickable;
use bevy::picking::hover::HoverMap;
use bevy::picking::pointer::PointerId;
use bevy::prelude::*;
use bevy::ui::InteractionDisabled;
use bevy::ui_widgets::{Button, Slider};
use bevy::window::{CursorOptions, PrimaryWindow};

use crate::free_camera::FreeCamera;
use crate::gamepad::Plays;
use crate::grasp::Hands;
use crate::hand::{Held, PointerOnBoard};
use crate::sign_in::TakesTyping;
use crate::textures;

pub struct CursorPlugin;

impl Plugin for CursorPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(SensePlugin)
            .add_systems(Startup, spawn_pointer)
            .add_systems(Update, show.after(Decide));
    }
}

/// What the pointer is, without drawing it: what it is over, whether a click there would do
/// something, and where it is shown. The tests run this alone.
pub struct SensePlugin;

impl Plugin for SensePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Under>()
            .init_resource::<Takes>()
            .init_resource::<PointerOnBoard>()
            .init_resource::<HoverMap>()
            .init_resource::<PointerShown>()
            .init_resource::<Located>()
            .configure_sets(Update, (Sense.after(find_under), Decide.after(Sense)))
            .add_systems(Update, (find_under, decide.in_set(Decide)));
    }
}

/// The systems that say whether a click on the table under the pointer would do something.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct Sense;

/// The systems that say where on the table a click would do something, each of its own module's
/// things; run only when it is [`asked`].
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct Locate;

/// Where on the table a click would do something, in the world, once `asked`: what the systems
/// in [`Locate`] add to, and whoever asked takes.
#[derive(Resource, Debug, Default, Clone, PartialEq)]
pub struct Located {
    pub asked: bool,
    pub at: Vec<Vec3>,
}

/// Whether it is asked: what each system in [`Locate`] runs under. Never in a headset, which has
/// no such pointer to take anywhere.
pub fn asked(located: Option<Res<Located>>) -> bool {
    located.is_some_and(|l| l.asked)
}

/// Where it is decided how the pointer is shown, once [`Sense`] has said.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
struct Decide;

/// What the mouse's pointer is over: the nearest thing hit, then what it is part of, outwards;
/// and whether that is the interface.
#[derive(Resource, Debug, Default, Clone, PartialEq, Eq)]
pub struct Under {
    pub chain: Vec<Entity>,
    pub ui: bool,
}

/// Whether a click on the table where the pointer is would do something, as the table says. Not
/// wherever it says nothing.
#[derive(Resource, Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Takes(pub bool);

/// The pointer as it is to be drawn: whether a click there would do something, on the table or on
/// the interface, and where it is in the window, in logical pixels (`None`: hidden, as while the
/// player has a controller).
#[derive(Resource, Debug, Default, Clone, Copy, PartialEq)]
pub struct PointerShown {
    pub takes: bool,
    pub at: Option<Vec2>,
}

/// No pointer is drawn at all: a picture of models taken by a script has none in it
/// (`model_view.rs`).
#[derive(Resource, Debug, Default, Clone, Copy)]
pub struct NoPointer;

fn find_under(
    hovers: Res<HoverMap>,
    nodes: Query<(), crate::camera::InUi>,
    parents: Query<&ChildOf>,
    mut under: ResMut<Under>,
    mut takes: ResMut<Takes>,
) {
    let hits = hovers.get(&PointerId::Mouse);
    // The interface is over the table: a node hit is what the pointer is over.
    let top = hits.and_then(|hits| {
        let node = hits.keys().find(|e| nodes.contains(**e));
        node.map(|e| (*e, true)).or_else(|| {
            hits.iter()
                .min_by(|a, b| a.1.depth.total_cmp(&b.1.depth))
                .map(|(e, _)| (*e, false))
        })
    });
    let now = match top {
        Some((entity, ui)) => Under {
            chain: std::iter::once(entity)
                .chain(parents.iter_ancestors(entity))
                .collect(),
            ui,
        },
        None => Under::default(),
    };
    if *under != now {
        *under = now;
        // Somewhere else: the table says again whether a click there would do something.
        takes.set_if_neq(Takes::default());
    }
}

/// The pointer, and what has it hidden or moved.
type Pointer<'w> = (
    ResMut<'w, PointerShown>,
    Option<Res<'w, NoPointer>>,
    Option<Res<'w, FreeCamera>>,
    Option<Res<'w, Plays>>,
    Option<Res<'w, Hands>>,
);

/// What of the interface takes a click, but for fields.
type Clicked = Or<(With<Button>, With<Slider>)>;

/// Whether a click where the pointer is would do something, and where the pointer is shown. The
/// system's cursor is hidden over the window, always; the pointer is hidden off it, and while
/// anything is held under it or it is a hand itself (`--vr-hand`), but over the interface.
fn decide(
    under: Res<Under>,
    table: Res<Takes>,
    held: Query<(), With<Held>>,
    buttons: Query<Has<InteractionDisabled>, Clicked>,
    fields: Query<(), TakesTyping>,
    mut windows: Query<(&Window, &mut CursorOptions), With<PrimaryWindow>>,
    (mut shown, none, free, plays, hands): Pointer,
) {
    let Ok((window, mut cursor)) = windows.single_mut() else {
        return;
    };
    if cursor.visible {
        cursor.visible = false;
    }
    let hand = hands.is_some_and(|h| h.has_mouse());
    let holding = (!held.is_empty() || hand) && !under.ui;
    let takes = if under.ui {
        let button = under.chain.iter().find_map(|e| buttons.get(*e).ok());
        button == Some(false) || under.chain.iter().any(|e| fields.contains(*e))
    } else {
        table.0
    };
    // In the middle of the free camera's view, it shows only over what a click takes.
    let resting = !takes && free.is_some_and(|f| f.parked);
    // With a controller no pointer is drawn: what is chosen is marked (`gamepad/mark.rs`).
    let controller = plays.is_some_and(|p| *p == Plays::Pad);
    shown.set_if_neq(PointerShown {
        takes,
        at: window
            .cursor_position()
            .filter(|_| !holding && !resting && !controller && none.is_none()),
    });
}

/// The pointer's picture, how wide it is shown (logical pixels), and where in it the arrowhead's
/// tip is, the hot spot: a share of it from its top left (`TIP` in
/// `assets-src/blender/pointer.py`).
const PICTURE: &str = "textures/pointer/pointer_albedo.png";
const SHOWN: f32 = 48.0;
const HOT: Vec2 = Vec2::splat(0.125);

/// The node that shows the pointer.
#[derive(Component)]
struct Picture;

fn spawn_pointer(mut commands: Commands, server: Res<AssetServer>) {
    commands.spawn((
        Name::new("pointer"),
        Picture,
        ImageNode::new(textures::load(&server, PICTURE)),
        Node {
            position_type: PositionType::Absolute,
            width: px(SHOWN),
            height: px(SHOWN),
            ..default()
        },
        // Over every panel and menu.
        GlobalZIndex(i32::MAX),
        Pickable::IGNORE,
        Visibility::Hidden,
    ));
}

/// The picture at the pointer, its hot spot on it; hidden where the pointer is.
fn show(
    shown: Res<PointerShown>,
    scale: Res<UiScale>,
    mut pictures: Query<(&mut Node, &mut Visibility), With<Picture>>,
) {
    for (mut node, mut vis) in &mut pictures {
        let Some(at) = shown.at else {
            vis.set_if_neq(Visibility::Hidden);
            continue;
        };
        // Nodes are laid out in the interface's scale; the pointer is in the window's.
        let corner = at / scale.0 - HOT * SHOWN;
        let (left, top) = (px(corner.x), px(corner.y));
        if node.left != left || node.top != top {
            node.left = left;
            node.top = top;
        }
        vis.set_if_neq(Visibility::Inherited);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sign_in::Field;
    use bevy::asset::RenderAssetUsages;
    use bevy::image::{CompressedImageFormats, ImageSampler, ImageType};
    use bevy::picking::backend::HitData;
    use bevy::text::EditableText;

    /// The pointer's picture: its texels, each way, and its bytes, red to alpha.
    fn picture() -> (u32, Vec<u8>) {
        let (_, bytes) = crate::assets::FILES
            .iter()
            .find(|(path, _)| *path == PICTURE)
            .expect("the pointer's picture is compiled in");
        let image = Image::from_buffer(
            bytes,
            ImageType::Extension("png"),
            CompressedImageFormats::NONE,
            true,
            ImageSampler::Default,
            RenderAssetUsages::MAIN_WORLD,
        )
        .unwrap();
        assert_eq!(image.width(), image.height());
        (image.width(), image.data.unwrap())
    }

    #[test]
    fn the_arrowheads_tip_is_the_hot_spot() {
        let (size, texels) = picture();
        // Its metal, not its dark rim nor its shadow.
        let metal = |x: u32, y: u32| {
            let at = ((y * size + x) * 4) as usize;
            texels[at + 3] == 255 && texels[at] > 60
        };
        let all = || (0..size).flat_map(|y| (0..size).map(move |x| (x, y)));
        let tip = all()
            .filter(|(x, y)| metal(*x, *y))
            .min_by_key(|(x, y)| x + y)
            .expect("some metal");
        let tip = (Vec2::new(tip.0 as f32, tip.1 as f32) + 0.5) / size as f32 * SHOWN;
        assert!(tip.distance(HOT * SHOWN) < 1.0, "{tip} on the screen");
        // One of its mipmaps is exactly as large as it is shown.
        assert_eq!(size as f32 / SHOWN, 8.0);
        // Its shadow is dark: a faint texel of a light color is a pale halo on a dark board.
        for texel in texels.as_chunks::<4>().0.iter().filter(|t| t[3] < 100) {
            assert!(texel[..3].iter().all(|c| *c < 40), "{texel:?}");
        }
        // Nothing is cut off at the picture's edges.
        let edge = |x, y| x == 0 || y == 0 || x == size - 1 || y == size - 1;
        assert!(
            all()
                .filter(|(x, y)| edge(*x, *y))
                .all(|(x, y)| texels[((y * size + x) * 4 + 3) as usize] == 0)
        );
    }

    #[test]
    fn the_pointer_is_one_picture_with_its_tip_at_the_pointer_whatever_it_is_over() {
        let (mut app, _) = app();
        app.insert_resource(UiScale(2.0))
            .add_systems(Update, show.after(Decide));
        let picture = app
            .world_mut()
            .spawn((Picture, Node::default(), Visibility::Hidden))
            .id();
        let button = app.world_mut().spawn((Node::default(), Button)).id();
        let field = app.world_mut().spawn((Node::default(), Field)).id();
        let piece = app.world_mut().spawn_empty().id();
        for over in [None, Some(button), Some(field), Some(piece)] {
            hover(&mut app, over);
            app.update();
            let node = app.world().get::<Node>(picture).unwrap();
            // The interface is laid out twice as large as the window is measured.
            let tip = Vec2::new(100.0, 50.0) / 2.0;
            assert_eq!(node.left, px(tip.x - 6.0), "{over:?}");
            assert_eq!(node.top, px(tip.y - 6.0), "{over:?}");
            assert_eq!(
                app.world().get::<Visibility>(picture),
                Some(&Visibility::Inherited)
            );
        }
        app.insert_resource(NoPointer);
        app.update();
        assert_eq!(
            app.world().get::<Visibility>(picture),
            Some(&Visibility::Hidden)
        );
    }

    fn app() -> (App, Entity) {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, SensePlugin));
        let mut window = Window::default();
        window.set_physical_cursor_position(Some(bevy::math::DVec2::new(100.0, 50.0)));
        let window = app
            .world_mut()
            .spawn((window, CursorOptions::default(), PrimaryWindow))
            .id();
        (app, window)
    }

    fn hover(app: &mut App, entity: Option<Entity>) {
        let mut hits = bevy::ecs::entity::EntityHashMap::default();
        if let Some(e) = entity {
            hits.insert(e, HitData::new(Entity::PLACEHOLDER, 1.0, None, None));
        }
        app.world_mut()
            .resource_mut::<HoverMap>()
            .insert(PointerId::Mouse, hits);
    }

    #[test]
    fn the_system_cursor_is_hidden_and_a_click_takes_a_button_it_may_press() {
        let (mut app, window) = app();
        app.update();
        assert!(!app.world().get::<CursorOptions>(window).unwrap().visible);
        let shown = *app.world().resource::<PointerShown>();
        assert!(!shown.takes);
        assert_eq!(shown.at, Some(Vec2::new(100.0, 50.0)));

        // The label on a button is the button.
        let button = app.world_mut().spawn((Node::default(), Button)).id();
        let label = app
            .world_mut()
            .spawn((Node::default(), ChildOf(button)))
            .id();
        hover(&mut app, Some(label));
        app.update();
        assert!(app.world().resource::<PointerShown>().takes);
        // Greyed: nothing to press.
        app.world_mut()
            .entity_mut(button)
            .insert(InteractionDisabled);
        app.update();
        assert!(!app.world().resource::<PointerShown>().takes);
        // A panel that is not a button.
        let panel = app.world_mut().spawn(Node::default()).id();
        hover(&mut app, Some(panel));
        app.update();
        assert!(!app.world().resource::<PointerShown>().takes);
    }

    #[test]
    fn a_click_takes_a_field_that_takes_typing() {
        let (mut app, _) = app();
        // Bevy's own field, and the password's, which is a field of ours.
        let text = app
            .world_mut()
            .spawn((Node::default(), EditableText::default()))
            .id();
        let password = app.world_mut().spawn((Node::default(), Field)).id();
        let dots = app
            .world_mut()
            .spawn((Node::default(), ChildOf(password)))
            .id();
        for over in [text, password, dots] {
            hover(&mut app, Some(over));
            app.update();
            let shown = *app.world().resource::<PointerShown>();
            assert!(shown.takes);
            assert!(shown.at.is_some(), "and the pointer is shown there");
        }
        // Off it, on the panel.
        let panel = app.world_mut().spawn(Node::default()).id();
        hover(&mut app, Some(panel));
        app.update();
        assert!(!app.world().resource::<PointerShown>().takes);
    }

    #[test]
    fn over_the_table_a_click_takes_what_the_table_says_and_the_pointer_gives_way_to_what_it_holds()
    {
        fn say(under: Res<Under>, mut takes: ResMut<Takes>) {
            if !under.chain.is_empty() {
                takes.0 = true;
            }
        }
        let (mut app, _) = app();
        app.add_systems(Update, say.in_set(Sense));
        let piece = app.world_mut().spawn_empty().id();
        hover(&mut app, Some(piece));
        app.update();
        let shown = *app.world().resource::<PointerShown>();
        assert!(shown.takes);
        assert!(shown.at.is_some());
        assert!(!app.world().resource::<Under>().ui);

        // Something held in the pointer's place: the pointer gives way to it, and stays away
        // whether the pointer is on a cell, between two, or off the board, as it is from one
        // frame to the next in a quick move.
        let held = app
            .world_mut()
            .spawn(Held {
                board: 0.0,
                lift: 0.02,
                scale: 1.0,
            })
            .id();
        for on in [
            Some((Vec3::ZERO, Vec3::Y)),
            None,
            Some((Vec3::X, Vec3::Y)),
            None,
        ] {
            app.world_mut().resource_mut::<PointerOnBoard>().0 = on;
            app.update();
            assert_eq!(app.world().resource::<PointerShown>().at, None, "{on:?}");
        }
        hover(&mut app, None);
        app.update();
        assert_eq!(
            app.world().resource::<PointerShown>().at,
            None,
            "over nothing"
        );
        // Over a panel it is back, for its buttons.
        let panel = app.world_mut().spawn(Node::default()).id();
        hover(&mut app, Some(panel));
        app.update();
        assert!(app.world().resource::<PointerShown>().at.is_some());
        // Back over the table, and once nothing is held, it is back there too.
        hover(&mut app, Some(piece));
        app.update();
        assert_eq!(app.world().resource::<PointerShown>().at, None);
        app.world_mut().despawn(held);
        app.update();
        assert!(app.world().resource::<PointerShown>().at.is_some());

        // Over nothing: no click, whatever the table said before.
        hover(&mut app, None);
        app.update();
        assert!(!app.world().resource::<Takes>().0);
    }

    #[test]
    fn a_run_with_no_pointer_draws_none_wherever_it_is() {
        let (mut app, _window) = app();
        app.update();
        assert!(app.world().resource::<PointerShown>().at.is_some());
        app.insert_resource(NoPointer);
        let panel = app.world_mut().spawn(Node::default()).id();
        for over in [None, Some(panel)] {
            hover(&mut app, over);
            app.update();
            assert_eq!(app.world().resource::<PointerShown>().at, None, "{over:?}");
        }
    }
}
