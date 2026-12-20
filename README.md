English | [Français](README.fr.md)

# OCRia-nano Desktop

<img src="assets/logo.png" alt="OCRia-nano Desktop logo: a page crossed by a yellow scan line, with the Markdown mark" width="128">

OCRia-nano Desktop is a free, local desktop app that converts PDF to Markdown, text or JSON with LlamaIndex OCRia-nano, on Windows and Ubuntu.

![OCRia-nano Desktop main window in the default light theme: a white window with a light blue drop zone, a format list, a destination button and a list of converted files](docs/images/main-window.png)

You drop one or more PDFs on the window, choose a format and a destination folder, and the files are converted on your computer. The app is a front end for `lit`, the command-line tool of [LiteParse](https://github.com/run-llama/liteparse), LlamaIndex's open-source local document parser. OCRia-nano is the small OCR and layout model (8 to 32 million parameters) that `lit` runs on the CPU. LlamaIndex publishes both; this app is a separate project that only calls them. To convert PDFs from Claude Code instead, install the [Claude plugin](#how-do-i-install-the-claude-code-plugin).

By default the window is white with a light blue drop zone. In the menu (☰), **Settings**, **Appearance** offers a dark theme and the theme of your operating system.

> [!WARNING]
> **Check the licence before using OCRia-nano for work.** This app is free, but the OCRia-nano model it runs has [its own licence](https://huggingface.co/llamaindex/OCRia-nano/blob/main/LICENSE). You need a commercial licence from [LlamaIndex](https://www.llamaindex.ai/contact) if your organisation made more than $2 million in revenue last year or has raised more than $2 million, and, whatever its size, to offer a product that competes with theirs. Personal use, research and evaluation are free.

## What can OCRia-nano Desktop do?

- Add PDFs by drag and drop, or click the drop zone to open a multi-select file picker.
- Write Markdown (default), plain text or JSON. The format applies to files added afterwards.
- Start converting as soon as files are added. There is no start button.
- Convert in first-in, first-out order, two files at a time by default.
- Accept up to 10 PDFs at once by default; waiting and running files count, finished ones do not.
- Never overwrite a file: `report.md` becomes `report (1).md`, then `report (2).md`.
- Show each file as Waiting, Converting, Done or Failed. A failed row expands to the last 20 lines that `lit` wrote to stderr.
- Run offline once the model is installed. The app makes no network calls of its own.
- Offer to install LiteParse on the first launch: after you confirm in a dialog, the app runs `cargo install` for you.
- Show a white window with a light blue drop zone by default, and let you choose Light, Dark or System in the settings.
- Show the interface in English or French, following the system language.
- Include a help window and a four-step guided tour that works without `lit` or the model.
- Stop running conversions and delete their partial output files when you close the window.

## Facts and defaults

| Item | Value |
|---|---|
| Platforms | Windows 10 and 11 (x86_64), Ubuntu 22.04 and later (x86_64) |
| Input | PDF files (`.pdf`, any letter case) |
| Output formats | Markdown (`.md`, default), Text (`.txt`), JSON (`.json`) |
| Conversion engine | `lit parse` from LiteParse, always with `--ocr-backend ocria-nano` |
| LiteParse installed by the app | `cargo install liteparse --version =2.26.0 --locked`, only after you confirm. 2.26.0 is the version the app is tested with. Needs Rust (`cargo`), CMake and a C++ compiler. |
| Rust to build the app | 1.95 or later |
| Parallel conversions | 2 by default, from 1 to 16 |
| PDFs at once | 10 by default, from 1 to 500 |
| OCR language | `eng` by default. OCRia-nano picks the script of each line itself, so the value has no effect for now. |
| Interface languages | English, French |
| Themes | Light (default), Dark, System |
| GUI toolkit | [egui](https://github.com/emilk/egui) through eframe, written in Rust |
| Network use | None during conversion. The app makes no network calls itself. Two commands that you start with a click download files: `cargo install` (LiteParse) and `lit models pull` (the model). |
| Licence of the app | MIT OR Apache-2.0 |
| Settings file | `~/.config/ocria-nano-desktop/settings.toml` on Ubuntu, `%APPDATA%\ocria-nano-desktop\settings.toml` on Windows |
| Licence of LiteParse | Apache-2.0 |
| Licence of OCRia-nano weights | Separate, Open RAIL-M-based. The app does not ship the weights. |

## How do I install OCRia-nano Desktop?

The app needs three things on your computer: the app itself, `lit` from LiteParse, and the OCRia-nano model. The app can fetch the last two for you, each after a click of yours.

1. Install Rust 1.95 or later with [rustup](https://rustup.rs) if you do not have it; the current stable toolchain is recent enough. Rust provides `cargo`, which the app uses to install LiteParse. On Windows, rustup also asks you to install the Microsoft C++ build tools. Building LiteParse needs CMake and a C++ compiler too: on Ubuntu, `sudo apt-get install build-essential cmake` installs both; on Windows, install [CMake](https://cmake.org/download/) if you do not have it.
2. Get the app. Download the file for your system from the [latest release](https://github.com/jeremygachet/rust-ocria-windows-linux/releases/latest): `ocria-nano-desktop-v<version>-windows-x86_64.exe` for Windows, `ocria-nano-desktop-v<version>-linux-x86_64` for Ubuntu (run `chmod +x` on it). Each file comes with a `.sha256` checksum. Alternatives: the `ocria-nano-desktop-ubuntu-latest` or `ocria-nano-desktop-windows-latest` artifact of a successful run of the [CI workflow](https://github.com/jeremygachet/rust-ocria-windows-linux/actions) (GitHub asks you to sign in, and artifacts expire), or build it with `cargo install --path .` from a clone of this repository.
3. Start the app. When LiteParse is missing, a dialog titled **Install LiteParse?** appears once, after the guided tour. It shows the command it will run, `cargo install liteparse --version =2.26.0 --locked`, and nothing starts before you click **Install**. The installation takes several minutes. If you click **Not now**, install LiteParse yourself in a terminal, with `cargo install liteparse` or with `npm i -g @llamaindex/liteparse`. The npm package is prebuilt, also for Windows on ARM64: it needs [Node.js](https://nodejs.org) but no Rust, CMake or C++ compiler. To check the result, run `lit --help`: it must print "OSS document parsing tool" (cargo) or "Fast, lightweight PDF and document parsing" (npm).
4. Install the model, about 90 MB, once: click **Install the OCRia-nano model** in the app, or run `lit models pull ocria-nano` in a terminal. The model download keeps its own button; installing LiteParse does not start it.

If something is still missing when you start the app, a banner names it, with an **Install LiteParse** button when `lit` is missing and an **Install the OCRia-nano model** button when the model is. The app accepts no files until the check passes. If you click **Install LiteParse** without Rust on the computer, the banner reads "Rust is required to install LiteParse": install Rust, then click **Retry**. The [user guide](docs/user-guide.en.md) walks through each step with the exact messages. To build on Ubuntu you need a few system libraries, listed in the [technical guide](docs/technical.en.md).

## How do I build OCRia-nano Desktop from source on Linux?

These steps are for Ubuntu 22.04 and later. Other distributions need the same packages under their own names.

1. Install the build tools and the system libraries that egui needs for keyboard and X11 support:

   ```bash
   sudo apt-get update
   sudo apt-get install -y build-essential cmake git curl pkg-config \
     libxkbcommon-dev libxcb-render0-dev libxcb-shape0-dev libxcb-xfixes0-dev
   ```

   `cmake` is only needed if you let the app (or you) install LiteParse with `cargo install`.

2. Install Rust 1.95 or later with [rustup](https://rustup.rs), then load it into your shell:

   ```bash
   curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
   . "$HOME/.cargo/env"
   rustc --version   # must print 1.95 or later
   ```

3. Get the sources and build the release binary:

   ```bash
   git clone https://github.com/jeremygachet/rust-ocria-windows-linux.git
   cd rust-ocria-windows-linux
   cargo build --release
   ```

4. Start it, or install it into `~/.cargo/bin`:

   ```bash
   ./target/release/ocria-nano-desktop
   cargo install --path .
   ```

5. Install LiteParse and the model, once, as described in [How do I install OCRia-nano Desktop?](#how-do-i-install-ocria-nano-desktop): click the buttons in the app, or run `cargo install liteparse --version =2.26.0 --locked` and `lit models pull ocria-nano` in a terminal.

To run the tests, use `cargo t` (an alias for `cargo test --all-features`). The [technical guide](docs/technical.en.md) covers the Windows build, the tests and the CI.

## How do I install the Claude Code plugin?

The plugin lets Claude convert your PDFs when you ask in your own words. It works without the desktop app and without Rust.

1. Install [Node.js](https://nodejs.org) 18 or later, with npm, and Git if you do not have them.
2. In Claude Code, run these commands one at a time:

   ```
   /plugin marketplace add jeremygachet/rust-ocria-windows-linux
   /plugin install ocria-nano@jeremygachet
   /reload-plugins
   ```

   LiteParse is installed with the plugin.
3. Ask, for example, "convert the PDFs in this folder to Markdown". The first time, Claude asks you before it downloads the OCRia-nano model (about 75 MB, plus ONNX Runtime: 160 MB on Windows).

The [licence of the model](#is-ocria-nano-free-for-commercial-use) also applies to the plugin. To avoid its commercial limit, ask Claude to use Tesseract.

The PDF is converted on your computer, but the text that Claude reads from the result is sent to Claude. The plugin is tested in Claude Code on Windows; it has not been tested on macOS or in Claude's Chat and Cowork.

More: [plugin page](plugins/ocria-nano/README.md) (use, update, troubleshooting) and [administrator guide](docs/admin/admin-guide.en.md) (deploy it to a whole organisation).

## How do I convert my first PDF?

1. Start `ocria-nano-desktop`. The first launch plays a four-step tour; press **Skip** to close it. Then answer the LiteParse question if the app asks it.
2. Pick the format in the list, then the destination folder with the folder button next to **Destination**. The default destination is your Documents folder.
3. Drop PDFs on the window, or click the drop zone.
4. Wait for **Done** on each row, then click the 📂 button of the row (**Open folder**) to see the results.

## Frequently asked questions

### Does OCRia-nano Desktop send my PDFs to the cloud?

No. Conversions run on your computer through `lit`, always with `--ocr-backend ocria-nano`, which works offline once the model is installed. The app makes no network calls itself. Two things download files, each started by your click as a child process of the app: `cargo install` fetches LiteParse from crates.io (and, while it builds, some components from github.com), and `lit models pull ocria-nano` downloads the model. Neither command receives your PDFs. You can run both in a terminal instead.

### Is it safe to let OCRia-nano Desktop install LiteParse?

Nothing runs before you click **Install** in the dialog or the banner. The app starts one fixed command, shown in the dialog: `cargo install liteparse --version =2.26.0 --locked`. No shell is involved, and no text you type reaches the command. It installs `lit` for your user account only, in cargo's `bin` folder (`~/.cargo/bin` on Ubuntu, `%USERPROFILE%\.cargo\bin` on Windows). The build also keeps downloaded components in cache folders under your user profile and works in a temporary folder. A **Cancel** button stops the installation, and so does closing the window; cargo is then killed before it can delete its temporary `cargo-install…` folder, which you can remove by hand. The [user guide](docs/user-guide.en.md) lists what is downloaded and the hosts to allow if a firewall blocks the installation.

### What if I have no Rust on my computer?

Start the installation anyway (**Install** in the dialog, **Install LiteParse** in the banner): the banner then reads "Rust is required to install LiteParse" and links to [rustup.rs](https://rustup.rs). Install Rust, then click **Retry** in the app. It looks for `cargo` in `~/.cargo/bin` (`%USERPROFILE%\.cargo\bin` on Windows) as well as on the `PATH`, so you do not need to restart it. If you prefer not to install Rust, run `npm i -g @llamaindex/liteparse` (it needs Node.js), or set the path of an existing `lit` in **Settings**, **LiteParse executable**.

### Which theme does OCRia-nano Desktop use by default?

The light theme: a white window with a light blue drop zone and a dashed blue border. The zone turns a stronger blue while files hover over the window.

### Can I change the theme of OCRia-nano Desktop?

Yes. Open the menu (☰), choose **Settings**, then pick **Light**, **Dark** or **System** in **Appearance**. The window changes at once and the choice is saved. **System** follows the light or dark mode of your operating system, and uses dark when the system does not say.

### Can I convert several PDFs at once?

Yes. You can add up to 10 PDFs at once; the limit is adjustable from 1 to 500 in the settings. Two conversions run in parallel by default (adjustable from 1 to 16), and the other files wait their turn in the order you added them.

### Does OCRia-nano Desktop convert very long PDFs completely?

Yes. The app tells `lit` to read up to 100,000 pages, because `lit` alone stops after 1,000, so a 1,200-page PDF is converted in full.

### Does OCRia-nano Desktop extract the images of a PDF?

No. LiteParse can mark where a figure sits with a placeholder link such as `![](img_p1_1.png)`, which points to an image file that it writes only on request. The app never asks for images, so for Markdown it passes `--image-mode off` and the file holds no image links. Text and JSON output never contain such links.

### Does the Markdown output keep page headers and footers?

Yes. By default, LiteParse removes text that looks alike at the top or bottom of several pages from Markdown. That can also remove real titles, such as "Invoice 2026-1" and "Invoice 2026-2", without any error. The app passes `--keep-headers-footers` for Markdown so that no title is lost. In return, a real running header or footer is kept too and appears once per page. Text and JSON output always keep this text.

### Which output format should I choose?

Choose Markdown (the default) for text with headings and tables. Choose Text for the content without formatting. Choose JSON when a program will read the result: it holds the text with its positions on the page.

### Why does the app say `lit` is not LiteParse?

The app tried every `lit` it knows and none printed "OSS document parsing tool" (the cargo build) or "Fast, lightweight PDF and document parsing" (the npm package) in the output of `lit --help`. It tries, in this order, the file set in **Settings**, every `lit` on your `PATH`, then the `lit` in cargo's `bin` folders. The first one that is LiteParse wins, so LLVM's test runner, which is often first on the `PATH` on Ubuntu, no longer hides a LiteParse installed by `cargo install` or npm. On Windows the app also recognises the `lit.cmd` that npm installs. If you see the message, install LiteParse (the **Install LiteParse** button, `cargo install liteparse` or `npm i -g @llamaindex/liteparse`) or set its location in **Settings**, **LiteParse executable**.

### Is OCRia-nano free for commercial use?

It depends on your company. The app is under MIT OR Apache-2.0 and LiteParse is under Apache-2.0, but the OCRia-nano model weights carry their own licence, based on Open RAIL-M, with a commercial-use threshold of 2 million US dollars in revenue or funding: see the warning at the top of this page. The app does not ship the weights; `lit` downloads them.

### How do I convert a password-protected PDF?

Open the menu (☰), choose **Settings**, enter the password in **PDF password**, then add the file. The password stays in memory and is never written to disk. It is passed to `lit` on its command line, so other users of the same computer can see it in the process list while the conversion runs.

### Does OCRia-nano Desktop overwrite existing files?

No. If `report.md` already exists in the destination folder, the new file is named `report (1).md`, then `report (2).md`, and so on.

### Does drag and drop work on Ubuntu's Wayland session?

Yes. On Linux the app asks for an X11 window, which runs through XWayland on a Wayland session, because dropped files are only reported there. If your session has no X server (the `DISPLAY` variable is empty), the window is native Wayland and ignores dropped files: click the drop zone to pick files instead.

### Does OCRia-nano Desktop run on macOS?

It is not tested there. Windows 10 and 11 and Ubuntu 22.04 and later are the supported platforms.

### What happens if I close the window during a conversion?

The app stops every running `lit` process together with the processes it started, deletes the partial output files and drops the waiting files. It also stops a running LiteParse installation or model download. There is no confirmation prompt.

## Documentation

- [User guide, English](docs/user-guide.en.md): installation, first launch, conversion, settings, troubleshooting.
- [Guide d'utilisation, français](docs/user-guide.fr.md): the same guide in French.
- [Technical guide, English](docs/technical.en.md): architecture, `lit` integration, queue, build, tests, CI, contributing.
- [Guide technique, français](docs/technical.fr.md): the same guide in French.
- [Claude Code plugin](plugins/ocria-nano/README.md) and [administrator guide](docs/admin/admin-guide.en.md): installation for one person or a whole organisation.
- [README en français](README.fr.md): the same page in French.

## Under which licence is OCRia-nano Desktop released?

OCRia-nano Desktop is licensed under MIT OR Apache-2.0, at your option: see [LICENSE-MIT](LICENSE-MIT) and [LICENSE-APACHE](LICENSE-APACHE). LiteParse and the OCRia-nano weights have their own licences; see the FAQ above.
