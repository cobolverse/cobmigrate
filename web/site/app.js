// The playground (cobmigrate itself, compiled to WebAssembly) and the evidence tables.
import { load } from "./cobmigrate.js";

const $ = (id) => document.getElementById(id);
const el = (tag, props = {}, ...kids) => {
  const e = Object.assign(document.createElement(tag), props);
  e.append(...kids);
  return e;
};
const count = (n, one, many = one + "s") => `${n} ${n === 1 ? one : many}`;
const WHO = { "micro-focus": "Micro Focus", ibm: "IBM", both: "Micro Focus and IBM" };

const [run, data] = await Promise.all([load("cobmigrate.wasm"), fetch("data.json").then((r) => r.json())]);
const { rules, version } = run({ catalog: true });
const titles = Object.fromEntries(rules.map((r) => [r.id, r]));
$("version").textContent = `Version ${version}.`;

// ---- playground
const source = $("source");
let last;

for (const x of data.examples) $("example").append(el("option", { value: x.id, textContent: x.title }));
$("example").append(el("option", { value: "", textContent: "Your own", hidden: true }));

function pick(id) {
  const x = data.examples.find((e) => e.id === id);
  if (x) source.value = x.source;
  source.scrollTop = 0;
  inspect();
}

function inspect() {
  last = run({ source: source.value, strict: $("strict").checked, review: $("review").checked });
  const found = last.report.findings;
  const v = $("verdict");
  v.replaceChildren();
  if (!source.value.trim()) {
    v.className = "channel";
    v.append("Type or paste a program");
  } else if (!found.length) {
    v.className = "channel green";
    v.append("Nothing to declare", el("small", { textContent: "No Micro Focus or IBM dialect found." }));
  } else {
    v.className = "channel red";
    const n = last.left;
    const rest = n === 0 ? "All of it can be rewritten." : `${n} left after rewriting, for you to do by hand.`;
    v.append(count(found.length, "item") + " to declare", el("small", { textContent: rest }));
  }
  marks(-1);
  $("found").replaceChildren(...found.map(item));
  $("fixed").replaceChildren(
    ...last.diff.map(([op, line]) => el("span", { className: op === "-" ? "del" : op === "+" ? "add" : "", textContent: line || " " })),
  );
}

function item(f, k) {
  const code = f.fix !== "none";
  const li = el("li", { tabIndex: 0 },
    el("p", { className: "meta", textContent: `Line ${f.line}, ${WHO[f.origin]}${f.fix === "review" ? ". Check this rewrite." : ""}` }),
    el("p", { textContent: f.message + "." }),
    el("p", { className: code ? "to" : "hint", textContent: (code ? "→ " : "") + f.suggestion + (code ? "" : ".") }));
  const go = () => {
    document.querySelectorAll("#found .on").forEach((x) => x.classList.remove("on"));
    li.classList.add("on");
    marks(k);
    const h = parseFloat(getComputedStyle(source).lineHeight);
    source.scrollTop = Math.max(0, (f.line - 6) * h);
  };
  li.onclick = go;
  li.onkeydown = (e) => { if (e.key === "Enter" || e.key === " ") { e.preventDefault(); go(); } };
  return li;
}

/** Highlights behind the text. Columns count tabs as expanded, so lines with tabs are marked whole. */
function marks(on) {
  const by = new Map();
  last.report.findings.forEach((f, k) => by.set(f.line, [...(by.get(f.line) ?? []), { ...f, k }]));
  const out = [];
  source.value.split("\n").forEach((line, n) => {
    const chars = [...line];
    let at = 0;
    for (const f of by.get(n + 1) ?? []) {
      const tab = line.includes("\t");
      const from = tab ? 0 : f.col - 1, to = tab ? chars.length : f.col - 1 + f.len;
      if (from < at) continue;
      out.push(chars.slice(at, from).join(""), el("mark", { className: f.k === on ? "on" : "", textContent: chars.slice(from, to).join("") }));
      at = to;
    }
    out.push(chars.slice(at).join("") + "\n");
  });
  $("marks").replaceChildren(...out);
  scroll();
}
const scroll = () => { $("marks").scrollTop = source.scrollTop; $("marks").scrollLeft = source.scrollLeft; };

function tab(name) {
  for (const t of ["found", "fixed"]) {
    $("tab-" + t).setAttribute("aria-selected", t === name);
    $(t).hidden = t !== name;
  }
  $("copy").hidden = name !== "fixed";
}
source.onscroll = scroll;
source.oninput = () => { $("example").value = ""; inspect(); };
$("example").onchange = (e) => pick(e.target.value);
$("strict").onchange = $("review").onchange = inspect;
$("tab-found").onclick = () => tab("found");
$("tab-fixed").onclick = () => tab("fixed");
$("copy").onclick = async () => {
  await navigator.clipboard.writeText(last.fixed);
  $("copy").textContent = "Copied";
  setTimeout(() => ($("copy").textContent = "Copy program"), 1500);
};
pick(data.examples[0].id);

