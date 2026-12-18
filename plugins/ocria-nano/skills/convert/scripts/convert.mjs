#!/usr/bin/env node
// Converts PDFs with LiteParse (`lit`) and OCRia-nano. See ../SKILL.md for the contract.
import { spawnSync } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { parseArgs } from "node:util";

const EXTENSIONS = { markdown: ".md", text: ".txt", json: ".json" };
// LLVM also has a `lit`. The first text is printed by the Rust build, the second by the npm one.
const LITEPARSE_HELP = /OSS document parsing tool|Fast, lightweight PDF and document parsing/;
const USAGE =
  'usage: convert.mjs [--format markdown|text|json] [--out-dir DIR] [--pages "1-5,10"] [--password PW] [--check] FILE...';

function stop(code, message) {
  console.error(message);
  process.exit(code);
}

/** Runs `lit` without a shell, so that paths with spaces, accents or quotes arrive unchanged. */
function run(lit, args) {
  return spawnSync(lit[0], [...lit.slice(1), ...args], {
    encoding: "utf8",
    maxBuffer: 64 * 1024 * 1024,
    windowsHide: true,
  });
}

/** The command for a `lit` file: a script needs node, an executable runs as is. */
function commandFor(file) {
  return /\.[cm]?js$/.test(file) ? [process.execPath, file] : [file];
}

function candidates() {
  if (process.env.OCRIA_LIT) return [commandFor(process.env.OCRIA_LIT)];
  const cargoHome = process.env.CARGO_HOME || path.join(os.homedir(), ".cargo");
  const dirs = [...(process.env.PATH ?? "").split(path.delimiter), path.join(cargoHome, "bin")];
  const found = [];
  for (const dir of dirs.filter(Boolean)) {
    // On Windows npm installs `lit.cmd`, which only a shell can start: call its script instead.
    const files =
      process.platform === "win32"
        ? ["lit.exe", "node_modules/@llamaindex/liteparse/dist/cli.js"]
        : ["lit"];
    for (const file of files.map((f) => path.join(dir, f))) {
      if (fs.existsSync(file)) found.push(commandFor(file));
    }
  }
  return found;
}

function findLit() {
  const lit = candidates().find((c) => LITEPARSE_HELP.test(run(c, ["--help"]).stdout ?? ""));
  if (!lit) stop(3, "MISSING lit: LiteParse is not installed (npm i -g @llamaindex/liteparse@2.26.0)");
  const models = run(lit, ["models", "list"]).stdout ?? "";
  const model = models.split("\n").find((line) => line.startsWith("ocria-nano"));
  if (!model || model.includes("incomplete")) {
    stop(3, "MISSING model: ocria-nano is not installed (lit models pull ocria-nano)");
  }
  return lit;
}

/** Copies `from` to `dir/stem.ext`, or `stem (1).ext`, ... and never replaces a file. */
function saveWithoutOverwriting(from, dir, stem, ext) {
  for (let n = 0; ; n++) {
    const target = path.join(dir, n === 0 ? stem + ext : `${stem} (${n})${ext}`);
    try {
      fs.copyFileSync(from, target, fs.constants.COPYFILE_EXCL);
      return target;
    } catch (error) {
      if (error.code !== "EEXIST") throw error;
    }
  }
}

/** Converts one PDF and prints its result line. Returns whether it produced text. */
function convert(lit, file, options, tempDir) {
  const input = path.resolve(file);
  const ext = EXTENSIONS[options.format];
  // `lit` writes to a temporary file, so a failure leaves nothing in the user's folder.
  const temp = path.join(tempDir, `output${ext}`);
  fs.rmSync(temp, { force: true });
  const args = ["parse", input, "--format", options.format, "-o", temp];
  args.push("--ocr-backend", "ocria-nano", "--max-pages", "100000", "-q");
  if (options.format === "markdown") {
    // Without --keep-headers-footers, lit drops titles that look alike from page to page.
    args.push("--keep-headers-footers", "--image-mode", "off");
  }
  if (options.pages) args.push("--target-pages", options.pages);
  if (options.password) args.push(`--password=${options.password}`);

  try {
    const result = run(lit, args);
    if (result.error) throw result.error;
    if (result.status !== 0 || !fs.existsSync(temp)) {
      const reason = (result.stderr ?? "").trim().split("\n").slice(-20).join("\n");
      throw new Error(reason || `lit stopped with ${result.signal ?? `code ${result.status}`}`);
    }
    const dir = options["out-dir"] ? path.resolve(options["out-dir"]) : path.dirname(input);
    fs.mkdirSync(dir, { recursive: true });
    const target = saveWithoutOverwriting(temp, dir, path.parse(input).name, ext);
    const text = fs.readFileSync(target, "utf8");
    const empty = options.format !== "json" && !text.replace(/^--- Page \d+ ---$|^-----$/gm, "").trim();
    console.log(`${empty ? "EMPTY" : "OK"} ${input} -> ${target} (${text.split("\n").length} lines)`);
    return !empty;
  } catch (error) {
    console.log(`FAILED ${input}: ${error.message}`);
    return false;
  }
}

let parsed;
try {
  parsed = parseArgs({
    allowPositionals: true,
    options: {
      format: { type: "string", default: "markdown" },
      "out-dir": { type: "string" },
      pages: { type: "string" },
      password: { type: "string" },
      check: { type: "boolean", default: false },
    },
  });
} catch (error) {
  stop(2, `${error.message}\n${USAGE}`);
}
const { values: options, positionals: files } = parsed;
if (!Object.hasOwn(EXTENSIONS, options.format)) stop(2, `unknown format: ${options.format}\n${USAGE}`);
if (!options.check && files.length === 0) stop(2, USAGE);

const lit = findLit();
if (options.check) {
  console.log(`READY ${lit.at(-1)}`);
} else {
  const tempDir = fs.mkdtempSync(path.join(os.tmpdir(), "ocria-nano-"));
  try {
    // One at a time: a single `lit` already uses every core.
    const results = files.map((file) => convert(lit, file, options, tempDir));
    process.exitCode = results.every(Boolean) ? 0 : 1;
  } finally {
    fs.rmSync(tempDir, { recursive: true, force: true });
  }
}
