param(
  [switch]$DisableDevTools,
  [ValidateSet("all", "installer", "portable")]
  [string]$Target = "all"
)

$ErrorActionPreference = "Stop"
$RepoRoot = Split-Path -Parent $MyInvocation.MyCommand.Path
$DistDir = Join-Path $RepoRoot "dist"
$ReleaseExe = Join-Path $RepoRoot "src-tauri\target\release\nava.exe"
$PortableExe = Join-Path $DistDir "Nava-portable.exe"

$TauriArgs = @("tauri", "build")
if ($DisableDevTools) {
  $TauriArgs += @("--", "--features", "hardened")
}

if ($Target -eq "all" -or $Target -eq "installer") {
  Write-Host "Building Nava NSIS Installer..."
  npx @TauriArgs
  if ($LASTEXITCODE -ne 0) {
    exit $LASTEXITCODE
  }
} elseif ($Target -eq "portable") {
  $CargoArgs = @("build", "--release", "--manifest-path", "src-tauri/Cargo.toml")
  if ($DisableDevTools) {
    $CargoArgs += @("--features", "hardened")
  }
  Write-Host "Building Nava Portable Release..."
  cargo @CargoArgs
  if ($LASTEXITCODE -ne 0) {
    exit $LASTEXITCODE
  }
}

if ($Target -eq "all" -or $Target -eq "portable") {
  New-Item -ItemType Directory -Force -Path $DistDir | Out-Null
  if (Test-Path $ReleaseExe) {
    Copy-Item -Path $ReleaseExe -Destination $PortableExe -Force
    Write-Host "Portable executable ready: $PortableExe"
  }
}
