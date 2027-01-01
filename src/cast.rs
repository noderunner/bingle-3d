//! What stands in a scene a piece awakens in beside the piece itself: models of the look's
//! (`ActorLook`), each with a skeleton and one clip made to that scene's times, or two (`mire.rs`'s
//! trees, `masque.rs`'s stage, `abyss.rs`'s wreckage, `moonlit.rs`'s cats).
//!
//! They are read as soon as the look of the game watched is known, so that nothing is waited for
//! when a scene begins, and registered with `rig.rs` as a piece's model is. A scene asks for the one
//! its look names ([`Cast::of`]), spawns it as it starts ([`Actor::spawn`]) and has it play its clip
//! ([`Actor::plays`], [`Actor::goes_on`]). **It is spawned at once and drawn far too small to see until
//! it is wanted** ([`UNSEEN`]): one first drawn as it was to appear was black for a moment, while what
//! draws it was made ready.
//!
//! **What stands on the board ends at the outline of the area the scene is in** ([`Cut`],
//! `cast/kept.wesl`), up to where the air is clear of what stands beside that (`plot.rs`), and at the
//! border round the board's floor. It is cut off there, and seen to be: it stands where it stands, whole
//! or not.

use std::collections::BTreeMap;

use bevy::asset::io::embedded::EmbeddedAssetRegistry;
use bevy::camera::visibility::NoFrustumCulling;
use bevy::ecs::system::SystemParam;
use bevy::light::NotShadowCaster;
use bevy::pbr::{ExtendedMaterial, MaterialExtension};
use bevy::picking::Pickable;
use bevy::prelude::*;
use bevy::render::render_resource::{AsBindGroup, ShaderType};
use bevy::shader::ShaderRef;

use crate::appearance::{ActorLook, Appearance, Appearances};
use crate::awakening::Awakening;
use crate::camera::{OrbitCamera, StartView};
use crate::follow::CameraFollows;
use crate::look::MaterialSpec;
use crate::net::WatchStatus;
use crate::plot::Plot;
use crate::rig::{self, Rigs};
use crate::sea::Rising;
use crate::toon::Toons;
use crate::vr_hud::HudHead;
use crate::{assets, props};

/// The moments an actor's clip is played as, and its second.
const MOMENT: &str = "scene";
const THEN: &str = "scene, then";
/// How large one is drawn while it is not to be seen.
pub const UNSEEN: f32 = 0.004;

/// Where the shaders are loaded from: compiled in, as every file the scene uses is.
const KEPT_SHADER: &str = "shaders/kept.wesl";
const PREPASS_SHADER: &str = "shaders/kept_prepass.wesl";

/// What a model that is cut off somewhere is drawn in: its own material, and this.
pub type KeptMaterial = ExtendedMaterial<StandardMaterial, Kept>;

#[derive(Asset, AsBindGroup, Reflect, Debug, Clone)]
pub struct Kept {
    #[uniform(100)]
    told: KeptTo,
    #[texture(101)]
    #[sampler(102)]
    inside: Handle<Image>,
}

/// What its shader is told.
#[derive(ShaderType, Reflect, Debug, Clone, Copy, PartialEq, Default)]
pub struct KeptTo {
    /// The middle of the board's floor (x, z), and half its size.
    floor: Vec4,
    /// Where the first corner (x, z) of its area's distances is, and how far they reach.
    lies: Vec4,
    /// The light of its inside where it is cut, linear; and 1 for one kept inside its area.
    light: Vec4,
    /// How high it is cut, where it is in an area: over that it stands over all there is beside it.
    up_to: Vec4,
}

impl KeptTo {
    /// The same, told from the world's middle where this is told from a foot that is there.
    fn with_foot_at(self, foot: Vec3) -> KeptTo {
        let by = foot.xz().extend(0.0).extend(0.0);
        KeptTo {
            floor: self.floor + by,
            lies: self.lies + by,
            light: self.light,
            up_to: self.up_to + Vec4::X * foot.y,
        }
    }
}

impl MaterialExtension for Kept {
    fn fragment_shader() -> ShaderRef {
        ShaderRef::Path(assets::path(KEPT_SHADER).into())
    }

    fn prepass_fragment_shader() -> ShaderRef {
        ShaderRef::Path(assets::path(PREPASS_SHADER).into())
    }
}

