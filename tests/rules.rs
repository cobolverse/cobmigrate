//! Every rule has a program, tests/rules/<rule>.cbl, that uses what the rule
//! is about. `<rule>.fixed` is what --fix=all makes of it (when there is a
//! rewrite); tools/evidence.py compiles and runs both. BLESS=1 rewrites them.

use cobmigrate::catalog::RULES;
use cobmigrate::{fix, scan, Fix, Options};
use std::path::PathBuf;

fn dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/rules")
}
fn load(name: &str) -> Option<String> {
    std::fs::read_to_string(dir().join(format!("copy/{name}.cpy"))).ok()
}
fn program(id: &str) -> String {
    std::fs::read_to_string(dir().join(format!("{id}.cbl"))).expect(id)
}
fn strict() -> Options {
    Options {
        strict: true,
        ..Default::default()
    }
}

#[test]
fn every_rule_finds_its_program() {
    for r in RULES {
        let found = scan(&program(r.id), &load, &strict()).findings;
        assert!(found.iter().any(|f| f.rule == r.id), "{}: {found:?}", r.id);
    }
}

#[test]
fn rewrites_are_what_the_evidence_ran() {
    for r in RULES {
        let done = fix(&program(r.id), &load, &strict(), true);
        let path = dir().join(format!("{}.fixed", r.id));
        let rewritten = done.applied.contains(&r.id);
        if std::env::var_os("BLESS").is_some() {
            let _ = std::fs::remove_file(&path);
            if rewritten {
                std::fs::write(&path, &done.text).unwrap();
            }
        } else if rewritten {
            assert_eq!(std::fs::read_to_string(&path).expect(r.id), done.text, "{}", r.id);
        } else {
            assert!(!path.exists(), "{} isn't rewritten any more", r.id);
        }
    }
}

#[test]
fn a_rewrite_leaves_nothing_to_rewrite() {
    for r in RULES {
        let once = fix(&program(r.id), &load, &strict(), true).text;
        let left = scan(&once, &load, &strict()).findings;
        assert!(left.iter().all(|f| f.fix == Fix::None), "{}: {left:?}", r.id);
        assert_eq!(fix(&once, &load, &strict(), true).text, once);
    }
}
