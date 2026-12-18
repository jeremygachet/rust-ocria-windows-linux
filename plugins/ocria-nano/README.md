English | [Français](README.fr.md)

# OCRia-nano plugin for Claude Code

This plugin lets Claude convert scanned and digital PDFs to Markdown, text or JSON on your computer, with [LiteParse](https://github.com/run-llama/liteparse) and its OCRia-nano model. It uses the same engine as [OCRia-nano Desktop](https://github.com/jeremygachet/rust-ocria-windows-linux/blob/main/README.md) but does not need the app.

> [!WARNING]
> **Check the licence before using OCRia-nano for work.** The plugin is free, but the OCRia-nano model it uses by default has [its own licence](https://huggingface.co/llamaindex/OCRia-nano/blob/main/LICENSE). You need a commercial licence from [LlamaIndex](https://www.llamaindex.ai/contact) if your organisation made more than $2 million in revenue last year or has raised more than $2 million, and, whatever its size, to offer a product that competes with theirs. Personal use, research and evaluation are free.
>
> To avoid this limit, ask Claude to use Tesseract instead.

## Install

In Claude Code:

```
/plugin marketplace add jeremygachet/rust-ocria-windows-linux
/plugin install ocria-nano@jeremygachet
/reload-plugins
```

You only need [Node.js](https://nodejs.org) 18 or later, with npm. Claude Code installs LiteParse with the plugin, in the plugin's own folder.

The OCRia-nano model (about 75 MB, plus ONNX Runtime: 160 MB on Windows) is downloaded once, the first time you convert a PDF. Claude tells you and asks first.

To use Tesseract instead, say so in your request and name the language of the document. To always use it, set the environment variable `OCRIA_ENGINE` to `tesseract`, and `OCRIA_LANG` to your languages, for example `fra+eng`.

**For a whole organisation,** see the [administrator guide](https://github.com/jeremygachet/rust-ocria-windows-linux/blob/main/docs/admin/admin-guide.en.md).

If Claude reports that `lit` is missing, the automatic installation failed, for example because the computer was offline. Run `npm i -g @llamaindex/liteparse@2.26.0`: the plugin also finds a LiteParse installed that way.

## Use

Ask in your own words, for example "convert the scans in this folder to Markdown", or call the skill with `/ocria-nano:convert`.

- Results go next to each PDF unless you name another folder. Existing files are never overwritten: `report.md` becomes `report (1).md`.
- Each PDF is reported as converted, empty or failed, with the reason.
- The conversion runs on your computer. The text that Claude reads from the result is sent to Claude as part of the conversation.

## Update

Run `/plugin marketplace update jeremygachet`, then `/plugin update ocria-nano@jeremygachet`.

## Develop

```
npm ci --ignore-scripts --prefix plugins/ocria-nano
node --test plugins/ocria-nano/tests/convert.test.mjs
claude plugin validate --strict .
claude --plugin-dir plugins/ocria-nano
```

Increase `version` in `.claude-plugin/plugin.json` with every change: users only receive an update when it changes. It is independent of the app's version. To change the LiteParse version, edit `package.json`, then run `npm install --package-lock-only` in this folder: Claude Code skips the installation when the two files disagree.
