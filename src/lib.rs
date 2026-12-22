//! cobmigrate: finds COBOL that only Micro Focus or IBM compilers take, says
//! what portable COBOL does the same, and rewrites it where that is safe.
//!
//! "Portable" is measured, not looked up: every rule has a program in
//! tests/rules that tools/evidence.py compiles and runs with GnuCOBOL and
//! gcobol, before and after the rewrite.

pub mod catalog;
pub mod diff;
pub mod edit;
pub mod ibm;
pub mod mf;
pub mod program;
pub mod shared;

use catalog::{rule, Level, Origin};
use cobfront::source::SourceFormat;
use edit::{Edit, Formats};
use program::{Loader, Program};
use serde::Serialize;
use std::collections::BTreeSet;

/// How far a rewrite can be trusted.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Fix {
    /// Does the same thing. `--fix` applies it.
    Safe,
    /// Right if something the program doesn't say is true. `--fix=all`.
    Review,
    /// Advice only.
    None,
}

#[derive(Debug, Clone, Serialize)]
pub struct Finding {
    pub rule: &'static str,
    pub origin: Origin,
    pub level: Level,
    pub line: usize,
    pub col: usize,
    pub len: usize,
    pub message: String,
    /// Portable code, or what to do.
    pub suggestion: String,
    pub fix: Fix,
    pub edits: Vec<Edit>,
}

#[derive(Debug, Clone, Default)]
pub struct Options {
    pub format: Option<SourceFormat>,
    /// Also report what every compiler takes and the standard doesn't.
    pub strict: bool,
    /// Rules to leave out.
    pub ignore: BTreeSet<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Report {
    pub findings: Vec<Finding>,
    pub missing_copybooks: Vec<String>,
    pub lines: usize,
}

/// Collects findings; the rules call it.
pub struct Sink<'a> {
    pub p: &'a Program,
    out: Vec<Finding>,
}

impl Sink<'_> {
    /// A finding on tokens `i..j`.
    #[allow(clippy::too_many_arguments)]
    pub fn at(
        &mut self,
        id: &str,
        i: usize,
        j: usize,
        message: String,
        suggestion: impl Into<String>,
        fix: Fix,
        edits: Option<Vec<Edit>>,
    ) {
        let t = &self.p.toks[i];
        // the part on the first line
        let e = self.p.toks[i..j.clamp(i + 1, self.p.toks.len())]
            .iter()
            .take_while(|x| x.pos.line == t.pos.line)
            .last()
            .unwrap_or(t);
        let width = self.p.lines[t.pos.line as usize - 1].chars().count();
        let end = (e.pos.col as usize + e.text.chars().count()).min(width + 1);
        let (line, col) = (t.pos.line as usize, t.pos.col as usize);
        self.on(
            id,
            line,
            col,
            end.saturating_sub(col).max(1),
            message,
            suggestion,
            fix,
            edits,
        );
    }

    /// A finding on a source position.
    #[allow(clippy::too_many_arguments)]
    pub fn on(
        &mut self,
        id: &str,
        line: usize,
        col: usize,
        len: usize,
        message: String,
        suggestion: impl Into<String>,
        fix: Fix,
        edits: Option<Vec<Edit>>,
    ) {
        let r = rule(id);
        let edits = edits.unwrap_or_default();
        self.out.push(Finding {
            rule: r.id,
            origin: r.origin,
            level: r.level,
            line,
            col,
            len,
            message,
            suggestion: suggestion.into().replace('\n', " "),
            fix: if edits.is_empty() { Fix::None } else { fix },
            edits,
        });
    }

    pub fn advise(&mut self, id: &str, i: usize, j: usize, message: String, suggestion: impl Into<String>) {
        self.at(id, i, j, message, suggestion, Fix::None, None);
    }
}

fn check(text: &str, load: Loader, opts: &Options) -> (Report, Formats) {
    let p = Program::read(text, opts.format, load);
    let mut s = Sink { p: &p, out: vec![] };
    mf::check(&mut s);
    ibm::check(&mut s);
    shared::check(&mut s);
    let mut findings = s.out;
    findings.retain(|f| (opts.strict || f.level == Level::Breaks) && !opts.ignore.contains(f.rule) && !waived(&p, f));
    findings.sort_by_key(|f| (f.line, f.col));
    let report = Report {
        findings,
        missing_copybooks: p.missing.clone(),
        lines: text.lines().count(),
    };
    (report, p.formats)
}

/// `*> cobmigrate: ignore` or `*> cobmigrate: ignore rule-id ...` on the line.
fn waived(p: &Program, f: &Finding) -> bool {
    let line = p.lines[f.line - 1].to_lowercase();
    let Some((_, rest)) = line.split_once("cobmigrate: ignore") else {
        return false;
    };
    let mut ids = rest.split([' ', ',']).filter(|w| !w.is_empty()).peekable();
    ids.peek().is_none() || ids.any(|w| w == f.rule)
}

/// Everything in one source file that isn't portable.
pub fn scan(text: &str, load: Loader, opts: &Options) -> Report {
    check(text, load, opts).0
}

#[derive(Debug, Clone, Serialize)]
pub struct Fixed {
    pub text: String,
    /// The rule of each rewrite made.
    pub applied: Vec<&'static str>,
}

/// Rewrites what can be rewritten: safe rewrites, and with `review` the ones
/// a person should look at.
pub fn fix(text: &str, load: Loader, opts: &Options, review: bool) -> Fixed {
    let mut text = text.to_string();
    let mut applied = Vec::new();
    // one rewrite can uncover another (EXAMINE leaves a TALLY behind)
    for _ in 0..12 {
        let (report, formats) = check(&text, load, opts);
        let todo: Vec<&Finding> = report
            .findings
            .iter()
            .filter(|f| f.fix == Fix::Safe || review && f.fix == Fix::Review)
            .collect();
        let groups: Vec<&[Edit]> = todo.iter().map(|f| f.edits.as_slice()).collect();
        let (next, done) = edit::apply(&text, &formats, &groups);
        applied.extend(todo.iter().zip(&done).filter(|(_, d)| **d).map(|(f, _)| f.rule));
        if next == text {
            break;
        }
        text = next;
    }
    Fixed { text, applied }
}
