<#
.SYNOPSIS
    Minimal-disk, fast-rebuild Windows 11 local dev setup for twinkle-rs-neon (Option A: official MSVC Build Tools).

.DESCRIPTION
    Orchestrates official installers only (winget, Visual Studio Build Tools .vsconfig, rustup-init.exe):
    1. Verifies repo path safety (no spaces / non-ASCII recommended) and WebView2 Runtime.
    2. Ensures Node.js LTS is installed (for ui/ React+Vite frontend).
    3. Ensures minimal MSVC C++ Build Tools + Windows 11 SDK via scripts/minimum.vsconfig.
    4. Ensures Rust stable (x86_64-pc-windows-msvc) with --profile minimal + clippy (skips ~700 MB rust-docs).
    5. Configures user-level %USERPROFILE%\.cargo\config.toml with rust-lld.exe and trimmed dev debuginfo
       (never modifies repo Cargo.toml or CI release profile).
    6. Prints an environment doctor report and next verification commands.

.PARAMETER CheckOnly
    Inspect current environment without installing or modifying files.

.PARAMETER VsInstallPath
    Optional custom install path for VS Build Tools (e.g. D:\DevTools\VSBuildTools).
    Note: Windows Kits shared SDK components (~1-2 GB) remain on C:.

.PARAMETER SkipCargoConfig
    Do not create or update user-level .cargo\config.toml.

.PARAMETER SkipNode
    Skip Node.js LTS check/install.

.PARAMETER UseCnMirror
    Set user-level RUSTUP_DIST_SERVER / RUSTUP_UPDATE_ROOT to https://rsproxy.cn before installing Rust.

.EXAMPLE
    pwsh -NoProfile -ExecutionPolicy Bypass -File scripts/setup-local-dev.ps1 -CheckOnly

.EXAMPLE
    pwsh -NoProfile -ExecutionPolicy Bypass -File scripts/setup-local-dev.ps1 -VsInstallPath D:\DevTools\VSBuildTools
#>

[CmdletBinding()]
param(
    [switch]$CheckOnly,
    [string]$VsInstallPath = "",
    [switch]$SkipCargoConfig,
    [switch]$SkipNode,
    [switch]$UseCnMirror
)

Set-StrictMode -Version Latest
$ErrorActionPreference = "Stop"

$RepoRoot = (Resolve-Path (Join-Path $PSScriptRoot "..")).Path
$VsConfigPath = (Resolve-Path (Join-Path $PSScriptRoot "minimum.vsconfig")).Path
$CargoHome = if ($env:CARGO_HOME) { $env:CARGO_HOME } else { Join-Path $env:USERPROFILE ".cargo" }
$CargoBin = Join-Path $CargoHome "bin"
$CargoConfigPath = Join-Path $CargoHome "config.toml"

function Write-Section([string]$Title) {
    Write-Host "`n=== $Title ===" -ForegroundColor Cyan
}

function Write-Ok([string]$Msg) {
    Write-Host "[OK]   $Msg" -ForegroundColor Green
}

function Write-Warn([string]$Msg) {
    Write-Host "[WARN] $Msg" -ForegroundColor Yellow
}

function Write-Fail([string]$Msg) {
    Write-Host "[MISS] $Msg" -ForegroundColor Red
}

function Test-IsAdmin {
    $identity = [Security.Principal.WindowsIdentity]::GetCurrent()
    $principal = [Security.Principal.WindowsPrincipal]::new($identity)
    return $principal.IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)
}

function Refresh-ProcessPath {
    $machinePath = [Environment]::GetEnvironmentVariable("Path", "Machine")
    $userPath = [Environment]::GetEnvironmentVariable("Path", "User")
    $combined = @($machinePath, $userPath, $CargoBin) | Where-Object { $_ }
    $env:Path = ($combined -join ";")
}

function Find-MsvcInstallPath {
    $vswhere = Join-Path ${env:ProgramFiles(x86)} "Microsoft Visual Studio\Installer\vswhere.exe"
    if (-not (Test-Path $vswhere)) { return $null }
    $path = & $vswhere -latest -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath 2>$null
    if ($LASTEXITCODE -eq 0 -and $path) { return ($path | Select-Object -First 1).Trim() }
    return $null
}

function Find-AnyVsBuildToolsPath {
    $vswhere = Join-Path ${env:ProgramFiles(x86)} "Microsoft Visual Studio\Installer\vswhere.exe"
    if (-not (Test-Path $vswhere)) { return $null }
    $path = & $vswhere -latest -products Microsoft.VisualStudio.Product.BuildTools -property installationPath 2>$null
    if ($LASTEXITCODE -eq 0 -and $path) { return ($path | Select-Object -First 1).Trim() }
    return $null
}

