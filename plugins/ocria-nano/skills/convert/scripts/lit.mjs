#!/usr/bin/env node
// Passes its arguments to the `lit` that convert.mjs uses, which need not be on the PATH.
import { findLit, imposedEngine, run } from "./find-lit.mjs";

const args = process.argv.slice(2);
if (imposedEngine() === "tesseract" && args[0] === "models" && args[1] === "pull") {
  console.error("Your organisation chose Tesseract (OCRIA_ENGINE): the OCRia-nano model is not downloaded.");
  process.exit(2);
}
const lit = findLit();
if (!lit) {
  console.error("MISSING lit: LiteParse is not installed (npm i -g @llamaindex/liteparse@2.26.0)");
  process.exit(3);
}
process.exitCode = run(lit, args, { stdio: "inherit" }).status ?? 1;
