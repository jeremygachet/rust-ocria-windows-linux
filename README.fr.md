[English](README.md) | Français

# OCRia-nano Desktop

OCRia-nano Desktop est une application de bureau gratuite et locale qui convertit des PDF en Markdown, texte ou JSON avec OCRia-nano de LlamaIndex, sous Windows et Ubuntu.

<!-- TODO: ajouter une capture d'écran de la fenêtre principale dans docs/images/main-window.png, texte alternatif : « Fenêtre principale d'OCRia-nano Desktop avec une zone de dépôt, une liste de formats, un bouton de destination et la liste des fichiers convertis » -->

Vous déposez un ou plusieurs PDF dans la fenêtre, vous choisissez un format et un dossier de destination, et les fichiers sont convertis sur votre ordinateur. L'application sert d'interface à `lit`, l'outil en ligne de commande de [LiteParse](https://github.com/run-llama/liteparse), l'analyseur de documents local et open source de LlamaIndex <!-- verify -->. OCRia-nano est le petit modèle d'OCR et de mise en page (de 8 à 32 millions de paramètres) que `lit` exécute sur le processeur. LlamaIndex publie les deux ; cette application est un projet distinct qui se contente de les appeler.

## Que fait OCRia-nano Desktop ?

- Ajout des PDF par glisser-déposer, ou par un clic sur la zone de dépôt qui ouvre un sélecteur de fichiers à choix multiple.
- Écriture en Markdown (par défaut), en texte brut ou en JSON. Le format choisi vaut pour les fichiers ajoutés ensuite.
- Conversion lancée dès l'ajout des fichiers, sans bouton de démarrage.
- Traitement dans l'ordre d'arrivée, deux fichiers à la fois par défaut <!-- verify -->.
- Dix PDF au plus à la fois par défaut ; les fichiers en attente ou en cours comptent, les fichiers terminés non <!-- verify -->.
- Aucun fichier écrasé : `rapport.md` devient `rapport (1).md`, puis `rapport (2).md` <!-- verify -->.
- État de chaque fichier : en attente, en cours, terminé ou en échec. Une ligne en échec se déplie sur les 20 dernières lignes écrites par `lit` sur sa sortie d'erreur <!-- verify -->.
- Fonctionnement hors ligne une fois le modèle installé. L'application n'effectue elle-même aucun appel réseau.
- Interface en français ou en anglais, selon la langue du système.
- Fenêtre d'aide et visite guidée en quatre étapes, utilisable sans `lit` ni modèle.
- À la fermeture de la fenêtre, les conversions en cours sont arrêtées et leurs fichiers partiels supprimés.

## Fiche technique

