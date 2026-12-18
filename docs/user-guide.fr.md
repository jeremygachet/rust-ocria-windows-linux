[English](user-guide.en.md) | Français

# Guide d'utilisation d'OCRia-nano Desktop

OCRia-nano Desktop est une application de bureau gratuite et locale qui convertit des PDF en Markdown, texte ou JSON avec OCRia-nano de LlamaIndex, sous Windows et Ubuntu. Ce guide s'adresse aux personnes qui utilisent l'application. Les notes de compilation et de conception se trouvent dans le [guide technique](technical.fr.md) ; la présentation du projet est dans le [README](../README.fr.md).

## De quoi ai-je besoin avant l'installation ?

| Prérequis | Détails |
|---|---|
| Système d'exploitation | Windows 10 ou 11 (x86_64), ou Ubuntu 22.04 et suivantes (x86_64). macOS n'est pas testé. |
| Chaîne d'outils Rust | Rust 1.95 ou plus récent. Pour installer LiteParse avec `cargo`, et pour compiler l'application depuis les sources. |
| LiteParse | Fournit la commande `lit`, qui réalise la conversion. |
| Modèle OCRia-nano | Environ 90 Mo, téléchargés une fois avec `lit models pull ocria-nano`. |
| Matériel | Un processeur suffit. OCRia-nano est un petit modèle de 8 à 32 millions de paramètres. |

## Comment installer LiteParse, le modèle et l'application ?

### Installer Rust

