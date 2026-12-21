# Proposal

## Why

ChillNote sudah mendistribusikan installer `.deb` dan `.dmg` lewat GitHub Release, tetapi aplikasi tidak pernah mengetahui keberadaan versi baru: pengguna harus memantau halaman rilis sendiri. Ini menyebabkan pengguna tetap menjalankan versi lama meski perbaikan sudah tersedia.

## What Changes

- Menambahkan pemeriksaan versi aplikasi terhadap rilis terbaru di GitHub API, baik otomatis saat startup maupun lewat aksi manual di Pengaturan.
- Menampilkan notifikasi non-invasif di UI ketika versi lebih baru tersedia, lengkap dengan nomor versi dan tombol untuk membuka halaman rilis di browser.
- Menyimpan preferensi pengguna (aktif/nonaktif, waktu pengecekan terakhir, versi terakhir yang diberitahukan) sebagai pengaturan lokal.
- Menangani kondisi offline, gagal koneksi, dan respons API tidak valid secara senyap tanpa mengganggu penggunaan catatan.
- Menambahkan dependensi HTTP client dan mekanisme pembatalan request agar pengecekan tidak memblokir UI.

Bukan bagian dari perubahan ini: pengunduhan otomatis, verifikasi tanda tangan, dan penggantian binary/installer (self-update). Itu dicatat sebagai backlog karena `.deb` dan `.dmg` memerlukan jalur instalasi berbeda.

## Capabilities

### New Capabilities

- `app-updater`: pengecekan versi rilis terbaru, penentuan apakah versi lebih baru, notifikasi di UI, dan navigasi ke halaman rilis.

### Modified Capabilities

_Tidak ada. Proyek belum memiliki spec durable (`openspec list --specs` kosong), sehingga seluruh perilaku baru dirumuskan sebagai capability baru._

## Impact

- `src/app.rs` — state baru untuk hasil pengecekan, worker pengecekan versi, dan aksi membuka rilis.
- `src/views.rs` — kartu/status notifikasi di Pengaturan dan banner ringan di header.
- `src/domain/mod.rs` — field pengaturan baru (optimalisasi tema/pane tidak berubah).
- `src/storage/mod.rs` — persistensi pengaturan baru.
- `Cargo.toml` — dependensi HTTP client (mis. `ureq`) dengan TLS.
- GitHub Releases — sumber metadata versi (tag `v*`); workflow yang sudah ada tidak perlu diubah.
- `SECURITY.md` — penjelasan bahwa pengecekan versi melakukan koneksi keluar terbatas ke GitHub API.
