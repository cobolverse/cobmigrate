#!/usr/bin/env python3
"""Run cobmigrate over real public projects and write data/projects.json.

tools/projects.py fetch                     clone the pinned projects into build/projects
tools/in-container.sh python3 tools/projects.py measure

For each project: what cobmigrate finds, and how many source files each
compiler takes, with no dialect option, before and after --fix=all. Nothing
from the projects is copied into this repository.
"""
import glob
import json
import os
import shutil
import subprocess
import sys
from collections import Counter
from concurrent.futures import ThreadPoolExecutor

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from compilers import GCOBOL, first_error, versions  # noqa: E402

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
WORK = os.path.join(ROOT, "build", "projects")
TOOL = os.path.join(ROOT, "target", "release", "cobmigrate")

PROJECTS = [
    {
        "name": "CobolCraft",
        "about": "a Minecraft server in GnuCOBOL, with Micro Focus extensions",
        "repo": "https://github.com/meyfa/CobolCraft",
        "commit": "e8c420df7a901b51b10c70bc08b56af7310d00f2",
        "license": "MIT",
        "free": True,
        "flags": ["-DGCVERSION=32"],
        "scan": ["src", "codegen"],
        "compile": ["src/**/*.cob"],
        "books": ["src/_copybooks/*", "codegen/_copybooks"],
    },
    {
        "name": "AWS CardDemo",
        "about": "a credit-card application for IBM Enterprise COBOL and CICS",
        "repo": "https://github.com/aws-samples/aws-mainframe-modernization-carddemo",
        "commit": "59cc6c2fd7ebd7ef7925cad552a01a4b8b6e4d5e",
        "license": "Apache-2.0",
        "free": False,
        "scan": ["app"],
        "compile": ["app/cbl/CB*.cbl", "app/cbl/CB*.CBL", "app/cbl/CS*.cbl"],
        "books": ["app/cpy"],
    },
    {
        "name": "CICS GenApp",
        "about": "IBM's insurance sample for CICS and Db2",
        "repo": "https://github.com/cicsdev/cics-genapp",
        "commit": "f6f3f4b2580d31b7d8dcc31ce3e3676f4cceaaaa",
        "license": "EPL-2.0",
        "free": False,
        "scan": ["base/src"],
        "compile": [],
        "books": [],
    },
]


def slug(p):
    return p["name"].lower().replace(" ", "-")


def fetch():
    for p in PROJECTS:
        d = os.path.join(WORK, slug(p))
        shutil.rmtree(d, ignore_errors=True)
        os.makedirs(d)
        git = ["git", "-C", d]
        subprocess.run([*git, "init", "-q"], check=True)
        subprocess.run([*git, "fetch", "-q", "--depth", "1", p["repo"], p["commit"]], check=True)
        subprocess.run([*git, "checkout", "-q", "FETCH_HEAD"], check=True)
        head = subprocess.run([*git, "rev-parse", "HEAD"], check=True, capture_output=True, text=True).stdout.strip()
        print(p["name"], head)


def include(p, d):
    dirs = [x for b in p["books"] for x in sorted(glob.glob(b, root_dir=d))]
    return [a for x in dirs if os.path.isdir(os.path.join(d, x)) for a in ("-I", x)]


def takes(p, d, compiler, src):
    books = include(p, d)
    books += p.get("flags", [])
    if compiler == "gnucobol":
        cmd = ["cobc", "-fsyntax-only", *(["-free"] if p["free"] else []), *books, src]
    else:
        cmd = [GCOBOL, "-fsyntax-only", "-ffree-form" if p["free"] else "-ffixed-form", *books, src]
    r = subprocess.run(cmd, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, cwd=d, timeout=120)
    return None if r.returncode == 0 else first_error(r.stdout.decode("utf-8", "replace"))


def measure():
    out = {"compilers": versions(), "projects": []}
    for p in PROJECTS:
        d = os.path.join(WORK, slug(p))
        fixed = d + ".fixed"
        shutil.rmtree(fixed, ignore_errors=True)
        shutil.copytree(d, fixed, ignore=shutil.ignore_patterns(".git"), symlinks=True)
        books = include(p, d)
        r = subprocess.run([TOOL, "--format", "json", *books, *p["scan"]], cwd=d, capture_output=True, text=True)
        files = json.loads(r.stdout)
        subprocess.run([TOOL, "--fix=all", *books, *p["scan"]], cwd=fixed, capture_output=True)
        rules, fixes = Counter(), Counter()
        for f in files:
            for x in f["report"]["findings"]:
                rules[x["rule"]] += 1
                fixes[x["fix"]] += 1
        row = {k: p[k] for k in ("name", "about", "repo", "commit", "license")}
        row.update(files=len(files), lines=sum(f["report"]["lines"] for f in files),
                   with_findings=sum(bool(f["report"]["findings"]) for f in files),
                   rules=dict(rules.most_common()), fixes=dict(fixes), compile={})
        srcs = sorted({s for g in p["compile"] for s in glob.glob(g, root_dir=d, recursive=True)})
        jobs = [(when, c, s) for when in ("before", "after") for c in ("gnucobol", "gcobol") for s in srcs]
        with ThreadPoolExecutor(os.cpu_count()) as pool:
            res = list(pool.map(lambda j: takes(p, d if j[0] == "before" else fixed, j[1], j[2]), jobs))
        for (when, c, s), err in zip(jobs, res):
            n = row["compile"].setdefault(c, {}).setdefault(when, {"ok": 0, "errors": Counter()})
            n["ok"] += err is None
            if err:
                n["errors"][err] += 1
        for c, whens in row["compile"].items():
            for when, n in whens.items():
                print(p["name"], c, when, f"{n['ok']}/{len(srcs)}", n["errors"].most_common(6))
                n["errors"] = n["errors"].most_common(3)
        row["compiled"] = len(srcs)
        out["projects"].append(row)
    os.makedirs(os.path.join(ROOT, "data"), exist_ok=True)
    with open(os.path.join(ROOT, "data", "projects.json"), "w") as f:
        json.dump(out, f, indent=1)
        f.write("\n")


if __name__ == "__main__":
    {"fetch": fetch, "measure": measure}[sys.argv[1]]()
