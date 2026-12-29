//! A material drawn flat, as a cel is inked (`shading = "toon"` on a `look::MaterialSpec`): the
//! sun's light on it in a few hard bands, over the sky's and the room's, and no shine. It takes a
//! `StandardMaterial`'s textures, shadows and glow, and is drawn by a shader of our own
//! (`toon/toon.wesl`) as a Bevy `ExtendedMaterial` of one.
//!
//! **The rest of the client never sees it.** Every piece, part and kit keeps its
//! `Handle<StandardMaterial>`, which is what the board dresses, makes see-through and turns over
//! (`board.rs`). A material made toon is registered here by its `StandardMaterial`'s id
//! (`Toons::add`); this module makes its toon twin and keeps it the same as the standard one when
//! that changes (a board's wood chosen again), and in the render world it points each mesh drawn
//! in a registered material at the twin instead (`point_at_toons`). Bevy draws a mesh in the one
//! material its render world holds for it, by an id of any type, and specializes it by that
//! material, so nothing else is needed. A copy of a toon material (a see-through ghost) is a new
//! `StandardMaterial`, not registered: it is drawn as any other.
//!
//! **Every material drawn by a shader of ours is kept here**: one that burns (`shading =
//! "flame"`, `flame.rs`) is registered by the same `Toons::add`, has a twin of its own kind
//! (a `FlameMaterial`), and is pointed at by the same system; and so is one whose water moves
//! near its shore (`waves`, `waves.rs`: a `WavesMaterial`), one that is a window on outer
//! space (`space`, `space.rs`: a `SpaceMaterial`), one a light wind blows over (`wind`, `wind.rs`:
//! a `WindMaterial`), one that is an engine at work (`shading =
//! "engine"`, `engine.rs`: an `EngineMaterial`), one that is a hole torn in the air (`shading =
//! "rift"`, `rift.rs`: a `RiftMaterial`), one that moves in the wind (an environment's `sway`,
//! `leaves.rs`: a `LeavesMaterial`), and one that is a part of a pool (its `waters`, `pond.rs`: a
//! `PondMaterial`).

use std::collections::HashMap;

use bevy::asset::io::embedded::EmbeddedAssetRegistry;
use bevy::asset::{AssetEventSystems, UntypedAssetId};
use bevy::pbr::{
    ExtendedMaterial, MaterialExtension, MaterialExtractionSystems, RenderMaterialInstance,
    RenderMaterialInstances,
};
use bevy::prelude::*;
use bevy::render::camera::DirtySpecializations;
use bevy::render::render_resource::{AsBindGroup, ShaderType};
use bevy::render::sync_world::MainEntity;
use bevy::render::{Extract, ExtractSchedule, RenderApp};
use bevy::shader::ShaderRef;

use crate::engine::EngineMaterial;
use crate::flame::FlameMaterial;
use crate::leaves::{Leaves, LeavesMaterial};
use crate::look::MaterialSpec;
use crate::pond::{Pond, PondMaterial};
use crate::rift::RiftMaterial;
use crate::space::{Space, SpaceMaterial};
use crate::waves::{Waves, WavesMaterial};
use crate::wind::{Wind, WindMaterial};

/// Where the shader is loaded from: compiled in, as every file the scene uses is.
const SHADER: &str = "shaders/toon.wesl";

/// The bands a toon material has when its look does not say, and the bounds a look may say.
pub const BANDS: u32 = 3;
pub const BANDS_LEAST: u32 = 2;
pub const BANDS_MOST: u32 = 8;
/// How much of the sun's light the darkest band has when its look does not say: none, as in a
/// shadow. The sky's and the room's light is there besides, so it is not black; and the sun is
/// many times brighter than they are, so a little of it lifts the darkest band a long way.
pub const SHADE: f32 = 0.0;

/// A material drawn flat: a `StandardMaterial` and its bands.
pub type ToonMaterial = ExtendedMaterial<StandardMaterial, Toon>;

