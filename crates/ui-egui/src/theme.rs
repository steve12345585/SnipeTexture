//! The app's saved look settings (brightness and accent) and their mapping onto the framework's themes. Colours,
//! sizes and the rest of the style come from the framework's tokens; nothing here paints.

use craft::theme::{AccentSeeds, Mode, Rgba, ThemeId};
use egui::{Color32, FontFamily, FontId};
use serde::{Deserialize, Serialize};

use crate::i18n::n_;

/// The built-in theme of the Light and Dark brightness levels.
const THEME: &str = "craft.vectorcraft-modern";

/// The built-in theme of the Medium light and Medium dark brightness levels.
const THEME_MEDIUM: &str = "craft.vectorcraft-modern-medium";

/// Settings › Interface › Brightness: the greys of the interface. The 3D and 2D views keep their
/// studio slate in every level (they show a render, not chrome).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Brightness {
    Dark,
    MediumLight,
    Light,
    /// Charcoal, the default. An unknown value (a newer settings file) loads as this (serde wants
    /// it last).
    #[default]
    #[serde(other)]
    MediumDark,
}

impl Brightness {
    pub const ALL: [Brightness; 4] = [Brightness::Dark, Brightness::MediumDark, Brightness::MediumLight, Brightness::Light];

    /// The English label (translated where it is shown).
    pub fn label(self) -> &'static str {
        match self {
            Brightness::Dark => n_("Dark"),
            Brightness::MediumDark => n_("Medium dark"),
            Brightness::MediumLight => n_("Medium light"),
            Brightness::Light => n_("Light"),
        }
    }

    /// The built-in theme and mode this level shows.
    pub fn theme(self) -> (ThemeId, Mode) {
        let (id, mode) = match self {
            Brightness::Light => (THEME, Mode::Light),
            Brightness::Dark => (THEME, Mode::Dark),
            Brightness::MediumLight => (THEME_MEDIUM, Mode::Light),
            Brightness::MediumDark => (THEME_MEDIUM, Mode::Dark),
        };
        // The ids are constants that a test checks; the match only keeps non-test code from panicking.
        let id = match ThemeId::parse(id) {
            Ok(id) => id,
            Err(_) => ThemeId::suite_default(),
        };
        (id, mode)
    }
}

/// Settings › Interface › Accent color: the one colour for what is on, chosen or focused. Copper,
/// the default, is the app icon's.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Accent {
    Coral,
    Blue,
    Violet,
    Green,
    Amber,
    Pink,
    /// An unknown value (a newer settings file) loads as this (serde wants it last).
    #[default]
    #[serde(other)]
    Copper,
}

impl Accent {
    pub const ALL: [Accent; 7] = [Accent::Copper, Accent::Coral, Accent::Blue, Accent::Violet, Accent::Green, Accent::Amber, Accent::Pink];

    /// The English label (translated where it is shown).
    pub fn label(self) -> &'static str {
        match self {
            Accent::Copper => n_("Copper"),
            Accent::Coral => n_("Coral"),
            Accent::Blue => n_("Blue"),
            Accent::Violet => n_("Violet"),
            Accent::Green => n_("Green"),
            Accent::Amber => n_("Amber"),
            Accent::Pink => n_("Pink"),
        }
    }

    /// (accent, accent_strong) on dark panels and on light ones; the strong one fills buttons
    /// with white lettering. The values other than Copper's are VectorCraft's.
    pub(crate) fn colors(self, dark: bool) -> (Color32, Color32) {
        let (a, strong) = match (self, dark) {
            // The app icon's copper (#c2672b, assets/app-icon/snipetexture.svg).
            (Accent::Copper, true) => (0xe58a4e, 0xc2672b),
            (Accent::Copper, false) => (0xae5419, 0xb85c22),
            (Accent::Coral, true) => (0xf06a52, 0xe8573f),
            (Accent::Coral, false) => (0xd9472f, 0xd14a33),
            (Accent::Blue, true) => (0x5b96ff, 0x2f74f0),
            (Accent::Blue, false) => (0x2563eb, 0x1f5ad6),
            (Accent::Violet, true) => (0xa98bff, 0x7c55f0),
            (Accent::Violet, false) => (0x7146dc, 0x6a3fd4),
            (Accent::Green, true) => (0x3fcf8e, 0x1f9d63),
            (Accent::Green, false) => (0x16955a, 0x14874f),
            (Accent::Amber, true) => (0xf5b544, 0xc47f0e),
            (Accent::Amber, false) => (0xb06d06, 0xb06d06),
            (Accent::Pink, true) => (0xf36aa3, 0xdb3f7c),
            (Accent::Pink, false) => (0xcc3672, 0xc22e69),
        };
        let rgba = |hex: u32| Rgba([(hex >> 16) as u8, (hex >> 8) as u8, hex as u8, 255]);
        AccentSeeds { light: rgba(light), dark: rgba(dark) }
    }
}

