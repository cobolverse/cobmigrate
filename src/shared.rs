//! What Micro Focus and IBM share and the standard doesn't have.

use crate::edit::Edit;
use crate::mf::{binary, call_args, picture};
use crate::program::Div;
use crate::{Fix, Sink};
use cobfront::lexer::TokKind;

pub fn check(s: &mut Sink) {
    let p = s.p;
    for i in 0..p.toks.len() {
        if p.kind(i) != Some(TokKind::Word) || p.declared.contains(&p.toks[i].up) {
            continue;
        }
        let w = p.toks[i].up.as_str();
        let data = matches!(p.div[i], Div::Data | Div::None);
        match w {
            "NOT" if p.tok(i + 1).is_some_and(|t| t.kind == TokKind::Op && !t.ws) => {
                let op = &p.toks[i + 1].text;
                s.at(
                    "operator-space",
                    i,
                    i + 2,
                    format!("NOT{op} needs a space"),
                    format!("NOT {op}"),
                    Fix::Safe,
                    p.replace(i, i + 2, &format!("{} {op}", p.toks[i].text)),
                );
            }
            "EXIT"
                if p.in_proc(i)
                    && !p.any_word(
                        i + 1,
                        &["PROGRAM", "PERFORM", "PARAGRAPH", "SECTION", "FUNCTION", "METHOD"],
                    )
                    && p.prev(i)
                        .is_some_and(|t| t.kind != TokKind::Period && !t.is_word("UNTIL")) =>
            {
                s.at(
                    "exit-alone",
                    i,
                    i + 1,
                    "EXIT does nothing here, and the standard wants it alone in its paragraph".into(),
                    "CONTINUE",
                    Fix::Safe,
                    p.replace(i, i + 1, "CONTINUE"),
                );
            }
            "CALL" if p.in_proc(i) => call_literal(s, i),
            "LENGTH" if p.word(i + 1, "OF") => length_of(s, i),
            "PROCEDURE-POINTER" | "FUNCTION-POINTER" if data => {
                s.advise(
                    "procedure-pointer",
                    i,
                    i + 1,
                    format!("{w} is an extension"),
                    "PROGRAM-POINTER, or keep the program's name in a PIC X item and CALL that",
                );
            }
            "REMARKS" | "AUTHOR" | "INSTALLATION" | "DATE-WRITTEN" | "DATE-COMPILED" | "SECURITY"
                if p.div[i] == Div::Id
                    && p.is_period(i + 1)
                    && p.prev(i)
                        .is_none_or(|t| matches!(t.kind, TokKind::Period | TokKind::CommentEntry)) =>
            {
                let end = if p.kind(i + 2) == Some(TokKind::CommentEntry) {
                    i + 3
                } else {
                    i + 2
                };
                let id = if w == "REMARKS" { "remarks" } else { "id-paragraphs" };
                s.at(
                    id,
                    i,
                    i + 1,
                    format!("The {w} paragraph is gone from the standard"),
                    "Comment lines",
                    Fix::Safe,
                    p.comment_out(i, end),
                );
            }
            "COMP-1" | "COMPUTATIONAL-1" | "COMP-2" | "COMPUTATIONAL-2" | "COMP-3" | "COMPUTATIONAL-3" | "COMP-4"
            | "COMPUTATIONAL-4"
                if data =>
            {
                let new = match w.as_bytes()[w.len() - 1] {
                    b'1' => "FLOAT-SHORT",
                    b'2' => "FLOAT-LONG",
                    b'3' => "PACKED-DECIMAL",
                    _ => "BINARY",
                };
                s.at(
                    "comp-n",
                    i,
                    i + 1,
                    format!("{w} isn't in the standard"),
                    new,
                    Fix::Safe,
                    p.replace(i, i + 1, new),
                );
            }
            "COMP-5" | "COMPUTATIONAL-5" if data => comp_5(s, i),
            "LABEL" | "DATA" | "RECORDING" if data => fd_clause(s, i),
            "RETURN-CODE" if p.in_proc(i) => {
                s.advise(
                    "return-code",
                    i,
                    i + 1,
                    "RETURN-CODE isn't in the standard".into(),
                    "STOP RUN WITH ERROR STATUS n to end the run, or CALL ... RETURNING item",
                );
            }
            "ENTRY" if p.in_proc(i) && p.kind(i + 1) == Some(TokKind::Literal) && !p.word(i.wrapping_sub(1), "TO") => {
                s.advise(
                    "entry-point",
                    i,
                    i + 2,
                    "ENTRY isn't in the standard".into(),
                    "A program of its own that CALLs the shared code",
                );
            }
            "ALTER" if p.in_proc(i) && p.kind(i + 1) == Some(TokKind::Word) => {
                s.advise(
                    "alter",
                    i,
                    i + 2,
                    "ALTER is gone from the standard".into(),
                    "Set a switch here, and test it where the GO TO is",
                );
            }
            _ => {}
        }
    }
}

