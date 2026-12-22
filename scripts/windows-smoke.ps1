# Windows smoke check for a built Noraway exe.
#
# Starts the exe with --smoke-check, which does not open a window. The exe
# checks its version and that the state folder is writable, writes a short
# report to a temp file and exits. This script checks the exit code and the
# report text, so a broken release fails the build before it is published.
#
# Usage:
#   pwsh -NoProfile -File scripts\windows-smoke.ps1 -Exe target\release\noraway.exe
#   powershell -NoProfile -ExecutionPolicy Bypass -File scripts\windows-smoke.ps1

param(
    [string]$Exe = "target\release\noraway.exe",
    [string]$ExpectedVersion = $env:NORAWAY_VERSION
)

$ErrorActionPreference = "Stop"

if (-not (Test-Path -LiteralPath $Exe)) {
    throw "Noraway exe not found: $Exe. Build it first (cargo build --release -p noraway)."
}
$Exe = (Resolve-Path -LiteralPath $Exe).Path

$report = Join-Path $env:TEMP ("noraway-smoke-{0}.txt" -f [guid]::NewGuid().ToString("N"))
try {
    $proc = Start-Process -FilePath $Exe -ArgumentList @("--smoke-check", $report) -PassThru -Wait -WindowStyle Hidden
    if ($null -eq $proc) {
        throw "Could not start $Exe."
    }
    if ($proc.ExitCode -ne 0) {
        $detail = ""
        if (Test-Path -LiteralPath $report) { $detail = (Get-Content -Raw -LiteralPath $report) }
        throw "Noraway smoke check failed with exit code $($proc.ExitCode). $detail"
    }
    if (-not (Test-Path -LiteralPath $report)) {
        throw "Noraway smoke check did not write the report file: $report"
    }
    $text = Get-Content -Raw -LiteralPath $report
    if ($text -notmatch "Noraway \d+\.\d+\.\d+") {
        throw "The report has no Noraway version line. Report: $text"
    }
    if ($text -notmatch "Smoke check: OK") {
        throw "The report does not end with a passing smoke check. Report: $text"
    }
    if ($text -notmatch "State folder: OK") {
        throw "The state folder check did not pass. Report: $text"
    }
    if ($ExpectedVersion) {
        if ($text -notmatch ("Noraway " + [regex]::Escape($ExpectedVersion) + "\b")) {
            throw "The exe reports a different version than expected ($ExpectedVersion). Report: $text"
        }
    }
    Write-Host $text
    Write-Host "Windows smoke check OK."
}
finally {
    if (Test-Path -LiteralPath $report) { Remove-Item -LiteralPath $report -Force -ErrorAction SilentlyContinue }
}
