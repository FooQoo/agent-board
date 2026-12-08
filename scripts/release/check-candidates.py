#!/usr/bin/env python3
"""Fail unless the candidates of one release run are the complete, matching set.

Usage: check-candidates.py --candidates DIR --version X.Y.Z --sha SHA --run-id ID
                           [--target TARGET ...] [--out DIR]

DIR holds one candidate-<target> directory per target, as downloaded from the
workflow artifacts. Without --target the set must be exactly the four release
targets (both macOS CPUs, Linux x86_64 and Windows x86_64); with --target, only
those. For every target the directory must hold exactly:

  * agboard-<version>-<target>.tar.gz (.zip for Windows), a readable archive
    whose members are exactly the binary, LICENSE and THIRD_PARTY_NOTICES.txt;
  * candidate.json whose version, target, sha, run_id and signed:false equal
    the expected values, so every asset comes from the same version, commit
    and workflow run.

A missing or extra directory, a missing or extra file, an unreadable archive or
any differing record fails the check; every problem is listed and nothing is
copied. On success, --out receives the archives (and nothing else).
"""
import argparse
import json
import shutil
import sys
import tarfile
import zipfile
from pathlib import Path

TARGETS = (
    "aarch64-apple-darwin",
    "x86_64-apple-darwin",
    "x86_64-unknown-linux-gnu",
    "x86_64-pc-windows-msvc",
)
NOTICES = ("LICENSE", "THIRD_PARTY_NOTICES.txt")


def archive_name(version, target):
    ext = "zip" if target.endswith("-windows-msvc") else "tar.gz"
    return f"agboard-{version}-{target}.{ext}"


def members(path):
    if path.name.endswith(".zip"):
        with zipfile.ZipFile(path) as zf:
            return {m.filename for m in zf.infolist()}
    with tarfile.open(path, "r:gz") as tar:
        return {m.name for m in tar.getmembers()}


def check_target(root, target, want, problems):
    directory = root / f"candidate-{target}"
    name = archive_name(want["version"], target)
    if not directory.is_dir():
        problems.append(f"{target}: no candidate (the build did not finish or was not uploaded)")
        return None
    found = {p.name for p in directory.iterdir()}
    expected = {name, "candidate.json"}
    if found != expected:
        problems.append(f"{target}: files differ: missing {sorted(expected - found)}, unexpected {sorted(found - expected)}")
    record_path = directory / "candidate.json"
    if record_path.is_file():
        try:
            record = json.loads(record_path.read_text(encoding="utf-8"))
        except (ValueError, OSError):
            problems.append(f"{target}: candidate.json is unreadable")
            record = None
        if isinstance(record, dict):
            full = dict(want, target=target, signed=False)
            for key, value in full.items():
                if record.get(key) != value:
                    problems.append(f"{target}: candidate.json {key} is {record.get(key)!r}, expected {value!r}")
        elif record is not None:
            problems.append(f"{target}: candidate.json is not an object")
    archive = directory / name
    if not archive.is_file():
        return None
    binary = "agboard.exe" if target.endswith("-windows-msvc") else "agboard"
    try:
        names = members(archive)
    except (tarfile.TarError, zipfile.BadZipFile, OSError):
        problems.append(f"{target}: {name} cannot be read")
        return None
    if names != {binary, *NOTICES}:
        problems.append(f"{target}: {name} holds {sorted(names)}, expected {sorted({binary, *NOTICES})}")
    return archive


def main():
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--candidates", required=True)
    parser.add_argument("--version", required=True)
    parser.add_argument("--sha", required=True)
    parser.add_argument("--run-id", required=True)
    parser.add_argument("--target", action="append", choices=TARGETS)
    parser.add_argument("--out")
    args = parser.parse_args()
    root = Path(args.candidates)
    targets = tuple(args.target) if args.target else TARGETS
    problems = []
    present = {p.name for p in root.iterdir()} if root.is_dir() else set()
    for extra in sorted(present - {f"candidate-{t}" for t in targets}):
        problems.append(f"unexpected entry in the candidate set: {extra}")
    want = {"version": args.version, "sha": args.sha, "run_id": str(args.run_id)}
    archives = [a for a in (check_target(root, t, want, problems) for t in targets) if a]
    if problems or len(archives) != len(targets):
        for problem in problems:
            print(f"check-candidates: {problem}", file=sys.stderr)
        print("check-candidates: FAILED, the release must not be published", file=sys.stderr)
        return 1
    if args.out:
        out = Path(args.out)
        out.mkdir(parents=True, exist_ok=True)
        for archive in archives:
            shutil.copyfile(archive, out / archive.name)
    print(f"check-candidates: {len(targets)} targets of {args.version} from {args.sha[:12]} run {args.run_id}: ok")
    return 0


if __name__ == "__main__":
    sys.exit(main())
