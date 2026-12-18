//! Colour themes: the user's choice, the palette of each theme and how both reach egui.
//!
//! [`ThemeChoice`] is what the settings store. [`Palette`] holds every colour the app picks, in
//! named, documented constants ([`Palette::LIGHT`] and [`Palette::DARK`]), so no drawing code
//! carries a colour of its own. [`apply`] installs the visuals built from the palettes and tells
//! egui which theme to use; it runs at startup and whenever the setting changes.
//!
//! The light theme is a white window with a light blue drop zone. The dark theme keeps egui's own
//! dark look and only adds the drop zone colours, so the zone reads as an upload box in both.
//!
//! User-facing labels are not defined here: they are `i18n` messages.

use egui::{Color32, Context, Stroke, Theme, ThemePreference, Visuals};
use serde::{Deserialize, Serialize};

/// Which colours the user wants.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ThemeChoice {
    /// White window, light blue drop zone: the default.
    #[default]
    Light,
    /// egui's dark look.
    Dark,
    /// What the operating system uses; egui falls back to dark when it cannot tell.
    System,
}

impl ThemeChoice {
    /// Every choice, in the order of the settings list.
    pub const ALL: [ThemeChoice; 3] = [ThemeChoice::Light, ThemeChoice::Dark, ThemeChoice::System];

    /// The matching egui setting.
    pub fn preference(self) -> ThemePreference {
        match self {
            ThemeChoice::Light => ThemePreference::Light,
            ThemeChoice::Dark => ThemePreference::Dark,
            ThemeChoice::System => ThemePreference::System,
        }
    }
}

/// An opaque colour from a `0xRRGGBB` number.
const fn hex(rgb: u32) -> Color32 {
    Color32::from_rgb((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8)
}

/// The colours of one theme.
///
/// Every colour is opaque: the contrast ratios of [`contrast_ratio`] only make sense that way.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Palette {
    /// Whether this is the dark theme (`Visuals::dark_mode`).
    pub dark_mode: bool,
    /// The window and panel background, which the drop zone sits on.
    pub panel: Color32,
    /// Normal text, and the title of the drop zone.
    pub text: Color32,
    /// Secondary text: the hint of the drop zone and, in the light theme, every dimmed text.
    ///
    /// In the dark theme only the drop zone uses it, because egui's own dimmed text would not
    /// reach 4.5:1 on the zone fill; the size of the hint keeps it secondary there.
    pub weak_text: Color32,
    /// Text that tells a conversion succeeded.
    pub success: Color32,
    /// Drop zone fill while nothing points at it.
    pub drop_fill: Color32,
    /// Drop zone dashed border while nothing points at it, and its arrow.
    pub drop_border: Color32,
    /// Drop zone fill while files hover over the window or the pointer is on the zone.
    pub drop_fill_active: Color32,
    /// Drop zone dashed border, and its arrow, in that state.
    pub drop_border_active: Color32,
    /// What replaces egui's own widget colours; `None` keeps them (the dark theme).
    pub chrome: Option<Chrome>,
}

/// The colours of the widgets of a theme that restyles them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Chrome {
    /// Headings and the text of hovered or pressed widgets.
    pub strong_text: Color32,
    /// Hyperlinks.
    pub link: Color32,
    /// Error text and the state of a failed conversion.
    pub error: Color32,
    /// Outline of buttons, text fields and windows, which has to stand out from the panel.
    pub control_border: Color32,
    /// Buttons, drop-downs and checkboxes at rest.
    pub control_fill: Color32,
    /// The same, under the pointer.
    pub control_fill_hovered: Color32,
    /// The same, pressed.
    pub control_fill_pressed: Color32,
    /// Separators and the outline of groups: decoration, not information.
    pub separator: Color32,
    /// Background of a selected entry or of selected text.
    pub selection_fill: Color32,
    /// Outline of a focused or hovered widget and of the selection.
    pub accent: Color32,
}

impl Palette {
    /// The light theme.
    pub const LIGHT: Palette = Palette {
        dark_mode: false,
        panel: hex(0xFFFFFF),
        text: hex(0x1F2937),
        weak_text: hex(0x4B5563),
        success: hex(0x1A7F37),
        drop_fill: hex(0xEAF3FF),
        drop_border: hex(0x3B82F6),
        drop_fill_active: hex(0xD6E8FF),
        drop_border_active: hex(0x1D4ED8),
        chrome: Some(Chrome {
            strong_text: hex(0x111827),
            link: hex(0x0B5CAD),
            error: hex(0xB42318),
            control_border: hex(0x8591A3),
            control_fill: hex(0xEEF2F7),
            control_fill_hovered: hex(0xDCE6F5),
            control_fill_pressed: hex(0xC3D4EE),
            separator: hex(0xCBD5E1),
            selection_fill: hex(0xCFE3FF),
            accent: hex(0x1D4ED8),
        }),
    };