/// Where a scene's models are cut off, from the piece's foot: at the border of the board's floor
/// (`sea::Spread::floor`), and at the outline of the area it is in; but no higher than anything stands
/// that is beside that (`Plot::clear`).
#[derive(Debug, Clone)]
pub struct Cut {
    told: KeptTo,
    inside: Handle<Image>,
}

impl Cut {
    /// At the border of this floor, the inside of what is cut so bright (linear).
    pub fn at(floor: Vec4, light: Vec3) -> Cut {
        Cut {
            told: KeptTo {
                floor,
                light: light.extend(0.0),
                ..default()
            },
            inside: Handle::default(),
        }
    }

    /// And at the outline of this ground.
    pub fn within(mut self, plot: &Plot) -> Cut {
        self.told.lies = plot.lies;
        self.told.light.w = 1.0;
        self.told.up_to.x = plot.clear();
        self.inside = plot.inside.clone();
        self
    }
}

/// What the materials of what is cut off are made with, as one system parameter.
#[derive(SystemParam)]
pub struct Cutter<'w> {
    pub plain: ResMut<'w, Assets<StandardMaterial>>,
    kept: ResMut<'w, Assets<KeptMaterial>>,
}

impl Cutter<'_> {
    /// What a shape of a scene's own is drawn in, cut off where `cut` says; the shape is right under the
    /// scene.
    pub fn keep(&mut self, base: StandardMaterial, cut: &Cut) -> impl Bundle + use<> {
        let material = self.kept.add(cut_off(base, cut));
        (
            MeshMaterial3d(material.clone()),
            IsCut(cut.told, vec![material]),
        )
    }
}

/// A material that is cut off where `cut` says.
fn cut_off(of: StandardMaterial, cut: &Cut) -> KeptMaterial {
    KeptMaterial {
        // Its inside is seen where it is cut.
        base: StandardMaterial {
            cull_mode: None,
            // None of it is so thin: this has the prepass draw it by its shader, which is what cuts it
            // there.
            alpha_mode: AlphaMode::Mask(0.001),
            ..of
        },
        extension: Kept {
            told: cut.told,
            inside: cut.inside.clone(),
        },
    }
}

/// One that is cut off: where, from its scene's foot, and the materials it is drawn in, which are told
/// where that is in the world (`tell`).
#[derive(Component, Debug)]
struct IsCut(KeptTo, Vec<Handle<KeptMaterial>>);

fn tell(
    kept: Option<ResMut<Assets<KeptMaterial>>>,
    cut: Query<(&IsCut, &ChildOf)>,
    scenes: Query<&GlobalTransform>,
) {
    let Some(mut kept) = kept else {
        return;
    };
    for (IsCut(told, drawn), of) in &cut {
        let Ok(foot) = scenes.get(of.0) else {
            continue;
        };
        let told = told.with_foot_at(foot.translation());
        for one in drawn {
            if kept.get(one).is_some_and(|m| m.extension.told != told)
                && let Some(mut m) = kept.get_mut(one)
            {
                m.extension.told = told;
            }
        }
    }
}

/// The models of the look of the game watched, ready before they are needed.
#[derive(Resource, Default)]
pub struct Cast {
    looks: Vec<ActorLook>,
    actors: Vec<Actor>,
}

/// One of them.
pub struct Actor {
    look: ActorLook,
    parts: Vec<(Handle<Mesh>, Handle<StandardMaterial>)>,
    /// How tall the model is.
    pub tall: f32,
    clip: Handle<AnimationClip>,
    then: Option<Handle<AnimationClip>>,
}

impl Cast {
    /// The one this look means, once it is ready.
    pub fn of(&self, look: &ActorLook) -> Option<&Actor> {
        self.actors.iter().find(|a| a.look == *look)
    }
}

/// The way a scene that has a front is turned (level, 1 long): to where it is to be looked at from,
/// kept from when it began.
#[derive(Component, Debug, Clone, Copy)]
pub struct Faces(pub Vec2);

impl Faces {
    /// How a model is turned to face that way: its front is its -z.
    pub fn turned(&self) -> Quat {
        Quat::from_rotation_y((-self.0.x).atan2(-self.0.y))
    }
}

