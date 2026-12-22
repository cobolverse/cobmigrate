//! IBM rules: z/OS, and the OS/VS COBOL that z/OS shops still keep.

use crate::edit::Edit;
use crate::program::{Card, Div};
use crate::{Fix, Sink};
use cobfront::lexer::TokKind;

/// Words that can stand alone in a sentence, so aren't paragraph names.
pub const ONE_WORD_STATEMENTS: &[&str] = &[
    "EJECT",
    "SKIP1",
    "SKIP2",
    "SKIP3",
    "CONTINUE",
    "EXIT",
    "GOBACK",
    "NOTE",
    "DECLARATIVES",
    "FD",
    "SD",
    "END-IF",
    "END-PERFORM",
    "END-EVALUATE",
    "END-READ",
    "END-WRITE",
    "END-CALL",
    "END-STRING",
    "END-UNSTRING",
    "END-SEARCH",
    "END-COMPUTE",
    "END-ADD",
    "END-SUBTRACT",
    "END-MULTIPLY",
    "END-DIVIDE",
    "END-RETURN",
    "END-REWRITE",
    "END-DELETE",
    "END-START",
    "END-ACCEPT",
    "END-DISPLAY",
    "FILE-CONTROL",
    "I-O-CONTROL",
    "SPECIAL-NAMES",
    "REPOSITORY",
    "SOURCE-COMPUTER",
    "OBJECT-COMPUTER",
    "PROGRAM-ID",
    "AUTHOR",
    "INSTALLATION",
    "DATE-WRITTEN",
    "DATE-COMPILED",
    "SECURITY",
    "REMARKS",
];

pub fn check(s: &mut Sink) {
    cards(s);
    let p = s.p;
    for i in 0..p.toks.len() {
        match p.toks[i].kind {
            TokKind::Exec => exec(s, i),
            TokKind::Literal => literal(s, i),
            TokKind::Word => words(s, i),
            TokKind::Pic if p.toks[i].up.contains('G') && !p.toks[i].up.contains(['X', '9']) => dbcs(s, i),
            _ => {}
        }
    }
}

fn cards(s: &mut Sink) {
    for c in &s.p.cards {
        match c {
            Card::Options(line, opts) => {
                let text = &s.p.lines[*line - 1];
                let col = text.len() - text.trim_start().len() + 1;
                s.on(
                    "cbl-options",
                    *line,
                    col,
                    text.trim().chars().count(),
                    "This card sets options for IBM's compiler".into(),
                    options(opts),
                    Fix::Review,
                    Some(vec![Edit::Comment { line: *line }]),
                );
            }
            Card::Include(line, cmd, name) => {
                let text = &s.p.lines[*line - 1];
                let col = text.len() - text.trim_start().len() + 1;
                let who = if *cmd == "-INC" { "Librarian" } else { "Panvalet" };
                let new = format!("COPY {name}.");
                let edit = Edit::Line {
                    line: *line,
                    text: format!("           {new}"),
                };
                s.on(
                    "library-include",
                    *line,
                    col,
                    text.trim().chars().count(),
                    format!("{cmd} is a {who} command"),
                    new.clone(),
                    Fix::Safe,
                    Some(vec![edit]),
                );
            }
        }
    }
}

const OPTIONS: &[(&str, &str)] = &[
    (
        "ARITH(EXTEND)",
        "ARITH(EXTEND): 31-digit numbers, which GnuCOBOL and gcobol always have",
    ),
    ("CICS", "CICS: the program has EXEC CICS in it"),
    (
        "NUMPROC",
        "NUMPROC: how signs are checked. Clean the data, or test IF NUMERIC",
    ),
    ("SQL", "SQL: the Db2 coprocessor; use a precompiler"),
    (
        "TRUNC(BIN)",
        "TRUNC(BIN): binary items keep all their bits. cobc -fno-trunc, or COMP-5",
    ),
    (
        "TRUNC(OPT)",
        "TRUNC(OPT): results past the PICTURE are undefined. Check with the default",
    ),
    ("CODEPAGE", "CODEPAGE: the EBCDIC page to convert the data from"),
    (
        "DYNAM",
        "DYNAM: CALL \"literal\" loads at run time, which GnuCOBOL does anyway",
    ),
    ("SSRANGE", "SSRANGE: subscript checks. cobc -debug"),
];

