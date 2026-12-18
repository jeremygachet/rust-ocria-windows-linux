#!/usr/bin/env node
// Converts PDFs with LiteParse (`lit`) and OCRia-nano. See ../SKILL.md for the contract.
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { parseArgs } from "node:util";
import { ENGINES, findLit, imposedEngine, run } from "./find-lit.mjs";

const EXTENSIONS = { markdown: ".md", text: ".txt", json: ".json" };
const USAGE =
  'usage: convert.mjs [--format markdown|text|json] [--out-dir DIR] [--pages "1-5,10"] [--password PW] [--engine ocria-nano|tesseract] [--lang fra+eng] [--check] FILE...';

function stop(code, message) {
  console.error(message);
  process.exit(code);
}

/** The `lit` and the OCR engine to use; stops when `lit` or a model asked for is missing. */
function setup(wanted) {
  const lit = findLit();
  if (!lit) stop(3, "MISSING lit: LiteParse is not installed (npm i -g @llamaindex/liteparse@2.26.0)");
  const models = run(lit, ["models", "list"]).stdout ?? "";
  const model = models.split("\n").find((line) => line.startsWith("ocria-nano"));
  const installed = model && !model.includes("incomplete");
  // The model has its own licence, so it is used only when someone installed or asked for it.
  const engine = wanted ?? (installed ? "ocria-nano" : "tesseract");
  if (engine === "ocria-nano" && !installed) {
    stop(3, "MISSING model: ocria-nano is not installed (lit.mjs models pull ocria-nano)");
  }
  return { lit, engine };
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
  args.push("--ocr-backend", options.engine, "--ocr-language", options.lang, "--max-pages", "100000", "-q");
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
    console.log(`${empty ? "EMPTY" : "OK"} ${input} -> ${target} (${text.split("\n").length} lines, ${options.engine})`);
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
      engine: { type: "string" },
      lang: { type: "string", default: process.env.OCRIA_LANG || "eng" },
      check: { type: "boolean", default: false },
    },
  });
} catch (error) {
  stop(2, `${error.message}\n${USAGE}`);
}
const { values: options, positionals: files } = parsed;
if (!Object.hasOwn(EXTENSIONS, options.format)) stop(2, `unknown format: ${options.format}\n${USAGE}`);
if (options.engine && !ENGINES.includes(options.engine)) stop(2, `unknown engine: ${options.engine}\n${USAGE}`);
const imposed = imposedEngine();
if (imposed && options.engine && options.engine !== imposed) {
  stop(2, `Your organisation chose ${imposed} (OCRIA_ENGINE): --engine ${options.engine} is not allowed.`);
}
if (!options.check && files.length === 0) stop(2, USAGE);

const { lit, engine } = setup(imposed ?? options.engine);
options.engine = engine;
if (options.check) {
  console.log(`READY ${engine} ${lit.at(-1)}`);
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
