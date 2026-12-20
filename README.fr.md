[English](README.md) | Français

# OCRia-nano Desktop

<img src="assets/logo.png" alt="Logo d'OCRia-nano Desktop : une page traversée par une ligne de numérisation jaune, avec le symbole Markdown" width="128">

OCRia-nano Desktop est une application de bureau gratuite et locale qui convertit des PDF en Markdown, texte ou JSON avec OCRia-nano de LlamaIndex, sous Windows et Ubuntu.

![Fenêtre principale d'OCRia-nano Desktop dans le thème clair par défaut : une fenêtre blanche avec une zone de dépôt bleu clair, une liste de formats, un bouton de destination et la liste des fichiers convertis](docs/images/main-window.fr.png)

Vous déposez un ou plusieurs PDF sur la fenêtre, vous choisissez un format et un dossier de destination, et les fichiers sont convertis sur votre ordinateur. L'application est une interface graphique pour `lit`, l'outil en ligne de commande de [LiteParse](https://github.com/run-llama/liteparse), l'analyseur de documents open source et local de LlamaIndex. OCRia-nano est le petit modèle d'OCR et de mise en page (de 8 à 32 millions de paramètres) que `lit` exécute sur le processeur. LlamaIndex publie les deux ; cette application est un projet distinct qui se contente de les appeler. Pour convertir des PDF depuis Claude Code, installez plutôt le [plugin Claude](#comment-installer-le-plugin-claude-code).

Par défaut, la fenêtre est blanche avec une zone de dépôt bleu clair. Dans le menu (☰), **Réglages**, **Apparence** propose un thème sombre et le thème de votre système d'exploitation.

> [!WARNING]
> **Vérifiez la licence avant d'utiliser OCRia-nano au travail.** Cette application est gratuite, mais le modèle OCRia-nano qu'elle exécute a [sa propre licence](https://huggingface.co/llamaindex/OCRia-nano/blob/main/LICENSE). Il faut une licence commerciale de [LlamaIndex](https://www.llamaindex.ai/contact) si votre organisation a dépassé 2 millions de dollars de chiffre d'affaires l'an dernier ou a levé plus de 2 millions de dollars et, quelle que soit sa taille, pour proposer un produit concurrent des leurs. L'usage personnel, la recherche et l'évaluation sont gratuits.

## Que fait OCRia-nano Desktop ?

- Ajout des PDF par glisser-déposer, ou par un clic sur la zone de dépôt, qui ouvre un sélecteur de fichiers à choix multiple.
- Écriture en Markdown (par défaut), en texte brut ou en JSON ; le format choisi s'applique aux fichiers ajoutés ensuite.
- Conversion lancée dès l'ajout des fichiers, sans bouton de démarrage.
- Traitement dans l'ordre d'ajout (premier arrivé, premier servi), deux fichiers à la fois par défaut.
- Jusqu'à 10 PDF à la fois par défaut : les fichiers en attente ou en cours comptent dans la limite, pas les fichiers terminés.
- Aucun fichier n'est jamais écrasé : `rapport.md` devient `rapport (1).md`, puis `rapport (2).md`.
- État de chaque fichier : En attente, Conversion en cours, Terminé ou Échec. Une ligne en échec se déplie sur les 20 dernières lignes que `lit` a écrites sur sa sortie d'erreur.
- Fonctionnement hors ligne une fois le modèle installé. L'application n'effectue elle-même aucun appel réseau.
- Proposition d'installer LiteParse au premier lancement : une fois que vous avez confirmé dans une boîte de dialogue, l'application lance elle-même `cargo install`.
- Fenêtre blanche avec une zone de dépôt bleu clair par défaut ; Clair, Sombre ou Système se choisit dans les réglages.
- Interface en français ou en anglais, selon la langue du système.
- Fenêtre d'aide et visite guidée en quatre étapes, qui fonctionnent sans `lit` ni modèle.
- À la fermeture de la fenêtre, les conversions en cours sont arrêtées et leurs fichiers partiels supprimés.

## Fiche technique

| Élément | Valeur |
|---|---|
| Plateformes | Windows 10 et 11 (x86_64), Ubuntu 22.04 et suivantes (x86_64) |
| Entrée | Fichiers PDF (`.pdf`, majuscules ou minuscules) |
| Formats de sortie | Markdown (`.md`, par défaut), texte (`.txt`), JSON (`.json`) |
| Moteur de conversion | `lit parse` de LiteParse, toujours avec `--ocr-backend ocria-nano` |
| LiteParse installé par l'application | `cargo install liteparse --version =2.26.0 --locked`, seulement après votre confirmation. 2.26.0 est la version avec laquelle l'application est testée. Il faut Rust (`cargo`), CMake et un compilateur C++. |
| Rust pour compiler l'application | 1.95 ou plus récent |
| Conversions en parallèle | 2 par défaut, de 1 à 16 |
| PDF à la fois | 10 par défaut, de 1 à 500 |
| Langue de l'OCR | `eng` par défaut. OCRia-nano choisit lui-même l'écriture de chaque ligne : la valeur n'a pour l'instant aucun effet. |
| Langues de l'interface | Français, anglais |
| Thèmes | Clair (par défaut), Sombre, Système |
| Boîte à outils graphique | [egui](https://github.com/emilk/egui) via eframe, en Rust |
| Réseau | Aucun pendant la conversion. L'application elle-même n'effectue aucun appel réseau. Deux commandes que vous lancez d'un clic téléchargent des fichiers : `cargo install` (LiteParse) et `lit models pull` (le modèle). |
| Licence de l'application | MIT OR Apache-2.0 |
| Fichier de réglages | `~/.config/ocria-nano-desktop/settings.toml` sous Ubuntu, `%APPDATA%\ocria-nano-desktop\settings.toml` sous Windows |
| Licence de LiteParse | Apache-2.0 |
| Licence des poids d'OCRia-nano | Distincte, fondée sur Open RAIL-M. L'application ne les distribue pas. |

## Comment installer OCRia-nano Desktop ?

L'application a besoin de trois éléments sur votre ordinateur : l'application elle-même, `lit` de LiteParse et le modèle OCRia-nano. Elle peut se procurer les deux derniers pour vous, chacun après un clic de votre part.

1. Installez Rust 1.95 ou plus récent avec [rustup](https://rustup.rs) si ce n'est pas déjà fait ; la chaîne d'outils stable actuelle est assez récente. Rust fournit `cargo`, que l'application utilise pour installer LiteParse. Sous Windows, rustup vous demande aussi d'installer les outils de compilation C++ de Microsoft. La compilation de LiteParse exige en outre CMake et un compilateur C++ : sous Ubuntu, `sudo apt-get install build-essential cmake` installe les deux ; sous Windows, installez [CMake](https://cmake.org/download/) si vous ne l'avez pas.
2. Procurez-vous l'application : téléchargez le fichier correspondant à votre système sur la [dernière version](https://github.com/jeremygachet/rust-ocria-windows-linux/releases/latest) : `ocria-nano-desktop-v<version>-windows-x86_64.exe` pour Windows, `ocria-nano-desktop-v<version>-linux-x86_64` pour Ubuntu (lancez `chmod +x` dessus). Chaque fichier est accompagné d'une somme de contrôle `.sha256`. Autres possibilités : l'artefact `ocria-nano-desktop-ubuntu-latest` ou `ocria-nano-desktop-windows-latest` d'une exécution réussie du [workflow CI](https://github.com/jeremygachet/rust-ocria-windows-linux/actions) (GitHub demande de se connecter, et les artefacts expirent), ou la compilation avec `cargo install --path .` depuis un clone de ce dépôt.
3. Lancez l'application. Quand LiteParse manque, une boîte de dialogue intitulée **Installer LiteParse ?** s'affiche une seule fois, après la visite guidée. Elle montre la commande qui sera exécutée, `cargo install liteparse --version =2.26.0 --locked`, et rien ne démarre avant votre clic sur **Installer**. L'installation dure plusieurs minutes. Si vous cliquez sur **Pas maintenant**, installez LiteParse vous-même dans un terminal, avec `cargo install liteparse` ou avec `npm i -g @llamaindex/liteparse`. Le paquet npm est précompilé, y compris pour Windows sur ARM64 : il demande [Node.js](https://nodejs.org), mais ni Rust, ni CMake, ni compilateur C++. Vérifiez le résultat avec `lit --help` : la commande doit afficher « OSS document parsing tool » (cargo) ou « Fast, lightweight PDF and document parsing » (npm).
4. Installez le modèle, environ 90 Mo, une seule fois : cliquez sur **Installer le modèle OCRia-nano** dans l'application, ou lancez `lit models pull ocria-nano` dans un terminal. Le téléchargement du modèle garde son propre bouton ; installer LiteParse ne le déclenche pas.

Si un élément manque encore au lancement, un bandeau le nomme, avec un bouton **Installer LiteParse** quand c'est `lit` qui manque et un bouton **Installer le modèle OCRia-nano** quand c'est le modèle. L'application n'accepte aucun fichier tant que la vérification n'est pas réussie. Si vous cliquez sur **Installer LiteParse** alors que Rust n'est pas installé, le bandeau indique « Rust est nécessaire pour installer LiteParse » : installez Rust, puis cliquez sur **Réessayer**. Le [guide d'utilisation](docs/user-guide.fr.md) détaille chaque étape avec les messages exacts. Pour compiler sous Ubuntu, quelques bibliothèques système sont nécessaires ; le [guide technique](docs/technical.fr.md) les liste.

## Comment compiler OCRia-nano Desktop depuis les sources sous Linux ?

Ces étapes valent pour Ubuntu 22.04 et plus récent. Les autres distributions demandent les mêmes paquets sous leurs propres noms.

1. Installez les outils de compilation et les bibliothèques système dont egui a besoin pour le clavier et X11 :

   ```bash
   sudo apt-get update
   sudo apt-get install -y build-essential cmake git curl pkg-config \
     libxkbcommon-dev libxcb-render0-dev libxcb-shape0-dev libxcb-xfixes0-dev
   ```

   `cmake` ne sert que si l'application (ou vous) installe LiteParse avec `cargo install`.

2. Installez Rust 1.95 ou plus récent avec [rustup](https://rustup.rs), puis chargez-le dans votre shell :

   ```bash
   curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
   . "$HOME/.cargo/env"
   rustc --version   # doit afficher 1.95 ou plus récent
   ```

3. Récupérez les sources et compilez le binaire de production :

   ```bash
   git clone https://github.com/jeremygachet/rust-ocria-windows-linux.git
   cd rust-ocria-windows-linux
   cargo build --release
   ```

4. Lancez-le, ou installez-le dans `~/.cargo/bin` :

   ```bash
   ./target/release/ocria-nano-desktop
   cargo install --path .
   ```

5. Installez LiteParse et le modèle, une seule fois, comme décrit dans la section « Comment installer OCRia-nano Desktop ? » ci-dessus : cliquez sur les boutons de l'application, ou lancez `cargo install liteparse --version =2.26.0 --locked` puis `lit models pull ocria-nano` dans un terminal.

Pour lancer les tests, utilisez `cargo t` (un alias de `cargo test --all-features`). Le [guide technique](docs/technical.fr.md) couvre la compilation sous Windows, les tests et la CI.

## Comment installer le plugin Claude Code ?

Le plugin permet à Claude de convertir vos PDF quand vous le demandez avec vos mots. Il fonctionne sans l'application de bureau et sans Rust.

1. Installez [Node.js](https://nodejs.org) 18 ou plus récent, avec npm, et Git si vous ne les avez pas.
2. Dans Claude Code, lancez ces commandes une par une :

   ```
   /plugin marketplace add jeremygachet/rust-ocria-windows-linux
   /plugin install ocria-nano@jeremygachet
   /reload-plugins
   ```

   LiteParse est installé avec le plugin.
3. Demandez par exemple « convertis les PDF de ce dossier en Markdown ». La première fois, Claude demande votre accord avant de télécharger le modèle OCRia-nano (environ 75 Mo, plus ONNX Runtime : 160 Mo sous Windows).

La [licence du modèle](#ocria-nano-est-il-gratuit-pour-un-usage-commercial) s'applique aussi au plugin. Pour éviter sa limite commerciale, demandez à Claude d'utiliser Tesseract.

Le PDF est converti sur votre ordinateur, mais le texte que Claude lit dans le résultat est envoyé à Claude. Le plugin est testé dans Claude Code sous Windows ; il n'a pas été testé sous macOS, ni dans Chat et Cowork.

Pour aller plus loin : la [page du plugin](plugins/ocria-nano/README.fr.md) (utilisation, mise à jour, dépannage) et le [guide administrateur](docs/admin/guide-admin.fr.md) (déploiement dans toute une organisation).

## Comment convertir mon premier PDF ?

1. Lancez `ocria-nano-desktop`. Le premier démarrage déroule une visite guidée en quatre étapes ; **Passer** la ferme. Répondez ensuite à la question sur LiteParse si l'application la pose.
2. Choisissez le format dans la liste, puis le dossier de destination avec le bouton placé à côté de **Destination**. Par défaut, c'est votre dossier Documents.
3. Déposez des PDF sur la fenêtre, ou cliquez sur la zone de dépôt.
4. Attendez **Terminé** sur chaque ligne, puis cliquez sur le bouton 📂 de la ligne (**Ouvrir le dossier**) pour voir les résultats.

## Questions fréquentes

### OCRia-nano Desktop envoie-t-il mes PDF dans le cloud ?

Non. OCRia-nano Desktop n'envoie aucun PDF dans le cloud : les conversions s'exécutent sur votre ordinateur, par l'intermédiaire de `lit`, toujours avec `--ocr-backend ocria-nano`, qui fonctionne hors ligne une fois le modèle installé. L'application n'effectue elle-même aucun appel réseau. Deux opérations téléchargent des fichiers, chacune lancée par votre clic comme processus enfant de l'application : `cargo install` récupère LiteParse sur crates.io (et, pendant la compilation, quelques composants sur github.com), et `lit models pull ocria-nano` télécharge le modèle. Aucune de ces commandes ne reçoit vos PDF. Vous pouvez aussi lancer les deux dans un terminal.

### Est-il sûr de laisser OCRia-nano Desktop installer LiteParse ?

Rien ne s'exécute avant votre clic sur **Installer** dans la boîte de dialogue ou dans le bandeau. L'application lance une seule commande fixe, affichée dans la boîte de dialogue : `cargo install liteparse --version =2.26.0 --locked`. Aucun shell n'intervient, et aucun texte que vous saisissez n'atteint la commande. Elle installe `lit` pour votre compte utilisateur uniquement, dans le dossier `bin` de cargo (`~/.cargo/bin` sous Ubuntu, `%USERPROFILE%\.cargo\bin` sous Windows). La compilation conserve aussi des composants téléchargés dans des dossiers de cache de votre profil utilisateur et travaille dans un dossier temporaire. Un bouton **Annuler** arrête l'installation, tout comme la fermeture de la fenêtre ; cargo est alors tué avant d'avoir pu supprimer son dossier temporaire `cargo-install…`, que vous pouvez supprimer à la main. Le [guide d'utilisation](docs/user-guide.fr.md) liste ce qui est téléchargé et les hôtes à autoriser si un pare-feu bloque l'installation.

### Que faire si Rust n'est pas installé sur mon ordinateur ?

Lancez quand même l'installation (**Installer** dans la boîte de dialogue, **Installer LiteParse** dans le bandeau) : le bandeau indique alors « Rust est nécessaire pour installer LiteParse » et renvoie vers [rustup.rs](https://rustup.rs). Installez Rust, puis cliquez sur **Réessayer** dans l'application. Elle cherche `cargo` dans `~/.cargo/bin` (`%USERPROFILE%\.cargo\bin` sous Windows) en plus du `PATH` : inutile de la relancer. Si vous préférez ne pas installer Rust, lancez `npm i -g @llamaindex/liteparse` (il faut Node.js) ou indiquez l'emplacement d'un `lit` existant dans **Réglages**, **Exécutable LiteParse**.

### Quel thème OCRia-nano Desktop utilise-t-il par défaut ?

Le thème clair : une fenêtre blanche avec une zone de dépôt bleu clair entourée d'une bordure bleue en tirets. La zone passe à un bleu plus soutenu pendant que des fichiers survolent la fenêtre.

### Peut-on changer le thème d'OCRia-nano Desktop ?

Oui. Ouvrez le menu (☰), choisissez **Réglages**, puis sélectionnez **Clair**, **Sombre** ou **Système** dans **Apparence**. La fenêtre change aussitôt et le choix est enregistré. **Système** suit le mode clair ou sombre de votre système d'exploitation, et prend le sombre quand le système ne le dit pas.

### Peut-on convertir plusieurs PDF à la fois ?

Oui. OCRia-nano Desktop accepte jusqu'à 10 PDF à la fois ; la limite se règle de 1 à 500 dans les réglages. Deux conversions tournent en parallèle par défaut (réglable de 1 à 16) ; les autres fichiers attendent leur tour, dans l'ordre où vous les avez ajoutés.

### OCRia-nano Desktop convertit-il entièrement les PDF très longs ?

Oui. L'application demande à `lit` de lire jusqu'à 100 000 pages, alors que `lit` seul s'arrête après 1 000 pages : un PDF de 1 200 pages est converti en entier.

### OCRia-nano Desktop extrait-il les images d'un PDF ?

Non. LiteParse peut repérer l'emplacement d'une figure par un lien de substitution comme `![](img_p1_1.png)`, qui pointe vers un fichier image qu'il n'écrit que sur demande. L'application ne demande jamais d'images : pour le Markdown, elle transmet donc `--image-mode off` et le fichier ne contient aucun lien d'image. Les sorties texte et JSON n'en contiennent jamais.

### La sortie Markdown conserve-t-elle les en-têtes et pieds de page ?

Oui. Par défaut, LiteParse retire du Markdown les textes qui se ressemblent en haut ou en bas de plusieurs pages. De vrais titres, comme « Facture 2026-1 » et « Facture 2026-2 », peuvent ainsi disparaître sans aucune erreur. Pour le Markdown, l'application transmet donc `--keep-headers-footers` afin de ne perdre aucun titre. En contrepartie, les vrais en-têtes et pieds de page répétés sont conservés eux aussi et apparaissent à chaque page. Les sorties texte et JSON conservent toujours ces textes.

### Quel format de sortie choisir ?

Markdown, le format par défaut, convient au texte avec titres et tableaux. Le texte brut donne le contenu sans mise en forme. Le JSON s'adresse aux programmes : il contient le texte avec sa position dans la page.

### Pourquoi l'application indique-t-elle que `lit` n'est pas LiteParse ?

L'application a essayé tous les `lit` qu'elle connaît, et aucun n'a affiché « OSS document parsing tool » (compilation par cargo) ou « Fast, lightweight PDF and document parsing » (paquet npm) dans la sortie de `lit --help`. Elle essaie, dans cet ordre, le fichier indiqué dans **Réglages**, chaque `lit` de votre `PATH`, puis le `lit` des dossiers `bin` de cargo. Le premier qui est LiteParse l'emporte : l'outil de test de LLVM, souvent en tête du `PATH` sous Ubuntu, ne masque donc plus un LiteParse installé par `cargo install` ou npm. Sous Windows, l'application reconnaît aussi le `lit.cmd` qu'installe npm. Si vous voyez ce message, installez LiteParse (bouton **Installer LiteParse**, `cargo install liteparse` ou `npm i -g @llamaindex/liteparse`) ou indiquez son emplacement dans **Réglages**, **Exécutable LiteParse**.

### OCRia-nano est-il gratuit pour un usage commercial ?

Cela dépend de votre entreprise. L'application est sous licence MIT OR Apache-2.0 et LiteParse sous Apache-2.0, mais les poids du modèle OCRia-nano ont leur propre licence, fondée sur Open RAIL-M, avec un seuil d'usage commercial de 2 millions de dollars américains de chiffre d'affaires ou de financement : voir l'avertissement en haut de cette page. L'application ne distribue pas les poids : c'est `lit` qui les télécharge.

### Comment convertir un PDF protégé par mot de passe ?

Ouvrez le menu (☰), choisissez **Réglages**, saisissez le mot de passe dans **Mot de passe du PDF**, puis ajoutez le fichier. Le mot de passe reste en mémoire et n'est jamais écrit sur le disque. Il est transmis à `lit` sur sa ligne de commande : pendant la conversion, les autres utilisateurs du même ordinateur peuvent donc le voir dans la liste des processus.

### OCRia-nano Desktop écrase-t-il les fichiers existants ?

Non. Si `rapport.md` existe déjà dans le dossier de destination, le nouveau fichier s'appelle `rapport (1).md`, puis `rapport (2).md`, et ainsi de suite.

### Le glisser-déposer fonctionne-t-il dans la session Wayland d'Ubuntu ?

Oui. Sous Linux, l'application demande une fenêtre X11, qui passe par XWayland dans une session Wayland, car les fichiers déposés ne sont signalés que là. Si votre session n'a pas de serveur X (la variable `DISPLAY` est vide), la fenêtre est en Wayland natif et ignore les fichiers déposés : cliquez sur la zone de dépôt pour choisir les fichiers.

### OCRia-nano Desktop fonctionne-t-il sous macOS ?

OCRia-nano Desktop n'a pas été testé sous macOS. Les plateformes prises en charge sont Windows 10 et 11 et Ubuntu 22.04 et suivantes.

### Que se passe-t-il si je ferme la fenêtre pendant une conversion ?

L'application arrête tous les processus `lit` en cours, avec ceux qu'ils ont lancés, supprime les fichiers de sortie incomplets et abandonne les fichiers en attente. Elle arrête aussi une installation de LiteParse ou un téléchargement du modèle en cours. Aucune confirmation n'est demandée.

## Documentation

- [Guide d'utilisation](docs/user-guide.fr.md) : installation, premier lancement, conversion, réglages, dépannage.
- [Guide d'utilisation en anglais](docs/user-guide.en.md) : le même guide en anglais.
- [Guide technique](docs/technical.fr.md) : architecture, intégration de `lit`, file d'attente, compilation, tests, CI, contribution.
- [Guide technique en anglais](docs/technical.en.md) : le même guide en anglais.
- [Plugin Claude Code](plugins/ocria-nano/README.fr.md) et [guide administrateur](docs/admin/guide-admin.fr.md) : installation pour une personne ou toute une organisation.
- [README en anglais](README.md) : la même page en anglais.

## Sous quelle licence OCRia-nano Desktop est-il distribué ?

OCRia-nano Desktop est distribué sous licence MIT OR Apache-2.0, au choix : voir [LICENSE-MIT](LICENSE-MIT) et [LICENSE-APACHE](LICENSE-APACHE). LiteParse et les poids d'OCRia-nano ont leurs propres licences ; voir la question sur l'usage commercial plus haut.
