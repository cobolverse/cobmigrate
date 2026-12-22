//! Micro Focus rules.

use crate::edit::Edit;
use crate::program::{Div, Program, Section};
use crate::{Fix, Sink};
use cobfront::lexer::TokKind;

pub fn check(s: &mut Sink) {
    directives(s);
    let p = s.p;
    for k in 0..p.entries.len() {
        level_78(s, k);
        comp_x(s, k);
    }
    for i in 0..p.toks.len() {
        let t = &p.toks[i];
        match t.kind {
            TokKind::Literal if t.up == "H" => {
                if let Ok(n) = u64::from_str_radix(&t.value, 16) {
                    s.at(
                        "hex-number",
                        i,
                        i + 1,
                        format!("{} is a Micro Focus numeric literal", t.text),
                        n.to_string(),
                        Fix::Safe,
                        p.replace(i, i + 1, &n.to_string()),
                    );
                }
            }
            TokKind::Word => words(s, i),
            _ => {}
        }
    }
}

fn words(s: &mut Sink, i: usize) {
    let p = s.p;
    match p.toks[i].up.as_str() {
        "ASSIGN" if p.div[i] != Div::Proc => assign(s, i),
        "STOP" if p.word(i + 1, "RUN") => stop_run(s, i),
        "GOBACK" => goback(s, i, i + 1),
        "EXIT" if p.word(i + 1, "PROGRAM") => goback(s, i, i + 2),
        "CALL" if p.in_proc(i) => call(s, i),
        "UNTIL" if p.word(i + 1, "EXIT") => {
            s.at(
                "perform-until-exit",
                i,
                i + 2,
                "PERFORM UNTIL EXIT compiles on gcobol 16, but the loop body never runs".into(),
                "UNTIL 1 = 2",
                Fix::Safe,
                p.replace(i + 1, i + 2, "1 = 2"),
            );
        }
        "FOREVER" if p.word(i.wrapping_sub(1), "PERFORM") => {
            s.at(
                "perform-until-exit",
                i - 1,
                i + 1,
                "PERFORM FOREVER isn't standard, and gcobol rejects EXIT PERFORM inside it".into(),
                "PERFORM UNTIL 1 = 2",
                Fix::Safe,
                p.replace(i, i + 1, "UNTIL 1 = 2"),
            );
        }
        w @ ("ARGUMENT-NUMBER" | "ARGUMENT-VALUE") if p.any_word(i.wrapping_sub(1), &["FROM", "UPON"]) => {
            s.advise(
                "argument-access",
                i,
                i + 1,
                format!("{w} counts from the first argument in GnuCOBOL and from the program's own name in gcobol 16"),
                "ACCEPT the whole line FROM COMMAND-LINE and UNSTRING it",
            );
        }
        "COMMAND-LINE" if p.word(i.wrapping_sub(1), "FROM") => {
            s.advise(
                "command-line",
                i,
                i + 1,
                "COMMAND-LINE isn't in the standard".into(),
                "Read it in one place in the program, so there is one line to change",
            );
        }
        w @ ("ENVIRONMENT-NAME" | "ENVIRONMENT-VALUE") if p.any_word(i.wrapping_sub(1), &["FROM", "UPON"]) => {
            s.advise(
                "command-line",
                i,
                i + 1,
                format!("{w} isn't in the standard"),
                "ACCEPT item FROM ENVIRONMENT \"NAME\"",
            );
        }
        "AT" if p.in_proc(i) => display_at(s, i),
        "CHAIN" if p.keyword(i, "CHAIN") && p.in_proc(i) && p.any_kind(i + 1, &[TokKind::Literal, TokKind::Word]) => {
            s.advise(
                "chaining",
                i,
                i + 2,
                "CHAIN is Micro Focus's: it runs a program and never comes back".into(),
                format!("CALL {} and then STOP RUN", p.text(i + 1, i + 2)),
            );
        }
        "CHAINING" if p.div[i] == Div::Proc => {
            s.advise(
                "chaining",
                i,
                i + 1,
                "CHAINING takes the main program's parameters from the command line".into(),
                "ACCEPT ... FROM COMMAND-LINE and UNSTRING it",
            );
        }
        "THREAD-LOCAL-STORAGE" if p.word(i + 1, "SECTION") => {
            let has_ws = (0..i).any(|k| p.word(k, "WORKING-STORAGE") && p.word(k + 1, "SECTION"));
            let mut ends = p.toks[..i].iter().rev().skip_while(|t| !t.is_word("SECTION"));
            let after_ws = ends.nth(1).is_some_and(|t| t.is_word("WORKING-STORAGE"));
            let edits = match (has_ws, after_ws) {
                (false, _) => p.replace(i, i + 1, "WORKING-STORAGE"),
                (true, true) if p.is_period(i + 2) => p.replace(i, i + 3, ""),
                _ => None,
            };
            s.at(
                "thread-local",
                i,
                i + 2,
                "THREAD-LOCAL-STORAGE gives each thread a copy; no other compiler has it".into(),
                "WORKING-STORAGE, if the program runs in one thread",
                Fix::Review,
                edits,
            );
        }
        "CALL-CONVENTION" if p.div[i] == Div::Env => {
            s.advise(
                "call-convention",
                i,
                i + 2,
                "CALL-CONVENTION numbers are Micro Focus's".into(),
                "Leave it out, and take the mnemonic off the CALLs that use it",
            );
        }
        "BINARY-LONG-LONG" if !p.declared.contains("BINARY-LONG-LONG") => {
            s.at(
                "binary-long-long",
                i,
                i + 1,
                "BINARY-LONG-LONG is an extension".into(),
                "BINARY-DOUBLE",
                Fix::Safe,
                p.replace(i, i + 1, "BINARY-DOUBLE"),
            );
        }
        "COMP-6" | "COMPUTATIONAL-6" if matches!(p.div[i], Div::Data | Div::None) => {
            s.advise(
                "comp-6",
                i,
                i + 1,
                "COMP-6 is packed decimal without a sign nibble".into(),
                "PACKED-DECIMAL, after checking what depends on the record's length",
            );
        }
        _ => {}
    }
}