fn options(opts: &str) -> String {
    let up = opts.to_uppercase();
    let known: Vec<&str> = OPTIONS
        .iter()
        .filter(|(o, _)| up.contains(o))
        .map(|(_, t)| *t)
        .collect();
    if known.is_empty() {
        "Comment it out and set the options where the compiler is run".into()
    } else {
        known.join(". ")
    }
}

fn exec(s: &mut Sink, i: usize) {
    let t = &s.p.toks[i];
    let first = t.value.split([' ', '(']).next().unwrap_or("").to_uppercase();
    let (id, advice) = match t.up.as_str() {
        "CICS" => ("exec-cics", cics(&first)),
        "DLI" => ("exec-dli", "Move the database calls behind a CALLed program"),
        "SQL" | "SQLIMS" => (
            "exec-sql",
            if first == "INCLUDE" {
                "COPY, or let the precompiler handle it"
            } else {
                "Run a precompiler: GixSQL and esqlOC write CALLs for GnuCOBOL"
            },
        ),
        _ => ("exec-other", "Put what it does behind a CALLed program"),
    };
    let what = if first.is_empty() {
        t.up.clone()
    } else {
        format!("{} {first}", t.up)
    };
    s.advise(id, i, i + 1, format!("EXEC {what} needs a preprocessor"), advice);
}

fn cics(cmd: &str) -> &'static str {
    match cmd {
        "LINK" => "CALL the program USING its COMMAREA",
        "XCTL" => "CALL the program and then GOBACK",
        "RETURN" => "GOBACK; what TRANSID and COMMAREA kept has to be kept somewhere else",
        "READ" | "WRITE" | "REWRITE" | "DELETE" | "STARTBR" | "READNEXT" | "READPREV" | "ENDBR" => {
            "An INDEXED file with START, READ, WRITE and FILE STATUS"
        }
        "ASKTIME" | "FORMATTIME" => "FUNCTION CURRENT-DATE",
        "GETMAIN" => "ALLOCATE",
        "FREEMAIN" => "FREE",
        "ABEND" => "STOP RUN WITH ERROR STATUS, after a DISPLAY that says why",
        "SEND" | "RECEIVE" => "Screen handling: move it out, so the logic runs without a terminal",
        "HANDLE" => "Test the result after each operation",
        "SYNCPOINT" => "COMMIT or ROLLBACK in whatever holds the data now",
        _ => "Move it to a thin program, and CALL the logic from there",
    }
}

fn literal(s: &mut Sink, i: usize) {
    let p = s.p;
    let t = &p.toks[i];
    if t.up == "G" {
        return s.at(
            "dbcs",
            i,
            i + 1,
            "G\"...\" is a double-byte literal".into(),
            format!("N{}", &t.text[1..]),
            Fix::Review,
            p.replace(i, i + 1, &format!("N{}", &t.text[1..])),
        );
    }
    if t.up != "X" || t.value.is_empty() || !t.value.len().is_multiple_of(2) {
        return;
    }
    let bytes: Vec<String> = t
        .value
        .as_bytes()
        .chunks(2)
        .map(|c| String::from_utf8_lossy(c).to_uppercase())
        .collect();
    let (msg, new) = if bytes.iter().all(|b| b == "40") {
        (
            "is spaces in EBCDIC and @ in ASCII",
            if bytes.len() == 1 {
                "SPACE".to_string()
            } else {
                format!("\"{}\"", " ".repeat(bytes.len()))
            },
        )
    } else if bytes
        .iter()
        .all(|b| b.starts_with('F') && b.as_bytes()[1].is_ascii_digit())
    {
        let d: String = bytes.iter().map(|b| &b[1..]).collect();
        ("is digits only in EBCDIC", format!("\"{d}\""))
    } else {
        return;
    };
    // part of a VALUE range or an INSPECT table: SPACE wouldn't fit with &
    let edits = p.replace(i, i + 1, &new);
    s.at(
        "ebcdic-literal",
        i,
        i + 1,
        format!("{} {msg}", t.text),
        new,
        Fix::Review,
        edits,
    );
}

