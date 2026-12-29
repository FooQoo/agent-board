# Shared by the scripts here. Expects $here, this folder.
# Sets $version, $binary, $log, and $shim, and defines locate, place_shim, allow_in_codex,
# due, target, and fetch.
#
# The plugin runs the newest released @@command@@ program: it downloads the release
# archive from GitHub, checks it against the release's SHA256SUMS, and keeps it outside
# the data folder, where an agent's sandbox cannot change it. Once a day, a new session
# looks for a newer release. The version is not written into the plugin: Codex wants a
# plugin's hooks trusted again when they change.

releases=https://github.com/@@repository@@/releases
program=@@command@@
case "$(uname -s)" in
  MINGW* | MSYS* | CYGWIN*)
    program=@@command@@.exe
    programs="${LOCALAPPDATA:-$HOME/AppData/Local}/@@command@@"
    # In Git Bash, tar takes the drive in C:\... for another computer.
    programs=$(cygpath -u "$programs") ;;
  *) programs="${XDG_DATA_HOME:-$HOME/.local/share}/@@command@@" ;;
esac
log="$programs/fetch.log" # present only after a failure
# The version to run: the newest release found so far. Its time is when it was looked for.
current="$programs/version"

locate() {
  version=$(cat "$current" 2>/dev/null)
  case "$version" in *[!0-9.]* | .* | *..*) version= ;; esac
  # @@env_prefix@@BIN runs another program, such as a development build.
  binary="${@@env_prefix@@BIN:-$programs/bin/${version:-none}/$program}"
}
locate

# A path to the launcher that stays the same when the plugin is updated, unlike the
# plugin's own folder. Codex's rule names it, and `skills` tells the agent to run it.
shim="$programs/@@command@@"

# Writes $shim so that it runs this launcher, unless it does already.
place_shim() {
  case "$here" in *'
'*) return 1 ;; esac
  quoted=$(printf '%s\n' "$here/@@command@@" | sed "s/'/'\\\\''/g")
  text="#!/bin/sh
# Written by the @@command@@ plugin: runs its launcher from a path that stays the same.
exec sh '$quoted' \"\$@\""
  [ "$(cat "$shim" 2>/dev/null)" = "$text" ] && return 0
  mkdir -p "$programs" && printf '%s\n' "$text" > "$shim.new" && chmod 755 "$shim.new" &&
    mv -f "$shim.new" "$shim"
}

# Lets Codex run the launcher without asking: a prefix rule in Codex's rules folder for
# `sh <shim>` and `sh <this launcher>`, the forms the Skills tell the agent to use. Only a
# file this plugin wrote is replaced; a file without its first line is the user's own.
allow_in_codex() {
  rules="${CODEX_HOME:-$HOME/.codex}/rules"
  file="$rules/@@command@@.rules"
  if [ -f "$file" ]; then
    case "$(head -n 1 "$file")" in
      "# Written by the @@command@@ plugin"* | "# Written by @@command@@ setup"*) ;;
      *) return 0 ;;
    esac
  fi
  case "$shim$here" in *'
'*) return 1 ;; esac
  word() { printf '"%s"' "$(printf '%s' "$1" | sed 's/\\/\\\\/g; s/"/\\"/g')"; }
  text="# Written by the @@command@@ plugin: lets Codex run @@command@@ through the plugin without asking.
# The plugin keeps this file up to date. To keep your own version, delete these two lines.
prefix_rule(pattern=[\"sh\", [$(word "$shim"), $(word "$here/@@command@@")]], decision=\"allow\")"
  [ "$(cat "$file" 2>/dev/null)" = "$text" ] && return 0
  mkdir -p "$rules" && printf '%s\n' "$text" > "$file.new" && mv -f "$file.new" "$file"
}

# Whether there is something to download: the program, or once a day a newer one.
due() {
  [ -x "$binary" ] || return 0
  [ -z "$@@env_prefix@@BIN" ] && [ -z "$(find "$current" -mmin -1440 2>/dev/null)" ]
}

# The release target of this computer, and the archive it comes in.
target() {
  machine=$(uname -m)
  case "$(uname -s)" in
    Darwin)
      # An Intel shell on Apple silicon reports x86_64; ask the hardware.
      [ "$(sysctl -n hw.optional.arm64 2>/dev/null)" = 1 ] && machine=arm64
      case "$machine" in
        arm64 | aarch64) echo aarch64-apple-darwin.tar.gz ;;
        x86_64) echo x86_64-apple-darwin.tar.gz ;;
      esac ;;
    Linux)
      case "$machine" in
        aarch64 | arm64) echo aarch64-unknown-linux-gnu.tar.gz ;;
        x86_64 | amd64) echo x86_64-unknown-linux-gnu.tar.gz ;;
      esac ;;
    # Windows on ARM runs the x86_64 build emulated.
    MINGW* | MSYS* | CYGWIN*) echo x86_64-pc-windows-msvc.zip ;;
  esac
}

