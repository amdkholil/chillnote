# Security Policy

## Versi yang Didukung

| Versi | Didukung |
|---|---|
| 0.1.x | ✅ |
| < 0.1 | ❌ |

## Melaporkan Kerentanan

Jangan buka issue publik untuk kerentanan. Kirim laporan ke:

**amdkholil@gmail.com**

Sertakan:

- versi ChillNote / sistem operasi,
- langkah reproduksi atau proof-of-concept,
- dampak yang perkirakan,
- saran perbaikan (opsional).

Konfirmasi penerimaan dikirim dalam **3 hari kerja**. Perbaikan untuk kerentanan
kritis diprioritaskan; kami akan menginformasikan perkiraan waktu rilis bila perlu.

## Model Keamanan

ChillNote adalah aplikasi **local-first**:

- Tidak ada akun, server, atau telemetri. Penggunaan normal (menulis catatan) tidak
  memerlukan jaringan.
- Satu-satunya koneksi keluar opsional adalah pengecekan versi ke
  `https://api.github.com/repos/amdkholil/chillnote/releases/latest`. Pengecekan
  aktif secara default saat startup dan dapat dimatikan sepenuhnya di Pengaturan →
  Pembaruan. Permintaan hanya berisi GET tanpa data catatan, pengaturan, atau identitas.
- Catatan dan gambar disimpan di SQLite lokal
  (`~/.local/share/chillnote/chillnote.db`, bisa dioverride via `CHILLNOTE_DB`).
- Tidak ada enkripsi at-rest. Siapa pun yang memiliki akses filesystem pengguna
  dapat membaca database. Gunakan enkripsi disk/volume bila data sensitif.
- File export JSON/ZIP bersifat **plaintext** dan memuat gambar sebagai base64 —
  perlakukan seperti dokumen rahasia saat dibagikan.
- Wiki-link dan tautan eksternal hanya membuka aplikasi/URL yang sesuai skema aman
  (`http`, `https`, `mailto`); skema `javascript:`/`file:` ditolak.
- Gambar dari clipboard atau file diproses lokal oleh decoder `image`; tidak ada
  unggahan ke layanan eksternal.

## Ruang Lingkup

Laporan yang termasuk:

- kerusakan memori / panic yang bisa dipicu dari konten catatan atau gambar,
- traversals path saat export/import,
- eksekusi perintah atau URL berbahaya dari tautan,
- kebocoran data ke pihak ketiga.

Di luar ruang lingkup: kerentanan pada dependensi sistem operasi, serangan fisik,
atau akses lokal yang sudah memiliki hak pengguna yang sama.

## Praktik Pengembangan

- `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, dan `cargo test`
  dijalankan sebelum rilis.
- Paket rilis dibangun melalui GitHub Actions dan dipublikasikan sebagai artifact
  GitHub Release.
