//! Bilingual (English / French) message catalogue and locale detection.
//!
//! Every user-facing string of the app goes through [`t`] or one of the small
//! formatting helpers below. [`t`] resolves a [`Msg`] with an exhaustive
//! `match` that yields both translations at once, so a key without its French
//! (or English) text does not compile.

use serde::{Deserialize, Serialize};

/// User interface language.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Lang {
    /// English (the fallback language).
    #[default]
    En,
    /// French.
    Fr,
}

impl Lang {
    /// Every supported language, in the order shown in the settings.
    pub const ALL: [Lang; 2] = [Lang::En, Lang::Fr];

    /// The language's name written in that language, for the language picker.
    pub fn native_name(self) -> &'static str {
        match self {
            Lang::En => "English",
            Lang::Fr => "Français",
        }
    }
}

/// Maps an OS locale such as `fr-FR`, `fr_CA` or `FR-be` to a [`Lang`].
///
/// French when the locale is `fr` or starts with `fr-` / `fr_` (case
/// insensitive); everything else, including a missing locale, is English.
pub fn lang_from_locale(locale: Option<&str>) -> Lang {
    let Some(locale) = locale else {
        return Lang::En;
    };
    let locale = locale.to_ascii_lowercase();
    if locale == "fr" || locale.starts_with("fr-") || locale.starts_with("fr_") {
        Lang::Fr
    } else {
        Lang::En
    }
}

/// The language to use on first launch, from the system locale.
pub fn detect_lang() -> Lang {
    lang_from_locale(sys_locale::get_locale().as_deref())
}

/// Key of a user-facing message. Resolve it with [`t`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Msg {
    AppTitle,
    FormatLabel,
    DestinationLabel,
    FormatMarkdown,
    FormatText,
    FormatJson,
    DropTitle,
    StateWaiting,
    StateConverting,
    StateDone,
    StateFailed,
    ShowDetails,
    OpenFolder,
    ClearFinished,
    MenuSettings,
    MenuHelp,
    MenuDemo,
    EngineChecking,
    LitMissingTitle,
    LitMissingBody,
    LitNotLiteParse,
    ModelMissingTitle,
    ModelMissingBody,
    ModelIncomplete,
    InstallModel,
    Installing,
    InstallFailed,
    Retry,
    InstallLiteParseTitle,
    InstallLiteParseIntro,
    InstallLiteParseNeeds,
    InstallLiteParseNothingElse,
    InstallLiteParseConfirm,
    InstallLiteParse,
    InstallLiteParseLater,
    InstallingLiteParse,
    CancelInstall,
    LiteParseInstallFailed,
    LiteParseThreadFailed,
    CargoMissingTitle,
    CargoMissingBody,
    ErrDestinationMissing,
    ErrSpawn,
    ErrExit,
    ErrMissingOutput,
    ErrLitUnavailable,
    InstallThreadFailed,
    ErrorDetailsHeading,
    SettingsTitle,
    SetParallelism,
    SetMaxFiles,
    SetOcrLanguage,
    SetTargetPages,
    SetTargetPagesHint,
    SetPassword,
    SetPasswordHint,
    SetLitPath,
    SetLitPathAuto,
    Browse,
    SetLanguage,
    SetAppearance,
    SetAppearanceHint,
    ThemeLight,
    ThemeDark,
    ThemeSystem,
    EngineStatus,
    ModelInstalled,
    InvalidValue,
    Close,
    HelpTitle,
    HelpFullGuide,
    HelpHowTitle,
    HelpHowBody,
    HelpInstallTitle,
    HelpInstallBody,
    HelpFormatsTitle,
    HelpFormatsBody,
    HelpSettingsTitle,
    HelpSettingsBody,
    HelpTroubleTitle,
    HelpTroubleBody,
    TourDropZone,
    TourFormat,
    TourDestination,
    TourMenu,
    TourBack,
    TourNext,
    TourSkip,
    TourFinish,
}

