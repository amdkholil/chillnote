# Tasks

## 1. Dependency & Pengaturan

- [x] 1.1 Tambahkan `ureq` dengan TLS ke `Cargo.toml` dan verifikasi `cargo check --all-targets` sukses tanpa dependency konflik
- [x] 1.2 Tambah field `update_check_enabled`, `last_update_check`, dan `last_notified_version` ke `Settings` beserta load/save di `src/storage/mod.rs`; verifikasi tes integrasi menyimpan-muat ulang ketiga nilai dan memakai default bila kunci belum ada

## 2. Inti Pengecekan Versi

- [x] 2.1 Implementasikan parser tag `v<major>.<minor>.<patch>` dan perbandingan versi di modul baru; verifikasi unit test menolak tag pratinjau/bukan angka dan menerima `0.2.0 > 0.1.0`
- [x] 2.2 Implementasikan deserialisasi respons GitHub Releases (hanya `tag_name`, `html_url`, `prerelease`, `draft`) dan tipe hasil pengecekan; verifikasi unit test mem-parsing contoh payload valid dan mengubah payload rusak menjadi kondisi gagal
- [x] 2.3 Jalankan request di worker thread dengan timeout dan kanal `mpsc`, lalu olah hasil di `AppState::poll_jobs()`; verifikasi tes `app_state` menerima hasil sukses dan gagal tanpa memblokir atau mengubah buffer editor

## 3. Tampilan & Aksi Pengguna

- [x] 3.1 Tambah kartu "Pembaruan" di Pengaturan berisi toggle otomatis, tombol "Periksa sekarang", status/waktu pengecekan terakhir; verifikasi kittest toggle tersimpan dan tombol memicu pengecekan
- [x] 3.2 Tampilkan badge ringan di top bar saat versi baru tersedia dan buka halaman rilis via `AppState::open_url`; verifikasi kittest badge muncul, URL diterima, dan skema tidak aman tetap ditolak oleh tes `link_command` yang sudah ada
- [x] 3.3 Pastikan kegagalan jaringan tidak memunculkan toast error dan tidak mengubah data catatan; verifikasi tes `app_state` dengan hasil gagal tidak menambah toast dan buffer tetap identik

## 4. Privasi & Dokumentasi

- [x] 4.1 Perbarui `SECURITY.md` untuk menyebut satu koneksi keluar ke GitHub Releases dan opsi opt-out; verifikasi bagian "Model Keamanan" memuat pengecekan versi
- [x] 4.2 Perbarui `README.md` (fitur + pengaturan pembaruan) dan `CHANGELOG.md` (entri Unreleased); verifikasi perintah/flag yang didokumentasikan sesuai implementasi

## 5. Verifikasi Integrasi

- [x] 5.1 Jalankan `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, dan `cargo test`; verifikasi seluruh tes lulus tanpa warning
- [x] 5.2 Verifikasi manual: jalankan aplikasi offline, lakukan pengecekan manual, konfirmasi tidak ada dialog error dan editor tetap responsif; catat hasilnya di changelog

## Workflow follow-up

- Archive change `app-updater` setelah review selesai.
- Verifikasi hasil arsip dan spec durable yang dihasilkan.
