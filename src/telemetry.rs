//! Every frame, written down (`--telemetry FILE`): what it took, what it had, and each pass of its drawing on
//! the processor and on the graphics card, as JSON, an object a line (`record.rs`, which says what there is in
//! one), with the program's memory and the processor's use once a second and a summary at the end. It is for
//! finding which frame was slow and why, which `--frame-times`, whose times are averages, does not say.
//!
//! **It must not cause what it measures.** The systems here only look at clocks and send what they saw; the
//! file is written, and the system asked, on a thread of its own ([`Writer`]). Without the option none of it is
//! there.
//!
//! **A frame's number goes with it to the graphics card and back.** What a frame's passes took is known some
//! frames later, and Bevy does not say whose times they are. So the drawing records the number among them
//! ([`stamp`]), and all that comes back together is that frame's ([`collect`]). Where the times of two frames
//! come back at once Bevy keeps the later alone: the earlier is written without its passes, and the summary
//! counts such frames.

use std::collections::HashMap;
use std::fs::File;
use std::io::{self, BufWriter};
use std::path::Path;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use bevy::diagnostic::{DiagnosticPath, DiagnosticsStore, FrameCount};
use bevy::ecs::system::SystemParam;
use bevy::prelude::*;
use bevy::render::diagnostic::{RecordDiagnostics, RenderDiagnosticsPlugin};
use bevy::render::render_resource::{Buffer, BufferDescriptor, BufferUsages};
use bevy::render::renderer::{
    RenderAdapterInfo, RenderContext, RenderDevice, RenderGraph, RenderGraphSystems, RenderQueue,
};
use bevy::render::{Extract, ExtractSchedule, RenderApp, RenderStartup};
use bevy::window::PrimaryWindow;

use crate::frame_pace::{self, FrameTime};
use crate::graphics::{Graphics, HeadsetRun};
use crate::loading::{self, Loading};
use crate::scene::Headset;
use crate::vr_trades::Trades;

mod record;

use record::{Card, Frame, Head, Pass, Passes, Record, Sample, Settings, Summary};

/// What the drawing records a frame's number as.
const NUMBER: &str = "telemetry_frame";
const NUMBER_PATH: DiagnosticPath = DiagnosticPath::const_new("render/telemetry_frame");

/// How often the system is asked for the program's memory and the processor's use.
const SAMPLED: Duration = Duration::from_secs(1);

/// What the thread that writes is told.
enum Told {
    Head(Box<Head>),
    Settings(f64, Settings),
    Frame(Frame),
    Passes(u32, Passes),
    End,
}

/// The thread that writes the file.
pub struct Writer {
    tell: Sender<Told>,
    thread: JoinHandle<()>,
    began: Instant,
}

impl Writer {
    /// Makes the file, in place of one that is there by its name.
    pub fn start(path: &Path) -> io::Result<Self> {
        let out = BufWriter::new(File::create(path)?);
        let (tell, told) = mpsc::channel();
        let began = Instant::now();
        let path = path.display().to_string();
        let thread = thread::Builder::new()
            .name("telemetry".into())
            .spawn(move || match write(out, &told, began) {
                Ok(Some(s)) => info!(
                    "telemetry: {} frames in {path}: half took {:.1} ms or less, the slowest \
                         hundredth {:.1} or more, {} went over their time",
                    s.frames,
                    s.median.unwrap_or_default(),
                    s.slowest_1_percent.unwrap_or_default(),
                    s.over.map_or("none".into(), |n| n.to_string()),
                ),
                Ok(None) => warn!("telemetry: nothing was drawn, so {path} is empty"),
                Err(e) => error!("telemetry: {path} could not be written: {e}"),
            })?;
        Ok(Writer {
            tell,
            thread,
            began,
        })
    }

    pub fn plugin(&self) -> TelemetryPlugin {
        TelemetryPlugin {
            tell: self.tell.clone(),
            began: self.began,
        }
    }

