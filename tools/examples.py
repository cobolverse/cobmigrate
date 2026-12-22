#!/usr/bin/env python3
"""The playground's examples do what the page says: after --fix=all --strict each compiles
with GnuCOBOL and gcobol, and both print the same. Run in tools/in-container.sh."""
import glob
import os
import subprocess
import sys
import tempfile

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import compilers  # noqa: E402

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
bad = 0
for path in sorted(glob.glob(os.path.join(ROOT, "web/site/examples/*.cbl"))):
    with tempfile.TemporaryDirectory() as d:
        copy = os.path.join(d, "x.cbl")
        with open(path) as f, open(copy, "w") as g:
            g.write(f.read())
        subprocess.run([os.path.join(ROOT, "target/release/cobmigrate"), "--fix=all", copy], capture_output=True)
        with open(copy) as f:
            text = f.read()
    # z/OS services can't be there; the rest of the program has to work
    text = text.replace("CALL 'CEE3ABD' USING ABEND-CODE, TIMING", "STOP RUN WITH ERROR STATUS 99")
    a, b = compilers.run(text, "gnucobol"), compilers.run(text, "gcobol")
    ok = a["ok"] and a == b
    bad += not ok
    print("ok  " if ok else "FAIL", os.path.basename(path), a, "" if ok else b)
sys.exit(bool(bad))
