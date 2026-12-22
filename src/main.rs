use cobfront::source::SourceFormat;
use cobmigrate::catalog::{Level, Origin, RULES};
use cobmigrate::program::guess;
use cobmigrate::{fix, scan, Finding, Fix, Options, Report};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

const HELP: &str = "\
cobmigrate: find Micro Focus-only and IBM-only COBOL, and make it portable

usage: cobmigrate [options] FILE|DIRECTORY ...

  --fix[=all]        rewrite the files: what is safe, or with =all also what
                     needs a person to check
  --diff[=all]       show what --fix would change, and change nothing
  --strict           also report what every compiler takes but the ISO
                     standard doesn't have (COMP-3, RETURN-CODE, ...)
  --from mf|ibm      only this vendor's rules (and the ones they share)
  --ignore RULE      leave a rule out (repeat, or separate with commas)
  --format FORMAT    text (default), summary, json, or sarif for GitHub
  -I DIR             where copybooks are (repeat)
  --free, --fixed    the source format, when the guess is wrong
  --rules            list the rules
  --explain RULE     what a rule means and what to write instead

A comment on the line turns a finding off:  *> cobmigrate: ignore level-78
Exit status: 0 nothing found, 1 something found, 2 couldn't run.";

const EXTENSIONS: &[&str] = &["cbl", "cob", "cobol", "cpy", "cpb", "pco", "sqb", "cbk", "copy"];

#[derive(PartialEq, Clone, Copy)]
enum Mode {
    Report,
    Fix,
    Diff,
}

struct Args {
    paths: Vec<PathBuf>,
    include: Vec<PathBuf>,
    opts: Options,
    mode: Mode,
    all: bool,
    format: String,
}

fn main() -> ExitCode {
    // `cobmigrate --rules | head` closes the pipe early; that is no error
    std::panic::set_hook(Box::new(|i| {
        let m = i.to_string();
        if m.contains("Broken pipe") {
            std::process::exit(0);
        }
        eprintln!("{m}");
    }));
    match args().and_then(run) {
        Ok(found) => ExitCode::from(found as u8),
        Err(m) => {
            eprintln!("cobmigrate: {m}");
            ExitCode::from(2)
        }
    }
}

fn args() -> Result<Args, String> {
    let mut a = Args {
        paths: vec![],
        include: vec![],
        opts: Options::default(),
        mode: Mode::Report,
        all: false,
        format: "text".into(),
    };
    let known = |id: &str| {
        if RULES.iter().any(|r| r.id == id) {
            Ok(id.to_string())
        } else {
            Err(format!("no rule '{id}' (--rules lists them)"))
        }
    };
    let mut it = std::env::args().skip(1);
    while let Some(x) = it.next() {
        let mut value = |what: &str| it.next().ok_or(format!("{x} needs {what}"));
        match x.as_str() {
            "-h" | "--help" => {
                println!("{HELP}");
                std::process::exit(0);
            }
            "-V" | "--version" => {
                println!("cobmigrate {}", env!("CARGO_PKG_VERSION"));
                std::process::exit(0);
            }
            "--rules" => {
                list_rules();
                std::process::exit(0);
            }
            "--explain" => {
                explain(&known(&value("a rule")?)?);
                std::process::exit(0);
            }
            "--fix" => a.mode = Mode::Fix,
            "--fix=all" => (a.mode, a.all) = (Mode::Fix, true),
            "--diff" => a.mode = Mode::Diff,
            "--diff=all" => (a.mode, a.all) = (Mode::Diff, true),
            "--strict" => a.opts.strict = true,
            "--from" => {
                let other = match value("mf or ibm")?.as_str() {
                    "mf" => Origin::Ibm,
                    "ibm" => Origin::MicroFocus,
                    v => return Err(format!("--from {v}: mf or ibm")),
                };
                a.opts
                    .ignore
                    .extend(RULES.iter().filter(|r| r.origin == other).map(|r| r.id.to_string()));
            }
            "--ignore" => {
                for id in value("a rule")?.split(',') {
                    a.opts.ignore.insert(known(id)?);
                }
            }
            "--format" => {
                a.format = value("a format")?;
                if !["text", "summary", "json", "sarif"].contains(&a.format.as_str()) {
                    return Err(format!("--format {}: text, summary, json or sarif", a.format));
                }
            }
            "-I" => a.include.push(value("a directory")?.into()),
            "--free" => a.opts.format = Some(SourceFormat::Free),
            "--fixed" => a.opts.format = Some(SourceFormat::Fixed),
            o if o.starts_with('-') => return Err(format!("unknown option {o} (--help lists them)")),
            _ => a.paths.push(x.into()),
        }
    }
    if a.paths.is_empty() {
        return Err("no files given (--help says how)".into());
    }
    Ok(a)
}

