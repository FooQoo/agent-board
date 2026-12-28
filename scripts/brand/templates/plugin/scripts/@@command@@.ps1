# What @@command@@, session-start, and lib.sh do, for Windows without a Unix shell.
# Usage: @@command@@.ps1 session-start <agent>, or any command of the program.
# Runs in Windows PowerShell 5.1, which every Windows has.
#
# Hooks run often. What they always pass through uses .NET only: the first command
# of a PowerShell module takes seconds to load on some computers.
$ErrorActionPreference = 'Stop'
$start = $args.Count -gt 0 -and $args[0] -eq 'session-start'
[string[]]$command = if ($start) { 'lamp', 'hook', '--agent', $args[1] } else { $args }
$hook = ($command.Count -gt 0 -and $command[0] -eq 'hook') -or
  ($command.Count -gt 1 -and $command[0] -eq 'lamp' -and $command[1] -eq 'hook')

$version = '@@version@@'
$releases = 'https://github.com/@@repository@@/releases'
$local = if ($env:LOCALAPPDATA) { $env:LOCALAPPDATA } else { [IO.Path]::Combine($env:USERPROFILE, 'AppData', 'Local') }
$programs = [IO.Path]::Combine($local, '@@command@@')
$log = [IO.Path]::Combine($programs, 'fetch.log') # present only after a failure
$binary = if ($env:@@env_prefix@@BIN) { $env:@@env_prefix@@BIN } else { [IO.Path]::Combine($programs, 'bin', $version, '@@command@@.exe') }

$env:@@env_prefix@@LAUNCHER = $PSCommandPath # `skills` names it in its commands

function Get-Program {
  $ProgressPreference = 'SilentlyContinue'
  # PowerShell 7 passes on the folder of its own modules, which this older one cannot load.
  if ($PSVersionTable.PSVersion.Major -lt 6) { $env:PSModulePath = [IO.Path]::Combine($PSHOME, 'Modules') }
  New-Item -ItemType Directory -Force -Path (Join-Path $programs 'bin') | Out-Null
  $work = Join-Path $programs 'fetching'
  # One download at a time. A leftover from a crash is old.
  $old = Get-Item -LiteralPath $work -ErrorAction SilentlyContinue
  if ($old -and $old.LastWriteTime -lt (Get-Date).AddMinutes(-10)) { Remove-Item -Recurse -Force -LiteralPath $work }
  try { New-Item -ItemType Directory -Path $work | Out-Null } catch {
    for ($i = 0; $i -lt 150 -and (Test-Path -LiteralPath $work); $i++) { Start-Sleep -Seconds 1 }
    return
  }
  try {
    if ([IO.File]::Exists($binary)) { return }
    [Net.ServicePointManager]::SecurityProtocol = [Net.ServicePointManager]::SecurityProtocol -bor [Net.SecurityProtocolType]::Tls12
    # @@env_prefix@@RELEASE_URL is for development; the checksum still has to match.
    $from = if ($env:@@env_prefix@@RELEASE_URL) { $env:@@env_prefix@@RELEASE_URL } else { "$releases/download/v$version" }
    # Windows on ARM runs the x86_64 build emulated.
    $name = "@@command@@-$version-x86_64-pc-windows-msvc.zip"
    $sums = Join-Path $work 'SHA256SUMS'
    Get-File "$from/SHA256SUMS" $sums
    $sum = $null
    foreach ($line in [IO.File]::ReadAllLines($sums)) {
      if ($line -match '^([0-9a-fA-F]{64}) +\*?(.+)$' -and $Matches[2] -eq $name) { $sum = $Matches[1] }
    }
    if (-not $sum) { throw "version $version has no build for this computer ($name)" }
    $archive = Join-Path $work $name
    Get-File "$from/$name" $archive
    if ((Get-FileHash -Algorithm SHA256 -LiteralPath $archive).Hash -ne $sum.ToUpperInvariant()) {
      throw 'the download does not match its checksum and was not used'
    }
    $new = Join-Path $work 'new'
    New-Item -ItemType Directory -Path $new | Out-Null
    # Windows has its own tar, which reads ZIP files. One of a Unix shell may come first in PATH.
    & "$env:SystemRoot\System32\tar.exe" -xf $archive -C $new
    if ($LASTEXITCODE -ne 0 -or -not (Test-Path -LiteralPath (Join-Path $new '@@command@@.exe'))) {
      throw 'the archive cannot be unpacked'
    }
    $place = Join-Path $programs "bin\$version"
    if (Test-Path -LiteralPath $place) { Remove-Item -Recurse -Force -LiteralPath $place }
    Move-Item -LiteralPath $new -Destination $place
    Remove-Item -Force -LiteralPath $log -ErrorAction SilentlyContinue
    # Older versions stay for a while: a board may still run from one.
    Get-ChildItem -Directory -LiteralPath (Join-Path $programs 'bin') |
      Where-Object { $_.Name -ne $version -and $_.LastWriteTime -lt (Get-Date).AddDays(-14) } |
      Remove-Item -Recurse -Force -ErrorAction SilentlyContinue
  } catch {
    Set-Content -LiteralPath $log -Value $_.Exception.Message
  } finally {
    Remove-Item -Recurse -Force -LiteralPath $work -ErrorAction SilentlyContinue
  }
}

function Get-File($from, $to) {
  try { Invoke-WebRequest -UseBasicParsing -TimeoutSec 300 -Uri $from -OutFile $to }
  catch { throw "download failed: $($_.Exception.Message)" }
}

# Hands the payload over byte by byte; a pipe of PowerShell would change its letters.
# The program's output goes straight to the agent.
function Send-Hook {
  $info = [Diagnostics.ProcessStartInfo]::new($binary, ($command -join ' '))
  $info.UseShellExecute = $false
  $info.CreateNoWindow = $true
  $info.RedirectStandardInput = $true
  $process = [Diagnostics.Process]::Start($info)
  [Console]::OpenStandardInput().CopyTo($process.StandardInput.BaseStream)
  $process.StandardInput.BaseStream.Close()
  $process.WaitForExit()
}

if ($hook) {
  # Whatever happens, the agent must not notice.
  try {
    # After a failure, wait before trying again: sessions can start often.
    if ($start -and -not [IO.File]::Exists($binary) -and
      -not ([IO.File]::Exists($log) -and [IO.File]::GetLastWriteTime($log) -gt [DateTime]::Now.AddMinutes(-30))) { Get-Program }
    if ([IO.File]::Exists($binary)) { Send-Hook }
  } catch { }
  exit 0
}

if (-not [IO.File]::Exists($binary)) { Get-Program }
if (-not [IO.File]::Exists($binary)) {
  $why = if ([IO.File]::Exists($log)) { [IO.File]::ReadAllText($log).Trim() }
  [Console]::Error.WriteLine("@@command@@ could not be set up: $why")
  exit 1
}
& $binary @command
exit $LASTEXITCODE
