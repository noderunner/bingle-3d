//! A place's ambience: a quiet loop of where the table stands (an environment's `ambience`),
//! played under the game's own sounds for as long as the table stands there, faded in as it
//! comes and out as another place takes its place (a crossfade, over [`FADE`]). How loud is the
//! player's: *Ambience* in *Settings* (`off`, `quiet` or `on`; `ambience` in `config.toml`,
//! quiet when there is none). With `--no-audio-devices` nothing is played. Nothing here names a
//! place or a game: what a place sounds like is its file's.
//!
//! The loops are made by the asset pipeline from recordings (`assets-src/sounds/ambience.py`),
//! each a seamless loop well under the effects in level. [`Level`] and [`step`] have no Bevy in
//! them.

use bevy::audio::{AudioSink, AudioSinkPlayback, Volume};
use bevy::prelude::*;

use crate::assets;
use crate::environment::{Chosen, Environments};

/// How loud a place's ambience is played: the player's choice.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Level {
    Off,
    #[default]
    Quiet,
    On,
}

impl Level {
    const ALL: [Level; 3] = [Level::Off, Level::Quiet, Level::On];

    /// The word `config.toml` keeps it by.
    pub fn word(self) -> &'static str {
        match self {
            Level::Off => "off",
            Level::Quiet => "quiet",
            Level::On => "on",
        }
    }

    /// The level `config.toml` names, or the default for none or a word it does not know.
    pub fn from_word(word: Option<&str>) -> Self {
        Level::ALL
            .into_iter()
            .find(|l| Some(l.word()) == word)
            .unwrap_or_default()
    }

    /// What *Settings* calls it.
    pub fn label(self) -> &'static str {
        match self {
            Level::Off => "Off",
            Level::Quiet => "Quiet",
            Level::On => "On",
        }
    }

    /// The next one, as *Settings* goes round them.
    pub fn next(self) -> Self {
        match self {
            Level::Off => Level::Quiet,
            Level::Quiet => Level::On,
            Level::On => Level::Off,
        }
    }

    /// How loud a loop is played against its file: *Quiet* half as loud (6 dB under).
    pub fn gain(self) -> f32 {
        match self {
            Level::Off => 0.0,
            Level::Quiet => 0.5,
            Level::On => 1.0,
        }
    }
}

/// The player's level, read from `config.toml` before the first frame (`net`).
#[derive(Resource, Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Ambience(pub Level);

/// How long a loop takes to come up from nothing to full, or to go from full to nothing, in
/// seconds: a change of place is a slow crossfade, not a cut.
pub const FADE: f32 = 2.5;

/// A loop playing, or going: its file, how loud it is now (against its file), and whether it
/// is on its way out.
#[derive(Component, Debug, Clone, PartialEq)]
pub struct Loop {
    pub file: String,
    pub gain: f32,
    pub going: bool,
}

/// Each loop `dt` seconds on, as the place has `wanted` (none: no sound, or *Off*): the one of
/// that file comes up to `gain` (back, if it was going), any other goes down towards nothing,
/// a full level's change in [`FADE`]. True when `wanted` has no loop yet and one is to be
/// started (at nothing, to come up). The place's music goes by it too (`music.rs`).
pub fn step(loops: &mut [Loop], wanted: Option<&str>, gain: f32, dt: f32) -> bool {
    let mut have = false;
    for l in loops.iter_mut() {
        // At most one of a file comes back: another of it stays on its way out.
        l.going = have || wanted != Some(l.file.as_str());
        have |= !l.going;
        let target = if l.going { 0.0 } else { gain };
        let change = dt / FADE;
        l.gain = if l.gain < target {
            (l.gain + change).min(target)
        } else {
            (l.gain - change).max(target)
        };
    }
    wanted.is_some() && !have
}

pub struct AmbiencePlugin {
    /// Whether anything is played (not with `--no-audio-devices`).
    pub on: bool,
}

impl Plugin for AmbiencePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Ambience>();
        if self.on {
            app.add_systems(Update, follow);
        }
    }
}

