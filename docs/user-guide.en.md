English | [Français](user-guide.fr.md)

# OCRia-nano Desktop user guide

OCRia-nano Desktop is a free, local desktop app that converts PDF to Markdown, text or JSON with LlamaIndex OCRia-nano, on Windows and Ubuntu. This guide is for people who use the app. Developers will find the build and design notes in the [technical guide](technical.en.md); the project overview is in the [README](../README.md).

## What do I need before installing?

| Requirement | Details |
|---|---|
| Operating system | Windows 10 or 11 (x86_64), or Ubuntu 22.04 or later (x86_64). macOS is not tested. |
| Rust toolchain | Rust 1.95 or later. It provides `cargo`, which installs LiteParse (the app can run that for you), and it builds the app from source. |
| CMake and a C++ compiler | Needed to build LiteParse. On Ubuntu, `sudo apt-get install build-essential cmake` provides both. On Windows, the Microsoft C++ build tools that rustup offers, plus [CMake](https://cmake.org/download/). |
| LiteParse | Provides the `lit` command that does the conversion. The app offers to install it on the first launch. |
| OCRia-nano model | About 90 MB, downloaded once with `lit models pull ocria-nano`. |
| Internet connection | Once for the LiteParse installation (several minutes) and once for the model download. Conversions need none. |
| Hardware | A CPU is enough. OCRia-nano is a small model of 8 to 32 million parameters. |

## How do I install the app, LiteParse and the model?

The order is: Rust, the app, LiteParse, the model. The app can run the last two steps for you, each after a click of yours.

### Install Rust

Follow the instructions at [rustup.rs](https://rustup.rs). The app needs Rust 1.95 or later; the current stable toolchain that rustup installs is recent enough. On Windows, rustup asks you to install the Microsoft C++ build tools first; accept. Then install CMake if you do not have it: `sudo apt-get install build-essential cmake` on Ubuntu, the installer from [cmake.org](https://cmake.org/download/) on Windows.

### Install the app

There is no installer yet; the app is a single executable file. Choose one way:

- Download it from the [latest release](https://github.com/jeremygachet/rust-ocria-windows-linux/releases/latest). Under **Assets**, take `ocria-nano-desktop-v<version>-windows-x86_64.exe` on Windows or `ocria-nano-desktop-v<version>-linux-x86_64` on Ubuntu. No sign-in is needed. On Ubuntu, make the file executable: `chmod +x ocria-nano-desktop-v<version>-linux-x86_64`. Next to each file is a `.sha256` file that holds its checksum: on Ubuntu, `sha256sum -c ocria-nano-desktop-v<version>-linux-x86_64.sha256` checks it from the folder of the download; on Windows, `Get-FileHash` in PowerShell prints the value to compare. The files are not code-signed, so Windows may warn you the first time you run the executable.
- Download the artifact `ocria-nano-desktop-ubuntu-latest` or `ocria-nano-desktop-windows-latest` from a successful run of the [CI workflow](https://github.com/jeremygachet/rust-ocria-windows-linux/actions). GitHub asks you to sign in to download artifacts, keeps them for a limited time, and the archive does not keep the executable permission: on Ubuntu run `chmod +x ocria-nano-desktop` after unzipping.
- Build it from a clone of the repository: `cargo install --path .`. Ubuntu needs a few system libraries for this; the [technical guide](technical.en.md) lists them.

### Add the app to the Ubuntu applications menu

Optional. From a clone of the repository, with `ocria-nano-desktop` in a folder of your `PATH`:

```
mkdir -p ~/.local/share/icons ~/.local/share/applications
cp -r assets/linux/hicolor ~/.local/share/icons/
cp assets/linux/ocria-nano-desktop.desktop ~/.local/share/applications/
```

The app then appears in the menu with its icon. On Windows the icon is inside the executable.

### Install LiteParse

There are three ways.

- **Let the app do it.** When the app finds no LiteParse on the first launch, it asks before doing anything; the next section, "What happens at the first launch?", describes the dialog. After you click **Install**, the app runs `cargo install liteparse --version =2.26.0 --locked` and shows the progress. If you click **Not now**, the banner keeps an **Install LiteParse** button.
- **Install the npm package.** With [Node.js](https://nodejs.org) on your computer, run this in a terminal:

  ```
  npm i -g @llamaindex/liteparse
  ```

  The package is prebuilt, also for Windows on ARM64: it needs no Rust, CMake or C++ compiler.
- **Build it by hand.** Run this in a terminal:

  ```
  cargo install liteparse
  ```

  This installs the latest LiteParse. The app is tested with 2.26.0, the version that its own installation pins; run `cargo install liteparse --version =2.26.0 --locked` to get the same build.

With the first and the last way, `lit` ends up in Cargo's `bin` folder (`~/.cargo/bin` on Ubuntu, `%USERPROFILE%\.cargo\bin` on Windows). The app looks there even when that folder is not on your `PATH`. npm puts `lit` in its own global folder, which must be on the `PATH`; if it is not, set the path of `lit` in **Settings** (on Windows, the file `lit.cmd`). To check the result, run `lit --help`. It must print "OSS document parsing tool" (cargo) or "Fast, lightweight PDF and document parsing" (npm). The app accepts any `lit` that prints one of these two texts, such as the one from pip. The [LiteParse repository](https://github.com/run-llama/liteparse) describes these options.

On Ubuntu, LLVM's test runner is also called `lit`. The app tries every `lit` it finds and keeps the first that is LiteParse, so LLVM's `lit` does not get in the way once LiteParse is installed; see "Why does the app say `lit` is not LiteParse?" below.

### Install the OCRia-nano model

Neither the app nor LiteParse bundles the model; `lit` downloads it once. The model download keeps its own button: installing LiteParse does not start it. There are two ways:

- In the app: when the model is missing, the drop zone is replaced by the message "The OCRia-nano model is not installed" and a button, **Install the OCRia-nano model**. While it installs, the app shows "Installing OCRia-nano…" and the last progress line from `lit`. There is no cancel button; closing the app aborts the download. If the download fails, the app shows the error text and a **Retry** button.
- In a terminal: `lit models pull ocria-nano`.

The download comes from `huggingface.co` (the model) and from `github.com` and `api.nuget.org` (ONNX Runtime). If a firewall blocks them, allow those hosts for this one step. Afterwards, conversions work offline. `lit` prints a licence notice during the download; read it, because the model weights have their own licence (see the FAQ below).

## What happens at the first launch?

The app first checks LiteParse and the model, which takes a moment; the screen reads "Checking LiteParse…". The first launch also plays the guided tour, described below. If the check finds a problem, a banner replaces the drop zone:

| Banner | Cause | What to do |
|---|---|---|
| LiteParse (`lit`) was not found | No `lit` at the configured path, on `PATH` or in cargo's `bin` folders | Click **Install LiteParse**, or run `npm i -g @llamaindex/liteparse` or `cargo install liteparse` and click **Retry**, or set the path in **Settings**. |
| Installing LiteParse… this can take several minutes | The app is running `cargo install` | Wait, or click **Cancel**. The last line that cargo printed appears under the title. |
| LiteParse could not be installed | `cargo install` failed | Read the last lines of cargo's error in the banner, fix the cause, click **Retry**. |
| Rust is required to install LiteParse | The `cargo` command was not found | Install Rust from [rustup.rs](https://rustup.rs), then click **Retry**. |
| The `lit` found on this computer is not LiteParse | Every `lit` found is another program | Click **Install LiteParse**, or run `npm i -g @llamaindex/liteparse` or `cargo install liteparse` and click **Retry**, or set the LiteParse path in **Settings**. |
| The OCRia-nano model is not installed | `lit` is fine, the model is not downloaded | Click **Install the OCRia-nano model**. |
| The OCRia-nano model is incomplete | A previous download stopped halfway | Install the model again with the same button. |

The app accepts no files while a banner is showing. **Retry** checks again; on the "Rust is required" and "could not be installed" banners it starts the installation again instead.

### How does the first-launch installation of LiteParse work?

When LiteParse is missing and you have not answered yet, a dialog titled **Install LiteParse?** opens. On the very first launch it waits until the guided tour ends or is skipped, so the two never overlap. The dialog tells you four things:

- the command it will run, exactly as it is executed: `cargo install liteparse --version =2.26.0 --locked`;
- that the command downloads components from crates.io and github.com and compiles them on this computer, which needs an internet connection and can take several minutes;
- that it needs Rust (the `cargo` command), CMake and a C++ compiler (on Windows, the Microsoft C++ Build Tools);
- where it puts things: LiteParse is installed for your user account only, its `lit` goes to the `bin` folder of cargo, the components it downloads are kept in cache folders of your user profile, the build also uses a temporary folder, and nothing else on the computer is changed.

Nothing runs until you click **Install**. **Not now** and the Escape key close the dialog without installing; a click beside the dialog does nothing. Any of these answers is final: the dialog does not come back, and the banner keeps an **Install LiteParse** button for later. If you close the app without answering, nothing is saved and the dialog returns at the next launch. The dialog opens only when no `lit` is found at all. The banner for a `lit` that is not LiteParse has the **Install LiteParse** button too, but no question comes first: your click is the answer.

After you click **Install**, the banner reads "Installing LiteParse… this can take several minutes", with a spinner and the last line that cargo printed. **Cancel** kills cargo together with every process it started, then the app checks again. Cargo cannot tidy up after being killed; see "Is it safe to let OCRia-nano Desktop install LiteParse?" below. Closing the window stops the installation too. When cargo succeeds, the app checks again and finds `lit` in cargo's `bin` folder. The model banner usually follows, because the model has its own button. If cargo fails, the banner shows its last lines, in English, with **Retry**.

### What is in the guided tour?

On the first launch, a tour with four steps dims the window except for one element and shows a short callout. The counter reads `1 / 4` to `4 / 4`. **Back** and **Next** move between steps, **Skip** closes the tour, and **Finish** replaces **Next** on the last step.

| Step | Highlighted element | Callout |
|---|---|---|
| 1 | Drop zone | Drop your PDFs here, or click to browse. |
| 2 | Format list | Choose Markdown, Text or JSON. |
| 3 | Destination button | Pick the folder where results are written. |
| 4 | Menu button (☰) | Settings, help and this tour live here. |

During step 4 the file list shows three sample rows, `report.pdf`, `invoice.pdf` and `scan.pdf`, going from Waiting to Converting to Done on a timer that restarts every five seconds. The tour is a simulation: it starts no process and reads or writes no file. It works even when `lit` or the model is missing. While it is open, real drops are ignored and the rest of the window does not react, to the keyboard either: only the buttons of the tour work.

Finishing or skipping the tour records that you have seen it. To replay it, open the menu (☰) and choose **Show demo**.

## Demo tour and help: how do I open them?

The menu button (☰) at the top right of the window has three entries: **Settings**, **Help** and **Show demo**. **Show demo** replays the guided tour from its first step, whether or not you have seen it. **Help** opens a resizable window, in the current interface language, with five collapsible sections: "How it works", "Installing LiteParse and the model", "Output formats", "Settings explained" and "Troubleshooting". The text is a condensed version of this guide and is bundled in the app, so it works offline. The link **Read the full user guide** at the bottom opens this guide on GitHub in the same language. Starting the tour closes the settings and help windows so that they do not hide the elements it points at.

## How do I convert PDFs?

1. **Choose the format.** The list offers Markdown (default), Text and JSON. The choice is remembered and applies to the files you add afterwards.
2. **Choose the destination folder.** The folder button next to **Destination** shows the last folder name of the current destination, for example `…/Documents`, and the full path as a tooltip. Click it to pick another folder. The first-launch default is your Documents folder, or your home folder if there is none.
3. **Add PDFs.** Drag them onto the window (on Ubuntu, see the note below the steps), or click the drop zone, which reads "Drop PDFs here or click to browse", and pick files in the dialog (multi-select). The zone highlights while files hover over the window. The line under the drop zone shows how many files fit, for example "up to 10 files at once".
4. **Watch the list.** Conversion starts immediately; there is no start button.

On Ubuntu, the window opens through X11 (XWayland on the default Wayland session) because dropping files from the file manager does not work in a native Wayland window. This needs no action from you. If your session has no X server (the `DISPLAY` variable is empty), the window is native Wayland and ignores dropped files: click the drop zone instead. The file pickers (PDFs, destination folder, LiteParse executable) are the system's: on Ubuntu they go through xdg-desktop-portal, with `zenity` as a fallback when no portal is available.

Each file gets one row:

| State | Meaning |
|---|---|
| Waiting | In the queue. |
| Converting… | `lit` is running on it. |
| Done | The output file is written. The row shows its name and a 📂 button whose tooltip reads **Open folder**. |
| Failed | The conversion did not finish. **Details** expands the reason: a translated message, the heading "Details from LiteParse" and the last 20 lines that `lit` wrote to stderr, in English. |

**Clear finished** appears when at least one row is done or failed, and removes those rows.

### In what order are files converted?

Strictly in the order they were added, two at a time by default. The queue never starts a file before an earlier one has started. You can change the number of parallel conversions in the settings; a new value applies to the next file that starts, and running conversions are not interrupted.

### What if I add too many files, or the wrong ones?

The app keeps files whose name ends in `.pdf`, in any letter case, and ignores folders and other file types. It also ignores a file that is already waiting or running. The limit, 10 files by default, counts waiting plus running files; finished rows do not count. When you add more than fit, the app accepts files in the order you gave them up to the limit. A short notice under the drop zone reports what was left out, for example "3 files ignored: 2 not PDF, 1 over the limit"; files already in the list count as "already in the list". The notice disappears after about six seconds.

### Where do the files go, and what are they called?

Into the destination folder, named after the PDF: `report.pdf` becomes `report.md`, `report.txt` or `report.json` depending on the format. The app never overwrites. If the name exists, it writes `report (1).md`, then `report (2).md`, and so on. Two files with the same name from different folders get different outputs, even when they run in parallel, and names that differ only by letter case (`Report.pdf` and `report.pdf`) count as the same name. Accents, spaces and parentheses in names are kept: `Relevé été 2026 (copie).pdf` gives `Relevé été 2026 (copie).md`.

The destination must exist when a file starts converting. If you deleted the folder after adding the file, that row fails with "The destination folder does not exist" and the next rows continue.

### Which settings apply to a file?

Format, destination, OCR language, pages and password are copied into a file when you add it. Changing them later affects only the files you add afterwards. Parallelism is the one exception: the queue reads it live.

### What happens when I close the window?

Running conversions stop, partial output files are deleted and waiting files are dropped. The app does not ask for confirmation.

## Which output format should I choose?

| Format | File extension | Content | Choose it for |
|---|---|---|---|
| Markdown | `.md` | Structured text with headings and tables | Reading and editing; the default |
| Text | `.txt` | Plain text | Search, or tools that need no formatting |
| JSON | `.json` | Text with its positions on the page | Programs that process the result |

## What can I change in the settings?

Most settings are in the Settings window: open the menu (☰), then **Settings**. The output format and the destination folder are on the main screen. Changes are saved as soon as you finish them: when you release the mouse after dragging a number, leave a field or press Enter. The window shows what you type in the meantime. A tick box, the language list or the appearance list is saved at once. A text field with an invalid value shows "Invalid value" in red and keeps its previous value.

| Setting | Where | Default | Allowed values | Saved |
|---|---|---|---|---|
| Output format | Main screen | Markdown | Markdown, Text, JSON | Yes |
| Destination folder | Main screen | Documents folder | An existing folder when the file starts | Yes |
| Parallel conversions | Settings window | 2 | 1 to 16 | Yes |
| Maximum PDFs at once | Settings window | 10 | 1 to 500 | Yes |
| OCR language | Settings window | `eng` | Lowercase letters, `_` and `+`, for example `eng`, `fra+eng`. No effect for now, see the FAQ. | Yes |
| Pages to convert | Settings window | Empty (all pages) | Ranges such as `1-5,10` | Yes |
| PDF password | Settings window | Empty | Any text | No, memory only |
| LiteParse executable | Settings window | Automatic (`PATH`, then cargo's `bin` folders) | A file that exists | Yes |
| Language | Settings window | System language if French, otherwise English | English, Français | Yes |
| Appearance | Settings window | Light | Light, Dark, System | Yes |
| Demo tour seen | Set when the tour ends | No | Not shown in the window | Yes |
| LiteParse install question answered | Set when you answer the first-launch dialog | No | Not shown in the window | Yes |

The Settings window also shows the engine status under the heading "Engine": "LiteParse found (version 2.26.0)" and "OCRia-nano model installed" when all is well, otherwise the same message and buttons as the banners above, including **Install LiteParse** and **Install the OCRia-nano model**. Changing the language relabels the interface immediately, and changing the appearance repaints the window at once. Changing the LiteParse executable triggers a new engine check.

The settings are stored in a TOML file: `~/.config/ocria-nano-desktop/settings.toml` on Ubuntu and `%APPDATA%\ocria-nano-desktop\settings.toml` on Windows. If you edit it by hand, out-of-range numbers are clamped to the nearest allowed value when the app starts, a single invalid field falls back to its own default and keeps the others, and an unreadable file makes the app fall back to the defaults. Deleting the file resets everything. Two keys are worth knowing: `theme` holds the appearance (`"light"`, `"dark"` or `"system"`), and `liteparse_install_asked` records that you answered the first-launch dialog (`true` or `false`). Set it back to `false` and the dialog returns at the next launch, provided no `lit` is found.

## How do I convert a password-protected PDF?

Open the menu (☰), then **Settings**, type the password in **PDF password**, then add the file. The app passes it to `lit` with `--password`. One password applies to all files you add while it is set; there is no per-file password in this version.

The password is kept in memory only and is not written to `settings.toml`. It does travel on the command line of the `lit` process, so other users of the same computer can see it in the process list for as long as the conversion runs. On a shared machine, use a password you do not reuse, or convert on your own machine.

## Troubleshooting

### Why does the app say LiteParse (`lit`) was not found?

The app looked for `lit` in three places, in this order: the file set in **Settings**, **LiteParse executable** (if you set one), your `PATH`, and the `bin` folders of cargo (`$CARGO_HOME/bin`, then `~/.cargo/bin`; `%USERPROFILE%\.cargo\bin` on Windows). It found no LiteParse. Click **Install LiteParse** in the banner, or run `cargo install liteparse` in a terminal and click **Retry**: the app finds a `lit` in cargo's `bin` folder without a restart. `npm i -g @llamaindex/liteparse` works too, without a compiler. The app reads your `PATH` once, when it starts, so restart it after changing the `PATH`. If `lit` is installed in another folder, set that file in **Settings**, **LiteParse executable**.

On Windows, npm installs `lit` as `lit.cmd`. The app recognises that file and starts Node.js on LiteParse directly, with the `node.exe` next to `lit.cmd` if there is one, else the `node` on your `PATH`. If Node.js is missing, `lit` counts as not found. So does any other `.cmd` or `.bat` file: the app never starts one, so that no command shell handles your file names or your PDF password.

### Why does the app say `lit` is not LiteParse?

None of the `lit` programs the app found printed "OSS document parsing tool" (the cargo build) or "Fast, lightweight PDF and document parsing" (the npm package) in answer to `lit --help`. On Ubuntu this is usually LLVM's `lit` test runner. Click **Install LiteParse** in the banner, or run `cargo install liteparse` in a terminal and click **Retry**. The app tries every `lit` in the order given above and keeps the first that is LiteParse, so the LLVM `lit` that comes first on your `PATH` does not matter once LiteParse is in `~/.cargo/bin` or on your `PATH`. To use a `lit` kept elsewhere, choose **Browse…** next to **LiteParse executable** in **Settings**.

### Why does the app say the model is not installed or incomplete?

The app runs `lit models list` and requires a line starting with `ocria-nano@` that is not marked `(incomplete`. If there is none, or the line is marked incomplete, use **Install the OCRia-nano model**. Conversions stay blocked until the check passes.

### Why did the LiteParse installation fail?

The banner "LiteParse could not be installed" shows the last lines of cargo's error output, in English. Possible causes are a network or firewall that blocks one of the hosts listed under "Is it safe to let OCRia-nano Desktop install LiteParse?", and a missing CMake or C++ compiler. Fix the cause, then click **Retry**. To read the full output, run the command from the dialog in a terminal: `cargo install liteparse --version =2.26.0 --locked`.

### Why did the model installation fail?

The app shows `lit`'s error text, such as a network error. Check your connection and firewall (see the hosts listed under "Install the OCRia-nano model"), then click **Retry**. You can also run `lit models pull ocria-nano` in a terminal to see the full output.

### Why did a conversion fail?

Open **Details** on the failed row. The heading "Details from LiteParse" is followed by the last 20 lines of `lit`'s error output, left in English. Possible causes include a password-protected PDF (set the password and add the file again) and a damaged PDF.

The app also reports three failures it detects itself: "The destination folder does not exist.", "LiteParse could not be started." and "LiteParse finished without writing the output file." When `lit` itself fails, the message is "LiteParse reported an error."

### Why is my file missing from the list?

It was ignored. Check the notice under the drop zone, which stays for about six seconds: it counts files that were not PDFs, files already in the list, and files over the limit. Raise **Maximum PDFs at once** in the settings if the limit is the cause. If a banner replaces the drop zone, the app accepts no file until the problem it names is fixed.

### How do I reset the settings?

Close the app and delete `settings.toml` (see its location above). The app starts with the defaults and writes a new file.

## Frequently asked questions

### Does OCRia-nano Desktop need an internet connection?

Only to install two things, once each, and only after your click: LiteParse (`cargo install`, from crates.io and github.com) and the OCRia-nano model (`lit models pull ocria-nano`). After that, conversions work offline. The app makes no network calls itself, and `lit` disables ONNX Runtime telemetry. The two downloads are child processes of the app, and you can run both commands in a terminal instead.

### Is it safe to let OCRia-nano Desktop install LiteParse?

Nothing runs before you click **Install** in the dialog or the banner. The app starts one fixed command, shown in the dialog: `cargo install liteparse --version =2.26.0 --locked`. No shell is involved, and no text you type reaches the command. `--version =2.26.0` selects the version the app is tested with, and `--locked` makes cargo use the dependency versions that LiteParse published. The command runs with your own user rights and installs `lit` for your account only. **Cancel** stops it, and so does closing the window. The command runs from your home folder, so neither the folder the app was started from nor a file that another user left in a shared folder such as `/tmp` can change the Rust toolchain or the configuration it uses (if the app cannot find your home folder, it uses your temporary folder instead), and cargo's colours are turned off so that its messages are plain text. The command downloads and keeps files in these places:

| What | Downloaded from | Kept in, by default |
|---|---|---|
| LiteParse and its Rust dependencies | crates.io | The `registry` folder of cargo; `lit` itself goes to cargo's `bin` folder |
| PDFium, the library that reads PDFs | github.com (releases of `run-llama/pdfium-binaries`) | `~/.cache/pdfium-rs` on Ubuntu, `%LOCALAPPDATA%\pdfium-rs` on Windows |
| Source code of Tesseract and Leptonica, and OCR data files | github.com | `~/.tesseract-rs` on Ubuntu, `%APPDATA%\tesseract-rs` on Windows |
| Files made while compiling | nothing is downloaded | A `cargo-install…` folder in your temporary folder (`/tmp` on Ubuntu, `%TEMP%` on Windows), deleted when cargo ends normally |

The last two downloads come from the build scripts of two dependencies that LiteParse 2.26.0 locks (`liteparse-pdfium-sys` 1.19.0 and `tesseract-rs` 0.5.1). The app does not control them.

If a firewall blocks the installation, allow these hosts for this one step: `index.crates.io` and `static.crates.io` (the crates), `github.com`, and the hosts to which GitHub redirects its downloads: `codeload.github.com` (source archives), `raw.githubusercontent.com` (data files) and `objects.githubusercontent.com` (release files such as PDFium; GitHub has also served release files from `release-assets.githubusercontent.com`). This list comes from the addresses in the build scripts and from the way GitHub redirects them. It was not captured from a real installation, and GitHub can change the hosts it redirects to. If the installation still fails on a download, the error in the banner usually names the address that was blocked.

Cargo compiles in a folder named `cargo-install…` in your temporary folder and deletes it when it ends normally. **Cancel** and closing the window kill cargo in the middle of the build, so it cannot clean up: the folder may stay behind, and you can delete it by hand.

### What if I have no Rust on my computer?

Start the installation anyway (**Install** in the dialog, **Install LiteParse** in the banner). The banner then reads "Rust is required to install LiteParse" and links to [rustup.rs](https://rustup.rs). Install Rust, then click **Retry** in the app. It looks for `cargo` in cargo's `bin` folder (`~/.cargo/bin`, or `%USERPROFILE%\.cargo\bin` on Windows) as well as on the `PATH`, so you do not need to restart it. Rust is needed only for the installation that the app runs: if you already have LiteParse, for example from npm or pip, the app uses the `lit` on your `PATH`, or the one you set in **Settings**, **LiteParse executable**.

### Which theme does OCRia-nano Desktop use by default?

The light theme: a white window with a light blue drop zone and a dashed blue border. The zone turns a stronger blue while files hover over the window.

![OCRia-nano Desktop in the light theme, the default: a white window, a light blue drop zone with a dashed blue border, and a list with two finished files, one failed, one converting and one waiting](images/main-window.png)

### Can I change the theme of OCRia-nano Desktop?

Yes. Open the menu (☰), choose **Settings**, then pick **Light**, **Dark** or **System** in **Appearance**. The window changes at once and the choice is saved as `theme` in `settings.toml`. **System** follows the light or dark mode of your operating system, and uses dark when the system does not say.

![OCRia-nano Desktop in the dark theme: a dark window and a dark blue drop zone with a dashed blue border, with the same file list as the light theme](images/main-window.dark.png)

### Can I add files while others are converting?

Yes. OCRia-nano Desktop appends new files to the end of the queue. Files already waiting or running count toward the limit.

### Does OCRia-nano Desktop convert Word, Excel, PowerPoint files or images?

No. OCRia-nano Desktop accepts PDF files only, even though LiteParse itself reads more formats.

### Can I preview or edit the result in OCRia-nano Desktop?

No. OCRia-nano Desktop only writes the files; open them with the program you prefer after clicking the 📂 button (**Open folder**).

### Can I convert only some pages of a PDF?

Yes. Enter ranges in **Pages to convert** in the settings, for example `1-5,10`. The setting applies to files added afterwards. Leave it empty to convert every page.

### Does OCRia-nano Desktop convert very long PDFs completely?

Yes. The app tells `lit` to read up to 100,000 pages, because `lit` alone stops after 1,000, so a 1,200-page PDF is converted in full.

### Does OCRia-nano Desktop extract the images of a PDF?

No. LiteParse can mark where a figure sits with a placeholder link such as `![](img_p1_1.png)`, which points to an image file that it writes only on request. The app never asks for images, so for Markdown it passes `--image-mode off` and the file holds no image links. Text and JSON output never contain such links.

### Does the Markdown output keep page headers and footers?

Yes. By default, LiteParse removes text that looks alike at the top or bottom of several pages from Markdown. That can also remove real titles, such as "Invoice 2026-1" and "Invoice 2026-2", without any error. The app passes `--keep-headers-footers` for Markdown so that no title is lost. In return, a real running header or footer is kept too and appears once per page. Text and JSON output always keep this text.

### Which languages can OCRia-nano Desktop read?

OCRia-nano picks the script of each text line by itself, so you do not have to choose a language. The **OCR language** setting is still passed to `lit` as `--ocr-language` (default `eng`), but LiteParse 2.26.0 ignores it with the OCRia-nano backend: changing it, for example to `fra+eng`, gives the same output. The app only checks the format of the code (lowercase letters, `_` and `+`). Check the LiteParse documentation if a later version starts to use it.

### Is OCRia-nano free for commercial use?

It depends on your company. The app is under MIT OR Apache-2.0 and LiteParse under Apache-2.0. The OCRia-nano weights have a separate licence, based on Open RAIL-M, with a commercial-use threshold reported at around 2 million US dollars. Read the model card on Hugging Face before using it in a business.

### Where can I report a problem?

Open an issue on the [GitHub repository](https://github.com/jeremygachet/rust-ocria-windows-linux/issues). Include your operating system, the output of `lit --version` and the text from **Details** if a conversion failed.
