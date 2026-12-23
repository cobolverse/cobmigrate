//! Edits to source lines, and applying them without breaking fixed format:
//! a rewritten line that no longer fits in columns 8-72 is wrapped, columns
//! 73-80 stay where they are, and a finding's edits go in together or not at
//! all.

use cobfront::source::SourceFormat;
use serde::Serialize;

/// Lines and columns count from 1, columns after tabs are expanded.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "op", rename_all = "kebab-case")]
pub enum Edit {
    /// Replace `len` characters at `line`:`col`.
    Replace {
        line: usize,
        col: usize,
        len: usize,
        text: String,
    },
    /// Turn the line into a comment.
    Comment { line: usize },
    /// Replace the whole line.
    Line { line: usize, text: String },
    /// Remove the whole line.
    Delete { line: usize },
    /// Insert a line of program text before `line`.
    Insert { line: usize, text: String },
}

impl Edit {
    pub fn line(&self) -> usize {
        match self {
            Edit::Replace { line, .. }
            | Edit::Comment { line }
            | Edit::Line { line, .. }
            | Edit::Delete { line }
            | Edit::Insert { line, .. } => *line,
        }
    }

    fn conflicts(&self, o: &Edit) -> bool {
        if self.line() != o.line() {
            return false;
        }
        match (self, o) {
            (Edit::Replace { col: a, len: n, .. }, Edit::Replace { col: b, len: m, .. }) => {
                a < &(b + m) && b < &(a + n) || a == b
            }
            // two inserts at one place, or an insert before an edited line, are fine
            (Edit::Insert { .. }, _) | (_, Edit::Insert { .. }) => self == o,
            _ => true,
        }
    }
}

pub fn expand_tabs(line: &str) -> String {
    if !line.contains('\t') {
        return line.to_string();
    }
    let mut out = String::new();
    let mut n = 0;
    for c in line.chars() {
        if c == '\t' {
            let w = 8 - n % 8;
            out.extend(std::iter::repeat_n(' ', w));
            n += w;
        } else {
            out.push(c);
            n += 1;
        }
    }
    out
}

/// The format of each line (1-based), from cobfront's list of changes.
pub struct Formats(pub Vec<(u32, SourceFormat)>);

impl Formats {
    pub fn at(&self, line: usize) -> SourceFormat {
        self.0
            .iter()
            .rev()
            .find(|(l, _)| (*l as usize) < line)
            .or(self.0.first())
            .map(|(_, f)| *f)
            .unwrap_or(SourceFormat::Fixed)
    }
}

/// Applies each group of edits (one group per finding) that doesn't collide
/// with an earlier one. Returns the new text and which groups went in.
pub fn apply(text: &str, formats: &Formats, groups: &[&[Edit]]) -> (String, Vec<bool>) {
    let crlf = text.contains("\r\n");
    let lines: Vec<String> = text.split('\n').map(|l| l.trim_end_matches('\r').to_string()).collect();
    let mut taken: Vec<&Edit> = Vec::new();
    let mut done = Vec::new();
    for g in groups {
        let ok = !g.is_empty()
            && g.iter().all(|e| {
                e.line() >= 1
                    && e.line() <= lines.len()
                    && !taken.iter().any(|t| t.conflicts(e))
                    && editable(&lines, formats, e)
            })
            && fits(&lines, formats, &taken, g);
        if ok {
            taken.extend(g.iter());
        }
        done.push(ok);
    }
    let mut out: Vec<String> = Vec::new();
    for (k, raw) in lines.iter().enumerate() {
        let here: Vec<&Edit> = taken.iter().filter(|e| e.line() == k + 1).copied().collect();
        if here.is_empty() {
            out.push(raw.clone());
        } else {
            out.extend(rewrite(raw, formats.at(k + 1), &here).unwrap_or_else(|| vec![raw.clone()]));
        }
    }
    (out.join(if crlf { "\r\n" } else { "\n" }), done)
}

/// Every line the group touches can still be laid out after it.
fn fits(lines: &[String], formats: &Formats, taken: &[&Edit], group: &[Edit]) -> bool {
    group.iter().all(|e| {
        let n = e.line();
        let here: Vec<&Edit> = taken
            .iter()
            .copied()
            .chain(group.iter())
            .filter(|x| x.line() == n)
            .collect();
        rewrite(&lines[n - 1], formats.at(n), &here).is_some()
    })
}

