#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""Fails if a workflow loses what the CI limits rest on: python3 -I .github/check_workflows.py.

Every test binary runs under .github/limit.sh, the runner .cargo/config.toml names, and tests/limits.rs fails when
one does not. Miri runs its own runner instead, so each cargo miri test must go through limit.sh itself; and every
job needs a timeout-minutes. It also feeds coverage.py the exports it must fail, as coverage.py merges the
instantiations of generic code, which llvm-cov's own summary counts apart.
"""

import json
import pathlib
import re
import subprocess
import sys
import tempfile

import yaml

GITHUB = pathlib.Path(__file__).resolve().parent
ROOT = GITHUB.parent
# A Miri run of the tests, with any toolchain or global flag; a build with --no-run needs no limit.
MIRI_TESTS = re.compile(r"\bcargo\b(\s+\S+)*?\s+miri\s+test\b")
# What a limited run looks like: limit.sh runs the cargo that runs Miri.
LIMITED = re.compile(r"\.github/limit\.sh\s+cargo\b")


def check_workflows() -> list[str]:
    problems = []
    for path in sorted((GITHUB / "workflows").glob("*.yml")):
        for name, job in yaml.safe_load(path.read_text())["jobs"].items():
            where = f"{path.name}: job {name}"
            if "timeout-minutes" not in job:
                problems.append(f"{where} has no timeout-minutes")
            for step in job.get("steps", []):
                for command in unlimited_miri(step.get("run", "")):
                    problems.append(f"{where} runs Miri without .github/limit.sh: {command}")
    return problems


def unlimited_miri(script: str) -> list[str]:
    """Returns the commands of a `run:` script that run Miri's tests outside .github/limit.sh.

    A command goes on over a backslash and a newline, and a trailing comment is not part of it.
    """
    found = []
    for line in re.sub(r"\\\n\s*", " ", script).splitlines():
        line = re.sub(r"\s#.*$", "", line)
        # `a && b`, `a || b` and `a; b` are commands of their own.
        for command in re.split(r"&&|\|\||;", line):
            if MIRI_TESTS.search(command) and "--no-run" not in command and not LIMITED.search(command):
                found.append(command.strip())
    return found


def check_miri_pattern() -> list[str]:
    """Feeds unlimited_miri the ways a Miri run slips past a per-line search, and the limited runs it must pass."""
    limited = ".github/limit.sh cargo miri test --locked $ARGS"
    cases = [
        (limited, False, "flags a limited run"),
        ('MIRIFLAGS="$FLAGS" ' + limited, False, "flags a limited run with an environment"),
        ("cargo miri test --locked --no-run", False, "flags a build with --no-run"),
        ("cargo miri test --locked $ARGS", True, "passes an unlimited run"),
        ("cargo miri \\\n  test --locked $ARGS", True, "passes a run that continues on the next line"),
        ("cargo --locked miri test $ARGS", True, "passes a run with a global flag before miri"),
        ("cargo +nightly miri test $ARGS", True, "passes a run with a toolchain"),
        ("cargo miri test $ARGS # .github/limit.sh", True, "passes a run that names limit.sh in a comment"),
        (".github/limit.sh true; cargo miri test $ARGS", True, "passes a run after a limited command"),
        ("cargo miri test --locked && cargo miri test --no-run", True, "lets a --no-run build exempt a run before it"),
        ("cargo miri test --locked --no-run; cargo miri test --locked $ARGS", True, "lets a --no-run build exempt a run after it"),
        (".github/limit.sh cargo miri test --locked; cargo miri test --locked $ARGS", True, "lets a limited run exempt a run after it"),
    ]
    return [f"unlimited_miri {what}" for script, want, what in cases if bool(unlimited_miri(script)) != want]


def coverage(regions: list[tuple[str, int]]) -> int:
    """Runs coverage.py on an export of one function per (file, count), all at the same place."""
    functions = [{"filenames": [name], "regions": [[1, 1, 1, 9, count, 0, 0, 0]]} for name, count in regions]
    with tempfile.TemporaryFile("w+") as export:
        json.dump({"data": [{"functions": functions}]}, export)
        export.seek(0)
        return subprocess.run(
            [sys.executable, "-I", str(GITHUB / "coverage.py")], stdin=export, capture_output=True, check=False
        ).returncode


def check_coverage_script() -> list[str]:
    src = str(ROOT / "src/lib.rs")
    # A checkout under a directory named src: its tests are not the crate's src/.
    outside = "/home/user/src/wavl/tests/model.rs"
    cases = [
        ([(src, 1), (outside, 0)], 0, "counts a region outside the checkout's src/"),
        ([(src, 0), (src, 3)], 0, "does not merge the instantiations of a region"),
        ([(src, 3), (src, 0)], 0, "does not merge the instantiations of a region"),
        ([(src, 0)], 1, "passes a region that never ran"),
        ([(outside, 1)], 1, "passes an export with no region of src/"),
    ]
    return [f"coverage.py {what}" for regions, want, what in cases if coverage(regions) != want]


def main() -> int:
    problems = check_workflows() + check_miri_pattern() + check_coverage_script()
    for problem in problems:
        print(f"::error::{problem}")
    return 1 if problems else 0


if __name__ == "__main__":
    sys.exit(main())