// ---- rules
const ev = data.evidence.rules;
const short = (v) => v.replace(/^cobc \(GnuCOBOL\) ([\d.]+?)(\.0)?$/, "GnuCOBOL $1").replace(/^gcobol\S* .*?\) (\d+\.\d+).*/, "gcobol $1");
const rewritten = rules.filter((r) => ev[r.id].after).length;
$("rules-intro").textContent =
  `Each of the ${rules.length} rules has a program that uses the construct. It was compiled and run with ` +
  `${short(data.evidence.compilers.gnucobol)} and ${short(data.evidence.compilers.gcobol)}, with no dialect options. ` +
  `For ${rewritten} of them cobmigrate writes the portable version, and that one was run too: both compilers have to take it and do the same thing.`;

function cell(r, c) {
  const b = ev[r.id].before, me = b[c];
  if (!me.ok) return el("td", { className: "no", textContent: "Rejects it" });
  if (data.evidence.not_zos[r.id]) return el("td", { className: "odd", textContent: "Not what z/OS does" });
  const other = b[c === "gcobol" ? "gnucobol" : "gcobol"];
  if (other.ok && (other.out !== me.out || other.rc !== me.rc)) return el("td", { className: "odd", textContent: "They differ" });
  return el("td", { className: "yes", textContent: "Takes it" });
}

function detail(r) {
  const e = ev[r.id];
  const why = data.evidence.changes[r.id] ?? data.evidence.not_zos[r.id];
  const pair = el("div", { className: "pair" }, el("div", {}, el("h4", { textContent: "Test program" }), el("pre", { textContent: data.programs[r.id].before })));
  if (e.after) pair.append(el("div", {}, el("h4", { textContent: "Rewritten" }), el("pre", { textContent: data.programs[r.id].after })));
  const td = el("td", { colSpan: 4 },
    el("p", { textContent: r.why }),
    el("p", {}, el("strong", { textContent: "Instead: " }), r.instead));
  if (why) td.append(el("p", {}, el("strong", { textContent: "In the test: " }), why + "."));
  for (const c of ["gnucobol", "gcobol"])
    if (!e.before[c].ok) td.append(el("p", {}, el("strong", { textContent: c === "gcobol" ? "gcobol says: " : "GnuCOBOL says: " }), el("code", { textContent: e.before[c].error })));
  td.append(pair);
  return el("tr", { className: "detail" }, td);
}

function table(who) {
  $("table").tBodies[0].replaceChildren(...rules.filter((r) => !who || r.origin === who).map((r) => {
    const b = el("button", { textContent: r.title, ariaExpanded: "false" });
    const tr = el("tr", {},
      el("td", { className: "construct" }, b, el("div", { className: "meta", textContent: `${WHO[r.origin]}, ${r.id}${r.level === "strict" ? " (with --strict)" : ""}` })),
      cell(r, "gnucobol"), cell(r, "gcobol"),
      ev[r.id].after ? el("td", { className: "yes", textContent: "Runs on both" }) : el("td", { textContent: "Advice only" }));
    ["GnuCOBOL", "gcobol", "Rewrite"].forEach((name, i) => (tr.cells[i + 1].dataset.label = name));
    b.onclick = () => {
      const open = b.ariaExpanded === "true";
      b.ariaExpanded = String(!open);
      if (open) tr.nextSibling.remove(); else tr.after(detail(r));
    };
    return tr;
  }));
}
for (const [who, name] of [["", "All"], ["micro-focus", "Micro Focus"], ["ibm", "IBM"], ["both", "Shared"]]) {
  const n = rules.filter((r) => !who || r.origin === who).length;
  const b = el("button", { textContent: `${name} ${n}`, ariaPressed: String(!who) });
  b.onclick = () => {
    [...$("filters").children].forEach((x) => (x.ariaPressed = String(x === b)));
    table(who);
  };
  $("filters").append(b);
}
table("");

// ---- projects
for (const p of data.projects.projects) {
  const total = Object.values(p.rules).reduce((a, b) => a + b, 0);
  const auto = (p.fixes.safe ?? 0) + (p.fixes.review ?? 0);
  const top = Object.entries(p.rules).slice(0, 3).map(([id, n]) => `${titles[id].title} (${n})`).join(", ");
  const left = el("div", {},
    el("h3", {}, el("a", { href: `${p.repo}/tree/${p.commit}`, textContent: p.name })),
    el("p", { textContent: p.about[0].toUpperCase() + p.about.slice(1) + "." }),
    el("p", { className: "meta", textContent: `${p.lines.toLocaleString("en")} lines in ${p.files} files, ${p.license}` }));
  const right = el("div");
  if (p.compiled) {
    for (const when of ["before", "after"]) {
      const n = p.compile.gcobol[when].ok;
      right.append(el("div", { className: `bar ${when}` }, when === "before" ? "Before" : "After",
        el("div", { className: "track" }, el("i", { style: `width:${(100 * n) / p.compiled}%` }), el("b", { textContent: `${n} of ${p.compiled}` }))));
    }
    const g = p.compile.gnucobol;
    right.append(el("p", { textContent: `GnuCOBOL compiles ${g.before.ok} of ${p.compiled} before and ${g.after.ok} after.` }));
  }
  right.append(el("p", { textContent: `${total} findings, ${auto} of them rewritten. Most common: ${top}.` }));
  $("project-list").append(el("div", { className: "project" }, left, right));
}