checksum() {
  # From the input: a name with a backslash would change the output.
  if command -v sha256sum >/dev/null; then sha256sum; else shasum -a 256; fi < "$1" | cut -d ' ' -f 1
}

unpack() (
  # The tools get names relative to the archive's folder, not whole paths: the tar of
  # Windows cannot open a path that has characters outside the system code page, such as
  # a Japanese user name. The destination is a folder next to the archive.
  cd "${1%/*}" || exit 1
  archive=${1##*/}
  into=${2#"${1%/*}"/}
  case "$archive" in
    *.zip)
      if command -v unzip >/dev/null; then
        unzip -q "$archive" -d "$into"
      else
        # Windows has its own tar, which reads ZIP files.
        "${SYSTEMROOT:-/c/Windows}/System32/tar.exe" -xf "$archive" -C "$into"
      fi ;;
    *) tar -xzf "$archive" -C "$into" ;;
  esac </dev/null 2>/dev/null
)

# Downloads the newest release for this computer when it is not here yet, checks it, and
# puts it in place in one step. After a failure, everything is as before. Runs in a
# subshell so that the caller keeps its own traps; call locate afterwards.
fetch() (
  mkdir -p "$programs/bin" || exit 1
  work="$programs/fetching"
  # One download at a time. A leftover from a crash is old.
  [ -n "$(find "$work" -maxdepth 0 -mmin +10 2>/dev/null)" ] && rm -rf "$work"
  if ! mkdir "$work" 2>/dev/null; then
    waited=0
    while [ -d "$work" ] && [ $waited -lt 150 ]; do sleep 1; waited=$((waited + 1)); done
    locate
    [ -x "$binary" ]; exit
  fi
  trap 'rm -rf "$work"' EXIT
  trap 'exit 1' HUP INT TERM
  locate
  due || exit 0
  fail() { echo "$1" > "$log"; exit 1; }
  # @@env_prefix@@RELEASE_URL is for development; the checksum still has to match.
  allowed='=https'
  [ -n "$@@env_prefix@@RELEASE_URL" ] && allowed='=https,http,file'
  # The shell writes the file, not curl: the curl of Git for Windows cannot open a path
  # that has characters outside the system code page, such as a Japanese user name.
  get() {
    curl -fsSL --proto "$allowed" --connect-timeout 10 --max-time 300 \
      "$1/$2" </dev/null >"$work/$2" 2>"$work/curl" ||
      fail "download of $2 failed: $(tail -n 1 "$work/curl")"
  }

  suffix=$(target)
  [ -n "$suffix" ] || fail "this system is not supported: $(uname -sm)"
  # The newest release's checksums name its version: @@command@@-<version>-<target>.
  get "${@@env_prefix@@RELEASE_URL:-$releases/latest/download}" SHA256SUMS
  found=$(awk -v prefix="@@command@@-" -v suffix="-$suffix" '{
      file = $2; sub(/^\*/, "", file); n = length(file) - length(prefix) - length(suffix) }
    n > 0 && index(file, prefix) == 1 && substr(file, n + length(prefix) + 1) == suffix {
      print substr(file, length(prefix) + 1, n), $1; exit }' "$work/SHA256SUMS")
  version=${found% *}
  sum=${found#* }
  [ -n "$found" ] || fail "the newest release has no build for this computer (@@command@@-<version>-$suffix)"
  case "$version" in
    '' | .* | *..* | *[!0-9.]*) fail "the newest release cannot be read" ;;
  esac
  binary="$programs/bin/$version/$program"
  if [ ! -x "$binary" ]; then
    archive="@@command@@-$version-$suffix"
    get "${@@env_prefix@@RELEASE_URL:-$releases/download/v$version}" "$archive"
    [ "$(checksum "$work/$archive")" = "$sum" ] ||
      fail "the download does not match its checksum and was not used"
    # The licenses of its libraries come with it.
    mkdir "$work/new" && unpack "$work/$archive" "$work/new" && [ -f "$work/new/$program" ] &&
      chmod 755 "$work/new/$program" || fail "the archive cannot be unpacked"
    rm -rf "$programs/bin/$version"
    mv "$work/new" "$programs/bin/$version" || fail "cannot write to $programs"
  fi
  # From here on, the scripts run this version, and look again in a day.
  echo "$version" > "$work/version" && mv "$work/version" "$current" || fail "cannot write to $programs"
  rm -f "$log"
  # Older versions stay for a while: a board may still run from one.
  find "$programs/bin" -mindepth 1 -maxdepth 1 ! -name "$version" -mtime +14 -exec rm -rf {} +
)
