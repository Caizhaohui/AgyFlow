#requires -Version 5.1
<#
AgyFlow Windows native verification (Batch W / W6-W7).

Run from the repository root on a real Windows host:
    powershell -ExecutionPolicy Bypass -File scripts\verify.ps1

Stages (any failure exits non-zero):
  fmt -> clippy -> tests -> release build -> Python golden vectors ->
  isolated release CLI smoke -> evidence (revision, Cargo.lock hash,
  binary SHA-256, artifact manifest)

The script is a verification/acceptance helper only: it never installs
binaries into a system location and never touches production authorization
state. Release smoke runs against disposable project/home/config fixtures
with Git configuration isolation.
#>
$ErrorActionPreference = "Stop"
Set-StrictMode -Version Latest

$Repo = (Resolve-Path (Join-Path $PSScriptRoot "..")).Path
Set-Location $Repo

function Fail([string]$message) {
    Write-Host "FAIL: $message" -ForegroundColor Red
    exit 1
}

function Step([string]$name, [scriptblock]$action) {
    Write-Host "==> $name" -ForegroundColor Cyan
    $global:LASTEXITCODE = 0
    & $action
    $code = $global:LASTEXITCODE
    if ($code -ne 0) {
        Fail "$name exited with code $code"
    }
}

function Find-Python {
    foreach ($candidate in @("python", "python3", "py")) {
        $command = Get-Command $candidate -ErrorAction SilentlyContinue
        if ($null -ne $command) {
            return $command.Source
        }
    }
    Fail "Python 3.11+ is required for the golden-vector tests"
}

function Restore-Env([hashtable]$saved) {
    foreach ($key in $saved.Keys) {
        $value = $saved[$key]
        if ($null -eq $value) {
            Remove-Item -Path ("Env:" + $key) -ErrorAction SilentlyContinue
        } else {
            Set-Item -Path ("Env:" + $key) -Value $value
        }
    }
}

Write-Host "AgyFlow Windows verification"
Write-Host "Repository: $Repo"

# ---- Toolchain presence -----------------------------------------------
foreach ($tool in @("cargo", "rustc", "git")) {
    if ($null -eq (Get-Command $tool -ErrorAction SilentlyContinue)) {
        Fail "required tool '$tool' is not on PATH"
    }
}
Write-Host ("rustc: " + (& rustc --version))
Write-Host ("cargo: " + (& cargo --version))
$Python = Find-Python
Write-Host ("python: " + (& $Python --version 2>&1))

# ---- 1. Format ---------------------------------------------------------
Step "cargo fmt --check" {
    & cargo fmt --all -- --check
}

# ---- 2. Clippy ---------------------------------------------------------
Step "cargo clippy --locked --all-targets -- -D warnings" {
    & cargo clippy --locked --all-targets -- -D warnings
}

# ---- 3. Tests (unit + CLI integration + exit codes + windows smoke) ----
Step "cargo test --locked" {
    & cargo test --locked
}

# ---- 4. Release build --------------------------------------------------
Step "cargo build --release --locked" {
    & cargo build --release --locked
}

# ---- 5. Python golden vectors (independent validator) ------------------
Step "python golden vectors" {
    & $Python -I -m unittest discover -s tests -p "test_*.py"
}

# ---- 6. Isolated release CLI smoke -------------------------------------
$Binary = Join-Path $Repo "target\release\agyflow.exe"
if (-not (Test-Path $Binary)) {
    Fail "release binary not found: $Binary"
}
Write-Host "==> isolated release CLI smoke" -ForegroundColor Cyan

$Fixture = Join-Path ([System.IO.Path]::GetTempPath()) ("agyflow-verify-" + [guid]::NewGuid().ToString("N"))
$FixtureHome = Join-Path $Fixture "home"
$FixtureXdg = Join-Path $Fixture "xdg"
$FixtureProject = Join-Path $Fixture "project"
$FixtureLocal = Join-Path $Fixture "local"
$FixtureTemp = Join-Path $Fixture "tmp"
$GitCommand = Get-Command git
$GitDir = Split-Path $GitCommand.Source -Parent
$EnvNames = @(
    "HOME", "USERPROFILE", "XDG_CONFIG_HOME", "APPDATA", "LOCALAPPDATA",
    "TEMP", "TMP", "PATH", "GIT_CONFIG_GLOBAL", "GIT_CONFIG_NOSYSTEM",
    "GIT_OPTIONAL_LOCKS", "AGYFLOW_TEST_ISOLATE_GIT_CONFIG"
)
$SavedEnv = @{}
foreach ($name in $EnvNames) {
    $SavedEnv[$name] = [Environment]::GetEnvironmentVariable($name, "Process")
}