fn origin(o: Origin) -> &'static str {
    match o {
        Origin::MicroFocus => "Micro Focus",
        Origin::Ibm => "IBM",
        Origin::Both => "Micro Focus and IBM",
    }
}

fn list_rules() {
    for r in RULES {
        let strict = if r.level == Level::Strict { " (--strict)" } else { "" };
        println!("{:<20} {:<20} {}{strict}", r.id, origin(r.origin), r.title);
    }
}

fn explain(id: &str) {
    let r = cobmigrate::catalog::rule(id);
    println!(
        "{}: {} ({})\n\n{}\n\nInstead: {}",
        r.id,
        r.title,
        origin(r.origin),
        r.why,
        r.instead
    );
}

/// Files under the paths, sorted. A file named on the command line is taken
/// whatever it is called.
fn sources(paths: &[PathBuf]) -> Result<Vec<PathBuf>, String> {
    fn walk(d: &Path, out: &mut Vec<PathBuf>) -> std::io::Result<()> {
        for e in std::fs::read_dir(d)? {
            let p = e?.path();
            let hidden = p.file_name().is_some_and(|n| n.to_string_lossy().starts_with('.'));
            if p.is_symlink() || hidden {
                continue;
            }
            if p.is_dir() {
                walk(&p, out)?;
            } else if p
                .extension()
                .is_some_and(|x| EXTENSIONS.contains(&x.to_string_lossy().to_lowercase().as_str()))
            {
                out.push(p);
            }
        }
        Ok(())
    }
    let mut out = Vec::new();
    for p in paths {
        if p.is_dir() {
            walk(p, &mut out).map_err(|e| format!("{}: {e}", p.display()))?;
        } else {
            out.push(p.clone());
        }
    }
    out.sort();
    out.dedup();
    if out.is_empty() {
        return Err("no COBOL files there".into());
    }
    Ok(out)
}

/// Looks for copybook `name` in the directories, in any of the usual spellings.
fn copybook(dirs: &[PathBuf], name: &str) -> Option<String> {
    for d in dirs {
        for stem in [name.to_string(), name.to_uppercase(), name.to_lowercase()] {
            for ext in ["", ".cpy", ".CPY", ".cbl", ".CBL", ".cob", ".COB", ".copy", ".cpb"] {
                if let Ok(b) = std::fs::read(d.join(format!("{stem}{ext}"))) {
                    return Some(cobfront::source::decode(&b));
                }
            }
        }
    }
    None
}

fn has_division(text: &str) -> bool {
    text.lines().any(|l| {
        let l = l.to_uppercase();
        let mut w = l.split_whitespace();
        w.any(|x| matches!(x, "IDENTIFICATION" | "ID" | "PROCEDURE"))
            && w.next().is_some_and(|x| x.starts_with("DIVISION"))
    })
}