/// The way from a place on the board to whoever looks at it from `eye`, level.
fn toward(eye: Option<Vec3>, foot: Vec3) -> Vec2 {
    eye.map(|eye| (eye - foot).xz())
        .and_then(|d| d.try_normalize())
        .unwrap_or(Vec2::Y)
}

/// Where a scene that begins now is to be looked at from.
#[derive(SystemParam)]
pub struct Looker<'w, 's> {
    head: Option<Res<'w, HudHead>>,
    cameras: Query<'w, 's, (&'static OrbitCamera, &'static GlobalTransform)>,
    follows: Option<Res<'w, CameraFollows>>,
    awakening: Option<Res<'w, Awakening>>,
    start: Option<Res<'w, StartView>>,
}

impl Looker<'_, '_> {
    /// Where whoever looks is now.
    pub fn eye(&self) -> Option<Vec3> {
        let head = self.head.as_ref().and_then(|head| head.0);
        head.map(|head| head.translation)
            .or_else(|| self.cameras.iter().next().map(|(_, at)| at.translation()))
    }

    /// Whether the window's camera is carried to what awakens (`follow.rs`), keeping its angle.
    fn carried(&self) -> bool {
        self.follows.as_ref().is_some_and(|f| f.0)
            && self.start.as_ref().is_none_or(|start| start.0.is_none())
    }

    /// How steeply whoever looks at a scene with its foot there looks down on it (radians): from where they
    /// will, as [`Looker::faces`] has it.
    pub fn above(&self, foot: Vec3, scene: &Rising) -> f32 {
        let staged = self.awakening.as_ref().and_then(|a| a.stage());
        let staged = staged.and_then(|stage| stage.from);
        let orbit = self.cameras.iter().next().map(|(orbit, _)| orbit);
        let eye = match (self.head.as_ref().and_then(|head| head.0), staged, orbit) {
            (Some(head), ..) => Some(head.translation),
            (None, Some(from), _) => Some(from.transform().translation),
            (None, None, Some(orbit)) if self.carried() => {
                Some(scene.seen_from(foot, orbit.yaw).transform().translation)
            }
            _ => self.eye(),
        };
        eye.map_or(0.0, |eye| steeply(eye, foot))
    }

    /// How a scene that lies on the ground there is turned, for it to be the right way up as it is seen: as
    /// [`Looker::faces`] has it, but from overhead.
    pub fn lies(&self, foot: Vec3, scene: &Rising) -> Faces {
        let faces = self.faces(foot);
        if self.head.as_ref().is_some_and(|head| head.0.is_some()) {
            return faces;
        }
        let staged = self.awakening.as_ref().and_then(|a| a.stage());
        let yaw = (staged.and_then(|stage| stage.from).map(|from| from.yaw))
            .or_else(|| self.cameras.iter().next().map(|(orbit, _)| orbit.yaw));
        yaw.map_or(faces, |yaw| {
            Faces(down(faces.0, self.above(foot, scene), yaw))
        })
    }

    /// How one with its foot there is turned.
    pub fn faces(&self, foot: Vec3) -> Faces {
        let carried = self.carried();
        // In a headset it is the player's own head, wherever the window's camera is.
        if let Some(head) = self.head.as_ref().and_then(|head| head.0) {
            return Faces(toward(Some(head.translation), foot));
        }
        // On a stage, from where the board is framed: the camera is on its way there.
        let staged = self.awakening.as_ref().and_then(|a| a.stage());
        if let Some(from) = staged.and_then(|stage| stage.from) {
            return Faces(toward(Some(from.transform().translation), foot));
        }
        Faces(front(self.cameras.iter().next(), carried, foot))
    }
}

/// From how steeply (radians) a place is seen from overhead: the way from it to whoever looks is then hardly
/// any way at all.
const OVERHEAD: f32 = 1.05;

/// Which way is down the picture at a place that `faces` whoever looks, seen so steeply (radians) by a camera
/// turned that far round the table: that way, or the camera's own from overhead.
fn down(faces: Vec2, above: f32, yaw: f32) -> Vec2 {
    if above > OVERHEAD {
        Vec2::new(yaw.sin(), yaw.cos())
    } else {
        faces
    }
}

/// How steeply one looks down from there on a foot (radians).
fn steeply(eye: Vec3, foot: Vec3) -> f32 {
    let way = eye - foot;
    way.y.atan2(way.xz().length().max(1e-4))
}