    /// Ends the file with its summary, once all that was told is in it.
    pub fn finish(self) {
        let _ = self.tell.send(Told::End);
        let _ = self.thread.join();
    }
}

/// Writes what it is told until the end, and asks the system once a second.
fn write(
    out: impl io::Write,
    told: &Receiver<Told>,
    began: Instant,
) -> io::Result<Option<Summary>> {
    let Ok(Told::Head(head)) = told.recv() else {
        return Ok(None);
    };
    let mut record = Record::new(out, &head)?;
    let mut machine = Machine::new();
    let mut due = Instant::now() + SAMPLED;
    loop {
        match told.recv_timeout(due.saturating_duration_since(Instant::now())) {
            Ok(Told::Head(_)) => {}
            Ok(Told::Settings(at, settings)) => record.settings(at, &settings)?,
            Ok(Told::Frame(frame)) => record.frame(frame)?,
            Ok(Told::Passes(number, passes)) => record.passes(number, passes)?,
            Err(RecvTimeoutError::Timeout) => {}
            Ok(Told::End) | Err(RecvTimeoutError::Disconnected) => break,
        }
        if Instant::now() >= due {
            if let Some(sample) = machine.sample(began.elapsed().as_secs_f64()) {
                record.sample(&sample)?;
            }
            due = Instant::now() + SAMPLED;
        }
    }
    record.finish().map(Some)
}

/// What the system says of this program and of the processor. **Nothing else is asked about it**: not its
/// options, which may name a server or a friend, nor any other program.
struct Machine {
    system: sysinfo::System,
    program: Option<sysinfo::Pid>,
}

impl Machine {
    fn new() -> Self {
        let mut machine = Machine {
            system: sysinfo::System::new(),
            program: sysinfo::get_current_pid().ok(),
        };
        // How busy something is, is told since it was last asked.
        machine.ask();
        machine
    }

    fn ask(&mut self) {
        use sysinfo::{ProcessRefreshKind, ProcessesToUpdate};
        self.system.refresh_cpu_usage();
        if let Some(program) = self.program {
            self.system.refresh_processes_specifics(
                ProcessesToUpdate::Some(&[program]),
                false,
                ProcessRefreshKind::nothing().with_cpu().with_memory(),
            );
        }
    }

    fn sample(&mut self, at: f64) -> Option<Sample> {
        self.ask();
        let program = self.system.process(self.program?)?;
        Some(Sample {
            at,
            memory: program.memory() as f64 / (1024.0 * 1024.0),
            program: program.cpu_usage().into(),
            cores: (self.system.cpus().iter())
                .map(|core| core.cpu_usage().round() as u32)
                .collect(),
        })
    }
}

/// The picture a headset showed a frame in, as its runtime said (`vr.rs`): when, and how long each is shown,
/// in nanoseconds. Told anew for every frame; none while nothing is shown in it.
#[derive(Resource, Debug, Clone, Copy, Default)]
pub struct Display(pub Option<Shown>);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Shown {
    pub at: i64,
    pub period: i64,
}

/// How many pictures went by between one that was shown and the next, with nothing new in them.
fn missed(before: Shown, now: Shown) -> Option<u32> {
    if now.period <= 0 {
        return None;
    }
    let periods = (now.at - before.at) as f64 / now.period as f64;
    Some((periods.round() as u32).saturating_sub(1))
}

/// When a frame's time is taken, in `First`: what a headset's runtime said of it is told before.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct Begins;

pub struct TelemetryPlugin {
    tell: Sender<Told>,
    began: Instant,
}

impl Plugin for TelemetryPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(Telemetry {
            tell: self.tell.clone(),
            began: self.began,
            frame: None,
            read: None,
            settings: None,
        })
        .init_resource::<Display>()
        .init_resource::<Number>()
        .add_systems(First, begin.in_set(Begins))
        .add_systems(Update, (tell_settings, collect))
        .add_systems(Last, game_is_done.before(frame_pace::wait_for_next_frame));
        if !app.is_plugin_added::<RenderDiagnosticsPlugin>() {
            app.add_plugins(RenderDiagnosticsPlugin);
        }
        if let Some(render) = app.get_sub_app_mut(RenderApp) {
            render
                .init_resource::<Number>()
                .add_systems(RenderStartup, make_stamp)
                .add_systems(ExtractSchedule, extract_number)
                .add_systems(RenderGraph, stamp.in_set(RenderGraphSystems::Render));
        }
    }
}

