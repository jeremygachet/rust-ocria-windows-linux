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

Le plugin a besoin de Node.js 18 ou plus récent, de LiteParse et du modèle. S'il manque LiteParse ou le modèle, Claude vous le dit et demande votre accord avant de l'installer. Pour les installer vous-même :

```
npm i -g @llamaindex/liteparse@2.26.0
lit models pull ocria-nano
```

Les poids du modèle ont leur propre licence, fondée sur Open RAIL-M : lisez-la avant un usage commercial.

## Utiliser

Demandez avec vos mots, par exemple « convertis les scans de ce dossier en Markdown », ou appelez le skill avec `/ocria-nano:convert`.

- Les résultats sont placés à côté de chaque PDF, sauf si vous indiquez un autre dossier. Aucun fichier existant n'est écrasé : `rapport.md` devient `rapport (1).md`.
- Chaque PDF est signalé comme converti, vide ou en échec, avec la raison.
- La conversion a lieu sur votre ordinateur. Le texte que Claude lit dans le résultat est envoyé à Claude avec la conversation.

## Mettre à jour

Lancez `/plugin marketplace update jeremygachet`, puis `/plugin update ocria-nano@jeremygachet`.

## Développer

```
node --test plugins/ocria-nano/tests/convert.test.mjs
claude plugin validate --strict .
claude --plugin-dir plugins/ocria-nano
```

Augmentez `version` dans `.claude-plugin/plugin.json` à chaque modification : les utilisateurs ne reçoivent une mise à jour que si elle change. Elle est indépendante de la version de l'application.
