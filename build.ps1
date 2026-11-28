<#
.SYNOPSIS
    Build script for Melody music client on Windows
.DESCRIPTION
    Builds the Tauri 2 + Svelte 5 application for Windows
#>

param(
    [string]$BuildType = "release",
    [switch]$RunAfterBuild
)

$ErrorActionPreference = "Stop"

Write-Host "========================================" -ForegroundColor Cyan
Write-Host "  Melody Music Client - Build Script" -ForegroundColor Cyan
Write-Host "========================================" -ForegroundColor Cyan
Write-Host ""

# Check prerequisites
Write-Host "Checking prerequisites..." -ForegroundColor Yellow

$hasNode = Get-Command node -ErrorAction SilentlyContinue
$hasNpm = Get-Command npm -ErrorAction SilentlyContinue
$hasCargo = Get-Command cargo -ErrorAction SilentlyContinue
$hasTauri = Get-Command cargo-tauri -ErrorAction SilentlyContinue

if (-not $hasNode) {
    Write-Error "Node.js not found. Install from https://nodejs.org/"
    exit 1
}
if (-not $hasNpm) {
    Write-Error "npm not found."
    exit 1
}
if (-not $hasCargo) {
    Write-Error "Rust/Cargo not found. Install from https://rustup.rs/"
    exit 1
}
if (-not $hasTauri) {
    Write-Warning "Tauri CLI not found. Installing..."
    cargo install tauri-cli@2
}

Write-Host "Node.js: $((node --version))" -ForegroundColor Green
Write-Host "npm: $((npm --version))" -ForegroundColor Green
Write-Host "Rust: $((cargo --version))" -ForegroundColor Green
Write-Host "Tauri: $((cargo tauri --version 2>&1 | Select-String '\d+\.\d+\.\d+'))" -ForegroundColor Green
Write-Host ""

# Install frontend dependencies
Write-Host "Installing frontend dependencies..." -ForegroundColor Yellow
npm ci
if ($LASTEXITCODE -ne 0) {
    Write-Error "npm ci failed"
    exit 1
}

# Build frontend
Write-Host "Building frontend..." -ForegroundColor Yellow
npm run build
if ($LASTEXITCODE -ne 0) {
    Write-Error "Frontend build failed"
    exit 1
}

# Build Tauri app
Write-Host "Building Tauri app ($BuildType)..." -ForegroundColor Yellow
$tauriArgs = @("build")
if ($BuildType -eq "debug") {
    $tauriArgs += "--debug"
}

cargo tauri $tauriArgs
if ($LASTEXITCODE -ne 0) {
    Write-Error "Tauri build failed"
    exit 1
}

Write-Host ""
Write-Host "========================================" -ForegroundColor Cyan
Write-Host "  Build completed successfully!" -ForegroundColor Green
Write-Host "========================================" -ForegroundColor Cyan
Write-Host ""

# Show output locations
$outputDir = "src-tauri\target\$BuildType\bundle"
if (Test-Path $outputDir) {
    Write-Host "Output files:" -ForegroundColor Yellow
    Get-ChildItem -Recurse $outputDir -File | Where-Object { $_.Extension -in @('.exe', '.msi', '.appinstaller') } | ForEach-Object {
        Write-Host "  $($_.FullName)" -ForegroundColor Cyan
    }
}

# Run after build if requested
if ($RunAfterBuild) {
    $exePath = "src-tauri\target\$BuildType\melody.exe"
    if (Test-Path $exePath) {
        Write-Host "Running Melody..." -ForegroundColor Yellow
        & $exePath
    } else {
        Write-Warning "Executable not found at $exePath"
    }
}