/// What a toon material adds to a `StandardMaterial`: how many bands of light (`x`), and how much
/// of the sun's light the darkest has (`y`).
///
/// **Bindless, as a `StandardMaterial` is**: all the toon materials there are lie in one array, and a mesh
/// finds its own there. With a uniform of its own each was a binding of its own, so Bevy drew the pieces in
/// it apart from all others, and readied that anew every frame for every eye and every map of the shadows.
/// The indices (50, 100, 101) are clear of a `StandardMaterial`'s.
#[derive(Asset, AsBindGroup, Reflect, Debug, Clone, Copy, PartialEq)]
#[data(50, ToonTold, binding_array(101))]
#[bindless(index_table(range(50..51), binding(100)))]
pub struct Toon {
    pub bands: Vec4,
}

/// What its shader is told.
#[derive(ShaderType, Debug, Clone, Copy, Default)]
pub struct ToonTold {
    bands: Vec4,
}

impl From<&Toon> for ToonTold {
    fn from(toon: &Toon) -> ToonTold {
        ToonTold { bands: toon.bands }
    }
}

impl Toon {
    pub fn new(bands: u32, shade: f32) -> Toon {
        Toon {
            bands: Vec4::new(bands as f32, shade, 0.0, 0.0),
        }
    }
}

impl MaterialExtension for Toon {
    fn fragment_shader() -> ShaderRef {
        ShaderRef::Path(crate::assets::path(SHADER).into())
    }
}

pub struct ToonPlugin;

impl Plugin for ToonPlugin {
    fn build(&self, app: &mut App) {
        app.world_mut()
            .resource_mut::<EmbeddedAssetRegistry>()
            .insert_asset(
                std::path::PathBuf::new(),
                std::path::Path::new(SHADER),
                include_bytes!("toon/toon.wesl").as_slice(),
            );
        app.add_plugins(MaterialPlugin::<ToonMaterial>::default())
            .add_plugins(ToonSystems);
        if let Some(render) = app.get_sub_app_mut(RenderApp) {
            render.init_resource::<ToonIds>().add_systems(
                ExtractSchedule,
                (extract_toon_ids, point_at_toons)
                    .chain()
                    .after(MaterialExtractionSystems),
            );
        }
    }
}

/// The systems alone, without the shader and its renderer: what a test with no window adds.
pub struct ToonSystems;

impl Plugin for ToonSystems {
    fn build(&self, app: &mut App) {
        app.init_resource::<Toons>()
            .init_asset::<ToonMaterial>()
            .init_asset::<FlameMaterial>()
            .init_asset::<EngineMaterial>()
            .init_asset::<RiftMaterial>()
            .init_asset::<WavesMaterial>()
            .init_asset::<SpaceMaterial>()
            .init_asset::<WindMaterial>()
            .init_asset::<LeavesMaterial>()
            .init_asset::<PondMaterial>()
            .add_systems(PostUpdate, make_toons.after(AssetEventSystems));
    }
}

/// The `StandardMaterial`s drawn by a shader of ours, by id: how each is drawn, and its twin
/// once made.
#[derive(Resource, Default)]
pub struct Toons {
    of: HashMap<AssetId<StandardMaterial>, Twin>,
}

struct Twin {
    kind: Kind,
    made: Option<UntypedHandle>,
}

/// How a registered material is drawn: toon, in its bands, as a flame, as an engine, as a rift, with water
/// that moves where its field says, as a window on outer space, with a wind over it, in the wind, or as a part of
/// a pool.
#[derive(Debug, Clone, PartialEq)]
enum Kind {
    Toon(Toon),
    /// Inked as a piece's is, or (`true`) burning as a place's fire does: light, seen through.
    Flame(bool),
    Engine,
    Rift,
    Waves(Handle<Image>),
    Space(Box<Space>),
    Wind(Wind),
    Leaves(Leaves),
    Pond(Box<Pond>),
}

impl Toons {
    /// Builds a material and adds it, registered to be drawn toon, or as a flame, if its look
    /// says so.
    pub fn add(
        &mut self,
        materials: &mut Assets<StandardMaterial>,
        server: &AssetServer,
        spec: &MaterialSpec,
    ) -> Handle<StandardMaterial> {
        let handle = materials.add(spec.build(server));
        self.register(&handle, spec, server);
        handle
    }