#[derive(Resource)]
struct Telemetry {
    tell: Sender<Told>,
    began: Instant,
    /// The frame under way.
    frame: Option<UnderWay>,
    /// When the passes' times last read came back.
    read: Option<Instant>,
    /// What the file says the client is set to; nothing until it has its head.
    settings: Option<Settings>,
}

impl Telemetry {
    fn at(&self, moment: Instant) -> f64 {
        moment.saturating_duration_since(self.began).as_secs_f64()
    }

    /// The thread is gone only where the file could not be written, which it has said.
    fn say(&self, told: Told) {
        let _ = self.tell.send(told);
    }
}

struct UnderWay {
    number: u32,
    began: Instant,
    game_done: Option<Instant>,
    shown: Option<Shown>,
    loading: bool,
}

/// The number of the frame under way: Bevy's count, which `--frames` goes by too.
#[derive(Resource, Debug, Clone, Copy, Default)]
struct Number(u32);

fn begin(
    mut telemetry: ResMut<Telemetry>,
    mut number: ResMut<Number>,
    mut display: ResMut<Display>,
    count: Res<FrameCount>,
    limit: Option<Res<FrameTime>>,
    loading: Option<Res<Loading>>,
) {
    let now = Instant::now();
    let shown = display.0.take();
    number.0 = count.0;
    let ended = telemetry.frame.replace(UnderWay {
        number: count.0,
        began: now,
        game_done: None,
        shown,
        loading: loading::stands(loading),
    });
    let (Some(ended), true) = (ended, telemetry.settings.is_some()) else {
        return;
    };
    let ms = |from: Instant, to: Instant| to.saturating_duration_since(from).as_secs_f64() * 1e3;
    let limit = limit.and_then(|limit| limit.0);
    let period = ended.shown.map(|shown| shown.period as f64 / 1e6);
    telemetry.say(Told::Frame(Frame {
        number: ended.number,
        at: telemetry.at(ended.began),
        took: ms(ended.began, now),
        had: period.or(limit.map(|had| had.as_secs_f64() * 1e3)),
        game: ms(ended.began, ended.game_done.unwrap_or(now)),
        missed: ended.shown.zip(shown).and_then(|(a, b)| missed(a, b)),
        loading: ended.loading,
    }));
}

/// All of the frame's systems are done but the wait for the next.
fn game_is_done(mut telemetry: ResMut<Telemetry>) {
    if let Some(frame) = &mut telemetry.frame {
        frame.game_done = Some(Instant::now());
    }
}

/// What the client is set to, and what it draws on.
#[derive(SystemParam)]
struct SetTo<'w, 's> {
    graphics: Option<Res<'w, Graphics>>,
    limit: Option<Res<'w, FrameTime>>,
    headset: Option<Res<'w, HeadsetRun>>,
    eyes: Query<'w, 's, &'static Camera, With<Headset>>,
    window: Query<'w, 's, &'static Window, With<PrimaryWindow>>,
}

impl SetTo<'_, '_> {
    fn now(&self) -> Settings {
        let picture = if self.headset.is_some() {
            (self.eyes.iter().next()).and_then(Camera::physical_target_size)
        } else {
            self.window.single().ok().map(Window::physical_size)
        };
        Settings {
            picture: picture.map(|size| size.to_array()),
            max_fps: self.limit.as_deref().map(|limit| frame_pace::fps(*limit)),
            graphics: (self.graphics.as_deref())
                .filter(|_| self.headset.is_none())
                .map(said_of),
        }
    }
}

