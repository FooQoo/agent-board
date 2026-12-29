#!/usr/bin/env bash
# Pack a release binary into agboard-<version>-<target>.tar.gz (a .zip with
# agboard.exe for the Windows target).
#
# Usage: package.sh <target> <binary> <out-dir>
#
# The archive holds exactly agboard (agboard.exe on Windows), LICENSE and
# THIRD_PARTY_NOTICES.txt. The
# binary is packed as given: any strip step must run before this script, and
# before signing. The script refuses a binary built for another CPU.
set -euo pipefail

target=${1:?usage: package.sh <target> <binary> <out-dir>}
binary=${2:?usage: package.sh <target> <binary> <out-dir>}
out_dir=${3:?usage: package.sh <target> <binary> <out-dir>}
root=$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)

case "$target" in
  aarch64-apple-darwin) arch=arm64 ;;
  x86_64-apple-darwin) arch=x86_64 ;;
  x86_64-unknown-linux-gnu) arch=elf-x86-64 ;;
  aarch64-unknown-linux-gnu) arch=elf-aarch64 ;;
  x86_64-pc-windows-msvc) arch=pe-x86-64 ;;
  *) echo "package: unsupported target: $target" >&2; exit 1 ;;
esac

version=$(sed -n 's/^version = "\(.*\)"$/\1/p' "$root/Cargo.toml" | head -n 1)
[ -n "$version" ] || { echo "package: no version in Cargo.toml" >&2; exit 1; }
[ -f "$binary" ] || { echo "package: no such binary: $binary" >&2; exit 1; }

if [ "$arch" = pe-x86-64 ]; then
  # Git Bash may have no `file`: read the PE header (MZ, e_lfanew, "PE\0\0", machine 0x8664).
  [ "$(od -An -c -N2 "$binary" | tr -d ' ')" = MZ ] || { echo "package: $binary is not a PE executable" >&2; exit 1; }
  pe_offset=$(od -An -tu4 -j60 -N4 "$binary" | tr -d ' ')
  [ "$(od -An -tx1 -j"$pe_offset" -N4 "$binary" | tr -d ' ')" = 50450000 ] || { echo "package: $binary has no PE signature" >&2; exit 1; }
  machine=$(od -An -tx1 -j$((pe_offset + 4)) -N2 "$binary" | tr -d ' ')
  [ "$machine" = 6486 ] || { echo "package: $binary has PE machine bytes '$machine', expected 6486 (x86-64)" >&2; exit 1; }
elif [ "$arch" = elf-x86-64 ]; then
  kind=$(file -b "$binary")
  case "$kind" in
    *"ELF 64-bit"*"x86-64"*) ;;
    *) echo "package: $binary is '$kind', expected an x86-64 ELF executable" >&2; exit 1 ;;
  esac
elif [ "$arch" = elf-aarch64 ]; then
  kind=$(file -b "$binary")
  case "$kind" in
    *"ELF 64-bit"*"ARM aarch64"*) ;;
    *) echo "package: $binary is '$kind', expected an AArch64 ELF executable" >&2; exit 1 ;;
  esac
else
  actual=$(lipo -archs "$binary" 2>/dev/null || true)
  if [ "$actual" != "$arch" ]; then
    echo "package: $binary holds '${actual:-no Mach-O slice}', expected only '$arch'" >&2
    exit 1
  fi
fi

stage=$(mktemp -d)
trap 'rm -rf "$stage"' EXIT
mkdir -p "$out_dir"

if [ "$arch" = pe-x86-64 ]; then
  name="agboard-$version-$target.zip"
  install -m 755 "$binary" "$stage/agboard.exe"
  install -m 644 "$root/LICENSE" "$stage/LICENSE"
  install -m 644 "$root/THIRD_PARTY_NOTICES.txt" "$stage/THIRD_PARTY_NOTICES.txt"
  out_abs=$(cd "$out_dir" && pwd)
  rm -f "$out_abs/$name"
  # 7-Zip ships on the Windows runners; its directory may not be on Git Bash's PATH.
  seven=$(command -v 7z || true)
  [ -n "$seven" ] || seven="/c/Program Files/7-Zip/7z.exe"
  [ -x "$seven" ] || { echo "package: 7z is required to write the ZIP" >&2; exit 1; }
  (cd "$stage" && "$seven" a -tzip -mx=9 -bd "$(cygpath -m "$out_abs/$name" 2>/dev/null || echo "$out_abs/$name")" agboard.exe LICENSE THIRD_PARTY_NOTICES.txt >/dev/null)
  echo "$out_dir/$name"
  exit 0
fi

name="agboard-$version-$target.tar.gz"
install -m 755 "$binary" "$stage/agboard"
install -m 644 "$root/LICENSE" "$stage/LICENSE"
install -m 644 "$root/THIRD_PARTY_NOTICES.txt" "$stage/THIRD_PARTY_NOTICES.txt"
# Fixed timestamps and no gzip header time keep equal inputs byte-identical.
touch -t 202601010000 "$stage/agboard" "$stage/LICENSE" "$stage/THIRD_PARTY_NOTICES.txt"

owner=()
# GNU tar records the builder's user and group unless told otherwise.
if tar --version 2>/dev/null | grep -q "GNU tar"; then owner=(--owner=0 --group=0 --numeric-owner); fi
COPYFILE_DISABLE=1 tar ${owner[@]+"${owner[@]}"} -cf - -C "$stage" agboard LICENSE THIRD_PARTY_NOTICES.txt | gzip -n -9 > "$out_dir/$name"
echo "$out_dir/$name"