impl Program {
    fn any_kind(&self, i: usize, ks: &[TokKind]) -> bool {
        self.kind(i).is_some_and(|k| ks.contains(&k))
    }
}

/// What a $SET directive changes that the portable program has to get some other way.
const DIRECTIVES: &[(&str, &str)] = &[
    (
        "ANS85",
        "Micro Focus's own reserved words are off; other compilers don't need it",
    ),
    (
        "ASSIGN",
        "Says whether ASSIGN names a file or a data item: write ASSIGN TO \"NAME\" or ASSIGN USING item instead",
    ),
    (
        "BOUND",
        "Subscript checks: cobc -debug, or -fsanitize-like options of the compiler",
    ),
    (
        "CHARSET",
        "EBCDIC data and collating order: convert the data, and check every comparison of letters with digits",
    ),
    (
        "COMP",
        "Changes how COMP arithmetic overflows: check sizes and ON SIZE ERROR",
    ),
    ("DIALECT", "The dialect to emulate: cobc -std=..., gcobol -dialect ..."),
    (
        "IBMCOMP",
        "COMP items take 2, 4 or 8 bytes. GnuCOBOL and gcobol do that anyway",
    ),
    (
        "NOIBMCOMP",
        "COMP items take as few bytes as they need: cobc -fbinary-size=1--8",
    ),
    (
        "NOTRUNC",
        "COMP items keep digits beyond their PICTURE: cobc -fno-trunc, or COMP-5",
    ),
    ("ODOSLIDE", "Data after an OCCURS DEPENDING ON moves: cobc -fodoslide"),
    ("OSVS", "OS/VS COBOL emulation: cobc -std=ibm"),
    (
        "SIGN",
        "EBCDIC signs in DISPLAY numbers: cobc -fsign=EBCDIC, or convert the data",
    ),
    (
        "TRUNC",
        "COMP items lose digits beyond their PICTURE, as the standard says",
    ),
    ("VSC2", "VS COBOL II emulation: cobc -std=ibm"),
];

