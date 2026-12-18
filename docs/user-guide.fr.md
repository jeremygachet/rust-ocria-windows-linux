[English](user-guide.en.md) | Français

# Guide d'utilisation d'OCRia-nano Desktop

OCRia-nano Desktop est une application de bureau gratuite et locale qui convertit des PDF en Markdown, texte ou JSON avec OCRia-nano de LlamaIndex, sous Windows et Ubuntu. Ce guide s'adresse aux personnes qui utilisent l'application. Les notes de compilation et de conception se trouvent dans le [guide technique](technical.fr.md) ; la présentation du projet est dans le [README](../README.fr.md).

## De quoi ai-je besoin avant l'installation ?

| Prérequis | Détails |
|---|---|
| Système d'exploitation | Windows 10 ou 11 (x86_64), ou Ubuntu 22.04 et suivantes (x86_64). macOS n'est pas testé. |
| Chaîne d'outils Rust | Pour installer LiteParse avec `cargo`, et pour compiler l'application depuis les sources. |
| LiteParse | Fournit la commande `lit`, qui réalise la conversion. |
| Modèle OCRia-nano | Environ 60 Mo, téléchargés une fois avec `lit models pull ocria-nano` <!-- verify -->. |
| Matériel | Un processeur suffit. OCRia-nano est un petit modèle de 8 à 32 millions de paramètres. |

## Comment installer LiteParse, le modèle et l'application ?

### Installer Rust