fn dbcs(s: &mut Sink, i: usize) {
    let p = s.p;
    let Some(e) = p.entry_at(i) else { return };
    let new = p.toks[i].up.replace('G', "N");
    let mut edits = p.replace(i, i + 1, &new);
    let mut usage = false;
    for u in e.first..e.last {
        if p.word(u, "DISPLAY-1") {
            usage = true;
            edits = edits.and_then(|mut a| {
                a.extend(p.replace(u, u + 1, "NATIONAL")?);
                Some(a)
            });
        }
    }
    let hint = format!(
        "PIC {new} USAGE NATIONAL. The bytes become UTF-16, so files and copybooks shared with z/OS need converting"
    );
    s.at(
        "dbcs",
        i,
        i + 1,
        "PIC G is double-byte EBCDIC".into(),
        hint,
        Fix::Review,
        edits.filter(|_| usage),
    );
}

/// Takes in one operand list: identifiers and literals up to the next word that isn't one.
fn verb(p: &crate::program::Program, i: usize) -> bool {
    p.in_proc(i) && p.prev(i).is_none_or(|t| t.kind != TokKind::Op && !t.is_word("TO"))
}

fn words(s: &mut Sink, i: usize) {
    let p = s.p;
    let w = p.toks[i].up.as_str();
    if p.declared.contains(w) {
        return;
    }
    match w {
        "EJECT" | "SKIP1" | "SKIP2" | "SKIP3" => {
            let end = if p.is_period(i + 1) { i + 2 } else { i + 1 };
            let Some(edits) = p.comment_out(i, end) else {
                return; // not alone on its line, so not this
            };
            s.at(
                "listing-control",
                i,
                i + 1,
                format!("{w} only moves the paper of IBM's listing"),
                "Take it out",
                Fix::Safe,
                Some(edits),
            );
        }
        "TITLE" if p.kind(i + 1) == Some(TokKind::Literal) => {
            let end = if p.is_period(i + 2) { i + 3 } else { i + 2 };
            if let Some(edits) = p.comment_out(i, end) {
                s.at(
                    "listing-control",
                    i,
                    i + 2,
                    "TITLE sets the heading of IBM's listing".into(),
                    "Take it out",
                    Fix::Safe,
                    Some(edits),
                );
            }
        }
        "ASSIGN" if p.div[i] != Div::Proc => ddname(s, i),
        "APPLY" if p.word(i + 1, "WRITE-ONLY") && p.div[i] == Div::Env => {
            s.advise(
                "apply-write-only",
                i,
                i + 2,
                "APPLY WRITE-ONLY is z/OS buffering".into(),
                "Take the clause out",
            );
        }
        "EXAMINE" if verb(p, i) => examine(s, i),
        "TRANSFORM" if verb(p, i) => transform(s, i),
        "EXHIBIT" if verb(p, i) => exhibit(s, i),
        "OTHERWISE" if p.in_proc(i) => {
            s.at(
                "otherwise",
                i,
                i + 1,
                "OTHERWISE is OS/VS COBOL's ELSE".into(),
                "ELSE",
                Fix::Safe,
                p.replace(i, i + 1, "ELSE"),
            );
        }
        "NOTE" if p.in_proc(i) && i > 0 && p.is_period(i - 1) => {
            s.advise(
                "note-statement",
                i,
                i + 1,
                "NOTE makes the text after it a comment: the sentence, or the whole paragraph if it comes first".into(),
                "Put * in column 7 of those lines",
            );
        }
        "ON" if p.in_proc(i)
            && p.kind(i + 1) == Some(TokKind::Number)
            && p.prev(i)
                .is_none_or(|t| t.kind == TokKind::Period || t.is_word("ELSE") || t.is_word("THEN")) =>
        {
            let n = &p.toks[i + 1].text;
            s.advise(
                "on-count",
                i,
                i + 2,
                format!("ON {n} runs what follows on pass {n}"),
                format!("ADD 1 TO WS-PASSES, then IF WS-PASSES = {n} ... END-IF"),
            );
        }
        "READY" | "RESET" if p.word(i + 1, "TRACE") => {
            s.at(
                "trace",
                i,
                i + 2,
                format!("{w} TRACE is a debugging statement"),
                "CONTINUE",
                Fix::Safe,
                p.replace(i, i + 2, "CONTINUE"),
            );
        }
        "SERVICE" if p.any_word(i + 1, &["RELOAD", "LABEL"]) => {
            let end = if p.word(i + 1, "RELOAD") {
                p.operand(i + 2).unwrap_or(i + 2)
            } else {
                i + 2
            };
            let fix = if p.word(i + 1, "RELOAD") {
                Fix::Safe
            } else {
                Fix::Review
            };
            s.at(
                "service",
                i,
                end,
                format!("{} does nothing outside z/OS", p.text(i, i + 2)),
                "CONTINUE",
                fix,
                p.replace(i, end, "CONTINUE"),
            );
        }
        "TALLY" => tally(s, i),
        "CURRENT-DATE" | "TIME-OF-DAY" | "WHEN-COMPILED" | "SORT-RETURN" | "SORT-FILE-SIZE" | "SORT-CORE-SIZE"
        | "SORT-MODE-SIZE" | "SORT-MESSAGE" | "SORT-CONTROL" => register(s, i),
        "CALL" if p.in_proc(i) && p.kind(i + 1) == Some(TokKind::Literal) => le_call(s, i),
        "XML" | "JSON" if p.any_word(i + 1, &["PARSE", "GENERATE"]) && p.in_proc(i) => {
            if p.word(i, "XML") && p.word(i + 1, "PARSE") {
                s.advise(
                    "xml-parse",
                    i,
                    i + 2,
                    "XML PARSE calls a paragraph for each piece of the document".into(),
                    "CALL an XML library, or have the file converted before COBOL sees it",
                );
            } else {
                let std = if w == "JSON" {
                    ", or CALL \"STD-JSON\" from cobstd"
                } else {
                    ""
                };
                s.advise(
                    "json-xml-generate",
                    i,
                    i + 2,
                    format!("{w} {} is IBM's", p.toks[i + 1].up),
                    format!("Build or take apart the text with STRING and UNSTRING{std}"),
                );
            }
        }
        _ => {}
    }
}

