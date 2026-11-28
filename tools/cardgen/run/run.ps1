# SPDX-License-Identifier: MIT
# Copyright (c) 2026 Galion Labs
# Windows wrapper. Runs tools/cardgen/run/run.sh inside WSL Ubuntu.
# Nothing is started on Windows itself. The shell script binds no port.

$ErrorActionPreference = "Stop"
# Keep a non-zero exit from wsl.exe as $LASTEXITCODE instead of a PowerShell error.
if (Get-Variable -Name PSNativeCommandUseErrorActionPreference -ErrorAction SilentlyContinue) {
  $PSNativeCommandUseErrorActionPreference = $false
}

function To-WslPath([string]$win) {
  if ($win -match '^([A-Za-z]):\\(.*)$') {
    $drive = $Matches[1].ToLower()
    $rest = ($Matches[2] -replace '\\', '/')
    return "/mnt/$drive/$rest"
  }
  throw "cannot map this path into WSL: $win"
}

function Quote-Bash([string]$text) {
  return "'" + ($text -replace "'", "'\''") + "'"
}

$here = Split-Path -Parent $MyInvocation.MyCommand.Path
$sh = To-WslPath (Join-Path $here "run.sh")
$bashArgs = @()
foreach ($arg in $args) {
  $bashArgs += (Quote-Bash $arg)
}
$command = "bash $(Quote-Bash $sh) $($bashArgs -join ' ')"

& wsl.exe -d Ubuntu -- bash -lc $command
$code = $LASTEXITCODE
# wsl returns -1 when the named distro is not installed. A script failure
# stays 1 or 2 or 3 and is not run a second time.
if ($code -eq -1 -or $code -eq 4294967295) {
  & wsl.exe -- bash -lc $command
  $code = $LASTEXITCODE
}
if ($null -eq $code) { exit 2 }
exit $code