/// The way from `foot` to where it will be looked at from: from where the camera looks now where it is
/// carried there keeping its angle (`carried`: `follow.rs`), else from where it is.
fn front(camera: Option<(&OrbitCamera, &GlobalTransform)>, carried: bool, foot: Vec3) -> Vec2 {
    match camera {
        Some((orbit, _)) if carried => Vec2::new(orbit.yaw.sin(), orbit.yaw.cos()),
        other => toward(other.map(|(_, at)| at.translation()), foot),
    }
}

/// What stands in the scenes of a look's pieces, each once.
fn asked(look: &Appearance) -> Vec<&ActorLook> {
    let mut out: Vec<&ActorLook> = Vec::new();
    for piece in look.pieces.values() {
        for actor in piece.actors() {
            if !out.contains(&actor) {
                out.push(actor);
            }
        }
    }
    out
}

fn make_ready(
    watch: Res<WatchStatus>,
    appearances: Res<Appearances>,
    server: Res<AssetServer>,
    materials: Option<ResMut<Assets<StandardMaterial>>>,
    (mut toons, mut rigs, mut cast): (ResMut<Toons>, ResMut<Rigs>, ResMut<Cast>),
) {
    let look = (watch.table.as_ref()).and_then(|t| appearances.for_game(&t.info.id));
    let wanted = look.map(asked).unwrap_or_default();
    if cast.looks.iter().eq(wanted.iter().copied()) {
        return;
    }
    let (Some(look), Some(mut materials)) = (look, materials) else {
        *cast = Cast::default();
        return;
    };
    let plain = MaterialSpec::default();
    let actors = wanted
        .iter()
        .map(|actor| {
            let parts: Vec<_> = assets::model_parts(&actor.model)
                .iter()
                .enumerate()
                .map(|(i, part)| {
                    let spec = look
                        .material(actor.parts.get(part))
                        .or_else(|| look.material(actor.material.as_ref()))
                        .unwrap_or(&plain);
                    (
                        props::part(&server, &actor.model, i),
                        toons.add(&mut materials, &server, spec),
                    )
                })
                .collect();
            let mut clips = BTreeMap::from([(MOMENT.to_string(), actor.clip.clone())]);
            clips.extend(actor.then.clone().map(|then| (THEN.to_string(), then)));
            if let Some((first, others)) = parts.split_first() {
                let others: Vec<_> = others.iter().map(|(mesh, _)| mesh.clone()).collect();
                rigs.register(&server, &actor.model, &first.0, &others, &clips);
            }
            let clip = |name: &String| {
                assets::model_animations(&actor.model)
                    .iter()
                    .position(|c| c == name)
                    .map(|i| {
                        let label = GltfAssetLabel::Animation(i);
                        server.load(label.from_asset(assets::path(&actor.model)))
                    })
                    .unwrap_or_default()
            };
            Actor {
                look: (*actor).clone(),
                parts,
                tall: assets::model_span(&actor.model).map_or(0.0, |(low, high)| high - low),
                clip: clip(&actor.clip),
                then: actor.then.as_ref().map(clip),
            }
        })
        .collect();
    *cast = Cast {
        looks: wanted.into_iter().cloned().collect(),
        actors,
    };
}

impl Actor {
    /// Puts it in the scene `under`, at `at`, as the part of it `part` says; nothing where the model
    /// has no parts.
    pub fn spawn(
        &self,
        commands: &mut Commands,
        name: &str,
        part: impl Bundle,
        at: Transform,
        under: Entity,
    ) {
        let own: Vec<_> = self.materials().cloned().collect();
        self.spawn_in(commands, name, part, at, under, &own);
    }

    /// The same as [`Actor::spawn`], for one that is cut off where `cut` says.
    #[allow(clippy::too_many_arguments)]
    pub fn spawn_cut(
        &self,
        commands: &mut Commands,
        cutter: &mut Cutter,
        cut: &Cut,
        name: &str,
        part: impl Bundle,
        at: Transform,
        under: Entity,
    ) {
        let drawn: Vec<_> = self
            .materials()
            .map(|of| {
                let base = cutter.plain.get(of).cloned().unwrap_or_default();
                cutter.kept.add(cut_off(base, cut))
            })
            .collect();
        let part = (part, IsCut(cut.told, drawn.clone()));
        self.spawn_in(commands, name, part, at, under, &drawn);
    }