function Find-WinSdkRc {
    $kitsRoot = Join-Path ${env:ProgramFiles(x86)} "Windows Kits\10\bin"
    if (-not (Test-Path $kitsRoot)) { return $null }
    $rc = Get-ChildItem -Path $kitsRoot -Filter "rc.exe" -Recurse -ErrorAction SilentlyContinue |
        Where-Object { $_.FullName -match "\\x64\\rc\.exe$" } |
        Sort-Object FullName -Descending |
        Select-Object -First 1
    if ($rc) { return $rc.FullName }
    return $null
}

function Test-WebView2Installed {
    $keys = @(
        "HKLM:\SOFTWARE\WOW6432Node\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}",
        "HKLM:\SOFTWARE\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}",
        "HKCU:\SOFTWARE\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}"
    )
    foreach ($k in $keys) {
        if (Test-Path $k) {
            $pv = (Get-ItemProperty -Path $k -Name pv -ErrorAction SilentlyContinue).pv
            if ($pv -and $pv -ne "0.0.0.0") { return $pv }
        }
    }
    return $null
}

# 1. Pre-flight checks
Write-Section "1. Pre-flight & Path Checks"
Write-Host "Repo root    : $RepoRoot"
Write-Host "VS config    : $VsConfigPath"
Write-Host "Cargo home   : $CargoHome"
Write-Host "Mode         : $(if ($CheckOnly) { 'CheckOnly (no changes)' } else { 'Install / Configure' })"

if ($RepoRoot -match "\s" -or $RepoRoot -match "[^\x00-\x7F]") {
    Write-Warn "Repo path contains spaces or non-ASCII characters ($RepoRoot). Prefer a clean ASCII path like C:\Code\twinkle-rs-neon."
} else {
    Write-Ok "Repo path is clean ASCII without spaces."
}

$wv2 = Test-WebView2Installed
if ($wv2) {
    Write-Ok "WebView2 Runtime detected (v$wv2)."
} else {
    Write-Warn "WebView2 Runtime not detected in registry. On Windows 11 it is normally preinstalled; otherwise install Evergreen WebView2 Runtime."
}

$hasWinget = [bool](Get-Command winget -ErrorAction SilentlyContinue)
if ($hasWinget) {
    Write-Ok "winget available."
} else {
    Write-Warn "winget not found in PATH; missing packages must be installed manually."
}

# 2. Node.js LTS
if (-not $SkipNode) {
    Write-Section "2. Node.js (Frontend ui/)"
    $nodeCmd = Get-Command node -ErrorAction SilentlyContinue
    if ($nodeCmd) {
        $nodeVer = (& node -v).Trim()
        Write-Ok "Node.js found: $nodeVer"
    } elseif ($CheckOnly) {
        Write-Fail "Node.js missing. Install with: winget install -e --id OpenJS.NodeJS.LTS"
    } else {
        if (-not $hasWinget) { throw "Node.js is missing and winget is unavailable." }
        Write-Host "Installing OpenJS.NodeJS.LTS via winget..."
        & winget install -e --id OpenJS.NodeJS.LTS --accept-package-agreements --accept-source-agreements
        Refresh-ProcessPath
        Write-Ok "Node.js installed: $((& node -v).Trim())"
    }
}

# 3. Minimal MSVC Build Tools + Windows 11 SDK (Option A)
Write-Section "3. Minimal MSVC Build Tools + Windows 11 SDK (Option A)"
$msvcPath = Find-MsvcInstallPath
$rcPath = Find-WinSdkRc

