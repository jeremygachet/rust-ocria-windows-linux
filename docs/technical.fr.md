[English](technical.en.md) | Français

# Guide technique d'OCRia-nano Desktop

OCRia-nano Desktop est une application de bureau gratuite et locale qui convertit des PDF en Markdown, texte ou JSON avec OCRia-nano de LlamaIndex, sous Windows et Ubuntu. Elle est écrite en Rust avec [egui](https://github.com/emilk/egui) et appelle l'outil en ligne de commande `lit` de LiteParse pour chaque conversion. Ce guide s'adresse aux contributeurs : il décrit l'architecture, l'intégration de `lit`, la file d'attente, la compilation et les tests. Pour utiliser l'application, lisez le [guide d'utilisation](user-guide.fr.md).

## Comment l'application est-elle organisée ?

Un seul paquet Cargo contient une bibliothèque et un binaire minimal :

| Élément | Nom |
|---|---|
| Paquet | `ocria-nano-desktop` |
| Bibliothèque | `ocria_nano_desktop` |
| Binaire | `ocria-nano-desktop` (`src/main.rs`, uniquement l'amorçage d'eframe) |

Toute la logique vit dans la bibliothèque, ce qui permet aux tests de l'atteindre sans fenêtre. Les données circulent ainsi :

```
                       +---------------------------+
   dépôt / choix PDF ->|  ui (egui)                |
                       |  show(ui, &mut UiModel)   |
                       |  dessine, renvoie UiAction|
                       +-------------+-------------+
                                     | UiAction
                                     v
                       +---------------------------+        +---------------------+
                       |  OcriaApp (eframe::App)   | -----> |  engine::setup      |
                       |  effets de bord, réglages |        |  détecte lit, modèle|
                       +------+-------------+------+        +---------------------+
                              | submit      ^ JobEvent
                              v             | (canal mpsc)
                       +-------------+------+------+
                       |  Queue : FIFO + threads   |
                       |  de travail (un par job)  |
                       +-------------+-------------+
                                     | Converter::convert
                                     v
                       +---------------------------+
                       |  LitConverter             |
                       |  lance `lit parse ...`    |
                       |  en groupe de processus   |
                       +---------------------------+
```

Trois points de découplage rendent l'application testable :

- `Converter` est un trait à une seule méthode, `convert(&ConversionRequest, &CancelToken) -> Result<(), ConversionError>`. La file ne connaît que ce trait. Les tests utilisent un convertisseur factice ; la production utilise `LitConverter`.
- `build_args(&ConversionRequest) -> Vec<OsString>` est une fonction pure. `LitConverter` se limite à lancer le processus et à l'attendre.
- `AppState` contient les lignes de la liste, l'avis et l'état du moteur, et ne change que par de simples méthodes, sans fenêtre. `UiModel` l'enveloppe avec les réglages, les fenêtres ouvertes et la visite guidée. `show(ui, &mut UiModel)` dessine à partir de ce modèle et renvoie des valeurs `UiAction` ; hormis ce que l'utilisateur modifie dans la fenêtre des réglages, elle ne change rien. `OcriaApp`, dans `src/ui/app.rs`, exécute les effets de bord : file d'attente, vérifications du moteur, installation de LiteParse, téléchargement du modèle, boîtes de dialogue de fichiers et fichier de réglages.

## Où se trouve chaque module ?

| Chemin | Rôle |
|---|---|
| `src/main.rs` | Amorçage d'eframe : journal, taille de la fenêtre, préférence pour X11 sous Linux, `run_native` ; déclare `#![forbid(unsafe_code)]` |
| `src/lib.rs` | Déclaration des modules, `#![forbid(unsafe_code)]`, version du crate |
| `src/format.rs` | `OutputFormat` : valeur en ligne de commande et extension de fichier |
| `src/settings.rs` | `Settings`, valeurs par défaut, bornage, lecture et écriture TOML |
| `src/theme.rs` | `ThemeChoice`, la `Palette` de chaque thème, `apply`, `contrast_ratio` WCAG |
| `src/signals.rs` | Drapeau `TerminationRequest` et `watch` : SIGTERM, SIGINT et SIGHUP (Unix) |
| `src/intake.rs` | Admission des fichiers : filtrage, dédoublonnage et limite appliqués aux chemins déposés |
| `src/output_path.rs` | Chemin de sortie sans collision |
| `src/engine/mod.rs` | Trait `Converter`, `ConversionRequest`, `ConversionError`, `CancelToken` |
| `src/engine/process.rs` | `lit_command`, qui construit chaque commande `lit` ; exécution annulable d'un groupe de processus, fin de la sortie d'erreur |
| `src/engine/lit.rs` | `LitConverter` et `build_args` |
| `src/engine/search.rs` | `SearchPlaces` : où l'on cherche `cargo` et `lit` (le `PATH`, puis les dossiers `bin` de cargo) |
| `src/engine/setup.rs` | Détection de `lit` parmi ses candidats, état du modèle, téléchargement du modèle |
| `src/engine/install.rs` | `install_liteparse` : exécute `cargo install liteparse` ; `LITEPARSE_VERSION`, `InstallError` |
| `src/queue.rs` | File FIFO avec un ensemble borné de jobs en cours |
| `src/app_state.rs` | État indépendant de l'interface et ses réducteurs |
| `src/i18n.rs` | `Lang`, `Msg`, traductions, détection de la langue du système |
| `src/tour.rs` | Machine à états de la visite guidée et chronologie simulée |
| `src/ui/` | `mod.rs` (`show`, `UiModel`, `UiAction`), `app.rs` (`OcriaApp`), `drop_zone.rs`, `job_list.rs`, `engine_banner.rs`, `install_dialog.rs`, `settings_panel.rs`, `menu.rs`, `help.rs`, `dialog.rs`, `tour_overlay.rs` |
| `src/bin/fake_lit.rs` | Faux `lit` réservé aux tests et, copié sous le nom `cargo`, faux `cargo install` ; compilé avec la fonctionnalité `fake-lit` |
| `tests/` | Tests d'intégration et `tests/support/mod.rs` |

## Comment l'application appelle-t-elle `lit` ?

L'application ne construit jamais de commande shell. `build_args` renvoie une liste de valeurs `OsString` transmises telles quelles au processus : les chemins contenant des espaces, des accents ou des parenthèses parviennent donc à `lit` octet pour octet. Les arguments sont toujours :

```
lit parse <entrée> --format <markdown|text|json> -o <sortie>
    --ocr-backend ocria-nano --ocr-language <langue> --max-pages 100000
    [--image-mode off --keep-headers-footers] [--target-pages <pages>]
    [--password=<mot de passe>] -q
```

| Option | Signification |
|---|---|
| `--format` | `markdown`, `text` ou `json`, issu de `OutputFormat::cli_value` |
| `-o <fichier>` | Un seul fichier de sortie. `lit` l'écrit une fois, à la fin. |
| `--ocr-backend ocria-nano` | Toujours transmis ; les conversions fonctionnent donc hors ligne une fois le modèle installé |
| `--ocr-language` | Réglage `ocr_language`, `eng` par défaut. LiteParse 2.26.0 l'ignore avec le moteur OCRia-nano, qui choisit lui-même l'écriture de chaque ligne. |
| `--max-pages 100000` | Toujours transmis. `lit parse` s'arrête par défaut après 1000 pages, sans signaler les pages abandonnées : un PDF plus long finirait donc Terminé avec 1000 pages. 100000 dépasse de très loin n'importe quel document réel. |
| `--image-mode off` | Transmis seulement pour le Markdown. Par défaut, `lit` écrit des liens de substitution comme `![](img_p1_1.png)` vers des fichiers image qu'il ne crée qu'avec `--extract-images` : ce seraient des liens cassés. Les sorties texte et JSON ne contiennent pas de tels liens et ne reçoivent pas cette option. |
| `--keep-headers-footers` | Transmis seulement pour le Markdown. Par défaut, `lit` retire les textes qui se ressemblent en haut ou en bas de plusieurs pages, pris pour des en-têtes ou pieds de page répétés, avec le code de sortie 0 : un scan de deux pages intitulées « Facture numéro 2026-1 » et « Facture numéro 2026-2 » perd ses deux titres. Avec l'option, les vrais en-têtes et pieds de page répétés sont conservés eux aussi. Les sorties texte et JSON ne retirent jamais ces textes et ne reçoivent pas cette option. |
| `--target-pages` | Transmis seulement si le réglage n'est pas vide |
| `--password=<valeur>` | Transmis seulement si un mot de passe est défini, en un seul argument `--password=<valeur>` : l'analyseur d'options de `lit` lit une valeur séparée qui commence par `-` comme une option inconnue |
| `-q` | Mode silencieux |

L'application ne transmet jamais `--extract-images` : `lit` n'écrit donc que le fichier de sortie demandé, et l'application n'extrait aucune image. Ces options, ainsi que les valeurs `off`, `placeholder` et `embed` de `--image-mode`, ont été vérifiées dans le code source de LiteParse 2.26.0 (`src/main.rs`, `src/models.rs` et `src/markdown_layout/classify.rs` du crate `liteparse`).

### Comment l'application reconnaît-elle LiteParse et le modèle ?

- **Trouver `lit`.** `lit_candidates` dresse la liste des programmes qui peuvent être LiteParse, du meilleur au moins bon et chacun une fois : le fichier configuré s'il s'agit d'un fichier (un chemin configuré qui n'existe pas est écarté, sans erreur), chaque `lit` du `PATH`, dans l'ordre du `PATH` (`SearchPlaces::find_all_on_path`, construit sur le crate `which` : le `lit` de LLVM peut venir en premier et un lanceur de LiteParse plus loin), puis le `lit` des dossiers `bin` de cargo, `CARGO_HOME/bin` avant `~/.cargo/bin`. `detect_engine_in` les essaie dans cet ordre et le premier LiteParse l'emporte. Si aucun ne l'est, le résultat est `NotLiteParse` avec le premier programme qui a pu s'exécuter, ou `NotFound` quand aucun programme ne s'est exécuté. Un lanceur de bureau démarre souvent l'application sans le `PATH` du shell, d'où la recherche dans les dossiers de cargo.
- **Lancer `lit`.** `lit_command`, dans `src/engine/process.rs`, construit chaque commande `lit` : les interrogations, le téléchargement du modèle et la conversion. Sous Windows, `npm i -g @llamaindex/liteparse` installe `lit.cmd`, un fichier batch que seul un interpréteur de commandes peut exécuter. Pour ce fichier, `lit_command` exécute `node` avec `node_modules\@llamaindex\liteparse\dist\cli.js`, pris dans le dossier de `lit.cmd`, en utilisant le `node.exe` placé à côté s'il existe, sinon le `node` du `PATH`. Tout autre fichier `.cmd` ou `.bat` est refusé et donne `NotFound` : les chemins et le mot de passe ne passent donc jamais par un shell. Sous Linux, le `lit` de npm s'exécute directement.
- **D'où viennent les endroits.** `SearchPlaces` contient le `PATH`, `CARGO_HOME` et le dossier personnel sous forme de simples valeurs : les tests ne touchent donc jamais à l'environnement du processus. `OcriaApp` le construit une seule fois à partir de l'environnement, au démarrage : un `PATH` modifié ensuite n'est pas vu, mais les dossiers de cargo sont relistés à chaque vérification.
- **Distinguer LiteParse du `lit` de LLVM.** `probe_lit` exécute `lit --help` et exige l'un des `LITEPARSE_HELP_MARKERS` dans la sortie standard : « OSS document parsing tool » (compilation par cargo) ou « Fast, lightweight PDF and document parsing » (paquet npm). Elle exécute ensuite `lit --version` et en extrait la version (`lit 2.26.0`, ou `2.26.0` seul avec npm, donne `2.26.0`). Un programme qui ne peut pas s'exécuter donne `NotFound`, un programme sans aucune de ces mentions donne `NotLiteParse`.
- **État du modèle.** `model_status` exécute `lit models list` et confie la sortie standard à `parse_models_list`. Le modèle est prêt (`Installed`, avec sa version) quand une ligne commence par `ocria-nano@` et ne contient pas `(incomplete`. Si toutes ces lignes contiennent `(incomplete`, l'état est `Incomplete` ; tout autre cas, ou un échec de `lit models list`, donne `Missing`.
- **Installer le modèle.** `pull_model` exécute `lit models pull ocria-nano`, transmet chaque ligne de la sortie d'erreur à l'interface et, en cas d'échec, renvoie la fin de cette sortie comme message d'erreur. `lit` télécharge depuis `huggingface.co`, `github.com` et `api.nuget.org` ; c'est le seul endroit où l'application demande à `lit` de télécharger quoi que ce soit.
- **Installer LiteParse.** `install_liteparse` trouve `cargo` avec `SearchPlaces::find_cargo` (le `PATH`, puis les dossiers de cargo) et exécute `cargo install liteparse --version =2.26.0 --locked`. Les arguments viennent de `install_args`, et `install_command_line` affiche la même liste dans la boîte de dialogue : l'utilisateur lit donc exactement ce qui s'exécute. La commande est construite sans shell et aucun texte saisi par l'utilisateur n'y parvient. `install_command` fixe aussi le répertoire de travail sur le dossier personnel de l'utilisateur (`SearchPlaces::home`), car `cargo` et le proxy `rustup` lisent `.cargo/config.toml` et `rust-toolchain.toml` depuis le répertoire de travail en remontant : l'application peut avoir été lancée depuis un autre projet Rust, et le dossier temporaire ne conviendrait pas non plus, puisqu'un autre utilisateur peut écrire dans `/tmp` et qu'un `.cargo/config.toml` déposé là (un `build.rustc-wrapper`, une source `crates-io` remplacée) ou un `rust-toolchain.toml` serait pris en compte, alors que `~/.cargo/config.toml` s'applique de toute façon. Le dossier temporaire ne sert de repli que si aucun dossier personnel n'est connu ou s'il n'est pas un dossier. Elle fixe aussi `CARGO_TERM_COLOR=never`, pour que la ligne de progression et la fin de la sortie d'erreur ne contiennent aucun code d'échappement ; les arguments ne changent pas. `LITEPARSE_VERSION` est la version contre laquelle les options de `build_args` ont été vérifiées ; ne la relevez qu'avec une nouvelle vérification de ces options. Chaque ligne d'erreur de cargo remonte à l'interface comme progression. Le résultat est `Ok`, `InstallError::CargoMissing` (aucun `cargo` nulle part), `InstallError::Cancelled` (l'arborescence du processus a été tuée) ou `InstallError::Failed` avec les 20 dernières lignes d'erreur, ou `cargo exited with <code>` quand cargo n'a rien affiché.
- **Ce que télécharge la compilation.** `cargo install` récupère les crates sur le registre sparse de crates.io (`index.crates.io` et `static.crates.io`). Les scripts de compilation de deux dépendances que verrouille LiteParse 2.26.0 téléchargent aussi depuis `github.com` : `liteparse-pdfium-sys` 1.19.0 un binaire PDFium (vérifié par un SHA-256), et `tesseract-rs` 0.5.1 les sources de Leptonica et de Tesseract ainsi que des fichiers de données OCR, qu'il compile ensuite avec CMake et un compilateur C++. Ils les gardent en cache dans `~/.cache/pdfium-rs` et `~/.tesseract-rs` (`%LOCALAPPDATA%\pdfium-rs` et `%APPDATA%\tesseract-rs` sous Windows). Cela vient de la lecture de ces scripts de compilation, et non de l'application, qui ne le contrôle ni ne le teste. Leurs URL `github.com` sont redirigées par GitHub : les archives vers `codeload.github.com`, les fichiers bruts vers `raw.githubusercontent.com` et les fichiers de versions publiées vers `objects.githubusercontent.com` (GitHub les a aussi servis depuis `release-assets.githubusercontent.com`). Ces hôtes de redirection viennent du comportement de GitHub, et non d'une compilation observée ; le guide d'utilisation les cite pour les pare-feu. `cargo install` compile aussi dans un dossier temporaire `cargo-install*` (la valeur par défaut de son `--target-dir`) qu'il supprime à la fin normale. Annuler ou fermer la fenêtre tue le groupe de processus (un signal sous Unix, la terminaison du Job Object sous Windows) : cargo ne peut pas supprimer le dossier, qui peut donc rester. L'application ne le nettoie pas, et le guide d'utilisation le dit.
- **Pas de modèle, pas de conversion.** `AppState::can_convert` n'est vrai que si l'état du moteur est `Ready`, et `add_files` n'accepte rien sinon.