/// Plays the ambience of the place chosen, while it is seen (`front.rs`), at the player's level,
/// crossfading as either changes, and takes away a loop once it has gone.
#[allow(clippy::too_many_arguments)]
fn follow(
    mut commands: Commands,
    chosen: Res<Chosen>,
    all: Res<Environments>,
    level: Res<Ambience>,
    front: Option<Res<crate::front::Front>>,
    server: Res<AssetServer>,
    time: Res<Time>,
    mut playing: Query<(Entity, &mut Loop, Option<&mut AudioSink>)>,
) {
    let wanted = all
        .chosen(&chosen)
        .and_then(|e| e.ambience.as_deref())
        .filter(|_| level.0 != Level::Off && front.is_none_or(|f| !f.shown));
    let mut loops: Vec<Loop> = playing.iter().map(|(_, l, _)| l.clone()).collect();
    let start = step(&mut loops, wanted, level.0.gain(), time.delta_secs());
    for ((entity, mut l, sink), now) in playing.iter_mut().zip(loops) {
        if let Some(mut sink) = sink
            && (sink.volume() != Volume::Linear(now.gain))
        {
            sink.set_volume(Volume::Linear(now.gain));
        }
        if now.going && now.gain <= 0.0 {
            commands.entity(entity).despawn();
        } else if *l != now {
            *l = now;
        }
    }
    if let Some(file) = wanted.filter(|_| start) {
        commands.spawn((
            Name::new(format!("Ambience {file}")),
            Loop {
                file: file.to_string(),
                gain: 0.0,
                going: false,
            },
            AudioPlayer::new(server.load(assets::path(file))),
            PlaybackSettings::LOOP.with_volume(Volume::Linear(0.0)),
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn playing(file: &str, gain: f32) -> Loop {
        Loop {
            file: file.into(),
            gain,
            going: false,
        }
    }

    #[test]
    fn the_level_is_kept_by_its_word_quiet_when_there_is_none_and_goes_round() {
        for level in Level::ALL {
            assert_eq!(Level::from_word(Some(level.word())), level);
            assert_ne!(level.next(), level);
        }
        assert_eq!(Level::from_word(None), Level::Quiet);
        assert_eq!(Level::from_word(Some("loud")), Level::Quiet);
        assert_eq!(Level::Off.next().next().next(), Level::Off);
        assert!(Level::Off.gain() < Level::Quiet.gain());
        assert!(Level::Quiet.gain() < Level::On.gain());
    }

    #[test]
    fn a_place_comes_up_slowly_and_another_crossfades_in_as_it_goes() {
        let level = Level::On.gain();
        // Nothing yet: the place's loop is started, at nothing.
        assert!(step(&mut [], Some("a.ogg"), level, 0.1));
        let mut loops = vec![playing("a.ogg", 0.0)];
        assert!(!step(&mut loops, Some("a.ogg"), level, FADE / 2.0));
        assert!((loops[0].gain - 0.5).abs() < 1e-6, "half way up");
        assert!(!step(&mut loops, Some("a.ogg"), level, FADE));
        assert_eq!(loops[0].gain, 1.0, "and no further");
        // Another place: its loop is started, and this one goes.
        assert!(step(&mut loops, Some("b.ogg"), level, 0.0));
        assert!(loops[0].going);
        loops.push(playing("b.ogg", 0.0));
        assert!(!step(&mut loops, Some("b.ogg"), level, FADE / 4.0));
        assert!(loops[0].going && loops[0].gain < 1.0);
        assert!(!loops[1].going && loops[1].gain > 0.0);
        // Back again before it has gone: it comes back, and nothing new is started.
        assert!(!step(&mut loops, Some("a.ogg"), level, 0.0));
        assert!(!loops[0].going && loops[1].going);
    }

    #[test]
    fn off_or_a_place_with_none_fades_out_and_quiet_is_half() {
        let mut loops = vec![playing("a.ogg", 1.0)];
        assert!(!step(&mut loops, None, Level::Quiet.gain(), FADE / 10.0));
        assert!(loops[0].going);
        assert!(!step(&mut loops, None, Level::Quiet.gain(), FADE));
        assert_eq!(loops[0].gain, 0.0);
        let mut loops = vec![playing("a.ogg", 1.0)];
        step(&mut loops, Some("a.ogg"), Level::Quiet.gain(), FADE);
        assert_eq!(loops[0].gain, 0.5);
        // Two of one file (one came back as another was going): one plays.
        let mut loops = vec![playing("a.ogg", 0.5), playing("a.ogg", 0.2)];
        assert!(!step(&mut loops, Some("a.ogg"), Level::On.gain(), 0.1));
        assert!(!loops[0].going && loops[1].going);
    }

    /// Each place's loop as the client plays it: long, mono, well under the effects, with no
    /// click where it starts again, and a place with none.
    #[test]
    fn every_ambience_loops_without_a_seam_well_under_the_effects() {
        use bevy::audio::{Decodable, Source};

        let mut heard = 0;
        for env in Environments::built_in().0 {
            let Some(file) = &env.ambience else {
                continue;
            };
            heard += 1;
            let source = AudioSource {
                bytes: assets::FILES
                    .iter()
                    .find(|(f, _)| f == file)
                    .map(|(_, bytes)| bytes.to_vec())
                    .expect("compiled in")
                    .into(),
            };
            let decoder = source.decoder();
            assert_eq!(decoder.channels().get(), 1, "{file}: mono");
            let rate = decoder.sample_rate().get() as usize;
            let samples: Vec<f32> = decoder.collect();
            let secs = samples.len() as f32 / rate as f32;
            assert!((20.0..90.0).contains(&secs), "{file}: {secs} s");
            let db = |x: f32| 20.0 * x.max(1e-9).log10();
            let peak = samples.iter().fold(0.0f32, |m, s| m.max(s.abs()));
            let rms = |s: &[f32]| (s.iter().map(|x| x * x).sum::<f32>() / s.len() as f32).sqrt();
            // The effects peak at -11 to -15 dBFS.
            assert!(db(peak) < -18.0, "{file}: peak {} dBFS", db(peak));
            let level = db(rms(&samples));
            assert!((-46.0..-30.0).contains(&level), "{file}: {level} dBFS RMS");
            // Where it ends it runs on into where it began: no step there larger than the
            // loop's own, and the same level either side.
            let mut steps: Vec<f32> = samples.windows(2).map(|w| (w[1] - w[0]).abs()).collect();
            steps.sort_by(f32::total_cmp);
            let usual = steps[steps.len() * 999 / 1000];
            let seam = (samples[0] - samples[samples.len() - 1]).abs();
            assert!(
                seam <= usual,
                "{file}: a step of {seam} at the seam, {usual} usually"
            );
            let edge = rate / 20;
            let (end, start) = (
                db(rms(&samples[samples.len() - edge..])),
                db(rms(&samples[..edge])),
            );
            assert!(
                (end - start).abs() < 6.0,
                "{file}: {end} dB, then {start} dB"
            );
        }
        assert!(heard >= 2, "the places that are somewhere have a sound");
        let plain = Environments::built_in();
        let room = plain.get(crate::environment::DEFAULT).unwrap();
        assert_eq!(room.ambience, None, "the plain table is quiet");
    }
}
