# HUNDAF EDGE - Local Environment Launcher
Write-Host "==========================================================" -ForegroundColor Cyan
Write-Host "  HUNDAF EDGE — Intelligent API Gateway & Traffic Platform" -ForegroundColor DarkBlue -BackgroundColor White
Write-Host "  Control Every Request. Protect Every Service." -ForegroundColor Yellow
Write-Host "==========================================================" -ForegroundColor Cyan

# 1. Start Upstream Microservice on 9001
Write-Host "[1/4] Launching Mock Student Service on :9001..." -ForegroundColor Green
Start-Process powershell -ArgumentList "-NoExit", "-Command", "cargo run --bin hundaf-mock-backend -- --port 9001 --name 'Student Service Instance 1'"

# 2. Start Gateway Data Plane on 8080
Write-Host "[2/4] Launching HUNDAF EDGE Data Plane Gateway on :8080..." -ForegroundColor Green
Start-Process powershell -ArgumentList "-NoExit", "-Command", "cargo run --bin hundaf-gateway -- --config hundaf.yaml"

# 3. Start Control Plane API on 8081
Write-Host "[3/4] Launching Control Plane Management API on :8081..." -ForegroundColor Green
Start-Process powershell -ArgumentList "-NoExit", "-Command", "cargo run --bin hundaf-control-api"

# 4. Start Next.js Management Dashboard on 3000
Write-Host "[4/4] Launching Next.js Enterprise Dashboard on :3000..." -ForegroundColor Green
Start-Process powershell -ArgumentList "-NoExit", "-Command", "cd apps/frontend; npm run dev"

Write-Host "`nAll HUNDAF EDGE services initiated successfully!" -ForegroundColor Cyan
Write-Host "Dashboard: http://localhost:3000" -ForegroundColor Yellow
Write-Host "Gateway:   http://localhost:8080" -ForegroundColor Yellow
Write-Host "Control:   http://localhost:8081" -ForegroundColor Yellow