/// Returns the text of `msg` in `lang`.
///
/// The `match` yields an `(English, French)` pair for every key, so adding a
/// [`Msg`] variant without both translations is a compile error. Multi-line
/// help bodies use `\n` between paragraphs or lines.
pub fn t(lang: Lang, msg: Msg) -> &'static str {
    let (en, fr) = match msg {
        Msg::AppTitle => ("OCRia-nano", "OCRia-nano"),
        Msg::FormatLabel => ("Format", "Format"),
        Msg::DestinationLabel => ("Destination", "Destination"),
        Msg::FormatMarkdown => ("Markdown", "Markdown"),
        Msg::FormatText => ("Text", "Texte"),
        Msg::FormatJson => ("JSON", "JSON"),
        Msg::DropTitle => (
            "Drop PDFs here or click to browse",
            "Déposez vos PDF ici ou cliquez pour les choisir",
        ),
        Msg::StateWaiting => ("Waiting", "En attente"),
        Msg::StateConverting => ("Converting…", "Conversion en cours…"),
        Msg::StateDone => ("Done", "Terminé"),
        Msg::StateFailed => ("Failed", "Échec"),
        Msg::ShowDetails => ("Details", "Détails"),
        Msg::OpenFolder => ("Open folder", "Ouvrir le dossier"),
        Msg::ClearFinished => ("Clear finished", "Effacer les fichiers terminés"),
        Msg::MenuSettings => ("Settings", "Réglages"),
        Msg::MenuHelp => ("Help", "Aide"),
        Msg::MenuDemo => ("Show demo", "Visite guidée"),
        Msg::EngineChecking => ("Checking LiteParse…", "Vérification de LiteParse…"),
        Msg::LitMissingTitle => (
            "LiteParse (`lit`) was not found",
            "LiteParse (`lit`) est introuvable",
        ),
        Msg::LitMissingBody => (
            "Install it with `cargo install liteparse`, or set its path in the settings.",
            "Installez-le avec `cargo install liteparse`, ou indiquez son emplacement dans les réglages.",
        ),
        Msg::LitNotLiteParse => (
            "The `lit` found on this computer is not LiteParse (it may be LLVM's test tool). \
             Set the LiteParse path in the settings.",
            "Le programme `lit` trouvé sur cet ordinateur n'est pas LiteParse (il peut s'agir de \
             l'outil de test de LLVM). Indiquez l'emplacement de LiteParse dans les réglages.",
        ),
        Msg::ModelMissingTitle => (
            "The OCRia-nano model is not installed",
            "Le modèle OCRia-nano n'est pas installé",
        ),
        Msg::ModelMissingBody => (
            "It is downloaded once (about 90 MB) and then works offline.",
            "Il est téléchargé une seule fois (environ 90 Mo), puis fonctionne hors connexion.",
        ),
        Msg::ModelIncomplete => (
            "The OCRia-nano model is incomplete. Install it again.",
            "Le modèle OCRia-nano est incomplet. Installez-le de nouveau.",
        ),
        Msg::InstallModel => (
            "Install the OCRia-nano model",
            "Installer le modèle OCRia-nano",
        ),
        Msg::Installing => ("Installing OCRia-nano…", "Installation d'OCRia-nano…"),
        Msg::InstallFailed => ("Installation failed", "Échec de l'installation"),
        Msg::Retry => ("Retry", "Réessayer"),
        Msg::InstallLiteParseTitle => ("Install LiteParse?", "Installer LiteParse\u{a0}?"),
        Msg::InstallLiteParseIntro => (
            "OCRia-nano needs LiteParse (its `lit` command), which is not installed on this \
             computer. The app can install it for you by running this command:",
            "OCRia-nano a besoin de LiteParse (sa commande `lit`), qui n'est pas installé sur \
             cet ordinateur. L'application peut l'installer pour vous en lançant cette \
             commande\u{a0}:",
        ),
        Msg::InstallLiteParseNeeds => (
            "It downloads components from crates.io and github.com and compiles them on this \
             computer: an internet connection is required and it can take several minutes. It \
             also needs Rust (the `cargo` command), CMake and a C++ compiler (on Windows, the \
             Microsoft C++ Build Tools).",
            "Elle télécharge des composants depuis crates.io et github.com et les compile sur \
             cet ordinateur\u{a0}: une connexion à Internet est nécessaire et cela peut \
             prendre plusieurs minutes. Il faut aussi Rust (la commande `cargo`), CMake et un \
             compilateur C++ (sous Windows, les Microsoft C++ Build Tools).",
        ),
        Msg::InstallLiteParseNothingElse => (
            "LiteParse is installed for your user account only. Its `lit` goes to the `bin` \
             folder of cargo, and the components it downloads are kept in cache folders of your \
             user profile. The build also uses a temporary folder. Nothing else on this \
             computer is changed.",
            "LiteParse est installé pour votre compte utilisateur uniquement. Sa commande `lit` \
             va dans le dossier `bin` de cargo, et les composants téléchargés sont gardés dans \
             des dossiers de cache de votre profil utilisateur. La compilation utilise aussi un \
             dossier temporaire. Rien d'autre n'est modifié sur cet ordinateur.",
        ),
        Msg::InstallLiteParseConfirm => ("Install", "Installer"),
        Msg::InstallLiteParse => ("Install LiteParse", "Installer LiteParse"),
        Msg::InstallLiteParseLater => ("Not now", "Pas maintenant"),
        Msg::InstallingLiteParse => (
            "Installing LiteParse… this can take several minutes",
            "Installation de LiteParse… cela peut prendre plusieurs minutes",
        ),
        Msg::CancelInstall => ("Cancel", "Annuler"),
        Msg::LiteParseInstallFailed => (
            "LiteParse could not be installed",
            "LiteParse n'a pas pu être installé",
        ),
        Msg::LiteParseThreadFailed => (
            "The installation could not be started.",
            "L'installation n'a pas pu démarrer.",
        ),
        Msg::CargoMissingTitle => (
            "Rust is required to install LiteParse",
            "Rust est nécessaire pour installer LiteParse",
        ),
        Msg::CargoMissingBody => (
            "The `cargo` command was not found on this computer. Install Rust, which provides \
             it, then click Retry.",
            "La commande `cargo` est introuvable sur cet ordinateur. Installez Rust, qui la \
             fournit, puis cliquez sur Réessayer.",
        ),
        Msg::ErrDestinationMissing => (
            "The destination folder does not exist.",
            "Le dossier de destination n'existe pas.",
        ),
        Msg::ErrSpawn => (
            "LiteParse could not be started.",
            "LiteParse n'a pas pu être lancé.",
        ),
        Msg::ErrExit => (
            "LiteParse reported an error.",
            "LiteParse a signalé une erreur.",
        ),
        Msg::ErrMissingOutput => (
            "LiteParse finished without writing the output file.",
            "LiteParse s'est terminé sans écrire le fichier de sortie.",
        ),
        Msg::ErrLitUnavailable => (
            "LiteParse is not available. Check the engine status in the settings.",
            "LiteParse n'est pas disponible. Vérifiez l'état du moteur dans les réglages.",
        ),
        Msg::InstallThreadFailed => (
            "The download could not be started.",
            "Le téléchargement n'a pas pu démarrer.",
        ),
        Msg::ErrorDetailsHeading => ("Details from LiteParse", "Détails fournis par LiteParse"),
        Msg::SettingsTitle => ("Settings", "Réglages"),
        Msg::SetParallelism => ("Parallel conversions", "Conversions en parallèle"),
        Msg::SetMaxFiles => ("Maximum PDFs at once", "Nombre maximal de PDF à la fois"),
        Msg::SetOcrLanguage => ("OCR language", "Langue de l'OCR"),
        Msg::SetTargetPages => ("Pages to convert", "Pages à convertir"),
        Msg::SetTargetPagesHint => (
            "Empty = all pages. Example: 1-5,10",
            "Vide = toutes les pages. Exemple : 1-5,10",
        ),
        Msg::SetPassword => ("PDF password", "Mot de passe du PDF"),
        Msg::SetPasswordHint => (
            "Kept in memory only, never saved.",
            "Conservé en mémoire uniquement, jamais enregistré.",
        ),
        Msg::SetLitPath => ("LiteParse executable", "Exécutable LiteParse"),
        Msg::SetLitPathAuto => ("Automatic", "Automatique"),
        Msg::Browse => ("Browse…", "Parcourir…"),
        Msg::SetLanguage => ("Language", "Langue"),
        Msg::SetAppearance => ("Appearance", "Apparence"),
        Msg::SetAppearanceHint => (
            "System follows the operating system's light or dark mode, and uses dark when it \
             cannot tell.",
            "Système suit le thème clair ou sombre du système d'exploitation, et utilise le \
             thème sombre quand il ne peut pas le déterminer.",
        ),
        Msg::ThemeLight => ("Light", "Clair"),
        Msg::ThemeDark => ("Dark", "Sombre"),
        Msg::ThemeSystem => ("System", "Système"),
        Msg::EngineStatus => ("Engine", "Moteur"),
        Msg::ModelInstalled => ("OCRia-nano model installed", "Modèle OCRia-nano installé"),
        Msg::InvalidValue => ("Invalid value", "Valeur invalide"),
        Msg::Close => ("Close", "Fermer"),
        Msg::HelpTitle => ("Help", "Aide"),
        Msg::HelpFullGuide => (
            "Read the full user guide",
            "Lire le guide d'utilisation complet",
        ),
        Msg::HelpHowTitle => ("How it works", "Fonctionnement"),
        Msg::HelpHowBody => (
            "Drop one or more PDFs on the window, or click the drop zone to pick them. \
             Choose the output format and the destination folder first: they apply to the \
             files you add afterwards. Conversion starts right away, in the order the files \
             were added, two at a time by default. Everything runs on this computer, and no \
             document is sent over the network.",
            "Déposez un ou plusieurs PDF sur la fenêtre, ou cliquez sur la zone de dépôt pour \
             les choisir. Choisissez d'abord le format de sortie et le dossier de destination : \
             ils s'appliquent aux fichiers ajoutés ensuite. La conversion démarre aussitôt, dans \
             l'ordre d'ajout, deux fichiers à la fois par défaut. Tout s'exécute sur cet \
             ordinateur, et aucun document n'est envoyé sur le réseau.",
        ),
        Msg::HelpInstallTitle => (
            "Installing LiteParse and the model",
            "Installer LiteParse et le modèle",
        ),
        Msg::HelpInstallBody => (
            "The app needs LiteParse and its `lit` command. When it is missing, click \"Install \
             LiteParse\" in the app: after you confirm, the app runs `cargo install liteparse \
             --version =2.26.0 --locked` for you. This downloads components from crates.io and \
             github.com and compiles them, so it needs an internet connection, Rust, CMake and \
             a C++ compiler, and can take several minutes. You can run the same command in a \
             terminal instead.\n\
             The OCRia-nano model is a second download (about 90 MB). Click \"Install the \
             OCRia-nano model\" in the app, or run `lit models pull ocria-nano` in a terminal.\n\
             LiteParse and the model are each downloaded once: afterwards, conversions work \
             offline.",
            "L'application a besoin de LiteParse et de sa commande `lit`. S'il est absent, \
             cliquez sur «\u{a0}Installer LiteParse\u{a0}» dans l'application\u{a0}: après \
             votre confirmation, elle lance pour vous `cargo install liteparse --version \
             =2.26.0 --locked`. Cela télécharge des composants depuis crates.io et \
             github.com et les compile\u{a0}: il faut donc une connexion à Internet, Rust, \
             CMake et un compilateur C++, et cela peut prendre plusieurs minutes. Vous pouvez \
             lancer cette même commande dans un terminal.\n\
             Le modèle OCRia-nano est un second téléchargement (environ 90 Mo). Cliquez sur \
             «\u{a0}Installer le modèle OCRia-nano\u{a0}» dans l'application, ou lancez \
             `lit models pull ocria-nano` dans un terminal.\n\
             LiteParse et le modèle se téléchargent chacun une seule fois\u{a0}: ensuite, les \
             conversions fonctionnent hors connexion.",
        ),
        Msg::HelpFormatsTitle => ("Output formats", "Formats de sortie"),
        Msg::HelpFormatsBody => (
            "Markdown: structured text with headings and tables. This is the default.\n\
             Text: plain text, without formatting.\n\
             JSON: the text together with its position on the page.",
            "Markdown : texte structuré, avec titres et tableaux. C'est le format par défaut.\n\
             Texte : texte brut, sans mise en forme.\n\
             JSON : le texte accompagné de sa position dans la page.",
        ),
        Msg::HelpSettingsTitle => ("Settings explained", "Les réglages en détail"),
        Msg::HelpSettingsBody => (
            "Format: Markdown, Text or JSON.\n\
             Destination: the folder where results are written. An existing file is never \
             overwritten: a number is added to the name instead, such as report (1).md.\n\
             Parallel conversions: how many PDFs are converted at the same time, from 1 to 16 \
             (default 2).\n\
             Maximum PDFs at once: how many PDFs can be waiting or running together, from 1 to \
             500 (default 10).\n\
             OCR language: the language code passed to LiteParse (default eng). OCRia-nano \
             picks the script of each line by itself, so this value currently has no effect on \
             the result.\n\
             Pages to convert: empty for all pages, or a list such as 1-5,10.\n\
             PDF password: used for password-protected PDFs. Kept in memory only, never saved.\n\
             LiteParse executable: leave it on Automatic to find `lit` on the PATH or in the \
             `bin` folders of cargo, or browse to the file.\n\
             Language: English or Français, applied immediately.\n\
             Appearance: Light, Dark or System, applied immediately.\n\
             Format, destination, OCR language, pages and password apply to the files you add \
             afterwards. The other settings apply immediately; a new number of parallel \
             conversions takes effect from the next file that starts, and running conversions \
             are not interrupted.",
            "Format : Markdown, Texte ou JSON.\n\
             Destination : le dossier où les résultats sont enregistrés. Un fichier existant \
             n'est jamais écrasé : un numéro est ajouté au nom, par exemple rapport (1).md.\n\
             Conversions en parallèle : nombre de PDF convertis en même temps, de 1 à 16 \
             (2 par défaut).\n\
             Nombre maximal de PDF à la fois : nombre de PDF pouvant attendre ou être convertis \
             ensemble, de 1 à 500 (10 par défaut).\n\
             Langue de l'OCR : le code de langue transmis à LiteParse (eng par défaut). \
             OCRia-nano choisit lui-même l'écriture de chaque ligne : cette valeur n'a pour \
             l'instant aucun effet sur le résultat.\n\
             Pages à convertir : vide pour toutes les pages, ou une liste comme 1-5,10.\n\
             Mot de passe du PDF : sert pour les PDF protégés par mot de passe. Conservé en \
             mémoire uniquement, jamais enregistré.\n\
             Exécutable LiteParse\u{a0}: laissez «\u{a0}Automatique\u{a0}» pour trouver `lit` dans \
             le PATH ou dans les dossiers `bin` de cargo, ou indiquez son emplacement.\n\
             Langue : English ou Français, appliquée immédiatement.\n\
             Apparence : Clair, Sombre ou Système, appliquée immédiatement.\n\
             Le format, la destination, la langue de l'OCR, les pages et le mot de passe \
             s'appliquent aux fichiers que vous ajoutez ensuite. Les autres réglages \
             s'appliquent immédiatement ; un nouveau nombre de conversions en parallèle prend \
             effet dès le prochain fichier lancé, sans interrompre les conversions en cours.",
        ),
        Msg::HelpTroubleTitle => ("Troubleshooting", "Dépannage"),
        Msg::HelpTroubleBody => (
            "LiteParse (`lit`) was not found: click \"Install LiteParse\" in the app, install it \
             yourself with `cargo install liteparse`, or set its path in the settings. If the \
             app says the `lit` it found is not LiteParse (on Ubuntu, LLVM ships an unrelated \
             tool with the same name), install LiteParse the same way, or set the LiteParse \
             path in the settings.\n\
             The OCRia-nano model is not installed: click \"Install the OCRia-nano model\". An \
             internet connection is needed this once.\n\
             A PDF is password-protected: enter its password in the settings, then add the file \
             again.\n\
             A conversion failed: open the details of the failed file to read the message from \
             LiteParse.",
            "LiteParse (`lit`) est introuvable\u{a0}: cliquez sur «\u{a0}Installer LiteParse\u{a0}» \
             dans l'application, installez-le vous-même avec `cargo install liteparse`, ou \
             indiquez son emplacement dans les réglages. Si l'application signale que le `lit` \
             trouvé n'est pas LiteParse (sous Ubuntu, LLVM fournit un outil sans rapport qui \
             porte le même nom), installez LiteParse de la même façon, ou indiquez son \
             emplacement dans les réglages.\n\
             Le modèle OCRia-nano n'est pas installé : cliquez sur « Installer le modèle \
             OCRia-nano ». Une connexion à Internet n'est nécessaire que cette fois-là.\n\
             Un PDF est protégé par mot de passe : saisissez son mot de passe dans les réglages, \
             puis ajoutez de nouveau le fichier.\n\
             Une conversion a échoué : ouvrez les détails du fichier en échec pour lire le \
             message de LiteParse (en anglais).",
        ),
        Msg::TourDropZone => (
            "Drop your PDFs here, or click to browse.",
            "Déposez vos PDF ici, ou cliquez pour les choisir.",
        ),
        Msg::TourFormat => (
            "Choose Markdown, Text or JSON.",
            "Choisissez Markdown, Texte ou JSON.",
        ),
        Msg::TourDestination => (
            "Pick the folder where results are written.",
            "Choisissez le dossier où les résultats sont enregistrés.",
        ),
        Msg::TourMenu => (
            "Settings, help and this tour live here.",
            "Les réglages, l'aide et cette visite guidée se trouvent ici.",
        ),
        Msg::TourBack => ("Back", "Précédent"),
        Msg::TourNext => ("Next", "Suivant"),
        Msg::TourSkip => ("Skip", "Passer"),
        Msg::TourFinish => ("Finish", "Terminer"),
    };
    match lang {
        Lang::En => en,
        Lang::Fr => fr,
    }
}

