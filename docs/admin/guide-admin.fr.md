# Déployer le plugin OCRia-nano : guide administrateur

Ce plugin permet à Claude Code de convertir des PDF, scannés ou non, en Markdown, texte ou JSON, directement sur l'ordinateur du collaborateur. Ce guide s'adresse à la personne qui le déploie. Comptez trois étapes : publier le plugin dans un dépôt Git, l'activer dans les réglages gérés de Claude Code, vérifier sur un poste.

## Avant de commencer

### La licence du modèle OCRia-nano

Le plugin sait lire les scans avec deux moteurs. **La configuration de ce guide impose Tesseract : aucune licence n'est à acheter.**

| Moteur | Licence | Dans ce guide |
|---|---|---|
| Tesseract | Apache 2.0, usage en entreprise libre | Imposé |
| OCRia-nano (LlamaIndex) | Licence commerciale nécessaire si l'entreprise a dépassé 2 M$ de chiffre d'affaires l'an dernier ou a levé plus de 2 M$, sauf pour une évaluation | Bloqué |

Pour utiliser OCRia-nano, faites d'abord valider sa [licence](https://huggingface.co/llamaindex/OCRia-nano/blob/main/LICENSE) par votre service juridique, puis voyez « Réglages » plus bas. Ce résumé ne remplace pas un avis juridique.

### Où le plugin fonctionne

| Application | État |
|---|---|
| Claude Code sous Windows | Testé |
| Claude Code sous Ubuntu | Installation et lecture d'un PDF numérique testées ; OCR d'un scan non testé |
| Claude Code sous macOS | Non testé |
| Chat et Cowork (claude.ai) | Non testés : ne les annoncez pas à vos utilisateurs |

### Ce qu'il faut

