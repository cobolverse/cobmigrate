//! One source file as the rules see it: tokens with positions, the division
//! each is in, the data items, and the names the program declares. Nothing
//! here needs the program to parse: dialect code often doesn't, which is the
//! point.

use crate::edit::{expand_tabs, Edit, Formats};
use cobfront::lexer::{lex, LexOptions, TokKind, Token};
use cobfront::source::{guess_format, read_source, ReadOptions, SourceFormat};
use std::collections::{HashMap, HashSet};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Div {
    /// No division header seen: a copybook.
    None,
    Id,
    Env,
    Data,
    Proc,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Section {
    None,
    File,
    Working,
    Local,
    Linkage,
    Other,
}

/// A data description entry (or an FD/SD), as token indexes.
#[derive(Debug, Clone)]
pub struct Entry {
    pub first: usize,
    /// The closing period.
    pub last: usize,
    /// 0 for FD and SD.
    pub level: u32,
    pub name: Option<usize>,
    pub section: Section,
}

/// What the rules need to know about a data name, from this file or a copybook.
#[derive(Debug, Clone, Default)]
pub struct Item {
    pub level: u32,
    pub pic: Option<String>,
    pub national: bool,
    /// OCCURS clauses on it and above it.
    pub dims: usize,
    pub group: bool,
    pub redefined: bool,
}

pub struct Program {
    pub toks: Vec<Token>,
    pub div: Vec<Div>,
    pub entries: Vec<Entry>,
    pub items: HashMap<String, Item>,
    /// Everything the program names itself: data, files, paragraphs, mnemonics.
    pub declared: HashSet<String>,
    /// Named constants, and whether each is text (or a number).
    pub constants: HashMap<String, bool>,
    /// Items a CALL passes on, whose bytes another program reads.
    pub passed: HashSet<String>,
    pub missing: Vec<String>,
    /// Source lines with tabs expanded.
    pub lines: Vec<String>,
    pub formats: Formats,
    pub directives: Vec<cobfront::source::Directive>,
    /// Lines that aren't COBOL and were hidden from the lexer.
    pub cards: Vec<Card>,
    pub programs: usize,
    /// REPOSITORY says FUNCTION ALL INTRINSIC, so FUNCTION may be left out.
    pub all_intrinsic: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Card {
    /// `CBL ...` or `PROCESS ...` before the first division: line, options.
    Options(usize, String),
    /// `++INCLUDE name` or `-INC name`: line, the command, name.
    Include(usize, &'static str, String),
}

/// The source format of a file nobody told us about. A copybook gives cobfront
/// little to go by: `78 CMD-X VALUE 1.` in column 1 can pass for a sequence
/// number and a continuation.
pub fn guess(text: &str) -> SourceFormat {
    let level_in_margin = |l: &str| {
        let six: Vec<char> = l.chars().take(6).collect();
        six.len() == 6
            && six[0].is_ascii_digit()
            && six[1].is_ascii_digit()
            && six[2] == ' '
            && six[3..].iter().any(|c| c.is_ascii_alphabetic())
    };
    if text.lines().any(level_in_margin) {
        return SourceFormat::Free;
    }
    guess_format(text, false)
}

/// Finds a copybook's text by name.
pub type Loader<'a> = &'a dyn Fn(&str) -> Option<String>;

impl Program {
    pub fn read(text: &str, format: Option<SourceFormat>, load: Loader) -> Program {
        let (cards, shown) = hide_cards(text);
        let fmt = format.unwrap_or_else(|| guess(&shown));
        let opts = ReadOptions {
            format: Some(fmt),
            ..Default::default()
        };
        let mut diags = Vec::new();
        let src = read_source(&shown, 0, &opts, &mut diags);
        let toks = lex(&src, &LexOptions::default(), &mut diags);
        let mut p = Program {
            div: divisions(&toks),
            entries: vec![],
            items: HashMap::new(),
            declared: HashSet::new(),
            constants: HashMap::new(),
            passed: HashSet::new(),
            missing: vec![],
            lines: text
                .split('\n')
                .map(|l| expand_tabs(l.trim_end_matches('\r')))
                .collect(),
            formats: Formats(src.formats.clone()),
            directives: src.directives.clone(),
            cards,
            programs: 0,
            all_intrinsic: false,
            toks,
        };
        p.entries = entries(&p.toks, &p.div);
        for i in 0..p.toks.len() {
            if p.word(i, "PROGRAM-ID") {
                p.programs += 1;
            }
            if p.word(i, "CALL") {
                if let Some(end) = crate::mf::call_args(&p, i) {
                    let args = p.toks[i + 1..end].iter().filter(|t| t.kind == TokKind::Word);
                    p.passed.extend(args.map(|t| t.up.clone()).collect::<Vec<_>>());
                }
            }
            if p.word(i, "ALL") && p.word(i + 1, "INTRINSIC") {
                p.all_intrinsic = true;
            }
        }
        let (toks, ents, divs) = (p.toks.clone(), p.entries.clone(), p.div.clone());
        p.declare(&toks, &ents, &divs);
        p.copybooks(&toks, fmt, load, 0, &mut HashSet::new());
        p
    }

    fn copybooks(&mut self, toks: &[Token], fmt: SourceFormat, load: Loader, depth: usize, seen: &mut HashSet<String>) {
        for i in 0..toks.len() {
            if !toks[i].is_word("COPY") || i > 0 && !starts_copy(&toks[i - 1]) {
                continue;
            }
            let Some(n) = toks.get(i + 1) else { continue };
            let name = if n.kind == TokKind::Literal {
                n.value.clone()
            } else {
                n.text.clone()
            };
            if !seen.insert(name.to_uppercase()) {
                continue;
            }
            let Some(text) = load(&name) else {
                self.missing.push(name);
                continue;
            };
            let mut d = Vec::new();
            let opts = ReadOptions {
                format: Some(fmt), // compilers read a copybook in the format of the line that names it
                ..Default::default()
            };
            let t = lex(&read_source(&text, 1, &opts, &mut d), &LexOptions::default(), &mut d);
            let div = divisions(&t);
            let e = entries(&t, &div);
            self.declare(&t, &e, &div);
            if depth < 8 {
                self.copybooks(&t, fmt, load, depth + 1, seen);
            }
        }
    }

    fn declare(&mut self, toks: &[Token], ents: &[Entry], div: &[Div]) {
        // groups open above the entry: (level, dims)
        let mut open: Vec<(u32, usize, String)> = Vec::new();
        for e in ents {
            let body = &toks[e.first..e.last];
            let Some(name) = e.name.map(|n| toks[n].up.clone()) else {
                continue;
            };
            self.declared.insert(name.clone());
            for (k, t) in body.iter().enumerate() {
                if t.is_word("REDEFINES") {
                    if let Some(o) = body.get(k + 1) {
                        self.items.entry(o.up.clone()).or_default().redefined = true;
                    }
                }
                if t.is_word("INDEXED") {
                    for w in body[k + 1..].iter().filter(|w| w.kind == TokKind::Word && w.up != "BY") {
                        self.declared.insert(w.up.clone());
                    }
                }
            }
            if e.level == 78 || body.iter().any(|t| t.is_word("CONSTANT")) {
                let text = body.iter().any(|t| t.kind == TokKind::Literal && t.up != "H");
                self.constants.insert(name.clone(), text);
                continue;
            }
            if matches!(e.level, 0 | 66 | 78 | 88) {
                continue;
            }
            while open.last().is_some_and(|(l, _, _)| *l >= e.level || e.level == 77) {
                open.pop();
            }
            if let Some((_, _, parent)) = open.last() {
                self.items.entry(parent.clone()).or_default().group = true;
            }
            let occurs = body.iter().any(|t| t.is_word("OCCURS")) as usize;
            let dims = open.last().map_or(0, |o| o.1) + occurs;
            let it = self.items.entry(name.clone()).or_default();
            it.level = e.level;
            it.dims = dims;
            it.pic = body.iter().find(|t| t.kind == TokKind::Pic).map(|t| t.up.clone());
            it.national = body.iter().any(|t| {
                matches!(t.up.as_str(), "NATIONAL" | "DISPLAY-1") || t.kind == TokKind::Pic && t.up.contains(['N', 'G'])
            });
            open.push((e.level, dims, name));
        }
        for i in 0..toks.len() {
            let t = &toks[i];
            if t.kind != TokKind::Word {
                continue;
            }
            // paragraphs and sections: a word alone between periods
            let para = matches!(div[i], Div::Proc | Div::None)
                && (i == 0 || toks[i - 1].kind == TokKind::Period)
                && !crate::ibm::ONE_WORD_STATEMENTS.contains(&t.up.as_str())
                && match toks.get(i + 1) {
                    Some(n) => n.kind == TokKind::Period || n.is_word("SECTION"),
                    None => false,
                };
            // file names, and mnemonics in SPECIAL-NAMES
            let named =
                div[i] == Div::Env && i > 0 && (toks[i - 1].is_word("SELECT") || toks[i - 1].is_word("OPTIONAL"))
                    || div[i] == Div::Env && i > 1 && toks[i - 1].is_word("IS") && toks[i - 2].kind == TokKind::Word;
            if para || named {
                self.declared.insert(t.up.clone());
            }
        }
    }

    pub fn tok(&self, i: usize) -> Option<&Token> {
        self.toks.get(i)
    }
    pub fn word(&self, i: usize, w: &str) -> bool {
        self.toks.get(i).is_some_and(|t| t.is_word(w))
    }
    pub fn any_word(&self, i: usize, ws: &[&str]) -> bool {
        self.toks
            .get(i)
            .is_some_and(|t| t.kind == TokKind::Word && ws.contains(&t.up.as_str()))
    }
    pub fn kind(&self, i: usize) -> Option<TokKind> {
        self.toks.get(i).map(|t| t.kind)
    }
    pub fn is_period(&self, i: usize) -> bool {
        self.kind(i) == Some(TokKind::Period)
    }
    /// In the procedure division, or in a copybook that could be.
    pub fn in_proc(&self, i: usize) -> bool {
        matches!(self.div[i], Div::Proc | Div::None)
    }
    pub fn prev(&self, i: usize) -> Option<&Token> {
        i.checked_sub(1).map(|k| &self.toks[k])
    }
    /// `w` at `i` used as a keyword: the program doesn't declare that name.
    pub fn keyword(&self, i: usize, w: &str) -> bool {
        self.word(i, w) && !self.declared.contains(w)
    }
    /// The data item, when the name says which one it is.
    pub fn item(&self, name: &str) -> Option<&Item> {
        self.items.get(&name.to_uppercase()).filter(|i| i.level > 0)
    }

    /// The end of the operand at `i`: an identifier with its qualifiers,
    /// subscripts and reference modification, a literal, or a figurative.
    /// Returns the index after it.
    pub fn operand(&self, i: usize) -> Option<usize> {
        let t = self.tok(i)?;
        match t.kind {
            TokKind::Literal | TokKind::Number => Some(i + 1),
            TokKind::Word if t.up == "ALL" => self.operand(i + 1),
            TokKind::Word => {
                let mut k = i + 1;
                while self.any_word(k, &["OF", "IN"]) && self.kind(k + 1) == Some(TokKind::Word) {
                    k += 2;
                }
                while self.kind(k) == Some(TokKind::LParen) {
                    let mut depth = 0;
                    loop {
                        match self.kind(k)? {
                            TokKind::LParen => depth += 1,
                            TokKind::RParen => depth -= 1,
                            _ => {}
                        }
                        k += 1;
                        if depth == 0 {
                            break;
                        }
                    }
                }
                Some(k)
            }
            _ => None,
        }
    }

    /// Tokens `i..j` as written, one space between where there was any.
    pub fn text(&self, i: usize, j: usize) -> String {
        let mut s = String::new();
        for (k, t) in self.toks.iter().enumerate().take(j).skip(i) {
            if k > i && t.ws {
                s.push(' ');
            }
            s.push_str(&t.text);
        }
        s
    }

    /// The token stands in the source as its text (not split over a continuation).
    fn plain(&self, i: usize) -> bool {
        let t = &self.toks[i];
        t.kind != TokKind::Exec
            && self.lines.get(t.pos.line as usize - 1).is_some_and(|l| {
                l.chars()
                    .skip(t.pos.col as usize - 1)
                    .take(t.text.chars().count())
                    .eq(t.text.chars())
            })
    }

    /// Edits that put `text` in place of tokens `i..j`. None if any of them
    /// can't be edited where it stands.
    pub fn replace(&self, i: usize, j: usize, text: &str) -> Option<Vec<Edit>> {
        if i >= j || j > self.toks.len() || !(i..j).all(|k| self.plain(k)) {
            return None;
        }
        let mut out: Vec<Edit> = Vec::new();
        let mut k = i;
        while k < j {
            let line = self.toks[k].pos.line;
            let mut e = k;
            while e + 1 < j && self.toks[e + 1].pos.line == line {
                e += 1;
            }
            let col = self.toks[k].pos.col as usize;
            let end = self.toks[e].pos.col as usize + self.toks[e].text.chars().count();
            out.push(Edit::Replace {
                line: line as usize,
                col,
                len: end - col,
                text: if k == i { text.to_string() } else { String::new() },
            });
            k = e + 1;
        }
        Some(out)
    }

    /// Comment out the lines tokens `i..j` stand on, if nothing else is there.
    pub fn comment_out(&self, i: usize, j: usize) -> Option<Vec<Edit>> {
        let from = self.toks[i].pos.line;
        let to = self.toks[i..j].iter().map(|t| t.pos.line).max()?;
        // a comment-entry's lines are the token's own
        let to = match self.toks[i..j].iter().find(|t| t.kind == TokKind::CommentEntry) {
            Some(_) => self.tok(j).map_or(self.lines.len() as u32, |n| n.pos.line - 1).max(to),
            None => to,
        };
        let alone = |k: Option<&Token>| k.is_none_or(|t| t.pos.line < from || t.pos.line > to);
        if !alone(self.prev(i)) || !alone(self.tok(j)) {
            return None;
        }
        Some(
            (from..=to)
                .filter(|l| {
                    let line = &self.lines[*l as usize - 1];
                    !line.trim().is_empty() && !matches!(line.chars().nth(6), Some('*') | Some('/'))
                })
                .map(|l| Edit::Comment { line: l as usize })
                .collect(),
        )
    }

    /// The entry that contains token `i`.
    pub fn entry_at(&self, i: usize) -> Option<&Entry> {
        self.entries.iter().find(|e| e.first <= i && i <= e.last)
    }
}

fn starts_copy(prev: &Token) -> bool {
    // COPY is a word anywhere a statement or entry can start
    !matches!(prev.kind, TokKind::Pseudo | TokKind::Op)
}

fn hide_cards(text: &str) -> (Vec<Card>, String) {
    let mut cards = Vec::new();
    let mut before_id = true;
    let mut out = Vec::new();
    for (n, raw) in text.split('\n').enumerate() {
        let line = raw.trim_end_matches('\r');
        let shown: String = line.chars().take(72).collect();
        // columns 1-6 may hold a sequence number
        let body = match shown.char_indices().nth(6) {
            Some((k, _)) if shown[..k].chars().all(|c| c.is_ascii_digit()) => &shown[k..],
            _ => &shown[..],
        };
        let mut words = body.split_whitespace();
        let first = words.next().unwrap_or("").to_uppercase();
        let next = words.next().unwrap_or("");
        let card = match first.as_str() {
            "CBL" | "PROCESS" if before_id => Some(Card::Options(
                n + 1,
                body.trim_start()[first.len()..].trim().to_string(),
            )),
            "++INCLUDE" if !next.is_empty() => Some(Card::Include(n + 1, "++INCLUDE", member(next))),
            "-INC" if !next.is_empty() && body.starts_with(['-', ' ']) && line.trim_start() == line => {
                Some(Card::Include(n + 1, "-INC", member(next)))
            }
            _ => None,
        };
        let up = body.to_uppercase();
        if up.contains("DIVISION") && !up.trim_start().starts_with('*') {
            before_id = false;
        }
        match card {
            Some(c) => {
                cards.push(c);
                out.push("");
            }
            None => out.push(raw),
        }
    }
    (cards, out.join("\n"))
}

fn member(w: &str) -> String {
    w.trim_end_matches(['.', ',']).to_string()
}

fn divisions(toks: &[Token]) -> Vec<Div> {
    let mut cur = Div::None;
    let mut out = Vec::with_capacity(toks.len());
    for (i, t) in toks.iter().enumerate() {
        if t.kind == TokKind::Word && toks.get(i + 1).is_some_and(|n| n.is_word("DIVISION")) {
            cur = match t.up.as_str() {
                "IDENTIFICATION" | "ID" => Div::Id,
                "ENVIRONMENT" => Div::Env,
                "DATA" => Div::Data,
                "PROCEDURE" => Div::Proc,
                _ => cur,
            };
        }
        // the header may be missing: these only start in one place
        if i == 0 || toks[i - 1].kind == TokKind::Period {
            match t.up.as_str() {
                "PROGRAM-ID" | "FUNCTION-ID" | "CLASS-ID" => cur = Div::Id,
                "WORKING-STORAGE" | "LINKAGE" | "LOCAL-STORAGE" if cur != Div::Proc => cur = Div::Data,
                _ => {}
            }
        }
        out.push(cur);
    }
    out
}

fn entries(toks: &[Token], div: &[Div]) -> Vec<Entry> {
    let mut out = Vec::new();
    let mut section = Section::None;
    let mut i = 0;
    while i < toks.len() {
        let start = i == 0
            || toks[i - 1].kind == TokKind::Period
            // EJECT, SKIP1 and TITLE carry no period
            || matches!(toks[i - 1].up.as_str(), "EJECT" | "SKIP1" | "SKIP2" | "SKIP3")
            || i > 1 && toks[i - 2].is_word("TITLE") && toks[i - 1].kind == TokKind::Literal;
        let t = &toks[i];
        if toks.get(i + 1).is_some_and(|n| n.is_word("SECTION")) && div[i] != Div::Proc {
            section = match t.up.as_str() {
                "FILE" => Section::File,
                "WORKING-STORAGE" => Section::Working,
                "LOCAL-STORAGE" => Section::Local,
                "LINKAGE" => Section::Linkage,
                _ => Section::Other,
            };
        }
        if !start || !matches!(div[i], Div::Data | Div::None) {
            i += 1;
            continue;
        }
        let level = match t.kind {
            TokKind::Number => t
                .text
                .parse::<u32>()
                .ok()
                .filter(|l| matches!(l, 1..=49 | 66 | 77 | 78 | 88)),
            TokKind::Word if t.up == "FD" || t.up == "SD" => Some(0),
            _ => None,
        };
        let Some(level) = level else {
            i += 1;
            continue;
        };
        let last = (i..toks.len())
            .find(|&k| toks[k].kind == TokKind::Period)
            .unwrap_or(toks.len() - 1);
        const CLAUSES: &[&str] = &[
            "PIC",
            "PICTURE",
            "REDEFINES",
            "USAGE",
            "VALUE",
            "OCCURS",
            "FILLER",
            "COMP",
            "COPY",
        ];
        let name = (i + 1 < last)
            .then_some(i + 1)
            .filter(|&n| toks[n].kind == TokKind::Word && !CLAUSES.contains(&toks[n].up.as_str()));
        out.push(Entry {
            first: i,
            last,
            level,
            name,
            section,
        });
        i = last + 1;
    }
    out
}
