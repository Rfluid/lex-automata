<#
.SYNOPSIS
    Uninstall lex-automata on Windows.

.DESCRIPTION
    Mirror of the `just uninstall-windows` recipe, extracted as a standalone
    script so the README can run it via
    `iex (irm https://raw.githubusercontent.com/Rfluid/lex-automata/main/scripts/uninstall.ps1)`
    without a cloned checkout.

    Stops lex-automata.exe if running, removes the install directory at
    %LOCALAPPDATA%\Programs\lex-automata, and drops that directory from the
    user PATH.

.NOTES
    Keep in sync with the `uninstall-windows` recipe in justfile.
    ASCII-only source: avoids PowerShell 5.1 UTF-8-without-BOM parse errors.
#>

$ErrorActionPreference = 'Stop'

$BinName    = 'lex-automata'
$InstallDir = Join-Path $env:LOCALAPPDATA 'Programs\lex-automata'

Get-Process $BinName -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue

if (Test-Path $InstallDir) {
    Remove-Item -Recurse -Force $InstallDir
}

# Drop the install dir from the user PATH if present.
$userPath = [Environment]::GetEnvironmentVariable('Path', 'User')
if ($userPath) {
    $kept = ($userPath -split ';' | Where-Object { $_ -and $_ -ne $InstallDir }) -join ';'
    if ($kept -ne $userPath) {
        [Environment]::SetEnvironmentVariable('Path', $kept, 'User')
        Write-Host "> Removed $InstallDir from your user PATH."
    }
}

Write-Host "Removed lex-automata."