/// Literals among a CALL's BY REFERENCE arguments.
fn call_literal(s: &mut Sink, i: usize) {
    let p = s.p;
    let Some(end) = call_args(p, i) else { return };
    let Some(mut k) = p.operand(i + 1).filter(|&k| p.word(k, "USING")).map(|k| k + 1) else {
        return;
    };
    let name = &p.toks[i + 1].value;
    if name.starts_with("CBL_") || name.starts_with("C$") {
        return; // those have rules of their own
    }
    let insert = |k: usize, text: &str| Edit::Replace {
        line: p.toks[k].pos.line as usize,
        col: p.toks[k].pos.col as usize,
        len: 0,
        text: text.into(),
    };
    let mut edits = Vec::new();
    let mut text = None;
    // `stated`: the program said BY CONTENT itself, and means it for what follows
    let (mut reference, mut content, mut stated) = (true, false, false);
    while k < end {
        let mut said = false;
        while p.any_word(k, &["BY", "REFERENCE", "CONTENT", "VALUE"]) {
            if !p.word(k, "BY") {
                (reference, content, stated) = (p.word(k, "REFERENCE"), p.word(k, "CONTENT"), p.word(k, "CONTENT"));
            }
            said = true;
            k += 1;
        }
        // a constant is its literal
        let kind = match p.tok(k).and_then(|t| p.constants.get(&t.up)) {
            Some(true) => Some(TokKind::Literal),
            Some(false) => Some(TokKind::Number),
            None => p.kind(k),
        };
        // gcobol 16 forgets BY CONTENT after one argument, so each literal says it
        if (reference || content) && kind == Some(TokKind::Literal) {
            if said && content {
                k += 1;
                continue;
            }
            text = text.or(Some(k));
            // BY REFERENCE "text" in so many words is left to a person
            if !said {
                edits.push(insert(k, "BY CONTENT "));
                content = true;
            }
        } else if reference && kind == Some(TokKind::Number) {
            s.advise(
                "call-literal",
                k,
                k + 1,
                format!(
                    "{} is passed BY REFERENCE, and compilers don't agree on its form in memory",
                    p.toks[k].text
                ),
                "MOVE it to an item with the PICTURE the called program expects, and pass that",
            );
        }
        if content && !stated && kind != Some(TokKind::Literal) && !said {
            edits.push(insert(k, "BY REFERENCE "));
            content = false;
        }
        if p.any_word(k, &["LENGTH", "ADDRESS"]) && p.word(k + 1, "OF") {
            k += 2;
        }
        k = p.operand(k).filter(|n| *n > k).unwrap_or(k + 1);
    }
    if let Some(k) = text {
        s.at(
            "call-literal",
            k,
            k + 1,
            format!(
                "{} is passed BY REFERENCE, or gcobol 16 takes it that way",
                p.toks[k].text
            ),
            format!("BY CONTENT {}", p.toks[k].text),
            Fix::Safe,
            Some(edits),
        );
    }
}

