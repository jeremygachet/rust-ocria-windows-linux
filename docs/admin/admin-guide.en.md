# Deploy the OCRia-nano plugin: administrator guide

This plugin lets Claude Code convert PDFs, scanned or not, to Markdown, text or JSON directly on the employee's computer. This guide is for the person who deploys it. There are three steps: publish the plugin in a Git repository, turn it on in Claude Code's managed settings, check it on one computer.

## Before you start

### The licence of the OCRia-nano model

The plugin can read scans with two engines. **The configuration in this guide imposes Tesseract: there is no licence to buy.**

| Engine | Licence | In this guide |
|---|---|---|
| Tesseract | Apache 2.0, free for business use | Imposed |
| OCRia-nano (LlamaIndex) | A commercial licence is needed if the company made more than $2M in revenue last year or raised more than $2M, except for evaluation | Blocked |

To use OCRia-nano, first have your legal team approve its [licence](https://huggingface.co/llamaindex/OCRia-nano/blob/main/LICENSE), then see "Settings" below. This summary is not legal advice.

### Where the plugin works

| Application | Status |
|---|---|
| Claude Code on Windows | Tested |
| Claude Code on Ubuntu | Installation and reading a digital PDF tested; OCR of a scan not tested |
| Claude Code on macOS | Not tested |
| Chat and Cowork (claude.ai) | Not tested: do not promise them to your users |

### What you need

- **On each computer:** Claude Code, Git, and [Node.js](https://nodejs.org) 18 or later, with npm. Without npm the plugin installs but cannot convert anything.
- **On the Claude side:** a Team or Enterprise plan and the Owner role, to use the console. Otherwise, a device management tool (Intune, Group Policy, Jamf).
- **A Git repository** that every computer can read.
- **Network access,** if a firewall filters outgoing traffic:

| Host | Purpose | When |
|---|---|---|
| Your Git server | The plugin | Installation and updates |
| `registry.npmjs.org` | LiteParse, the conversion engine (about 60 MB) | Installation and updates |
| `github.com` and `raw.githubusercontent.com` | Tesseract language data (4 MB for French, 15 MB for English) | First scan in each language |

## Step 1: publish the plugin

1. Create a repository, preferably private, in your Git organisation.
2. Copy everything inside this package's `marketplace` folder, including the hidden `.claude-plugin` folder, to the root of the repository.
3. Push it to the default branch.

If the repository is private, each computer downloads it with the employee's own Git credentials: check that they have read access.

## Step 2: turn the plugin on

In claude.ai, open **Organization settings > Claude Code > Managed settings** and add these keys. Replace `YOUR-ORG/YOUR-REPO`.

```json
{
  "extraKnownMarketplaces": {
    "company-plugins": {
      "source": { "source": "github", "repo": "YOUR-ORG/YOUR-REPO" },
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

The same content is in `managed-settings.example.json`.

- **You already have managed settings?** Add these keys to them, do not replace them.
- **You restrict marketplaces** with `strictKnownMarketplaces`? Add your repository to it, or the plugin will be refused.
- **Your repository is not on GitHub?** Use `{ "source": "git", "url": "https://…" }`.

**Without the console,** put this JSON in `managed-settings.json`, at this location:

| System | Location |
|---|---|
| Windows | `C:\Program Files\ClaudeCode\managed-settings.json` |
| macOS | `/Library/Application Support/ClaudeCode/managed-settings.json` |
| Linux | `/etc/claude-code/managed-settings.json` |

By default only one source applies: if the console delivers settings, this file is ignored.

## Step 3: check on one computer

1. Open a new Claude Code session.
2. Type `/plugin`: `ocria-nano` must be in the list.
3. Ask "Check the installation of the ocria-nano plugin". The answer must mention `READY tesseract`.
4. Ask for the conversion of a scanned PDF without sensitive data, and compare the result with the original.

Confirm these four points on one or two pilot computers before you announce the plugin.

## Message for employees

> Claude Code can now convert your PDFs, even scanned ones. For example, ask: "Convert the PDFs in this folder to Markdown" or "What is the total on this scanned invoice?". The result is saved next to the PDF and no file is overwritten. Check amounts, dates and references: OCR can misread. The PDF is converted on your computer, but the text that Claude reads is sent to Claude: follow the usual rules on confidential data.

## Data and security

- **Local conversion:** the PDF is not sent to any OCR service.
- **What goes to Claude:** the text, and sometimes the image of a page, that Claude reads to answer. Your confidentiality rules for Claude apply.
- **Permissions:** the conversion script runs without asking each time. Other commands follow your permission rules.
- **PDF passwords:** they are visible in the conversation and, during the conversion, in the computer's process list.
- **Pinned versions:** LiteParse is locked to version 2.26.0, with npm's integrity check and without running installation scripts.

## Settings

| Variable (`env`) | Values | Effect |
|---|---|---|
| `OCRIA_ENGINE` | `tesseract`, `ocria-nano` | Imposes the engine. With `tesseract`, the plugin refuses to use or download the OCRia-nano model. |
| `OCRIA_LANG` | `fra`, `eng`, `fra+eng`… | Default language of scans, for Tesseract. |
| `TESSDATA_PREFIX` | A folder | Language data downloaded beforehand, for computers without access to GitHub. |

`OCRIA_ENGINE` prevents mistakes; it is not a security lock. A user can still install other software on their computer, if your rules allow it.

## Update and remove

- **Update:** replace the content of the repository with the `marketplace` folder of the new package. With `autoUpdate`, Claude Code updates computers in the background. To force one computer: run `claude plugin marketplace update company-plugins`, then open a new session. A change is only distributed if the `version` number increases.
- **Remove:** set `"ocria-nano@company-plugins": false` in `enabledPlugins`. The plugin is then blocked on every computer.

## Troubleshooting

| Symptom | Likely cause | Solution |
|---|---|---|
| The plugin is not in `/plugin` | Repository not accessible or settings not received | Check Git access from the computer, then reopen Claude Code |
| "not in the allowed marketplace list" | `strictKnownMarketplaces` | Add your repository to the list |
| `MISSING lit` | npm missing or `registry.npmjs.org` blocked during installation | Install Node.js, open the access, then run `claude plugin install ocria-nano@company-plugins` on the computer and open a new session |
| Failure on the first scan | Language data blocked | Open access to GitHub or use `TESSDATA_PREFIX` |
| Wrong accents | Wrong language | Check `OCRIA_LANG` or name the language in the request |
| "Your organisation chose tesseract" | `OCRIA_ENGINE` is doing its job | Nothing to do |

## Claude's official documentation

- [Manage Claude Code plugins for your organization](https://code.claude.com/docs/en/plugins/org)
- [Server-managed settings](https://code.claude.com/docs/en/server-managed-settings)
