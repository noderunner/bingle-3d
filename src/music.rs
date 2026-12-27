//! A place's music: a piece an environment names (`music`), played over and over for as long as
//! the table stands there, faded in as the place comes and out as another takes its place, as its
//! ambience is (`ambience.rs`, whose [`step`] it goes by). *Settings* turns it off (`music` in
//! `config.toml`, on when there is none) and has a slider for how loud it is (`music_volume`, 0 to
//! 100, [`USUAL`] when there is none; `escape_menu/volume.rs`), which is heard at once, not faded.
//! With `--no-audio-devices` nothing is played. Nothing here names a place or a game.
//!
//! The pieces are composed and synthesised by the asset pipeline (`assets-src/sounds/music.py`),
//! each running on from its end into its start.
//!
//! **A piece is minutes long, so it is decoded as it is played** ([`Track`]). Bevy's own loop
//! (`PlaybackSettings::LOOP`) keeps every sample it has decoded, for good: some sixty megabytes
//! of four minutes in stereo.

use std::time::Duration;

use bevy::audio::{
    AddAudioSource, AudioSink, AudioSinkPlayback, ChannelCount, Decodable, Sample, SampleRate,
    Source, Volume,
};
use bevy::prelude::*;

use crate::ambience::{Loop, step};
use crate::assets;
use crate::environment::{Chosen, Environments};

/// Whether the place's music is played: the player's choice, read from `config.toml` before the
/// first frame (`net`).
#[derive(Resource, Debug, Clone, Copy, PartialEq, Eq)]
pub struct MusicOn(pub bool);

impl Default for MusicOn {
    fn default() -> Self {
        MusicOn(true)
    }
}

/// How loud it is when the player has not said: well under the game's own sounds.
pub const USUAL: u8 = 50;

/// How loud the place's music is, 0 to 100: the player's choice, as [`MusicOn`] is.
#[derive(Resource, Debug, Clone, Copy, PartialEq, Eq)]
pub struct MusicVolume(pub u8);

impl Default for MusicVolume {
    fn default() -> Self {
        MusicVolume(USUAL)
    }
}

impl MusicVolume {
    /// The volume `config.toml` has, whatever number stands there, or the usual one.
    pub fn kept(volume: Option<u32>) -> Self {
        volume.map_or_else(Self::default, |v| MusicVolume(v.min(100) as u8))
    }

    /// The one a slider from 0 to 100 stands at.
    pub fn at(value: f32) -> Self {
        MusicVolume(value.round().clamp(0.0, 100.0) as u8)
    }

    /// So much louder, or quieter.
    pub fn moved(self, by: i8) -> Self {
        MusicVolume(self.0.saturating_add_signed(by).min(100))
    }

    /// How loud a piece is played against its file. An ear hears by ratios, so it goes by the
    /// square: half way along is a quarter (12 dB under), not a step hardly heard.
    pub fn gain(self) -> f32 {
        (f32::from(self.0) / 100.0).powi(2)
    }
}

/// A piece of music, over and over without an end.
#[derive(Asset, TypePath, Debug, Clone)]
struct Track(AudioSource);

/// A [`Track`] being played: read from its start again as it ends.
struct Endless {
    file: AudioSource,
    now: <AudioSource as Decodable>::Decoder,
}

impl Decodable for Track {
    type Decoder = Endless;

    fn decoder(&self) -> Endless {
        Endless {
            file: self.0.clone(),
            now: self.0.decoder(),
        }
    }
}

impl Iterator for Endless {
    type Item = Sample;

    fn next(&mut self) -> Option<Sample> {
        self.now.next().or_else(|| {
            // The decoder cannot go back in an Ogg file, so there is a new one.
            self.now = self.file.decoder();
            self.now.next()
        })
    }
}

impl Source for Endless {
    /// One file all along: its channels and its rate never change.
    fn current_span_len(&self) -> Option<usize> {
        None
    }

    fn channels(&self) -> ChannelCount {
        self.now.channels()
    }

    fn sample_rate(&self) -> SampleRate {
        self.now.sample_rate()
    }

    fn total_duration(&self) -> Option<Duration> {
        None
    }
}

/// A piece playing, or going. Its `gain` is how far it has faded in, whatever the volume.
#[derive(Component, Debug, Clone, PartialEq)]
struct Playing(Loop);

pub struct MusicPlugin {
    /// Whether anything is played (not with `--no-audio-devices`).
    pub on: bool,
}