/// Picks the singular noun for exactly one, the plural otherwise.
///
/// No caller passes 0 (the file limit is at least 1 and an empty summary returns early), so
/// French, which treats 0 as singular, needs no special case.
fn noun(n: usize, singular: &'static str, plural: &'static str) -> &'static str {
    if n == 1 { singular } else { plural }
}

/// The file limit hint shown in the drop zone, e.g. `up to 10 files at once`.
pub fn up_to_files(lang: Lang, n: usize) -> String {
    match lang {
        Lang::En => format!("up to {n} {} at once", noun(n, "file", "files")),
        Lang::Fr => format!("jusqu'à {n} {} à la fois", noun(n, "fichier", "fichiers")),
    }
}

/// The transient notice after files were refused, listing only the non-zero
/// reasons, e.g. `3 files ignored: 2 not PDF, 1 over the limit`.
///
/// Returns an empty string when nothing was ignored.
pub fn ignored_summary(lang: Lang, not_pdf: usize, duplicates: usize, over_limit: usize) -> String {
    let total = not_pdf + duplicates + over_limit;
    if total == 0 {
        return String::new();
    }
    let reasons = [
        (not_pdf, "not PDF", "non PDF"),
        (duplicates, "already in the list", "déjà dans la liste"),
        (over_limit, "over the limit", "au-delà de la limite"),
    ]
    .into_iter()
    .filter(|&(n, _, _)| n > 0)
    .map(|(n, en, fr)| match lang {
        Lang::En => format!("{n} {en}"),
        Lang::Fr => format!("{n} {fr}"),
    })
    .collect::<Vec<_>>()
    .join(", ");
    match lang {
        Lang::En => format!(
            "{total} {} ignored: {reasons}",
            noun(total, "file", "files")
        ),
        Lang::Fr => format!(
            "{total} {} {} : {reasons}",
            noun(total, "fichier", "fichiers"),
            noun(total, "ignoré", "ignorés")
        ),
    }
}