/// Device words ASSIGN takes that aren't names.
const DEVICES: &[&str] = &[
    "DISK",
    "PRINTER",
    "KEYBOARD",
    "DISPLAY",
    "CARD-READER",
    "CARD-PUNCH",
    "TAPE",
    "RANDOM",
    "CASSETTE",
    "CONSOLE",
    "DYNAMIC",
    "EXTERNAL",
    "USING",
    "LINE",
    "PRINT",
    "INPUT",
    "OUTPUT",
    "INPUT-OUTPUT",
    "MAGNETIC-TAPE",
    "SORT-WORK",
    "SORT",
];

fn ddname(s: &mut Sink, i: usize) {
    let p = s.p;
    let k = if p.word(i + 1, "TO") { i + 2 } else { i + 1 };
    let Some(t) = p.tok(k).filter(|t| t.kind == TokKind::Word) else {
        return;
    };
    if DEVICES.contains(&t.up.as_str()) || p.item(&t.up).is_some() {
        return;
    }
    // [comment-][S-|AS-]name
    let dd = t.up.rsplit('-').next().unwrap_or(&t.up).to_string();
    let prefixed = t.up.contains("-S-") || t.up.contains("-AS-") || t.up.starts_with("S-") || t.up.starts_with("AS-");
    let name = if prefixed { dd } else { t.up.clone() };
    let new = format!("\"{name}\"");
    // with a copybook missing it may be a data item after all
    let sure = p.missing.is_empty() || prefixed;
    s.at(
        "assign-ddname",
        i,
        k + 1,
        format!("{} is a DD name from the JCL", t.text),
        format!("ASSIGN TO {new}"),
        Fix::Review,
        p.replace(k, k + 1, &new).filter(|_| sure),
    );
}

