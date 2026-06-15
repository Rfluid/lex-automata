<#
.SYNOPSIS
    Install lex-automata on Windows.

.DESCRIPTION
    Two modes (mirror of install.sh):

      * source   -- run from a cloned repo: build with cargo, then install.
      * release  -- run via `iex (irm ...)`: download the latest GitHub
                   release zip for the host, verify its checksum, install.

    Auto-detects the mode (source when run from a checkout with cargo on
    PATH, release otherwise). Override with -Mode or $env:LEX_INSTALL_MODE.
    Build a branch with -Branch or $env:LEX_BRANCH. Pin a version with
    -Version or $env:LEX_VERSION = 'v1.2.3'.

    lex-automata is an ordinary CLI: this installs lex-automata.exe into
    %LOCALAPPDATA%\Programs\lex-automata and adds that directory to the user
    PATH. Source mode requires a working Rust toolchain (https://rustup.rs)
    including the MSVC build tools.

.NOTES
    Keep in sync with install.sh.
    ASCII-only source: avoids PowerShell 5.1 UTF-8-without-BOM parse errors.
#>

param(
    [string]$Mode,
    [string]$Branch,
    [string]$Version
)

$ErrorActionPreference = 'Stop'

# PowerShell 5.1 defaults to TLS 1.0/1.1 on older Windows, which GitHub
# refuses. Force TLS 1.2 so the HTTPS calls below succeed.
try {
    [Net.ServicePointManager]::SecurityProtocol =
        [Net.ServicePointManager]::SecurityProtocol -bor [Net.SecurityProtocolType]::Tls12
} catch {}

# ---- Constants ---------------------------------------------------------------

$BinName        = 'lex-automata'
$ReleaseApiUrl  = 'https://api.github.com/repos/Rfluid/lex-automata/releases/latest'
$ReleaseBaseUrl = 'https://github.com/Rfluid/lex-automata/releases'
$InstallDir     = Join-Path $env:LOCALAPPDATA 'Programs\lex-automata'

# ---- Mode + root detection ---------------------------------------------------

$ScriptPath = $MyInvocation.MyCommand.Path
if ($ScriptPath) {
    $ScriptDir = Split-Path -Parent $ScriptPath
    $RepoRoot  = Split-Path -Parent $ScriptDir
} else {
    $ScriptDir = $null
    $RepoRoot  = $null
}

if (-not $Mode)    { $Mode    = $env:LEX_INSTALL_MODE }
if (-not $Branch)  { $Branch  = $env:LEX_BRANCH }
if (-not $Version) { $Version = $env:LEX_VERSION }
if ($Mode -and $Mode -notin @('source', 'release')) {
    throw "-Mode must be 'source' or 'release'"
}
if (-not $Mode) {
    if ($Branch -and $Version) {
        throw "-Branch is for source installs and -Version is for release installs; pass -Mode to disambiguate"
    } elseif ($Branch) {
        $Mode = 'source'
    } elseif ($Version) {
        $Mode = 'release'
    }
}
if ($Mode -eq 'release' -and $Branch) { throw "-Branch is only supported with -Mode source" }
if ($Mode -eq 'source'  -and $Version) { throw "-Version is only supported with -Mode release" }
if (-not $Mode) {
    if ($RepoRoot -and (Test-Path (Join-Path $RepoRoot 'Cargo.toml')) -and (Get-Command cargo -ErrorAction SilentlyContinue)) {
        $Mode = 'source'
    } else {
        $Mode = 'release'
    }
}

# ---- Helpers (release mode) --------------------------------------------------

function Get-HostAssetName {
    param([string]$Version)
    switch ($env:PROCESSOR_ARCHITECTURE) {
        'AMD64' { return "$BinName-$Version-x86_64-pc-windows-msvc" }
        'ARM64' { return "$BinName-$Version-aarch64-pc-windows-msvc" }
        default { throw "no published release artifact for PROCESSOR_ARCHITECTURE=$env:PROCESSOR_ARCHITECTURE" }
    }
}

function Resolve-LatestVersion {
    $headers = @{
        'User-Agent' = 'lex-automata-installer'
        'Accept'     = 'application/vnd.github+json'
    }
    try {
        $resp = Invoke-RestMethod -Uri $ReleaseApiUrl -Headers $headers -UseBasicParsing -ErrorAction Stop
    } catch {
        throw "could not query $ReleaseApiUrl ($($_.Exception.Message))"
    }
    if (-not $resp.tag_name) { throw "GitHub API at $ReleaseApiUrl returned no tag_name" }
    return $resp.tag_name
}

function Test-Sha256 {
    param([string]$Asset, [string]$Dir)
    $shaFile  = Join-Path $Dir "$Asset.sha256"
    $zipPath  = Join-Path $Dir "$Asset.zip"
    $expected = (Get-Content $shaFile -Raw).Trim().Split()[0].ToLower()
    $actual   = (Get-FileHash -Algorithm SHA256 $zipPath).Hash.ToLower()
    if ($expected -ne $actual) {
        throw "SHA256 mismatch for $Asset.zip (expected $expected, got $actual)"
    }
}

function Set-SourceBranch {
    if (-not $Branch) { return }
    if (-not $RepoRoot -or -not (Test-Path (Join-Path $RepoRoot '.git'))) {
        throw "-Branch requires source mode from a git checkout"
    }
    if (-not (Get-Command git -ErrorAction SilentlyContinue)) {
        throw "git not found; required by -Branch"
    }
    Write-Host "> Switching source checkout to $Branch..."
    Push-Location $RepoRoot
    try {
        & git fetch --prune origin $Branch 2>$null
        if ((& git rev-parse --verify --quiet $Branch) -ne $null) {
            & git switch $Branch
        } elseif ((& git rev-parse --verify --quiet "origin/$Branch") -ne $null) {
            & git switch --track "origin/$Branch"
        } else {
            throw "branch '$Branch' was not found locally or on origin"
        }
        if ($LASTEXITCODE -ne 0) { throw "git switch failed" }
        & git rev-parse --abbrev-ref --symbolic-full-name '@{upstream}' *> $null
        if ($LASTEXITCODE -eq 0) {
            & git pull --ff-only
            if ($LASTEXITCODE -ne 0) { throw "git pull --ff-only failed" }
        }
    } finally {
        Pop-Location
    }
}

# ---- Stage the binary --------------------------------------------------------

$CleanupDir = $null

if ($Mode -eq 'source') {
    if (-not (Get-Command cargo -ErrorAction SilentlyContinue)) {
        Write-Error "cargo not found. Install Rust from https://rustup.rs"
        exit 1
    }
    Set-SourceBranch
    Write-Host "> Building $BinName (release)..."
    Push-Location $RepoRoot
    try {
        cargo build --release --workspace --locked
        if ($LASTEXITCODE -ne 0) { throw "cargo build failed" }
    } finally {
        Pop-Location
    }
    $StagedExe = Join-Path $RepoRoot "target\release\$BinName.exe"
}
else {
    if (-not $Version) {
        Write-Host "> Resolving latest release..."
        $Version = Resolve-LatestVersion
        if (-not $Version) { Write-Error "failed to determine the latest GitHub release"; exit 1 }
    }
    $Asset = Get-HostAssetName -Version $Version
    Write-Host "> Installing $Version ($Asset)"

    $DlDir = Join-Path ([IO.Path]::GetTempPath()) ("lex-automata-install-" + [Guid]::NewGuid())
    New-Item -ItemType Directory -Force -Path $DlDir | Out-Null
    try {
        Invoke-WebRequest -Uri "$ReleaseBaseUrl/download/$Version/$Asset.zip" -OutFile (Join-Path $DlDir "$Asset.zip")
        Invoke-WebRequest -Uri "$ReleaseBaseUrl/download/$Version/$Asset.sha256" -OutFile (Join-Path $DlDir "$Asset.sha256")
        Test-Sha256 -Asset $Asset -Dir $DlDir
        Expand-Archive -Path (Join-Path $DlDir "$Asset.zip") -DestinationPath $DlDir -Force
        # Prefer the nested layout (<asset>/lex-automata.exe); fall back to a
        # flattened zip if a future CI change stops wrapping the binary.
        $StagedExe = Join-Path $DlDir (Join-Path $Asset "$BinName.exe")
        if (-not (Test-Path $StagedExe)) {
            $StagedExe = Join-Path $DlDir "$BinName.exe"
        }
    } catch {
        Remove-Item -Recurse -Force $DlDir -ErrorAction SilentlyContinue
        throw
    }
    $CleanupDir = $DlDir
}

if (-not (Test-Path $StagedExe)) {
    Write-Error "built binary not found at $StagedExe"
    exit 1
}

# ---- Install -----------------------------------------------------------------

Get-Process $BinName -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
New-Item -ItemType Directory -Force -Path $InstallDir | Out-Null
Copy-Item -Force $StagedExe (Join-Path $InstallDir "$BinName.exe")
Write-Host "> Installed $BinName.exe to $InstallDir"

if ($CleanupDir) { Remove-Item -Recurse -Force $CleanupDir -ErrorAction SilentlyContinue }

# ---- Add the install dir to the user PATH ------------------------------------

$userPath = [Environment]::GetEnvironmentVariable('Path', 'User')
if (-not ($userPath -split ';' | Where-Object { $_ -eq $InstallDir })) {
    $newPath = if ([string]::IsNullOrEmpty($userPath)) { $InstallDir } else { "$userPath;$InstallDir" }
    [Environment]::SetEnvironmentVariable('Path', $newPath, 'User')
    Write-Host "> Added $InstallDir to your user PATH (restart your terminal to pick it up)."
}

Write-Host ""
Write-Host "lex-automata installed. Try:  lex-automata --help"
Write-Host ""
Write-Host "Shell completion (PowerShell): lex-automata generate-completions powershell"