if ($msvcPath -and $rcPath) {
    Write-Ok "MSVC x64 tools found: $msvcPath"
    Write-Ok "Windows SDK rc.exe found: $rcPath"
} else {
    if (-not $msvcPath) { Write-Fail "MSVC x86/x64 C++ Build Tools missing." }
    if (-not $rcPath) { Write-Fail "Windows 10/11 SDK (x64 rc.exe) missing." }

    if ($CheckOnly) {
        Write-Host "Install command (run in Administrator PowerShell):"
        Write-Host ("  winget install -e --id Microsoft.VisualStudio.2022.BuildTools --override '--passive --wait --norestart --config `"{0}`"'" -f $VsConfigPath)
    } else {
        if (-not (Test-IsAdmin)) {
            Write-Warn "Visual Studio Installer requires Administrator privileges (UAC prompt may appear)."
        }

        $existingBt = Find-AnyVsBuildToolsPath
        $vsSetup = Join-Path ${env:ProgramFiles(x86)} "Microsoft Visual Studio\Installer\setup.exe"

        if ($existingBt -and (Test-Path $vsSetup)) {
            Write-Host "Existing VS Build Tools found at $existingBt; modifying with minimal components..."
            $proc = Start-Process -FilePath $vsSetup -ArgumentList @(
                "modify",
                "--installPath", "`"$existingBt`"",
                "--config", "`"$VsConfigPath`"",
                "--passive", "--wait", "--norestart"
            ) -Wait -PassThru
            if ($proc.ExitCode -notin @(0, 3010)) {
                throw "Visual Studio Installer modify failed with exit code $($proc.ExitCode)."
            }
            if ($proc.ExitCode -eq 3010) {
                Write-Warn "MSVC components installed; Windows recommends a reboot (exit code 3010)."
            }
        } else {
            if (-not $hasWinget) { throw "MSVC Build Tools missing and winget is unavailable." }
            $override = "--passive --wait --norestart --config `"$VsConfigPath`""
            if ($VsInstallPath) {
                $override = "$override --installPath `"$VsInstallPath`""
            }
            Write-Host "Installing minimal Microsoft.VisualStudio.2022.BuildTools via winget..."
            & winget install -e --id Microsoft.VisualStudio.2022.BuildTools --accept-package-agreements --accept-source-agreements --override $override
            if ($LASTEXITCODE -notin @(0, 3010)) {
                throw "winget MSVC Build Tools install failed with exit code $LASTEXITCODE."
            }
            if ($LASTEXITCODE -eq 3010) {
                Write-Warn "MSVC Build Tools installed; Windows recommends a reboot (exit code 3010)."
            }
        }

        $msvcPath = Find-MsvcInstallPath
        $rcPath = Find-WinSdkRc
        if ($msvcPath) { Write-Ok "MSVC verified: $msvcPath" } else { Write-Warn "MSVC not yet detected by vswhere (try reopening terminal or rebooting)." }
        if ($rcPath) { Write-Ok "Windows SDK rc.exe verified: $rcPath" } else { Write-Warn "Windows SDK rc.exe not yet detected." }
    }
}

# 4. Rust minimal profile (x86_64-pc-windows-msvc + clippy, no ~700 MB rust-docs)
Write-Section "4. Rust Toolchain (stable-x86_64-pc-windows-msvc, minimal profile)"
Refresh-ProcessPath
$rustupCmd = Get-Command rustup -ErrorAction SilentlyContinue

if ($UseCnMirror -and -not $CheckOnly) {
    [Environment]::SetEnvironmentVariable("RUSTUP_DIST_SERVER", "https://rsproxy.cn", "User")
    [Environment]::SetEnvironmentVariable("RUSTUP_UPDATE_ROOT", "https://rsproxy.cn/rustup", "User")
    $env:RUSTUP_DIST_SERVER = "https://rsproxy.cn"
    $env:RUSTUP_UPDATE_ROOT = "https://rsproxy.cn/rustup"
    Write-Ok "Configured user-level Rustup mirror: https://rsproxy.cn"
}

if (-not $rustupCmd) {
    if ($CheckOnly) {
        Write-Fail "rustup missing. Will download official rustup-init.exe and install --profile minimal --component clippy."
    } else {
        $initUrl = if ($UseCnMirror) {
            "https://rsproxy.cn/rustup/dist/x86_64-pc-windows-msvc/rustup-init.exe"
        } else {
            "https://static.rust-lang.org/rustup/dist/x86_64-pc-windows-msvc/rustup-init.exe"
        }
        $initExe = Join-Path $env:TEMP "rustup-init-twinkle.exe"
        Write-Host "Downloading rustup-init.exe from $initUrl ..."
        Invoke-WebRequest -Uri $initUrl -OutFile $initExe -UseBasicParsing
        try {
            Write-Host "Installing Rust stable-x86_64-pc-windows-msvc (--profile minimal --component clippy)..."
            & $initExe -y --default-host x86_64-pc-windows-msvc --default-toolchain stable --profile minimal --component clippy
            if ($LASTEXITCODE -ne 0) { throw "rustup-init.exe exited with code $LASTEXITCODE." }
        } finally {
            Remove-Item -LiteralPath $initExe -Force -ErrorAction SilentlyContinue
        }
        Refresh-ProcessPath
    }
} else {
    Write-Ok "rustup found: $(((& rustup --version) -join ' ').Trim())"
    if (-not $CheckOnly) {
        & rustup set profile minimal
        & rustup toolchain install stable-x86_64-pc-windows-msvc --profile minimal --component clippy
        & rustup default stable-x86_64-pc-windows-msvc
    }
}

$rustcCmd = Get-Command rustc -ErrorAction SilentlyContinue
if ($rustcCmd) {
    $rustcVv = (& rustc -vV) -join "`n"
    if ($rustcVv -match "host:\s+x86_64-pc-windows-msvc") {
        Write-Ok "Active host toolchain is x86_64-pc-windows-msvc ($(((& rustc --version) -join ' ').Trim()))."
    } else {
        Write-Warn "Active rustc host is NOT x86_64-pc-windows-msvc! Run: rustup default stable-x86_64-pc-windows-msvc"
    }

    $installedComps = & rustup component list --installed 2>$null
    if ($installedComps -match "^clippy") {
        Write-Ok "clippy component installed."
    } else {
        Write-Fail "clippy component missing. Run: rustup component add clippy"
    }
    if ($installedComps -match "^rust-docs") {
        Write-Warn "rust-docs is installed (~700 MB / 65k files). To reclaim disk space, run: rustup component remove rust-docs"
    } else {
        Write-Ok "rust-docs not installed (minimal disk footprint preserved)."
    }
}

# 5. User-level ~/.cargo/config.toml (rust-lld.exe + trimmed dev debuginfo)
if (-not $SkipCargoConfig) {
    Write-Section "5. User-Level Cargo Speed & Disk Config ($CargoConfigPath)"
    $managedBlock = @"
# >>> twinkle-rs-neon local dev speed & disk optimization >>>
[target.x86_64-pc-windows-msvc]
linker = "rust-lld.exe"

[profile.dev]
debug = "line-tables-only"

[profile.dev.package."*"]
debug = false
# <<< twinkle-rs-neon local dev speed & disk optimization <<<
"@

    $existing = if (Test-Path $CargoConfigPath) { [string](Get-Content -Raw -Path $CargoConfigPath) } else { "" }

    if ($existing -match "twinkle-rs-neon local dev speed" -or ($existing -match "rust-lld\.exe" -and $existing -match "line-tables-only")) {
        Write-Ok "User Cargo config already contains rust-lld.exe + trimmed dev debuginfo."
    } elseif ($CheckOnly) {
        Write-Fail "User Cargo config ($CargoConfigPath) does not yet enable rust-lld.exe + trimmed dev debuginfo."
    } elseif ($existing -match "\[target\.x86_64-pc-windows-msvc\]" -or $existing -match "\[profile\.dev\]") {
        Write-Warn "Existing $CargoConfigPath already defines [target.x86_64-pc-windows-msvc] or [profile.dev]. Skipping auto-edit to avoid duplicates; merge manually per docs/07-LOCAL-WINDOWS-SETUP.md."
    } else {
        New-Item -ItemType Directory -Force -Path $CargoHome | Out-Null
        if ($existing.Length -gt 0) {
            Copy-Item -Path $CargoConfigPath -Destination "$CargoConfigPath.bak" -Force
            Write-Ok "Backed up existing Cargo config to $CargoConfigPath.bak"
        }
        $prefix = if ($existing.Length -gt 0 -and -not $existing.EndsWith("`n")) { "`n`n" } elseif ($existing.Length -gt 0) { "`n" } else { "" }
        $utf8NoBom = [System.Text.UTF8Encoding]::new($false)
        [System.IO.File]::WriteAllText($CargoConfigPath, ($existing + $prefix + $managedBlock + "`n"), $utf8NoBom)
        Write-Ok "Updated $CargoConfigPath with rust-lld.exe + trimmed dev debuginfo (UTF-8 without BOM)."
    }
}

# 6. Summary & Next Verification Commands
Write-Section "6. Next Verification Commands (Run inside repo root)"
Write-Host @"
  # Open a fresh PowerShell if PATH was just updated, then run:
  node scripts/generate-icons.mjs
  npm --prefix ui ci
  npx --prefix ui tsc -p ui/tsconfig.json --noEmit
  npm --prefix ui run build
  cargo clippy -p twinkle-config -p twinkle-core --all-targets -- -D warnings
  cargo test -p twinkle-config -p twinkle-core
  cargo clippy --workspace --all-targets -- -D warnings
  cargo build -p twinkle-rs          # Fast local dev binary (target\debug\twinkle-rs.exe)

  # Optional disk & speed boosters (see docs/07-LOCAL-WINDOWS-SETUP.md):
  #   - Place repo + CARGO_HOME on a Windows 11 Dev Drive (dynamically expanding VHDX)
  #   - Keep a single persistent target\ directory (avoid multi-worktree target\ explosion)
  #   - Clean stale artifacts periodically: cargo install cargo-sweep && cargo sweep --time 14
"@
