# ChillNote

Aplikasi catatan lokal (offline) dengan **Rust + egui/eframe**: catatan rich-text live-preview, daily note berbasis kalender, gambar inline yang bisa di-resize, pencarian penuh, tag, wiki-link, tampilan semua tugas, serta export/import SQLite.

Dokumentasi tambahan: [CHANGELOG.md](CHANGELOG.md) · [SECURITY.md](SECURITY.md) · [OpenSpec](openspec/)

## Fitur

- **Catatan**: daftar judul di kiri (lebar bisa digeser), editor di kanan; buat (`Ctrl+N`), edit judul, sematkan (pin), urutkan (diperbarui/dibuat/judul), **arsipkan / keluarkan dari arsip**, hapus ke sampah dan pulihkan. Catatan terarsip disembunyikan dari daftar aktif, pencarian, tag, dan tugas, serta bisa dilihat lewat tombol **Arsip** di sidebar Catatan.
- **Editor rich-text** (WYSIWYG Markdown live-preview): heading H1/H2, **tebal**, *miring*, <u>garis bawah</u>, ~~coret~~, `kode inline`, blok kode, kutipan, daftar butir/nomor/tugas, tautan, garis pemisah. Penanda Markdown disembunyikan pada baris tidak aktif dan muncul kembali saat kursor berada di baris tersebut (kecuali prefix tugas yang selalu menjadi checkbox interaktif).
- **Checklist interaktif**: klik kotak centang untuk toggle langsung, tanpa mengedit sintaks.
- **Gambar inline**: tiga cara memasukkan gambar — `Ctrl+V` dari clipboard, tombol **Tempel Gambar** di toolbar editor, atau **drag-and-drop file gambar** (PNG/JPEG/WebP/GIF/BMP) ke jendela aplikasi. Gambar otomatis dikompresi agar muat **512x512** (rasio tetap, tanpa memperbesar gambar kecil), opaque → JPEG kualitas 82, transparan → PNG; disimpan sebagai attachment. Kegagalan clipboard/drag ditampilkan sebagai notifikasi, bukan gagal diam-diam. Di editor, klik gambar lalu seret sudut untuk resize (rasio terkunci, tahan `Shift` untuk bebas, minimum 32 px, maksimum lebar kolom). Hapus gambar dengan tombol **×** di tengah atas gambar yang dipilih, atau tekan `Delete`/`Backspace` saat kursor tepat di samping gambar (token dihapus utuh, bukan karakter per karakter). Resize **non-destruktif**: hanya ukuran tampil yang berubah, byte gambar tersimpan tidak di-encode ulang.
- **Catatan harian**: kalender satu bulan (mulai Senin), tombol bulan sebelumnya/berikutnya dan "Hari ini", penanda titik pada tanggal berisi catatan, template harian (`{{date}}`), dan pemindahan tugas belum selesai dari catatan harian sebelumnya ke hari ini (sekali per hari).
- **Pencarian global** (`Ctrl+K`): FTS5 judul + isi, prefix kata, cuplikan, navigasi panah, `Enter` membuka, `Esc` menutup.
- **Tag & tautan**: `#tag` untuk filter daftar catatan; `[[Judul]]` membuka catatan (atau menawarkan membuat baru); panel "Ditautkan dari" untuk backlink.
- **Semua Tugas**: kumpulan checklist dari seluruh catatan aktif, toggle langsung, opsi tampilkan yang selesai.
- **Sampah**: restore, hapus permanen dengan konfirmasi, kosongkan sampah; attachment yatim dibersihkan.
- **Export/Import**: JSON berversi dengan gambar base64 (mode Gabung / Ganti semua), serta export ZIP Markdown + folder `attachments/`.
- **Pengaturan**: tema Gelap/Terang, ukuran huruf editor 12–24 pt, **bahasa Indonesia/Inggris**, template harian, referensi pintasan keyboard, ingat ukuran/posisi jendela, dan pengaturan pengecekan versi (otomatis/manual).
- **Pembaruan**: saat startup aplikasi mengecek rilis stabil terbaru melalui GitHub API; bila ada versi baru, badge ringan muncul di header dengan tombol membuka halaman rilis. Tidak ada unduhan/self-update otomatis. Pengecekan bisa dimatikan di Pengaturan → Pembaruan.
- **Sticky note**: pasang satu catatan sebagai jendela kecil tanpa dekorasi yang selalu di atas jendela lain (`Sticky` di kartu catatan). Posisi, ukuran, isi, dan ID catatan tersimpan di SQLite; entri autostart `~/.config/autostart/chillnote.desktop` dibuat otomatis agar sticky muncul kembali setelah restart aplikasi maupun login ulang. Bisa dimatikan di Pengaturan.
- **Penyimpanan**: SQLite (WAL) di direktori data aplikasi; autosave debounce 500 ms + flush saat pindah catatan/mode atau menutup jendela.