/// The file's head, once there is a frame to draw, and what is changed after it.
fn tell_settings(
    mut telemetry: ResMut<Telemetry>,
    set_to: SetTo,
    card: Option<Res<RenderAdapterInfo>>,
    trades: Option<Res<Trades>>,
) {
    let settings = set_to.now();
    if telemetry.settings.as_ref() == Some(&settings) {
        return;
    }
    let first = telemetry.settings.replace(settings.clone()).is_none();
    telemetry.say(if first {
        Told::Head(Box::new(Head {
            version: env!("CARGO_PKG_VERSION"),
            build: if cfg!(debug_assertions) {
                "debug"
            } else {
                "release"
            },
            system: format!("{} {}", std::env::consts::OS, std::env::consts::ARCH),
            card: card.map(|card| Card {
                name: card.name.clone(),
                backend: card.backend.to_string(),
                driver: format!("{} {}", card.driver, card.driver_info)
                    .trim()
                    .to_string(),
            }),
            headset: set_to.headset.is_some(),
            vr_trade: trades.map(|trades| trades.to_string()),
            settings,
        }))
    } else {
        Told::Settings(telemetry.at(Instant::now()), settings)
    });
}

fn said_of(graphics: &Graphics) -> record::Graphics {
    let [ambient_occlusion, anti_aliasing, shadows] = graphics.names();
    record::Graphics {
        ambient_occlusion,
        anti_aliasing,
        shadows,
        depth_of_field: graphics.depth_of_field,
        bloom: graphics.bloom,
        contact_shadows: graphics.contact_shadows,
        still_pieces: graphics.still_pieces,
    }
}

