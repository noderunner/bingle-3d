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
        });
    }
}

#[derive(Resource, Clone)]
pub struct UiFonts {
    regular: Handle<Font>,
    semibold: Handle<Font>,
    serif: Handle<Font>,
}

impl UiFonts {
    /// Fonts that are never loaded, for a test's app that builds text without drawing it.
    #[cfg(test)]
    pub fn for_test() -> Self {
        UiFonts {
            regular: Handle::default(),
            semibold: Handle::default(),
            serif: Handle::default(),
        }
    }

    pub fn regular(&self, px: f32) -> TextFont {
        TextFont {
            font: self.regular.clone().into(),
            font_size: FontSize::Px(px),
            ..default()
        }
    }

    pub fn semibold(&self, px: f32) -> TextFont {
        TextFont {
            font: self.semibold.clone().into(),
            font_size: FontSize::Px(px),
            ..default()
        }
    }

    /// Lettering: Noto Serif Condensed Bold, for a status board whose look asks for it.
    pub fn serif(&self, px: f32) -> TextFont {
        TextFont {
            font: self.serif.clone().into(),
            font_size: FontSize::Px(px),
            ..default()
        }
    }
}
