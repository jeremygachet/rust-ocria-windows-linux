English | [Français](README.fr.md)

# OCRia-nano plugin for Claude Code

This plugin lets Claude convert scanned and digital PDFs to Markdown, text or JSON on your computer, with [LiteParse](https://github.com/run-llama/liteparse) and its OCRia-nano model. It uses the same engine as [OCRia-nano Desktop](../../README.md) but does not need the app.

## Install

In Claude Code:

```
/plugin marketplace add jeremygachet/rust-ocria-windows-linux
/plugin install ocria-nano@jeremygachet
/reload-plugins
```

The plugin needs Node.js 18 or later, LiteParse and the model. If LiteParse or the model is missing, Claude tells you and asks before installing it. To install them yourself:

```
npm i -g @llamaindex/liteparse@2.26.0
lit models pull ocria-nano
```

The model weights have their own Open RAIL-M-based licence: read it before commercial use.

## Use

Ask in your own words, for example "convert the scans in this folder to Markdown", or call the skill with `/ocria-nano:convert`.

- Results go next to each PDF unless you name another folder. Existing files are never overwritten: `report.md` becomes `report (1).md`.
- Each PDF is reported as converted, empty or failed, with the reason.
- The conversion runs on your computer. The text that Claude reads from the result is sent to Claude as part of the conversation.

## Update

Run `/plugin marketplace update jeremygachet`, then `/plugin update ocria-nano@jeremygachet`.

## Develop

```
node --test plugins/ocria-nano/tests/convert.test.mjs
claude plugin validate --strict .
claude --plugin-dir plugins/ocria-nano
```

Increase `version` in `.claude-plugin/plugin.json` with every change: users only receive an update when it changes. It is independent of the app's version.