/// Lines that take part in a continuation (`-` in column 7) are left alone:
/// moving text there changes a literal's contents.
fn editable(lines: &[String], formats: &Formats, e: &Edit) -> bool {
    if matches!(e, Edit::Insert { .. }) {
        return true;
    }
    let cont = |n: usize| {
        n >= 1
            && n <= lines.len()
            && formats.at(n) != SourceFormat::Free
            && expand_tabs(&lines[n - 1]).chars().nth(6) == Some('-')
    };
    !cont(e.line()) && !cont(e.line() + 1)
}

fn rewrite(raw: &str, fmt: SourceFormat, edits: &[&Edit]) -> Option<Vec<String>> {
    let mut out = Vec::new();
    for e in edits {
        if let Edit::Insert { text, .. } = e {
            out.extend(layout(text, fmt, "")?);
        }
    }
    for e in edits {
        match e {
            Edit::Delete { .. } => return Some(out),
            Edit::Line { text, .. } => {
                out.push(text.clone());
                return Some(out);
            }
            Edit::Comment { .. } => {
                out.push(comment(raw, fmt));
                return Some(out);
            }
            _ => {}
        }
    }
    let mut reps: Vec<(usize, usize, &str)> = edits
        .iter()
        .filter_map(|e| match e {
            Edit::Replace { col, len, text, .. } => Some((*col - 1, *len, text.as_str())),
            _ => None,
        })
        .collect();
    if reps.is_empty() {
        out.push(raw.to_string());
        return Some(out);
    }
    reps.sort_by_key(|r| std::cmp::Reverse(r.0));
    let full: Vec<char> = expand_tabs(raw).chars().collect();
    let limit = if fmt == SourceFormat::Fixed { 72 } else { usize::MAX };
    let (code, tail) = full.split_at(full.len().min(limit));
    let mut code = code.to_vec();
    for (col, len, text) in reps {
        let mut end = (col + len).min(code.len());
        let mut start = col.min(code.len());
        if text.is_empty() {
            // take one side's spaces along
            if code[end..].iter().any(|c| *c != ' ' && *c != '.') {
                while end < code.len() && code[end] == ' ' {
                    end += 1;
                }
            } else {
                while start > 0 && code[start - 1] == ' ' {
                    start -= 1;
                }
                // a line's margin stays
                if code[..start].iter().all(|c| *c == ' ') {
                    start = col.min(code.len());
                }
            }
        }
        // a line break in the new text starts the next line under this one
        let text = text.replace('\n', &format!("\n{}", " ".repeat(start)));
        code.splice(start..end, text.chars());
    }
    let code: String = code.iter().collect();
    let margin = if fmt == SourceFormat::Free { 0 } else { 7 };
    if code.chars().skip(margin).all(|c| c == ' ') {
        return Some(out); // nothing left of it
    }
    let tail: String = tail.iter().collect();
    for (k, part) in code.split('\n').enumerate() {
        out.extend(layout(part.trim_end(), fmt, if k == 0 { tail.trim_end() } else { "" })?);
    }
    Some(out)
}

/// One line of program text as one or more source lines.
fn layout(code: &str, fmt: SourceFormat, tail: &str) -> Option<Vec<String>> {
    if fmt != SourceFormat::Fixed || code.chars().count() <= 72 {
        return Some(vec![with_tail(code, tail)]);
    }
    let mut cs: Vec<char> = code.chars().collect();
    let mut out: Vec<String> = Vec::new();
    // a trailing *> comment goes on its own line, before the statement
    if let Some(k) = inline_comment(&cs) {
        let c: String = cs[k..].iter().collect();
        cs.truncate(k);
        while cs.last() == Some(&' ') {
            cs.pop();
        }
        let body: String = c.trim_start_matches("*>").trim().chars().take(64).collect();
        out.push(format!("      * {body}"));
    }
    let indent = cs.iter().skip(7).take_while(|c| **c == ' ').count() + 7;
    let next = (indent + 4).clamp(11, 40);
    let mut first = true;
    while cs.len() > 72 {
        let at = break_at(&cs, if first { indent } else { next })?;
        let head: String = cs[..at].iter().collect();
        out.push(with_tail(head.trim_end(), if first { tail } else { "" }));
        let rest: String = cs[at..].iter().collect();
        cs = format!("{}{}", " ".repeat(next), rest.trim_start()).chars().collect();
        first = false;
    }
    let last: String = cs.iter().collect();
    out.push(with_tail(&last, if first { tail } else { "" }));
    Some(out)
}