    /// The dark theme: egui's own colours, plus the drop zone.
    pub const DARK: Palette = Palette {
        dark_mode: true,
        // The values below are egui's dark ones; tests tie them to `Visuals::dark()`.
        panel: hex(0x1B1B1B),
        text: hex(0x8C8C8C),
        weak_text: hex(0x8C8C8C),
        success: hex(0x2EA043),
        drop_fill: hex(0x1B222D),
        drop_border: hex(0x4C8DF6),
        drop_fill_active: hex(0x1D2633),
        drop_border_active: hex(0x7DB3FF),
        chrome: None,
    };

    /// The palette to draw with when `Visuals::dark_mode` is `dark_mode`.
    pub fn for_dark_mode(dark_mode: bool) -> Palette {
        if dark_mode { Self::DARK } else { Self::LIGHT }
    }

    /// The egui visuals of this theme.
    pub fn visuals(&self) -> Visuals {
        let base = if self.dark_mode {
            Visuals::dark()
        } else {
            Visuals::light()
        };
        let Some(chrome) = self.chrome else {
            return base;
        };
        let mut visuals = base;
        visuals.panel_fill = self.panel;
        visuals.window_fill = self.panel;
        // The background of text fields: white like the rest, told apart by their outline.
        visuals.extreme_bg_color = self.panel;
        visuals.window_stroke = Stroke::new(1.0, chrome.control_border);
        visuals.weak_text_color = Some(self.weak_text);
        visuals.hyperlink_color = chrome.link;
        visuals.error_fg_color = chrome.error;
        visuals.selection.bg_fill = chrome.selection_fill;
        visuals.selection.stroke = Stroke::new(1.0, chrome.accent);

        let widgets = &mut visuals.widgets;
        widgets.noninteractive.weak_bg_fill = self.panel;
        widgets.noninteractive.bg_fill = self.panel;
        widgets.noninteractive.bg_stroke = Stroke::new(1.0, chrome.separator);
        widgets.noninteractive.fg_stroke = Stroke::new(1.0, self.text);

        widgets.inactive.weak_bg_fill = chrome.control_fill;
        widgets.inactive.bg_fill = chrome.control_fill;
        widgets.inactive.bg_stroke = Stroke::new(1.0, chrome.control_border);
        widgets.inactive.fg_stroke = Stroke::new(1.0, self.text);

        widgets.hovered.weak_bg_fill = chrome.control_fill_hovered;
        widgets.hovered.bg_fill = chrome.control_fill_hovered;
        widgets.hovered.bg_stroke = Stroke::new(1.0, chrome.accent);
        widgets.hovered.fg_stroke = Stroke::new(1.5, chrome.strong_text);

        widgets.active.weak_bg_fill = chrome.control_fill_pressed;
        widgets.active.bg_fill = chrome.control_fill_pressed;
        widgets.active.bg_stroke = Stroke::new(1.0, chrome.accent);
        widgets.active.fg_stroke = Stroke::new(2.0, chrome.strong_text);

        widgets.open.weak_bg_fill = chrome.control_fill_hovered;
        widgets.open.bg_fill = chrome.control_fill_hovered;
        widgets.open.bg_stroke = Stroke::new(1.0, chrome.control_border);
        widgets.open.fg_stroke = Stroke::new(1.0, self.text);
        visuals
    }
}

/// Installs the visuals of both themes and tells egui which one to use.
///
/// `System` follows the operating system through egui, which falls back to dark when the system
/// does not say. The window changes at once: call this again when the user picks another choice.
pub fn apply(ctx: &Context, choice: ThemeChoice) {
    ctx.set_visuals_of(Theme::Light, Palette::LIGHT.visuals());
    ctx.set_visuals_of(Theme::Dark, Palette::DARK.visuals());
    ctx.set_theme(choice.preference());
}

