//! What the rules must leave alone, and how rewrites treat the source.

use cobmigrate::{fix, scan, Fix, Options, Report};

fn none(_: &str) -> Option<String> {
    None
}
fn wrap(data: &str, code: &str) -> String {
    let ind = |s: &str, n: usize| s.lines().map(|l| format!("{}{l}\n", " ".repeat(n))).collect::<String>();
    format!(
        "       IDENTIFICATION DIVISION.\n       PROGRAM-ID. T.\n       DATA DIVISION.\n       WORKING-STORAGE SECTION.\n{}       PROCEDURE DIVISION.\n       MAIN-PARA.\n{}",
        ind(data, 7),
        ind(code, 11)
    )
}
fn look(text: &str) -> Report {
    scan(text, &none, &Options::default())
}
fn rules(text: &str) -> Vec<&'static str> {
    look(text).findings.iter().map(|f| f.rule).collect()
}
fn safe(text: &str) -> String {
    fix(text, &none, &Options::default(), false).text
}

#[test]
fn names_the_program_declares_are_its_own() {
    let t = wrap(
        "01 TITLE PIC X(5).\n01 CURRENT-DATE PIC X(8).\n01 TALLY PIC 9(3).\n01 OTHERWISE PIC 9.\n01 EJECT PIC 9.",
        "MOVE \"a\" TO TITLE\nMOVE CURRENT-DATE TO TITLE\nADD 1 TO TALLY\nMOVE OTHERWISE TO EJECT\nSTOP RUN.",
    );
    assert_eq!(rules(&t), Vec::<&str>::new());
}

#[test]
fn literals_and_comments_are_not_code() {
    let t = wrap(
        "01 A PIC X(30).",
        "MOVE \"EXAMINE LENGTH OF A NOT= B\" TO A\n*> EXAMINE A\nSTOP RUN.",
    ) + "      * READY TRACE\n";
    assert_eq!(rules(&t), Vec::<&str>::new());
}

#[test]
fn standard_look_alikes_pass() {
    let t = wrap(
        "01 A PIC X(8).\n01 N PIC 9.\n01 LEN CONSTANT AS LENGTH OF A.",
        "MOVE FUNCTION CURRENT-DATE(1:8) TO A\nMOVE FUNCTION LENGTH(A) TO N\nIF A NOT = \"x\" EXIT PERFORM END-IF\nCOMPUTE N = 1 ON SIZE ERROR DISPLAY \"e\" END-COMPUTE\nPERFORM UNTIL N = 1 EXIT PERFORM CYCLE END-PERFORM\nSTOP RUN\nDISPLAY A.\nEXIT PROGRAM.",
    );
    assert_eq!(rules(&t), Vec::<&str>::new());
}

#[test]
fn a_later_statements_giving_is_not_the_calls() {
    let t = wrap(
        "01 A PIC 9.\n01 B PIC 9.",
        "CALL \"SUB\" USING A\nADD A 1 GIVING B\nCALL \"SUB\" USING BY REFERENCE A\nSORT F GIVING G\nSTOP RUN.",
    );
    assert_eq!(rules(&t), Vec::<&str>::new());
}

#[test]
fn a_line_can_waive_a_rule() {
    let line = |c: &str| wrap("01 A PIC 9(4).", &format!("MOVE H\"0F\" TO A {c}\nSTOP RUN."));
    assert_eq!(rules(&line("")), ["hex-number"]);
    assert_eq!(rules(&line("*> cobmigrate: ignore")), Vec::<&str>::new());
    assert_eq!(rules(&line("*> cobmigrate: ignore hex-number")), Vec::<&str>::new());
    assert_eq!(rules(&line("*> cobmigrate: ignore level-78")), ["hex-number"]);
}

#[test]
fn comp_x_that_others_can_see_is_left() {
    for (data, code) in [
        ("01 R.\n    05 A PIC X(4) COMP-X.", "STOP RUN."),
        ("01 A PIC X(4) COMP-X.\n01 B REDEFINES A PIC X(4).", "STOP RUN."),
        ("01 A PIC X(4) COMP-X.", "CALL \"SUB\" USING A\nSTOP RUN."),
        ("01 A PIC X(3) COMP-X.", "STOP RUN."),
    ] {
        let r = look(&wrap(data, code));
        assert_eq!(r.findings.len(), 1, "{data}");
        assert_eq!(r.findings[0].fix, Fix::None, "{data}");
    }
}

