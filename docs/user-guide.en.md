English | [Français](user-guide.fr.md)

# OCRia-nano Desktop user guide

OCRia-nano Desktop is a free, local desktop app that converts PDF to Markdown, text or JSON with LlamaIndex OCRia-nano, on Windows and Ubuntu. This guide is for people who use the app. Developers will find the build and design notes in the [technical guide](technical.en.md); the project overview is in the [README](../README.md).

## What do I need before installing?

| Requirement | Details |
|---|---|
| Operating system | Windows 10 or 11 (x86_64), or Ubuntu 22.04 or later (x86_64). macOS is not tested. |
| Rust toolchain | Rust 1.95 or later. Needed to install LiteParse with `cargo`, and to build the app from source. |
| LiteParse | Provides the `lit` command that does the conversion. |
| OCRia-nano model | About 90 MB, downloaded once with `lit models pull ocria-nano`. |
| Hardware | A CPU is enough. OCRia-nano is a small model of 8 to 32 million parameters. |

## How do I install LiteParse, the model and the app?

### Install Rust

Follow the instructions at [rustup.rs](https://rustup.rs). The app needs Rust 1.95 or later; the current stable toolchain that rustup installs is recent enough. On Windows, rustup asks you to install the Microsoft C++ build tools first; accept.

### Install LiteParse

Run this in a terminal:

```
cargo install liteparse
```

The command puts `lit` in Cargo's `bin` folder (`~/.cargo/bin` on Ubuntu, `%USERPROFILE%\.cargo\bin` on Windows), which rustup adds to your `PATH`. To check the result, run `lit --help`. The first line must start with "OSS document parsing tool". npm and pip also provide a `lit` launcher; the app accepts any `lit` that prints that line. The [LiteParse repository](https://github.com/run-llama/liteparse) describes these options.

On Ubuntu, LLVM's test runner is also called `lit`. If it comes first on your `PATH`, see "Why does the app say `lit` is not LiteParse?" below.

### Install the OCRia-nano model

Neither the app nor LiteParse bundles the model; `lit` downloads it once. There are two ways:

- In the app: when the model is missing, the drop zone is replaced by the message "The OCRia-nano model is not installed" and a button, **Install the OCRia-nano model**. While it installs, the app shows "Installing OCRia-nano…" and the last progress line from `lit`. There is no cancel button; closing the app aborts the download. If the download fails, the app shows the error text and a **Retry** button.
- In a terminal: `lit models pull ocria-nano`.

The download comes from `huggingface.co` (the model) and from `github.com` and `api.nuget.org` (ONNX Runtime). If a firewall blocks them, allow those hosts for this one step. Afterwards, conversions work offline. `lit` prints a licence notice during the download; read it, because the model weights have their own licence (see the FAQ below).

### Install the app

There is no installer yet; the app is a single executable file. Choose one way:

- Download the artifact `ocria-nano-desktop-ubuntu-latest` or `ocria-nano-desktop-windows-latest` from a successful run of the [CI workflow](https://github.com/jeremygachet/rust-ocria-windows-linux/actions). GitHub asks you to sign in to download artifacts, keeps them for a limited time, and the archive does not keep the executable permission: on Ubuntu run `chmod +x ocria-nano-desktop` after unzipping.
- Build it from a clone of the repository: `cargo install --path .`. Ubuntu needs a few system libraries for this; the [technical guide](technical.en.md) lists them.

## What happens at the first launch?

The app first checks LiteParse and the model, which takes a moment; the screen reads "Checking LiteParse…". If the check finds a problem, a banner replaces the drop zone:

| Banner | Cause | What to do |
|---|---|---|
| LiteParse (`lit`) was not found | No `lit` on `PATH` and no path set | Run `cargo install liteparse`, or set the path in **Settings**. |
| The `lit` found on this computer is not LiteParse | Another program named `lit` was found | Install LiteParse and set its path in **Settings**. |
| The OCRia-nano model is not installed | `lit` is fine, the model is not downloaded | Click **Install the OCRia-nano model**. |
| The OCRia-nano model is incomplete | A previous download stopped halfway | Install the model again with the same button. |

The app accepts no files while a banner is showing. The banners for a missing or non-LiteParse `lit` also offer a **Retry** button that checks again.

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

Most settings are in the Settings window: open the menu (☰), then **Settings**. The output format and the destination folder are on the main screen. Changes are saved as soon as you finish them: when you release the mouse after dragging a number, leave a field or press Enter. The window shows what you type in the meantime. A tick box or the language list is saved at once. A text field with an invalid value shows "Invalid value" in red and keeps its previous value.

| Setting | Where | Default | Allowed values | Saved |
|---|---|---|---|---|
| Output format | Main screen | Markdown | Markdown, Text, JSON | Yes |
| Destination folder | Main screen | Documents folder | An existing folder when the file starts | Yes |
| Parallel conversions | Settings window | 2 | 1 to 16 | Yes |
| Maximum PDFs at once | Settings window | 10 | 1 to 500 | Yes |
| OCR language | Settings window | `eng` | Lowercase letters, `_` and `+`, for example `eng`, `fra+eng`. No effect for now, see the FAQ. | Yes |
| Pages to convert | Settings window | Empty (all pages) | Ranges such as `1-5,10` | Yes |
| PDF password | Settings window | Empty | Any text | No, memory only |
| LiteParse executable | Settings window | Automatic (`PATH`) | A file that exists | Yes |
| Language | Settings window | System language if French, otherwise English | English, Français | Yes |
| Demo tour seen | Set when the tour ends | No | Not shown in the window | Yes |

The Settings window also shows the engine status under the heading "Engine": "LiteParse found (version 2.26.0)" and "OCRia-nano model installed" when all is well, otherwise the same message and button as the banners above, including the install button. Changing the language relabels the interface immediately. Changing the LiteParse executable triggers a new engine check.

The settings are stored in a TOML file: `~/.config/ocria-nano-desktop/settings.toml` on Ubuntu and `%APPDATA%\ocria-nano-desktop\settings.toml` on Windows. If you edit it by hand, out-of-range numbers are clamped to the nearest allowed value when the app starts, a single invalid field falls back to its own default and keeps the others, and an unreadable file makes the app fall back to the defaults. Deleting the file resets everything.

## How do I convert a password-protected PDF?

Open the menu (☰), then **Settings**, type the password in **PDF password**, then add the file. The app passes it to `lit` with `--password`. One password applies to all files you add while it is set; there is no per-file password in this version.

The password is kept in memory only and is not written to `settings.toml`. It does travel on the command line of the `lit` process, so other users of the same computer can see it in the process list for as long as the conversion runs. On a shared machine, use a password you do not reuse, or convert on your own machine.

## Troubleshooting

### Why does the app say LiteParse (`lit`) was not found?

The app looked for `lit` on your `PATH` and, if you set one, at the configured path, and found nothing. Install it with `cargo install liteparse`, then restart the app. If `lit` is installed in a folder that is not on your `PATH`, set that file in **Settings**, **LiteParse executable**.

### Why does the app say `lit` is not LiteParse?

The `lit` the app found did not print "OSS document parsing tool" in answer to `lit --help`. On Ubuntu this is usually LLVM's `lit` test runner. Run `cargo install liteparse`, then in **Settings** choose **Browse…** next to **LiteParse executable** and select `~/.cargo/bin/lit`. You can also move `~/.cargo/bin` before `/usr/bin` in your `PATH`.

### Why does the app say the model is not installed or incomplete?

The app runs `lit models list` and requires a line starting with `ocria-nano@` that is not marked `(incomplete`. If there is none, or the line is marked incomplete, use **Install the OCRia-nano model**. Conversions stay blocked until the check passes.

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

Only once, to download the OCRia-nano model with `lit models pull ocria-nano`. After that, conversions work offline. The app makes no network calls of its own, and `lit` disables ONNX Runtime telemetry.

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

### Which languages can OCRia-nano Desktop read?

OCRia-nano picks the script of each text line by itself, so you do not have to choose a language. The **OCR language** setting is still passed to `lit` as `--ocr-language` (default `eng`), but LiteParse 2.26.0 ignores it with the OCRia-nano backend: changing it, for example to `fra+eng`, gives the same output. The app only checks the format of the code (lowercase letters, `_` and `+`). Check the LiteParse documentation if a later version starts to use it.

### Is OCRia-nano free for commercial use?

It depends on your company. The app is under MIT OR Apache-2.0 and LiteParse under Apache-2.0. The OCRia-nano weights have a separate licence, based on Open RAIL-M, with a commercial-use threshold reported at around 2 million US dollars. Read the model card on Hugging Face before using it in a business.

### Where can I report a problem?

Open an issue on the [GitHub repository](https://github.com/jeremygachet/rust-ocria-windows-linux/issues). Include your operating system, the output of `lit --version` and the text from **Details** if a conversion failed.
