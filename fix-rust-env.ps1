
# HUNDAF EDGE - Fix Rust build environment
# Moves RUSTUP_HOME and CARGO_HOME to D: drive where space is available

$ErrorActionPreference = "Continue"

Write-Host "=== Moving Rust environment to D: drive ===" -ForegroundColor Cyan

# Set env vars for this session
$env:RUSTUP_HOME = "D:\.rustup"
$env:CARGO_HOME  = "D:\.cargo"
$env:PATH        = "D:\w64devkit\bin;$env:PATH"
$env:CARGO_TARGET_DIR = "D:\hundaf-build"

# Persist permanently
[System.Environment]::SetEnvironmentVariable("RUSTUP_HOME", "D:\.rustup", "User")
[System.Environment]::SetEnvironmentVariable("CARGO_HOME",  "D:\.cargo",  "User")
[System.Environment]::SetEnvironmentVariable("CARGO_TARGET_DIR", "D:\hundaf-build", "User")

$currentPath = [System.Environment]::GetEnvironmentVariable("PATH", "User")
if ($currentPath -notlike "*w64devkit*") {
    [System.Environment]::SetEnvironmentVariable("PATH", "D:\w64devkit\bin;$currentPath", "User")
    Write-Host "Added w64devkit to permanent PATH" -ForegroundColor Green
}

# Copy .rustup from C: to D: (if C:\.rustup exists and D:\.rustup doesn't)
if ((Test-Path "C:\Users\LENOVO\.rustup") -and (-not (Test-Path "D:\.rustup"))) {
    Write-Host "Copying .rustup to D: ..." -ForegroundColor Yellow
    Copy-Item -Recurse "C:\Users\LENOVO\.rustup" "D:\.rustup" -Force -ErrorAction SilentlyContinue
    Write-Host "Done. Removing original..." -ForegroundColor Yellow
    Remove-Item -Recurse -Force "C:\Users\LENOVO\.rustup" -ErrorAction SilentlyContinue
} elseif (Test-Path "D:\.rustup") {
    Write-Host "D:\.rustup already exists" -ForegroundColor Green
    Remove-Item -Recurse -Force "C:\Users\LENOVO\.rustup" -ErrorAction SilentlyContinue
}

# Copy .cargo from C: to D:
if ((Test-Path "C:\Users\LENOVO\.cargo") -and (-not (Test-Path "D:\.cargo"))) {
    Write-Host "Copying .cargo to D: ..." -ForegroundColor Yellow
    Copy-Item -Recurse "C:\Users\LENOVO\.cargo" "D:\.cargo" -Force -ErrorAction SilentlyContinue
    Write-Host "Done. Removing original..." -ForegroundColor Yellow
    Remove-Item -Recurse -Force "C:\Users\LENOVO\.cargo" -ErrorAction SilentlyContinue
} elseif (Test-Path "D:\.cargo") {
    Write-Host "D:\.cargo already exists" -ForegroundColor Green
    Remove-Item -Recurse -Force "C:\Users\LENOVO\.cargo" -ErrorAction SilentlyContinue
}

Write-Host ""
Write-Host "=== Verifying environment ===" -ForegroundColor Cyan
Write-Host "RUSTUP_HOME = $env:RUSTUP_HOME"
Write-Host "CARGO_HOME  = $env:CARGO_HOME"
$drive = Get-PSDrive C
Write-Host "C: Free: $([Math]::Round($drive.Free/1MB,1)) MB"

Write-Host ""
Write-Host "=== Reinstalling Rust GNU toolchain (complete) ===" -ForegroundColor Cyan
rustup toolchain install stable-x86_64-pc-windows-gnu --force-reinstall
rustup default stable-x86_64-pc-windows-gnu

Write-Host ""
Write-Host "=== Verifying toolchain ===" -ForegroundColor Cyan
rustc --version
cargo --version

Write-Host ""
Write-Host "=== Starting build ===" -ForegroundColor Cyan
Set-Location "D:\New folder (2)\Desktop\RUST PROJECT"
cargo build --workspace