fn directives(s: &mut Sink) {
    let p = s.p;
    let mut defined: Vec<String> = Vec::new();
    // a $ in a template (`$name$`) is no directive
    let known = |t: &str| {
        let w = t[1..].split_whitespace().next().unwrap_or("").to_uppercase();
        matches!(
            w.as_str(),
            "SET" | "IF" | "ELSE" | "END" | "ELIF" | "ELSEIF" | "DISPLAY" | "REGION" | "END-REGION"
        )
    };
    for d in p
        .directives
        .iter()
        .filter(|d| d.text.starts_with('$') && known(&d.text))
    {
        let (line, col) = (d.pos.line as usize, d.pos.col as usize);
        let len = d.text.chars().count();
        let up = d.text.to_uppercase();
        let mut words = up[1..].split_whitespace();
        let cmd = words.next().unwrap_or("");
        let rest: Vec<&str> = words.collect();
        let put = |text: &str| {
            Some(vec![Edit::Replace {
                line,
                col: 1,
                len: 72,
                text: format!("       {text}"),
            }])
        };
        match cmd {
            "SET" if up.contains("SOURCEFORMAT") && !up.contains("VARIABLE") && rest.len() <= 2 => {
                let f = if up.contains("FREE") { "FREE" } else { "FIXED" };
                let new = format!(">>SOURCE FORMAT IS {f}");
                s.on(
                    "set-directive",
                    line,
                    col,
                    len,
                    "$SET SOURCEFORMAT is Micro Focus's".into(),
                    new.clone(),
                    Fix::Safe,
                    put(&new),
                );
            }
            "SET" => {
                let about: Vec<String> = up[4..]
                    .split_whitespace()
                    .map(|w| w.split(['"', '(', '\'']).next().unwrap_or(w))
                    .filter_map(|w| {
                        DIRECTIVES
                            .iter()
                            .find(|(n, _)| *n == w)
                            .map(|(n, t)| format!("{n}: {t}"))
                    })
                    .collect();
                let advice = if up.contains("VARIABLE") {
                    "Variable format has no standard name. Text past column 72 has to move, or the file become free format".to_string()
                } else if about.is_empty() {
                    "Comment it out, and find the option of the new compiler".to_string()
                } else {
                    about.join(". ")
                };
                let edits = (!up.contains("SOURCEFORMAT")).then(|| vec![Edit::Comment { line }]);
                s.on(
                    "set-directive",
                    line,
                    col,
                    len,
                    format!("{} is a Micro Focus directive", d.text.trim()),
                    advice,
                    Fix::Review,
                    edits,
                );
            }
            "IF" | "ELSE" | "END" | "ELIF" | "ELSEIF" => {
                let mut edits = Vec::new();
                let new = match cmd {
                    "ELSE" => ">>ELSE".to_string(),
                    "END" => ">>END-IF".to_string(),
                    _ => {
                        let word = if cmd == "IF" { ">>IF" } else { ">>ELIF" };
                        let name = rest.first().copied().unwrap_or("");
                        let cond = match rest.get(1).copied() {
                            Some("DEFINED") => format!("{name} IS DEFINED"),
                            _ => rest.join(" "),
                        };
                        // the condition can test a level 78, which >>IF can't see
                        if let Some(v) = constant(p, name).filter(|_| !defined.contains(&name.to_string())) {
                            defined.push(name.to_string());
                            edits.push(Edit::Insert {
                                line,
                                text: format!("       >>DEFINE {name} AS {v}"),
                            });
                        }
                        format!("{word} {cond}")
                    }
                };
                edits.extend(put(&new).unwrap_or_default());
                s.on(
                    "set-if",
                    line,
                    col,
                    len,
                    format!("${cmd} is Micro Focus conditional compilation"),
                    new,
                    Fix::Review,
                    Some(edits),
                );
            }
            _ => s.on(
                "set-directive",
                line,
                col,
                len,
                format!("{} is a Micro Focus directive", d.text.trim()),
                "Comment it out",
                Fix::Review,
                Some(vec![Edit::Comment { line }]),
            ),
        }
    }
}

/// The literal value of level 78 `name`.
fn constant(p: &Program, name: &str) -> Option<String> {
    let e = p
        .entries
        .iter()
        .find(|e| e.level == 78 && e.name.is_some_and(|n| p.toks[n].up == name))?;
    let v = e.last - 1;
    let one = p.word(v - 1, "VALUE") || p.word(v - 1, "IS");
    (one && matches!(p.kind(v), Some(TokKind::Number | TokKind::Literal))).then(|| p.toks[v].text.clone())
}

