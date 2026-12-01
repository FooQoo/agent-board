#!/usr/bin/env python3
"""Rewrite the names of an earlier brand in tracked files, one step at a time.

Usage: rename.py STEP [--dry-run]
       rename.py --list

After you change brand.toml and run generate.py, `check.py` lists what still
names the earlier brand. A step of this script rewrites one kind of name in
every tracked text file, in the same pass, so the next rebrand is a matter of
writing the step's rules and reading the diff. Steps and rules live in
rename_steps.py. History (past release notes) and this folder are never
rewritten.

Names that a stored value still needs, such as the table names of an existing
database, are protected: a step keeps them as they are. See PROTECTED in
rename_steps.py.
"""
import re
import subprocess
import sys

from brandlib import ROOT, read_text, tracked_files
from rename_steps import MOVES, PROTECTED, SKIP_PREFIXES, STEPS


def skipped(path):
    return any(path == prefix or path.startswith(prefix) for prefix in SKIP_PREFIXES)


def protect(text):
    saved = []

    def keep(match):
        saved.append(match.group(0))
        return f"\x00{len(saved) - 1}\x00"

    return re.sub(PROTECTED, keep, text), saved


def restore(text, saved):
    return re.sub(r"\x00(\d+)\x00", lambda m: saved[int(m.group(1))], text)


def apply_rules(text, rules):
    text, saved = protect(text)
    for pattern, replacement in rules:
        text = re.sub(pattern, replacement, text)
    return restore(text, saved)


def main(argv):
    if "--list" in argv or not argv:
        for name in STEPS:
            print(name)
        return 0
    step = argv[0]
    dry = "--dry-run" in argv
    if step not in STEPS:
        print(f"rename: unknown step {step}; known: {', '.join(STEPS)}", file=sys.stderr)
        return 2
    rules = [(re.compile(pattern), replacement) for pattern, replacement in STEPS[step]]
    moves = MOVES.get(step, [])
    for old, new in moves:
        print(f"move {old} -> {new}")
        if not dry and (ROOT / old).exists():
            (ROOT / new).parent.mkdir(parents=True, exist_ok=True)
            subprocess.run(["git", "mv", old, new], cwd=ROOT, check=True)
    changed = 0
    for path in tracked_files():
        if skipped(path):
            continue
        target = ROOT / path
        text = read_text(target)
        if text is None:
            continue
        new = apply_rules(text, rules)
        if new != text:
            changed += 1
            print(f"rewrite {path}")
            if not dry:
                target.write_text(new, encoding="utf-8")
    print(f"{changed} files {'would change' if dry else 'changed'}")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