fn examine(s: &mut Sink, i: usize) {
    let p = s.p;
    let msg = "EXAMINE is OS/VS COBOL".to_string();
    let parsed = (|| {
        let id_end = p.operand(i + 1)?;
        let id = p.text(i + 1, id_end);
        let mut k = id_end;
        let tallying = p.word(k, "TALLYING");
        if !tallying && !p.word(k, "REPLACING") {
            return None;
        }
        k += 1;
        // ALL, LEADING, FIRST, UNTIL FIRST
        let how = if p.word(k, "UNTIL") && p.word(k + 1, "FIRST") {
            k += 2;
            "UNTIL"
        } else if p.any_word(k, &["ALL", "LEADING", "FIRST"]) {
            k += 1;
            p.toks[k - 1].up.as_str()
        } else {
            return None;
        };
        let what_end = p.operand(k)?;
        let what = p.text(k, what_end);
        k = what_end;
        let mut by = None;
        if tallying && p.word(k, "REPLACING") {
            k += 1;
        }
        if p.word(k, "BY") {
            let e = p.operand(k + 1)?;
            by = Some(p.text(k + 1, e));
            k = e;
        }
        if tallying == by.is_some() && !tallying {
            return None;
        }
        let mut out = String::new();
        if tallying {
            let phrase = match how {
                "UNTIL" => format!("\n    FOR CHARACTERS BEFORE INITIAL {what}"),
                "FIRST" => return None,
                _ => format!(" FOR {how} {what}"),
            };
            out = format!("MOVE ZERO TO TALLY\nINSPECT {id} TALLYING TALLY{phrase}");
        }
        if let Some(by) = by {
            let phrase = match how {
                "UNTIL" => format!("CHARACTERS BY {by} BEFORE INITIAL {what}"),
                _ => format!("{how} {what} BY {by}"),
            };
            if tallying {
                out.push('\n');
            }
            out.push_str(&format!("INSPECT {id} REPLACING {phrase}"));
        }
        Some((k, out))
    })();
    match parsed {
        Some((end, new)) => s.at("examine", i, end, msg, new.clone(), Fix::Safe, p.replace(i, end, &new)),
        None => s.advise("examine", i, i + 1, msg, "INSPECT ... TALLYING or REPLACING"),
    }
}

fn transform(s: &mut Sink, i: usize) {
    let p = s.p;
    let parsed = (|| {
        let e = p.operand(i + 1)?;
        let id = p.text(i + 1, e);
        let f = if p.word(e, "CHARACTERS") { e + 1 } else { e };
        if !p.word(f, "FROM") {
            return None;
        }
        let a = p.operand(f + 1)?;
        if !p.word(a, "TO") {
            return None;
        }
        let b = p.operand(a + 1)?;
        // CONVERTING wants both sides the same length; TRANSFORM takes one character for all
        let same = match (p.tok(f + 1), p.tok(a + 1)) {
            (Some(x), Some(y)) if x.kind == TokKind::Literal && y.kind == TokKind::Literal => {
                x.value.len() == y.value.len()
            }
            (Some(_), Some(y)) => y.kind == TokKind::Word && p.item(&y.up).is_none(),
            _ => false,
        };
        let new = format!("INSPECT {id} CONVERTING {} TO {}", p.text(f + 1, a), p.text(a + 1, b));
        Some((b, new, same))
    })();
    let msg = "TRANSFORM is OS/VS COBOL".to_string();
    match parsed {
        Some((end, new, same)) => {
            let hint = if same {
                new.clone()
            } else {
                format!("{new}. Both sides have to be the same length")
            };
            s.at(
                "transform",
                i,
                end,
                msg,
                hint,
                if same { Fix::Safe } else { Fix::Review },
                p.replace(i, end, &new),
            );
        }
        None => s.advise("transform", i, i + 1, msg, "INSPECT item CONVERTING from TO to"),
    }
}