/// Interface text in the semibold weight: headings and window titles.
pub fn semibold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name(craft::ui::fonts::SEMIBOLD.into()))
}

/// The semibold family: Inter SemiBold, the regular font without it.
pub(crate) const SEMIBOLD: &str = "ui-semibold";

/// Colour of the hard, unblurred shadow under the panel's own popups (pickers, menus, tips)
pub(crate) const HARD_SHADOW: Color32 = Color32::from_rgb(12, 14, 18);

/// The app's fonts: Inter (regular and semibold) when built with craft-fonts, egui's defaults
/// otherwise, egui's monospace face for values, and the Phosphor icon font (`fonts::UiFonts`
/// adds CJK).
pub fn font_definitions() -> egui::FontDefinitions {
    use std::sync::Arc;
    let mut fonts = crate::fonts::egui_default_definitions();
    let face = |style: &str| crate::fonts::CRAFT_FONTS.iter().find(|f| f.family == "Inter" && f.style == style && !f.is_empty());
    // Inter is drawn a little under its size, as in VectorCraft: its letters are wide.
    let inter = |face: &crate::fonts::CraftFont| Arc::new(face.font_data().tweak(egui::FontTweak { scale: 0.92, ..Default::default() }));
    let mut semibold = None;
    if let (Some(regular), Some(bold)) = (face("Regular"), face("SemiBold")) {
        fonts.font_data.insert("inter".into(), inter(regular));
        fonts.font_data.insert("inter-semibold".into(), inter(bold));
        if let Some(list) = fonts.families.get_mut(&FontFamily::Proportional) {
            list.insert(0, "inter".into());
        }
        semibold = Some("inter-semibold");
    }
    crate::fonts::add_icon_font(&mut fonts);
    // The semibold family: the regular family with its first face swapped for the weight.
    let mut list = fonts.families.get(&FontFamily::Proportional).cloned().unwrap_or_default();
    if let (Some(w), Some(first)) = (semibold, list.first_mut()) {
        *first = w.to_string();
    }
    fonts.families.insert(FontFamily::Name(SEMIBOLD.into()), list);
    fonts
}

/// Gives the context `fonts` through the framework runtime, which keeps its layout memory in step with them. The
/// framework's chrome (the dock, the update dialogs) also draws in the signature and semibold families: signature
/// takes the proportional faces and semibold SnipeTexture's own semibold list. A family left out draws missing-glyph
/// boxes.
pub fn load_fonts(ctx: &egui::Context, mut fonts: egui::FontDefinitions) {
    let proportional = fonts.families.get(&FontFamily::Proportional).cloned().unwrap_or_default();
    let semibold = fonts.families.get(&FontFamily::Name(SEMIBOLD.into())).cloned().unwrap_or_else(|| proportional.clone());
    fonts.families.insert(craft_ui::fonts::FontRef::signature().family(), proportional);
    fonts.families.insert(FontFamily::Name(craft_ui::fonts::SEMIBOLD.into()), semibold);
    craft_ui::fonts::load(ctx, fonts);
}

/// Install the fonts (once, at startup; the app applies the style from its settings).
pub fn install(ctx: &egui::Context) {
    load_fonts(ctx, font_definitions());
}