/// What the passes of a frame took, as it comes back. All of it is put into Bevy's store at once, with one
/// and the same time; a pass that was drawn more than once (for each eye, for each lamp) is there as often.
fn collect(mut telemetry: ResMut<Telemetry>, store: Res<DiagnosticsStore>) {
    let Some(number) = store.get_measurement(&NUMBER_PATH) else {
        return;
    };
    if telemetry.read.replace(number.time) == Some(number.time) {
        return;
    }
    let mut passes: HashMap<&str, Pass> = HashMap::new();
    for diagnostic in store.iter() {
        let Some((name, on)) = pass_of(diagnostic.path().as_str()) else {
            continue;
        };
        if diagnostic
            .measurement()
            .is_none_or(|m| m.time != number.time)
        {
            continue;
        }
        let took = (diagnostic.measurements())
            .filter(|m| m.time == number.time)
            .map(|m| m.value)
            .sum();
        let pass = passes.entry(name).or_default();
        match on {
            On::Cpu => pass.cpu = Some(took),
            On::Gpu => pass.gpu = Some(took),
        }
    }
    let passes = (passes.into_iter())
        .map(|(name, pass)| (name.to_string(), pass))
        .collect();
    telemetry.say(Told::Passes(number.value as u32, passes));
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum On {
    Cpu,
    Gpu,
}

/// The pass a measurement of the drawing is of, and what it was measured on, if it is of one's time.
fn pass_of(path: &str) -> Option<(&str, On)> {
    let (name, field) = path.strip_prefix("render/")?.rsplit_once('/')?;
    match field {
        "elapsed_cpu" => Some((name, On::Cpu)),
        "elapsed_gpu" => Some((name, On::Gpu)),
        _ => None,
    }
}

/// Where the frame's number is read from as it is recorded.
#[derive(Resource)]
struct Stamp(Buffer);

fn make_stamp(mut commands: Commands, device: Res<RenderDevice>) {
    commands.insert_resource(Stamp(device.create_buffer(&BufferDescriptor {
        label: Some("telemetry_frame"),
        size: size_of::<u32>() as u64,
        usage: BufferUsages::COPY_DST | BufferUsages::COPY_SRC,
        mapped_at_creation: false,
    })));
}

fn extract_number(mut number: ResMut<Number>, of: Extract<Res<Number>>) {
    *number = **of;
}

fn stamp(
    number: Res<Number>,
    stamp: Res<Stamp>,
    queue: Res<RenderQueue>,
    mut context: RenderContext,
) {
    if let Some(recorder) = context.diagnostic_recorder() {
        queue.write_buffer(&stamp.0, 0, &number.0.to_le_bytes());
        recorder.record_u32(context.command_encoder(), &stamp.0.slice(..), NUMBER);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::diagnostic::{Diagnostic, DiagnosticMeasurement, DiagnosticsPlugin};
    use serde_json::Value;

    /// A file of this test's own, and what a client that runs as `run` says writes to it.
    fn written(name: &str, run: impl FnOnce(&mut App)) -> Vec<Value> {
        let path = std::env::temp_dir().join(format!(
            "bingle-3d-telemetry-{name}-{}.jsonl",
            std::process::id()
        ));
        let writer = Writer::start(&path).unwrap();
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, DiagnosticsPlugin, writer.plugin()))
            .insert_resource(FrameTime(Some(Duration::from_millis(20))));
        run(&mut app);
        drop(app);
        writer.finish();
        let text = std::fs::read_to_string(&path).unwrap();
        std::fs::remove_file(&path).unwrap();
        text.lines()
            .map(|l| serde_json::from_str(l).unwrap())
            .collect()
    }

    fn frames(lines: &[Value]) -> Vec<&Value> {
        lines.iter().filter(|l| l["kind"] == "frame").collect()
    }

    /// As Bevy puts what came back into its store.
    fn measured(app: &mut App, number: u32, passes: &[(&'static str, f64)]) {
        let time = Instant::now();
        let mut store = app.world_mut().resource_mut::<DiagnosticsStore>();
        let number = (NUMBER_PATH.as_str().to_string(), f64::from(number));
        let passes = passes.iter().map(|(p, v)| (format!("render/{p}"), *v));
        for (path, value) in std::iter::once(number).chain(passes) {
            let path = DiagnosticPath::new(path);
            if store.get(&path).is_none() {
                store.add(Diagnostic::new(path.clone()));
            }
            let diagnostic = store.get_mut(&path).unwrap();
            diagnostic.add_measurement(DiagnosticMeasurement { time, value });
        }
    }

    #[test]
    fn a_frame_made_slow_is_a_spike_by_its_own_number() {
        #[derive(Resource)]
        struct Slow(u32);
        fn dawdle(slow: Res<Slow>, count: Res<FrameCount>) {
            if count.0 == slow.0 {
                thread::sleep(Duration::from_millis(120));
            }
        }
        let lines = written("slow", |app| {
            app.insert_resource(Slow(7)).add_systems(Update, dawdle);
            for _ in 0..12 {
                app.update();
            }
        });
        assert_eq!(lines[0]["kind"], "head");
        assert_eq!(lines[0]["settings"]["max_fps"], 50);
        let numbers: Vec<_> = (frames(&lines).iter())
            .map(|l| l["frame"].as_u64().unwrap())
            .collect();
        // The last is still under way as the client ends.
        assert_eq!(numbers, (0..11).collect::<Vec<_>>());
        let slow = frames(&lines)[7];
        assert!(slow["took"].as_f64().unwrap() >= 120.0, "{slow}");
        assert!(slow["game"].as_f64().unwrap() >= 120.0, "{slow}");
        assert_eq!(slow["had"], 20.0);
        assert_eq!(slow["over"], true);
        let summary = lines.last().unwrap();
        assert_eq!(summary["kind"], "summary");
        assert_eq!(summary["spikes"][0]["frame"], 7);
        assert_eq!(summary["spikes"][0]["longer"][0]["what"], "game");
    }

    #[test]
    fn what_comes_back_goes_to_the_frame_it_is_of() {
        let lines = written("passes", |app| {
            for _ in 0..4 {
                app.update();
            }
            // Two eyes, and a count that is no time.
            let passes = [
                ("bloom/elapsed_gpu", 1.0),
                ("bloom/elapsed_gpu", 1.5),
                ("bloom/elapsed_cpu", 0.25),
                ("bloom/fragment_shader_invocations", 9000.0),
            ];
            measured(app, 1, &passes);
            app.update();
            // Nothing new came with these.
            app.update();
            app.update();
            measured(app, 3, &[("bloom/elapsed_gpu", 4.0)]);
            app.update();
        });
        let passes: Vec<_> = frames(&lines).iter().map(|l| l.get("passes")).collect();
        assert_eq!(
            passes[1],
            Some(&serde_json::json!({ "bloom": { "cpu": 0.25, "gpu": 2.5 } }))
        );
        assert_eq!(
            passes[3],
            Some(&serde_json::json!({ "bloom": { "gpu": 4.0 } }))
        );
        let others = (0..passes.len()).filter(|n| ![1, 3].contains(n));
        assert!(others.into_iter().all(|n| passes[n].is_none()));
    }

    #[test]
    fn a_change_of_the_settings_is_a_line_of_its_own() {
        let lines = written("settings", |app| {
            app.insert_resource(Graphics::default());
            app.update();
            app.update();
            app.world_mut().resource_mut::<Graphics>().bloom = false;
            app.update();
            app.update();
        });
        assert_eq!(lines[0]["settings"]["graphics"]["bloom"], true);
        let changed: Vec<_> = lines.iter().filter(|l| l["kind"] == "settings").collect();
        assert_eq!(changed.len(), 1);
        assert_eq!(changed[0]["graphics"]["bloom"], false);
    }

    #[test]
    fn a_headsets_frame_has_its_displays_time_and_what_it_missed() {
        let lines = written("headset", |app| {
            for at in [100, 111, 144, 155] {
                let period = 11;
                app.world_mut().resource_mut::<Display>().0 = Some(Shown {
                    at: at * 1_000_000,
                    period: period * 1_000_000,
                });
                app.update();
            }
            // The headset is put down.
            app.update();
            app.update();
        });
        let said =
            |key: &str| -> Vec<Value> { frames(&lines).iter().map(|l| l[key].clone()).collect() };
        assert_eq!(
            said("missed"),
            [0.into(), 2.into(), 0.into(), Value::Null, Value::Null]
        );
        assert_eq!(said("had"), [11.0, 11.0, 11.0, 11.0, 20.0]);
        assert_eq!(lines.last().unwrap()["missed"], 2);
    }

    #[test]
    fn a_picture_shown_a_little_early_or_late_is_not_missed() {
        let shown = |at| Shown { at, period: 11_111 };
        for (at, went_by) in [
            (0, 0),
            (10_000, 0),
            (11_111, 0),
            (13_000, 0),
            (22_000, 1),
            (55_555, 4),
        ] {
            assert_eq!(missed(shown(0), shown(at)), Some(went_by), "{at}");
        }
        assert_eq!(missed(shown(50_000), shown(0)), Some(0));
        let none = Shown { at: 5, period: 0 };
        assert_eq!(missed(none, none), None);
    }

    #[test]
    fn the_times_of_passes_are_told_from_all_else() {
        assert_eq!(pass_of("render/taa/elapsed_cpu"), Some(("taa", On::Cpu)));
        assert_eq!(pass_of("render/a/b/elapsed_gpu"), Some(("a/b", On::Gpu)));
        assert_eq!(pass_of("render/taa/clipper_invocations"), None);
        assert_eq!(pass_of(NUMBER_PATH.as_str()), None);
        assert_eq!(pass_of("frame_wall_time"), None);
    }

    #[test]
    fn the_program_and_the_cores_are_sampled() {
        let mut machine = Machine::new();
        let sample = machine.sample(1.5).unwrap();
        assert_eq!(sample.at, 1.5);
        assert!(sample.memory > 1.0, "{sample:?}");
        assert!(!sample.cores.is_empty());
    }

    #[test]
    fn a_file_that_cannot_be_made_is_said_at_once() {
        let nowhere = std::env::temp_dir().join("bingle-3d-no-such-folder/x/telemetry.jsonl");
        assert!(Writer::start(&nowhere).is_err());
    }
}