try {
    New-Item -ItemType Directory -Force -Path $FixtureHome | Out-Null
    New-Item -ItemType Directory -Force -Path (Join-Path $FixtureHome ".config\ai-collaboration-v4") | Out-Null
    New-Item -ItemType Directory -Force -Path $FixtureXdg | Out-Null
    New-Item -ItemType Directory -Force -Path $FixtureProject | Out-Null
    New-Item -ItemType Directory -Force -Path $FixtureLocal | Out-Null
    New-Item -ItemType Directory -Force -Path $FixtureTemp | Out-Null

    $env:HOME = $FixtureHome
    $env:USERPROFILE = $FixtureHome
    $env:XDG_CONFIG_HOME = $FixtureXdg
    $env:APPDATA = $FixtureXdg
    $env:LOCALAPPDATA = $FixtureLocal
    $env:TEMP = $FixtureTemp
    $env:TMP = $FixtureTemp
    $env:PATH = "$GitDir;C:\Windows\System32;C:\Windows"
    $env:GIT_CONFIG_GLOBAL = "NUL"
    $env:GIT_CONFIG_NOSYSTEM = "1"
    $env:GIT_OPTIONAL_LOCKS = "0"
    $env:AGYFLOW_TEST_ISOLATE_GIT_CONFIG = "1"

    Push-Location $FixtureProject
    try {
        $StatusText = (& $Binary status --json 2>$null | Out-String)
        $StatusCode = $global:LASTEXITCODE
        if ($StatusCode -ne 0) {
            throw "status expected exit 0, got $StatusCode"
        }
        $Status = $StatusText | ConvertFrom-Json
        $Root = [string]$Status.project.root
        if (-not $Root.StartsWith($FixtureProject, [System.StringComparison]::OrdinalIgnoreCase)) {
            throw "status project root escaped fixture: $Root"
        }

        $GateText = (& $Binary gate --json 2>$null | Out-String)
        $GateCode = $global:LASTEXITCODE
        if ($GateCode -ne 2) {
            throw "gate must exit 2 (DENY fail-closed), got $GateCode"
        }
        $Gate = $GateText | ConvertFrom-Json
        if ($Gate.decision -ne "DENY" -or $Gate.binding -ne "NOT_BOUND" -or $Gate.contract.status -ne "UNIMPLEMENTED") {
            throw "gate response is not the fail-closed DENY/NOT_BOUND/UNIMPLEMENTED contract"
        }

        $StartText = (& $Binary start --dry-run 2>$null | Out-String)
        $StartCode = $global:LASTEXITCODE
        if ($StartCode -ne 2) {
            throw "start --dry-run must exit 2 (BLOCKED), got $StartCode"
        }
        if ($StartText -notmatch 'result = "BLOCKED"' -or $StartText -notmatch "verified_launch_arguments = \[\]") {
            throw "start --dry-run did not report BLOCKED with empty verified arguments"
        }
    } finally {
        Pop-Location
    }
} catch {
    Restore-Env $SavedEnv
    Remove-Item -Recurse -Force $Fixture -ErrorAction SilentlyContinue
    Fail ("isolated release CLI smoke failed: " + $_.Exception.Message)
} finally {
    Restore-Env $SavedEnv
    Remove-Item -Recurse -Force $Fixture -ErrorAction SilentlyContinue
}
Write-Host "isolated CLI smoke: PASS"

# ---- 7. Evidence binding ----------------------------------------------
Write-Host "==> evidence" -ForegroundColor Cyan
$Revision = (& git rev-parse HEAD).Trim()
$LockHash = (Get-FileHash "Cargo.lock" -Algorithm SHA256).Hash.ToLowerInvariant()
$BinaryHash = (Get-FileHash $Binary -Algorithm SHA256).Hash.ToLowerInvariant()
$Triple = (& rustc -vV | Select-String "^host:").ToString().Trim()
$Rustc = (& rustc --version).ToString().Trim()

$Artifacts = Join-Path $Repo "target\windows-verify-artifacts"
New-Item -ItemType Directory -Force -Path $Artifacts | Out-Null
Copy-Item -Force $Binary (Join-Path $Artifacts "agyflow.exe")

$Manifest = [ordered]@{
    schema                 = "agyflow.windows-verify-manifest"
    version                = 1
    source_revision        = $Revision
    target_triple          = $Triple
    rustc_version          = $Rustc
    cargo_lock_sha256      = $LockHash
    binary_sha256          = $BinaryHash
    binary_path            = "target/windows-verify-artifacts/agyflow.exe"
    golden_vectors         = "PASS"
    tests                  = "PASS"
    isolated_cli_smoke     = "PASS"
    status                 = "WINDOWS_NATIVE_ACCEPTANCE_PENDING"
}
$ManifestPath = Join-Path $Artifacts "MANIFEST.json"
$Manifest | ConvertTo-Json -Depth 5 | Set-Content -Encoding UTF8 $ManifestPath
$ManifestHash = (Get-FileHash $ManifestPath -Algorithm SHA256).Hash.ToLowerInvariant()

Write-Host ""
Write-Host "source_revision=$Revision"
Write-Host "target_triple=$Triple"
Write-Host "rustc=$Rustc"
Write-Host "cargo_lock_sha256=$LockHash"
Write-Host "binary_sha256=$BinaryHash"
Write-Host "manifest=$ManifestPath"
Write-Host "manifest_sha256=$ManifestHash"
Write-Host ""
Write-Host "WINDOWS_VERIFY_PASSED (candidate artifact; native acceptance pending)" -ForegroundColor Green
exit 0