/// Apply brightness `b` and `accent`: store the tokens for [`Tokens::get`] and style egui with
/// them. Cheap enough to call on a settings change, not meant for every frame.
pub fn apply(ctx: &egui::Context, b: Brightness, accent: Accent) {
    let t = Tokens::for_brightness(b).with_accent(accent);
    ctx.data_mut(|d| d.insert_temp(egui::Id::NULL, t));
    ctx.all_styles_mut(|s| {
        // Match VectorCraft's type scale for print, body, headings and monospace values
        s.text_styles = [
            (TextStyle::Small, FontId::new(11.0, FontFamily::Proportional)),
            (TextStyle::Body, FontId::new(13.0, FontFamily::Proportional)),
            (TextStyle::Button, FontId::new(13.0, FontFamily::Proportional)),
            (TextStyle::Heading, semibold(15.0)),
            (TextStyle::Monospace, FontId::new(11.5, FontFamily::Monospace)),
        ]
        .into();

        // A 2-4-6-8-12 spacing scale: 6 between items, 4 between rows, controls 24 high
        s.spacing.item_spacing = egui::vec2(6.0, 4.0);
        s.spacing.button_padding = egui::vec2(8.0, 3.0);
        s.spacing.interact_size = egui::vec2(24.0, 24.0);
        s.spacing.slider_width = 120.0;
        s.spacing.menu_margin = egui::Margin::same(6);
        s.spacing.window_margin = egui::Margin::same(12);
        s.animation_time = 0.08;
        let mut v = if t.dark { Visuals::dark() } else { Visuals::light() };
        v.panel_fill = t.panel;
        v.window_fill = t.panel;
        v.extreme_bg_color = t.field;
        v.text_edit_bg_color = Some(t.field);
        v.faint_bg_color = t.row;
        v.code_bg_color = t.field;
        v.window_stroke = Stroke::new(1.0, t.separator);
        v.window_corner_radius = CornerRadius::same(CARD_RADIUS);
        v.menu_corner_radius = CornerRadius::same(CARD_RADIUS);
        v.popup_shadow = egui::epaint::Shadow { offset: [0, 4], blur: 14, spread: 0, color: Color32::from_black_alpha(if t.dark { 120 } else { 60 }) };
        v.window_shadow = egui::epaint::Shadow { offset: [0, 8], blur: 28, spread: 0, color: Color32::from_black_alpha(if t.dark { 140 } else { 70 }) };
        v.selection.bg_fill = t.accent_dim;

        // Strong text stays legible on the tinted selection background
        v.selection.stroke = Stroke::new(1.0, t.text_strong);
        v.hyperlink_color = t.accent;
        let w = &mut v.widgets;
        for (widget, fill) in [
            (&mut w.noninteractive, t.panel),
            (&mut w.inactive, t.button),
            (&mut w.hovered, t.row_hover),
            (&mut w.active, t.tool_active),
            (&mut w.open, t.row_hover),
        ] {
            widget.bg_fill = fill;
            widget.weak_bg_fill = fill;
            widget.corner_radius = t.cr();
            widget.fg_stroke = Stroke::new(1.0, t.text);
        }

        // Hovered and pressed lettering, and `RichText::strong` (captions), in the strong colour
        w.hovered.fg_stroke.color = t.text_strong;
        w.active.fg_stroke.color = t.text_strong;
        w.noninteractive.bg_stroke = Stroke::new(1.0, t.separator);

        // Flat buttons: the outline is the face's own colour, so only text fields show it
        w.inactive.bg_stroke = Stroke::new(1.0, t.button);
        w.hovered.bg_stroke = Stroke::new(1.0, t.field_border);
        w.active.bg_stroke = Stroke::new(1.0, t.accent);
        v.slider_trailing_fill = true;
        v.striped = false;
        s.visuals = v;
    });
}

/// X, Y and Z as the view corner, the symmetry manipulator and the 3D fields show them
pub const AXIS_COLORS: [Color32; 3] = [Color32::from_rgb(0xd8, 0x60, 0x4f), Color32::from_rgb(0x6c, 0xbc, 0x5a), Color32::from_rgb(0x5a, 0x8c, 0xe0)];

/// An axis arrow's shaft as the symmetry manipulator and the projection gizmos draw it: its width, the dark halo under it and the halo's extra width (points at the default size)
pub const SHAFT_WIDTH: f32 = 2.2;
pub const SHAFT_HALO: Color32 = Color32::from_black_alpha(128);
pub const SHAFT_HALO_EXTRA_WIDTH: f32 = 3.0;

/// The axes' letters, as the Axis switches and the 3D fields' tags show them
pub const AXIS_NAMES: [&str; 3] = ["X", "Y", "Z"];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_brightness_names_a_built_in_theme() {
        for b in Brightness::ALL {
            let (id, _) = b.theme();
            assert!(["craft.vectorcraft-modern", "craft.vectorcraft-modern-medium"].contains(&id.as_str()), "{b:?}: {id}");
        }
    }

    #[test]
    fn settings_round_trip_and_unknown_values_load_the_defaults() {
        for b in Brightness::ALL {
            let json = serde_json::to_value(b).unwrap();
            assert_eq!(serde_json::from_value::<Brightness>(json).unwrap(), b);
        }
        for a in Accent::ALL {
            let json = serde_json::to_value(a).unwrap();
            assert_eq!(serde_json::from_value::<Accent>(json).unwrap(), a);
        }
        assert_eq!(serde_json::to_value(Brightness::MediumDark).unwrap(), "mediumDark");
        assert_eq!(serde_json::from_value::<Brightness>("sepia".into()).unwrap(), Brightness::MediumDark);
        assert_eq!(serde_json::from_value::<Accent>("teal".into()).unwrap(), Accent::Copper);
    }
}
