[English](README.md) | Français

# Plugin OCRia-nano pour Claude Code

Ce plugin permet à Claude de convertir des PDF, scannés ou non, en Markdown, texte ou JSON sur votre ordinateur, avec [LiteParse](https://github.com/run-llama/liteparse) et son modèle OCRia-nano. Il utilise le même moteur qu'[OCRia-nano Desktop](../../README.fr.md), mais n'a pas besoin de l'application.

## Installer

Dans Claude Code :

```
/plugin marketplace add jeremygachet/rust-ocria-windows-linux
/plugin install ocria-nano@jeremygachet
/reload-plugins
```

Il vous faut seulement [Node.js](https://nodejs.org) 18 ou plus récent, avec npm. Claude Code installe LiteParse avec le plugin, dans le dossier du plugin.

Le modèle OCRia-nano (environ 75 Mo, plus ONNX Runtime) est téléchargé une seule fois, à la première conversion : Claude vous le dit et demande d'abord votre accord. Ses poids ont leur propre licence, fondée sur Open RAIL-M : lisez-la avant un usage commercial.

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