- **Sur chaque poste :** Claude Code, Git, et [Node.js](https://nodejs.org) 18 ou plus récent, avec npm. Sans npm, le plugin s'installe mais ne peut rien convertir.
- **Côté Claude :** une offre Team ou Enterprise et le rôle Owner, pour passer par la console. Sinon, un outil de gestion de parc (Intune, GPO, Jamf).
- **Un dépôt Git** que tous les postes peuvent lire.
- **Le réseau,** si un pare-feu filtre les sorties :

| Hôte | Utilité | Quand |
|---|---|---|
| Votre serveur Git | Le plugin | Installation et mises à jour |
| `registry.npmjs.org` | LiteParse, le moteur de conversion (environ 60 Mo) | Installation et mises à jour |
| `github.com` et `raw.githubusercontent.com` | Données de langue de Tesseract (4 Mo pour le français, 15 Mo pour l'anglais) | Premier scan dans chaque langue |

## Étape 1 : publier le plugin

1. Créez un dépôt, de préférence privé, dans votre organisation Git.
2. Copiez-y tout le contenu du dossier `marketplace` de ce paquet, y compris le dossier caché `.claude-plugin`, à la racine du dépôt.
3. Envoyez le tout sur la branche par défaut.

Si le dépôt est privé, chaque poste le télécharge avec les identifiants Git du collaborateur : vérifiez qu'ils y ont accès en lecture.

## Étape 2 : activer le plugin

Dans claude.ai, ouvrez **Organization settings > Claude Code > Managed settings** et ajoutez ces clés. Remplacez `VOTRE-ORG/VOTRE-DEPOT`.

```json
{
  "extraKnownMarketplaces": {
    "company-plugins": {
      "source": { "source": "github", "repo": "VOTRE-ORG/VOTRE-DEPOT" },
      "autoUpdate": true
    }
  },
  "enabledPlugins": {
    "ocria-nano@company-plugins": true
  },
  "env": {
    "OCRIA_ENGINE": "tesseract",
    "OCRIA_LANG": "fra+eng"
  }
}
```

Le même contenu est dans `managed-settings.example.json`.

- **Vous avez déjà des réglages gérés ?** Ajoutez ces clés à l'existant, ne le remplacez pas.
- **Vous limitez les marketplaces** avec `strictKnownMarketplaces` ? Ajoutez-y votre dépôt, sinon le plugin sera refusé.
- **Votre dépôt n'est pas sur GitHub ?** Utilisez `{ "source": "git", "url": "https://…" }`.

**Sans la console,** déposez ce JSON dans `managed-settings.json`, à cet emplacement :

| Système | Emplacement |
|---|---|
| Windows | `C:\Program Files\ClaudeCode\managed-settings.json` |
| macOS | `/Library/Application Support/ClaudeCode/managed-settings.json` |
| Linux | `/etc/claude-code/managed-settings.json` |

Par défaut, une seule source s'applique : si la console fournit des réglages, ce fichier est ignoré.

## Étape 3 : vérifier sur un poste

1. Ouvrez une nouvelle session Claude Code.
2. Tapez `/plugin` : `ocria-nano` doit être dans la liste.
3. Demandez « Vérifie l'installation du plugin ocria-nano ». La réponse doit mentionner `READY tesseract`.
4. Demandez la conversion d'un PDF scanné sans données sensibles, et comparez le résultat à l'original.

Validez ces quatre points sur un ou deux postes pilotes avant d'annoncer le plugin.

## Message pour les collaborateurs

> Claude Code sait maintenant convertir vos PDF, même scannés. Demandez par exemple : « Convertis les PDF de ce dossier en Markdown » ou « Quel est le total de cette facture scannée ? ». Le résultat est enregistré à côté du PDF et aucun fichier n'est écrasé. Relisez les montants, dates et références : l'OCR peut se tromper. Le PDF est converti sur votre poste, mais le texte que Claude lit est envoyé à Claude : respectez les règles habituelles sur les données confidentielles.

## Données et sécurité

- **Conversion locale :** le PDF n'est envoyé à aucun service d'OCR.
- **Ce qui part vers Claude :** le texte, et parfois l'image d'une page, que Claude lit pour répondre. Vos règles de confidentialité pour Claude s'appliquent.
- **Autorisations :** le script de conversion s'exécute sans demander d'accord à chaque fois. Les autres commandes suivent vos règles de permissions.
- **Mot de passe d'un PDF :** il est visible dans la conversation et, pendant la conversion, dans la liste des processus du poste.
- **Versions figées :** LiteParse est verrouillé à la version 2.26.0, avec contrôle d'intégrité par npm et sans exécution de scripts d'installation.

## Réglages

| Variable (`env`) | Valeurs | Effet |
|---|---|---|
| `OCRIA_ENGINE` | `tesseract`, `ocria-nano` | Impose le moteur. Avec `tesseract`, le plugin refuse d'utiliser et de télécharger le modèle OCRia-nano. |
| `OCRIA_LANG` | `fra`, `eng`, `fra+eng`… | Langue par défaut des scans, pour Tesseract. |
| `TESSDATA_PREFIX` | Un dossier | Données de langue déjà téléchargées, pour les postes sans accès à GitHub. |

`OCRIA_ENGINE` évite les erreurs, ce n'est pas un verrou de sécurité : un utilisateur peut toujours installer un autre logiciel sur son poste, si vos règles le permettent.

## Mettre à jour et retirer

- **Mettre à jour :** remplacez le contenu du dépôt par le dossier `marketplace` du nouveau paquet. Avec `autoUpdate`, Claude Code met les postes à jour en arrière-plan. Pour forcer un poste : lancez `claude plugin marketplace update company-plugins`, puis ouvrez une nouvelle session. Un changement n'est distribué que si le numéro de `version` augmente.
- **Retirer :** mettez `"ocria-nano@company-plugins": false` dans `enabledPlugins`. Le plugin est alors bloqué sur tous les postes.

## Dépannage

| Symptôme | Cause probable | Solution |
|---|---|---|
| Le plugin n'apparaît pas dans `/plugin` | Dépôt inaccessible ou réglages non reçus | Vérifiez l'accès Git depuis le poste, puis rouvrez Claude Code |
| « not in the allowed marketplace list » | `strictKnownMarketplaces` | Ajoutez votre dépôt à la liste |
| `MISSING lit` | npm absent ou `registry.npmjs.org` bloqué pendant l'installation | Installez Node.js, ouvrez l'accès, puis lancez `claude plugin install ocria-nano@company-plugins` sur le poste et ouvrez une nouvelle session |
| Échec au premier scan | Données de langue bloquées | Ouvrez l'accès à GitHub ou utilisez `TESSDATA_PREFIX` |
| Accents faux | Mauvaise langue | Vérifiez `OCRIA_LANG` ou précisez la langue dans la demande |
| « Your organisation chose tesseract » | `OCRIA_ENGINE` fait son travail | Rien à faire |

## Documentation officielle de Claude

- [Gérer les plugins Claude Code d'une organisation](https://code.claude.com/docs/en/plugins/org)
- [Réglages gérés par la console](https://code.claude.com/docs/en/server-managed-settings)
