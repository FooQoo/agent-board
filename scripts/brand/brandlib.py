"""Shared helpers of the brand scripts: the definition, the tracked files, and templates.

The definition is brand.toml at the repository root. Every script here reads it
instead of writing a name out.
"""
import re
import subprocess
import tomllib
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]

KEYS = (
    "name",
    "short_name",
    "command",
    "crate",
    "id",
    "env_prefix",
    "data_dir",
    "db_file",
    "storage_format",
    "header_prefix",
    "marker",
    "plugin",
    "marketplace",
    "skill",
    "repository",
    "formula",
    "signing_identifier",
    "keychain_service",
)


def load_brand(root=ROOT, definition=None):
    """The values of brand.toml (or of `definition`, a file), plus the names derived from them."""
    path = Path(definition) if definition else root / "brand.toml"
    values = tomllib.loads(path.read_text(encoding="utf-8"))
    missing = [key for key in KEYS if key not in values]
    if missing:
        raise SystemExit(f"brand.toml is missing: {', '.join(missing)}")
    values["repo_name"] = values["repository"].split("/", 1)[1]
    values["version"] = package_version(root)
    return values


def package_version(root=ROOT):
    data = tomllib.loads((root / "Cargo.toml").read_text(encoding="utf-8"))
    return data["package"]["version"]


def render(text, brand):
    """`text` with every `@@key@@` replaced by the brand's value."""

    def value(match):
        key = match.group(1)
        if key not in brand:
            raise SystemExit(f"unknown template key @@{key}@@")
        return brand[key]

    return re.sub(r"@@([a-z_]+)@@", value, text)


def tracked_files(root=ROOT):
    """Every tracked path, relative to the root, that still exists."""
    out = subprocess.run(
        ["git", "ls-files", "-z"], cwd=root, check=True, capture_output=True
    ).stdout
    names = [name for name in out.decode("utf-8").split("\0") if name]
    return [name for name in names if (root / name).exists() or (root / name).is_symlink()]


def read_text(path):
    """The text of a file, or None for a binary file or a link."""
    if path.is_symlink() or not path.is_file():
        return None
    try:
        return path.read_text(encoding="utf-8")
    except UnicodeDecodeError:
        return None