fn exhibit(s: &mut Sink, i: usize) {
    let p = s.p;
    if p.word(i + 1, "CHANGED") {
        return s.advise(
            "exhibit",
            i,
            i + 2,
            "EXHIBIT CHANGED prints an item only when its value changed".into(),
            "Keep the last value in an item of its own, compare, and DISPLAY",
        );
    }
    let mut k = if p.word(i + 1, "NAMED") { i + 2 } else { i + 1 };
    let mut parts: Vec<String> = Vec::new();
    while let Some(t) = p.tok(k) {
        let data = t.kind == TokKind::Word && (p.item(&t.up).is_some() || !p.missing.is_empty() && k == i + 2);
        if !data && t.kind != TokKind::Literal {
            break;
        }
        let Some(e) = p.operand(k) else { break };
        let gap = if parts.is_empty() { "" } else { " " };
        if data {
            let name = p.text(k, e);
            // a quote in a subscripted name can't be put in a literal
            if name.contains(['"', '\'']) {
                break;
            }
            parts.push(format!("\"{gap}{name} = \" {name}"));
        } else {
            if !gap.is_empty() {
                parts.push("\" \"".into());
            }
            parts.push(t.text.clone());
        }
        k = e;
    }
    let msg = "EXHIBIT is an OS/VS COBOL debugging statement".to_string();
    if parts.is_empty() {
        return s.advise("exhibit", i, i + 1, msg, "DISPLAY \"NAME = \" NAME");
    }
    let new = format!("DISPLAY {}", parts.join(" "));
    s.at("exhibit", i, k, msg, new.clone(), Fix::Safe, p.replace(i, k, &new));
}

/// Every TALLY becomes WS-TALLY, declared in front of the first item. The
/// name itself can't stay: GnuCOBOL's register would clash with it.
fn tally(s: &mut Sink, i: usize) {
    let p = s.p;
    if !p.in_proc(i) || (0..i).any(|k| p.word(k, "TALLY")) {
        return; // one finding for all of them
    }
    let ws = (0..i).find(|&k| p.word(k, "WORKING-STORAGE") && p.word(k + 1, "SECTION") && p.is_period(k + 2));
    // EXAMINE ... TALLYING becomes an INSPECT that counts in TALLY: that goes first
    let waiting = (0..p.toks.len()).any(|k| p.keyword(k, "EXAMINE"));
    let edits = ws
        .filter(|_| p.programs <= 1 && !waiting && !p.declared.contains("WS-TALLY"))
        .and_then(|w| {
            let next = p.tok(w + 3).map_or(p.toks[w].pos.line + 1, |t| t.pos.line);
            if next == p.toks[w + 2].pos.line {
                return None;
            }
            let mut e = vec![Edit::Insert {
                line: p.toks[w + 2].pos.line as usize + 1,
                text: "       77 WS-TALLY PIC 9(5) VALUE ZERO.".into(),
            }];
            for k in (0..p.toks.len()).filter(|&k| p.word(k, "TALLY")) {
                e.extend(p.replace(k, k + 1, "WS-TALLY")?);
            }
            Some(e)
        });
    s.at(
        "tally",
        i,
        i + 1,
        "TALLY is a register IBM and GnuCOBOL provide".into(),
        "77 WS-TALLY PIC 9(5) VALUE ZERO, used in its place",
        Fix::Safe,
        edits,
    );
}

fn register(s: &mut Sink, i: usize) {
    let p = s.p;
    let w = p.toks[i].up.as_str();
    if p.word(i.wrapping_sub(1), "FUNCTION") || !p.in_proc(i) {
        return;
    }
    if p.all_intrinsic && matches!(w, "CURRENT-DATE" | "WHEN-COMPILED") {
        return;
    }
    let (msg, advice) = match w {
        "CURRENT-DATE" => (
            "CURRENT-DATE without FUNCTION is OS/VS COBOL's MM/DD/YY",
            "MOVE FUNCTION CURRENT-DATE(1:8) TO an item laid out YYYY MM DD, and build the old form from it",
        ),
        "TIME-OF-DAY" => (
            "TIME-OF-DAY is OS/VS COBOL's HHMMSS",
            "ACCEPT item FROM TIME gives HHMMSSss; the first six digits are the same",
        ),
        "WHEN-COMPILED" => (
            "WHEN-COMPILED without FUNCTION is IBM's MM/DD/YYhh.mm.ss",
            "FUNCTION WHEN-COMPILED gives YYYYMMDDhhmmss and more",
        ),
        "SORT-RETURN" => (
            "SORT-RETURN is IBM's sort result",
            "FILE STATUS on the files the SORT uses, or a flag the OUTPUT PROCEDURE sets",
        ),
        _ => (
            "this register tunes IBM's DFSORT",
            "Take it out: it doesn't change the result",
        ),
    };
    s.advise("special-register", i, i + 1, msg.into(), advice);
}

