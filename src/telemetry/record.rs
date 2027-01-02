//! What a telemetry file says: its lines, in the order they are written, and the summary it ends with.
//! No Bevy in it, and no clock: what there is to say comes with its times.
//!
//! **Nothing in the file says who plays, where or what**: there is no name, address, room code, chat or key
//! among its lines, so that it can be attached to an issue. Whatever is added to them keeps to that.

use std::collections::{BTreeMap, VecDeque};
use std::io::{self, Write};

use serde::{Serialize, Serializer};

/// Raised when a reader of the file has to read it otherwise.
const FORMAT: u32 = 1;

/// The times of a frame's passes come back some frames after it. One whose times are not here after so many
/// is written without them.
const WAITS: usize = 120;

/// A frame is a spike from so many times the median on.
const SPIKE: f64 = 1.5;
/// The most spikes the summary names.
const SPIKES: usize = 20;
/// A pass took longer than usual from so many times its median on, and by so many milliseconds.
const LONGER: f64 = 1.5;
const LONGER_BY: f64 = 0.2;

/// The game's own work in a frame, as the summary names it among the passes.
const GAME: &str = "game";

/// To a thousandth: microseconds, or milliseconds since the start.
fn rounded(value: f64) -> f64 {
    (value * 1000.0).round() / 1000.0
}

fn round<S: Serializer>(value: &f64, to: S) -> Result<S::Ok, S::Error> {
    to.serialize_f64(rounded(*value))
}

fn round_some<S: Serializer>(value: &Option<f64>, to: S) -> Result<S::Ok, S::Error> {
    value.map(rounded).serialize(to)
}

/// What was measured, and on what.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Head {
    pub version: &'static str,
    /// `release` or `debug`: a debug build is slower.
    pub build: &'static str,
    pub system: String,
    /// The graphics card, what it is spoken to with, and its driver.
    pub card: Option<Card>,
    pub headset: bool,
    /// What the headset's picture gives up for speed, as `--vr-trade` has it.
    pub vr_trade: Option<String>,
    pub settings: Settings,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Card {
    pub name: String,
    pub backend: String,
    pub driver: String,
}

/// What may change while the client runs.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Settings {
    /// Its width and height in pixels: the window's, or each eye's.
    pub picture: Option<[u32; 2]>,
    /// The window's limit, in frames a second; 0 is none.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max_fps: Option<u32>,
    /// The page *Graphics* of the settings, which a headset's picture does not go by.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub graphics: Option<Graphics>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Graphics {
    pub ambient_occlusion: &'static str,
    pub anti_aliasing: &'static str,
    pub shadows: &'static str,
    pub depth_of_field: bool,
    pub bloom: bool,
    pub contact_shadows: bool,
    pub still_pieces: bool,
}

/// A frame, as the game's thread saw it. Every time but `at` is in milliseconds.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Frame {
    pub number: u32,
    /// When it began, in seconds since the client started.
    pub at: f64,
    /// From its start to the next one's: with what was waited for.
    pub took: f64,
    /// What it had: none where nothing limits the window.
    pub had: Option<f64>,
    /// The game's own work in it, before the wait for the next.
    pub game: f64,
    /// How many of its display's pictures a headset went without because of it.
    pub missed: Option<u32>,
    /// A loading screen stood over it.
    pub loading: bool,
}

impl Frame {
    /// Whether it went over its time. The wait for the next frame ends a little early or late, so it is over
    /// from a tenth more on.
    pub fn over(&self) -> Option<bool> {
        self.had.map(|had| self.took > had * 1.1)
    }
}

/// How long a pass of the drawing took, in milliseconds: on the processor, which says what is to be drawn, and
/// on the graphics card, which draws it.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize)]
pub struct Pass {
    #[serde(serialize_with = "round_some", skip_serializing_if = "Option::is_none")]
    pub cpu: Option<f64>,
    #[serde(serialize_with = "round_some", skip_serializing_if = "Option::is_none")]
    pub gpu: Option<f64>,
}

pub type Passes = BTreeMap<String, Pass>;

/// The program and the processor at a moment.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Sample {
    #[serde(serialize_with = "round")]
    pub at: f64,
    /// What the program has of the memory, in MiB.
    #[serde(serialize_with = "round")]
    pub memory: f64,
    /// The program's use of the processor, in percent of one core: 250 is two and a half of them.
    #[serde(serialize_with = "round")]
    pub program: f64,
    /// How busy each core is, with all that runs, in percent.
    pub cores: Vec<u32>,
}