    /// The materials its parts are drawn in, in their order.
    fn materials(&self) -> impl Iterator<Item = &Handle<StandardMaterial>> {
        self.parts.iter().map(|(_, material)| material)
    }

    /// The same as [`Actor::spawn`], its parts drawn in these in place of its own (`materials`).
    fn spawn_in<M: Material>(
        &self,
        commands: &mut Commands,
        name: &str,
        part: impl Bundle,
        at: Transform,
        under: Entity,
        materials: &[Handle<M>],
    ) {
        let mut parts = self.parts.iter().map(|(mesh, _)| mesh).zip(materials);
        let Some((first, drawn)) = parts.next() else {
            return;
        };
        let unseen = (NotShadowCaster, NoFrustumCulling, Pickable::IGNORE);
        let one = commands
            .spawn((
                Name::new(name.to_string()),
                part,
                Mesh3d(first.clone()),
                MeshMaterial3d(drawn.clone()),
                at,
                rig::Stand(false),
                unseen.clone(),
                ChildOf(under),
            ))
            .id();
        for (mesh, material) in parts {
            commands.spawn((
                Mesh3d(mesh.clone()),
                MeshMaterial3d(material.clone()),
                unseen.clone(),
                ChildOf(one),
            ));
        }
    }

    /// Has `entity` begin its clip once it is due (`since` it was), if it has not (`begun`) and the
    /// clip is there; and says whether it is to be seen: once the clip is faded into, and not as it
    /// is faded out of.
    pub fn plays(
        &self,
        commands: &mut Commands,
        clips: Option<&Assets<AnimationClip>>,
        entity: Entity,
        begun: &mut bool,
        since: f32,
    ) -> bool {
        begins(commands, clips, (entity, MOMENT), &self.clip, begun, since)
    }

    /// The same of its second clip, which is faded into from the first: to be asked before that is over,
    /// and to be shown for as long as either says so.
    pub fn goes_on(
        &self,
        commands: &mut Commands,
        clips: Option<&Assets<AnimationClip>>,
        entity: Entity,
        begun: &mut bool,
        since: f32,
    ) -> bool {
        self.then
            .as_ref()
            .is_some_and(|then| begins(commands, clips, (entity, THEN), then, begun, since))
    }
}

/// Has it play this clip as that moment once it is due, and says whether it is to be seen by it.
fn begins(
    commands: &mut Commands,
    clips: Option<&Assets<AnimationClip>>,
    (entity, moment): (Entity, &str),
    clip: &Handle<AnimationClip>,
    begun: &mut bool,
    since: f32,
) -> bool {
    let length = clips
        .and_then(|c| c.get(clip))
        .map_or(0.0, AnimationClip::duration);
    if since >= 0.0 && !*begun && length > 0.0 {
        *begun = true;
        commands
            .entity(entity)
            .insert(rig::Play(moment.to_string()));
    }
    let fade = rig::FADE.as_secs_f32() + 0.05;
    *begun && since > fade && since < length - 0.1
}

/// Reads them, before a scene that begins asks for them.
#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Ready;

pub struct CastPlugin;

impl Plugin for CastPlugin {
    fn build(&self, app: &mut App) {
        let files = app.world_mut().resource_mut::<EmbeddedAssetRegistry>();
        for (path, shader) in [
            (KEPT_SHADER, include_bytes!("cast/kept.wesl").as_slice()),
            (
                PREPASS_SHADER,
                include_bytes!("cast/kept_prepass.wesl").as_slice(),
            ),
        ] {
            files.insert_asset(
                std::path::PathBuf::new(),
                std::path::Path::new(path),
                shader,
            );
        }
        app.init_resource::<Cast>()
            .add_plugins(MaterialPlugin::<KeptMaterial>::default())
            .add_systems(Update, make_ready.in_set(Ready))
            .add_systems(PostUpdate, tell.after(TransformSystems::Propagate));
    }
}

#[cfg(test)]
mod tests {
    use std::f32::consts::{FRAC_PI_2, FRAC_PI_4};

    use super::*;
    use crate::sea::Element;

