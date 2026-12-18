# Claude Code plugin: design

**Intent.** Let Claude convert PDFs, scans first, with the engine of OCRia-nano Desktop.

**Goals.** Two-command install from this repository; no overwritten files; complete output; one result per PDF; consent before anything is installed.
**Non-goals.** Driving the desktop window; general LiteParse usage, which LlamaIndex's own `liteparse` skill covers; support for Claude Chat and Cowork (not tested).

## Approaches

1. **Plugin with one skill, in this repository (chosen).** Small, low context cost, same `lit` settings as the app.
2. MCP server: typed tools and more clients, but a second program to build and ship per platform.
3. LlamaIndex's plugin only: no work, but nothing specific to OCRia-nano.

## Decisions

- The plugin lives in `plugins/ocria-nano`, so only that folder is copied to users. `.claude-plugin/marketplace.json` at the root lists it.
- A Node script wraps `lit`, because tests with LiteParse 2.26.0 showed that it overwrites existing outputs and, in Markdown, drops titles that look alike from page to page. The script passes `--keep-headers-footers`, so real running headers are kept too: repeated text is better than lost text.
- LiteParse comes from npm: prebuilt, including Windows on ARM. Since plugin version 0.2.0 it is a locked dependency that Claude Code installs with the plugin; a `lit` already on the computer is the fallback.
- The model is not bundled: its licence is separate. `lit.mjs` downloads it and stays out of `allowed-tools`, so that Claude Code can ask for permission.
- OCRia-nano is the default engine; its licence limits commercial use, so the READMEs warn about it and the skill mentions it before the download. Since 0.3.0 `--engine tesseract` is the alternative, and `OCRIA_ENGINE` lets an administrator impose the engine.
- Exit code 3 means "not installed"; the skill then asks the user before installing.