fn level_78(s: &mut Sink, k: usize) {
    let p = s.p;
    let e = &p.entries[k];
    let Some(n) = e.name.filter(|_| e.level == 78) else {
        return;
    };
    let name = &p.toks[n].text;
    let Some(v) = (n + 1..e.last).find(|&i| p.any_word(i, &["VALUE", "VALUES"])) else {
        return;
    };
    let from = if p.word(v + 1, "IS") { v + 2 } else { v + 1 };
    if from >= e.last {
        return;
    }
    let value = p.text(from, e.last);
    let msg = format!("{name} is a level 78 constant");
    let new = format!("01 {name} CONSTANT AS {value}.");
    let toks = &p.toks[from..e.last];
    if toks.iter().any(|t| matches!(t.up.as_str(), "NEXT" | "START")) {
        return s.advise(
            "level-78",
            e.first,
            e.last,
            msg,
            "NEXT and START OF give an address in the record. Work out the number and write 01 name CONSTANT AS number",
        );
    }
    // Micro Focus works from left to right, the standard by precedence
    let ops: Vec<&str> = toks
        .iter()
        .filter(|t| t.kind == TokKind::Op)
        .map(|t| t.text.as_str())
        .collect();
    let fix = if ops.len() > 1 || ops.contains(&"&") {
        Fix::Review
    } else {
        Fix::Safe
    };

    // inside a record?
    let next = p.entries[k + 1..].iter().find(|x| x.level != 78);
    let inside = next.is_some_and(|x| x.section == e.section && (matches!(x.level, 2..=49 | 66 | 88)));
    let after_fd = p.entries[..k]
        .iter()
        .rev()
        .find(|x| x.level != 78)
        .is_some_and(|x| x.level == 0 && x.section == Section::File && e.section == Section::File);
    if !inside && !after_fd {
        let edits = p.replace(e.first, e.first + 1, "01").and_then(|mut a| {
            a.extend(p.replace(v, from, "CONSTANT AS")?);
            Some(a)
        });
        return s.at("level-78", e.first, e.last, msg, new, fix, edits);
    }
    // move it in front of the record, if its value doesn't look at the record
    let simple = toks
        .iter()
        .all(|t| matches!(t.kind, TokKind::Number | TokKind::Literal | TokKind::Op));
    let top = p.entries[..k].iter().rev().find(|x| matches!(x.level, 1 | 77));
    let line = p.toks[e.first].pos.line;
    let alone = p.toks[e.last].pos.line == line
        && p.prev(e.first).is_none_or(|t| t.pos.line < line)
        && p.tok(e.last + 1).is_none_or(|t| t.pos.line > line);
    let edits = match top {
        Some(t) if simple && alone && !after_fd && t.section == e.section => {
            let at = p.toks[t.first].pos;
            p.prev(t.first).is_none_or(|x| x.pos.line < at.line).then(|| {
                vec![
                    Edit::Insert {
                        line: at.line as usize,
                        text: format!("{}{new}", " ".repeat(at.col as usize - 1)),
                    },
                    Edit::Delete { line: line as usize },
                ]
            })
        }
        _ => None,
    };
    s.at(
        "level-78",
        e.first,
        e.last,
        format!("{msg}, inside a record"),
        format!("{new} in front of the record"),
        fix,
        edits,
    );
}

fn comp_x(s: &mut Sink, k: usize) {
    let p = s.p;
    let e = &p.entries[k];
    let Some(u) = (e.first..e.last).find(|&i| p.any_word(i, &["COMP-X", "COMPUTATIONAL-X"])) else {
        return;
    };
    let msg = "COMP-X is Micro Focus's unsigned binary".to_string();
    let pic = (e.first..e.last).find(|&i| p.kind(i) == Some(TokKind::Pic));
    let kind = pic.and_then(|i| {
        let (c, n, simple) = picture(&p.toks[i].up)?;
        let bytes = if c == 'X' { n } else { (n * 332_193).div_ceil(800_000) };
        if !simple {
            return None;
        }
        match bytes {
            1 => Some("BINARY-CHAR"),
            2 => Some("BINARY-SHORT"),
            3 | 4 if c == '9' || n == 4 => Some("BINARY-LONG"),
            5..=8 if c == '9' || n == 8 => Some("BINARY-DOUBLE"),
            _ => None,
        }
    });
    let Some(kind) = kind else {
        return s.advise(
            "comp-x",
            u,
            u + 1,
            msg,
            "No standard type has this size. Read the bytes with FUNCTION ORD, or widen the item",
        );
    };
    let name = e.name.map(|n| p.toks[n].up.clone()).unwrap_or_default();
    let item = p.item(&name);
    let alone = matches!(e.level, 1 | 77)
        && matches!(e.section, Section::Working | Section::Local)
        && !(e.first..e.last).any(|i| p.any_word(i, &["REDEFINES", "EXTERNAL"]))
        && !item.is_some_and(|i| i.redefined || i.group)
        && !p.passed.contains(&name);
    if !alone {
        return s.advise("comp-x", u, u + 1, msg, format!("{kind} UNSIGNED holds the same numbers, in the machine's byte order. This item shares its bytes with a record or another program, so check who else reads them first"));
    }
    s.at(
        "comp-x",
        u,
        u + 1,
        msg,
        format!("{kind} UNSIGNED"),
        Fix::Review,
        binary(p, e.first, e.last, u, &format!("{kind} UNSIGNED")),
    );
}

