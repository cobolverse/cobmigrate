// The WebAssembly build does what the command line does: node tools/web/check-site.mjs build/site
import { execFileSync } from "node:child_process";
import { readFileSync, writeFileSync, mkdtempSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { pathToFileURL } from "node:url";

const site = process.argv[2];
const { load } = await import(pathToFileURL(join(process.cwd(), site, "cobmigrate.js")));
const run = await load(readFileSync(join(site, "cobmigrate.wasm")));
const data = JSON.parse(readFileSync(join(site, "data.json"), "utf8"));
const dir = mkdtempSync(join(tmpdir(), "cobmigrate-"));
const programs = [...data.examples.map((x) => [x.id, x.source]), ...Object.entries(data.programs).map(([k, p]) => [k, p.before])];
for (const [name, source] of programs) {
  const file = join(dir, `${name}.cbl`);
  writeFileSync(file, source);
  try {
    execFileSync("target/release/cobmigrate", ["--fix=all", "--strict", file], { stdio: "pipe" });
  } catch (e) {
    if (e.status !== 1) throw e; // 1: something is left to do by hand
  }
  const reply = run({ source, strict: true, review: true });
  if (reply.fixed !== readFileSync(file, "utf8")) throw new Error(`${name}: the site and the command line differ`);
}
const { rules } = run({ catalog: true });
for (const r of rules) if (!data.evidence.rules[r.id]) throw new Error(`${r.id}: no evidence`);
console.log(`${programs.length} programs, ${rules.length} rules: the site agrees with the command line`);
