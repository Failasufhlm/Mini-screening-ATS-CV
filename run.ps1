# Menjalankan ATS (Laravel Rust). Pertama kali butuh beberapa menit karena kompilasi.
$ErrorActionPreference = "Stop"
Set-Location $PSScriptRoot

if (-not (Get-Command cargo -ErrorAction SilentlyContinue)) {
    Write-Host "Rust (cargo) belum terpasang. Pasang dari rustup.rs lalu buka terminal baru." -ForegroundColor Red
    exit 1
}

# Buat .env + APP_KEY sekali saja
if (-not (Test-Path ".env")) {
    cargo run -- key:generate
}

# Buat tabel database (aman dijalankan berulang)
cargo run -- migrate

Write-Host "Buka http://127.0.0.1:8000" -ForegroundColor Green
cargo run
