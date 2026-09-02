# HUNDAF EDGE — Enterprise API Gateway & Traffic Management Platform

> **Control Every Request. Protect Every Service.**

HUNDAF EDGE is a high-performance, asynchronous Rust-powered API gateway and intelligent traffic management platform engineered by **HUNDAF DIGITAL SOLUTION** (`#151A6B` Navy / `#FB780F` Orange).

---

## 🏗️ Architecture

```text
                     INTERNET / CLIENTS
                             │
                             ▼
               ┌───────────────────────────┐
               │    HUNDAF EDGE GATEWAY    │
               │         (:8080)           │
               │                           │
               │   • WAF Security Shield   │
               │   • Rate Limiting         │
               │   • JWT / API Key Auth    │
               │   • Priority Trie Router  │
               │   • Circuit Breaker       │
               │   • Round Robin / LeastCn │
               │   • Response Cache Engine │
               │   • Streaming & WebSocket │
               └─────────────┬─────────────┘
                             │
             ┌───────────────┼───────────────┐
             ▼               ▼               ▼
        Student API     Student API     Payment API
        (:9001)         (:9002)         (:9003)
             │               │               │
             └───────────────┼───────────────┘
                             ▼
                     Real-Time Telemetry
                             │
             ┌───────────────┴───────────────┐
             ▼                               ▼
       CONTROL PLANE                   MANAGEMENT UI
       REST API (:8081)             Next.js 14 (:3000)
```

---

## 🚀 How to Run

### Option 1: One-Click Quick Start (PowerShell)

Run the orchestration script in PowerShell:
```powershell
.\start-all.ps1
```

### Option 2: Step-by-Step Individual Commands

#### 1. Start the Mock Upstream Microservices (Ports 9001 & 9003)
```powershell
cargo run --bin hundaf-mock-backend -- --port 9001 --name "Student Service Instance 1"
```
In another terminal:
```powershell
cargo run --bin hundaf-mock-backend -- --port 9003 --name "Payment Service Instance"
```

#### 2. Start the HUNDAF EDGE Data Plane Gateway (:8080)
```powershell
cargo run --bin hundaf-gateway -- --config hundaf.yaml
```

#### 3. Start the Control Plane Management API (:8081)
```powershell
cargo run --bin hundaf-control-api
```

#### 4. Launch the Enterprise Web Dashboard (:3000)
```powershell
cd apps/frontend
npm install
npm run dev
```
Open **[http://localhost:3000](http://localhost:3000)** in your browser.

---

## 🛠️ CLI Tool Usage (`hundaf`)

```powershell
# Validate configuration file
cargo run --bin hundaf -- config validate hundaf.yaml

# Deploy & hot-reload configuration on live gateway
cargo run --bin hundaf -- deploy --config hundaf.yaml

# Inspect live cluster status & metrics
cargo run --bin hundaf -- status

# List active microservices
cargo run --bin hundaf -- service list

# List routing rules
cargo run --bin hundaf -- route list

# View live access logs
cargo run --bin hundaf -- logs --limit 20
```

---

## 🔒 Testing Security & Proxy Features

### 1. Successful Route Forwarding (Round Robin load balanced to :9001):
```powershell
curl http://localhost:8080/api/students/101
```
*Response Header:* `x-hundaf-edge: HUNDAF EDGE`, `x-hundaf-latency-ms: ...`

### 2. WAF Injection Prevention (Blocked by WAF with 403 Forbidden):
```powershell
curl "http://localhost:8080/api/students/101?query=UNION+SELECT+*+FROM+users"
```
*Response:*
```json
{
  "success": false,
  "error": {
    "code": "SECURITY_VIOLATION",
    "message": "WAF blocked SQL Injection pattern"
  }
}
```

### 3. Rate Limiting Protection (429 Too Many Requests):
Send more than 100 requests within a minute to trigger the token bucket rate limiter.
