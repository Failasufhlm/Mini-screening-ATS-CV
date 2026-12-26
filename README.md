# ATS CV Screening — Laravel Rust

Dibangun 100% dengan Laravel Rust (framework Laravel untuk Rust, versi beta 0.3).

- Upload CV (PDF) -> sistem membaca isinya -> dinilai terhadap ketentuan perusahaan.
- Database: SQLite (file storage/app/database.sqlite, dibuat otomatis).
- Tanpa PHP, Composer, atau Node.js.

## Menjalankan (Windows)
Butuh Rust 1.99+ (rustup.rs). Buka PowerShell di folder ini:

    powershell -ExecutionPolicy Bypass -File .\run.ps1

Buka http://127.0.0.1:8000

## Struktur penting
- src/analysis.rs                       mesin analisis CV (ekstraksi info + penilaian)
- src/http/handlers/screenings.rs       halaman & upload (validasi, baca PDF, simpan)
- src/models/screening.rs               model Screening
- database/migrations/                  migrasi tabel screenings
- resources/views/screenings/index.html tampilan
- src/routes/web.rs                     rute

## Tes
    cargo test --lib
