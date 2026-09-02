# HUNDAF EDGE - Quick Start Script
# Runs Gateway, Control Plane, Mock Backends, and Frontend

$ErrorActionPreference = "Continue"

Write-Host "=========================================================" -ForegroundColor Cyan
Write-Host "       HUNDAF EDGE - ENTERPRISE TRAFFIC PLATFORM          " -ForegroundColor Yellow
Write-Host "           HUNDAF DIGITAL SOLUTION                        " -ForegroundColor White
Write-Host "=========================================================" -ForegroundColor Cyan

# Set Environment Variables
$env:RUSTUP_HOME = "D:\.rustup"
$env:CARGO_HOME  = "D:\.cargo"
$env:PATH        = "D:\w64devkit\bin;D:\.cargo\bin;$env:PATH"
$env:CARGO_TARGET_DIR = "D:\hundaf-build"

# Binaries location
$binDir = "D:\hundaf-build\debug"

Write-Host "`n[1/5] Starting Student Upstream #1 (:9001)..." -ForegroundColor Green
Start-Process powershell -ArgumentList "-NoExit", "-Command", "cd 'D:\New folder (2)\Desktop\RUST PROJECT'; `$env:RUST_LOG='info'; & '$binDir\hundaf-mock-backend.exe' --port 9001 --name 'Student API #1'"

Start-Sleep -Milliseconds 500

Write-Host "[2/5] Starting Student Upstream #2 (:9002)..." -ForegroundColor Green
Start-Process powershell -ArgumentList "-NoExit", "-Command", "cd 'D:\New folder (2)\Desktop\RUST PROJECT'; `$env:RUST_LOG='info'; & '$binDir\hundaf-mock-backend.exe' --port 9002 --name 'Student API #2'"

Start-Sleep -Milliseconds 500

Write-Host "[3/5] Starting Payment Gateway Upstream (:9003)..." -ForegroundColor Green
Start-Process powershell -ArgumentList "-NoExit", "-Command", "cd 'D:\New folder (2)\Desktop\RUST PROJECT'; `$env:RUST_LOG='info'; & '$binDir\hundaf-mock-backend.exe' --port 9003 --name 'Payment Service'"

Start-Sleep -Milliseconds 500

Write-Host "[4/5] Starting HUNDAF Gateway Data Plane (:8080)..." -ForegroundColor Green
Start-Process powershell -ArgumentList "-NoExit", "-Command", "cd 'D:\New folder (2)\Desktop\RUST PROJECT'; `$env:RUST_LOG='info'; & '$binDir\hundaf-gateway.exe' --config hundaf.yaml"

Start-Sleep -Milliseconds 500

Write-Host "[5/5] Starting Control Plane API (:9090)..." -ForegroundColor Green
Start-Process powershell -ArgumentList "-NoExit", "-Command", "cd 'D:\New folder (2)\Desktop\RUST PROJECT'; `$env:RUST_LOG='info'; & '$binDir\hundaf-control-api.exe'"

Write-Host "`n=========================================================" -ForegroundColor Cyan
Write-Host " All HUNDAF EDGE Services are now RUNNING!             " -ForegroundColor Green
Write-Host "=========================================================" -ForegroundColor Cyan
Write-Host " 🌐 Web Dashboard:    http://localhost:3000" -ForegroundColor White
Write-Host " ⚡ Gateway Proxy:    http://localhost:8080" -ForegroundColor White
Write-Host " 🎛️ Control Plane:    http://localhost:9090" -ForegroundColor White
Write-Host " 🎯 Upstream #1:      http://localhost:9001" -ForegroundColor White
Write-Host " 🎯 Upstream #2:      http://localhost:9002" -ForegroundColor White
Write-Host " 🎯 Upstream #3:      http://localhost:9003" -ForegroundColor White
Write-Host "=========================================================" -ForegroundColor Cyan