    /// The same for a material of the place the table stands in: there a flame is not inked, as
    /// a piece's is, but a fire's light (`flame::FlameMaterial::airy`).
    pub fn add_to_place(
        &mut self,
        materials: &mut Assets<StandardMaterial>,
        server: &AssetServer,
        spec: &MaterialSpec,
    ) -> Handle<StandardMaterial> {
        let handle = self.add(materials, server, spec);
        if let Some(twin) = self.of.get_mut(&handle.id())
            && let Kind::Flame(airy) = &mut twin.kind
        {
            *airy = true;
        }
        handle
    }

    /// Has a material move in the wind, its leaves' tips fluttering this far, in metres (`leaves.rs`). One
    /// that is drawn by another shader of ours already stays as it is.
    pub fn sway(&mut self, handle: &Handle<StandardMaterial>, flutters: f32) {
        self.of.entry(handle.id()).or_insert_with(|| Twin {
            kind: Kind::Leaves(Leaves::new(flutters)),
            made: None,
        });
    }

    /// Has a material be a part of a pool (`pond.rs`), in place of any other way it is drawn.
    pub fn pool(&mut self, handle: &Handle<StandardMaterial>, pond: Pond) {
        let kind = Kind::Pond(Box::new(pond));
        self.of.insert(handle.id(), Twin { kind, made: None });
    }

    /// Registers a material made from a look to be drawn toon, as a flame, with water that
    /// moves, as outer space, or with a wind over it, if the look says so.
    fn register(
        &mut self,
        handle: &Handle<StandardMaterial>,
        spec: &MaterialSpec,
        server: &AssetServer,
    ) {
        let kind = match spec.toon() {
            Some(toon) => Kind::Toon(toon),
            None if spec.burns() => Kind::Flame(false),
            None if spec.runs() => Kind::Engine,
            None if spec.torn() => Kind::Rift,
            None => match (&spec.space, &spec.waves, &spec.wind) {
                (Some(space), ..) => Kind::Space(Box::new(Space::of(space))),
                (None, Some(file), _) => Kind::Waves(crate::textures::load(server, file)),
                (None, None, Some(wind)) => Kind::Wind(Wind::of(wind)),
                (None, None, None) => return,
            },
        };
        self.of.insert(handle.id(), Twin { kind, made: None });
    }

    /// Whether a material is drawn toon.
    #[cfg(test)]
    pub fn draws_toon(&self, of: AssetId<StandardMaterial>) -> bool {
        matches!(
            self.of.get(&of),
            Some(Twin {
                kind: Kind::Toon(_),
                ..
            })
        )
    }

    /// The toon twin a material is drawn in, once it has been made.
    #[cfg(test)]
    pub fn twin(&self, of: AssetId<StandardMaterial>) -> Option<Handle<ToonMaterial>> {
        self.of.get(&of)?.made.clone()?.try_typed().ok()
    }

    /// Whether a material is drawn as an engine at work (`engine.rs`).
    #[cfg(test)]
    pub fn runs(&self, of: AssetId<StandardMaterial>) -> bool {
        self.of
            .get(&of)
            .is_some_and(|twin| matches!(twin.kind, Kind::Engine))
    }

    /// The rift a material is drawn as, once it has been made.
    #[cfg(test)]
    pub fn rift(&self, of: AssetId<StandardMaterial>) -> Option<Handle<RiftMaterial>> {
        self.of.get(&of)?.made.clone()?.try_typed().ok()
    }

    /// The twin with moving water a material is drawn in, once it has been made.
    #[cfg(test)]
    pub fn waves(&self, of: AssetId<StandardMaterial>) -> Option<Handle<WavesMaterial>> {
        self.of.get(&of)?.made.clone()?.try_typed().ok()
    }

    /// The window on outer space a material is drawn as, once it has been made.
    #[cfg(test)]
    pub fn space(&self, of: AssetId<StandardMaterial>) -> Option<Handle<SpaceMaterial>> {
        self.of.get(&of)?.made.clone()?.try_typed().ok()
    }

    /// The twin with a wind over it a material is drawn in, once it has been made.
    #[cfg(test)]
    pub fn wind(&self, of: AssetId<StandardMaterial>) -> Option<Handle<WindMaterial>> {
        self.of.get(&of)?.made.clone()?.try_typed().ok()
    }

