#!/usr/bin/env python3
"""Fail when a tracked file holds a name that brand.toml no longer defines.

Usage: check.py [--summary] [--brand FILE]

The names of the earlier brands are listed below. A name stops being checked
while brand.toml itself uses it, so the check always rejects the names the
definition does not hold. The database names that an existing file keeps (PROTECTED in
rename_steps.py) are no hit. Files that may keep earlier names are listed in
scripts/brand/allowlist.toml with the reason: history (past release notes) and
names that are still moving to the new brand. The list shrinks as the move
proceeds, and ends with history only.

With --summary it prints the number of hits per file instead of every line. With --brand FILE
it checks against another definition, to see what a rebrand to FILE would leave behind.
"""
import fnmatch
import re
import sys
import tomllib
from collections import Counter

from brandlib import ROOT, load_brand, read_text, tracked_files
from rename_steps import PROTECTED

# label -> pattern. A hit is a name of an earlier brand.
EARLIER_NAMES = {
    "product name": r"Remote Agent Project|Remote-Agent-Project|remote_agent_project|RemoteAgentProject",
    "repository or crate name": r"remote-agent-project",
    "command": r"(?<![A-Za-z0-9])rap(?![a-z])|Rap(?=[A-Z])",
    "environment prefix or short name": r"(?<![A-Za-z0-9])RAP(?![A-Za-z])",
    "agpj command": r"(?<![A-Za-z0-9])(?:agpj|AGPJ)(?![a-z])",
    "agpj product name": r"(?<!Remote )Agent Project",
    "agpj data folder": r"\.agent-project\b",
}

ALLOWLIST = ROOT / "scripts" / "brand" / "allowlist.toml"


def active_patterns(brand):
    """The patterns of names the definition does not hold."""
    values = [value for key, value in brand.items() if isinstance(value, str)]
    active = {}
    for label, pattern in EARLIER_NAMES.items():
        compiled = re.compile(pattern)
        if not any(compiled.search(value) for value in values):
            active[label] = compiled
    return active


def load_allowlist():
    if not ALLOWLIST.is_file():
        return []
    return tomllib.loads(ALLOWLIST.read_text(encoding="utf-8")).get("allow", [])


def allowed(path, label, entries):
    for entry in entries:
        if not any(
            fnmatch.fnmatch(path, glob) or path.startswith(glob.rstrip("*"))
            for glob in entry["paths"]
        ):
            continue
        names = entry.get("names")
        if names is None or label in names:
            return True
    return False


def main(argv):
    definition = argv[argv.index("--brand") + 1] if "--brand" in argv else None
    brand = load_brand(definition=definition)
    patterns = active_patterns(brand)
    entries = load_allowlist()
    for entry in entries:
        if not entry.get("reason") or not entry.get("paths"):
            print("check: every allowlist entry needs `paths` and a `reason`", file=sys.stderr)
            return 2
    hits = []
    for path in tracked_files():
        text = read_text(ROOT / path)
        if text is None:
            continue
        for number, line in enumerate(text.splitlines(), start=1):
            # Stored names (see PROTECTED) are no hit.
            seen = re.sub(PROTECTED, "", line)
            for label, pattern in patterns.items():
                if pattern.search(seen) and not allowed(path, label, entries):
                    hits.append((path, number, label, line.strip()))
    if not hits:
        return 0
    if "--summary" in argv:
        counts = Counter((path, label) for path, _, label, _ in hits)
        for (path, label), count in sorted(counts.items()):
            print(f"{count:5d}  {path}  [{label}]")
    else:
        for path, number, label, line in hits:
            print(f"{path}:{number}: [{label}] {line[:160]}")
    print(
        f"check: {len(hits)} places hold names that brand.toml does not define.\n"
        "Run `python3 scripts/brand/rename.py` or fix them by hand; history may be listed in "
        "scripts/brand/allowlist.toml with a reason.",
        file=sys.stderr,
    )
    return 1


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