fn run(a: Args) -> Result<bool, String> {
    let mut reports: Vec<(String, String, Report)> = Vec::new();
    let mut found = false;
    let files = sources(&a.paths)?;
    // copybooks sit next to a program, where -I says, or somewhere under a directory given
    let mut shared = a.include.clone();
    for f in &files {
        let d = f.parent().unwrap_or(Path::new(".")).to_path_buf();
        if !shared.contains(&d) {
            shared.push(d);
        }
    }
    // a copybook is read in the format of the programs around it
    let mut free = 0i32;
    for f in &files {
        let text = std::fs::read(f)
            .map(|b| cobfront::source::decode(&b))
            .unwrap_or_default();
        if has_division(&text) {
            free += if guess(&text) == SourceFormat::Free { 1 } else { -1 };
        }
    }
    for f in &files {
        let bytes = std::fs::read(f).map_err(|e| format!("{}: {e}", f.display()))?;
        let text = cobfront::source::decode(&bytes);
        let load = |n: &str| copybook(&shared, n);
        let mut opts = a.opts.clone();
        if opts.format.is_none() && free > 0 && !has_division(&text) {
            opts.format = Some(SourceFormat::Free);
        }
        let name = f.display().to_string();
        if a.mode == Mode::Report {
            let r = scan(&text, &load, &opts);
            found |= !r.findings.is_empty();
            reports.push((name, text, r));
            continue;
        }
        let done = fix(&text, &load, &opts, a.all);
        if a.mode == Mode::Diff {
            print!("{}", diff(&name, &text, &done.text));
        } else if done.text != text {
            // a file that isn't UTF-8 was read one byte to a character
            let out: Vec<u8> = if std::str::from_utf8(&bytes).is_ok() {
                done.text.clone().into_bytes()
            } else {
                done.text.chars().map(|c| c as u8).collect()
            };
            std::fs::write(f, out).map_err(|e| format!("{name}: {e}"))?;
        }
        let left = scan(&done.text, &load, &opts).findings.len();
        found |= left > 0;
        if !done.applied.is_empty() || left > 0 {
            let verb = if a.mode == Mode::Fix { "rewritten" } else { "to rewrite" };
            eprintln!("{name}: {} {verb}, {left} left", done.applied.len());
        }
    }
    if a.mode != Mode::Report {
        return Ok(found);
    }
    match a.format.as_str() {
        "json" => {
            let v: Vec<_> = reports
                .iter()
                .map(|(n, _, r)| serde_json::json!({ "file": n, "report": r }))
                .collect();
            println!("{}", serde_json::to_string_pretty(&v).unwrap());
        }
        "sarif" => println!("{}", serde_json::to_string_pretty(&sarif(&reports)).unwrap()),
        "summary" => summary(&reports),
        _ => {
            for (n, text, r) in &reports {
                show(n, text, r);
            }
            summary(&reports);
        }
    }
    Ok(found)
}

fn show(name: &str, text: &str, r: &Report) {
    let lines: Vec<&str> = text.lines().collect();
    for f in &r.findings {
        println!("{name}:{}:{}: {} [{}]", f.line, f.col, f.message, f.rule);
        println!("    | {}", cobmigrate::edit::expand_tabs(lines[f.line - 1]).trim_end());
        println!("    | {}{}", " ".repeat(f.col - 1), "^".repeat(f.len));
        println!("    {}: {}\n", label(f), f.suggestion);
    }
    if !r.missing_copybooks.is_empty() {
        println!(
            "{name}: copybooks not found (-I says where): {}\n",
            r.missing_copybooks.join(", ")
        );
    }
}

fn label(f: &Finding) -> &'static str {
    match f.fix {
        Fix::Safe => "--fix writes",
        Fix::Review => "--fix=all writes",
        Fix::None => "instead",
    }
}