### Comment les processus sont-ils lancés et arrêtés ?

`run_cancellable`, dans `src/engine/process.rs`, lance chaque processus enfant, `lit parse`, `lit models pull` et `cargo install`, par le crate `command-group` : un groupe de processus sous Linux, un objet Job sous Windows. Tuer l'enfant tue donc toute son arborescence, ce qui compte parce que les lanceurs npm et pip de `lit` peuvent démarrer un second processus. Sous Windows, l'enfant est en outre créé sans fenêtre de console, pour qu'une application graphique n'en fasse pas clignoter une à chaque conversion.

Cet exécuteur ferme l'entrée standard (redirigée vers le périphérique nul), lit la sortie standard et la sortie d'erreur sur deux threads, garde les 20 dernières lignes d'erreur dans un tampon circulaire et interroge `try_wait` toutes les 50 ms. Quand le `CancelToken` est activé, il tue le groupe et attend sa fin. Une fois le processus terminé, il attend au plus 2 secondes que les tubes se ferment (200 ms après une annulation, où les tubes se ferment aussitôt), pour qu'un descendant qui garde un tube ouvert ne le bloque pas. Si un tube est encore ouvert à ce moment, l'exécuteur tue le groupe, afin que ce descendant ne reste pas en orphelin, et renvoie la sortie standard lue jusque-là. Un processus qui a quitté le groupe de lui-même échappe à cette mort. `LitConverter::convert` interprète ensuite le résultat :