/// Edits that drop the PICTURE of entry `first..last` and give it usage `new`
/// at `u`. A hex VALUE becomes a number; any other text VALUE stops it.
pub fn binary(p: &Program, first: usize, last: usize, u: usize, new: &str) -> Option<Vec<Edit>> {
    let pic = (first..last).find(|&i| p.kind(i) == Some(TokKind::Pic))?;
    let start = (first..pic).rev().find(|&i| p.any_word(i, &["PIC", "PICTURE"]))?;
    let mut edits = p.replace(start, pic + 1, "")?;
    edits.extend(p.replace(u, u + 1, new)?);
    if let Some(v) = (first..last).find(|&i| p.word(i, "VALUE")) {
        let v = if p.word(v + 1, "IS") { v + 2 } else { v + 1 };
        if p.kind(v) == Some(TokKind::Literal) {
            let t = &p.toks[v];
            let n = (t.up == "X")
                .then(|| u64::from_str_radix(&t.value, 16).ok())
                .flatten()?;
            edits.extend(p.replace(v, v + 1, &n.to_string())?);
        }
    }
    Some(edits)
}

/// `X(4)` is ('X', 4, true); the last says there is nothing but that symbol
/// (and a sign).
pub fn picture(pic: &str) -> Option<(char, usize, bool)> {
    let body = pic.strip_prefix('S').unwrap_or(pic);
    let c = body.chars().next()?;
    let mut n = 0;
    let mut cs = body.chars().peekable();
    while let Some(x) = cs.next() {
        if x != c {
            return Some((c, n, false));
        }
        if cs.peek() == Some(&'(') {
            cs.next();
            let d: String = cs.by_ref().take_while(|x| *x != ')').collect();
            n += d.parse::<usize>().ok()?;
        } else {
            n += 1;
        }
    }
    Some((c, n, matches!(c, 'X' | '9')))
}

fn assign(s: &mut Sink, i: usize) {
    let p = s.p;
    let k = if p.word(i + 1, "TO") { i + 2 } else { i + 1 };
    let Some(target) = p
        .tok(k + 1)
        .filter(|t| matches!(t.kind, TokKind::Word | TokKind::Literal))
    else {
        return;
    };
    if p.word(k, "DYNAMIC") {
        let (new, sure) = if target.kind == TokKind::Literal {
            (format!("TO {}", target.text), true)
        } else {
            (format!("USING {}", target.text), p.item(&target.up).is_some())
        };
        let msg = format!("ASSIGN TO DYNAMIC {} is Micro Focus's", target.text);
        let hint = if sure {
            format!("ASSIGN {new}")
        } else {
            format!("ASSIGN {new}, with {} declared PIC X in WORKING-STORAGE", target.text)
        };
        s.at(
            "assign-dynamic",
            i,
            k + 2,
            msg,
            hint,
            Fix::Safe,
            p.replace(i + 1, k + 2, &new).filter(|_| sure),
        );
    } else if p.word(k, "EXTERNAL") && target.kind == TokKind::Word {
        let new = format!("TO \"{}\"", target.up);
        s.at(
            "assign-external",
            i,
            k + 2,
            "ASSIGN TO EXTERNAL isn't in the standard".into(),
            format!("ASSIGN {new}"),
            Fix::Review,
            p.replace(i + 1, k + 2, &new),
        );
    }
}