    /// The twin in the wind a material is drawn in, once it has been made.
    #[cfg(test)]
    pub fn leaves(&self, of: AssetId<StandardMaterial>) -> Option<Handle<LeavesMaterial>> {
        self.of.get(&of)?.made.clone()?.try_typed().ok()
    }

    /// The part of a pool a material is drawn as, once it has been made.
    #[cfg(test)]
    pub fn pond(&self, of: AssetId<StandardMaterial>) -> Option<Handle<PondMaterial>> {
        self.of.get(&of)?.made.clone()?.try_typed().ok()
    }

    /// Whether a material is drawn as a flame (`flame.rs`).
    pub fn burns(&self, of: AssetId<StandardMaterial>) -> bool {
        self.of
            .get(&of)
            .is_some_and(|twin| matches!(twin.kind, Kind::Flame(_)))
    }

    /// The flame a material is drawn as, once it has been made.
    #[cfg(test)]
    pub fn flame(&self, of: AssetId<StandardMaterial>) -> Option<Handle<FlameMaterial>> {
        self.of.get(&of)?.made.clone()?.try_typed().ok()
    }
}

/// The materials of what is light itself: a flame's, an engine's, a rift's.
type Lights<'w> = (
    ResMut<'w, Assets<FlameMaterial>>,
    ResMut<'w, Assets<EngineMaterial>>,
    ResMut<'w, Assets<RiftMaterial>>,
);

/// The materials of what stands or lies about: water, outer space, windswept ground, leaves, a pool.
type Places<'w> = (
    ResMut<'w, Assets<WavesMaterial>>,
    ResMut<'w, Assets<SpaceMaterial>>,
    ResMut<'w, Assets<WindMaterial>>,
    ResMut<'w, Assets<LeavesMaterial>>,
    ResMut<'w, Assets<PondMaterial>>,
);