fn summary(reports: &[(String, String, Report)]) {
    let mut by: BTreeMap<&str, [usize; 4]> = BTreeMap::new();
    for (_, _, r) in reports {
        let mut here = std::collections::BTreeSet::new();
        for f in &r.findings {
            let n = by.entry(f.rule).or_default();
            n[f.fix as usize] += 1;
            if here.insert(f.rule) {
                n[3] += 1;
            }
        }
    }
    let files = reports.len();
    let lines: usize = reports.iter().map(|(_, _, r)| r.lines).sum();
    if by.is_empty() {
        println!("{files} files, {lines} lines: nothing that ties them to Micro Focus or IBM");
        return;
    }
    println!(
        "{:<20} {:>6} {:>8} {:>8} {:>8}",
        "rule", "files", "--fix", "--fix=all", "by hand"
    );
    let mut t = [0; 3];
    for (id, n) in &by {
        println!("{id:<20} {:>6} {:>8} {:>8}  {:>8}", n[3], n[0], n[1], n[2]);
        (0..3).for_each(|k| t[k] += n[k]);
    }
    let touched = reports.iter().filter(|(_, _, r)| !r.findings.is_empty()).count();
    println!(
        "\n{} findings in {touched} of {files} files ({lines} lines): {} safe to rewrite, {} to rewrite and check, {} by hand",
        t.iter().sum::<usize>(),
        t[0],
        t[1],
        t[2]
    );
}

fn sarif(reports: &[(String, String, Report)]) -> serde_json::Value {
    use serde_json::json;
    let results: Vec<_> = reports
        .iter()
        .flat_map(|(n, _, r)| r.findings.iter().map(move |f| (n, f)))
        .map(|(n, f)| {
            json!({
                "ruleId": f.rule,
                "level": if f.level == Level::Strict { "note" } else { "warning" },
                "message": { "text": format!("{}. Instead: {}", f.message, f.suggestion) },
                "locations": [{ "physicalLocation": {
                    "artifactLocation": { "uri": n.replace('\\', "/") },
                    "region": { "startLine": f.line, "startColumn": f.col, "endColumn": f.col + f.len }
                }}]
            })
        })
        .collect();
    let rules: Vec<_> = RULES
        .iter()
        .map(|r| {
            json!({
                "id": r.id,
                "shortDescription": { "text": r.title },
                "fullDescription": { "text": r.why },
                "help": { "text": format!("Instead: {}", r.instead) }
            })
        })
        .collect();
    json!({
        "version": "2.1.0",
        "$schema": "https://json.schemastore.org/sarif-2.1.0.json",
        "runs": [{
            "tool": { "driver": {
                "name": "cobmigrate",
                "version": env!("CARGO_PKG_VERSION"),
                "informationUri": env!("CARGO_PKG_REPOSITORY"),
                "rules": rules
            }},
            "results": results
        }]
    })
}

/// A unified diff with three lines of context.
fn diff(name: &str, old: &str, new: &str) -> String {
    if old == new {
        return String::new();
    }
    let ops = cobmigrate::diff::lines(old, new);
    let mut out = format!("--- {name}\n+++ {name}\n");
    let changed: Vec<usize> = (0..ops.len()).filter(|&i| ops[i].0 != ' ').collect();
    let mut k = 0;
    while k < changed.len() {
        let mut e = k;
        while e + 1 < changed.len() && changed[e + 1] - changed[e] <= 6 {
            e += 1;
        }
        let (from, to) = (changed[k].saturating_sub(3), (changed[e] + 4).min(ops.len()));
        let count = |r: &[(char, &str)], c: char| r.iter().filter(|(o, _)| *o == ' ' || *o == c).count();
        let (a, b) = (count(&ops[..from], '-'), count(&ops[..from], '+'));
        let hunk = &ops[from..to];
        out += &format!(
            "@@ -{},{} +{},{} @@\n",
            a + 1,
            count(hunk, '-'),
            b + 1,
            count(hunk, '+')
        );
        for (o, l) in hunk {
            out += &format!("{o}{}\n", l.trim_end_matches('\r'));
        }
        k = e + 1;
    }
    out
}
