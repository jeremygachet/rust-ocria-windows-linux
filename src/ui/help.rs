//! The help window: one collapsing section per topic and a link to the full online guide.

use egui::{CollapsingHeader, Context};

use super::UiModel;
use super::dialog::show_dialog;
use crate::i18n::{Lang, Msg, t};

/// Where the user guides are published; the file name ends with the language code.
const GUIDE_URL_BASE: &str =
    "https://github.com/jeremygachet/rust-ocria-windows-linux/blob/main/docs/user-guide.";

/// The title and the text of each section, in the order they are shown.
const SECTIONS: [(Msg, Msg); 5] = [
    (Msg::HelpHowTitle, Msg::HelpHowBody),
    (Msg::HelpInstallTitle, Msg::HelpInstallBody),
    (Msg::HelpFormatsTitle, Msg::HelpFormatsBody),
    (Msg::HelpSettingsTitle, Msg::HelpSettingsBody),
    (Msg::HelpTroubleTitle, Msg::HelpTroubleBody),
];

/// Draws the help window while `model.help_open` is set.
pub fn show_help(ctx: &Context, model: &mut UiModel) {
    if !model.help_open {
        return;
    }
    let lang = model.settings.language;
    show_dialog(
        ctx,
        "help-window",
        t(lang, Msg::HelpTitle),
        lang,
        &mut model.help_open,
        |ui| {
            for (index, (title, body)) in SECTIONS.into_iter().enumerate() {
                // Numbered, not named after the title: the state survives a language switch.
                CollapsingHeader::new(t(lang, title))
                    .id_salt(index)
                    .default_open(index == 0)
                    .show(ui, |ui| {
                        ui.label(t(lang, body));
                    });
            }
            ui.add_space(super::SECTION_SPACING);
            ui.hyperlink_to(t(lang, Msg::HelpFullGuide), guide_url(lang));
        },
    );
}

/// The online user guide written in `lang`.
fn guide_url(lang: Lang) -> String {
    let code = match lang {
        Lang::En => "en",
        Lang::Fr => "fr",
    };
    format!("{GUIDE_URL_BASE}{code}.md")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_guide_link_follows_the_language() {
        assert_eq!(
            guide_url(Lang::En),
            "https://github.com/jeremygachet/rust-ocria-windows-linux/blob/main/docs/user-guide.en.md"
        );
        assert_eq!(
            guide_url(Lang::Fr),
            "https://github.com/jeremygachet/rust-ocria-windows-linux/blob/main/docs/user-guide.fr.md"
        );
    }
}