/// (prefix or name, what it is, what does the same)
const ZOS: &[(&str, &str, &str)] = &[
    ("CEEDAYS", "Language Environment: a date as a Lilian day", "FUNCTION INTEGER-OF-DATE. It counts from 1601, so day numbers differ by 6653 and differences between dates don't"),
    ("CEEDATE", "Language Environment: a Lilian day as text", "FUNCTION DATE-OF-INTEGER, and an edited item for the layout"),
    ("CEEDYWK", "Language Environment: the day of the week", "FUNCTION MOD(FUNCTION INTEGER-OF-DATE(yyyymmdd) 7), where 0 is Sunday"),
    ("CEELOCT", "Language Environment: the local time", "FUNCTION CURRENT-DATE"),
    ("CEEGMT", "Language Environment: the time in UTC", "FUNCTION CURRENT-DATE; characters 17 to 21 are the offset from UTC"),
    ("CEESECS", "Language Environment: a timestamp in seconds", "FUNCTION INTEGER-OF-DATE times 86400, plus the seconds of the day"),
    ("CEE3ABD", "Language Environment: an abend", "DISPLAY the reason and STOP RUN WITH ERROR STATUS n"),
    ("CEE3DMP", "Language Environment: a dump", "cobc -debug and a core dump, or DISPLAY what matters"),
    ("CEEGTST", "Language Environment: heap storage", "ALLOCATE"),
    ("CEEFRST", "Language Environment: heap storage", "FREE"),
    ("CEE", "Language Environment", "Look the service up: most dates, math and storage services have an intrinsic function or a statement"),
    ("ILBOABN0", "the OS/VS COBOL library: an abend", "DISPLAY the reason and STOP RUN WITH ERROR STATUS n"),
    ("ILBOWAT0", "the OS/VS COBOL library: a wait", "CONTINUE AFTER n SECONDS (COBOL 2023; GnuCOBOL and gcobol take it)"),
    ("ILBO", "the OS/VS COBOL library", "Look the routine up; most did what a statement does now"),
    ("IGZEDT4", "the COBOL library: the date with four-digit years", "FUNCTION CURRENT-DATE(1:8)"),
    ("IGZ", "the COBOL library", "Look the routine up; most did what a statement does now"),
    ("CBLTDLI", "IMS", "Move the database calls behind a CALLed program, and replace that program"),
    ("AIBTDLI", "IMS", "Move the database calls behind a CALLed program, and replace that program"),
    ("DSNTIAR", "Db2: the text of an SQL error", "The new database's error message, usually in SQLERRM"),
    ("DSN", "Db2", "The new database's own interface"),
    ("DFH", "CICS", "Move it to a thin program, and CALL the logic from there"),
    ("BPX", "z/OS UNIX", "The C library function of the same name"),
];

const MQ: &[&str] = &[
    "MQCONN", "MQCONNX", "MQOPEN", "MQGET", "MQPUT", "MQPUT1", "MQCLOSE", "MQDISC", "MQCMIT", "MQBACK", "MQINQ",
    "MQSET",
];

fn le_call(s: &mut Sink, i: usize) {
    let p = s.p;
    let name = p.toks[i + 1].value.to_uppercase();
    if MQ.contains(&name.as_str()) {
        return s.advise("le-call", i, i + 2, format!("{name} is IBM MQ"), "MQ's client library has the same calls on other systems; link with it, or use another queue behind a program of your own");
    }
    // a name of the site's own can start with these letters, but not with 8 or fewer capitals of IBM's
    if let Some((_, what, advice)) = ZOS.iter().find(|(z, _, _)| {
        if z.len() > 4 {
            name == *z
        } else {
            name.starts_with(z) && name.len() > z.len() && name.len() <= 8
        }
    }) {
        s.advise("le-call", i, i + 2, format!("{name} is part of {what}"), *advice);
    }
}