/// Makes the twin of each material newly registered, makes each again when its standard one has
/// changed, and lets each go with its standard one.
fn make_toons(
    mut toons: ResMut<Toons>,
    mut events: MessageReader<AssetEvent<StandardMaterial>>,
    materials: Res<Assets<StandardMaterial>>,
    mut twins: ResMut<Assets<ToonMaterial>>,
    (mut flames, mut engines, mut rifts): Lights,
    (mut waters, mut spaces, mut winds, mut swaying, mut pools): Places,
) {
    let mut changed: Vec<AssetId<StandardMaterial>> = Vec::new();
    for event in events.read() {
        match event {
            AssetEvent::Modified { id } => changed.push(*id),
            // Looked up first, so the resource is changed only when a twin goes.
            AssetEvent::Removed { id } | AssetEvent::Unused { id } if toons.of.contains_key(id) => {
                toons.of.remove(id);
            }
            _ => {}
        }
    }
    // Only what needs it, so the resource is changed (and the render world told) only then.
    let wanted: Vec<AssetId<StandardMaterial>> = toons
        .of
        .iter()
        .filter(|(id, twin)| twin.made.is_none() || changed.contains(id))
        .map(|(id, _)| *id)
        .collect();
    for id in wanted {
        let Some(base) = materials.get(id) else {
            continue;
        };
        // A twin made again is the same asset: the render world's ids stay as they are.
        let twin = toons
            .bypass_change_detection()
            .of
            .get_mut(&id)
            .expect("listed above");
        match (twin.kind.clone(), &twin.made) {
            (Kind::Toon(toon), made) => {
                let twin_now = ToonMaterial {
                    base: base.clone(),
                    extension: toon,
                };
                match made {
                    Some(handle) => {
                        if let Some(mut m) = twins.get_mut(handle.id().typed::<ToonMaterial>()) {
                            *m = twin_now;
                        }
                    }
                    None => {
                        twin.made = Some(twins.add(twin_now).untyped());
                        toons.set_changed();
                    }
                }
            }
            (Kind::Flame(airy), made) => {
                let flame = FlameMaterial::of(base, airy);
                match made {
                    Some(handle) => {
                        if let Some(mut m) = flames.get_mut(handle.id().typed::<FlameMaterial>()) {
                            *m = flame;
                        }
                    }
                    None => {
                        twin.made = Some(flames.add(flame).untyped());
                        toons.set_changed();
                    }
                }
            }
            (Kind::Engine, made) => {
                let engine = EngineMaterial::of(base);
                match made {
                    Some(handle) => {
                        if let Some(mut m) = engines.get_mut(handle.id().typed::<EngineMaterial>())
                        {
                            *m = engine;
                        }
                    }
                    None => {
                        twin.made = Some(engines.add(engine).untyped());
                        toons.set_changed();
                    }
                }
            }
            (Kind::Rift, made) => {
                let rift = RiftMaterial::of(base);
                match made {
                    Some(handle) => {
                        if let Some(mut m) = rifts.get_mut(handle.id().typed::<RiftMaterial>()) {
                            *m = rift;
                        }
                    }
                    None => {
                        twin.made = Some(rifts.add(rift).untyped());
                        toons.set_changed();
                    }
                }
            }
            (Kind::Waves(field), made) => {
                let water = WavesMaterial {
                    base: base.clone(),
                    extension: Waves { field },
                };
                match made {
                    Some(handle) => {
                        if let Some(mut m) = waters.get_mut(handle.id().typed::<WavesMaterial>()) {
                            *m = water;
                        }
                    }
                    None => {
                        twin.made = Some(waters.add(water).untyped());
                        toons.set_changed();
                    }
                }
            }
            (Kind::Space(space), made) => {
                let window = SpaceMaterial {
                    base: base.clone(),
                    extension: *space,
                };
                match made {
                    Some(handle) => {
                        if let Some(mut m) = spaces.get_mut(handle.id().typed::<SpaceMaterial>()) {
                            *m = window;
                        }
                    }
                    None => {
                        twin.made = Some(spaces.add(window).untyped());
                        toons.set_changed();
                    }
                }
            }
            (Kind::Wind(wind), made) => {
                let blown = WindMaterial {
                    base: base.clone(),
                    extension: wind,
                };
                match made {
                    Some(handle) => {
                        if let Some(mut m) = winds.get_mut(handle.id().typed::<WindMaterial>()) {
                            *m = blown;
                        }
                    }
                    None => {
                        twin.made = Some(winds.add(blown).untyped());
                        toons.set_changed();
                    }
                }
            }
            (Kind::Leaves(leaves), made) => {
                let in_wind = LeavesMaterial {
                    base: base.clone(),
                    extension: leaves,
                };
                match made {
                    Some(handle) => {
                        if let Some(mut m) = swaying.get_mut(handle.id().typed::<LeavesMaterial>())
                        {
                            *m = in_wind;
                        }
                    }
                    None => {
                        twin.made = Some(swaying.add(in_wind).untyped());
                        toons.set_changed();
                    }
                }
            }
            (Kind::Pond(pond), made) => {
                let part = pond.over(base);
                match made {
                    Some(handle) => {
                        if let Some(mut m) = pools.get_mut(handle.id().typed::<PondMaterial>()) {
                            *m = part;
                        }
                    }
                    None => {
                        twin.made = Some(pools.add(part).untyped());
                        toons.set_changed();
                    }
                }
            }
        }
    }
}

/// In the render world: the twin of each registered material that has one, by id.
#[derive(Resource, Default)]
struct ToonIds(HashMap<AssetId<StandardMaterial>, UntypedAssetId>);

/// Copies the twins' ids into the render world when they have changed, and says whether they
/// have, for `point_at_toons`.
fn extract_toon_ids(toons: Extract<Res<Toons>>, mut ids: ResMut<ToonIds>) {
    if !toons.is_changed() {
        return;
    }
    ids.0 = toons
        .of
        .iter()
        .filter_map(|(id, twin)| Some((*id, twin.made.as_ref()?.id())))
        .collect();
}

/// A mesh drawn in a `StandardMaterial`, as the render world reads it.
type Drawn = (
    Entity,
    &'static ViewVisibility,
    &'static MeshMaterial3d<StandardMaterial>,
);

