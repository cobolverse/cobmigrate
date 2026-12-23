#!/usr/bin/env python3
"""Check the rules against real compilers, and write what they did to data/evidence.json.

For each rule, tests/rules/<rule>.cbl is a program that uses the construct.
It is compiled and run as it is, and again after `cobmigrate --fix=all`, with
GnuCOBOL and gcobol in their own, Micro Focus, IBM and COBOL 2014 modes. Then:

  * a rule that says a compiler breaks on the construct must be right: one of
    them rejects it, or the two do different things, or it is in NOT_ZOS;
  * a --strict rule's construct must work the same in both, and fail as COBOL
    2014;
  * a rewritten program must compile with both compilers and do the same with
    both; and if a compiler could run the original, in any mode, the rewrite
    must do there what the original did, unless the rule is in CHANGES, which
    says why not.

Run it where the compilers are:  tools/in-container.sh python3 tools/evidence.py
--check compares with the committed data/evidence.json instead of writing it.
"""
import argparse
import glob
import json
import os
import subprocess
import sys
from concurrent.futures import ThreadPoolExecutor

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import compilers  # noqa: E402

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
RULES = os.path.join(ROOT, "tests", "rules")
PLAIN = ["gnucobol", "gcobol"]

# Rewrites that are meant to print something else than an original run here.
CHANGES = {
    "ebcdic-literal": "the original only means what it says on an EBCDIC machine",
    "exhibit": "gcobol prints A=005 where GnuCOBOL and the rewrite print A = 005",
    "perform-until-exit": "gcobol 16 skips the loop",
    "set-if": "GnuCOBOL's $IF doesn't see the level 78 and takes the wrong branch",
}
# Constructs both compilers take and agree on, where neither does what z/OS does.
NOT_ZOS = {
    "assign-ddname": "both open a file called UT-S-INFILE; z/OS opens the DD name INFILE",
    "ebcdic-literal": "both compare with @, and store letters that aren't digits",
}


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--cobmigrate", default=os.path.join(ROOT, "target/release/cobmigrate"))
    ap.add_argument("--check", action="store_true")
    ap.add_argument("--jobs", type=int, default=os.cpu_count())
    a = ap.parse_args()

    listing = subprocess.run([a.cobmigrate, "--rules"], capture_output=True, text=True, check=True).stdout
    rules = {}
    for line in listing.splitlines():
        rules[line.split()[0]] = "strict" if line.endswith("(--strict)") else "breaks"
    books = {}
    for p in glob.glob(os.path.join(RULES, "copy", "*")):
        with open(p) as f:
            books[os.path.basename(p)] = f.read()

    texts = {}
    for rule in rules:
        with open(os.path.join(RULES, rule + ".cbl")) as f:
            texts[rule, "before"] = f.read()
        fixed = os.path.join(RULES, rule + ".fixed")
        if os.path.exists(fixed):  # tests/rules.rs checks that --fix=all writes this
            with open(fixed) as f:
                texts[rule, "after"] = f.read()
    jobs = [(key, c) for key in texts for c in compilers.COMPILERS]
    with ThreadPoolExecutor(a.jobs) as pool:
        done = list(pool.map(lambda j: compilers.run(texts[j[0]], j[1], books), jobs))
    results = {}
    for ((rule, when), c), r in zip(jobs, done):
        results.setdefault(rule, {}).setdefault(when, {})[c] = r

    bad = []
    for rule, level in rules.items():
        before, after = results[rule]["before"], results[rule].get("after")
        same = before["gnucobol"] == before["gcobol"] and before["gnucobol"]["ok"]
        if level == "breaks" and same != (rule in NOT_ZOS):
            bad.append(f"{rule}: level 'breaks' is wrong, or NOT_ZOS is: {before['gnucobol']} {before['gcobol']}")
        if level == "strict" and not same:
            bad.append(f"{rule}: isn't level 'strict', the compilers differ: {before['gnucobol']} {before['gcobol']}")
        if level == "strict" and before["cobol2014"]["ok"]:
            bad.append(f"{rule}: cobc -std=cobol2014 takes it")
        if not after:
            continue
        for c in PLAIN:
            if not after[c]["ok"]:
                bad.append(f"{rule}: {c} rejects the rewrite: {after[c]['error']}")
        if after["gnucobol"] != after["gcobol"]:
            bad.append(f"{rule}: the rewrite differs: {after['gnucobol']} {after['gcobol']}")
        for c, r in before.items():
            if r["ok"] and rule not in CHANGES and after[c]["ok"] and r != after[c]:
                bad.append(f"{rule}: {c} did {r} before and {after[c]} after")
    for m in bad:
        print("FAIL", m)

    evidence = {"compilers": compilers.versions(), "changes": CHANGES, "not_zos": NOT_ZOS, "rules": results}
    path = os.path.join(ROOT, "data", "evidence.json")
    if a.check:
        with open(path) as f:
            old = json.load(f)
        for rule, r in results.items():
            if old["rules"].get(rule) != r:
                bad.append(rule)
                print(f"FAIL {rule}: not what data/evidence.json says; run tools/evidence.py again")
    else:
        os.makedirs(os.path.dirname(path), exist_ok=True)
        with open(path, "w") as f:
            json.dump(evidence, f, indent=1, sort_keys=True, ensure_ascii=False)
            f.write("\n")
    rewritten = sum("after" in r for r in results.values())
    print(f"{len(rules)} rules, {rewritten} with a rewrite, {len(jobs)} compilations, {len(set(bad))} problems")
    return bool(bad)


if __name__ == "__main__":
    sys.exit(main())