fn stop_run(s: &mut Sink, i: usize) {
    let p = s.p;
    let k = if p.any_word(i + 2, &["GIVING", "RETURNING"]) {
        i + 3
    } else {
        i + 2
    };
    let Some(t) = p.tok(k) else { return };
    let value = match t.kind {
        TokKind::Number => true,
        // STOP RUN followed by a word is the next statement, unless it said GIVING
        TokKind::Word => k == i + 3,
        _ => false,
    };
    let Some(end) = p.operand(k).filter(|_| value) else {
        return;
    };
    let v = p.text(k, end);
    let zero = t.kind == TokKind::Number && t.text.bytes().all(|b| b == b'0' || b == b'+');
    let new = format!("STOP RUN WITH {} STATUS {v}", if zero { "NORMAL" } else { "ERROR" });
    s.at(
        "stop-run-value",
        i,
        end,
        format!("{} is an extension", p.text(i, end)),
        new.clone(),
        Fix::Safe,
        p.replace(i, end, &new),
    );
}

fn goback(s: &mut Sink, i: usize, k: usize) {
    let p = s.p;
    if !p.any_word(k, &["GIVING", "RETURNING"]) {
        return;
    }
    let Some(end) = p.operand(k + 1) else { return };
    let v = p.text(k + 1, end);
    let what = p.text(i, k).to_uppercase();
    if v.to_uppercase().starts_with("ADDRESS") {
        return s.advise(
            "goback-value",
            i,
            end,
            format!("{what} with a value is an extension"),
            "Pass a POINTER item in USING and SET it",
        );
    }
    let new = format!("MOVE {v} TO RETURN-CODE\n{what}");
    s.at(
        "goback-value",
        i,
        end,
        format!("{what} with a value is an extension"),
        new.clone(),
        Fix::Safe,
        p.replace(i, end, &new),
    );
}

/// (name, what does the same)
const ROUTINES: &[(&str, &str)] = &[
    ("CBL_ALLOC_MEM", "ALLOCATE n CHARACTERS RETURNING pointer (COBOL 2002)"),
    ("CBL_FREE_MEM", "FREE pointer (COBOL 2002)"),
    (
        "CBL_AND",
        "A table of bits, or a small C function. COBOL 2023 has B-AND; GnuCOBOL 3.2 takes it and gcobol 16 doesn't",
    ),
    (
        "CBL_OR",
        "A table of bits, or a small C function. COBOL 2023 has B-OR; GnuCOBOL 3.2 takes it and gcobol 16 doesn't",
    ),
    (
        "CBL_XOR",
        "A table of bits, or a small C function. COBOL 2023 has B-XOR; GnuCOBOL 3.2 takes it and gcobol 16 doesn't",
    ),
    (
        "CBL_NOT",
        "A table of bits, or a small C function. COBOL 2023 has B-NOT; GnuCOBOL 3.2 takes it and gcobol 16 doesn't",
    ),
    (
        "CBL_CHECK_FILE_EXIST",
        "OPEN INPUT the file and test FILE STATUS for \"35\"",
    ),
    (
        "CBL_DELETE_FILE",
        "SELECT the file and DELETE FILE file-name (COBOL 2023; GnuCOBOL and gcobol take it)",
    ),
    ("CBL_COPY_FILE", "Read one file and write the other"),
    (
        "CBL_RENAME_FILE",
        "CALL \"rename\" from the C library, with names that end in X\"00\"",
    ),
    (
        "CBL_CHANGE_DIR",
        "CALL \"chdir\" from the C library, with a name that ends in X\"00\"",
    ),
    (
        "CBL_CREATE_DIR",
        "CALL \"mkdir\" from the C library, with a name that ends in X\"00\"",
    ),
    (
        "CBL_DELETE_DIR",
        "CALL \"rmdir\" from the C library, with a name that ends in X\"00\"",
    ),
    (
        "CBL_OPEN_FILE",
        "A SEQUENTIAL file with one-byte records, or fopen and fread from the C library",
    ),
    (
        "CBL_READ_FILE",
        "A SEQUENTIAL file with one-byte records, or fopen and fread from the C library",
    ),
    (
        "CBL_WRITE_FILE",
        "A SEQUENTIAL file with one-byte records, or fopen and fwrite from the C library",
    ),
    ("CBL_CLOSE_FILE", "CLOSE, once the file is a COBOL file"),
    ("CBL_CREATE_FILE", "OPEN OUTPUT, once the file is a COBOL file"),
    ("CBL_CLEAR_SCR", "A SCREEN SECTION item with BLANK SCREEN"),
    (
        "CBL_EXIT_PROC",
        "Do the cleanup in one paragraph and PERFORM it before every STOP RUN",
    ),
    ("CBL_ERROR_PROC", "USE AFTER EXCEPTION declaratives (COBOL 2002)"),
    ("CBL_GET_PROGRAM_INFO", "Pass the program's name along as data"),
    (
        "CBL_THREAD_SLEEP",
        "CONTINUE AFTER n SECONDS (COBOL 2023; GnuCOBOL and gcobol take it). This routine counts in milliseconds",
    ),
    (
        "CBL_EXEC_RUN_UNIT",
        "CALL \"SYSTEM\" USING command; GnuCOBOL has it and gcobol finds the C library's",
    ),
    (
        "C$SLEEP",
        "CONTINUE AFTER n SECONDS (COBOL 2023; GnuCOBOL and gcobol take it)",
    ),
    ("CBL_TOUPPER", "MOVE FUNCTION UPPER-CASE(item) TO item"),
    ("CBL_TOLOWER", "MOVE FUNCTION LOWER-CASE(item) TO item"),
];

