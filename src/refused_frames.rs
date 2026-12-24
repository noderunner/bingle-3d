//! What is done when the graphics card's driver refuses a frame. wgpu checks what Bevy asks of it, and a
//! frame that fails those checks is not drawn. Bevy ends the program for any such error. It may be one
//! frame of thousands, and nobody's game is worth ending for that, so such a frame is let go and the next
//! is drawn ([`Refused::goes_on`]); the error is in the log all the same. **An error in the log is a
//! mistake of ours to be found**: the one this was made for was a model's part drawn with joints and no
//! skin (`rig::Rigs::register`), which it could not have mended, being in every frame.
//!
//! **Not for long, nor often**: frames that are refused one after another, or again and again, are a black
//! or a flashing window, which can harm whoever looks at it, and the program ends then as Bevy has it. So
//! it does at once where the card itself is lost or has no memory left, which the next frame does not mend.

use std::collections::VecDeque;

use bevy::prelude::*;
use bevy::render::error_handler::{ErrorType, RenderError, RenderErrorHandler, RenderErrorPolicy};

/// How long frames may be refused one after another, in seconds, and how far apart two are that are of the
/// same trouble.
const LASTS: f64 = 1.0;
const SAME: f64 = 0.25;
/// How many troubles there may be within how many seconds.
const MOST: usize = 3;
const WITHIN: f64 = 10.0;

/// The troubles of the last while: when each began and when a frame was last refused in it.
#[derive(Resource, Debug, Default)]
pub struct Refused(VecDeque<(f64, f64)>);

impl Refused {
    /// Notes a frame refused at a moment (seconds), and says whether to go on.
    pub fn goes_on(&mut self, now: f64) -> bool {
        self.0.retain(|(_, last)| now - last < WITHIN);
        match self.0.back_mut() {
            Some((_, last)) if now - *last < SAME => *last = now,
            _ => self.0.push_back((now, now)),
        }
        let began = self.0.back().map_or(now, |(began, _)| *began);
        self.0.len() <= MOST && now - began < LASTS
    }
}

fn refused(error: &RenderError, main_world: &mut World, _: &mut World) -> RenderErrorPolicy {
    let now = main_world
        .get_resource::<Time<Real>>()
        .map_or(0.0, |t| t.elapsed_secs_f64());
    let one_frame = matches!(error.ty, ErrorType::Validation | ErrorType::Internal);
    let mut before = main_world.get_resource_or_init::<Refused>();
    if one_frame && before.goes_on(now) {
        warn!("a frame was not drawn; going on with the next");
        return RenderErrorPolicy::Ignore;
    }
    error!("ending the program: {:?}", error.ty);
    main_world.write_message(AppExit::error());
    RenderErrorPolicy::StopRendering
}

/// Added after Bevy's own plugins, whose way of it this takes the place of.
pub struct RefusedFramesPlugin;

impl Plugin for RefusedFramesPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(RenderErrorHandler(refused));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_frame_refused_now_and_then_is_let_go() {
        let mut refused = Refused::default();
        for i in 0..200 {
            assert!(refused.goes_on(f64::from(i) * 5.0), "{i}");
        }
        // Several one after another are one trouble.
        let mut refused = Refused::default();
        for i in 0..50 {
            assert!(refused.goes_on(3.0 + f64::from(i) / 60.0), "{i}");
        }
    }

    #[test]
    fn frames_refused_without_end_or_again_and_again_end_it() {
        let frames = |every: f64| {
            let mut refused = Refused::default();
            (0..10_000)
                .map(|i| f64::from(i) * every)
                .find(|t| !refused.goes_on(*t))
        };
        let at = frames(1.0 / 60.0).unwrap();
        assert!((at - LASTS).abs() < 0.05, "{at}");
        // A window that flashes twice a second is not looked at for long.
        let at = frames(0.5).unwrap();
        assert!(at < 2.0, "{at}");
    }
}
