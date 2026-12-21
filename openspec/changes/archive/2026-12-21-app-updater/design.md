# Design

## Context

Lihat `proposal.md` untuk motivasi. Kondisi saat ini:

- Aplikasi eframe/egui sepenuhnya lokal, tanpa dependensi HTTP.
- `Cargo.toml` belum punya HTTP client; `SECURITY.md` menyatakan tidak ada koneksi jaringan.
- GitHub Actions sudah mempublikasikan `.deb` dan `.dmg` ke Releases dengan tag `v*`,
  sehingga metadata versi tersedia publik tanpa perubahan CI.
- `AppState` sudah punya pola worker + `mpsc::Receiver` yang dipoll tiap frame
  (export/import dan image pipeline), serta sistem pengaturan key-value di SQLite.
- Perilaku yang diharapkan dirinci di `specs/app-updater/spec.md`.

## Goals / Non-Goals

**Goals:**

- Mengetahui rilis stabil terbaru tanpa campur tangan pengguna, dengan satu permintaan
  publik ke GitHub API.
- Menampilkan notifikasi ringan dan mengarahkan ke halaman rilis memakai penanganan URL
  yang sudah aman.
- Menghormati preferensi pengguna dan bekerja tanpa mengganggu pengetikan.
- Menyimpan semua state di pengaturan lokal yang sudah ada.

**Non-Goals:**

- Tidak mengunduh installer, tidak mengganti binary, tidak menjalankan `dpkg`/`open`.
- Tidak verifikasi tanda tangan atau checksum rilis (tidak ada artifact untuk diverifikasi
  karena tidak ada unduhan).
- Tidak telemetri, tidak pelacakan pengguna, tidak mengirim isi catatan.
- Tidak mengubah workflow rilis yang sudah ada.

## Decisions

### 1. HTTP client: `ureq` dengan TLS

Memakai `ureq` (synchronous, thread-based, rustls by default) dan memanggilnya dari thread
yang dibuat aplikasi, bukan async runtime.

Alternatif:

- `reqwest` — matang tapi menyeret runtime async + dependency lebih besar untuk satu GET.
- Memanggil `curl` — bergantung pada binary eksternal dan beda perilaku per distro.

`ureq` paling kecil dan cocok dengan pola worker thread yang sudah dipakai proyek.

### 2. Endpoint dan payload minimal

Request ke `https://api.github.com/repos/amdkholil/chillnote/releases/latest` dengan header
`User-Agent` (wajib untuk GitHub API). Hanya tiga field yang dibaca: `tag_name`, `html_url`,
dan `prerelease`. Rilis dengan `prerelease: true` atau `draft` diabaikan. Tidak ada auth,
tidak ada token.

### 3. Perbandingan versi tanpa dependency baru

Tag dibaca sebagai `v<angka>.<angka>.<angka>`, lalu dibandingkan sebagai tuple `(u64, u64, u64)`.
Tag yang tidak cocok dianggap bukan rilis stabil dan diabaikan.

Alternatif: crate `semver` — lebih lengkap untuk pre-release/build metadata, tetapi proyek
memang tidak memakai pre-release dan ingin dependency seminimal mungkin. Bila tag di masa
depan memakai format lain, parser ini yang disesuaikan.

### 4. Worker thread + channel, dipoll di `poll_jobs`

`UpdateCheckResult` dikirim lewat `mpsc` dan diproses di `AppState::poll_jobs()` bersama job
lain. Timeout koneksi/response dibatasi (urutan beberapa detik) agar thread tidak menggantung.
Hasil yang tiba setelah mode berubah atau aplikasi ditutup diabaikan.

### 5. Pengaturan baru

Tiga kunci di tabel `settings`: `update_check_enabled` (default `true`),
`last_update_check` (unix timestamp), dan `last_notified_version` (string). Tidak ada
migrasi skema: tabel `settings` sudah key-value.

### 6. Penempatan UI

- Badge ringan di sisi kanan top bar bila pembaruan tersedia: titik aksen + "vX.Y.Z",
  diklik membuka halaman rilis lewat `AppState::open_url`.
- Kartu "Pembaruan" di Pengaturan: status terakhir, tombol "Periksa sekarang", toggle
  pengecekan otomatis, dan tanggal pengecekan terakhir.
- Kegagalan jaringan tidak memunculkan toast error; hanya status di kartu Pengaturan yang
  berubah setelah pengecekan manual.

### 7. Privasi

Satu-satunya koneksi keluar adalah endpoint Releases GitHub. `SECURITY.md` diperbarui untuk
menyatakan pengecualian ini secara eksplisit, sehingga janji "tanpa jaringan" tidak menyesatkan.

## Risks / Trade-offs

- [GitHub API rate limit 60 permintaan/jam tanpa auth] → satu pengecekan per startup + manual,
  hasil di-cache per sesi; tidak ada polling berkala.
- [Pengguna offline atau TLS gagal] → kegagalan senyap, data catatan tidak tersentuh.
- [Format tag berubah] → tag diabaikan, tidak ada notifikasi; parser mudah disesuaikan.
- [Default aktif bertentangan dengan ekspektasi "local-first"] → toggle jelas di Pengaturan
  dan penjelasan di `SECURITY.md`; pengguna bisa mematikan sepenuhnya.
- [Thread menggantung saat keluar] → timeout diperpendek, hasil lama diabaikan, `on_exit`
  tidak menunggu thread.

## Migration Plan

Penambahan bersifat aditif dan tidak mengubah skema `notes`/`attachments`.

1. Tambah field `Settings` dengan nilai default; `load_settings_from` membaca kunci baru
   bila ada, memakai default bila tidak.
2. Tambah dependensi dan modul pengecekan; tidak ada perubahan pada format export/import.
3. Rilis melalui tag `v*` seperti biasa — workflow yang ada sudah menghasilkan installer.
4. Rollback: nonaktifkan pengecekan lewat pengaturan, atau revert commit; tidak ada data
   yang perlu dimigrasikan balik.

## Open Questions

_Tidak ada. Semua keputusan yang memengaruhi spec, pendekatan, atau daftar tugas sudah ditetapkan di atas._