fn call(s: &mut Sink, i: usize) {
    let p = s.p;
    // the statement ends at the next period, END-CALL or statement verb; GIVING comes after USING's operands
    if let Some(end) = call_args(p, i) {
        if p.word(end, "GIVING") {
            s.at(
                "call-giving",
                end,
                end + 1,
                "CALL ... GIVING is an extension".into(),
                "RETURNING",
                Fix::Safe,
                p.replace(end, end + 1, "RETURNING"),
            );
        }
    }
    let Some(t) = p.tok(i + 1).filter(|t| t.kind == TokKind::Literal) else {
        return;
    };
    let name = t.value.to_uppercase();
    if t.up == "X" {
        let what = match name.as_str() {
            "91" => "X\"91\" is Micro Focus's set of system functions",
            "E5" => "X\"E5\" rings the bell; GnuCOBOL has it",
            "F4" | "F5" => "X\"F4\" and X\"F5\" pack and unpack bits; GnuCOBOL has them",
            _ => "a CALL to a byte number runs a Micro Focus runtime routine",
        };
        return s.advise(
            "cbl-routine",
            i,
            i + 2,
            what.into(),
            "Find what the call is for in the Micro Focus library routine reference, and do that in COBOL",
        );
    }
    let known = ROUTINES.iter().find(|(n, _)| *n == name).map(|(_, a)| *a);
    if known.is_none() && !name.starts_with("CBL_") && !name.starts_with("PC_") {
        return;
    }
    let msg = format!("{} is a Micro Focus library routine", t.value);
    // CALL "CBL_TOUPPER" USING item BY VALUE length
    if let (Some(f), true) = (
        match name.as_str() {
            "CBL_TOUPPER" => Some("UPPER-CASE"),
            "CBL_TOLOWER" => Some("LOWER-CASE"),
            _ => None,
        },
        p.word(i + 2, "USING") && p.kind(i + 3) == Some(TokKind::Word),
    ) {
        let a = if p.word(i + 3, "BY") && p.word(i + 4, "REFERENCE") {
            i + 5
        } else {
            i + 3
        };
        let parts = p.operand(a).and_then(|b| {
            let n = if p.word(b, "BY") && p.word(b + 1, "VALUE") {
                b + 2
            } else {
                return None;
            };
            let e = p.operand(n)?;
            let done = !p.any_word(e, &["RETURNING", "GIVING", "SIZE", "ON", "NOT", "BY"]);
            (done && p.kind(b - 1) == Some(TokKind::Word)).then_some((b, n, e))
        });
        if let Some((b, n, e)) = parts {
            let end = if p.word(e, "END-CALL") { e + 1 } else { e };
            let item = format!("{}(1:{})", p.text(a, b), p.text(n, e));
            let new = format!("MOVE FUNCTION {f}({item}) TO {item}");
            return s.at(
                "cbl-routine",
                i,
                end,
                msg,
                new.clone(),
                Fix::Safe,
                p.replace(i, end, &new),
            );
        }
    }
    if name == "C$SLEEP" && p.word(i + 2, "USING") {
        if let Some(e) = p.operand(i + 3) {
            let end = if p.word(e, "END-CALL") { e + 1 } else { e };
            let new = format!("CONTINUE AFTER {} SECONDS", p.text(i + 3, e));
            return s.at(
                "cbl-routine",
                i,
                end,
                msg,
                new.clone(),
                Fix::Safe,
                p.replace(i, end, &new),
            );
        }
    }
    let advice = known
        .unwrap_or("Nothing standard does this. Put it behind a program of your own, so there is one place to change");
    s.advise("cbl-routine", i, i + 2, msg, advice);
}

