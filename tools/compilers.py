"""Compile and run one COBOL program with every compiler cobmigrate measures.

Needs GnuCOBOL 3.2 (cobc) and gcobol 16 on the PATH: tools/in-container.sh
runs a command where they are (Ubuntu 26.04).
"""
import os
import shutil
import subprocess
import tempfile

GCOBOL = os.environ.get("GCOBOL") or shutil.which("gcobol-16") or "gcobol"

# name -> command; "-o t.x t.cbl" is added
COMPILERS = {
    "cobol2014": ["cobc", "-x", "-std=cobol2014"],
    "gnucobol": ["cobc", "-x"],
    "gnucobol-mf": ["cobc", "-x", "-std=mf"],
    "gnucobol-ibm": ["cobc", "-x", "-std=ibm"],
    "gcobol": [GCOBOL, "-main"],
    "gcobol-mf": [GCOBOL, "-dialect", "mf", "-main"],
    "gcobol-ibm": [GCOBOL, "-dialect", "ibm", "-main"],
}


def versions():
    def first(cmd):
        return subprocess.run(cmd, capture_output=True, text=True).stdout.splitlines()[0]
    return {"gnucobol": first(["cobc", "--version"]), "gcobol": first([GCOBOL, "--version"])}


def first_error(log):
    for line in log.splitlines():
        if "error" in line.lower():
            return line.split("error:", 1)[-1].strip()[:160] or line.strip()[:160]
    return (log.strip().splitlines() or ["no executable"])[0][:160]


def run(source, compiler, copybooks=None, args=(), timeout=60):
    """{"ok": compiled, "out": stdout, "rc": exit status, "error": first error}"""
    with tempfile.TemporaryDirectory() as d:
        with open(os.path.join(d, "t.cbl"), "w", newline="") as f:
            f.write(source)
        for name, text in (copybooks or {}).items():
            with open(os.path.join(d, name), "w", newline="") as f:
                f.write(text)
        exe = os.path.join(d, "t.x")
        c = subprocess.run(COMPILERS[compiler] + ["-o", "t.x", "t.cbl"], cwd=d, timeout=timeout,
                           stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
        if not os.path.exists(exe):
            return {"ok": False, "error": first_error(c.stdout.decode("utf-8", "replace"))}
        env = {"PATH": os.environ["PATH"], "HOME": d, "TERM": "dumb"}
        try:
            r = subprocess.run([exe, *args], cwd=d, env=env, timeout=10, stdin=subprocess.DEVNULL,
                               stdout=subprocess.PIPE, stderr=subprocess.DEVNULL)
        except subprocess.TimeoutExpired:
            return {"ok": True, "out": "", "rc": "timeout"}
        return {"ok": True, "out": r.stdout.decode("latin-1"), "rc": r.returncode}