impl Plugin for MusicPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<MusicOn>()
            .init_resource::<MusicVolume>();
        if self.on {
            app.add_audio_source::<Track>().add_systems(Update, follow);
        }
    }
}

/// Plays the music of the place chosen while it is seen (`front.rs`) and the player has it on,
/// at their volume, and takes away a piece once it has gone.
#[expect(
    clippy::too_many_arguments,
    reason = "a Bevy system takes what it reads as parameters"
)]
fn follow(
    mut commands: Commands,
    (chosen, all): (Res<Chosen>, Res<Environments>),
    on: Res<MusicOn>,
    volume: Res<MusicVolume>,
    front: Option<Res<crate::front::Front>>,
    mut tracks: ResMut<Assets<Track>>,
    time: Res<Time>,
    mut playing: Query<(Entity, &mut Playing, Option<&mut AudioSink>)>,
) {
    let wanted = all
        .chosen(&chosen)
        .and_then(|e| e.music.as_deref())
        .filter(|_| on.0 && front.is_none_or(|f| !f.shown));
    let mut loops: Vec<Loop> = playing.iter().map(|(_, p, _)| p.0.clone()).collect();
    let start = step(&mut loops, wanted, 1.0, time.delta_secs());
    for ((entity, mut was, sink), now) in playing.iter_mut().zip(loops) {
        let heard = Volume::Linear(now.gain * volume.gain());
        if let Some(mut sink) = sink
            && sink.volume() != heard
        {
            sink.set_volume(heard);
        }
        if now.going && now.gain <= 0.0 {
            commands.entity(entity).despawn();
        } else if was.0 != now {
            was.0 = now;
        }
    }
    if let Some(file) = wanted.filter(|_| start)
        && let Some(bytes) = assets::bytes(file)
    {
        commands.spawn((
            Name::new(format!("Music {file}")),
            Playing(Loop {
                file: file.to_string(),
                gain: 0.0,
                going: false,
            }),
            AudioPlayer(tracks.add(Track(AudioSource {
                bytes: bytes.into(),
            }))),
            // Once, of what has no end.
            PlaybackSettings::ONCE.with_volume(Volume::Linear(0.0)),
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ambience::FADE;
    use crate::front::Front;

    fn track(file: &str) -> Track {
        Track(AudioSource {
            bytes: assets::bytes(file).expect("compiled in").into(),
        })
    }

    #[test]
    fn the_volume_is_kept_within_its_range_and_heard_by_ratios() {
        assert_eq!(MusicVolume::kept(None), MusicVolume(USUAL));
        assert_eq!(MusicVolume::kept(Some(0)), MusicVolume(0));
        assert_eq!(MusicVolume::kept(Some(70)), MusicVolume(70));
        assert_eq!(MusicVolume::kept(Some(4000)), MusicVolume(100));
        assert_eq!(MusicVolume::at(33.4), MusicVolume(33));
        assert_eq!(MusicVolume::at(-3.0), MusicVolume(0));
        assert_eq!(MusicVolume::at(250.0), MusicVolume(100));
        assert_eq!(MusicVolume(95).moved(10), MusicVolume(100));
        assert_eq!(MusicVolume(5).moved(-10), MusicVolume(0));
        assert_eq!(MusicVolume(50).moved(10), MusicVolume(60));
        assert_eq!(MusicVolume(0).gain(), 0.0);
        assert_eq!(MusicVolume(50).gain(), 0.25);
        assert_eq!(MusicVolume(100).gain(), 1.0);
    }

    #[test]
    fn a_track_goes_on_from_its_end_with_its_start() {
        // A short sound stands in for a piece: what is tried is what comes after the end.
        let track = track("sounds/tick.ogg");
        let once: Vec<f32> = track.0.decoder().collect();
        assert!(once.len() > 1000);
        let mut endless = track.decoder();
        let (channels, rate) = (endless.channels(), endless.sample_rate());
        for round in 0..3 {
            let again: Vec<f32> = endless.by_ref().take(once.len()).collect();
            assert!(again == once, "round {round}");
        }
        assert_eq!(
            (endless.channels(), endless.sample_rate()),
            (channels, rate)
        );
        assert_eq!(endless.total_duration(), None);
    }

    /// Each place's piece as the client plays it: stereo, minutes long, under the effects at
    /// the usual volume, with no click and no change of level where it starts again.
    #[test]
    fn every_piece_runs_on_into_its_start_under_the_effects() {
        let mut heard = 0;
        for env in Environments::built_in().0 {
            let Some(file) = &env.music else {
                continue;
            };
            heard += 1;
            let decoder = track(file).0.decoder();
            assert_eq!(decoder.channels().get(), 2, "{file}: stereo");
            let rate = decoder.sample_rate().get() as usize;
            let samples: Vec<f32> = decoder.collect();
            let secs = samples.len() as f32 / 2.0 / rate as f32;
            assert!((120.0..600.0).contains(&secs), "{file}: {secs} s");
            let db = |x: f32| 20.0 * x.max(1e-9).log10();
            let rms = |s: &[f32]| {
                let power: f64 = s.iter().map(|x| f64::from(x * x)).sum();
                (power / s.len() as f64).sqrt() as f32
            };
            let usual = db(MusicVolume::default().gain());
            let peak = samples.iter().fold(0.0f32, |m, s| m.max(s.abs()));
            assert!(peak < 0.9, "{file}: nothing cut off at full volume: {peak}");
            // The effects peak at -11 to -15 dBFS.
            assert!(
                db(peak) + usual < -16.0,
                "{file}: peak {} dBFS",
                db(peak) + usual
            );
            let level = db(rms(&samples)) + usual;
            assert!((-38.0..-28.0).contains(&level), "{file}: {level} dBFS RMS");
            // Where it ends it runs on into where it began: no step there larger than its own.
            let (first, last) = (&samples[..2], &samples[samples.len() - 2..]);
            let mut steps: Vec<f32> = samples
                .windows(3)
                .step_by(7)
                .map(|w| (w[2] - w[0]).abs())
                .collect();
            let at = steps.len() * 999 / 1000;
            let largest = *steps.select_nth_unstable_by(at, f32::total_cmp).1;
            for side in 0..2 {
                let seam = (first[side] - last[side]).abs();
                assert!(
                    seam <= largest,
                    "{file}: a step of {seam} at the seam, {largest} elsewhere"
                );
            }
            let edge = rate / 10 * 2;
            let (end, start) = (
                db(rms(&samples[samples.len() - edge..])),
                db(rms(&samples[..edge])),
            );
            assert!(
                (end - start).abs() < 6.0,
                "{file}: {end} dB, then {start} dB"
            );
        }
        assert!(heard >= 1, "the sanctum has its music");
    }

    fn app(place: &str) -> App {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default()))
            .init_asset::<Track>()
            .insert_resource(Environments::built_in())
            .insert_resource(Chosen(place.into()))
            .init_resource::<MusicOn>()
            .init_resource::<MusicVolume>()
            .insert_resource(Front {
                shown: false,
                scene: true,
            })
            .add_systems(Update, follow);
        app
    }

    fn playing(app: &mut App) -> Vec<Loop> {
        let mut query = app.world_mut().query::<&Playing>();
        query.iter(app.world()).map(|p| p.0.clone()).collect()
    }

    /// Runs `secs` of the app's time.
    fn pass(app: &mut App, secs: f32) {
        use bevy::time::TimeUpdateStrategy;
        app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f32(
            0.1,
        )));
        for _ in 0..(secs / 0.1).ceil() as usize + 1 {
            app.update();
        }
    }

    #[test]
    fn a_places_music_plays_while_the_table_is_seen_there_and_the_player_has_it_on() {
        let mut app = app("sanctum");
        pass(&mut app, FADE);
        let now = playing(&mut app);
        assert_eq!(now.len(), 1, "one piece, however long it plays");
        assert_eq!((now[0].gain, now[0].going), (1.0, false));
        // The volume does not start it again, nor fade it.
        app.insert_resource(MusicVolume(10));
        app.update();
        assert_eq!(playing(&mut app), now);
        // Turned off, it fades out and is gone; turned on, it is there again.
        app.insert_resource(MusicOn(false));
        pass(&mut app, FADE / 2.0);
        assert!(playing(&mut app)[0].going);
        pass(&mut app, FADE);
        assert_eq!(playing(&mut app), []);
        app.insert_resource(MusicOn(true));
        app.update();
        assert_eq!(playing(&mut app).len(), 1);
        // Nor is it heard behind the main screen, or in a place that has none.
        app.world_mut().resource_mut::<Front>().shown = true;
        pass(&mut app, FADE);
        assert_eq!(playing(&mut app), []);
        app.world_mut().resource_mut::<Front>().shown = false;
        app.insert_resource(Chosen(crate::environment::DEFAULT.into()));
        pass(&mut app, 0.5);
        assert_eq!(playing(&mut app), []);
    }
}
