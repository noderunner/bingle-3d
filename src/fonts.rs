//! The interface's typeface: Fira Sans (SIL Open Font License, `assets/fonts/OFL.txt`), and a
//! face for lettering: Noto Serif Condensed Bold (the same licence, `assets/fonts/NotoSerif-OFL.txt`),
//! which a game's status board may letter its headings and figures in (`[status] face`).
//!
//! Bevy's built-in font is ASCII only, and the server's words are not ("Hex (11×11)", designers'
//! names). The faces are compiled into the binary, so the client finds them wherever it is run
//! from.

use bevy::prelude::*;

pub struct FontsPlugin;

impl Plugin for FontsPlugin {
    fn build(&self, app: &mut App) {
        let mut fonts = app.world_mut().resource_mut::<Assets<Font>>();
        let regular = fonts.add(Font::from_bytes(
            include_bytes!("../assets/fonts/FiraSans-Regular.ttf").to_vec(),
        ));
        let semibold = fonts.add(Font::from_bytes(
            include_bytes!("../assets/fonts/FiraSans-SemiBold.ttf").to_vec(),
        ));
        let serif = fonts.add(Font::from_bytes(
            include_bytes!("../assets/fonts/NotoSerif-CondensedBold.ttf").to_vec(),
        ));
        app.insert_resource(UiFonts {
            regular,
            semibold,
            serif,
            times: 1.0,
        });
    }
}

#[derive(Resource, Clone)]
pub struct UiFonts {
    regular: Handle<Font>,
    semibold: Handle<Font>,
    serif: Handle<Font>,
    times: f32,
}

impl UiFonts {
    /// Fonts that are never loaded, for a test's app that builds text without drawing it. None is Bevy's own.
    #[cfg(test)]
    pub fn for_test() -> Self {
        use bevy::asset::uuid_handle;
        UiFonts {
            regular: uuid_handle!("5d0f5d0a-3c5e-4f0e-9a54-0d1f4b6c1a01"),
            semibold: uuid_handle!("5d0f5d0a-3c5e-4f0e-9a54-0d1f4b6c1a02"),
            serif: uuid_handle!("5d0f5d0a-3c5e-4f0e-9a54-0d1f4b6c1a03"),
            times: 1.0,
        }
    }

    /// The same, everything written with them so many times as large, and the buttons round their labels: a
    /// page made for the window, on a headset's screen (`browser/large.rs`).
    pub fn larger(&self, times: f32) -> Self {
        UiFonts {
            times: self.times * times,
            ..self.clone()
        }
    }

    pub fn times(&self) -> f32 {
        self.times
    }

    pub fn regular(&self, px: f32) -> TextFont {
        TextFont {
            font: self.regular.clone().into(),
            font_size: FontSize::Px(px * self.times),
            ..default()
        }
    }

    pub fn semibold(&self, px: f32) -> TextFont {
        TextFont {
            font: self.semibold.clone().into(),
            font_size: FontSize::Px(px * self.times),
            ..default()
        }
    }

    /// Lettering: Noto Serif Condensed Bold, for a status board whose look asks for it.
    pub fn serif(&self, px: f32) -> TextFont {
        TextFont {
            font: self.serif.clone().into(),
            font_size: FontSize::Px(px * self.times),
            ..default()
        }
    }
}