Suivez les instructions de [rustup.rs](https://rustup.rs). L'application demande Rust 1.95 ou plus récent ; la chaîne d'outils stable actuelle, que rustup installe, est assez récente. Sous Windows, rustup commence par vous demander d'installer les outils de compilation C++ de Microsoft ; acceptez.

### Installer LiteParse

Dans un terminal :

```
cargo install liteparse
```

La commande place `lit` dans le dossier `bin` de Cargo (`~/.cargo/bin` sous Ubuntu, `%USERPROFILE%\.cargo\bin` sous Windows), que rustup ajoute à votre `PATH`. Pour vérifier, lancez `lit --help` : la première ligne doit commencer par « OSS document parsing tool ». Des lanceurs `lit` existent aussi via npm et pip ; l'application accepte n'importe quel `lit` qui affiche cette ligne. Le [dépôt LiteParse](https://github.com/run-llama/liteparse) décrit ces options.

Sous Ubuntu, l'outil de test de LLVM porte lui aussi le nom `lit`. S'il passe en premier dans votre `PATH`, reportez-vous plus bas à « Pourquoi l'application indique-t-elle que `lit` n'est pas LiteParse ? ».

### Installer le modèle OCRia-nano

Ni l'application ni LiteParse n'embarquent le modèle : `lit` le télécharge une fois. Deux méthodes :

- Dans l'application : quand le modèle manque, la zone de dépôt laisse la place au message « Le modèle OCRia-nano n'est pas installé » et à un bouton **Installer le modèle OCRia-nano**. Pendant l'installation, l'application affiche « Installation d'OCRia-nano… » et la dernière ligne de progression de `lit`. Il n'y a pas de bouton d'annulation ; fermer l'application interrompt le téléchargement. Si le téléchargement échoue, le texte de l'erreur s'affiche avec un bouton **Réessayer**.
- Dans un terminal : `lit models pull ocria-nano`.

Le téléchargement vient de `huggingface.co` (le modèle), de `github.com` et de `api.nuget.org` (ONNX Runtime). Si un pare-feu les bloque, autorisez ces hôtes pour cette seule étape. Ensuite, les conversions fonctionnent hors ligne. `lit` affiche un avis de licence pendant le téléchargement ; lisez-le, car les poids du modèle ont leur propre licence (voir la FAQ plus bas).

### Installer l'application

Il n'existe pas encore d'installateur : l'application est un unique fichier exécutable. Deux possibilités :

- Téléchargez l'artefact `ocria-nano-desktop-ubuntu-latest` ou `ocria-nano-desktop-windows-latest` d'une exécution réussie du [workflow CI](https://github.com/jeremygachet/rust-ocria-windows-linux/actions). GitHub demande de se connecter pour télécharger un artefact, ne le garde que pour une durée limitée, et l'archive ne conserve pas le droit d'exécution : sous Ubuntu, lancez `chmod +x ocria-nano-desktop` après la décompression.
- Compilez-la depuis un clone du dépôt : `cargo install --path .`. Sous Ubuntu, il faut pour cela quelques bibliothèques système, que le [guide technique](technical.fr.md) liste.

## Que se passe-t-il au premier lancement ?

L'application commence par vérifier LiteParse et le modèle, ce qui prend un instant ; l'écran affiche « Vérification de LiteParse… ». Si la vérification révèle un problème, un bandeau remplace la zone de dépôt :

| Bandeau | Cause | Que faire |
|---|---|---|
| LiteParse (`lit`) est introuvable | Aucun `lit` dans le `PATH` et aucun chemin défini | Lancez `cargo install liteparse`, ou indiquez le chemin dans **Réglages**. |
| Le programme `lit` trouvé sur cet ordinateur n'est pas LiteParse | Un autre programme nommé `lit` a été trouvé | Installez LiteParse et indiquez son chemin dans **Réglages**. |
| Le modèle OCRia-nano n'est pas installé | `lit` est correct, le modèle n'est pas téléchargé | Cliquez sur **Installer le modèle OCRia-nano**. |
| Le modèle OCRia-nano est incomplet | Un téléchargement précédent s'est arrêté en route | Réinstallez le modèle avec le même bouton. |

Tant qu'un bandeau est affiché, l'application n'accepte aucun fichier. Les deux premiers bandeaux (`lit` introuvable, ou `lit` qui n'est pas LiteParse) proposent aussi un bouton **Réessayer**, qui relance la vérification.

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

La plupart des réglages se trouvent dans la fenêtre Réglages : ouvrez le menu (☰), puis **Réglages**. Le format de sortie et le dossier de destination se règlent sur l'écran principal. Les modifications sont enregistrées dès que vous avez terminé : quand vous relâchez la souris après avoir fait glisser un nombre, quittez un champ ou appuyez sur Entrée. En attendant, la fenêtre affiche ce que vous saisissez. Une case à cocher ou la liste des langues s'enregistre aussitôt. Un champ de texte à la valeur invalide affiche « Valeur invalide » en rouge et conserve sa valeur précédente.

| Réglage | Où | Valeur par défaut | Valeurs autorisées | Enregistré |
|---|---|---|---|---|
| Format de sortie | Écran principal | Markdown | Markdown, Texte, JSON | Oui |
| Dossier de destination | Écran principal | Dossier Documents | Un dossier existant au démarrage du fichier | Oui |
| Conversions en parallèle | Fenêtre Réglages | 2 | De 1 à 16 | Oui |
| Nombre maximal de PDF à la fois | Fenêtre Réglages | 10 | De 1 à 500 | Oui |
| Langue de l'OCR | Fenêtre Réglages | `eng` | Lettres minuscules, `_` et `+`, par exemple `eng`, `fra+eng`. Sans effet pour l'instant, voir la FAQ. | Oui |
| Pages à convertir | Fenêtre Réglages | Vide (toutes les pages) | Plages comme `1-5,10` | Oui |
| Mot de passe du PDF | Fenêtre Réglages | Vide | Tout texte | Non, en mémoire seulement |
| Exécutable LiteParse | Fenêtre Réglages | Automatique (`PATH`) | Un fichier existant | Oui |
| Langue | Fenêtre Réglages | Langue du système si c'est le français, sinon l'anglais | English, Français | Oui |
| Visite guidée déjà vue | Définie à la fin de la visite guidée | Non | Absent de la fenêtre | Oui |

La fenêtre Réglages affiche aussi l'état du moteur, sous le titre « Moteur » : « LiteParse détecté (version 2.26.0) » et « Modèle OCRia-nano installé » quand tout va bien, sinon le même message et le même bouton que les bandeaux ci-dessus, bouton d'installation compris. Changer la langue modifie aussitôt les libellés de l'interface. Changer l'exécutable LiteParse déclenche une nouvelle vérification du moteur.

Les réglages sont enregistrés dans un fichier TOML : `~/.config/ocria-nano-desktop/settings.toml` sous Ubuntu et `%APPDATA%\ocria-nano-desktop\settings.toml` sous Windows. Si vous le modifiez à la main, les nombres hors limites sont ramenés à la valeur autorisée la plus proche au démarrage, un champ invalide retrouve sa propre valeur par défaut sans toucher aux autres, et un fichier illisible fait repartir l'application sur les valeurs par défaut. Supprimer le fichier remet tout à zéro.

## Comment convertir un PDF protégé par mot de passe ?

Ouvrez le menu (☰), puis **Réglages**, saisissez le mot de passe dans **Mot de passe du PDF**, puis ajoutez le fichier. L'application le transmet à `lit` avec `--password`. Un seul mot de passe vaut pour tous les fichiers ajoutés tant qu'il est défini ; cette version n'offre pas de mot de passe par fichier.

Le mot de passe reste en mémoire et n'est pas écrit dans `settings.toml`. En revanche, il figure sur la ligne de commande du processus `lit` : tant que la conversion dure, les autres utilisateurs du même ordinateur peuvent le lire dans la liste des processus. Sur une machine partagée, utilisez un mot de passe que vous ne réutilisez pas ailleurs, ou convertissez sur votre propre machine.

## Dépannage

### Pourquoi l'application indique-t-elle que LiteParse (`lit`) est introuvable ?

L'application a cherché `lit` dans votre `PATH` et, si vous en avez défini un, au chemin configuré, sans rien trouver. Installez-le avec `cargo install liteparse`, puis relancez l'application. Si `lit` est installé dans un dossier absent de votre `PATH`, indiquez ce fichier dans **Réglages**, **Exécutable LiteParse**.

### Pourquoi l'application indique-t-elle que `lit` n'est pas LiteParse ?

Le `lit` trouvé n'a pas affiché « OSS document parsing tool » en réponse à `lit --help`. Sous Ubuntu, c'est en général l'outil de test `lit` de LLVM. Lancez `cargo install liteparse`, puis, dans **Réglages**, cliquez sur **Parcourir…** à côté de **Exécutable LiteParse** et sélectionnez `~/.cargo/bin/lit`. Vous pouvez aussi placer `~/.cargo/bin` avant `/usr/bin` dans votre `PATH`.

### Pourquoi l'application indique-t-elle que le modèle n'est pas installé ou est incomplet ?

L'application exécute `lit models list` et exige une ligne qui commence par `ocria-nano@` et ne porte pas la mention `(incomplete`. S'il n'y en a pas, ou si la ligne est marquée incomplète, utilisez **Installer le modèle OCRia-nano**. Les conversions restent bloquées tant que la vérification n'est pas réussie.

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

Une seule fois, pour télécharger le modèle OCRia-nano avec `lit models pull ocria-nano`. Ensuite, les conversions fonctionnent hors ligne. L'application n'effectue elle-même aucun appel réseau, et `lit` désactive la télémétrie d'ONNX Runtime.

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

### Quelles langues OCRia-nano Desktop sait-il lire ?

OCRia-nano choisit lui-même l'écriture de chaque ligne de texte : vous n'avez donc pas de langue à choisir. Le réglage **Langue de l'OCR** est tout de même transmis à `lit` sous la forme `--ocr-language` (`eng` par défaut), mais LiteParse 2.26.0 l'ignore avec le moteur OCRia-nano : le modifier, par exemple en `fra+eng`, donne le même résultat. L'application ne contrôle que la forme du code (lettres minuscules, `_` et `+`). Consultez la documentation de LiteParse si une version ultérieure l'utilise.

### OCRia-nano est-il gratuit pour un usage commercial ?

Cela dépend de votre entreprise. L'application est sous licence MIT OR Apache-2.0 et LiteParse sous Apache-2.0. Les poids d'OCRia-nano relèvent d'une licence distincte, fondée sur Open RAIL-M, avec un seuil d'usage commercial annoncé autour de 2 millions de dollars américains. Lisez la fiche du modèle sur Hugging Face avant tout usage en entreprise.

### Où signaler un problème ?

Ouvrez un ticket sur le [dépôt GitHub](https://github.com/jeremygachet/rust-ocria-windows-linux/issues). Indiquez votre système d'exploitation, le résultat de `lit --version` et le texte de **Détails** si une conversion a échoué.