| Résultat | Conséquence |
|---|---|
| Annulé | Supprime le fichier de sortie s'il existe, `Cancelled` |
| Le processus n'a pas démarré | `Spawn` |
| Code de sortie non nul | Supprime le fichier de sortie, `Failed { code, stderr_tail }` |
| Code 0 mais pas de fichier de sortie | `MissingOutput` |

La fermeture de la fenêtre et l'annulation nettoient de façon garantie, de même que les signaux de fin sous Unix, décrits ci-dessous. Si l'application elle-même plante, le nettoyage se fait au mieux sous Linux, tandis que Windows termine quand même les enfants.

### Que se passe-t-il quand l'application reçoit SIGTERM, SIGINT ou SIGHUP ?

Seule une fermeture normale de la fenêtre exécute `OcriaApp::on_exit`, qui appelle `queue.shutdown()` et tue les groupes de processus. Un signal laissé à son action par défaut arrêterait l'application sur-le-champ et laisserait un `lit` en cours derrière lui ; sous Unix, l'application transforme donc ces trois signaux en fermeture normale :

1. `OcriaApp::new` appelle `signals::watch`. Cette fonction enregistre SIGTERM, SIGINT et SIGHUP avec le crate `signal-hook`, dont l'API est sûre (ce crate reste exempt d'`unsafe`).
2. Un thread d'arrière-plan, lancé par `watch`, se réveille à chaque signal. Il active le drapeau partagé `TerminationRequest` et appelle `ctx.request_repaint()`, car une fenêtre au repos ne dessine aucune image qui pourrait remarquer le drapeau.
3. `OcriaApp::update` lit le drapeau à chaque image et envoie `ViewportCommand::Close`. eframe ferme alors la fenêtre et appelle `on_exit`, exactement comme pour le bouton de fermeture.

