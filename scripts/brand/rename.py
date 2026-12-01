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

A rule is (pattern, replacement) or (pattern, replacement, scope). The scope
tells where in a source file the rule applies: "all" (the default) is the whole
file, "text" is only the strings and comments of a source file (and the whole
of any other file), and "code" is only the code of a source file between its
strings and comments. A fourth item limits the rule to files with those
extensions.

Names that a stored value still needs, such as the table names of an existing
database, are protected: a step keeps them as they are. See PROTECTED in
rename_steps.py.
"""
import re
import subprocess
import sys
from pathlib import Path

from brandlib import ROOT, read_text, tracked_files
from rename_steps import MOVES, PROTECTED, SKIP_PREFIXES, STEPS

RUST = {".rs"}
JS = {".ts", ".tsx", ".js", ".mjs", ".cjs", ".vue"}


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


def segments(text, suffix):
    """Split source text into (kind, text) pieces: "code" or "text" (a string or a comment)."""
    rust = suffix in RUST
    out = []
    i = 0
    start = 0
    n = len(text)

    def cut(end, kind):
        nonlocal start
        if end > start:
            out.append((kind, text[start:end]))
        start = end

    while i < n:
        c = text[i]
        nxt = text[i + 1] if i + 1 < n else ""
        if c == "/" and nxt == "/":
            cut(i, "code")
            j = text.find("\n", i)
            i = n if j < 0 else j
            cut(i, "text")
        elif c == "/" and nxt == "*":
            cut(i, "code")
            j = text.find("*/", i + 2)
            i = n if j < 0 else j + 2
            cut(i, "text")
        elif rust and c in "rb" and re.match(r"b?r#*\"", text[i:i + 12]) and (
            i == 0 or not (text[i - 1].isalnum() or text[i - 1] == "_")
        ):
            m = re.match(r"b?r(#*)\"", text[i:])
            closing = '"' + m.group(1)
            cut(i, "code")
            j = text.find(closing, i + m.end())
            i = n if j < 0 else j + len(closing)
            cut(i, "text")
        elif c == '"' or (not rust and c in "'`"):
            cut(i, "code")
            quote = c
            i += 1
            while i < n and text[i] != quote and (rust or quote == "`" or text[i] != "\n"):
                i += 2 if text[i] == "\\" else 1
            i += 1
            cut(min(i, n), "text")
        elif rust and c == "'":
            m = re.match(r"'(\\.[^']*|[^\\'])'", text[i:])
            if m:
                cut(i, "code")
                i += m.end()
                cut(i, "text")
            else:
                i += 1
        else:
            i += 1
    cut(n, "code")
    return out


def apply_rule(text, suffix, pattern, replacement, scope, exts):
    if exts is not None and suffix not in exts:
        return text
    source = suffix in RUST or suffix in JS
    if scope == "all" or (scope == "text" and not source):
        return pattern.sub(replacement, text)
    if not source:
        return text
    wanted = scope
    return "".join(
        pattern.sub(replacement, piece) if kind == wanted else piece
        for kind, piece in segments(text, suffix)
    )


def compile_rules(rules):
    compiled = []
    for rule in rules:
        pattern, replacement = rule[0], rule[1]
        scope = rule[2] if len(rule) > 2 else "all"
        exts = rule[3] if len(rule) > 3 else None
        paths = rule[4] if len(rule) > 4 else None
        compiled.append((re.compile(pattern, re.M), replacement, scope, exts, paths))
    return compiled


def apply_rules(text, path, rules):
    suffix = Path(path).suffix
    text, saved = protect(text)
    for pattern, replacement, scope, exts, paths in rules:
        if paths is not None and not path.startswith(paths):
            continue
        text = apply_rule(text, suffix, pattern, replacement, scope, exts)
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
    rules = compile_rules(STEPS[step])
    for old, new in MOVES.get(step, []):
        print(f"move {old} -> {new}")
        if not dry and ((ROOT / old).exists() or (ROOT / old).is_symlink()):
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
        new = apply_rules(text, path, rules)
        if new != text:
            changed += 1
            print(f"rewrite {path}")
            if not dry:
                target.write_text(new, encoding="utf-8")
    print(f"{changed} files {'would change' if dry else 'changed'}")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