## Kebutuhan

- Rust stable **≥ 1.95** (proyek diuji dengan 1.100.1). Toolchain dipin lewat `rust-toolchain.toml`.
- Linux: pustaka X11/Wayland, fontconfig, dan driver GPU/webgl untuk eframe/egui (lihat dokumentasi eframe).

## Build & Jalankan

```bash
cargo build
cargo run
```

Versi rilis:

```bash
cargo run --release
```

Lokasi database default (Linux): `~/.local/share/chillnote/chillnote.db`.
Bisa dioverride dengan variabel lingkungan:

```bash
CHILLNOTE_DB=/tmp/chillnote-test.db cargo run
```

## Tes & Pemeriksaan

```bash
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
```

Cakupan tes: unit (parser Markdown, perintah editor, pipeline gambar/EXIF, kalender, pencarian, rollover, export/import), integrasi SQLite + worker export/import, state aplikasi, dan UI headless dengan `egui_kittest` (navigasi, pencarian, kalender, tugas, sampah, pengaturan, checkbox & inline image resize).

## Pintasan Keyboard

| Pintasan | Aksi |
|---|---|
| `Ctrl+N` | Catatan baru |
| `Ctrl+K` | Buka/tutup pencarian |
| `Ctrl+1` / `Ctrl+2` | Mode Catatan / Harian |
| `Ctrl+S` | Simpan sekarang |
| `Ctrl+B` / `I` / `U` / `E` | Tebal / miring / garis bawah / kode inline |
| `Ctrl+Shift+X` | Coret |
| `Ctrl+Z` / `Ctrl+Shift+Z` / `Ctrl+Y` | Undo / redo |
| `Enter` | Lanjutkan daftar/tugas/kutipan atau baris baru |
| `Tab` / `Shift+Tab` | Indentasi / outdentasi baris |
| `Ctrl+V` | Tempel gambar (jika clipboard berisi gambar) atau teks |
| Tombol **Tempel Gambar** | Alternatif `Ctrl+V` bila fokus editor tidak aktif |
| Drag file gambar ke jendela | Fallback paling andal bila clipboard tidak terbaca |
| `Delete` / `Backspace` (gambar terpilih) | Hapus gambar |
| `Esc` | Tutup pencarian/dialog |

## Format Bundle Export (JSON, versi 1)

```json
{
  "format": "chillnote-export",
  "version": 1,
  "exported_at": "2026-12-17T10:00:00+00:00",
  "notes": [
    {
      "id": "uuid",
      "kind": "note",
      "daily_date": null,
      "title": "Judul",
      "title_manual": true,
      "content": "Isi Markdown dengan ![gambar](attachment:uuid?w=320&h=240)",
      "pinned": false,
      "pinned_at": null,
      "created_at": 1790000000,
      "updated_at": 1790000000
    }
  ],
  "attachments": [
    {
      "id": "uuid",
      "mime": "image/jpeg",
      "width": 320,
      "height": 240,
      "sha256": "…",
      "byte_size": 12345,
      "data_base64": "…"
    }
  ]
}
```

- Export hanya menyertakan catatan aktif (bukan sampah) dan attachment yang direferensikan.
- Import **Gabung**: catatan baru selalu mendapat ID baru (tidak menimpa data lama); catatan harian dengan tanggal yang sudah ada isinya digabung; attachment dengan checksum sama dipakai ulang.
- Import **Ganti semua**: menghapus catatan/sampah/attachment lalu memuat isi bundle dalam satu transaksi (gagal = rollback); pengaturan tidak berubah.
- Gambar di database disimpan sebagai BLOB (`attachments`); base64 hanya dipakai di bundle export/import sesuai kebutuhan portabilitas.

## GitHub Actions / Rilis

Remote: `git@github.com:amdkholil/chillnote.git`

Workflow `.github/workflows/release.yml`:

- **Push ke `main` / `workflow_dispatch`**: build `.deb` (Ubuntu), `.dmg` (macOS), dan installer Windows (NSIS), lalu upload sebagai artifact.
- **Push tag `v*`** (mis. `git tag v0.3.0 && git push origin v0.3.0`): build ketiganya lalu publish ke **GitHub Release** dengan file instalernya.

Cara rilis:

```bash
git tag v0.3.0
git push origin main
git push origin v0.3.0
```

