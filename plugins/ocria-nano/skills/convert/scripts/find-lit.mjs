// Finds the LiteParse command: the one installed with the plugin first, then one on the computer.
import { spawnSync } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { fileURLToPath } from "node:url";

const PACKAGE_SCRIPT = "node_modules/@llamaindex/liteparse/dist/cli.js";
// LLVM also has a `lit`. The first text is printed by the Rust build, the second by the npm one.
const LITEPARSE_HELP = /OSS document parsing tool|Fast, lightweight PDF and document parsing/;

export const ENGINES = ["ocria-nano", "tesseract"];

/** The engine that an administrator imposes with OCRIA_ENGINE, or `undefined`. */
export function imposedEngine() {
  const engine = process.env.OCRIA_ENGINE?.trim();
  if (engine && !ENGINES.includes(engine)) {
    console.error(`OCRIA_ENGINE must be ${ENGINES.join(" or ")}, not "${engine}"`);
    process.exit(2);
  }
  return engine || undefined;
}

/** Runs `lit` without a shell, so that paths with spaces, accents or quotes arrive unchanged. */
export function run(lit, args, options = {}) {
  return spawnSync(lit[0], [...lit.slice(1), ...args], {
    encoding: "utf8",
    maxBuffer: 64 * 1024 * 1024,
    windowsHide: true,
    ...options,
  });
}

/** The command for a `lit` file: a script needs node, an executable runs as is. */
function commandFor(file) {
  return /\.[cm]?js$/.test(file) ? [process.execPath, file] : [file];
}

function candidates() {
  if (process.env.OCRIA_LIT) return [commandFor(process.env.OCRIA_LIT)];
  const pluginRoot = fileURLToPath(new URL("../../../", import.meta.url));
  const files = [path.join(pluginRoot, PACKAGE_SCRIPT)];
  const cargoHome = process.env.CARGO_HOME || path.join(os.homedir(), ".cargo");
  const dirs = [...(process.env.PATH ?? "").split(path.delimiter), path.join(cargoHome, "bin")];
  // On Windows npm installs `lit.cmd`, which only a shell can start: call its script instead.
  const names = process.platform === "win32" ? ["lit.exe", PACKAGE_SCRIPT] : ["lit"];
  for (const dir of dirs.filter(Boolean)) files.push(...names.map((name) => path.join(dir, name)));
  return files.filter((file) => fs.existsSync(file)).map(commandFor);
}

/** The first `lit` that runs and is LiteParse, or `undefined`. */
export function findLit() {
  return candidates().find((lit) => LITEPARSE_HELP.test(run(lit, ["--help"]).stdout ?? ""));
}