#[derive(Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
enum Line<'a> {
    Head {
        format: u32,
        #[serde(flatten)]
        head: &'a Head,
    },
    Settings {
        #[serde(serialize_with = "round")]
        at: f64,
        #[serde(flatten)]
        settings: &'a Settings,
    },
    Frame {
        frame: u32,
        #[serde(serialize_with = "round")]
        at: f64,
        #[serde(serialize_with = "round")]
        took: f64,
        #[serde(serialize_with = "round_some", skip_serializing_if = "Option::is_none")]
        had: Option<f64>,
        #[serde(skip_serializing_if = "Option::is_none")]
        over: Option<bool>,
        #[serde(skip_serializing_if = "Option::is_none")]
        missed: Option<u32>,
        #[serde(skip_serializing_if = "std::ops::Not::not")]
        loading: bool,
        #[serde(serialize_with = "round")]
        game: f64,
        #[serde(skip_serializing_if = "Option::is_none")]
        passes: Option<&'a Passes>,
    },
    Second(&'a Sample),
    Summary(&'a Summary),
}

/// What the file ends with. Frames a loading screen stood over are only counted.
#[derive(Debug, Clone, PartialEq, Default, Serialize)]
pub struct Summary {
    pub frames: usize,
    pub loading: usize,
    /// Frames the times of whose passes never came.
    pub without_passes: usize,
    #[serde(serialize_with = "round_some")]
    pub median: Option<f64>,
    /// The slowest hundredth of the frames took this long or longer.
    #[serde(serialize_with = "round_some")]
    pub slowest_1_percent: Option<f64>,
    /// How many went over their time; none where nothing limited them.
    pub over: Option<usize>,
    /// How many of its display's pictures a headset went without.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub missed: Option<u32>,
    /// The median of the game's own work, and of each pass.
    #[serde(serialize_with = "round_some")]
    pub game: Option<f64>,
    pub passes: Passes,
    /// The worst first.
    pub spikes: Vec<Spike>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Spike {
    pub frame: u32,
    #[serde(serialize_with = "round")]
    pub at: f64,
    #[serde(serialize_with = "round")]
    pub took: f64,
    /// What took longer in it than it usually does, what it lost most by first. With nothing here, it waited
    /// for something that is not measured.
    pub longer: Vec<Longer>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Longer {
    pub what: String,
    /// `cpu` or `gpu`.
    pub on: &'static str,
    #[serde(serialize_with = "round")]
    pub took: f64,
    #[serde(serialize_with = "round")]
    pub usual: f64,
}

/// How often each length of time was seen, in steps of a fiftieth: a median as near as that, in as little room
/// however long the client runs.
#[derive(Debug, Clone, Default)]
struct Times {
    seen: BTreeMap<i32, u32>,
    count: u32,
}

const STEP: f64 = 1.02;

impl Times {
    fn add(&mut self, ms: f64) {
        let step = (ms.max(0.0001).ln() / STEP.ln()).round() as i32;
        *self.seen.entry(step).or_default() += 1;
        self.count += 1;
    }

    fn median(&self) -> Option<f64> {
        let mut before = 0;
        self.seen.iter().find_map(|(step, n)| {
            before += n;
            (before * 2 >= self.count).then(|| STEP.powi(*step))
        })
    }
}

#[derive(Debug, Default)]
struct PassTimes {
    cpu: Times,
    gpu: Times,
}

/// What the summary is made from, as the frames go by.
#[derive(Debug, Default)]
struct Tally {
    took: Vec<f32>,
    loading: usize,
    without_passes: usize,
    over: Option<usize>,
    missed: Option<u32>,
    game: Times,
    passes: BTreeMap<String, PassTimes>,
    /// The slowest frames, the slowest first.
    slowest: Vec<(Frame, Passes)>,
}

impl Tally {
    fn add(&mut self, frame: Frame, passes: Option<Passes>) {
        if frame.loading {
            self.loading += 1;
            return;
        }
        self.took.push(frame.took as f32);
        if let Some(over) = frame.over() {
            *self.over.get_or_insert_default() += usize::from(over);
        }
        if let Some(missed) = frame.missed {
            *self.missed.get_or_insert_default() += missed;
        }
        self.game.add(frame.game);
        self.without_passes += usize::from(passes.is_none());
        let passes = passes.unwrap_or_default();
        for (name, pass) in &passes {
            if !self.passes.contains_key(name) {
                self.passes.insert(name.clone(), PassTimes::default());
            }
            let times = self.passes.get_mut(name).expect("it was just put there");
            pass.cpu.inspect(|ms| times.cpu.add(*ms));
            pass.gpu.inspect(|ms| times.gpu.add(*ms));
        }
        let place = self.slowest.partition_point(|(f, _)| f.took >= frame.took);
        if place < SPIKES {
            self.slowest.insert(place, (frame, passes));
            self.slowest.truncate(SPIKES);
        }
    }

    fn summary(mut self) -> Summary {
        self.took.sort_by(f32::total_cmp);
        let frames = self.took.len();
        let at = |place: usize| self.took.get(place).map(|ms| f64::from(*ms));
        let median = at(frames / 2);
        let slowest_1_percent = at(frames - frames.div_ceil(100));
        let game = self.game.median();
        let passes: Passes = (self.passes.iter())
            .map(|(name, times)| {
                let [cpu, gpu] = [times.cpu.median(), times.gpu.median()];
                (name.clone(), Pass { cpu, gpu })
            })
            .collect();
        let spikes = (self.slowest.iter())
            .filter(|(frame, _)| median.is_some_and(|m| frame.took > m * SPIKE))
            .map(|(frame, its)| Spike {
                frame: frame.number,
                at: frame.at,
                took: frame.took,
                longer: longer(frame, its, game, &passes),
            })
            .collect();
        Summary {
            frames,
            loading: self.loading,
            without_passes: self.without_passes,
            median,
            slowest_1_percent,
            over: self.over,
            missed: self.missed,
            game,
            passes,
            spikes,
        }
    }
}

/// What of a frame took longer than it usually does.
fn longer(frame: &Frame, its: &Passes, game: Option<f64>, usual: &Passes) -> Vec<Longer> {
    let game = (GAME, "cpu", Some(frame.game), game);
    let passes = its.iter().flat_map(|(name, pass)| {
        let usual = usual.get(name).copied().unwrap_or_default();
        let name = name.as_str();
        [
            (name, "cpu", pass.cpu, usual.cpu),
            (name, "gpu", pass.gpu, usual.gpu),
        ]
    });
    let mut longer: Vec<Longer> = std::iter::once(game)
        .chain(passes)
        .filter_map(|(what, on, took, usual)| {
            let (took, usual) = (took?, usual?);
            (took > usual * LONGER && took > usual + LONGER_BY).then(|| Longer {
                what: what.into(),
                on,
                took,
                usual,
            })
        })
        .collect();
    longer.sort_by(|a, b| (b.took - b.usual).total_cmp(&(a.took - a.usual)));
    longer
}

/// The file, as it is written.
pub struct Record<W: Write> {
    out: W,
    /// Frames the times of whose passes are not here yet, or that come after one of them.
    waiting: VecDeque<(Frame, Option<Passes>)>,
    tally: Tally,
}

impl<W: Write> Record<W> {
    pub fn new(out: W, head: &Head) -> io::Result<Self> {
        let mut record = Record {
            out,
            waiting: VecDeque::new(),
            tally: Tally::default(),
        };
        record.line(&Line::Head {
            format: FORMAT,
            head,
        })?;
        Ok(record)
    }

    fn line(&mut self, line: &Line) -> io::Result<()> {
        serde_json::to_writer(&mut self.out, line)?;
        self.out.write_all(b"\n")
    }

    pub fn settings(&mut self, at: f64, settings: &Settings) -> io::Result<()> {
        self.line(&Line::Settings { at, settings })
    }

    pub fn sample(&mut self, sample: &Sample) -> io::Result<()> {
        self.line(&Line::Second(sample))?;
        self.out.flush()
    }

    pub fn frame(&mut self, frame: Frame) -> io::Result<()> {
        self.waiting.push_back((frame, None));
        if self.waiting.len() > WAITS {
            self.write_first()?;
        }
        Ok(())
    }

    /// The times of the passes of a frame that was told before. What is known of an earlier frame by now is all
    /// that will be.
    pub fn passes(&mut self, number: u32, passes: Passes) -> io::Result<()> {
        let Some(place) = self.waiting.iter().position(|(f, _)| f.number == number) else {
            return Ok(());
        };
        self.waiting[place].1 = Some(passes);
        for _ in 0..=place {
            self.write_first()?;
        }
        Ok(())
    }

    fn write_first(&mut self) -> io::Result<()> {
        let Some((frame, passes)) = self.waiting.pop_front() else {
            return Ok(());
        };
        self.line(&Line::Frame {
            frame: frame.number,
            at: frame.at,
            took: frame.took,
            had: frame.had,
            over: frame.over(),
            missed: frame.missed,
            loading: frame.loading,
            game: frame.game,
            passes: passes.as_ref(),
        })?;
        self.tally.add(frame, passes);
        Ok(())
    }

    /// Writes what is left and the summary.
    pub fn finish(mut self) -> io::Result<Summary> {
        while !self.waiting.is_empty() {
            self.write_first()?;
        }
        let summary = std::mem::take(&mut self.tally).summary();
        self.line(&Line::Summary(&summary))?;
        self.out.flush()?;
        Ok(summary)
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use serde_json::{Value, json};

    pub fn head() -> Head {
        Head {
            version: "1.2.3",
            build: "debug",
            system: "linux x86_64".into(),
            card: Some(Card {
                name: "A card".into(),
                backend: "Vulkan".into(),
                driver: "its driver 1.0".into(),
            }),
            headset: false,
            vr_trade: None,
            settings: Settings {
                picture: Some([1280, 720]),
                max_fps: Some(60),
                graphics: None,
            },
        }
    }

    fn frame(number: u32, took: f64) -> Frame {
        Frame {
            number,
            at: f64::from(number) / 60.0,
            took,
            had: Some(1000.0 / 60.0),
            game: 2.0,
            ..Frame::default()
        }
    }

    fn pass(name: &str, cpu: f64, gpu: f64) -> Passes {
        let pass = Pass {
            cpu: Some(cpu),
            gpu: Some(gpu),
        };
        Passes::from([(name.to_string(), pass)])
    }

    /// What `write` has the file say, a line each.
    fn lines(write: impl FnOnce(&mut Record<&mut Vec<u8>>)) -> Vec<Value> {
        let mut out = Vec::new();
        let mut record = Record::new(&mut out, &head()).unwrap();
        write(&mut record);
        record.finish().unwrap();
        let text = String::from_utf8(out).unwrap();
        text.lines()
            .map(|l| serde_json::from_str(l).unwrap())
            .collect()
    }

    fn of_kind<'a>(lines: &'a [Value], kind: &str) -> Vec<&'a Value> {
        lines.iter().filter(|l| l["kind"] == kind).collect()
    }

    #[test]
    fn it_begins_with_what_was_measured_and_ends_with_a_summary() {
        let lines = lines(|_| {});
        assert_eq!(lines.len(), 2);
        assert_eq!(
            lines[0],
            json!({
                "kind": "head", "format": 1, "version": "1.2.3", "build": "debug", "system": "linux x86_64",
                "card": { "name": "A card", "backend": "Vulkan", "driver": "its driver 1.0" },
                "headset": false, "vr_trade": null,
                "settings": { "picture": [1280, 720], "max_fps": 60 },
            })
        );
        assert_eq!(lines[1]["kind"], "summary");
        assert_eq!(lines[1]["frames"], 0);
        assert_eq!(lines[1]["median"], Value::Null);
    }

    #[test]
    fn a_frames_line_has_the_times_of_its_own_passes() {
        let lines = lines(|r| {
            for n in 1..=3 {
                r.frame(frame(n, 16.66666)).unwrap();
            }
            // They come some frames later; those of the first never did.
            r.passes(2, pass("bloom", 0.12345, 0.5)).unwrap();
            r.passes(3, pass("bloom", 0.1, 0.75)).unwrap();
            // Nor are they another frame's.
            r.passes(2, pass("bloom", 9.0, 9.0)).unwrap();
            r.passes(77, pass("bloom", 9.0, 9.0)).unwrap();
        });
        let frames = of_kind(&lines, "frame");
        assert_eq!(frames.len(), 3);
        assert_eq!(
            *frames[1],
            json!({
                "kind": "frame", "frame": 2, "at": 0.033, "took": 16.667, "had": 16.667, "over": false,
                "game": 2.0, "passes": { "bloom": { "cpu": 0.123, "gpu": 0.5 } },
            })
        );
        assert_eq!(frames[0].get("passes"), None);
        assert_eq!(frames[2]["passes"]["bloom"]["gpu"], 0.75);
        assert_eq!(lines.last().unwrap()["without_passes"], 1);
    }

    #[test]
    fn a_frame_does_not_wait_for_its_passes_for_ever() {
        let mut out = Vec::new();
        let mut record = Record::new(&mut out, &head()).unwrap();
        for n in 0..WAITS as u32 + 5 {
            record.frame(frame(n, 16.0)).unwrap();
        }
        assert_eq!(record.waiting.len(), WAITS);
        assert_eq!(record.tally.without_passes, 5);
    }

    #[test]
    fn a_slow_frame_is_a_spike_with_what_took_longer_in_it() {
        let lines = lines(|r| {
            for n in 1..=200 {
                let mut f = frame(n, 16.7);
                let mut passes = pass("shadows", 0.1, 3.0);
                passes.extend(pass("bloom", 0.1, 0.5));
                match n {
                    50 => {
                        f.took = 50.0;
                        passes.extend(pass("shadows", 0.25, 30.0));
                    }
                    120 => {
                        f.took = 80.0;
                        f.game = 60.0;
                        passes.extend(pass("bloom", 0.1, 1.0));
                    }
                    // Something else took the time.
                    121 => f.took = 40.0,
                    _ => {}
                }
                r.frame(f).unwrap();
                r.passes(n, passes).unwrap();
            }
        });
        let summary = lines.last().unwrap();
        assert_eq!(summary["frames"], 200);
        assert_eq!(summary["median"], 16.7);
        assert_eq!(summary["slowest_1_percent"], 50.0);
        assert_eq!(summary["over"], 3);
        let spikes = summary["spikes"].as_array().unwrap();
        let numbers: Vec<_> = spikes.iter().map(|s| s["frame"].clone()).collect();
        assert_eq!(numbers, [120, 50, 121]);
        let longer = |n: usize| -> Vec<(String, String)> {
            let all = spikes[n]["longer"].as_array().unwrap();
            let said = |l: &Value, key: &str| l[key].as_str().unwrap().to_string();
            all.iter()
                .map(|l| (said(l, "what"), said(l, "on")))
                .collect()
        };
        let said = |all: &[(&str, &str)]| -> Vec<(String, String)> {
            all.iter()
                .map(|(a, b)| (a.to_string(), b.to_string()))
                .collect()
        };
        assert_eq!(longer(0), said(&[("game", "cpu"), ("bloom", "gpu")]));
        // A pass that is always next to nothing is not why, though it took twice as long.
        assert_eq!(longer(1), said(&[("shadows", "gpu")]));
        assert_eq!(longer(2), said(&[]));
        let usual = spikes[1]["longer"][0]["usual"].as_f64().unwrap();
        assert!((usual - 3.0).abs() < 0.06, "{usual}");
    }

    #[test]
    fn what_a_loading_screen_covers_is_only_counted() {
        let lines = lines(|r| {
            for n in 1..=10 {
                let mut f = frame(n, if n <= 4 { 300.0 } else { 16.7 });
                f.loading = n <= 4;
                r.frame(f).unwrap();
            }
        });
        assert_eq!(of_kind(&lines, "frame")[0]["loading"], true);
        let summary = lines.last().unwrap();
        assert_eq!(summary["loading"], 4);
        assert_eq!(summary["frames"], 6);
        assert_eq!(summary["over"], 0);
        assert_eq!(summary["spikes"], json!([]));
    }

    #[test]
    fn with_no_limit_nothing_is_over_and_a_headset_says_what_it_missed() {
        let unlimited = lines(|r| {
            r.frame(Frame {
                had: None,
                ..frame(1, 400.0)
            })
            .unwrap();
        });
        assert_eq!(unlimited[1].get("over"), None);
        assert_eq!(unlimited[2]["over"], Value::Null);
        assert_eq!(unlimited[2].get("missed"), None);

        let headset = lines(|r| {
            for (n, missed) in [(1, 0), (2, 2), (3, 1)] {
                r.frame(Frame {
                    missed: Some(missed),
                    ..frame(n, 11.1)
                })
                .unwrap();
            }
        });
        assert_eq!(headset[2]["missed"], 2);
        assert_eq!(headset[4]["missed"], 3);
    }

    #[test]
    fn a_median_is_near_enough_and_takes_no_more_room_with_time() {
        let mut times = Times::default();
        assert_eq!(times.median(), None);
        for n in 0..10_001 {
            times.add(2.0 + f64::from(n % 101) / 100.0);
        }
        let median = times.median().unwrap();
        assert!((median - 2.5).abs() < 0.05, "{median}");
        assert!(times.seen.len() < 30);
        times.add(0.0);
    }

    #[test]
    fn only_the_slowest_frames_are_kept() {
        let mut tally = Tally::default();
        for n in 0..1000u32 {
            tally.add(frame(n, f64::from(n * 7 % 1000)), None);
        }
        let took: Vec<_> = tally.slowest.iter().map(|(f, _)| f.took as u32).collect();
        assert_eq!(took, (1000 - SPIKES as u32..1000).rev().collect::<Vec<_>>());
    }
}