Build macOS juga bisa dijalankan lokal di mesin macOS:

```bash
./scripts/build_macos.sh   # menghasilkan target/macos/ChillNote.dmg
```

## Paket Debian (.deb)

Build paket `.deb` (butuh `dpkg-deb`, `fakeroot`, `strip`, `gzip` — semuanya ada di sistem Debian/Ubuntu):

```bash
./scripts/build_deb.sh
```

Hasil: `target/debian/chillnote_0.3.0_amd64.deb`. Paket memasang:

- `/usr/bin/chillnote`
- `/usr/share/applications/chillnote.desktop` (launcher dengan `Exec=chillnote`, `Icon=chillnote`)
- `/usr/share/icons/hicolor/256x256/apps/chillnote.png`
- man page dan changelog di `/usr/share/doc/chillnote`

Install/remove:

```bash
sudo dpkg -i target/debian/chillnote_0.3.0_amd64.deb
sudo apt install -f          # bila ada dependensi yang belum terpenuhi
sudo apt remove chillnote
```

Dependensi package hanya `libc6` dan `libgcc-s1` (backend X11/Wayland dimuat saat runtime). `lintian` melaporkan paket ini bersih.

## Paket Windows (NSIS)

Build paket Windows (butuh `makensis`, tersedia via `choco install nsis`):

```powershell
cargo build --release
makensis scripts/chillnote.iss
```

Hasil: `target/windows/ChillNote-0.3.0-Setup.exe`. Paket memasang `chillnote.exe`
ke `%LOCALAPPDATA%\ChillNote` dan membuat shortcut di desktop. Workflow
`.github/workflows/release.yml` sudah memasukkan job Windows dan file `.exe`
ke GitHub Release.

## Icon & Logo

Aset brand dibuat secara deterministik dari `assets/generate_brand.py` (Pillow, supersampling 4x):

- `assets/icon.png` (256×256) — ikon jendela, taskbar, dan launcher.
- `assets/logo-dark.png` / `assets/logo-light.png` — wordmark lengkap (tersedia bila diperlukan, misalnya splash screen). Header aplikasi hanya memakai mark saja, tanpa tulisan.

Semua PNG di-embed ke binary lewat `include_bytes!` (`src/brand.rs`), jadi aplikasi tetap portable. Untuk regenerate:

```bash
python3 assets/generate_brand.py
```

File `chillnote.desktop` menyediakan entri launcher Linux. Install dengan:

```bash
cp chillnote.desktop ~/.local/share/applications/
```

(Path `Exec=` dan `Icon=` di file tersebut bersifat absolut mengarah ke repositori ini; sesuaikan bila folder dipindah.)

## Bahasa

Aplikasi mendukung **Indonesia** (default) dan **English**. Pilih di
**Pengaturan → Bahasa**. Seluruh teks UI, nama hari/bulan, tooltip, notifikasi,
dan pesan dialog mengikuti pilihan ini dan tersimpan di pengaturan lokal.

## Struktur Kode

```text
src/
  main.rs            bootstrap eframe, ikon jendela, ukuran/posisi awal
  app.rs             AppState, aksi/navigasi, autosave, worker, sidebar, jendela
  views.rs           seluruh tampilan egui (tema Swiss-modern, tenang)
  brand.rs           aset icon/logo yang di-embed + texture handle
  i18n.rs            bahasa Indonesia/Inggris + semua string UI
  theme.rs           palet Gelap/Terang + format teks editor
  domain/            model, kalender, parser Markdown + ekstraksi derived data
  editor/            state editor, commands, layouter live-preview, overlay
  storage/           SQLite repository/migrasi, pipeline gambar, export/import
tests/               storage_integration, app_state, ui_kittest, dll.
assets/              generator + PNG icon & wordmark
scripts/             build_deb.sh, build_macos.sh
.github/workflows/   release.yml (build & publish installer)
openspec/            proposal, design, tasks, spec delta
```

## Keamanan & Privasi

ChillNote berjalan lokal: tanpa akun, server, atau telemetri. Satu-satunya koneksi
keluar adalah pengecekan versi opsional ke GitHub Releases API (bisa dimatikan di
Pengaturan → Pembaruan). Database dan export tidak dienkripsi — gunakan enkripsi disk
bila menyimpan data sensitif. Detail pelaporan kerentanan ada di
[SECURITY.md](SECURITY.md).

## Backlog (di luar V1)

- Quick-capture global hotkey + tray + single-instance.
- Riwayat versi catatan.
- Auto-backup terjadwal ke folder lokal.