fn length_of(s: &mut Sink, i: usize) {
    let p = s.p;
    if p.word(i.wrapping_sub(1), "FUNCTION") {
        return;
    }
    // 01 x CONSTANT AS LENGTH OF y is standard; level 78 has its own rule
    if let Some(e) = p.entry_at(i) {
        if e.level == 78 || (e.first..i).any(|k| p.word(k, "CONSTANT")) {
            return;
        }
    }
    let msg = "LENGTH OF is a register IBM and Micro Focus provide".to_string();
    let Some(end) = p.operand(i + 2) else { return };
    let mut arg = p.text(i + 2, end);
    let item = p.tok(i + 2).and_then(|t| p.item(&t.up));
    if let Some(it) = item {
        // the register needs no subscript, the function does
        if it.dims > 0 && !(i + 2..end).any(|k| p.kind(k) == Some(TokKind::LParen)) {
            arg = format!("{arg}({})", vec!["1"; it.dims].join(" "));
        }
    }
    let new = format!("FUNCTION LENGTH({arg})");
    // as an argument it is a 4-byte binary number, which the function isn't
    let from = (0..i).rev().take(80).take_while(|&k| !p.is_period(k)).find(|&k| {
        p.any_word(
            k,
            &[
                "CALL", "MOVE", "COMPUTE", "ADD", "SUBTRACT", "IF", "DISPLAY", "STRING", "UNTIL", "PERFORM", "SET",
                "EVALUATE", "WHEN", "DIVIDE", "MULTIPLY",
            ],
        )
    });
    if from.is_some_and(|k| p.word(k, "CALL")) {
        return s.advise(
            "length-of",
            i,
            end,
            msg,
            format!("MOVE {new} TO an item declared BINARY-LONG, and pass that"),
        );
    }
    if !p.in_proc(i) {
        return s.advise(
            "length-of",
            i,
            end,
            msg,
            "The number itself, or 01 name CONSTANT AS LENGTH OF item",
        );
    }
    let fix = match item {
        Some(it) if !it.national => Fix::Safe,
        _ => Fix::Review,
    };
    s.at("length-of", i, end, msg, new.clone(), fix, p.replace(i, end, &new));
}

fn comp_5(s: &mut Sink, i: usize) {
    let p = s.p;
    let Some(e) = p.entry_at(i) else { return };
    let pic = (e.first..e.last).find(|&k| p.kind(k) == Some(TokKind::Pic));
    let new = pic.and_then(|k| {
        let pic = &p.toks[k].up;
        let (c, n, simple) = picture(pic)?;
        // the digit counts whose size GnuCOBOL, gcobol and Micro Focus agree on
        let size = match (c, simple, n) {
            ('9', true, 3..=4) => "BINARY-SHORT",
            ('9', true, 7..=9) => "BINARY-LONG",
            ('9', true, 17..=18) => "BINARY-DOUBLE",
            _ => return None,
        };
        Some(format!("{size}{}", if pic.starts_with('S') { "" } else { " UNSIGNED" }))
    });
    let msg = "COMP-5 isn't in the standard".to_string();
    match new {
        Some(new) => {
            let edits = binary(p, e.first, e.last, i, &new);
            s.at("comp-5", i, i + 1, msg, new, Fix::Review, edits);
        }
        None => s.advise("comp-5", i, i + 1, msg, "BINARY-SHORT, BINARY-LONG or BINARY-DOUBLE. Compilers don't agree on this PICTURE's size, so check the record it is in"),
    }
}

fn fd_clause(s: &mut Sink, i: usize) {
    let p = s.p;
    let Some(e) = p.entry_at(i).filter(|e| e.level == 0) else {
        return;
    };
    let skip = |mut k: usize, ws: &[&str]| {
        while p.any_word(k, ws) {
            k += 1;
        }
        k
    };
    let (what, end, fix) = match p.toks[i].up.as_str() {
        "LABEL" if p.any_word(i + 1, &["RECORD", "RECORDS"]) => {
            let k = skip(i + 2, &["IS", "ARE"]);
            ("LABEL RECORDS", k + 1, Fix::Safe)
        }
        "DATA" if p.any_word(i + 1, &["RECORD", "RECORDS"]) => {
            let mut k = skip(i + 2, &["IS", "ARE"]);
            while k < e.last && p.kind(k) == Some(TokKind::Word) && p.item(&p.toks[k].up).is_some() {
                k += 1;
            }
            ("DATA RECORDS", k, Fix::Safe)
        }
        "RECORDING" => {
            let k = skip(i + 1, &["MODE", "IS"]);
            let fix = if p.word(k, "F") { Fix::Safe } else { Fix::Review };
            ("RECORDING MODE", k + 1, fix)
        }
        _ => return,
    };
    if end > e.last {
        return;
    }
    let hint = if fix == Fix::Safe {
        "Take the clause out"
    } else {
        "RECORD IS VARYING IN SIZE FROM n TO m CHARACTERS"
    };
    let edits = p.replace(i, end, "").filter(|_| fix == Fix::Safe);
    s.at(
        "fd-clauses",
        i,
        end,
        format!("{what} isn't in the standard"),
        hint,
        fix,
        edits,
    );
}
