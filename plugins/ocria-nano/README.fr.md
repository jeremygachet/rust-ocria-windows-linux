[English](README.md) | Français

# Plugin OCRia-nano pour Claude Code

Ce plugin permet à Claude de convertir des PDF, scannés ou non, en Markdown, texte ou JSON sur votre ordinateur, avec [LiteParse](https://github.com/run-llama/liteparse) et Tesseract, ou son modèle OCRia-nano si vous l'installez. Il utilise le même moteur qu'[OCRia-nano Desktop](https://github.com/jeremygachet/rust-ocria-windows-linux/blob/main/README.fr.md), mais n'a pas besoin de l'application.

## Installer

Dans Claude Code :

```
/plugin marketplace add jeremygachet/rust-ocria-windows-linux
/plugin install ocria-nano@jeremygachet
/reload-plugins
```

Il vous faut seulement [Node.js](https://nodejs.org) 18 ou plus récent, avec npm. Claude Code installe LiteParse avec le plugin, dans le dossier du plugin.

Les scans sont lus avec Tesseract, utilisable tout de suite. Précisez la langue du document dans votre demande si ce n'est pas l'anglais.

Le modèle OCRia-nano (environ 75 Mo, plus ONNX Runtime) est facultatif : demandez à Claude de l'installer, et le plugin l'utilise ensuite par défaut. Sa propre licence exige un accord commercial avec LlamaIndex pour les organisations au-dessus de 2 millions de dollars de chiffre d'affaires ou de financement, sauf pour une évaluation.

**Pour toute une organisation,** voir le [guide administrateur](https://github.com/jeremygachet/rust-ocria-windows-linux/blob/main/docs/admin/guide-admin.fr.md).

Si Claude signale que `lit` manque, l'installation automatique a échoué, par exemple parce que l'ordinateur était hors ligne. Lancez `npm i -g @llamaindex/liteparse@2.26.0` : le plugin trouve aussi un LiteParse installé ainsi.

## Utiliser

Demandez avec vos mots, par exemple « convertis les scans de ce dossier en Markdown », ou appelez le skill avec `/ocria-nano:convert`.

- Les résultats sont placés à côté de chaque PDF, sauf si vous indiquez un autre dossier. Aucun fichier existant n'est écrasé : `rapport.md` devient `rapport (1).md`.
- Chaque PDF est signalé comme converti, vide ou en échec, avec la raison.
- La conversion a lieu sur votre ordinateur. Le texte que Claude lit dans le résultat est envoyé à Claude avec la conversation.

## Mettre à jour

Lancez `/plugin marketplace update jeremygachet`, puis `/plugin update ocria-nano@jeremygachet`.

## Développer

```
npm ci --ignore-scripts --prefix plugins/ocria-nano
node --test plugins/ocria-nano/tests/convert.test.mjs
claude plugin validate --strict .
claude --plugin-dir plugins/ocria-nano
```

Augmentez `version` dans `.claude-plugin/plugin.json` à chaque modification : les utilisateurs ne reçoivent une mise à jour que si elle change. Elle est indépendante de la version de l'application. Pour changer la version de LiteParse, modifiez `package.json`, puis lancez `npm install --package-lock-only` dans ce dossier : Claude Code n'installe rien si les deux fichiers ne concordent pas.
