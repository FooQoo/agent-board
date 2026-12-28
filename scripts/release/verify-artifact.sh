#!/usr/bin/env bash
# Check a release archive before it is trusted.
#
# Usage: verify-artifact.sh <archive> <target>
#
# Fails unless: the file name matches the Cargo.toml version and the target;
# the archive holds exactly agboard, LICENSE and THIRD_PARTY_NOTICES.txt; the
# two license files equal the repository files; the binary is a Mach-O for
# only the target CPU, built for macOS 15.0, and links only system libraries,
# or, for Windows, a ZIP holding agboard.exe, LICENSE and THIRD_PARTY_NOTICES.txt
# whose binary is an x86-64 PE executable, or, for Linux, an x86-64 or AArch64 ELF that needs only the C library's
# own shared libraries, at most GLIBC_MAX_VERSION (see below); and, when this machine can
# run it, the extracted binary reports its version
# and serves the embedded web UI. The serve check listens on VERIFY_PORT
# (default 9040) on 127.0.0.1 with a temporary AGBOARD_HOME.
set -euo pipefail

archive=${1:?usage: verify-artifact.sh <archive> <target>}
target=${2:?usage: verify-artifact.sh <archive> <target>}
root=$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)
port=${VERIFY_PORT:-9040}

fail() { echo "verify-artifact: $*" >&2; exit 1; }

case "$target" in
  aarch64-apple-darwin) arch=arm64 ;;
  x86_64-apple-darwin) arch=x86_64 ;;
  x86_64-unknown-linux-gnu) arch=x86_64-linux ;;
  aarch64-unknown-linux-gnu) arch=aarch64-linux ;;
  x86_64-pc-windows-msvc) arch=x86_64-windows ;;
  *) fail "unsupported target: $target" ;;
esac
version=$(sed -n 's/^version = "\(.*\)"$/\1/p' "$root/Cargo.toml" | head -n 1)
[ -f "$archive" ] || fail "no such archive: $archive"
if [ "$arch" = x86_64-windows ]; then expected="agboard-$version-$target.zip"; exe=agboard.exe; else expected="agboard-$version-$target.tar.gz"; exe=agboard; fi
[ "$(basename "$archive")" = "$expected" ] || fail "archive is named $(basename "$archive"), expected $expected"

# Byte order, so the expected list holds in every locale.
seven=""
if [ "$arch" = x86_64-windows ]; then
  seven=$(command -v 7z || true)
  [ -n "$seven" ] || seven="/c/Program Files/7-Zip/7z.exe"
  [ -x "$seven" ] || fail "7z is required to read the ZIP"
  native() { cygpath -m "$1" 2>/dev/null || echo "$1"; }
  listing=$("$seven" l -ba -slt "$(native "$archive")" | tr -d '\r' | sed -n 's/^Path = //p' | LC_ALL=C sort | tr '\n' ' ')
else
  listing=$(tar -tzf "$archive" | LC_ALL=C sort | tr '\n' ' ')
fi
for member in LICENSE THIRD_PARTY_NOTICES.txt "$exe"; do
  case " $listing" in *" $member "*) ;; *) fail "archive lacks $member" ;; esac
done
[ "$listing" = "LICENSE THIRD_PARTY_NOTICES.txt $exe " ] || fail "archive holds unexpected files: $listing"

work=$(mktemp -d)
server_pid=""
cleanup() {
  [ -z "$server_pid" ] || kill "$server_pid" 2>/dev/null || true
  rm -rf "$work"
}
trap cleanup EXIT
mkdir "$work/x"
if [ "$arch" = x86_64-windows ]; then
  "$seven" x -y -bd "-o$(native "$work/x")" "$(native "$archive")" >/dev/null
else
  tar -xzf "$archive" -C "$work/x"
fi
for file in LICENSE THIRD_PARTY_NOTICES.txt; do
  [ -s "$work/x/$file" ] || fail "$file is empty"
  cmp -s "$work/x/$file" "$root/$file" || fail "$file differs from the repository file"
done

bin="$work/x/$exe"
[ -x "$bin" ] || fail "$exe is not executable"
if [ "$arch" = x86_64-windows ]; then kind=""; else kind=$(file -b "$bin"); fi

if [ "$arch" = x86_64-windows ]; then
  # Git Bash may have no `file`: read the PE header (MZ, e_lfanew, "PE\0\0", machine 0x8664).
  [ "$(od -An -c -N2 "$bin" | tr -d ' ')" = MZ ] || fail "$exe is not a PE executable"
  pe_offset=$(od -An -tu4 -j60 -N4 "$bin" | tr -d ' ')
  [ "$(od -An -tx1 -j"$pe_offset" -N4 "$bin" | tr -d ' ')" = 50450000 ] || fail "$exe has no PE signature"
  machine=$(od -An -tx1 -j$((pe_offset + 4)) -N2 "$bin" | tr -d ' ')
  [ "$machine" = 6486 ] || fail "$exe has PE machine bytes '$machine', expected 6486 (x86-64)"
  echo "verify-artifact: $exe is an x86-64 PE executable (machine 0x8664)"
  runner=()