`signal-hook` est une dépendance `cfg(unix)`. Un signal qu'on ne peut pas intercepter, comme SIGKILL, laisse encore un `lit` en cours derrière lui sous Linux ; celui-ci se termine de lui-même à la fin de sa conversion.

Sous Windows, une application graphique ne reçoit pas de tels signaux. À la place, `spawn_group` crée chaque objet Job avec `kill_on_drop(true)`, ce qui active `JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE` : quand le processus de l'application se termine, de quelque façon que ce soit (un plantage, ou le Gestionnaire des tâches qui le tue), Windows ferme le descripteur du Job et termine tous les processus du Job.

## Comment fonctionne l'installation de LiteParse au premier lancement ?

Quatre éléments coopèrent, et aucun ne lance `cargo` avant le clic de l'utilisateur.

- `EngineStatus` porte les états : `LitMissing` (aucun `lit`), `InstallingLiteParse { last_line }`, `LiteParseInstallFailed { message }` et `CargoMissing`. `NotLiteParse` reçoit aussi **Installer LiteParse** et **Réessayer**, car la détection garde le premier LiteParse parmi les programmes trouvés et l'installer règle donc le problème, mais `is_to_ask` l'ignore : aucune question ne le précède, le clic est la réponse.
- `src/ui/install_dialog.rs` dessine la question dans un `egui::Modal`. `is_to_ask` est vrai quand aucune visite guidée n'est ouverte, que l'état du moteur est `LitMissing` et que `Settings::liteparse_install_asked` est faux. La boîte ne renvoie que des actions : `UiAction::InstallLiteParse` pour **Installer**, `UiAction::SkipLiteParseInstall` pour **Pas maintenant** ou Échap. Un clic à côté de la boîte ne décide rien.
- `src/ui/engine_banner.rs` dessine les autres états. `LitMissing` et `NotLiteParse` reçoivent **Installer LiteParse** et **Réessayer** (un seul assistant, `install_liteparse_or_retry`) ; pendant l'installation, le bandeau montre un indicateur d'activité, la dernière ligne de progression et **Annuler** ; après un échec, il montre la fin de la sortie d'erreur et **Réessayer** ; `CargoMissing` montre le lien rustup et **Réessayer**. Sur les deux derniers, **Réessayer** renvoie `InstallLiteParse`, car l'utilisateur a déjà validé l'installation. La fenêtre des réglages reprend les mêmes bandeaux dans sa ligne du moteur.
- `OcriaApp::install_liteparse` fait le travail. Elle appelle d'abord `mark_install_asked`, qui active `liteparse_install_asked` et enregistre les réglages : toute réponse règle donc la question pour de bon. Elle incrémente ensuite `engine_check`, car une détection encore en cours signalerait un état que l'installation est sur le point de changer, place l'état `InstallingLiteParse` et lance le thread `liteparse-install`. Ce thread appelle `install_liteparse`, envoie `Background::InstallProgress` pour chaque ligne de la sortie d'erreur et se termine par `Background::InstallFinished`. Sur `Ok` ou `Cancelled`, l'application lance `check_engine` et laisse la détection dire ce qui est installé ; `CargoMissing` et `Failed` deviennent l'`EngineStatus` correspondant. `UiAction::CancelLiteParseInstall` active le jeton. `shutdown`, exécuté à la fermeture de la fenêtre, arrête l'installation comme il arrête le téléchargement du modèle. Tant que l'un des deux tourne, un chemin LiteParse modifié dans les réglages ne lance pas de détection.

Tant que la visite guidée est ouverte, `is_to_ask` est faux et `OcriaApp::dispatch` ignore toute action sauf `Tour(..)` : le premier lancement montre donc d'abord la visite guidée, puis la question.

## Comment fonctionne la file d'attente ?

`Queue`, dans `src/queue.rs`, entoure l'état suivant d'un seul `Mutex` associé à une `Condvar` :

- `waiting` : une `VecDeque` de jobs dans l'ordre de soumission.
- `running` : une table qui associe l'identifiant du job à son `CancelToken`.
- `reserved` : l'ensemble des chemins de sortie réservés par les jobs en cours, stockés en minuscules pour que `Report.md` et `report.md` comptent comme un seul fichier (c'est le cas sous Windows et macOS).
- `parallelism`, un drapeau `closed` et le nombre de threads de job encore actifs, que `shutdown` attend.
- `next_ticket` et `serving`, deux compteurs qui mettent l'admission des jobs dans l'ordre de soumission (voir plus bas).

Une fonction privée, `pump()`, s'exécute après chaque soumission, chaque fin de job et chaque `set_parallelism`. Tant que moins de jobs tournent que `parallelism`, elle retire la tête de `waiting`, réserve une place au job et lance un thread pour lui, avec le numéro de ticket suivant. `pump()` ne touche jamais au système de fichiers : l'appelant de `submit` et de `set_parallelism`, c'est-à-dire le thread de l'interface, n'attend donc jamais un disque.

Le thread du job attend d'abord son tour : les jobs sont admis un par un, dans l'ordre des tickets. L'admission vérifie que la destination est toujours un dossier ; sinon elle envoie `Failed` avec `JobError::DestinationMissing` et libère la place. Sinon, elle choisit le chemin de sortie avec `next_free_path`, en considérant un chemin comme pris s'il existe sur le disque ou figure dans `reserved`, le réserve et envoie `Started`. Le système de fichiers est interrogé sans verrou, et seul le job dont c'est le tour réserve un nom : la réservation n'a donc pas besoin d'une seconde vérification. Le thread appelle ensuite le convertisseur. Un convertisseur qui panique est signalé comme un job en échec et ne bloque pas la place. Quand le convertisseur rend la main, le thread libère la réservation, retire le job de `running`, envoie `Succeeded`, `Failed` ou `Cancelled` et relance `pump()` ; la fermeture `notify` est ensuite appelée une fois pour chaque événement émis. Une petite garde compte chaque thread de job et le décompte quand il se termine, y compris s'il est interrompu par une panique : `shutdown` n'attend ainsi jamais un thread qui n'existe plus.

