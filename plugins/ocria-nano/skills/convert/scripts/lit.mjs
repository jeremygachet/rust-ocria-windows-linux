#!/usr/bin/env node
// Passes its arguments to the `lit` that convert.mjs uses, which need not be on the PATH.
import { findLit, run } from "./find-lit.mjs";

const lit = findLit();
if (!lit) {
  console.error("MISSING lit: LiteParse is not installed (npm i -g @llamaindex/liteparse@2.26.0)");
  process.exit(3);
}
process.exitCode = run(lit, process.argv.slice(2), { stdio: "inherit" }).status ?? 1;
