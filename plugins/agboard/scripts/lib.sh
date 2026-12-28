# Shared by the scripts here. Expects $here, this folder.
# Sets $binary and $log, and defines target and fetch.
#
# The plugin runs the agboard program of its own version: it downloads the release
# archive of that version from GitHub once, checks it against the release's
# SHA256SUMS, and keeps it outside the data folder, where an agent's sandbox cannot
# change it.

version=3.4.0
releases=https://github.com/FooQoo/agent-board/releases
program=agboard
case "$(uname -s)" in
  MINGW* | MSYS* | CYGWIN*)
    program=agboard.exe
    programs="${LOCALAPPDATA:-$HOME/AppData/Local}/agboard"
    # In Git Bash, tar takes the drive in C:\... for another computer.
    programs=$(cygpath -u "$programs") ;;
  *) programs="${XDG_DATA_HOME:-$HOME/.local/share}/agboard" ;;
esac
log="$programs/fetch.log" # present only after a failure
# AGBOARD_BIN runs another program, such as a development build.
binary="${AGBOARD_BIN:-$programs/bin/$version/$program}"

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
      case "$machine" in x86_64 | amd64) echo x86_64-unknown-linux-gnu.tar.gz ;; esac ;;
    # Windows on ARM runs the x86_64 build emulated.
    MINGW* | MSYS* | CYGWIN*) echo x86_64-pc-windows-msvc.zip ;;
  esac
}

checksum() {
  # From the input: a name with a backslash would change the output.
  if command -v sha256sum >/dev/null; then sha256sum; else shasum -a 256; fi < "$1" | cut -d ' ' -f 1
}

unpack() {
  case "$1" in
    *.zip)
      if command -v unzip >/dev/null; then
        unzip -q "$1" -d "$2"
      else
        # Windows has its own tar, which reads ZIP files.
        "${SYSTEMROOT:-/c/Windows}/System32/tar.exe" -xf "$1" -C "$2"
      fi ;;
    *) tar -xzf "$1" -C "$2" ;;
  esac </dev/null 2>/dev/null
}

# Downloads the program of this version for this computer, checks it, and puts it in
# place in one step. After a failure, everything is as before. Runs in a subshell so
# that the caller keeps its own traps.
fetch() (
  mkdir -p "$programs/bin" || exit 1
  work="$programs/fetching"
  # One download at a time. A leftover from a crash is old.
  [ -n "$(find "$work" -maxdepth 0 -mmin +10 2>/dev/null)" ] && rm -rf "$work"
  if ! mkdir "$work" 2>/dev/null; then
    waited=0
    while [ -d "$work" ] && [ $waited -lt 150 ]; do sleep 1; waited=$((waited + 1)); done
    [ -x "$binary" ]; exit
  fi
  trap 'rm -rf "$work"' EXIT
  trap 'exit 1' HUP INT TERM
  [ -x "$binary" ] && exit 0
  fail() { echo "$1" > "$log"; exit 1; }
  # AGBOARD_RELEASE_URL is for development; the checksum still has to match.
  allowed='=https'
  [ -n "$AGBOARD_RELEASE_URL" ] && allowed='=https,http,file'
  from="${AGBOARD_RELEASE_URL:-$releases/download/v$version}"
  # The shell writes the file, not curl: the curl of Git for Windows cannot open a path
  # that has characters outside the system code page, such as a Japanese user name.
  get() {
    curl -fsSL --proto "$allowed" --connect-timeout 10 --max-time 300 \
      "$from/$1" </dev/null >"$work/$1" 2>"$work/curl" ||
      fail "download of $1 failed: $(tail -n 1 "$work/curl")"
  }

  suffix=$(target)
  [ -n "$suffix" ] || fail "this system is not supported: $(uname -sm)"
  archive="agboard-$version-$suffix"
  get SHA256SUMS
  sum=$(awk -v name="$archive" '{ file = $2; sub(/^\*/, "", file) } file == name { print $1 }' "$work/SHA256SUMS")
  [ -n "$sum" ] || fail "version $version has no build for this computer ($archive)"
  get "$archive"
  [ "$(checksum "$work/$archive")" = "$sum" ] ||
    fail "the download does not match its checksum and was not used"
  # The licenses of its libraries come with it.
  mkdir "$work/new" && unpack "$work/$archive" "$work/new" && [ -f "$work/new/$program" ] &&
    chmod 755 "$work/new/$program" || fail "the archive cannot be unpacked"
  rm -rf "$programs/bin/$version"
  mv "$work/new" "$programs/bin/$version" || fail "cannot write to $programs"
  rm -f "$log"
  # Older versions stay for a while: a board may still run from one.
  find "$programs/bin" -mindepth 1 -maxdepth 1 ! -name "$version" -mtime +14 -exec rm -rf {} +
)
