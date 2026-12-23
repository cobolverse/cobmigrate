#!/usr/bin/env python3
"""Round trip: portable program -> Micro Focus and IBM dialect -> cobmigrate -> same output?

crustsmith writes random standard programs. This rewrites each one with
dialect constructs whose meaning is known (ELSE as OTHERWISE, table sizes as
level 78 constants, numbers as H"..", EJECT, READY TRACE, COMP-3, ...), has
cobmigrate take them out again with --fix --strict, and runs the original and
the result with GnuCOBOL and gcobol.

  crustsmith --seed 1 --programs 200 --std cobol2014 --outdir build/fuzz
  tools/in-container.sh python3 tools/fuzz.py build/fuzz
"""
import glob
import os
import random
import re
import subprocess
import sys
import tempfile
from collections import Counter
from concurrent.futures import ThreadPoolExecutor

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import compilers  # noqa: E402

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
TOOL = os.path.join(ROOT, "target", "release", "cobmigrate")


def dialect(text, rng, used):
    """The same program, less portable."""
    out = []
    constants = 0
    division = None
    for line in text.splitlines():
        if m := re.search(r"\b(DATA|PROCEDURE) DIVISION", line):
            division = m[1]
        if line[6:7] == "*" or '"' in line or line[7:].startswith("*>"):
            out.append(line)
            continue
        new = line
        if division == "DATA":
            if m := re.search(r"OCCURS (\d+)", line):
                if rng.random() < 0.7:
                    constants += 1
                    name = f"K-{constants}"
                    out.append(f"{' ' * (len(line) - len(line.lstrip()))}78 {name} VALUE {m[1]}.")
                    new = line.replace(m[0], f"OCCURS {name}")
                    used["level-78"] += 1
            for std, ext in (("PACKED-DECIMAL", "COMP-3"), ("BINARY", "COMP-4")):
                new, n = re.subn(rf"(?<![\w-]){std}(?![\w-])", ext, new)
                used["comp-n"] += n
            if re.match(r"\s+01 ", line) and rng.random() < 0.15:
                out.append("           " + rng.choice(["EJECT", "SKIP1", "SKIP3."]))
                used["listing-control"] += 1
        elif division == "PROCEDURE":
            if re.fullmatch(r"\s+ELSE", line) and rng.random() < 0.6:
                new = line.replace("ELSE", "OTHERWISE")
                used["otherwise"] += 1
            if m := re.match(r"(\s+MOVE )(\d+)( TO .*)", line):
                if rng.random() < 0.6:
                    new = f'{m[1]}H"{int(m[2]):04X}"{m[3]}'
                    used["hex-number"] += 1
            if re.match(r"\s+STOP RUN\.", line):
                new = line.replace("STOP RUN", rng.choice(["STOP RUN 0", "STOP RUN GIVING 0", "STOP RUN RETURNING 0"]))
                used["stop-run-value"] += 1
            if re.match(r"\s+(MOVE|ADD|DISPLAY) ", line) and rng.random() < 0.15:
                out.append(f"{' ' * (len(line) - len(line.lstrip()))}{rng.choice(['READY', 'RESET'])} TRACE")
                used["trace"] += 1
        out.append(new if len(new) <= 72 else line)
    return "\n".join(out) + "\n"


def one(path):
    with open(path) as f:
        original = f.read()
    used = Counter()
    ported = dialect(original, random.Random(os.path.basename(path)), used)
    with tempfile.NamedTemporaryFile("w", suffix=".cbl", delete=False) as f:
        f.write(ported)
    try:
        r = subprocess.run([TOOL, "--fix", "--strict", f.name], capture_output=True, text=True)
        with open(f.name) as g:
            fixed = g.read()
    finally:
        os.unlink(f.name)
    problems = []
    if r.returncode != 0:
        problems.append(f"cobmigrate left something: {r.stderr.strip()}")
    ran = 0
    for c in ("gnucobol", "gcobol"):
        a, b = compilers.run(original, c), compilers.run(fixed, c)
        if a["ok"]:
            ran += 1
            if a != b:
                problems.append(f"{c}: {str(a)[:200]} became {str(b)[:200]}")
    return path, problems, used, ran, ported, fixed


def main():
    files = sorted(glob.glob(os.path.join(sys.argv[1], "*.cbl")))
    used, bad, ran = Counter(), 0, 0
    with ThreadPoolExecutor(os.cpu_count()) as pool:
        for path, problems, u, r, ported, fixed in pool.map(one, files):
            used += u
            ran += r
            if problems:
                bad += 1
                print(path, *problems, sep="\n  ")
                for ext, text in ((".dialect", ported), (".fixed", fixed)):
                    with open(path + ext, "w") as f:
                        f.write(text)
    print(f"{len(files)} programs, {ran} runs compared, {sum(used.values())} constructs put in ({dict(used)}), {bad} programs differ")
    return bool(bad)


if __name__ == "__main__":
    sys.exit(main())