/// Words that start a statement (or end one), so aren't CALL arguments.
const VERBS: &[&str] = &[
    "ACCEPT",
    "ADD",
    "ALLOCATE",
    "ALTER",
    "CALL",
    "CANCEL",
    "CLOSE",
    "COMPUTE",
    "CONTINUE",
    "DELETE",
    "DISPLAY",
    "DIVIDE",
    "ELSE",
    "ENTRY",
    "EVALUATE",
    "EXAMINE",
    "EXEC",
    "EXHIBIT",
    "EXIT",
    "FREE",
    "GENERATE",
    "GO",
    "GOBACK",
    "IF",
    "INITIALIZE",
    "INITIATE",
    "INSPECT",
    "INVOKE",
    "JSON",
    "MERGE",
    "MOVE",
    "MULTIPLY",
    "NEXT",
    "NOTE",
    "OPEN",
    "OTHERWISE",
    "PERFORM",
    "RAISE",
    "READ",
    "READY",
    "RELEASE",
    "RESET",
    "RESUME",
    "RETURN",
    "REWRITE",
    "SEARCH",
    "SERVICE",
    "SET",
    "SORT",
    "START",
    "STOP",
    "STRING",
    "SUBTRACT",
    "SUPPRESS",
    "TERMINATE",
    "TRANSFORM",
    "UNLOCK",
    "UNSTRING",
    "USE",
    "VALIDATE",
    "WHEN",
    "WRITE",
    "XML",
    "COPY",
    "REPLACE",
];

/// The index after a CALL's program name and USING operands.
pub fn call_args(p: &Program, i: usize) -> Option<usize> {
    let mut k = p.operand(i + 1)?;
    if !p.word(k, "USING") {
        return Some(k);
    }
    k += 1;
    loop {
        if p.any_word(
            k,
            &["GIVING", "RETURNING", "ON", "NOT", "END-CALL", "EXCEPTION", "OVERFLOW"],
        ) {
            return Some(k);
        }
        if p.any_word(k, VERBS)
            || p.tok(k)
                .is_some_and(|t| t.up.starts_with("END-") && !p.declared.contains(&t.up))
        {
            return Some(k);
        }
        if p.any_word(k, &["BY", "REFERENCE", "CONTENT", "VALUE", "OMITTED"]) {
            k += 1;
            continue;
        }
        if p.any_word(k, &["LENGTH", "ADDRESS"]) && p.word(k + 1, "OF") {
            k += 2;
        }
        match p.operand(k) {
            Some(n) if n > k => k = n,
            _ => return Some(k),
        }
    }
}

/// DISPLAY ... AT nnnn, ACCEPT ... AT nnnn, and LINE/COL.
fn display_at(s: &mut Sink, i: usize) {
    let p = s.p;
    let pos = match p.tok(i + 1) {
        Some(t) if t.kind == TokKind::Number || t.is_word("LINE") => t,
        // AT END, AT EOP
        Some(t) if t.kind == TokKind::Word && p.item(&t.up).is_some() => t,
        _ => return,
    };
    let from = (0..i)
        .rev()
        .take(60)
        .take_while(|&k| !p.is_period(k))
        .find(|&k| p.any_word(k, &["DISPLAY", "ACCEPT", "READ", "SEARCH", "WRITE", "RETURN"]));
    let Some(v) = from.filter(|&k| p.any_word(k, &["DISPLAY", "ACCEPT"])) else {
        return;
    };
    let hint = match (pos.kind, pos.text.len()) {
        (TokKind::Number, 4) => format!(
            "LINE {} COLUMN {} on an item in the SCREEN SECTION",
            pos.text[..2].trim_start_matches('0'),
            pos.text[2..].trim_start_matches('0')
        ),
        _ => "An item in the SCREEN SECTION with LINE and COLUMN".into(),
    };
    s.advise(
        "display-at",
        v,
        i + 2,
        format!("{} at a screen position needs Micro Focus or GnuCOBOL", p.toks[v].up),
        hint,
    );
}