/// The relative luminance of `color` as defined by WCAG 2.x (0 is black, 1 is white).
fn relative_luminance(color: Color32) -> f32 {
    let linear = |channel: u8| {
        let c = f32::from(channel) / 255.0;
        if c <= 0.03928 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * linear(color.r()) + 0.7152 * linear(color.g()) + 0.0722 * linear(color.b())
}

/// The WCAG 2.x contrast ratio of two opaque colours, from 1 (identical) to 21 (black on white).
///
/// Text needs at least 4.5, the outline of a control or a graphic at least 3.
pub fn contrast_ratio(a: Color32, b: Color32) -> f32 {
    let (a, b) = (relative_luminance(a), relative_luminance(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// WCAG AA for normal text.
    const TEXT_RATIO: f32 = 4.5;
    /// WCAG AA for user interface components and graphics.
    const GRAPHIC_RATIO: f32 = 3.0;

    #[test]
    fn light_is_the_default_choice() {
        assert_eq!(ThemeChoice::default(), ThemeChoice::Light);
    }

    #[test]
    fn all_lists_the_choices_in_the_order_of_the_settings() {
        assert_eq!(
            ThemeChoice::ALL,
            [ThemeChoice::Light, ThemeChoice::Dark, ThemeChoice::System]
        );
    }

    #[test]
    fn serde_spellings_round_trip_for_every_choice() {
        #[derive(serde::Serialize, serde::Deserialize)]
        struct W {
            t: ThemeChoice,
        }
        let spellings = ["light", "dark", "system"];
        for (choice, spelling) in ThemeChoice::ALL.into_iter().zip(spellings) {
            let text = toml::to_string(&W { t: choice }).unwrap();
            assert_eq!(text.trim(), format!(r#"t = "{spelling}""#));
            assert_eq!(toml::from_str::<W>(&text).unwrap().t, choice);
        }
    }

    #[test]
    fn each_choice_maps_to_the_same_egui_preference() {
        assert_eq!(
            ThemeChoice::ALL.map(ThemeChoice::preference),
            [
                ThemePreference::Light,
                ThemePreference::Dark,
                ThemePreference::System
            ]
        );
    }

    #[test]
    fn contrast_of_black_on_white_is_21_and_of_a_colour_on_itself_is_1() {
        assert!((contrast_ratio(Color32::BLACK, Color32::WHITE) - 21.0).abs() < 0.01);
        assert!((contrast_ratio(Color32::WHITE, Color32::BLACK) - 21.0).abs() < 0.01);
        assert!((contrast_ratio(hex(0x3B82F6), hex(0x3B82F6)) - 1.0).abs() < f32::EPSILON);
    }

    #[test]
    fn contrast_matches_known_wcag_values() {
        // #767676 is the lightest grey that passes AA for text on white, #777777 just misses it.
        let on_white = |grey: u32| contrast_ratio(hex(grey), Color32::WHITE);
        assert!(
            (on_white(0x767676) - 4.54).abs() < 0.01,
            "{}",
            on_white(0x767676)
        );
        assert!(
            (on_white(0x777777) - 4.48).abs() < 0.01,
            "{}",
            on_white(0x777777)
        );
    }

    #[test]
    fn the_palette_follows_dark_mode() {
        assert_eq!(Palette::for_dark_mode(false), Palette::LIGHT);
        assert_eq!(Palette::for_dark_mode(true), Palette::DARK);
    }

    /// Text colour, background and name of every pair of `palette` that has to read as text.
    fn text_pairs(palette: &Palette) -> Vec<(&'static str, Color32, Color32)> {
        let zone = [
            ("panel", palette.panel),
            ("drop_fill", palette.drop_fill),
            ("drop_fill_active", palette.drop_fill_active),
        ];
        let mut pairs = Vec::new();
        for (background, fill) in zone {
            pairs.push((background, palette.text, fill));
            pairs.push((background, palette.weak_text, fill));
        }
        pairs.push(("panel", palette.success, palette.panel));
        if let Some(chrome) = palette.chrome {
            for (background, fill) in zone {
                pairs.push((background, chrome.strong_text, fill));
                pairs.push((background, chrome.link, fill));
                pairs.push((background, chrome.error, fill));
            }
            // Buttons, drop-downs and the selected entry of a list.
            for fill in [chrome.control_fill, chrome.selection_fill] {
                pairs.push(("control or selection fill", palette.text, fill));
            }
            for fill in [chrome.control_fill_hovered, chrome.control_fill_pressed] {
                pairs.push(("hovered or pressed control", chrome.strong_text, fill));
            }
        }
        pairs
    }

    #[test]
    fn every_text_colour_reads_on_what_it_is_drawn_on() {
        for palette in [Palette::LIGHT, Palette::DARK] {
            for (background, text, fill) in text_pairs(&palette) {
                let ratio = contrast_ratio(text, fill);
                assert!(
                    ratio >= TEXT_RATIO,
                    "dark_mode={}: {text:?} on {background} {fill:?} is {ratio:.2}:1",
                    palette.dark_mode
                );
            }
        }
    }

    #[test]
    fn the_outlines_stand_out_from_the_panel_and_from_the_fill_they_surround() {
        for palette in [Palette::LIGHT, Palette::DARK] {
            let mut pairs = vec![
                ("drop_border on panel", palette.drop_border, palette.panel),
                (
                    "drop_border on drop_fill",
                    palette.drop_border,
                    palette.drop_fill,
                ),
                (
                    "drop_border_active on panel",
                    palette.drop_border_active,
                    palette.panel,
                ),
                (
                    "drop_border_active on drop_fill_active",
                    palette.drop_border_active,
                    palette.drop_fill_active,
                ),
            ];
            if let Some(chrome) = palette.chrome {
                pairs.push((
                    "control_border on panel",
                    chrome.control_border,
                    palette.panel,
                ));
                pairs.push(("accent on panel", chrome.accent, palette.panel));
                pairs.push((
                    "accent on selection_fill",
                    chrome.accent,
                    chrome.selection_fill,
                ));
            }
            for (name, outline, background) in pairs {
                let ratio = contrast_ratio(outline, background);
                assert!(
                    ratio >= GRAPHIC_RATIO,
                    "dark_mode={}: {name} is {ratio:.2}:1",
                    palette.dark_mode
                );
            }
        }
    }

    #[test]
    fn the_light_theme_is_white_with_a_blue_drop_zone() {
        let palette = Palette::LIGHT;
        assert_eq!(palette.panel, Color32::WHITE);
        // Bluer than it is red, and lighter than the border around it.
        for fill in [palette.drop_fill, palette.drop_fill_active] {
            assert!(fill.b() > fill.r() && fill.b() >= fill.g(), "{fill:?}");
        }
        assert!(palette.drop_fill_active != palette.drop_fill);
        assert!(
            relative_luminance(palette.drop_fill) > relative_luminance(palette.drop_fill_active)
        );
        assert!(
            relative_luminance(palette.drop_fill_active) > relative_luminance(palette.drop_border)
        );
    }

    #[test]
    fn the_light_visuals_are_white_and_use_the_palette() {
        let visuals = Palette::LIGHT.visuals();
        assert!(!visuals.dark_mode);
        assert_eq!(visuals.panel_fill, Color32::WHITE);
        assert_eq!(visuals.window_fill, Color32::WHITE);
        assert_eq!(visuals.text_color(), Palette::LIGHT.text);
        assert_eq!(visuals.weak_text_color(), Palette::LIGHT.weak_text);
        let chrome = Palette::LIGHT
            .chrome
            .expect("the light theme restyles the widgets");
        assert_eq!(visuals.hyperlink_color, chrome.link);
        assert_eq!(visuals.error_fg_color, chrome.error);
        assert_eq!(visuals.widgets.inactive.weak_bg_fill, chrome.control_fill);
        assert_eq!(visuals.selection.bg_fill, chrome.selection_fill);
    }

    #[test]
    fn the_dark_theme_keeps_the_look_of_egui() {
        assert_eq!(Palette::DARK.visuals(), Visuals::dark());
        // The colours of the palette that stand for egui's own ones have not drifted.
        let egui_dark = Visuals::dark();
        assert_eq!(Palette::DARK.panel, egui_dark.panel_fill);
        assert_eq!(Palette::DARK.text, egui_dark.text_color());
    }

    #[test]
    fn apply_installs_both_themes_and_the_preference() {
        let ctx = Context::default();
        for choice in ThemeChoice::ALL {
            apply(&ctx, choice);
            assert_eq!(ctx.options(|o| o.theme_preference), choice.preference());
            assert_eq!(ctx.style_of(Theme::Light).visuals, Palette::LIGHT.visuals());
            assert_eq!(ctx.style_of(Theme::Dark).visuals, Palette::DARK.visuals());
        }
    }

    #[test]
    fn a_fixed_choice_flips_the_visuals_in_use() {
        let ctx = Context::default();
        apply(&ctx, ThemeChoice::Light);
        assert!(!ctx.global_style().visuals.dark_mode);
        apply(&ctx, ThemeChoice::Dark);
        assert!(ctx.global_style().visuals.dark_mode);
    }

    #[test]
    fn system_follows_the_operating_system_and_falls_back_to_dark() {
        let theme_after_a_frame = |system: Option<Theme>| {
            let ctx = Context::default();
            apply(&ctx, ThemeChoice::System);
            let input = egui::RawInput {
                system_theme: system,
                ..Default::default()
            };
            let mut output = ctx.run_ui(input, |_| {});
            output.textures_delta.clear();
            ctx.theme()
        };
        assert_eq!(theme_after_a_frame(Some(Theme::Light)), Theme::Light);
        assert_eq!(theme_after_a_frame(Some(Theme::Dark)), Theme::Dark);
        assert_eq!(theme_after_a_frame(None), Theme::Dark);
    }
}