fn with_tail(code: &str, tail: &str) -> String {
    if tail.is_empty() {
        code.to_string()
    } else {
        format!("{code:<72}{tail}")
    }
}

fn inline_comment(cs: &[char]) -> Option<usize> {
    let mut q = None;
    for i in 7..cs.len() {
        match q {
            Some(c) if cs[i] == c => q = None,
            Some(_) => {}
            None if cs[i] == '"' || cs[i] == '\'' => q = Some(cs[i]),
            None if cs[i] == '*' && cs.get(i + 1) == Some(&'>') => return Some(i),
            None => {}
        }
    }
    None
}

/// The last space outside a literal at which the line can be cut at column 72.
fn break_at(cs: &[char], indent: usize) -> Option<usize> {
    let mut q = None;
    let mut best = None;
    for (i, &c) in cs.iter().enumerate().take(73).skip(indent) {
        match q {
            Some(x) if c == x => q = None,
            Some(_) => {}
            None if c == '"' || c == '\'' => q = Some(c),
            None if c == ' ' && i > indent => best = Some(i),
            None => {}
        }
    }
    best
}

/// The line as a comment, keeping its text.
fn comment(raw: &str, fmt: SourceFormat) -> String {
    let line = expand_tabs(raw);
    if fmt == SourceFormat::Free {
        return format!("*> {}", line.trim_start());
    }
    let cs: Vec<char> = line.chars().collect();
    let seq: String = cs.iter().take(6).collect();
    // text that starts in columns 1-6 (a CBL card) moves right of the marker
    if seq.chars().any(|c| c.is_ascii_alphabetic() || c == '+' || c == '-') {
        return format!("      * {}", line.trim());
    }
    let rest: String = cs.iter().skip(7).collect();
    let ind = cs.get(6).copied().unwrap_or(' ');
    if ind == '$' {
        return format!("{seq:<6}*{ind}{rest}");
    }
    format!("{seq:<6}*{rest}")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixed() -> Formats {
        Formats(vec![(0, SourceFormat::Fixed)])
    }
    fn rep(line: usize, col: usize, len: usize, text: &str) -> Edit {
        Edit::Replace {
            line,
            col,
            len,
            text: text.into(),
        }
    }

    #[test]
    fn keeps_columns_73_to_80() {
        let src = format!("{:<72}{}", "           DISPLAY A", "ABC00010");
        let (out, ok) = apply(&src, &fixed(), &[&[rep(1, 20, 1, "BCDEF")]]);
        assert_eq!(ok, [true]);
        assert_eq!(out, format!("{:<72}{}", "           DISPLAY BCDEF", "ABC00010"));
    }

    #[test]
    fn wraps_outside_literals() {
        let src = format!("           DISPLAY \"{}\" A", "x y ".repeat(11));
        let (out, ok) = apply(&src, &fixed(), &[&[rep(1, 67, 1, "A-LONG-NAME")]]);
        assert_eq!(ok, [true]);
        let l: Vec<&str> = out.lines().collect();
        assert_eq!(l.len(), 2);
        assert!(l.iter().all(|x| x.len() <= 72), "{out}");
        assert_eq!(l[1].trim(), "A-LONG-NAME");
    }

    #[test]
    fn an_edit_that_cannot_be_laid_out_is_refused() {
        let src = "           DISPLAY A";
        let (out, ok) = apply(src, &fixed(), &[&[rep(1, 20, 1, &format!("\"{}\"", "x ".repeat(40)))]]);
        assert_eq!(ok, [false]);
        assert_eq!(out, src);
    }

    #[test]
    fn colliding_groups_wait() {
        let (out, ok) = apply(
            "           DISPLAY A",
            &fixed(),
            &[&[rep(1, 20, 1, "B")], &[Edit::Comment { line: 1 }]],
        );
        assert_eq!(ok, [true, false]);
        assert_eq!(out, "           DISPLAY B");
    }

    #[test]
    fn continuation_lines_are_left_alone() {
        let src = "           DISPLAY A \"abc\n      -    \"def\"";
        let (_, ok) = apply(src, &fixed(), &[&[rep(1, 20, 1, "BB")]]);
        assert_eq!(ok, [false]);
    }

    #[test]
    fn crlf_survives() {
        let (out, _) = apply("       A.\r\n       B.\r\n", &fixed(), &[&[Edit::Comment { line: 1 }]]);
        assert_eq!(out, "      *A.\r\n       B.\r\n");
    }
}
