[English](user-guide.en.md) | Français

# Guide d'utilisation d'OCRia-nano Desktop

OCRia-nano Desktop est une application de bureau gratuite et locale qui convertit des PDF en Markdown, texte ou JSON avec OCRia-nano de LlamaIndex, sous Windows et Ubuntu. Ce guide s'adresse aux personnes qui utilisent l'application. Les notes de compilation et de conception se trouvent dans le [guide technique](technical.fr.md) ; la présentation du projet est dans le [README](../README.fr.md).

## De quoi ai-je besoin avant l'installation ?

| Prérequis | Détails |
|---|---|
| Système d'exploitation | Windows 10 ou 11 (x86_64), ou Ubuntu 22.04 et suivantes (x86_64). macOS n'est pas testé. |
| Chaîne d'outils Rust | Rust 1.95 ou plus récent. Elle fournit `cargo`, qui installe LiteParse (l'application peut le lancer pour vous), et elle sert à compiler l'application depuis les sources. |
| CMake et un compilateur C++ | Nécessaires pour compiler LiteParse. Sous Ubuntu, `sudo apt-get install build-essential cmake` fournit les deux. Sous Windows, les outils de compilation C++ de Microsoft que rustup propose, plus [CMake](https://cmake.org/download/). |
| LiteParse | Fournit la commande `lit`, qui réalise la conversion. L'application propose de l'installer au premier lancement. |
| Modèle OCRia-nano | Environ 90 Mo, téléchargés une fois avec `lit models pull ocria-nano`. |
| Connexion à Internet | Une fois pour l'installation de LiteParse (plusieurs minutes) et une fois pour le téléchargement du modèle. Les conversions n'en ont pas besoin. |
| Matériel | Un processeur suffit. OCRia-nano est un petit modèle de 8 à 32 millions de paramètres. |

## Comment installer l'application, LiteParse et le modèle ?

L'ordre est le suivant : Rust, l'application, LiteParse, le modèle. L'application peut exécuter les deux dernières étapes pour vous, chacune après un clic de votre part.

### Installer Rust

Suivez les instructions de [rustup.rs](https://rustup.rs). L'application demande Rust 1.95 ou plus récent ; la chaîne d'outils stable actuelle, que rustup installe, est assez récente. Sous Windows, rustup commence par vous demander d'installer les outils de compilation C++ de Microsoft ; acceptez. Installez ensuite CMake si vous ne l'avez pas : `sudo apt-get install build-essential cmake` sous Ubuntu, le programme d'installation de [cmake.org](https://cmake.org/download/) sous Windows.

### Installer l'application

Il n'existe pas encore d'installateur : l'application est un unique fichier exécutable. Trois possibilités :

- Téléchargez-la depuis la [dernière version](https://github.com/jeremygachet/rust-ocria-windows-linux/releases/latest). Sous **Assets**, prenez `ocria-nano-desktop-v<version>-windows-x86_64.exe` sous Windows ou `ocria-nano-desktop-v<version>-linux-x86_64` sous Ubuntu. Aucune connexion n'est nécessaire. Sous Ubuntu, rendez le fichier exécutable : `chmod +x ocria-nano-desktop-v<version>-linux-x86_64`. À côté de chaque fichier se trouve un fichier `.sha256` qui contient sa somme de contrôle : sous Ubuntu, `sha256sum -c ocria-nano-desktop-v<version>-linux-x86_64.sha256` la vérifie depuis le dossier du téléchargement ; sous Windows, `Get-FileHash` dans PowerShell affiche la valeur à comparer. Les fichiers ne sont pas signés, si bien que Windows peut vous avertir à la première exécution.
- Téléchargez l'artefact `ocria-nano-desktop-ubuntu-latest` ou `ocria-nano-desktop-windows-latest` d'une exécution réussie du [workflow CI](https://github.com/jeremygachet/rust-ocria-windows-linux/actions). GitHub demande de se connecter pour télécharger un artefact, ne le garde que pour une durée limitée, et l'archive ne conserve pas le droit d'exécution : sous Ubuntu, lancez `chmod +x ocria-nano-desktop` après la décompression.
- Compilez-la depuis un clone du dépôt : `cargo install --path .`. Sous Ubuntu, il faut pour cela quelques bibliothèques système, que le [guide technique](technical.fr.md) liste.

### Ajouter l'application au menu d'Ubuntu

Facultatif. Depuis un clone du dépôt, avec `ocria-nano-desktop` dans un dossier de votre `PATH` :

```
mkdir -p ~/.local/share/icons ~/.local/share/applications
cp -r assets/linux/hicolor ~/.local/share/icons/
cp assets/linux/ocria-nano-desktop.desktop ~/.local/share/applications/
```

L'application apparaît alors dans le menu avec son icône. Sous Windows, l'icône est dans l'exécutable.

### Installer LiteParse

Il y a trois possibilités.

- **Laisser l'application s'en charger.** Quand l'application ne trouve pas LiteParse au premier lancement, elle demande avant de faire quoi que ce soit ; la section suivante, « Que se passe-t-il au premier lancement ? », décrit la boîte de dialogue. Après votre clic sur **Installer**, l'application exécute `cargo install liteparse --version =2.26.0 --locked` et affiche la progression. Si vous cliquez sur **Pas maintenant**, le bandeau garde un bouton **Installer LiteParse**.
- **Installer le paquet npm.** Avec [Node.js](https://nodejs.org) sur votre ordinateur, dans un terminal :

  ```
  npm i -g @llamaindex/liteparse
  ```

  Le paquet est précompilé, y compris pour Windows sur ARM64 : il ne demande ni Rust, ni CMake, ni compilateur C++.
- **Le compiler à la main.** Dans un terminal :

  ```
  cargo install liteparse
  ```

  Cette commande installe la dernière version de LiteParse. L'application est testée avec la 2.26.0, la version que sa propre installation fixe ; lancez `cargo install liteparse --version =2.26.0 --locked` pour obtenir la même compilation.

Avec la première et la dernière possibilité, `lit` se retrouve dans le dossier `bin` de Cargo (`~/.cargo/bin` sous Ubuntu, `%USERPROFILE%\.cargo\bin` sous Windows). L'application y cherche même quand ce dossier n'est pas dans votre `PATH`. npm place `lit` dans son propre dossier global, qui doit être dans le `PATH` ; sinon, indiquez le chemin de `lit` dans **Réglages** (sous Windows, le fichier `lit.cmd`). Pour vérifier, lancez `lit --help` : la commande doit afficher « OSS document parsing tool » (cargo) ou « Fast, lightweight PDF and document parsing » (npm). L'application accepte n'importe quel `lit` qui affiche l'un de ces deux textes, par exemple celui de pip. Le [dépôt LiteParse](https://github.com/run-llama/liteparse) décrit ces options.

Sous Ubuntu, l'outil de test de LLVM porte lui aussi le nom `lit`. L'application essaie tous les `lit` qu'elle trouve et garde le premier qui est LiteParse : celui de LLVM ne gêne donc plus une fois LiteParse installé ; voir plus bas « Pourquoi l'application indique-t-elle que `lit` n'est pas LiteParse ? ».

### Installer le modèle OCRia-nano

Ni l'application ni LiteParse n'embarquent le modèle : `lit` le télécharge une fois. Le téléchargement du modèle garde son propre bouton : installer LiteParse ne le déclenche pas. Deux méthodes :

- Dans l'application : quand le modèle manque, la zone de dépôt laisse la place au message « Le modèle OCRia-nano n'est pas installé » et à un bouton **Installer le modèle OCRia-nano**. Pendant l'installation, l'application affiche « Installation d'OCRia-nano… » et la dernière ligne de progression de `lit`. Il n'y a pas de bouton d'annulation ; fermer l'application interrompt le téléchargement. Si le téléchargement échoue, le texte de l'erreur s'affiche avec un bouton **Réessayer**.
- Dans un terminal : `lit models pull ocria-nano`.

Le téléchargement vient de `huggingface.co` (le modèle), de `github.com` et de `api.nuget.org` (ONNX Runtime). Si un pare-feu les bloque, autorisez ces hôtes pour cette seule étape. Ensuite, les conversions fonctionnent hors ligne. `lit` affiche un avis de licence pendant le téléchargement ; lisez-le, car les poids du modèle ont leur propre licence (voir la FAQ plus bas).

## Que se passe-t-il au premier lancement ?

L'application commence par vérifier LiteParse et le modèle, ce qui prend un instant ; l'écran affiche « Vérification de LiteParse… ». Le premier lancement déroule aussi la visite guidée, décrite plus bas. Si la vérification révèle un problème, un bandeau remplace la zone de dépôt :

| Bandeau | Cause | Que faire |
|---|---|---|
| LiteParse (`lit`) est introuvable | Aucun `lit` au chemin configuré, dans le `PATH` ou dans les dossiers `bin` de cargo | Cliquez sur **Installer LiteParse**, ou lancez `npm i -g @llamaindex/liteparse` ou `cargo install liteparse` puis cliquez sur **Réessayer**, ou indiquez le chemin dans **Réglages**. |
| Installation de LiteParse… cela peut prendre plusieurs minutes | L'application exécute `cargo install` | Patientez, ou cliquez sur **Annuler**. La dernière ligne affichée par cargo apparaît sous le titre. |
| LiteParse n'a pas pu être installé | `cargo install` a échoué | Lisez les dernières lignes de l'erreur de cargo dans le bandeau, corrigez la cause, cliquez sur **Réessayer**. |
| Rust est nécessaire pour installer LiteParse | La commande `cargo` est introuvable | Installez Rust depuis [rustup.rs](https://rustup.rs), puis cliquez sur **Réessayer**. |
| Le programme `lit` trouvé sur cet ordinateur n'est pas LiteParse | Tous les `lit` trouvés sont d'autres programmes | Cliquez sur **Installer LiteParse**, ou lancez `npm i -g @llamaindex/liteparse` ou `cargo install liteparse` puis cliquez sur **Réessayer**, ou indiquez le chemin de LiteParse dans **Réglages**. |
| Le modèle OCRia-nano n'est pas installé | `lit` est correct, le modèle n'est pas téléchargé | Cliquez sur **Installer le modèle OCRia-nano**. |
| Le modèle OCRia-nano est incomplet | Un téléchargement précédent s'est arrêté en route | Réinstallez le modèle avec le même bouton. |

Tant qu'un bandeau est affiché, l'application n'accepte aucun fichier. **Réessayer** relance la vérification ; sur les bandeaux « Rust est nécessaire » et « n'a pas pu être installé », il relance plutôt l'installation.

### Comment fonctionne l'installation de LiteParse au premier lancement ?

Quand LiteParse manque et que vous n'avez pas encore répondu, une boîte de dialogue intitulée **Installer LiteParse ?** s'ouvre. Au tout premier lancement, elle attend la fin ou l'abandon de la visite guidée : les deux ne se superposent jamais. La boîte de dialogue vous indique quatre choses :

- la commande qu'elle va exécuter, telle quelle : `cargo install liteparse --version =2.26.0 --locked` ;
- que cette commande télécharge des composants depuis crates.io et github.com et les compile sur cet ordinateur, ce qui exige une connexion à Internet et peut prendre plusieurs minutes ;
- qu'il faut Rust (la commande `cargo`), CMake et un compilateur C++ (sous Windows, les Microsoft C++ Build Tools) ;
- où il range ses fichiers : LiteParse est installé pour votre compte utilisateur uniquement, sa commande `lit` va dans le dossier `bin` de cargo, les composants téléchargés sont gardés dans des dossiers de cache de votre profil utilisateur, la compilation utilise aussi un dossier temporaire, et rien d'autre n'est modifié sur l'ordinateur.

Rien ne s'exécute avant votre clic sur **Installer**. **Pas maintenant** et la touche Échap ferment la boîte sans rien installer ; un clic à côté de la boîte ne fait rien. Chacune de ces réponses est définitive : la boîte ne revient pas, et le bandeau garde un bouton **Installer LiteParse** pour plus tard. Si vous fermez l'application sans répondre, rien n'est enregistré et la boîte revient au lancement suivant. La boîte ne s'ouvre que si aucun `lit` n'est trouvé. Le bandeau d'un `lit` qui n'est pas LiteParse a lui aussi le bouton **Installer LiteParse**, mais aucune question ne le précède : votre clic est la réponse.

Après votre clic sur **Installer**, le bandeau affiche « Installation de LiteParse… cela peut prendre plusieurs minutes », avec un indicateur d'activité et la dernière ligne affichée par cargo. **Annuler** tue cargo avec tous les processus qu'il a lancés, puis l'application vérifie de nouveau. Cargo ne peut pas faire le ménage après avoir été tué ; voir « Est-il sûr de laisser OCRia-nano Desktop installer LiteParse ? » plus bas. Fermer la fenêtre arrête aussi l'installation. Quand cargo réussit, l'application vérifie de nouveau et trouve `lit` dans le dossier `bin` de cargo. Le bandeau du modèle suit en général, car le modèle a son propre bouton. Si cargo échoue, le bandeau affiche ses dernières lignes, en anglais, avec **Réessayer**.

### Que contient la visite guidée ?

Au premier lancement, une visite guidée en quatre étapes assombrit la fenêtre, à l'exception d'un élément mis en évidence, et affiche une courte bulle d'explication. Le compteur va de `1 / 4` à `4 / 4`. **Précédent** et **Suivant** passent d'une étape à l'autre, **Passer** ferme la visite guidée, et **Terminer** remplace **Suivant** à la dernière étape.

| Étape | Élément mis en évidence | Bulle |
|---|---|---|
| 1 | Zone de dépôt | Déposez vos PDF ici, ou cliquez pour les choisir. |
| 2 | Liste des formats | Choisissez Markdown, Texte ou JSON. |
| 3 | Bouton de destination | Choisissez le dossier où les résultats sont enregistrés. |
| 4 | Bouton de menu (☰) | Les réglages, l'aide et cette visite guidée se trouvent ici. |

À l'étape 4, la liste des fichiers montre trois lignes d'exemple, `report.pdf`, `invoice.pdf` et `scan.pdf`, qui passent de « En attente » à « Conversion en cours… » puis à « Terminé » selon une minuterie qui repart toutes les cinq secondes. La visite guidée est une simulation : elle ne lance aucun processus et ne lit ni n'écrit aucun fichier. Elle fonctionne même quand `lit` ou le modèle manque. Tant qu'elle est ouverte, les dépôts réels sont ignorés et le reste de la fenêtre ne réagit plus, clavier compris : seuls les boutons de la visite guidée fonctionnent.

Terminer ou passer la visite guidée l'enregistre comme vue. Pour la revoir, ouvrez le menu (☰) et choisissez **Visite guidée**.

## Visite guidée et aide : comment les ouvrir ?

Le bouton de menu (☰), en haut à droite de la fenêtre, propose trois entrées : **Réglages**, **Aide** et **Visite guidée**. **Visite guidée** relance la visite guidée depuis sa première étape, que vous l'ayez déjà vue ou non. **Aide** ouvre une fenêtre redimensionnable, dans la langue de l'interface, avec cinq sections repliables : « Fonctionnement », « Installer LiteParse et le modèle », « Formats de sortie », « Les réglages en détail » et « Dépannage ». Ce texte est une version condensée de ce guide, intégrée à l'application : il fonctionne hors ligne. Le lien **Lire le guide d'utilisation complet**, en bas de la fenêtre, ouvre ce guide sur GitHub dans la même langue. Lancer la visite guidée ferme les fenêtres Réglages et Aide, afin qu'elles ne masquent pas les éléments désignés.

## Comment convertir des PDF ?

1. **Choisissez le format.** La liste propose Markdown (par défaut), texte et JSON. Le choix est mémorisé et s'applique aux fichiers que vous ajoutez ensuite.
2. **Choisissez le dossier de destination.** Le bouton placé à côté de **Destination** affiche le nom du dernier dossier du chemin actuel, par exemple `…/Documents`, et le chemin complet dans une infobulle. Cliquez dessus pour choisir un autre dossier. Au premier lancement, la destination est votre dossier Documents, ou à défaut votre dossier personnel.
3. **Ajoutez des PDF.** Glissez-les sur la fenêtre (sous Ubuntu, voir la remarque sous les étapes), ou cliquez sur la zone de dépôt (« Déposez vos PDF ici ou cliquez pour les choisir ») et sélectionnez des fichiers dans la boîte de dialogue (sélection multiple). La zone se met en surbrillance quand des fichiers survolent la fenêtre. La ligne sous la zone de dépôt indique combien de fichiers peuvent entrer, par exemple « jusqu'à 10 fichiers à la fois ».
4. **Suivez la liste.** La conversion démarre aussitôt ; il n'y a pas de bouton de démarrage.

Sous Ubuntu, la fenêtre s'ouvre via X11 (XWayland dans la session Wayland par défaut), car le dépôt de fichiers depuis le gestionnaire de fichiers ne fonctionne pas dans une fenêtre Wayland native. Vous n'avez rien à faire. Si votre session n'a pas de serveur X (la variable `DISPLAY` est vide), la fenêtre est en Wayland natif et ignore les fichiers déposés : cliquez alors sur la zone de dépôt. Les sélecteurs de fichiers (PDF, dossier de destination, exécutable LiteParse) sont ceux du système : sous Ubuntu, ils passent par xdg-desktop-portal, avec `zenity` en secours quand aucun portail n'est disponible.

Chaque fichier occupe une ligne :

| État | Signification |
|---|---|
| En attente | Le fichier est dans la file. |
| Conversion en cours… | `lit` travaille dessus. |
| Terminé | Le fichier de sortie est écrit. La ligne affiche son nom et un bouton 📂 dont l'infobulle indique **Ouvrir le dossier**. |
| Échec | La conversion n'est pas allée au bout. **Détails** déplie la cause : un message traduit, le titre « Détails fournis par LiteParse » et les 20 dernières lignes écrites par `lit` sur sa sortie d'erreur, en anglais. |

**Effacer les fichiers terminés** apparaît dès qu'au moins une ligne est terminée ou en échec, et supprime ces lignes.

### Dans quel ordre les fichiers sont-ils convertis ?

Strictement dans l'ordre d'ajout, deux à la fois par défaut. La file ne démarre jamais un fichier avant qu'un fichier plus ancien ait démarré. Vous pouvez changer le nombre de conversions en parallèle dans les réglages ; la nouvelle valeur s'applique au prochain fichier qui démarre, et les conversions en cours ne sont pas interrompues.

### Que se passe-t-il si j'ajoute trop de fichiers, ou les mauvais ?

L'application garde les fichiers dont le nom se termine par `.pdf`, en majuscules ou en minuscules, et ignore les dossiers et les autres types de fichiers. Elle ignore aussi un fichier déjà en attente ou en cours. La limite, 10 fichiers par défaut, compte les fichiers en attente et en cours ; les lignes terminées n'y entrent pas. Quand vous en ajoutez plus que la limite ne le permet, l'application accepte les fichiers dans l'ordre où vous les avez donnés jusqu'à la limite. Un bref avis sous la zone de dépôt indique ce qui a été écarté, par exemple « 3 fichiers ignorés : 2 non PDF, 1 au-delà de la limite » ; un fichier déjà présent est compté comme « déjà dans la liste ». L'avis disparaît au bout de six secondes environ.

### Où vont les fichiers, et comment s'appellent-ils ?

Dans le dossier de destination, sous le nom du PDF : `rapport.pdf` donne `rapport.md`, `rapport.txt` ou `rapport.json` selon le format. L'application n'écrase jamais rien. Si le nom existe, elle écrit `rapport (1).md`, puis `rapport (2).md`, et ainsi de suite. Deux fichiers de même nom venant de dossiers différents obtiennent des sorties différentes, même s'ils s'exécutent en parallèle, et des noms qui ne diffèrent que par la casse (`Rapport.pdf` et `rapport.pdf`) comptent comme un même nom. Les accents, les espaces et les parenthèses des noms sont conservés : `Relevé été 2026 (copie).pdf` donne `Relevé été 2026 (copie).md`.

Le dossier de destination doit exister au moment où la conversion d'un fichier démarre. Si vous l'avez supprimé après avoir ajouté le fichier, cette ligne passe en échec avec « Le dossier de destination n'existe pas. » et les lignes suivantes continuent.

### Quels réglages s'appliquent à un fichier ?

Le format, la destination, la langue de l'OCR, les pages et le mot de passe sont copiés dans le fichier au moment de son ajout. Les modifier ensuite n'affecte que les fichiers ajoutés après. Le parallélisme fait exception : la file le lit en continu.

### Que se passe-t-il quand je ferme la fenêtre ?

Les conversions en cours s'arrêtent, les fichiers de sortie incomplets sont supprimés et les fichiers en attente sont abandonnés. L'application ne demande pas de confirmation.

## Quel format de sortie choisir ?

| Format | Extension | Contenu | À choisir pour |
|---|---|---|---|
| Markdown | `.md` | Texte structuré avec titres et tableaux | Lire et modifier ; c'est le format par défaut |
| Texte | `.txt` | Texte brut | La recherche, ou les outils qui n'ont pas besoin de mise en forme |
| JSON | `.json` | Texte avec sa position dans la page | Les programmes qui traitent le résultat |

## Que puis-je modifier dans les réglages ?

La plupart des réglages se trouvent dans la fenêtre Réglages : ouvrez le menu (☰), puis **Réglages**. Le format de sortie et le dossier de destination se règlent sur l'écran principal. Les modifications sont enregistrées dès que vous avez terminé : quand vous relâchez la souris après avoir fait glisser un nombre, quittez un champ ou appuyez sur Entrée. En attendant, la fenêtre affiche ce que vous saisissez. Une case à cocher, la liste des langues ou la liste Apparence s'enregistre aussitôt. Un champ de texte à la valeur invalide affiche « Valeur invalide » en rouge et conserve sa valeur précédente.

| Réglage | Où | Valeur par défaut | Valeurs autorisées | Enregistré |
|---|---|---|---|---|
| Format de sortie | Écran principal | Markdown | Markdown, Texte, JSON | Oui |
| Dossier de destination | Écran principal | Dossier Documents | Un dossier existant au démarrage du fichier | Oui |
| Conversions en parallèle | Fenêtre Réglages | 2 | De 1 à 16 | Oui |
| Nombre maximal de PDF à la fois | Fenêtre Réglages | 10 | De 1 à 500 | Oui |
| Langue de l'OCR | Fenêtre Réglages | `eng` | Lettres minuscules, `_` et `+`, par exemple `eng`, `fra+eng`. Sans effet pour l'instant, voir la FAQ. | Oui |
| Pages à convertir | Fenêtre Réglages | Vide (toutes les pages) | Plages comme `1-5,10` | Oui |
| Mot de passe du PDF | Fenêtre Réglages | Vide | Tout texte | Non, en mémoire seulement |
| Exécutable LiteParse | Fenêtre Réglages | Automatique (`PATH`, puis les dossiers `bin` de cargo) | Un fichier existant | Oui |
| Langue | Fenêtre Réglages | Langue du système si c'est le français, sinon l'anglais | English, Français | Oui |
| Apparence | Fenêtre Réglages | Clair | Clair, Sombre, Système | Oui |
| Visite guidée déjà vue | Définie à la fin de la visite guidée | Non | Absent de la fenêtre | Oui |
| Question sur l'installation de LiteParse traitée | Définie quand vous répondez à la boîte de dialogue du premier lancement | Non | Absente de la fenêtre | Oui |

La fenêtre Réglages affiche aussi l'état du moteur, sous le titre « Moteur » : « LiteParse détecté (version 2.26.0) » et « Modèle OCRia-nano installé » quand tout va bien, sinon le même message et les mêmes boutons que les bandeaux ci-dessus, dont **Installer LiteParse** et **Installer le modèle OCRia-nano**. Changer la langue modifie aussitôt les libellés de l'interface, et changer l'apparence redessine aussitôt la fenêtre. Changer l'exécutable LiteParse déclenche une nouvelle vérification du moteur.

Les réglages sont enregistrés dans un fichier TOML : `~/.config/ocria-nano-desktop/settings.toml` sous Ubuntu et `%APPDATA%\ocria-nano-desktop\settings.toml` sous Windows. Si vous le modifiez à la main, les nombres hors limites sont ramenés à la valeur autorisée la plus proche au démarrage, un champ invalide retrouve sa propre valeur par défaut sans toucher aux autres, et un fichier illisible fait repartir l'application sur les valeurs par défaut. Supprimer le fichier remet tout à zéro. Deux clés méritent d'être connues : `theme` contient l'apparence (`"light"`, `"dark"` ou `"system"`), et `liteparse_install_asked` indique que vous avez répondu à la boîte de dialogue du premier lancement (`true` ou `false`). Remettez-la à `false` : la boîte revient au lancement suivant, à condition qu'aucun `lit` ne soit trouvé.

## Comment convertir un PDF protégé par mot de passe ?

Ouvrez le menu (☰), puis **Réglages**, saisissez le mot de passe dans **Mot de passe du PDF**, puis ajoutez le fichier. L'application le transmet à `lit` avec `--password`. Un seul mot de passe vaut pour tous les fichiers ajoutés tant qu'il est défini ; cette version n'offre pas de mot de passe par fichier.

Le mot de passe reste en mémoire et n'est pas écrit dans `settings.toml`. En revanche, il figure sur la ligne de commande du processus `lit` : tant que la conversion dure, les autres utilisateurs du même ordinateur peuvent le lire dans la liste des processus. Sur une machine partagée, utilisez un mot de passe que vous ne réutilisez pas ailleurs, ou convertissez sur votre propre machine.

## Dépannage

### Pourquoi l'application indique-t-elle que LiteParse (`lit`) est introuvable ?

L'application a cherché `lit` à trois endroits, dans cet ordre : le fichier indiqué dans **Réglages**, **Exécutable LiteParse** (si vous en avez défini un), votre `PATH`, et les dossiers `bin` de cargo (`$CARGO_HOME/bin`, puis `~/.cargo/bin` ; `%USERPROFILE%\.cargo\bin` sous Windows). Elle n'a trouvé aucun LiteParse. Cliquez sur **Installer LiteParse** dans le bandeau, ou lancez `cargo install liteparse` dans un terminal puis cliquez sur **Réessayer** : l'application trouve un `lit` du dossier `bin` de cargo sans redémarrage. `npm i -g @llamaindex/liteparse` convient aussi, sans compilateur. L'application ne lit votre `PATH` qu'une fois, au démarrage : relancez-la après l'avoir modifié. Si `lit` est installé dans un autre dossier, indiquez ce fichier dans **Réglages**, **Exécutable LiteParse**.

Sous Windows, npm installe `lit` sous la forme `lit.cmd`. L'application reconnaît ce fichier et lance directement Node.js sur LiteParse, avec le `node.exe` placé à côté de `lit.cmd` s'il existe, sinon avec le `node` de votre `PATH`. Si Node.js manque, `lit` est considéré comme introuvable. Il en va de même pour tout autre fichier `.cmd` ou `.bat` : l'application n'en lance jamais, afin qu'aucun interpréteur de commandes ne traite vos noms de fichiers ou le mot de passe de vos PDF.

### Pourquoi l'application indique-t-elle que `lit` n'est pas LiteParse ?

Aucun des programmes `lit` trouvés par l'application n'a affiché « OSS document parsing tool » (compilation par cargo) ou « Fast, lightweight PDF and document parsing » (paquet npm) en réponse à `lit --help`. Sous Ubuntu, l'un d'eux est en général l'outil de test `lit` de LLVM. Cliquez sur **Installer LiteParse** dans le bandeau, ou lancez `cargo install liteparse` dans un terminal puis cliquez sur **Réessayer**. L'application essaie chaque `lit` dans l'ordre indiqué plus haut et garde le premier qui est LiteParse : le `lit` de LLVM, en tête de votre `PATH`, n'a donc plus d'importance une fois LiteParse dans `~/.cargo/bin` ou dans votre `PATH`. Pour utiliser un `lit` rangé ailleurs, cliquez sur **Parcourir…** à côté de **Exécutable LiteParse** dans **Réglages**.

### Pourquoi l'application indique-t-elle que le modèle n'est pas installé ou est incomplet ?

L'application exécute `lit models list` et exige une ligne qui commence par `ocria-nano@` et ne porte pas la mention `(incomplete`. S'il n'y en a pas, ou si la ligne est marquée incomplète, utilisez **Installer le modèle OCRia-nano**. Les conversions restent bloquées tant que la vérification n'est pas réussie.

### Pourquoi l'installation de LiteParse a-t-elle échoué ?

Le bandeau « LiteParse n'a pas pu être installé » affiche les dernières lignes de la sortie d'erreur de cargo, en anglais. Parmi les causes possibles : un réseau ou un pare-feu qui bloque l'un des hôtes cités dans « Est-il sûr de laisser OCRia-nano Desktop installer LiteParse ? », ou l'absence de CMake ou d'un compilateur C++. Corrigez la cause, puis cliquez sur **Réessayer**. Pour lire la sortie complète, lancez dans un terminal la commande de la boîte de dialogue : `cargo install liteparse --version =2.26.0 --locked`.

### Pourquoi l'installation du modèle a-t-elle échoué ?

L'application affiche le texte d'erreur de `lit`, par exemple une erreur réseau. Vérifiez votre connexion et votre pare-feu (voir les hôtes cités dans « Installer le modèle OCRia-nano »), puis cliquez sur **Réessayer**. Vous pouvez aussi lancer `lit models pull ocria-nano` dans un terminal pour lire la sortie complète.

### Pourquoi une conversion a-t-elle échoué ?

Ouvrez **Détails** sur la ligne en échec. Le titre « Détails fournis par LiteParse » est suivi des 20 dernières lignes de la sortie d'erreur de `lit`, laissées en anglais. Parmi les causes possibles : un PDF protégé par mot de passe (saisissez le mot de passe et ajoutez à nouveau le fichier) ou un PDF endommagé.

L'application signale aussi trois échecs qu'elle détecte elle-même : « Le dossier de destination n'existe pas. », « LiteParse n'a pas pu être lancé. » et « LiteParse s'est terminé sans écrire le fichier de sortie. » Quand `lit` échoue lui-même, le message est « LiteParse a signalé une erreur. »

### Pourquoi mon fichier n'apparaît-il pas dans la liste ?

Il a été ignoré. Consultez l'avis sous la zone de dépôt, qui reste affiché six secondes environ : il compte les fichiers qui n'étaient pas des PDF, ceux déjà présents dans la liste et ceux qui dépassaient la limite. Si la limite est en cause, augmentez **Nombre maximal de PDF à la fois** dans les réglages. Si un bandeau remplace la zone de dépôt, l'application n'accepte aucun fichier tant que le problème qu'il décrit n'est pas réglé.

### Comment réinitialiser les réglages ?

Fermez l'application et supprimez `settings.toml` (son emplacement est indiqué plus haut). L'application repart avec les valeurs par défaut et écrit un nouveau fichier.

## Questions fréquentes

### OCRia-nano Desktop a-t-il besoin d'une connexion à Internet ?

Seulement pour installer deux éléments, une fois chacun, et seulement après votre clic : LiteParse (`cargo install`, depuis crates.io et github.com) et le modèle OCRia-nano (`lit models pull ocria-nano`). Ensuite, les conversions fonctionnent hors ligne. L'application n'effectue elle-même aucun appel réseau, et `lit` désactive la télémétrie d'ONNX Runtime. Les deux téléchargements sont des processus enfants de l'application, et vous pouvez lancer les deux commandes dans un terminal à la place.

### Est-il sûr de laisser OCRia-nano Desktop installer LiteParse ?

Rien ne s'exécute avant votre clic sur **Installer** dans la boîte de dialogue ou dans le bandeau. L'application lance une seule commande fixe, affichée dans la boîte de dialogue : `cargo install liteparse --version =2.26.0 --locked`. Aucun shell n'intervient, et aucun texte que vous saisissez n'atteint la commande. `--version =2.26.0` choisit la version avec laquelle l'application est testée, et `--locked` impose à cargo les versions de dépendances publiées par LiteParse. La commande s'exécute avec vos propres droits d'utilisateur et installe `lit` pour votre compte uniquement. **Annuler** l'arrête, tout comme la fermeture de la fenêtre. La commande s'exécute depuis votre dossier personnel : ni le dossier d'où l'application a été lancée, ni un fichier qu'un autre utilisateur a laissé dans un dossier partagé comme `/tmp` ne peuvent donc changer la chaîne d'outils Rust ni la configuration qu'elle utilise (si l'application ne trouve pas votre dossier personnel, elle utilise votre dossier temporaire), et les couleurs de cargo sont désactivées pour que ses messages soient du texte simple. La commande télécharge et conserve des fichiers aux endroits suivants :

| Quoi | Téléchargé depuis | Conservé dans, par défaut |
|---|---|---|
| LiteParse et ses dépendances Rust | crates.io | Le dossier `registry` de cargo ; `lit` lui-même va dans le dossier `bin` de cargo |
| PDFium, la bibliothèque qui lit les PDF | github.com (versions publiées de `run-llama/pdfium-binaries`) | `~/.cache/pdfium-rs` sous Ubuntu, `%LOCALAPPDATA%\pdfium-rs` sous Windows |
| Code source de Tesseract et de Leptonica, et fichiers de données d'OCR | github.com | `~/.tesseract-rs` sous Ubuntu, `%APPDATA%\tesseract-rs` sous Windows |
| Fichiers produits pendant la compilation | rien n'est téléchargé | Un dossier `cargo-install…` dans votre dossier temporaire (`/tmp` sous Ubuntu, `%TEMP%` sous Windows), supprimé quand cargo se termine normalement |

Les deux derniers téléchargements viennent des scripts de compilation de deux dépendances que LiteParse 2.26.0 verrouille (`liteparse-pdfium-sys` 1.19.0 et `tesseract-rs` 0.5.1). L'application n'a aucune prise sur eux.

Si un pare-feu bloque l'installation, autorisez ces hôtes pour cette seule étape : `index.crates.io` et `static.crates.io` (les crates), `github.com`, et les hôtes vers lesquels GitHub redirige ses téléchargements : `codeload.github.com` (archives de code source), `raw.githubusercontent.com` (fichiers de données) et `objects.githubusercontent.com` (fichiers de versions publiées, comme PDFium ; GitHub a aussi servi des fichiers de versions depuis `release-assets.githubusercontent.com`). Cette liste vient des adresses des scripts de compilation et de la façon dont GitHub les redirige. Elle n'a pas été relevée lors d'une vraie installation, et GitHub peut changer les hôtes vers lesquels il redirige. Si l'installation échoue encore sur un téléchargement, l'erreur affichée dans le bandeau nomme en général l'adresse qui a été bloquée.

Cargo compile dans un dossier nommé `cargo-install…` de votre dossier temporaire et le supprime quand il se termine normalement. **Annuler** et la fermeture de la fenêtre tuent cargo en pleine compilation : il ne peut pas faire le ménage, le dossier peut donc rester, et vous pouvez le supprimer à la main.

### Que faire si Rust n'est pas installé sur mon ordinateur ?

Lancez quand même l'installation (**Installer** dans la boîte de dialogue, **Installer LiteParse** dans le bandeau). Le bandeau indique alors « Rust est nécessaire pour installer LiteParse » et renvoie vers [rustup.rs](https://rustup.rs). Installez Rust, puis cliquez sur **Réessayer** dans l'application. Elle cherche `cargo` dans le dossier `bin` de cargo (`~/.cargo/bin`, ou `%USERPROFILE%\.cargo\bin` sous Windows) en plus du `PATH` : inutile de la relancer. Rust n'est nécessaire que pour l'installation que lance l'application : si vous avez déjà LiteParse, par exemple via npm ou pip, l'application utilise le `lit` de votre `PATH`, ou celui que vous indiquez dans **Réglages**, **Exécutable LiteParse**.

### Quel thème OCRia-nano Desktop utilise-t-il par défaut ?

Le thème clair : une fenêtre blanche avec une zone de dépôt bleu clair entourée d'une bordure bleue en tirets. La zone passe à un bleu plus soutenu pendant que des fichiers survolent la fenêtre.

![OCRia-nano Desktop dans le thème clair, celui par défaut : une fenêtre blanche, une zone de dépôt bleu clair à bordure bleue en tirets, et une liste avec deux fichiers terminés, un en échec, un en cours de conversion et un en attente](images/main-window.fr.png)

### Peut-on changer le thème d'OCRia-nano Desktop ?

Oui. Ouvrez le menu (☰), choisissez **Réglages**, puis sélectionnez **Clair**, **Sombre** ou **Système** dans **Apparence**. La fenêtre change aussitôt et le choix est enregistré sous le nom `theme` dans `settings.toml`. **Système** suit le mode clair ou sombre de votre système d'exploitation, et prend le sombre quand le système ne le dit pas.

![OCRia-nano Desktop dans le thème sombre : une fenêtre sombre et une zone de dépôt bleu foncé à bordure bleue en tirets, avec la même liste de fichiers que dans le thème clair](images/main-window.dark.fr.png)

### Puis-je ajouter des fichiers pendant que d'autres sont en cours de conversion ?

Oui. OCRia-nano Desktop place les nouveaux fichiers à la fin de la file. Les fichiers déjà en attente ou en cours comptent dans la limite.

### OCRia-nano Desktop convertit-il les fichiers Word, Excel, PowerPoint ou les images ?

Non. OCRia-nano Desktop n'accepte que les fichiers PDF, même si LiteParse lui-même lit davantage de formats.

### Puis-je prévisualiser ou modifier le résultat dans OCRia-nano Desktop ?

Non. OCRia-nano Desktop se limite à écrire les fichiers ; ouvrez-les avec le programme de votre choix après un clic sur le bouton 📂 (**Ouvrir le dossier**).

### Puis-je ne convertir que certaines pages d'un PDF ?

Oui. Saisissez des plages dans **Pages à convertir** dans les réglages, par exemple `1-5,10`. Le réglage s'applique aux fichiers ajoutés ensuite. Laissez-le vide pour convertir toutes les pages.

### OCRia-nano Desktop convertit-il entièrement les PDF très longs ?

Oui. L'application demande à `lit` de lire jusqu'à 100 000 pages, alors que `lit` seul s'arrête après 1 000 pages : un PDF de 1 200 pages est converti en entier.

### OCRia-nano Desktop extrait-il les images d'un PDF ?

Non. LiteParse peut repérer l'emplacement d'une figure par un lien de substitution comme `![](img_p1_1.png)`, qui pointe vers un fichier image qu'il n'écrit que sur demande. L'application ne demande jamais d'images : pour le Markdown, elle transmet donc `--image-mode off` et le fichier ne contient aucun lien d'image. Les sorties texte et JSON n'en contiennent jamais.

### La sortie Markdown conserve-t-elle les en-têtes et pieds de page ?

Oui. Par défaut, LiteParse retire du Markdown les textes qui se ressemblent en haut ou en bas de plusieurs pages. De vrais titres, comme « Facture 2026-1 » et « Facture 2026-2 », peuvent ainsi disparaître sans aucune erreur. Pour le Markdown, l'application transmet donc `--keep-headers-footers` afin de ne perdre aucun titre. En contrepartie, les vrais en-têtes et pieds de page répétés sont conservés eux aussi et apparaissent à chaque page. Les sorties texte et JSON conservent toujours ces textes.

### Quelles langues OCRia-nano Desktop sait-il lire ?

OCRia-nano choisit lui-même l'écriture de chaque ligne de texte : vous n'avez donc pas de langue à choisir. Le réglage **Langue de l'OCR** est tout de même transmis à `lit` sous la forme `--ocr-language` (`eng` par défaut), mais LiteParse 2.26.0 l'ignore avec le moteur OCRia-nano : le modifier, par exemple en `fra+eng`, donne le même résultat. L'application ne contrôle que la forme du code (lettres minuscules, `_` et `+`). Consultez la documentation de LiteParse si une version ultérieure l'utilise.

### OCRia-nano est-il gratuit pour un usage commercial ?

Cela dépend de votre entreprise. L'application est sous licence MIT OR Apache-2.0 et LiteParse sous Apache-2.0. Les poids d'OCRia-nano relèvent d'une licence distincte, fondée sur Open RAIL-M, avec un seuil d'usage commercial annoncé autour de 2 millions de dollars américains. Lisez la fiche du modèle sur Hugging Face avant tout usage en entreprise.

### Où signaler un problème ?

Ouvrez un ticket sur le [dépôt GitHub](https://github.com/jeremygachet/rust-ocria-windows-linux/issues). Indiquez votre système d'exploitation, le résultat de `lit --version` et le texte de **Détails** si une conversion a échoué.
