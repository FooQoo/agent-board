"""The rules of rename.py: which names each step rewrites.

A step is a list of (regular expression, replacement) pairs, applied in order to
every tracked text file that is not skipped. MOVES lists files and folders that
a step renames first, with `git mv`.
"""

# Files and folders that are never rewritten: history, and the scripts that name the
# earlier brands on purpose.
SKIP_PREFIXES = (
    "releases/",
    "docs/releases.md",
    "docs/ja/releases.md",
    "scripts/brand/",
    "brand.toml",
    "Cargo.lock",
    "web/pnpm-lock.yaml",
    "e2e/pnpm-lock.yaml",
    "docs/pnpm-lock.yaml",
)

# Text a step must keep as it is: names that a stored value still needs.
PROTECTED = r"(?!x)x"

STEPS = {}

MOVES = {}
