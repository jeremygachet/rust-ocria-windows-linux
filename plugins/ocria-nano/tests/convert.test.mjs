import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { test } from "node:test";
import { fileURLToPath } from "node:url";

const here = path.dirname(fileURLToPath(import.meta.url));
const script = path.join(here, "../skills/convert/scripts/convert.mjs");

function setup(t) {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), "ocria é (test) "));
  t.after(() => fs.rmSync(dir, { recursive: true, force: true }));
  return dir;
}
function run(args, env = {}) {
  return spawnSync(process.execPath, [script, ...args], {
    encoding: "utf8",
    env: { ...process.env, OCRIA_ENGINE: "", OCRIA_LANG: "", OCRIA_LIT: path.join(here, "fake-lit.mjs"), ...env },
  });
}

test("writes Markdown next to the PDF with the flags that keep it complete", (t) => {
  const dir = setup(t);
  const r = run([path.join(dir, "a b.pdf")]);
  assert.equal(r.status, 0, r.stderr);
  const args = fs.readFileSync(path.join(dir, "a b.md"), "utf8").split("\n");
  assert.equal(args[1], path.join(dir, "a b.pdf"));
  assert.ok(args.includes("--keep-headers-footers"));
  assert.equal(args[args.indexOf("--max-pages") + 1], "100000");
  assert.equal(args[args.indexOf("--ocr-backend") + 1], "ocria-nano");
});

test("never overwrites a file", (t) => {
  const dir = setup(t);
  fs.writeFileSync(path.join(dir, "a.md"), "KEEP");
  run([path.join(dir, "a.pdf")]);
  const r = run([path.join(dir, "a.pdf")]);
  assert.equal(fs.readFileSync(path.join(dir, "a.md"), "utf8"), "KEEP");
  assert.ok(fs.existsSync(path.join(dir, "a (1).md")));
  assert.match(r.stdout, /a \(2\)\.md/);
});

test("a failed PDF is reported, leaves no file and does not stop the others", (t) => {
  const dir = setup(t);
  const r = run(["bad.pdf", "good.pdf"].map((f) => path.join(dir, f)));
  assert.equal(r.status, 1);
  assert.match(r.stdout, /FAILED .*bad\.pdf: Error: PDF error: invalid PDF format/);
  assert.match(r.stdout, /OK .*good\.pdf/);
  assert.deepEqual(fs.readdirSync(dir), ["good.md"]);
});

test("an output without text is not reported as a success", (t) => {
  const r = run(["--format", "text", path.join(setup(t), "blank.pdf")]);
  assert.equal(r.status, 1);
  assert.match(r.stdout, /^EMPTY /);
});

test("passes format, folder, pages and a password that starts with a dash", (t) => {
  const dir = setup(t);
  const out = path.join(dir, "new", "folder");
  const r = run(["--format", "json", "--out-dir", out, "--pages", "1-2", "--password=-x y", path.join(dir, "a.pdf")]);
  assert.equal(r.status, 0, r.stderr);
  const args = fs.readFileSync(path.join(out, "a.json"), "utf8").split("\n");
  assert.equal(args[args.indexOf("--target-pages") + 1], "1-2");
  assert.ok(args.includes("--password=-x y"));
  assert.ok(!args.includes("--keep-headers-footers"));
});

test("names what is missing", () => {
  for (const [mode, expected] of [["llvm", /MISSING lit/], ["no-model", /MISSING model/], ["incomplete", /MISSING model/]]) {
    const r = run(["--check", "--engine", "ocria-nano"], { FAKE_LIT: mode });
    assert.equal(r.status, 3, mode);
    assert.match(r.stderr, expected);
  }
  assert.match(run(["--check"]).stdout, /^READY ocria-nano /);
});

test("prefers the lit installed with the plugin to one on the PATH", (t) => {
  const root = setup(t);
  const scripts = path.join(root, "skills/convert/scripts");
  // Not fs.cpSync: on Windows, Node 22 does not copy to a path with accents.
  fs.mkdirSync(scripts, { recursive: true });
  for (const name of fs.readdirSync(path.dirname(script))) {
    fs.copyFileSync(path.join(path.dirname(script), name), path.join(scripts, name));
  }
  const dist = path.join(root, "node_modules/@llamaindex/liteparse/dist");
  fs.mkdirSync(dist, { recursive: true });
  fs.writeFileSync(path.join(dist, "../package.json"), '{"type":"module"}');
  fs.copyFileSync(path.join(here, "fake-lit.mjs"), path.join(dist, "cli.js"));
  const env = { ...process.env };
  delete env.OCRIA_LIT;
  const r = spawnSync(process.execPath, [path.join(scripts, "convert.mjs"), "--check"], { encoding: "utf8", env });
  assert.equal(r.status, 0, r.stderr);
  assert.equal(fs.realpathSync(r.stdout.replace(/^READY \S+ /, "").trim()), fs.realpathSync(path.join(dist, "cli.js")));
});

test("lit.mjs passes arguments, output and exit code through", (t) => {
  const dir = setup(t);
  const lit = (args, env = {}) =>
    spawnSync(process.execPath, [path.join(path.dirname(script), "lit.mjs"), ...args], {
      encoding: "utf8",
      env: { ...process.env, OCRIA_LIT: path.join(here, "fake-lit.mjs"), ...env },
    });
  assert.match(lit(["models", "list"]).stdout, /^ocria-nano@/);
  assert.equal(lit(["parse", "bad é.pdf", "-o", path.join(dir, "x")]).status, 1);
  assert.equal(lit(["models", "list"], { FAKE_LIT: "llvm" }).status, 3);
});

test("uses Tesseract when the model is not installed", (t) => {
  const dir = setup(t);
  const r = run(["--lang", "fra+eng", path.join(dir, "a.pdf")], { FAKE_LIT: "no-model" });
  assert.equal(r.status, 0, r.stderr);
  assert.match(r.stdout, /, tesseract\)/);
  const args = fs.readFileSync(path.join(dir, "a.md"), "utf8").split("\n");
  assert.equal(args[args.indexOf("--ocr-backend") + 1], "tesseract");
  assert.equal(args[args.indexOf("--ocr-language") + 1], "fra+eng");
});

test("an administrator can impose the engine and the language", (t) => {
  const dir = setup(t);
  const env = { OCRIA_ENGINE: "tesseract", OCRIA_LANG: "fra" };
  run([path.join(dir, "a.pdf")], env);
  const args = fs.readFileSync(path.join(dir, "a.md"), "utf8").split("\n");
  assert.equal(args[args.indexOf("--ocr-backend") + 1], "tesseract");
  assert.equal(args[args.indexOf("--ocr-language") + 1], "fra");
  assert.equal(run(["--engine", "ocria-nano", "a.pdf"], env).status, 2);
  assert.equal(run(["--check"], { OCRIA_ENGINE: "tesseratc" }).status, 2);
  const pull = spawnSync(process.execPath, [path.join(path.dirname(script), "lit.mjs"), "models", "pull", "ocria-nano"], {
    encoding: "utf8",
    env: { ...process.env, ...env, OCRIA_LIT: path.join(here, "fake-lit.mjs") },
  });
  assert.equal(pull.status, 2);
  assert.match(pull.stderr, /organisation/);
});

test("rejects wrong arguments", () => {
  assert.equal(run([]).status, 2);
  assert.equal(run(["--format", "docx", "a.pdf"]).status, 2);
  assert.equal(run(["--engine", "other", "a.pdf"]).status, 2);
  assert.equal(run(["--nope", "a.pdf"]).status, 2);
});