Conséquences :

- Les jobs démarrent strictement dans l'ordre FIFO, événements `Started` et noms numérotés compris, et jamais plus de `parallelism` à la fois.
- La réservation du nom au démarrage du job fait que deux jobs parallèles pour `a/report.pdf` et `b/report.pdf` obtiennent `report.md` et `report (1).md`. La comparaison ignore la casse, car `lit` n'écrit sa sortie qu'à la toute fin et le système de fichiers ne peut pas encore être interrogé ; sous Linux, cela coûte un numéro sans conséquence dans le cas rare de deux jobs en cours dont les noms ne diffèrent que par la casse.
- Un job en échec n'arrête pas les autres.
- `set_parallelism` est le seul réglage que la file lit en continu. Tout le reste est copié dans le `JobSpec` à l'ajout du fichier.
- `shutdown` abandonne les jobs en attente, annule ceux qui tournent et ne rend la main qu'une fois leurs threads terminés. Un job qui attend encore son admission est abandonné sans événement.
- Un partage réseau lent ou injoignable retarde l'admission des jobs placés derrière lui, puisqu'ils attendent leur tour, et `shutdown` attend l'appel au système de fichiers resté bloqué, qu'aucun code ne peut interrompre. La fenêtre reste réactive pendant les conversions, mais la fermeture de l'application peut attendre un partage bloqué.

L'admission des fichiers fait exception à la règle « pas de système de fichiers sur le thread de l'interface ». `AppState::add_files` appelle `intake`, qui teste chaque chemin déposé (`is_dir`) et le résout avec `fs::canonicalize`, car les lignes et l'avis « fichiers ignorés » doivent exister dès que le dépôt est traité. Déposer des fichiers depuis un partage réseau injoignable peut donc figer la fenêtre jusqu'à la réponse du système de fichiers. Rendre l'admission asynchrone changerait le contrat de `add_files` pour un cas rare ; c'est donc une limite connue.

Chaque événement est suivi d'un appel à `notify()`. L'interface fournit une fermeture qui appelle `ctx.request_repaint()` ; la fenêtre se met ainsi à jour sans action de l'utilisateur. L'interface vide le canal d'événements à chaque image et applique chaque événement à `AppState`.

## Comment la langue de l'interface est-elle gérée ?

Tous les textes visibles par l'utilisateur se trouvent dans `src/i18n.rs`. `Lang` a deux variantes, `En` et `Fr`. `Msg` est une énumération de clés de message. `t(lang, msg)` résout un texte par un seul `match` exhaustif qui renvoie ensemble le texte anglais et le texte français :

```rust
let (en, fr) = match msg { /* chaque variante de Msg */ };
match lang { Lang::En => en, Lang::Fr => fr }
```

Une nouvelle variante de `Msg` sans les deux traductions ne compile pas. Les messages qui portent des valeurs passent par de petites fonctions comme `up_to_files`, `ignored_summary`, `tour_counter` et `lit_found`. La langue initiale vient de la langue du système, lue par le crate `sys-locale` : une valeur égale à `fr`, ou commençant par `fr-` ou `fr_`, sans tenir compte de la casse, donne le français ; tout le reste donne l'anglais. La fenêtre des réglages change la langue à chaud. Les erreurs issues de `lit`, ou de `cargo` pendant l'installation, s'affichent telles quelles, en anglais, sous un titre traduit. Les erreurs propres à l'application ont leur message : `ConversionError::LitUnavailable` (aucun `lit` connu au démarrage d'un job) est traduite par la liste des fichiers, de même que l'échec du démarrage du thread de téléchargement ou du thread d'installation (`Msg::InstallThreadFailed` et `Msg::LiteParseThreadFailed`).

## Comment les réglages sont-ils stockés ?

`Settings` est sérialisé en TOML dans `<dossier de configuration>/ocria-nano-desktop/settings.toml`, où `<dossier de configuration>` vient de `directories::BaseDirs::config_dir()` (`~/.config` sous Linux, `%APPDATA%` sous Windows). Le chargement n'échoue jamais : il lit le fichier dans une `toml::Table`, interprète chaque champ séparément avec repli sur la valeur par défaut, puis appelle `sanitized()` pour borner les plages. Une valeur de `language` invalide ne réinitialise donc pas `parallelism`. Le champ du mot de passe porte `#[serde(skip)]` : il n'atteint jamais le fichier, et un mot de passe trouvé dans un fichier modifié à la main est ignoré. Deux champs sont venus avec l'installation et les thèmes : `theme`, un `ThemeChoice` qui vaut `light` par défaut, et `liteparse_install_asked`, un `bool` qui vaut `false` par défaut ; tous deux sont lus comme les autres, avec repli sur leur valeur par défaut. L'enregistrement écrit `settings.toml.tmp` à côté du fichier puis le renomme en `settings.toml` : un arrêt brutal au milieu d'une sauvegarde ne peut donc pas laisser un fichier tronqué (qui serait chargé comme les valeurs par défaut).

La fenêtre des réglages ne signale pas chaque image d'un glissement ni chaque frappe : `UiAction::SettingsChanged` est émis quand une modification se termine, c'est-à-dire quand le bouton de la souris est relâché, quand un champ perd le focus ou que Entrée est pressée, et aussitôt pour une case à cocher, la liste des langues ou la liste d'apparence. Un texte valide suivi d'une fin invalide est enregistré quand on quitte le champ. `OcriaApp` écrit alors le fichier, applique le thème, transmet le nouveau parallélisme à la file d'attente et revérifie `lit` si son chemin a changé.

## Comment fonctionnent les thèmes ?

`src/theme.rs` réunit trois éléments. `ThemeChoice` est ce que stockent les réglages : `Light` (par défaut), `Dark` ou `System`, écrits dans le TOML `light`, `dark` ou `system` ; `ThemeChoice::ALL` donne l'ordre de la liste de la fenêtre des réglages. `Palette` énumère chaque couleur que l'application choisit sous forme de constantes documentées, `Palette::LIGHT` et `Palette::DARK` : aucun code de dessin ne porte de couleur qui lui soit propre. `apply(ctx, choice)` installe les styles construits à partir des deux palettes avec `Context::set_visuals_of`, puis appelle `set_theme` avec la préférence egui du choix. `OcriaApp::with_places` l'appelle au démarrage et `settings_changed` après chaque modification : un nouveau choix se voit donc aussitôt.

`System` suit le système d'exploitation par egui, qui utilise le sombre quand le système ne le dit pas. Le code de dessin interroge `Palette::for_dark_mode(ui.visuals().dark_mode)` : la zone de dépôt et la couleur d'une ligne terminée suivent donc le thème en cours, `System` compris.

La palette claire est un panneau blanc avec une zone de dépôt bleu clair : remplissage `#EAF3FF` et bordure en pointillés `#3B82F6`, qui deviennent `#D6E8FF` et `#1D4ED8` quand des fichiers survolent la fenêtre ou que le pointeur est sur la zone. Elle restyle aussi les widgets d'egui : contours gris-bleu sur des contrôles clairs et sélection bleue. La palette sombre garde les styles sombres d'egui et n'ajoute que la zone de dépôt : remplissage `#1B222D` et bordure `#4C8DF6`, puis `#1D2633` et `#7DB3FF`. Un test relie les valeurs qu'elle partage avec egui à `Visuals::dark()`.

`contrast_ratio` calcule le rapport de contraste WCAG 2.x de deux couleurs opaques. Des tests unitaires de `src/theme.rs` exigent au moins 4,5:1 pour chaque paire texte et fond des deux palettes et au moins 3:1 pour les contours et les éléments graphiques. `tests/ui_theme.rs` fait le rendu des vrais écrans avec `egui_kittest` et soumet aux mêmes seuils le texte et les contours réellement dessinés : la fenêtre principale, les bandeaux, les fenêtres des réglages et de l'aide et la bulle de la visite guidée dans le thème clair, et la zone de dépôt dans le thème sombre.

## Comment les boîtes de dialogue de fichiers s'ouvrent-elles ?

Les boîtes de dialogue natives de `rfd` bloquent jusqu'à leur fermeture : chacune s'exécute donc sur son propre thread et répond par le canal d'`OcriaApp` ; une seule boîte est ouverte à la fois. `eframe::App::ui` reçoit la fenêtre sous la forme d'un `eframe::Frame` et construit, à chaque image, un `rfd::FileDialog` vide avec `set_parent(&frame)` ; chaque sélecteur part d'une copie de cette boîte, qui est donc l'enfant de la fenêtre de l'application : elle s'ouvre devant elle et, là où la plateforme connaît les boîtes modales, la bloque tant qu'elle est ouverte. `rfd` implémente `Send` pour `FileDialog`, si bien que le crate n'a besoin d'aucun `unsafe`. `rfd` utilise le parent sous Windows et macOS et, sous Linux, par le portail de bureau XDG (l'application demande X11 quand `DISPLAY` est défini : le handle est donc une fenêtre X11).