    #[test]
    fn a_scene_knows_how_steeply_it_is_looked_down_on() {
        let foot = Vec3::new(0.3, 0.1, 0.0);
        assert!(steeply(foot + Vec3::X, foot).abs() < 1e-6);
        assert!((steeply(foot + Vec3::X + Vec3::Y, foot) - FRAC_PI_4).abs() < 1e-6);
        assert!(steeply(foot + Vec3::Y, foot) > 1.56);
    }

    #[test]
    fn what_lies_on_the_ground_is_the_right_way_up_from_overhead_too() {
        // The eye is nearly over it, and a little to its side: down the picture is the camera's own way.
        let aside = Vec2::X;
        assert_eq!(down(aside, 0.6, 0.0), aside);
        assert!((down(aside, 1.5, 0.0) - Vec2::Y).length() < 1e-6);
        assert!((down(aside, 1.5, FRAC_PI_2) - Vec2::X).length() < 1e-6);
    }

    #[test]
    fn a_scene_is_turned_to_where_it_will_be_looked_at_from() {
        let orbit = OrbitCamera {
            yaw: 0.6,
            ..default()
        };
        let at = GlobalTransform::from_xyz(0.0, 0.5, 1.0);
        let foot = Vec3::new(0.3, 0.0, 0.0);
        // Carried there, the camera keeps its angle: from the foot, that way.
        let there = Rising::new("a".into(), 0.02, 0.08, Element::Masque(default()), 0)
            .seen_from(foot, orbit.yaw)
            .transform();
        let way = (there.translation - foot).xz().normalize();
        assert!(front(Some((&orbit, &at)), true, foot).dot(way) > 0.9999);
        // Left where it is, from there.
        let way = Vec2::new(-0.3, 1.0).normalize();
        assert!(front(Some((&orbit, &at)), false, foot).dot(way) > 0.9999);
        for turn in 0..8 {
            let faces = Faces(Vec2::from_angle(turn as f32 * 0.7));
            let turned = faces.turned() * Vec3::NEG_Z;
            assert!(turned.xz().dot(faces.0) > 0.9999, "{faces:?}");
        }
    }

    #[test]
    fn what_is_cut_off_is_told_where_in_the_world() {
        let floor = Vec4::new(-0.2, 0.05, 0.4, 0.2);
        let cut = Cut::at(floor, Vec3::splat(0.1));
        assert_eq!(cut.told.light.w, 0.0, "at the border alone");
        let there = cut.told.with_foot_at(Vec3::new(0.3, 0.5, -0.1));
        assert!((there.floor - Vec4::new(0.1, -0.05, 0.4, 0.2)).length() < 1e-6);
        let plot = Plot {
            lies: Vec4::new(-0.05, -0.04, 0.1, 0.09),
            keeps: Vec4::new(0.04, 0.06, 0.03, 0.0),
            ..default()
        };
        let cut = cut.within(&plot);
        assert_eq!(cut.told.light.w, 1.0, "and at its area's outline");
        let there = cut.told.with_foot_at(Vec3::new(0.3, 0.5, -0.1));
        assert!((there.lies - Vec4::new(0.25, -0.14, 0.1, 0.09)).length() < 1e-6);
        assert!((there.up_to.x - 0.53).abs() < 1e-6, "but no higher");
    }

    #[test]
    fn each_model_a_look_puts_in_its_scenes_is_read_once() {
        let young = "{ model = \"models/tree.glb\", clip = \"grows\" }";
        let other = "{ model = \"models/house.glb\", clip = \"stands\" }";
        let look = Appearance::parse(&format!(
            "format = {}\ngames = [\"g\"]\n\
             [pieces.a]\nmodel = \"models/chess/pawn.glb\"\nmire = {{ young = {young} }}\n\
             [pieces.b]\nmodel = \"models/chess/pawn.glb\"\nmire = {{ young = {young} }}\n\
             [pieces.c]\nmodel = \"models/chess/pawn.glb\"\nmasque = {{ stage = {other} }}\n\
             [pieces.d]\nmodel = \"models/chess/pawn.glb\"\nabyss = {{ wrack = {young} }}\n\
             [pieces.e]\nmodel = \"models/chess/pawn.glb\"\nmire = {{}}\n",
            crate::appearance::FORMAT
        ))
        .unwrap();
        let models: Vec<_> = asked(&look).iter().map(|a| a.model.as_str()).collect();
        assert_eq!(models, ["models/tree.glb", "models/house.glb"]);
    }
}