/// Points each mesh drawn in a registered material at its twin, in place of what Bevy has just
/// extracted for it (`MaterialExtractionSystems`): each mesh whose material or visibility
/// changed this frame, as Bevy extracts them, or every mesh when the twins have changed.
#[allow(clippy::type_complexity)]
fn point_at_toons(
    toons: Extract<Res<Toons>>,
    ids: Res<ToonIds>,
    changed: Extract<
        Query<
            Drawn,
            Or<(
                Changed<ViewVisibility>,
                Changed<MeshMaterial3d<StandardMaterial>>,
            )>,
        >,
    >,
    every: Extract<Query<Drawn>>,
    mut instances: ResMut<RenderMaterialInstances>,
    mut dirty: ResMut<DirtySpecializations>,
) {
    if ids.0.is_empty() {
        return;
    }
    let all = toons.is_changed();
    let tick = instances.current_change_tick;
    let mut point = |(entity, visibility, material): (
        Entity,
        &ViewVisibility,
        &MeshMaterial3d<StandardMaterial>,
    )| {
        let Some(twin) = ids.0.get(&material.id()) else {
            return;
        };
        if !visibility.get() {
            return;
        }
        let entity = MainEntity::from(entity);
        instances.instances.insert(
            entity,
            RenderMaterialInstance {
                asset_id: *twin,
                last_change_tick: tick,
            },
        );
        // Bevy specializes what it extracted itself; one pointed again only here is told.
        dirty.changed_renderables.insert(entity);
    };
    if all {
        every.iter().for_each(&mut point);
    } else {
        changed.iter().for_each(&mut point);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::look::Shading;

    fn app() -> App {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default()))
            .init_asset::<Image>()
            .init_asset::<StandardMaterial>()
            .add_plugins(ToonSystems);
        app
    }

    fn add(app: &mut App, spec: &MaterialSpec) -> Handle<StandardMaterial> {
        let world = app.world_mut();
        world.resource_scope(|world, mut toons: Mut<Toons>| {
            world.resource_scope(|world, mut materials: Mut<Assets<StandardMaterial>>| {
                let server = world.resource::<AssetServer>();
                toons.add(&mut materials, server, spec)
            })
        })
    }

    fn toon(bands: Option<u32>) -> MaterialSpec {
        MaterialSpec {
            tint: Some([0.8, 0.2, 0.1]),
            shading: Some(Shading::Toon),
            bands,
            ..default()
        }
    }

    #[test]
    fn a_toon_material_has_a_twin_of_its_bands_and_another_has_none() {
        let mut app = app();
        let flat = add(&mut app, &toon(Some(4)));
        let smooth = add(&mut app, &MaterialSpec::default());
        let unlit = add(
            &mut app,
            &MaterialSpec {
                shading: Some(Shading::Unlit),
                ..default()
            },
        );
        app.update();
        let toons = app.world().resource::<Toons>();
        let twin = toons.twin(flat.id()).expect("a toon material's twin");
        assert!(toons.twin(smooth.id()).is_none());
        assert!(
            toons.twin(unlit.id()).is_none(),
            "unlit is the standard one's own"
        );
        let twins = app.world().resource::<Assets<ToonMaterial>>();
        let made = twins.get(&twin).unwrap();
        assert_eq!(made.extension, Toon::new(4, SHADE));
        let standard = app.world().resource::<Assets<StandardMaterial>>();
        assert_eq!(
            made.base.base_color,
            standard.get(&flat).unwrap().base_color
        );
        assert!(standard.get(&unlit).unwrap().unlit);
    }

    #[test]
    fn a_twin_follows_its_standard_material_when_that_is_changed() {
        let mut app = app();
        let flat = add(&mut app, &toon(None));
        app.update();
        let twin = app.world().resource::<Toons>().twin(flat.id());
        app.world_mut()
            .resource_mut::<Assets<StandardMaterial>>()
            .get_mut(&flat)
            .unwrap()
            .base_color = Color::srgb(0.1, 0.5, 0.2);
        app.update();
        let toons = app.world().resource::<Toons>();
        assert_eq!(toons.twin(flat.id()), twin, "the same twin, changed");
        let twins = app.world().resource::<Assets<ToonMaterial>>();
        let made = twins.get(twin.as_ref().unwrap()).unwrap();
        assert_eq!(made.base.base_color, Color::srgb(0.1, 0.5, 0.2));
        assert_eq!(made.extension, Toon::new(BANDS, SHADE));
    }

    #[test]
    fn a_twin_goes_with_its_standard_material() {
        let mut app = app();
        let flat = add(&mut app, &toon(None));
        app.update();
        let id = flat.id();
        drop(flat);
        for _ in 0..3 {
            app.update();
        }
        assert!(app.world().resource::<Toons>().of.is_empty(), "{id:?}");
        assert_eq!(app.world().resource::<Assets<ToonMaterial>>().len(), 0);
    }

    #[test]
    fn a_material_whose_water_moves_has_a_twin_with_its_field_that_follows_it() {
        let mut app = app();
        let sea = add(
            &mut app,
            &MaterialSpec {
                tint: Some([0.2, 0.3, 0.6]),
                waves: Some("textures/sea_waves.png".into()),
                ..default()
            },
        );
        app.update();
        let toons = app.world().resource::<Toons>();
        assert!(!toons.draws_toon(sea.id()));
        let twin = toons.waves(sea.id()).expect("a twin with moving water");
        let waters = app.world().resource::<Assets<WavesMaterial>>();
        let made = waters.get(&twin).unwrap();
        assert!(
            made.extension
                .field
                .path()
                .is_some_and(|p| p.to_string().ends_with("textures/sea_waves.png")),
            "its field"
        );
        // Lit as the standard one is, and changed with it.
        app.world_mut()
            .resource_mut::<Assets<StandardMaterial>>()
            .get_mut(&sea)
            .unwrap()
            .base_color = Color::srgb(0.1, 0.5, 0.2);
        app.update();
        let toons = app.world().resource::<Toons>();
        assert_eq!(toons.waves(sea.id()), Some(twin.clone()));
        let waters = app.world().resource::<Assets<WavesMaterial>>();
        assert_eq!(
            waters.get(&twin).unwrap().base.base_color,
            Color::srgb(0.1, 0.5, 0.2)
        );
    }

    #[test]
    fn a_material_in_the_wind_has_a_twin_that_moves_and_follows_it() {
        let mut app = app();
        let leaves = add(&mut app, &MaterialSpec::default());
        app.world_mut().resource_mut::<Toons>().sway(&leaves, 0.014);
        app.update();
        let twin = app.world().resource::<Toons>().leaves(leaves.id());
        let twin = twin.expect("a twin in the wind");
        app.world_mut()
            .resource_mut::<Assets<StandardMaterial>>()
            .get_mut(&leaves)
            .unwrap()
            .base_color = Color::srgb(0.1, 0.5, 0.2);
        app.update();
        let world = app.world();
        assert_eq!(
            world.resource::<Toons>().leaves(leaves.id()),
            Some(twin.clone())
        );
        let made = world.resource::<Assets<LeavesMaterial>>().get(&twin);
        let made = made.unwrap();
        assert_eq!(made.extension, Leaves::new(0.014));
        assert_eq!(made.base.base_color, Color::srgb(0.1, 0.5, 0.2));
    }

    /// A pool's bed is a stone like others until the pool says it lies under it.
    #[test]
    fn a_material_that_is_a_part_of_a_pool_is_drawn_as_that() {
        let mut app = app();
        let bed = add(&mut app, &MaterialSpec::default());
        let water = crate::pond::Water {
            level: -0.87,
            ..default()
        };
        let part = crate::pond::Part::Below;
        let pond = Pond::new(&water, &default(), part, default());
        app.world_mut()
            .resource_mut::<Toons>()
            .pool(&bed, pond.clone());
        app.update();
        let toons = app.world().resource::<Toons>();
        assert!(!toons.draws_toon(bed.id()));
        let twin = toons.pond(bed.id()).expect("a twin under water");
        let pools = app.world().resource::<Assets<PondMaterial>>();
        assert_eq!(pools.get(&twin).unwrap().extension, pond);
    }

    #[test]
    fn a_material_with_space_in_it_gets_a_window_on_that() {
        let mut app = app();
        let look = crate::space::SpaceLook {
            clouds: Some([[1.0, 0.0, 0.0], [0.0, 1.0, 0.0]]),
            ..default()
        };
        let sky = add(
            &mut app,
            &MaterialSpec {
                space: Some(look.clone()),
                ..default()
            },
        );
        app.update();
        let toons = app.world().resource::<Toons>();
        assert!(!toons.draws_toon(sky.id()));
        let twin = toons.space(sky.id()).expect("a twin with the sky in it");
        let windows = app.world().resource::<Assets<SpaceMaterial>>();
        assert_eq!(windows.get(&twin).unwrap().extension, Space::of(&look));
    }

    #[test]
    fn a_material_the_wind_blows_over_is_lit_as_it_was_with_the_wind_on_it() {
        let mut app = app();
        let wind = crate::wind::WindLook {
            toward: 30.0,
            ..default()
        };
        let ground = add(
            &mut app,
            &MaterialSpec {
                tint: Some([0.8, 0.5, 0.6]),
                wind: Some(wind.clone()),
                ..default()
            },
        );
        app.update();
        let toons = app.world().resource::<Toons>();
        let twin = toons.wind(ground.id()).expect("a twin with the wind on it");
        let blown = app.world().resource::<Assets<WindMaterial>>();
        let blown = blown.get(&twin).unwrap();
        assert_eq!(blown.extension, Wind::of(&wind));
        assert_eq!(blown.base.base_color, Color::srgb(0.8, 0.5, 0.6));
    }

    #[test]
    fn a_rift_has_a_twin_of_its_own_light_which_follows_it() {
        let mut app = app();
        let torn = add(
            &mut app,
            &MaterialSpec {
                tint: Some([0.02, 0.0, 0.1]),
                glow: Some([0.2, 1.0, 0.3]),
                shading: Some(Shading::Rift),
                ..default()
            },
        );
        app.update();
        let hot = |app: &App| {
            let world = app.world();
            let twin = world.resource::<Toons>().rift(torn.id()).expect("a rift");
            let rifts = world.resource::<Assets<RiftMaterial>>();
            (twin.clone(), rifts.get(&twin).unwrap().rift.hot)
        };
        let (twin, light) = hot(&app);
        assert_eq!(light, Vec4::new(0.2, 1.0, 0.3, 1.0));
        app.world_mut()
            .resource_mut::<Assets<StandardMaterial>>()
            .get_mut(&torn)
            .unwrap()
            .emissive = LinearRgba::rgb(1.0, 0.1, 0.0);
        app.update();
        assert_eq!(hot(&app), (twin, Vec4::new(1.0, 0.1, 0.0, 1.0)));
    }

    #[test]
    fn a_material_that_burns_has_a_flame_for_its_twin_in_its_own_paints() {
        let mut app = app();
        let fire = add(
            &mut app,
            &MaterialSpec {
                tint: Some([0.1, 0.0, 0.2]),
                glow: Some([0.5, 0.1, 1.2]),
                shading: Some(Shading::Flame),
                ..default()
            },
        );
        app.update();
        let toons = app.world().resource::<Toons>();
        assert!(!toons.draws_toon(fire.id()));
        assert!(toons.twin(fire.id()).is_none(), "not a toon twin");
        let flame = toons.flame(fire.id()).expect("a flame");
        let flames = app.world().resource::<Assets<FlameMaterial>>();
        assert_eq!(
            flames.get(&flame).unwrap().flame.hot,
            Vec4::new(0.5, 0.1, 1.2, 1.0)
        );
        // Its twin follows it, the same asset.
        app.world_mut()
            .resource_mut::<Assets<StandardMaterial>>()
            .get_mut(&fire)
            .unwrap()
            .emissive = LinearRgba::rgb(0.0, 1.0, 0.0);
        app.update();
        let toons = app.world().resource::<Toons>();
        assert_eq!(toons.flame(fire.id()), Some(flame.clone()));
        let flames = app.world().resource::<Assets<FlameMaterial>>();
        assert_eq!(
            flames.get(&flame).unwrap().flame.hot,
            Vec4::new(0.0, 1.0, 0.0, 1.0)
        );
    }
}