## Comment fonctionne la visite guidée ?

`src/tour.rs` est pur. `Tour` parcourt quatre valeurs `TourStep` (zone de dépôt, format, destination, menu) avec `Next`, `Back` et `Skip`. `simulated_states(elapsed)` renvoie l'état des trois lignes d'exemple au sein d'un cycle de 5000 ms. La surcouche de `src/ui/tour_overlay.rs` ne fait que dessiner ; elle n'a besoin d'aucun processus, fichier ou réseau.

La surcouche n'arrête que le pointeur : Tab et Entrée pourraient donc encore activer les widgets placés dessous. `OcriaApp::dispatch` ignore par conséquent toute `UiAction` sauf `Tour(..)` tant que la visite guidée est ouverte (même « Visite guidée » du menu ne peut donc pas la relancer), et `add_files` refuse aussi les fichiers réels pour la même raison.

## Comment compiler l'application ?

Il faut Rust 1.95 ou plus récent (la chaîne d'outils stable, édition 2024) ; `Cargo.toml` fixe ce minimum dans `rust-version`.

**Ubuntu 22.04 et suivantes.** Installez les bibliothèques système que la CI installe pour la prise en charge du clavier et de X11 par egui :

```
sudo apt-get update
sudo apt-get install -y libxkbcommon-dev libxcb-render0-dev libxcb-shape0-dev libxcb-xfixes0-dev
```

Aucun paquet GTK n'est nécessaire : voir « Pourquoi la compilation sous Ubuntu n'exige-t-elle aucun paquet GTK ? » plus bas.

**Windows 10 et 11.** Installez Rust avec rustup et acceptez les outils de compilation C++ de Microsoft qu'il propose.

Ensuite, sur les deux systèmes :

```
cargo build --release
```

Le binaire est `target/release/ocria-nano-desktop`, ou `ocria-nano-desktop.exe` sous Windows. Sous Windows, les compilations en mode release utilisent le sous-système graphique, si bien qu'aucune console ne s'ouvre. `cargo install --path .` l'installe dans le dossier `bin` de Cargo. Définissez `RUST_LOG=debug` pour voir les journaux, car l'application démarre `env_logger` ; sous Windows, lancez pour cela une compilation de débogage (`cargo run`), car une compilation release n'a pas de console.

Pour exécuter l'application complète, il faut aussi `lit` et le modèle. L'application propose de les installer elle-même, voir le [guide d'utilisation](user-guide.fr.md).

## Comment lancer les tests ?

Le dépôt définit un alias Cargo dans `.cargo/config.toml` : `cargo t` exécute `cargo test --all-features`. L'alias active la fonctionnalité `fake-lit`, qui compile un exécutable de test jouant le rôle de `lit`.

| Couche | Ce qu'elle couvre |
|---|---|
| Tests unitaires | Format, réglages, admission des fichiers, chemins de sortie, `build_args`, réducteurs d'`AppState`, i18n, visite guidée |
| Tests de la file | Un `Converter` factice prouve l'ordre FIFO, le plafond de parallélisme, l'isolation des échecs, la réservation des noms (y compris après un échec), l'annulation, les changements de parallélisme à chaud, que le démarrage d'un job se fait sur le thread du job, et que `shutdown` attend le dernier `notify` de chaque thread |
| Tests de `LitConverter` | Le binaire `fake-lit` écrit la sortie, échoue sur demande ou attend ; les tests vérifient les chemins Unicode, les arguments reçus par `lit`, les 20 dernières lignes d'erreur, la sortie manquante, les erreurs de lancement, l'annulation en moins de 2 secondes et le fait qu'une annulation tue aussi un processus petit-enfant |
| Tests de la mise en place | Détection de `lit` (candidats essayés dans l'ordre fichier configuré, `PATH`, dossiers de cargo), les deux textes d'aide de LiteParse, le `lit.cmd` de npm sous Windows, imitation du `lit` de LLVM, états du modèle et téléchargement |
| Tests de l'installation | `fake-lit` copié sous le nom `cargo` : `tests/install.rs` vérifie les arguments exacts, les lignes de progression, la fin de la sortie d'erreur d'un échec, un `cargo` absent ou qui ne démarre pas, et qu'une annulation tue toute l'arborescence ; `tests/ui_install.rs` pilote `OcriaApp` à travers la boîte de dialogue, **Pas maintenant**, la question qui attend la visite guidée, un échec puis sa nouvelle tentative, un `cargo` absent, l'annulation et la fermeture de la fenêtre |
| Tests des thèmes | `src/theme.rs` contrôle les palettes et leurs rapports de contraste ; `tests/ui_theme.rs` contrôle les couleurs peintes par les vrais écrans, la lisibilité de leur texte, le réglage Apparence dans les deux langues et qu'un choix est stocké et signalé |
| Tests d'interface | `egui_kittest` affiche `show` à partir d'un `UiModel` et contrôle les widgets, le bandeau, le menu, les réglages, l'aide et la visite guidée ; `ui_app.rs` pilote aussi `OcriaApp` de bout en bout avec `fake-lit` |
| Test des signaux | `tests/termination_signal.rs` envoie SIGTERM, SIGINT et SIGHUP à son propre processus et vérifie que le drapeau est activé et que l'interface est réveillée (Unix uniquement) ; un test d'image dans `src/ui/app.rs` vérifie que le drapeau envoie `ViewportCommand::Close` |
| `lit` réel | Un test marqué `#[ignore]` convertit un PDF d'exemple avec un vrai `lit` et le modèle s'ils sont installés ; sinon il s'ignore lui-même |

`fake-lit` est compilé depuis `src/bin/fake_lit.rs` et n'est jamais distribué. `tests/support/mod.rs` le copie dans un dossier temporaire sous le nom `lit`, à côté d'un fichier `fake_lit.conf` qui choisit son comportement. Pour lancer le test de conversion réelle sur une machine où `lit` et le modèle sont installés : `cargo test -- --ignored`.

Les tests de la file dépendent du temps. Après une modification de `src/queue.rs`, lancez-les plusieurs fois de suite (shell Unix) :

```
for i in 1 2 3 4 5; do cargo t queue || break; done
```

### Comment régénérer les captures d'écran ?

Les images de `docs/images` (`main-window.png`, `main-window.fr.png`, `main-window.dark.png` et `main-window.dark.fr.png` : thème clair et thème sombre, en anglais et en français) sont dessinées par un test à activer soi-même. Il fait le rendu de la vraie fenêtre avec `egui_kittest` et wgpu : il faut donc un GPU ou un pilote Vulkan logiciel (sous Debian ou Ubuntu : `apt-get install mesa-vulkan-drivers`). Il se trouve dans `tests/screenshots.rs`, derrière la fonctionnalité `screenshots`, et porte `#[ignore]` : `cargo t` et la CI le compilent sans jamais l'exécuter. Pour réécrire les quatre images :

```
cargo test --features screenshots --test screenshots -- --ignored
```

`OCRIA_SCREENSHOT_DIR` les écrit dans un autre dossier. Ouvrez chaque image avant de la valider : la fenêtre doit être entière, le texte lisible, et la zone de dépôt bleu clair sur une fenêtre blanche dans le thème clair.

## Que fait la CI ?

`.github/workflows/ci.yml` s'exécute à chaque push et à chaque pull request, sur `ubuntu-latest` et `windows-latest`. Chaque job installe la chaîne d'outils Rust stable avec rustfmt et clippy, restaure le cache Cargo, installe sous Linux les bibliothèques Ubuntu citées plus haut, puis lance :

1. `cargo fmt --check`
2. `cargo clippy --all-targets --all-features -- -D warnings`
3. `cargo test --all-features`
4. `cargo build --release`

Le binaire release est publié comme artefact `ocria-nano-desktop-<os>`, et le téléversement échoue si le fichier est absent (`if-no-files-found: error`). Le workflow ne demande qu'un accès en lecture au dépôt (`permissions: contents: read`).

## Comment publier une version ?

`.github/workflows/release.yml` compile les binaires et les publie dans une version GitHub (GitHub Release). Pour faire une version :

1. Fixez `version` dans `Cargo.toml` (et laissez `Cargo.lock` suivre) et validez-la sur le commit à livrer.
2. Poussez un tag nommé `v` suivi de cette version exacte, par exemple `git tag v0.1.0 && git push origin v0.1.0`. Le workflow démarre sur les tags qui correspondent à `v*.*.*`, et sur rien d'autre.

Le workflow lance un job sur `windows-latest` et un sur `ubuntu-latest` ; le premier qui échoue arrête l'autre (`fail-fast: true`). Chaque job installe la chaîne d'outils Rust stable, restaure le cache Cargo, installe sous Linux les bibliothèques Ubuntu citées plus haut, puis :

1. vérifie que le tag est égal à `v` suivi du premier `version` de `Cargo.toml` ; sinon, le job échoue avant la compilation, avec le message `Tag <tag> != Cargo version v<version>` ;
2. lance `cargo build --release --locked`, si bien que la compilation utilise les versions de `Cargo.lock` ;
3. copie le binaire sous le nom `ocria-nano-desktop-<tag>-windows-x86_64.exe` ou `ocria-nano-desktop-<tag>-linux-x86_64` et écrit à côté la somme de contrôle, avec `sha256sum`, dans le fichier du même nom suivi de `.sha256` ;
4. publie les deux fichiers dans la version GitHub du tag avec `softprops/action-gh-release` (v3), qui crée la version si elle n'existe pas et génère ses notes à partir des commits (`generate_release_notes: true`).

Le workflow demande un accès en écriture au contenu du dépôt (`permissions: contents: write`), dont la création d'une version a besoin. Les README et les guides d'utilisation renvoient les utilisateurs vers la page des versions (Releases). Les binaires ne sont pas signés, et le projet ne fournit pas d'installateur (MSI ou `.deb`) pour le moment.

## Comment contribuer ?

- Écrivez les tests d'abord : voyez le test échouer pour la bonne raison, puis faites-le passer avec le plus petit changement possible.
- Avant chaque commit, lancez `cargo fmt --check`, `cargo clippy --all-targets --all-features -- -D warnings` et `cargo test --all-features`. Les trois doivent passer sans avertissement.
- N'utilisez pas `unwrap()` ni `expect()` en dehors des tests et de l'amorçage de `main.rs`, et n'écrivez pas de code `unsafe` ; la bibliothèque et le binaire déclarent tous deux `#![forbid(unsafe_code)]`.
- Écrivez le code, les commentaires et les messages de commit en anglais. Tout texte visible par l'utilisateur passe par `i18n`, avec une version anglaise et une version française.
- N'ignorez pas un test et ne l'affaiblissez pas pour faire passer une compilation.
- Mettez à jour ensemble la documentation anglaise et la documentation française quand le comportement change.

## Questions fréquentes

### Pourquoi appeler la commande `lit` plutôt que lier LiteParse ?

Appeler la ligne de commande allège la compilation, permet de suivre les mises à jour de LiteParse et autorise des tests avec un faux moteur. Lier le crate `liteparse` donnerait un seul binaire, mais au prix d'une compilation native lourde (PDFium, ONNX Runtime, Tesseract) et d'une API non vérifiée. Le trait `Converter` isole ce choix : un remplacement ultérieur ne touche ni la file ni l'interface. Exécuter soi-même les modèles ONNX a été écarté, car cela dupliquerait LiteParse.

### Pourquoi l'application fige-t-elle la version de LiteParse qu'elle installe ?

Le convertisseur transmet des options vérifiées dans le code source de LiteParse 2.26.0 (`--ocr-backend`, `--max-pages`, `--image-mode` et les autres du tableau ci-dessus). Une version ultérieure pourrait en renommer ou en supprimer une. `LITEPARSE_VERSION`, dans `src/engine/install.rs`, fige donc l'installation avec `--version =2.26.0`, et `--locked` fait employer à cargo les versions de dépendances publiées avec le crate LiteParse. Ne relevez la constante qu'après avoir revérifié chaque option. La détection accepte un LiteParse de n'importe quelle version déjà présent sur l'ordinateur : elle contrôle le texte d'aide, non la version.

### Pourquoi l'application demande-t-elle avant de lancer `cargo install` ?

La commande télécharge et compile pendant plusieurs minutes, et écrit dans les dossiers de cargo, les caches de l'utilisateur et un dossier temporaire. L'application ne pose donc la question qu'une fois, affiche la commande qui va s'exécuter et enregistre la réponse dans `liteparse_install_asked` ; rien ne s'exécute sans un clic, et le bandeau garde le bouton pour ceux qui ont répondu **Pas maintenant**. La commande est fixe : l'application ne construit aucune ligne de shell, et des tests figent à la fois le texte affiché dans la boîte de dialogue et les arguments que reçoit `cargo`.

### Comment les tests s'exécutent-ils sans LiteParse ni le modèle ?

La fonctionnalité `fake-lit` compile un petit exécutable qui répond à `--help`, `--version`, `models list`, `models pull ocria-nano` et `parse` comme le ferait `lit`. Un fichier `fake_lit.conf` placé à côté choisit le texte d'aide (LiteParse de cargo ou de npm, ou LLVM), l'état du modèle et le comportement du téléchargement ; `parse` réagit au contenu de son fichier d'entrée (`FAIL`, `SLEEP`, `TREE` qui attend après avoir lancé un processus petit-enfant, `NOOUT`, tout autre contenu réussit). Les tests le copient dans un dossier temporaire et pointent `LitConverter` ou les fonctions de mise en place vers cette copie. Copié sous le nom `cargo`, le même exécutable répond à `install liteparse …` comme `cargo install` : il écrit ses arguments dans `cargo_install.args` et son répertoire de travail dans `cargo_install.cwd`, affiche une progression semblable à celle de cargo et s'installe lui-même sous le nom `lit` à côté de lui ; `install=fail` dans `fake_lit.conf` le fait échouer après 25 lignes et `install=sleep` le fait attendre avec un processus petit-enfant. Seul le test facultatif sur le vrai `lit` a besoin du vrai outil.

### Comment ajouter ou modifier un texte de l'interface ?

Ajoutez une variante à `Msg` dans `src/i18n.rs` et renseignez les deux éléments du tuple dans `t`. Le compilateur refuse le changement tant que les deux langues ne sont pas présentes. Ajoutez un test si le texte passe par une fonction qui insère des valeurs.

### Pourquoi la fenêtre passe-t-elle par X11 sous Linux ?

winit 0.30 ne signale les fichiers déposés que sur son moteur X11 ; son moteur Wayland ne gère pas le glisser-déposer. Dans la session Wayland par défaut d'Ubuntu, une fenêtre native ignorerait donc les fichiers glissés depuis le gestionnaire de fichiers. `prefer_x11`, dans `src/main.rs` (un crochet `event_loop_builder` de `eframe::NativeOptions`), force le moteur X11, qui passe par XWayland, dès que `DISPLAY` est défini. Sans `DISPLAY`, winit garde son choix par défaut et l'application s'ouvre quand même, avec le seul choix de fichiers par clic. La fonctionnalité Wayland ne peut pas être retirée de `Cargo.toml` : la fonctionnalité `accesskit` d'eframe active `winit/wayland` via `accesskit_winit`. La dépendance directe à `winit`, limitée à Linux, ne sert qu'à importer `EventLoopBuilderExtX11`.

### Pourquoi les processus enfants sont-ils lancés en groupe ?

Un script lanceur de `lit` peut démarrer un autre processus. Tuer uniquement le lanceur laisserait l'analyseur réel tourner après la fermeture de l'application. Un groupe de processus sous Linux et un objet Job sous Windows font atteindre toute l'arborescence.

### Pourquoi la compilation sous Ubuntu n'exige-t-elle aucun paquet GTK ?

Les boîtes de dialogue de fichiers viennent de `rfd` 0.18 avec son moteur par défaut, `xdg-portal`. À l'exécution, il demande les sélecteurs à `xdg-desktop-portal` par D-Bus (il charge lui-même `libdbus`) et se rabat sur `zenity` si le portail n'est pas disponible. Seul le moteur optionnel `gtk3` lierait GTK, et `Cargo.lock` ne contient aucun crate `gtk`. Le binaire release ne lie que la bibliothèque C ; les bibliothèques de fenêtrage, d'OpenGL et de polices sont chargées à l'exécution. C'est pourquoi la liste de la CI ne contient pas `libgtk-3-dev`.