elif [ "$arch" = x86_64-linux ] || [ "$arch" = aarch64-linux ]; then
  # The runtime the Linux archive asks for: glibc 2.35 or later (Ubuntu 22.04, Debian 12, RHEL 10
  # and their successors) and nothing outside the C library.
  glibc_max=${GLIBC_MAX_VERSION:-2.35}
  if [ "$arch" = x86_64-linux ]; then
    case "$kind" in *"ELF 64-bit"*"x86-64"*) ;; *) fail "agboard is not an x86-64 ELF executable: $kind" ;; esac
    machine=x86_64 loader=ld-linux-x86-64.so.2
  else
    case "$kind" in *"ELF 64-bit"*"ARM aarch64"*) ;; *) fail "agboard is not an AArch64 ELF executable: $kind" ;; esac
    machine=aarch64 loader=ld-linux-aarch64.so.1
  fi
  command -v readelf >/dev/null && command -v objdump >/dev/null || fail "readelf and objdump are required (binutils)"
  allowed=" libc.so.6 libm.so.6 libgcc_s.so.1 libpthread.so.0 libdl.so.2 librt.so.1 $loader "
  needed=$(readelf -d "$bin" | sed -n 's/.*(NEEDED).*\[\(.*\)\]/\1/p')
  for library in $needed; do
    case "$allowed" in *" $library "*) ;; *) fail "agboard needs a library outside the C library: $library" ;; esac
  done
  newest=$(objdump -T "$bin" | grep -o 'GLIBC_[0-9][0-9.]*' | sed 's/GLIBC_//' | sort -t. -k1,1n -k2,2n -k3,3n | tail -n 1)
  [ -n "$newest" ] || fail "agboard names no glibc version"
  highest=$(printf '%s\n%s\n' "$newest" "$glibc_max" | sort -t. -k1,1n -k2,2n -k3,3n | tail -n 1)
  [ "$highest" = "$glibc_max" ] || fail "agboard needs glibc $newest, newer than $glibc_max"
  if [ "$(uname -s)-$(uname -m)" != "Linux-$machine" ]; then
    echo "verify-artifact: static checks passed; Linux binary not executed on $(uname -s)-$(uname -m)"
    exit 0
  fi
  runner=()
else
case "$kind" in *Mach-O*) ;; *) fail "agboard is not a Mach-O executable: $kind" ;; esac
command -v lipo >/dev/null && command -v otool >/dev/null || fail "lipo and otool are required (run on macOS)"
[ "$(lipo -archs "$bin")" = "$arch" ] || fail "agboard holds '$(lipo -archs "$bin")', expected only '$arch'"

minos=$(otool -l "$bin" | awk '/LC_BUILD_VERSION/{f=1} /LC_VERSION_MIN_MACOSX/{f=1} f && ($1=="minos"||$1=="version"){print $2; exit}')
[ "$minos" = "15.0" ] || fail "deployment target is '$minos', expected 15.0"

bad=$(otool -L "$bin" | tail -n +2 | awk '{print $1}' | grep -v -e '^/usr/lib/' -e '^/System/Library/' || true)
[ -z "$bad" ] || fail "agboard links non-system libraries: $bad"

host=$(uname -m)
runner=()
if [ "$host" != "$arch" ]; then
  if [ "$host" = arm64 ] && arch -x86_64 /usr/bin/true 2>/dev/null; then runner=(arch -x86_64); else
    echo "verify-artifact: static checks passed; $arch binary not executed on $host"
    exit 0
  fi
fi
fi

export AGBOARD_HOME="$work/home" HOME="$work/home" TZ=UTC
mkdir -p "$AGBOARD_HOME"
if [ "$arch" = x86_64-windows ]; then export AGBOARD_HOME="$(native "$work/home")" HOME="$(native "$work/home")" USERPROFILE="$(native "$work/home")"; fi
reported=$(cd "$work/x" && ${runner[@]+"${runner[@]}"} "./$exe" --version | tr -d '\r')
case "$reported" in *"$version"*) ;; *) fail "--version printed '$reported', expected $version" ;; esac

(cd "$work/x" && exec ${runner[@]+"${runner[@]}"} "./$exe" serve --port "$port") >"$work/serve.log" 2>&1 &
server_pid=$!
page=""
for _ in $(seq 1 50); do
  page=$(curl -fsS "http://127.0.0.1:$port/" 2>/dev/null) && break
  sleep 0.2
done
[ -n "$page" ] || fail "serve did not answer on port $port: $(tail -n 3 "$work/serve.log")"
script=$(printf '%s' "$page" | grep -o 'src="[^"]*\.js"' | head -n 1 | sed 's/^src="//; s/"$//')
[ -n "$script" ] || fail "the served page names no script"
curl -fsS -o /dev/null "http://127.0.0.1:$port$script" || fail "the embedded script $script is not served"
kill "$server_pid"; wait "$server_pid" 2>/dev/null || true
server_pid=""
curl -fsS -o /dev/null "http://127.0.0.1:$port/" 2>/dev/null && fail "port $port is still in use"
echo "verify-artifact: $expected ok ($reported)"