Suivez les instructions de [rustup.rs](https://rustup.rs). Sous Windows, rustup commence par vous demander d'installer les outils de compilation C++ de Microsoft ; acceptez.

### Installer LiteParse

Dans un terminal :

```
cargo install liteparse
```

La commande place `lit` dans le dossier `bin` de Cargo (`~/.cargo/bin` sous Ubuntu, `%USERPROFILE%\.cargo\bin` sous Windows), que rustup ajoute à votre `PATH`. Pour vérifier, lancez `lit --help` : la première ligne doit commencer par « OSS document parsing tool » <!-- verify -->. Des lanceurs `lit` existent aussi via npm et pip ; l'application accepte n'importe quel `lit` qui affiche cette ligne. Le [dépôt LiteParse](https://github.com/run-llama/liteparse) <!-- verify --> décrit ces options.

Sous Ubuntu, l'outil de test de LLVM porte lui aussi le nom `lit`. S'il passe en premier dans votre `PATH`, reportez-vous plus bas à « Pourquoi l'application indique-t-elle que `lit` n'est pas LiteParse ? ».

### Installer le modèle OCRia-nano

Ni l'application ni LiteParse n'embarquent le modèle : `lit` le télécharge une fois. Deux méthodes :

- Dans l'application : quand le modèle manque, la zone de dépôt laisse la place au message « Le modèle OCRia-nano n'est pas installé » et à un bouton **Installer le modèle OCRia-nano** <!-- verify -->. Pendant l'installation, l'application affiche « Installation d'OCRia-nano… » et la dernière ligne de progression de `lit`. Il n'y a pas de bouton d'annulation ; fermer l'application interrompt le téléchargement. Si le téléchargement échoue, le texte de l'erreur s'affiche avec un bouton **Réessayer**.
- Dans un terminal : `lit models pull ocria-nano`.

Le téléchargement vient de `huggingface.co` (le modèle), de `github.com` et de `api.nuget.org` (ONNX Runtime) <!-- verify -->. Si un pare-feu les bloque, autorisez ces hôtes pour cette seule étape. Ensuite, les conversions fonctionnent hors ligne. `lit` affiche un avis de licence pendant le téléchargement ; lisez-le, car les poids du modèle ont leur propre licence (voir la FAQ plus bas).

### Installer l'application

Il n'existe pas encore d'installateur : l'application est un unique fichier exécutable. Deux possibilités :

- Téléchargez l'artefact `ocria-nano-desktop-ubuntu-latest` ou `ocria-nano-desktop-windows-latest` d'une exécution réussie du [workflow CI](https://github.com/jeremygachet/rust-ocria-windows-linux/actions) <!-- verify -->. GitHub demande de se connecter pour télécharger un artefact, ne le garde que pour une durée limitée, et l'archive ne conserve pas le droit d'exécution : sous Ubuntu, lancez `chmod +x ocria-nano-desktop` après la décompression.
- Compilez-la depuis un clone du dépôt : `cargo install --path .`. Sous Ubuntu, il faut pour cela quelques bibliothèques système, que le [guide technique](technical.fr.md) liste.

## Que se passe-t-il au premier lancement ?

L'application commence par vérifier LiteParse et le modèle, ce qui prend un instant ; l'écran affiche « Vérification de LiteParse… » <!-- verify -->. Si la vérification révèle un problème, un bandeau remplace la zone de dépôt :

| Bandeau | Cause | Que faire |
|---|---|---|
| LiteParse (`lit`) est introuvable | Aucun `lit` dans le `PATH` et aucun chemin défini | Lancez `cargo install liteparse`, ou indiquez le chemin dans **Réglages**. |
| Le `lit` trouvé sur cet ordinateur n'est pas LiteParse | Un autre programme nommé `lit` a été trouvé | Installez LiteParse et indiquez son chemin dans **Réglages**. |
| Le modèle OCRia-nano n'est pas installé | `lit` est correct, le modèle n'est pas téléchargé | Cliquez sur **Installer le modèle OCRia-nano**. |
| Le modèle OCRia-nano est incomplet | Un téléchargement précédent s'est arrêté en route | Réinstallez le modèle avec le même bouton. |

<!-- verify -->

### Que contient la visite guidée ?

Au premier lancement, une visite en quatre étapes assombrit la fenêtre sauf un élément, et affiche une courte bulle d'explication. Le compteur va de `1 / 4` à `4 / 4`. **Retour** et **Suivant** passent d'une étape à l'autre, **Passer** ferme la visite, et **Terminer** remplace **Suivant** à la dernière étape <!-- verify -->.

| Étape | Élément mis en évidence | Bulle |
|---|---|---|
| 1 | Zone de dépôt | Déposez vos PDF ici, ou cliquez pour les parcourir. |
| 2 | Liste des formats | Choisissez Markdown, texte ou JSON. |
| 3 | Bouton de destination | Choisissez le dossier où les résultats sont écrits. |
| 4 | Bouton de menu (☰) | Réglages, aide et cette visite se trouvent ici. |

<!-- verify -->

À l'étape 4, la liste des fichiers montre trois lignes d'exemple, `report.pdf`, `invoice.pdf` et `scan.pdf`, qui passent de « en attente » à « en cours » puis « terminé » au rythme d'une minuterie <!-- verify -->. La visite est une simulation : elle ne lance aucun processus et ne lit ni n'écrit aucun fichier. Elle fonctionne même quand `lit` ou le modèle manque. Les dépôts réels sont ignorés tant qu'elle est ouverte.

Terminer ou passer la visite l'enregistre comme vue. Pour la revoir, ouvrez le menu (☰) et choisissez **Afficher la démo** <!-- verify -->.

## Comment convertir des PDF ?

1. **Choisissez le format.** La liste propose Markdown (par défaut), texte et JSON. Le choix est mémorisé et s'applique aux fichiers que vous ajoutez ensuite.
2. **Choisissez le dossier de destination.** Le bouton **Destination** affiche le dossier actuel, et son chemin complet dans une infobulle. Cliquez dessus pour en choisir un autre. Au premier lancement, c'est votre dossier Documents, ou à défaut votre dossier personnel <!-- verify -->.
3. **Ajoutez des PDF.** Glissez-les dans la fenêtre, ou cliquez sur la zone de dépôt et sélectionnez des fichiers dans la boîte de dialogue (sélection multiple). La zone se met en surbrillance quand des fichiers survolent la fenêtre. La ligne sous la zone de dépôt indique combien de fichiers peuvent entrer, par exemple « jusqu'à 10 fichiers à la fois ».
4. **Suivez la liste.** La conversion démarre aussitôt ; il n'y a pas de bouton de démarrage.

Chaque fichier occupe une ligne :

| État | Signification |
|---|---|
| En attente | Le fichier est dans la file. |
| Conversion… | `lit` travaille dessus. |
| Terminé | Le fichier de sortie est écrit. La ligne affiche son nom et un bouton **Ouvrir le dossier**. |
| Échec | La conversion n'est pas allée au bout. **Détails** déplie la cause : un message traduit, le titre « Détails de LiteParse » et les 20 dernières lignes écrites par `lit` sur sa sortie d'erreur, en anglais <!-- verify -->. |

<!-- verify -->

**Effacer les terminés** apparaît dès qu'au moins une ligne est terminée ou en échec, et supprime ces lignes.

### Dans quel ordre les fichiers sont-ils convertis ?

Strictement dans l'ordre d'ajout, deux à la fois par défaut. La file ne démarre jamais un fichier avant qu'un fichier plus ancien ait démarré. Vous pouvez changer le nombre de conversions en parallèle dans les réglages ; la nouvelle valeur s'applique au prochain fichier qui démarre, et les conversions en cours ne sont pas interrompues <!-- verify -->.

### Que se passe-t-il si j'ajoute trop de fichiers, ou les mauvais ?

L'application garde les fichiers dont le nom se termine par `.pdf`, en majuscules ou en minuscules, et ignore les dossiers et les autres types de fichiers. Elle ignore aussi un fichier déjà en attente ou en cours. La limite, 10 fichiers par défaut, compte les fichiers en attente et en cours ; les lignes terminées n'y entrent pas. Quand vous en ajoutez plus que la limite ne le permet, l'application accepte les fichiers dans l'ordre où vous les avez donnés jusqu'à la limite. Un bref avis indique ce qui a été écarté, par exemple « 3 fichiers ignorés : 2 non PDF, 1 au-delà de la limite » <!-- verify -->.

### Où vont les fichiers, et comment s'appellent-ils ?

Dans le dossier de destination, avec le nom du PDF : `rapport.pdf` donne `rapport.md`, `rapport.txt` ou `rapport.json` selon le format. L'application n'écrase jamais rien. Si le nom existe, elle écrit `rapport (1).md`, puis `rapport (2).md`, et ainsi de suite. Deux fichiers de même nom venant de dossiers différents obtiennent des sorties différentes, même s'ils s'exécutent en parallèle <!-- verify -->. Les accents, les espaces et les parenthèses des noms sont conservés : `Relevé été 2026 (copie).pdf` donne `Relevé été 2026 (copie).md`.

Le dossier de destination doit exister au moment où la conversion d'un fichier démarre. Si vous l'avez supprimé après avoir ajouté le fichier, cette ligne passe en échec avec « Le dossier de destination n'existe pas » et les lignes suivantes continuent <!-- verify -->.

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

Ouvrez le menu (☰), puis **Réglages**. Les modifications sont enregistrées dès que vous les faites. Un champ à la valeur invalide affiche « Valeur invalide » en rouge et garde sa valeur précédente <!-- verify -->.

| Réglage | Valeur par défaut | Valeurs autorisées | Enregistré |
|---|---|---|---|
| Format de sortie | Markdown | Markdown, texte, JSON | Oui |
| Dossier de destination | Dossier Documents | Un dossier existant au démarrage du fichier | Oui |
| Conversions en parallèle | 2 | De 1 à 16 | Oui |
| Nombre maximal de PDF à la fois | 10 | De 1 à 500 | Oui |
| Langue de l'OCR | `eng` | Lettres minuscules, `_` et `+`, par exemple `eng`, `fra+eng` | Oui |
| Pages à convertir | Vide (toutes les pages) | Plages comme `1-5,10` | Oui |
| Mot de passe du PDF | Vide | Tout texte | Non, en mémoire seulement |
| Exécutable LiteParse | Automatique (`PATH`) | Un fichier existant | Oui |
| Langue | Langue du système si c'est le français, sinon l'anglais | English, Français | Oui |
| Visite guidée déjà vue | Non | Absent de la fenêtre | Oui |

<!-- verify -->

La fenêtre affiche aussi l'état du moteur : `lit` a-t-il été trouvé et dans quelle version, le modèle OCRia-nano est-il installé, et le bouton d'installation s'il ne l'est pas. Changer la langue modifie aussitôt les libellés de l'interface. Changer l'exécutable LiteParse déclenche une nouvelle vérification du moteur <!-- verify -->.

Les réglages sont enregistrés dans un fichier TOML : `~/.config/ocria-nano-desktop/settings.toml` sous Ubuntu et `%APPDATA%\ocria-nano-desktop\settings.toml` sous Windows <!-- verify -->. Si vous le modifiez à la main, les nombres hors limites sont ramenés à la valeur autorisée la plus proche au démarrage, et un fichier illisible fait repartir l'application sur les valeurs par défaut. Supprimer le fichier remet tout à zéro.

## Comment convertir un PDF protégé par mot de passe ?

Ouvrez **Réglages**, saisissez le mot de passe dans **Mot de passe du PDF**, puis ajoutez le fichier. L'application le transmet à `lit` avec `--password`. Un seul mot de passe vaut pour tous les fichiers ajoutés tant qu'il est défini ; cette version n'offre pas de mot de passe par fichier.

Le mot de passe reste en mémoire et n'est pas écrit dans `settings.toml`. En revanche, il figure sur la ligne de commande du processus `lit` : tant que la conversion dure, les autres utilisateurs du même ordinateur peuvent le lire dans la liste des processus <!-- verify -->. Sur une machine partagée, utilisez un mot de passe que vous ne réutilisez pas ailleurs, ou convertissez sur votre propre machine.

## Dépannage

### Pourquoi l'application indique-t-elle que LiteParse (`lit`) est introuvable ?

L'application a cherché `lit` dans votre `PATH` et, si vous en avez défini un, au chemin configuré, sans rien trouver. Installez-le avec `cargo install liteparse`, puis relancez l'application. Si `lit` est installé dans un dossier absent de votre `PATH`, indiquez ce fichier dans **Réglages**, **Exécutable LiteParse**.

### Pourquoi l'application indique-t-elle que `lit` n'est pas LiteParse ?

Le `lit` trouvé n'a pas répondu à `lit --help` par « OSS document parsing tool » <!-- verify -->. Sous Ubuntu, c'est en général l'outil de test `lit` de LLVM. Lancez `cargo install liteparse`, puis, dans **Réglages**, cliquez sur **Parcourir…** à côté de **Exécutable LiteParse** et sélectionnez `~/.cargo/bin/lit`. Vous pouvez aussi placer `~/.cargo/bin` avant `/usr/bin` dans votre `PATH`.

### Pourquoi l'application indique-t-elle que le modèle n'est pas installé ou est incomplet ?

L'application exécute `lit models list` et exige une ligne qui commence par `ocria-nano@` et ne porte pas la mention `(incomplete` <!-- verify -->. S'il n'y en a pas, ou si la ligne est marquée incomplète, utilisez **Installer le modèle OCRia-nano**. Les conversions restent bloquées tant que la vérification n'est pas réussie.

### Pourquoi l'installation du modèle a-t-elle échoué ?

L'application affiche le texte d'erreur de `lit`, par exemple une erreur réseau. Vérifiez votre connexion et votre pare-feu (voir les hôtes cités dans « Installer le modèle OCRia-nano »), puis cliquez sur **Réessayer**. Vous pouvez aussi lancer `lit models pull ocria-nano` dans un terminal pour lire la sortie complète.

### Pourquoi une conversion a-t-elle échoué ?

Ouvrez **Détails** sur la ligne en échec. Le titre « Détails de LiteParse » est suivi des 20 dernières lignes de la sortie d'erreur de `lit`, laissées en anglais <!-- verify -->. Parmi les causes possibles : un PDF protégé par mot de passe (saisissez le mot de passe et ajoutez à nouveau le fichier) ou un PDF endommagé.

L'application signale aussi trois échecs qu'elle détecte elle-même : « Le dossier de destination n'existe pas. », « LiteParse n'a pas pu être lancé. » et « LiteParse s'est terminé sans écrire le fichier de sortie. » <!-- verify -->

### Pourquoi mon fichier n'apparaît-il pas dans la liste ?

Il a été ignoré. Consultez l'avis sous la zone de dépôt : il compte les fichiers qui n'étaient pas des PDF, ceux déjà présents dans la liste et ceux qui dépassaient la limite. Si la limite est en cause, augmentez **Nombre maximal de PDF à la fois** dans les réglages.

### Comment réinitialiser les réglages ?

Fermez l'application et supprimez `settings.toml` (son emplacement est indiqué plus haut). L'application repart avec les valeurs par défaut et écrit un nouveau fichier.

## Questions fréquentes

### OCRia-nano Desktop a-t-il besoin d'une connexion à Internet ?

Une seule fois, pour télécharger le modèle OCRia-nano. Ensuite, les conversions fonctionnent hors ligne. L'application n'effectue elle-même aucun appel réseau, et `lit` désactive la télémétrie d'ONNX Runtime <!-- verify -->.

### Puis-je ajouter des fichiers pendant que d'autres sont en cours de conversion ?

Oui. Les nouveaux fichiers se placent à la fin de la file. Les fichiers déjà en attente ou en cours comptent dans la limite.

### Convertit-il les fichiers Word, Excel, PowerPoint ou les images ?

Non. L'application n'accepte que les fichiers PDF, même si LiteParse lui-même lit davantage de formats.

### Puis-je prévisualiser ou modifier le résultat dans l'application ?

Non. L'application écrit les fichiers ; ouvrez-les avec le programme de votre choix grâce à **Ouvrir le dossier**.

### Puis-je ne convertir que certaines pages ?

Oui. Saisissez des plages dans **Pages à convertir** dans les réglages, par exemple `1-5,10`. Le réglage s'applique aux fichiers ajoutés ensuite. Laissez-le vide pour convertir toutes les pages.

### Quelles langues l'OCR sait-il lire ?

Le réglage **Langue de l'OCR** est transmis à `lit` sous la forme `--ocr-language` <!-- verify -->. La valeur par défaut est `eng`. Les codes acceptés dépendent de LiteParse et du modèle ; consultez la documentation de LiteParse pour votre version <!-- verify -->.

### OCRia-nano est-il gratuit pour un usage commercial ?

L'application est sous licence MIT OR Apache-2.0 et LiteParse sous Apache-2.0. Les poids d'OCRia-nano relèvent d'une licence distincte, fondée sur Open RAIL-M, avec un seuil d'usage commercial annoncé autour de 2 millions de dollars américains <!-- verify -->. Lisez la fiche du modèle sur Hugging Face avant tout usage en entreprise.

### Où signaler un problème ?

Ouvrez un ticket sur le [dépôt GitHub](https://github.com/jeremygachet/rust-ocria-windows-linux/issues). Indiquez votre système d'exploitation, le résultat de `lit --version` et le texte de **Détails** si une conversion a échoué.