/// The demo tour step counter, e.g. `2 / 4`.
pub fn tour_counter(_lang: Lang, step: usize, total: usize) -> String {
    format!("{step} / {total}")
}

/// The engine status line when LiteParse was found, e.g. `LiteParse found (version 2.26.0)`.
pub fn lit_found(lang: Lang, version: &str) -> String {
    match lang {
        Lang::En => format!("LiteParse found (version {version})"),
        Lang::Fr => format!("LiteParse détecté (version {version})"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::install::install_command_line;

    #[test]
    fn french_locales_map_to_fr() {
        for l in ["fr", "fr-FR", "fr_CA", "FR-be"] {
            assert_eq!(lang_from_locale(Some(l)), Lang::Fr, "{l}");
        }
    }

    #[test]
    fn other_locales_map_to_en() {
        for l in [
            Some("en-US"),
            Some("de-DE"),
            Some("frisian"),
            Some(""),
            None,
        ] {
            assert_eq!(lang_from_locale(l), Lang::En, "{l:?}");
        }
    }

    #[test]
    fn messages_differ_between_languages() {
        assert_eq!(t(Lang::En, Msg::MenuSettings), "Settings");
        assert_eq!(t(Lang::Fr, Msg::MenuSettings), "Réglages");
    }

    #[test]
    fn up_to_files_counts() {
        assert_eq!(up_to_files(Lang::En, 10), "up to 10 files at once");
        assert_eq!(up_to_files(Lang::Fr, 10), "jusqu'à 10 fichiers à la fois");
    }

    #[test]
    fn up_to_files_singular() {
        assert_eq!(up_to_files(Lang::En, 1), "up to 1 file at once");
        assert_eq!(up_to_files(Lang::Fr, 1), "jusqu'à 1 fichier à la fois");
    }

    #[test]
    fn ignored_summary_lists_only_non_zero_reasons() {
        assert_eq!(
            ignored_summary(Lang::En, 2, 0, 1),
            "3 files ignored: 2 not PDF, 1 over the limit"
        );
        assert_eq!(
            ignored_summary(Lang::En, 0, 1, 0),
            "1 file ignored: 1 already in the list"
        );
    }

    #[test]
    fn ignored_summary_in_french() {
        assert_eq!(
            ignored_summary(Lang::Fr, 2, 0, 1),
            "3 fichiers ignorés\u{a0}: 2 non PDF, 1 au-delà de la limite"
        );
        assert_eq!(
            ignored_summary(Lang::Fr, 0, 1, 0),
            "1 fichier ignoré\u{a0}: 1 déjà dans la liste"
        );
    }

    #[test]
    fn ignored_summary_is_empty_when_nothing_was_ignored() {
        assert_eq!(ignored_summary(Lang::En, 0, 0, 0), "");
        assert_eq!(ignored_summary(Lang::Fr, 0, 0, 0), "");
    }

    #[test]
    fn tour_counter_format() {
        assert_eq!(tour_counter(Lang::En, 2, 4), "2 / 4");
        assert_eq!(tour_counter(Lang::Fr, 2, 4), "2 / 4");
    }

    #[test]
    fn lit_found_mentions_the_version() {
        assert_eq!(
            lit_found(Lang::En, "2.26.0"),
            "LiteParse found (version 2.26.0)"
        );
        assert_eq!(
            lit_found(Lang::Fr, "2.26.0"),
            "LiteParse détecté (version 2.26.0)"
        );
    }

    #[test]
    fn language_names_are_native() {
        assert_eq!(Lang::ALL, [Lang::En, Lang::Fr]);
        assert_eq!(Lang::En.native_name(), "English");
        assert_eq!(Lang::Fr.native_name(), "Français");
    }

    #[test]
    fn default_language_is_english() {
        assert_eq!(Lang::default(), Lang::En);
    }

    #[test]
    fn lang_serde_is_lowercase() {
        #[derive(serde::Serialize, serde::Deserialize)]
        struct W {
            l: Lang,
        }
        assert_eq!(
            toml::to_string(&W { l: Lang::Fr }).unwrap().trim(),
            r#"l = "fr""#
        );
        assert_eq!(toml::from_str::<W>(r#"l = "en""#).unwrap().l, Lang::En);
    }

    /// Declares `ALL_MSGS`, every key of the catalogue, and `every_key_is_listed` from one list.
    /// The `match` in the latter has no wildcard arm: a new `Msg` variant does not compile until
    /// it is named in the `catalogue_keys!` call below, so `ALL_MSGS` cannot silently miss it.
    /// Translation completeness itself is enforced by the exhaustive `match` in `t`.
    macro_rules! catalogue_keys {
        ($($key:ident),* $(,)?) => {
            const ALL_MSGS: &[Msg] = &[$(Msg::$key),*];

            fn every_key_is_listed(msg: Msg) {
                match msg {
                    $(Msg::$key)|* => {}
                }
            }
        };
    }

    catalogue_keys!(
        AppTitle,
        FormatLabel,
        DestinationLabel,
        FormatMarkdown,
        FormatText,
        FormatJson,
        DropTitle,
        StateWaiting,
        StateConverting,
        StateDone,
        StateFailed,
        ShowDetails,
        OpenFolder,
        ClearFinished,
        MenuSettings,
        MenuHelp,
        MenuDemo,
        EngineChecking,
        LitMissingTitle,
        LitMissingBody,
        LitNotLiteParse,
        ModelMissingTitle,
        ModelMissingBody,
        ModelIncomplete,
        InstallModel,
        Installing,
        InstallFailed,
        Retry,
        InstallLiteParseTitle,
        InstallLiteParseIntro,
        InstallLiteParseNeeds,
        InstallLiteParseNothingElse,
        InstallLiteParseConfirm,
        InstallLiteParse,
        InstallLiteParseLater,
        InstallingLiteParse,
        CancelInstall,
        LiteParseInstallFailed,
        LiteParseThreadFailed,
        CargoMissingTitle,
        CargoMissingBody,
        ErrDestinationMissing,
        ErrSpawn,
        ErrExit,
        ErrMissingOutput,
        ErrLitUnavailable,
        InstallThreadFailed,
        ErrorDetailsHeading,
        SettingsTitle,
        SetParallelism,
        SetMaxFiles,
        SetOcrLanguage,
        SetTargetPages,
        SetTargetPagesHint,
        SetPassword,
        SetPasswordHint,
        SetLitPath,
        SetLitPathAuto,
        Browse,
        SetLanguage,
        SetAppearance,
        SetAppearanceHint,
        ThemeLight,
        ThemeDark,
        ThemeSystem,
        EngineStatus,
        ModelInstalled,
        InvalidValue,
        Close,
        HelpTitle,
        HelpFullGuide,
        HelpHowTitle,
        HelpHowBody,
        HelpInstallTitle,
        HelpInstallBody,
        HelpFormatsTitle,
        HelpFormatsBody,
        HelpSettingsTitle,
        HelpSettingsBody,
        HelpTroubleTitle,
        HelpTroubleBody,
        TourDropZone,
        TourFormat,
        TourDestination,
        TourMenu,
        TourBack,
        TourNext,
        TourSkip,
        TourFinish
    );

    /// Keys whose text is legitimately the same in both languages.
    const SAME_IN_BOTH: &[Msg] = &[
        Msg::AppTitle,
        Msg::FormatLabel,
        Msg::DestinationLabel,
        Msg::FormatMarkdown,
        Msg::FormatJson,
    ];

    #[test]
    fn all_msgs_lists_every_key_once_in_declaration_order() {
        for (position, &msg) in ALL_MSGS.iter().enumerate() {
            every_key_is_listed(msg);
            assert_eq!(
                msg as usize, position,
                "{msg:?} is out of order or repeated"
            );
        }
    }

    #[test]
    fn no_message_is_empty_and_none_is_left_untranslated() {
        for &msg in ALL_MSGS {
            let (en, fr) = (t(Lang::En, msg), t(Lang::Fr, msg));
            assert!(!en.trim().is_empty(), "{msg:?} is empty in English");
            assert!(!fr.trim().is_empty(), "{msg:?} is empty in French");
            if !SAME_IN_BOTH.contains(&msg) {
                assert_ne!(en, fr, "{msg:?} is not translated");
            }
        }
    }

    #[test]
    fn help_settings_body_separates_snapshotted_settings_from_live_ones() {
        let en = t(Lang::En, Msg::HelpSettingsBody);
        assert!(en.contains(
            "Format, destination, OCR language, pages and password apply to the files you add \
             afterwards."
        ));
        assert!(!en.contains("Changes apply to the files you add afterwards"));
        let fr = t(Lang::Fr, Msg::HelpSettingsBody);
        assert!(fr.contains(
            "Le format, la destination, la langue de l'OCR, les pages et le mot de passe \
             s'appliquent aux fichiers que vous ajoutez ensuite."
        ));
        assert!(!fr.contains("Les modifications s'appliquent"));
    }

    #[test]
    fn commands_are_kept_verbatim_in_both_languages() {
        for lang in Lang::ALL {
            assert!(
                t(lang, Msg::LitMissingBody).contains("`cargo install liteparse`"),
                "{lang:?}"
            );
            // The help gives the very command the app runs, with its pinned version.
            let command = format!("`{}`", install_command_line());
            assert!(
                t(lang, Msg::HelpInstallBody).contains(&command),
                "{lang:?}: {command} is missing from the help"
            );
            assert!(
                t(lang, Msg::HelpInstallBody).contains("`lit models pull ocria-nano`"),
                "{lang:?}"
            );
        }
    }

    #[test]
    fn the_install_help_names_the_buttons_and_says_that_each_part_is_a_download() {
        for lang in Lang::ALL {
            let help = t(lang, Msg::HelpInstallBody);
            // The help names the buttons the way the screen does.
            for button in [Msg::InstallLiteParse, Msg::InstallModel] {
                let label = t(lang, button);
                assert!(
                    help.contains(label),
                    "{lang:?}: {label:?} is not in {help:?}"
                );
            }
            // LiteParse is a download too: the model is no longer "the only download".
            for stale in ["only download", "seul téléchargement"] {
                assert!(!help.contains(stale), "{lang:?}: {stale:?} is stale");
            }
            // The build downloads from both hosts, as the dialog says.
            for host in ["crates.io", "github.com"] {
                assert!(help.contains(host), "{lang:?}: {host} is not in {help:?}");
            }
        }
        let (en, fr) = (
            t(Lang::En, Msg::HelpInstallBody),
            t(Lang::Fr, Msg::HelpInstallBody),
        );
        assert!(en.contains("LiteParse and the model are each downloaded once"));
        assert!(en.contains("conversions work offline"));
        assert!(fr.contains("LiteParse et le modèle se téléchargent chacun une seule fois"));
        assert!(fr.contains("conversions fonctionnent hors connexion"));
    }

    #[test]
    fn the_troubleshooting_help_points_to_the_install_button_for_both_banners() {
        for lang in Lang::ALL {
            let help = t(lang, Msg::HelpTroubleBody);
            let button = t(lang, Msg::InstallLiteParse);
            // "Not found" and "not LiteParse" banners both have the button; the manual command
            // stays for those who prefer a terminal.
            assert!(
                help.contains(button),
                "{lang:?}: {button:?} is not in {help:?}"
            );
            assert!(help.contains("`cargo install liteparse`"), "{lang:?}");
        }
        assert!(t(Lang::En, Msg::HelpTroubleBody).contains("install LiteParse the same way"));
        assert!(t(Lang::Fr, Msg::HelpTroubleBody).contains("installez LiteParse de la même façon"));
    }

    #[test]
    fn the_automatic_lookup_is_described_as_the_path_and_the_folders_of_cargo() {
        let (en, fr) = (
            t(Lang::En, Msg::SetLitPathAuto),
            t(Lang::Fr, Msg::SetLitPathAuto),
        );
        // The label does not claim a PATH-only lookup.
        assert_eq!((en, fr), ("Automatic", "Automatique"));
        assert!(t(Lang::En, Msg::HelpSettingsBody).contains(&format!(
            "leave it on {en} to find `lit` on the PATH or in the `bin` folders of cargo"
        )));
        assert!(t(Lang::Fr, Msg::HelpSettingsBody).contains(&format!(
            "laissez «\u{a0}{fr}\u{a0}» pour trouver `lit` dans le PATH ou dans les dossiers \
             `bin` de cargo"
        )));
    }

    #[test]
    fn french_punctuation_never_starts_a_line() {
        // French sets ':' ';' '?' '!' and the inside of « » apart by a space that must not break.
        let breaking = [" :", " ;", " ?", " !", "« ", " »"];
        let mut texts: Vec<String> = ALL_MSGS
            .iter()
            .map(|&m| t(Lang::Fr, m).to_owned())
            .collect();
        texts.push(ignored_summary(Lang::Fr, 1, 1, 1));
        for text in texts {
            for bad in breaking {
                assert!(!text.contains(bad), "{bad:?} breaks a line in {text:?}");
            }
        }
    }

    #[test]
    fn the_non_breaking_space_is_used_where_french_needs_it() {
        let fr = |m| t(Lang::Fr, m);
        assert!(fr(Msg::SetTargetPagesHint).contains("Exemple\u{a0}: 1-5,10"));
        assert!(fr(Msg::HelpInstallBody).contains("«\u{a0}Installer le modèle OCRia-nano\u{a0}»"));
    }

    #[test]
    fn exact_french_wording_of_the_tour_and_of_the_list() {
        let fr = |m| t(Lang::Fr, m);
        // One term for the tour, in the menu, in its last step and in the guide.
        assert_eq!(fr(Msg::MenuDemo), "Visite guidée");
        assert_eq!(
            fr(Msg::TourMenu),
            "Les réglages, l'aide et cette visite guidée se trouvent ici."
        );
        assert_eq!(fr(Msg::ClearFinished), "Effacer les fichiers terminés");
    }

    #[test]
    fn the_appearance_setting_is_named_and_explained_in_both_languages() {
        let en = |m| t(Lang::En, m);
        assert_eq!(en(Msg::SetAppearance), "Appearance");
        assert_eq!(
            [Msg::ThemeLight, Msg::ThemeDark, Msg::ThemeSystem].map(en),
            ["Light", "Dark", "System"]
        );
        let fr = |m| t(Lang::Fr, m);
        assert_eq!(fr(Msg::SetAppearance), "Apparence");
        assert_eq!(
            [Msg::ThemeLight, Msg::ThemeDark, Msg::ThemeSystem].map(fr),
            ["Clair", "Sombre", "Système"]
        );
        // The help text says what "System" does when the operating system does not say.
        assert!(en(Msg::SetAppearanceHint).contains("System follows the operating system"));
        assert!(en(Msg::SetAppearanceHint).contains("dark"));
        assert!(
            fr(Msg::SetAppearanceHint)
                .contains("Système suit le thème clair ou sombre du système d'exploitation")
        );
        assert!(
            fr(Msg::SetAppearanceHint)
                .contains("utilise le thème sombre quand il ne peut pas le déterminer")
        );
        // The help lists the setting among the others, and says it applies at once.
        assert!(
            en(Msg::HelpSettingsBody)
                .contains("Appearance: Light, Dark or System, applied immediately.")
        );
        assert!(
            fr(Msg::HelpSettingsBody)
                .contains("Apparence : Clair, Sombre ou Système, appliquée immédiatement.")
        );
    }

    #[test]
    fn exact_english_texts_used_by_the_ui_tests() {
        let en = |m| t(Lang::En, m);
        assert_eq!(en(Msg::DropTitle), "Drop PDFs here or click to browse");
        assert_eq!(en(Msg::LitMissingTitle), "LiteParse (`lit`) was not found");
        assert_eq!(en(Msg::InstallModel), "Install the OCRia-nano model");
        assert_eq!(en(Msg::StateConverting), "Converting…");
        assert_eq!(en(Msg::SetTargetPages), "Pages to convert");
        assert_eq!(en(Msg::InvalidValue), "Invalid value");
        assert_eq!(en(Msg::HelpHowTitle), "How it works");
        assert_eq!(
            en(Msg::TourDropZone),
            "Drop your PDFs here, or click to browse."
        );
        assert_eq!(en(Msg::TourMenu), "Settings, help and this tour live here.");
        assert_eq!(en(Msg::TourFinish), "Finish");
    }

    #[test]
    fn the_install_dialog_and_banners_are_worded_in_both_languages() {
        let en = |m| t(Lang::En, m);
        let fr = |m| t(Lang::Fr, m);
        assert_eq!(en(Msg::InstallLiteParseTitle), "Install LiteParse?");
        assert_eq!(fr(Msg::InstallLiteParseTitle), "Installer LiteParse\u{a0}?");
        assert_eq!(en(Msg::InstallLiteParseConfirm), "Install");
        assert_eq!(fr(Msg::InstallLiteParseConfirm), "Installer");
        assert_eq!(en(Msg::InstallLiteParse), "Install LiteParse");
        assert_eq!(fr(Msg::InstallLiteParse), "Installer LiteParse");
        assert_eq!(en(Msg::InstallLiteParseLater), "Not now");
        // The answer is final (the dialog never comes back): the label promises no reminder.
        assert_eq!(fr(Msg::InstallLiteParseLater), "Pas maintenant");
        assert_eq!(en(Msg::CancelInstall), "Cancel");
        assert_eq!(fr(Msg::CancelInstall), "Annuler");
        assert_eq!(
            en(Msg::CargoMissingTitle),
            "Rust is required to install LiteParse"
        );
        assert_eq!(
            fr(Msg::CargoMissingTitle),
            "Rust est nécessaire pour installer LiteParse"
        );
    }

    #[test]
    fn the_install_dialog_says_what_it_needs() {
        for lang in Lang::ALL {
            let needs = t(lang, Msg::InstallLiteParseNeeds);
            // The build scripts download from github.com too: a network that allows crates.io
            // only must be warned where the user consents.
            for word in [
                "crates.io",
                "github.com",
                "cargo",
                "CMake",
                "Microsoft C++ Build Tools",
            ] {
                assert!(
                    needs.contains(word),
                    "{lang:?}: {word} is missing from {needs:?}"
                );
            }
        }
    }

    #[test]
    fn the_consent_text_names_every_place_the_install_writes_to() {
        // `cargo install` writes more than the `bin` folder: the sentence the user validates
        // says so, as the user guide does.
        for (lang, words) in [
            (
                Lang::En,
                ["`bin` folder of cargo", "cache folders", "temporary folder"],
            ),
            (
                Lang::Fr,
                [
                    "dossier `bin` de cargo",
                    "dossiers de cache",
                    "dossier temporaire",
                ],
            ),
        ] {
            let text = t(lang, Msg::InstallLiteParseNothingElse);
            for word in words {
                assert!(
                    text.contains(word),
                    "{lang:?}: {word:?} is missing from {text:?}"
                );
            }
            assert!(!text.contains("only, in the"), "{lang:?}: {text:?}");
            assert!(!text.contains("uniquement, dans"), "{lang:?}: {text:?}");
        }
    }
}
