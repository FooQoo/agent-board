#!/usr/bin/env python3
"""Write the files that cannot read brand.toml while they run, from brand.toml.

Usage: generate.py [--check]

Without an option it writes the files. With --check it writes nothing and exits
1 when a file differs from what the definition produces, or when a folder holds
a stale copy under an earlier name. CI runs --check.

The files are:
- the plugin (manifests, hooks, Skills), its two marketplace catalogs, and the
  Skill links under .claude/skills, from the templates in scripts/brand/templates
  (`@@key@@` stands for a value of brand.toml; `@@version@@` is the Cargo version);
- the package and binary names and the repository links in Cargo.toml;
- web/src/shared/brand.generated.ts, which the web code reads;
- docs/.vitepress/repo.ts, which the documentation site reads.
"""
import os
import re
import sys
from pathlib import Path

from brandlib import ROOT, load_brand, render

TEMPLATES = ROOT / "scripts" / "brand" / "templates"

# (template under scripts/brand/templates, output path; both may hold @@key@@)
FILES = (
    ("plugin/.claude-plugin/plugin.json", "plugins/@@plugin@@/.claude-plugin/plugin.json"),
    ("plugin/.codex-plugin/plugin.json", "plugins/@@plugin@@/.codex-plugin/plugin.json"),
    ("plugin/hooks/claude.json", "plugins/@@plugin@@/hooks/claude.json"),
    ("plugin/hooks/codex.json", "plugins/@@plugin@@/hooks/codex.json"),
    ("plugin/skills/@@skill@@/SKILL.md", "plugins/@@plugin@@/skills/@@skill@@/SKILL.md"),
    ("plugin/skills/remote/SKILL.md", "plugins/@@plugin@@/skills/remote/SKILL.md"),
    ("plugin/skills/orchestrate/SKILL.md", "plugins/@@plugin@@/skills/orchestrate/SKILL.md"),
    ("claude-marketplace.json", ".claude-plugin/marketplace.json"),
    ("codex-marketplace.json", ".agents/plugins/marketplace.json"),
    ("docs-repo.ts", "docs/.vitepress/repo.ts"),
)

# Skills of the plugin that the repository's own agents also use, as links.
LINKED_SKILLS = ("@@skill@@", "remote")

WEB_MODULE = "web/src/shared/brand.generated.ts"


def web_module(brand):
    def quote(value):
        return "'" + value.replace("\\", "\\\\").replace("'", "\\'") + "'"

    fields = (
        ("name", "name"),
        ("shortName", "short_name"),
        ("command", "command"),
        ("id", "id"),
        ("envPrefix", "env_prefix"),
        ("headerPrefix", "header_prefix"),
        ("repository", "repository"),
    )
    lines = ["// Generated from brand.toml by scripts/brand/generate.py. Do not edit."]
    lines.append("export const BRAND = {")
    lines += [f"  {field}: {quote(brand[key])}," for field, key in fields]
    lines.append("} as const;")
    return "\n".join(lines) + "\n"


def cargo_manifest(text, brand):
    """Cargo.toml with the package and binary names and the repository links."""
    link = f"https://github.com/{brand['repository']}"
    text = re.sub(r'^name = ".*"$', f'name = "{brand["crate"]}"', text, count=1, flags=re.M)
    text = re.sub(r'^repository = ".*"$', f'repository = "{link}"', text, count=1, flags=re.M)
    text = re.sub(r'^homepage = ".*"$', f'homepage = "{link}"', text, count=1, flags=re.M)
    return re.sub(
        r'(\[\[bin\]\]\nname = )".*"', rf'\g<1>"{brand["command"]}"', text, count=1
    )


def expected_files(brand):
    """Output path to its expected text."""
    out = {}
    for template, target in FILES:
        text = (TEMPLATES / template).read_text(encoding="utf-8")
        out[render(target, brand)] = render(text, brand)
    out[WEB_MODULE] = web_module(brand)
    manifest = (ROOT / "Cargo.toml").read_text(encoding="utf-8")
    out["Cargo.toml"] = cargo_manifest(manifest, brand)
    return out


def expected_links(brand):
    """Link path to its target."""
    plugin = brand["plugin"]
    return {
        f".claude/skills/{render(skill, brand)}": f"../../plugins/{plugin}/skills/{render(skill, brand)}"
        for skill in LINKED_SKILLS
    }


def stale_paths(brand):
    """Folders and links an earlier brand left behind."""
    stale = []
    plugins = ROOT / "plugins"
    if plugins.is_dir():
        stale += [
            f"plugins/{entry.name}"
            for entry in sorted(plugins.iterdir())
            if entry.name != brand["plugin"] and not entry.name.startswith(".")
        ]
    links = expected_links(brand)
    skills = ROOT / ".claude" / "skills"
    if skills.is_dir():
        stale += [
            f".claude/skills/{entry.name}"
            for entry in sorted(skills.iterdir())
            if f".claude/skills/{entry.name}" not in links
        ]
    return stale


def main(argv):
    check = "--check" in argv
    brand = load_brand()
    problems = []
    for path, text in expected_files(brand).items():
        target = ROOT / path
        current = target.read_text(encoding="utf-8") if target.is_file() else None
        if current == text:
            continue
        problems.append(path)
        if not check:
            target.parent.mkdir(parents=True, exist_ok=True)
            target.write_text(text, encoding="utf-8")
    for path, destination in expected_links(brand).items():
        link = ROOT / path
        if link.is_symlink() and os.readlink(link) == destination:
            continue
        problems.append(path)
        if not check:
            link.parent.mkdir(parents=True, exist_ok=True)
            if link.is_symlink() or link.exists():
                link.unlink()
            link.symlink_to(destination)
    stale = stale_paths(brand)
    if check:
        for path in problems:
            print(f"generate: {path} does not match brand.toml", file=sys.stderr)
        for path in stale:
            print(f"generate: {path} belongs to an earlier brand", file=sys.stderr)
        if problems or stale:
            print("Run `python3 scripts/brand/generate.py` and move or remove stale paths.", file=sys.stderr)
            return 1
        return 0
    for path in problems:
        print(f"wrote {path}")
    for path in stale:
        print(f"stale: {path} belongs to an earlier brand; move it with `git mv` or remove it")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