#[test]
fn a_constant_in_a_record_moves_out_only_when_it_can() {
    let t = safe(&wrap(
        "01 R.\n    05 A PIC X.\n    78 K VALUE 3.\n    05 B PIC X(K).",
        "STOP RUN.",
    ));
    let at = |s: &str| t.find(s).unwrap_or_else(|| panic!("no {s} in {t}"));
    assert!(at("01 K CONSTANT AS 3.") < at("01 R."));
    assert!(!t.contains("78"));
    // this one measures the record it is in
    let r = look(&wrap(
        "01 R.\n    05 A PIC X.\n    78 K VALUE LENGTH OF A.\n    05 B PIC X(K).",
        "STOP RUN.",
    ));
    assert_eq!(r.findings[0].fix, Fix::None);
}

#[test]
fn length_of_a_table_item_gets_its_subscripts() {
    let t = safe(&wrap(
        "01 R.\n    05 A OCCURS 3.\n        10 B PIC X(4) OCCURS 2.\n01 N PIC 99.",
        "MOVE LENGTH OF B TO N\nSTOP RUN.",
    ));
    assert!(t.contains("MOVE FUNCTION LENGTH(B(1 1)) TO N"), "{t}");
}

#[test]
fn free_format_and_free_copybooks() {
    let book = "78 CMD-ONE VALUE 1.\n78 CMD-TWO VALUE 2.\n";
    assert_eq!(rules(book), ["level-78", "level-78"]);
    assert_eq!(safe(book), "01 CMD-ONE CONSTANT AS 1.\n01 CMD-TWO CONSTANT AS 2.\n");
}

#[test]
fn names_from_copybooks_count() {
    let t = "       IDENTIFICATION DIVISION.\n       PROGRAM-ID. T.\n       ENVIRONMENT DIVISION.\n       INPUT-OUTPUT SECTION.\n       FILE-CONTROL.\n           SELECT F ASSIGN TO F-NAME.\n       DATA DIVISION.\n       WORKING-STORAGE SECTION.\n       COPY NAMES.\n";
    let r = scan(t, &none, &Options::default());
    assert_eq!(r.missing_copybooks, ["NAMES"]);
    assert_eq!(r.findings[0].fix, Fix::None, "F-NAME may be in the copybook");
    let load = |n: &str| (n == "NAMES").then(|| "       01 F-NAME PIC X(8).\n".to_string());
    assert!(scan(t, &load, &Options::default()).findings.is_empty());
}

#[test]
fn text_from_anywhere_does_not_panic() {
    let junk = [
        "",
        "\n",
        ".",
        "COPY",
        "78",
        "       78 A.",
        "EXAMINE",
        "       CALL",
        "$IF",
        "      $IF",
        "\t\t78 A VALUE",
        "       01 A PIC G",
        "é",
        "       MOVE LENGTH OF",
        "STOP RUN GIVING",
        "       EXHIBIT NAMED",
        "PERFORM UNTIL EXIT",
        "X\"4\"",
        "THREAD-LOCAL-STORAGE SECTION",
    ];
    for a in junk {
        for b in junk {
            let t = format!("{a}\n{b} {a}");
            fix(
                &t,
                &none,
                &Options {
                    strict: true,
                    ..Default::default()
                },
                true,
            );
        }
    }
    // and every rule's program cut off at every token
    for f in std::fs::read_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/rules")).unwrap() {
        let p = f.unwrap().path();
        if p.extension().is_some_and(|x| x == "cbl") {
            let t = std::fs::read_to_string(p).unwrap();
            for (k, _) in t.match_indices(' ') {
                scan(
                    &t[..k],
                    &none,
                    &Options {
                        strict: true,
                        ..Default::default()
                    },
                );
            }
        }
    }
}
