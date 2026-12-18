// Stand-in for LiteParse: writes its own arguments as the output.
import fs from "node:fs";
import path from "node:path";
const args = process.argv.slice(2);
const mode = process.env.FAKE_LIT ?? "";
if (args[0] === "--help") console.log(mode === "llvm" ? "LLVM test runner" : "Fast, lightweight PDF and document parsing");
else if (args[0] === "models") console.log(mode === "no-model" ? "No model packages installed (try `lit models pull ocria-nano`)." : `ocria-nano@1.5.2  72.8 MB${mode === "incomplete" ? "  (incomplete: pull again)" : ""}`);
else {
  const name = path.basename(args[1]);
  const output = args[args.indexOf("-o") + 1];
  if (name.startsWith("bad")) {
    fs.writeFileSync(output, "partial");
    console.error("Error: PDF error: invalid PDF format");
    process.exit(1);
  }
  fs.writeFileSync(output, name.startsWith("blank") ? "\n--- Page 1 ---\n\n" : args.join("\n"));
}