| Élément | Valeur |
|---|---|
| Plateformes | Windows 10 et 11 (x86_64), Ubuntu 22.04 et suivantes (x86_64) |
| Entrée | Fichiers PDF (`.pdf`, majuscules ou minuscules) |
| Formats de sortie | Markdown (`.md`, par défaut), texte (`.txt`), JSON (`.json`) <!-- verify --> |
| Moteur de conversion | `lit parse` de LiteParse, toujours avec `--ocr-backend ocria-nano` <!-- verify --> |
| Conversions en parallèle | 2 par défaut, de 1 à 16 <!-- verify --> |
| PDF à la fois | 10 par défaut, de 1 à 500 <!-- verify --> |
| Langue de l'OCR | `eng` par défaut <!-- verify --> |
| Langues de l'interface | Français, anglais |
| Boîte à outils graphique | [egui](https://github.com/emilk/egui) via eframe, en Rust |
| Réseau | Aucun pendant la conversion. Seul le téléchargement du modèle que vous déclenchez. |
| Licence de l'application | MIT OR Apache-2.0 <!-- verify --> |
| Licence de LiteParse | Apache-2.0 |
| Licence des poids d'OCRia-nano | Distincte, fondée sur Open RAIL-M. L'application ne les distribue pas. <!-- verify --> |

## Comment installer OCRia-nano Desktop ?

L'application a besoin de trois éléments sur votre ordinateur : `lit` de LiteParse, le modèle OCRia-nano et l'application elle-même.

1. Installez Rust avec [rustup](https://rustup.rs) si ce n'est pas déjà fait. Sous Windows, rustup vous demande aussi d'installer les outils de compilation C++ de Microsoft.
2. Installez LiteParse : `cargo install liteparse`. La source est la [page du crate liteparse sur crates.io](https://crates.io/crates/liteparse). Vérifiez avec `lit --help` : la première ligne doit commencer par « OSS document parsing tool » <!-- verify -->.
3. Installez le modèle, environ 60 Mo, une seule fois : cliquez sur **Installer le modèle OCRia-nano** dans l'application, ou lancez `lit models pull ocria-nano` dans un terminal <!-- verify -->.
4. Procurez-vous l'application. Soit vous téléchargez l'artefact `ocria-nano-desktop-ubuntu-latest` ou `ocria-nano-desktop-windows-latest` d'une exécution réussie du [workflow CI](https://github.com/jeremygachet/rust-ocria-windows-linux/actions), soit vous la compilez : `cargo install --path .` depuis un clone de ce dépôt <!-- verify -->.

Vous pouvez lancer l'application avant l'étape 3 : elle affiche alors un bandeau qui nomme l'élément manquant et un bouton pour installer le modèle. Le [guide d'utilisation](docs/user-guide.fr.md) détaille chaque étape avec les messages exacts. Pour compiler sous Ubuntu, quelques bibliothèques système sont nécessaires ; le [guide technique](docs/technical.fr.md) les liste.

## Comment convertir mon premier PDF ?

1. Lancez `ocria-nano-desktop`. Le premier démarrage déroule une visite guidée en quatre étapes ; **Passer** la ferme.
2. Choisissez le format dans la liste, puis le dossier avec le bouton **Destination**. Par défaut, c'est votre dossier Documents <!-- verify -->.
3. Déposez des PDF dans la fenêtre, ou cliquez sur la zone de dépôt.
4. Attendez **Terminé** sur chaque ligne, puis ouvrez le dossier des résultats avec **Ouvrir le dossier**.

<!-- verify -->

## Questions fréquentes

### OCRia-nano Desktop envoie-t-il mes PDF dans le cloud ?

Non. Les conversions s'exécutent sur votre ordinateur par `lit`, toujours avec `--ocr-backend ocria-nano`, qui fonctionne hors ligne une fois le modèle installé <!-- verify -->. L'application n'effectue aucun appel réseau. Le seul téléchargement est celui du modèle, réalisé par `lit models pull ocria-nano` quand vous cliquez sur le bouton d'installation ou lancez la commande vous-même.

### Peut-on convertir plusieurs PDF à la fois ?

Oui. Vous pouvez ajouter jusqu'à 10 PDF à la fois ; la limite se règle de 1 à 500 dans les réglages <!-- verify -->. Deux conversions tournent en parallèle par défaut (réglable de 1 à 16) ; les autres fichiers attendent leur tour, dans l'ordre où vous les avez ajoutés.

### Quel format de sortie choisir ?

Markdown, le format par défaut, convient au texte avec titres et tableaux. Le texte brut donne le contenu sans mise en forme. Le JSON s'adresse aux programmes : il contient le texte avec sa position dans la page.

### Pourquoi l'application indique-t-elle que `lit` n'est pas LiteParse ?

Un autre programme nommé `lit` passe en premier dans votre `PATH` ; sous Ubuntu, il s'agit souvent de l'outil de test de LLVM. L'application reconnaît LiteParse à la mention « OSS document parsing tool » dans la sortie de `lit --help` <!-- verify -->. Installez LiteParse avec `cargo install liteparse`, puis indiquez son emplacement dans **Réglages**, **Exécutable LiteParse**, si le mauvais `lit` reste prioritaire.

### OCRia-nano est-il gratuit pour un usage commercial ?

Cela dépend de votre entreprise. L'application est sous licence MIT OR Apache-2.0 et LiteParse sous Apache-2.0, mais les poids du modèle OCRia-nano ont leur propre licence, fondée sur Open RAIL-M, avec un seuil d'usage commercial annoncé autour de 2 millions de dollars américains <!-- verify -->. Lisez la licence sur la fiche du modèle OCRia-nano sur Hugging Face avant tout usage en entreprise. L'application ne distribue pas les poids : c'est `lit` qui les télécharge.

### Comment convertir un PDF protégé par mot de passe ?

Ouvrez le menu (☰), choisissez **Réglages**, saisissez le mot de passe dans **Mot de passe du PDF**, puis ajoutez le fichier. Le mot de passe reste en mémoire et n'est jamais écrit sur le disque. Il est transmis à `lit` sur sa ligne de commande : pendant la conversion, les autres utilisateurs du même ordinateur peuvent donc le voir dans la liste des processus <!-- verify -->.

### OCRia-nano Desktop écrase-t-il les fichiers existants ?

Non. Si `rapport.md` existe déjà dans le dossier de destination, le nouveau fichier s'appelle `rapport (1).md`, puis `rapport (2).md`, et ainsi de suite <!-- verify -->.

### OCRia-nano Desktop fonctionne-t-il sous macOS ?

Il n'a pas été testé sur ce système. Les plateformes prises en charge sont Windows 10 et 11 et Ubuntu 22.04 et suivantes.

### Que se passe-t-il si je ferme la fenêtre pendant une conversion ?

L'application arrête tous les processus `lit` en cours, avec ceux qu'ils ont lancés, supprime les fichiers de sortie incomplets et abandonne les fichiers en attente. Aucune confirmation n'est demandée <!-- verify -->.

## Documentation

- [Guide d'utilisation](docs/user-guide.fr.md) : installation, premier lancement, conversion, réglages, dépannage.
- [User guide en anglais](docs/user-guide.en.md) : le même guide en anglais.
- [Guide technique](docs/technical.fr.md) : architecture, intégration de `lit`, file d'attente, compilation, tests, CI, contribution.
- [Technical guide en anglais](docs/technical.en.md) : le même guide en anglais.
- [README in English](README.md)

## Licence

L'application est distribuée sous licence MIT OR Apache-2.0, au choix <!-- verify -->. LiteParse et les poids d'OCRia-nano ont leurs propres licences ; voir la question sur l'usage commercial plus haut.
