# Changelog

Semua perubahan penting dicatat di file ini. Format mengikuti
[Keep a Changelog](https://keepachangelog.com/id/1.1.0/) dan proyek memakai
[Semantic Versioning](https://semver.org/lang/id/).

## [Unreleased]

### Fixed

- Tombol **New** tidak lagi menampilkan ikon `+` ganda (ikon dan teks "+ Baru").
- Tombol **close** pada sticky note dan badge update kini hanya menampilkan ikon `×`
  tanpa teks `×` duplikat.
- Sticky note tidak lagi otomatis aktif kembali setelah dimatikan lalu aplikasi
  di-restart; `sticky_note_id` kini benar-benar dihapus dari database saat dinonaktifkan.
- Aplikasi tidak lagi crash dengan `WaylandError(Connection(NoCompositor))` saat
  compositor Wayland tidak tersedia; otomatis fallback ke backend X11 (bila `DISPLAY` di-set).

## [0.3.0] - 2026-12-28

### Added

- **Sticky note**: satu catatan bisa dipasang sebagai jendela kecil always-on-top tanpa
  dekorasi, tetap tampil setelah restart aplikasi dan login ulang lewat autostart
  (`~/.config/autostart/chillnote.desktop`). Posisi/ukuran/isi tersimpan di SQLite,
  dengan toggle autostart di Pengaturan.
- **Paket Windows**: job Windows di workflow rilis membangun binary dan
  mengubahnya menjadi installer NSIS (`ChillNote-<version>-Setup.exe`) via
  `scripts/chillnote.iss`; file `.exe` ikut dipublikasikan di GitHub Release.

## [0.2.1] - 2026-12-23

### Added

- Mekanisme **Arsip** di tab Notes: arsipkan/keluarkan catatan, tampilan Arsip dengan jumlah,
  dan pemisahan dari Sampah. Catatan terarsip tidak muncul di daftar aktif, pencarian, tag,
  maupun Semua Tugas, tetapi tetap ikut export/import.

### Fixed

- Nomor pada numbered list (dan bullet) kini tetap terlihat di baris tidak aktif, bukan hanya saat kursor berada di baris tersebut.

## [0.2.0] - 2026-12-21

### Added

- Dukungan bahasa Indonesia dan English; pengaturan Bahasa di halaman Pengaturan.
- Ikon app bar vektor ringan (tanpa texture) menggantikan wordmark di header.
- Ikon prosedural 16×16 pada tombol utama (tab, cari, pengaturan, baru, pin, hapus, kalender, ekspor/impor, konfirmasi, pembaruan).

### Changed

- Header/app bar lebih ringkas: tinggi 52 → 42 px, tab dan tombol pencarian lebih kecil.
- Pengecekan versi rilis terbaru via GitHub Releases API (startup + manual), badge
  pembaruan di header, kartu Pengaturan → Pembaruan, dan preferensi opt-out.
- Modul `src/updater.rs` untuk parsing tag versi dan interpretasi payload rilis.
- `SECURITY.md` dan `README.md` diperbarui untuk menjelaskan satu koneksi keluar
  opsional ke endpoint rilis publik.

### Verified

- Pengecekan manual dengan koneksi gagal (proxy invalid) tidak memunculkan dialog
  error; editor tetap responsif dan tidak ada panic pada binary rilis.

## [0.1.0] - 2026-12-18

Rilis awal ChillNote.

### Added

- Aplikasi desktop Rust + egui/eframe dengan dua mode utama: **Catatan** dan **Harian**.
- Editor rich-text live-preview: heading, tebal/miring/garis bawah/coret, kode inline &
  blok kode, kutipan, daftar butir/nomor/tugas, tautan, garis pemisah, undo/redo.
- Checklist interaktif: klik checkbox untuk toggle, tanpa menyunting sintaks Markdown.
- Gambar inline: paste dari clipboard, tombol toolbar, atau drag-and-drop file;
  kompresi otomatis ke maks 512×512, deduplikasi `sha256`, resize non-destruktif,
  penghapusan lewat tombol `×` atau `Delete`/`Backspace`.
- Catatan harian: kalender bulanan, navigasi bulan, penanda tanggal, template, dan
  rollover tugas belum selesai sekali per hari.
- Pencarian full-text (FTS5), tag `#tag`, wiki-link `[[Judul]]`, backlink, dan tampilan
  "Semua Tugas".
- Sampah dengan restore/hapus permanen, pengaturan tema & font, autosave SQLite (WAL).
- Export/import JSON berversi (gabung / ganti semua) dan export ZIP Markdown + lampiran.
- Aset brand (`assets/icon.png`, wordmark), ikon jendela, dan launcher `.desktop`.
- Paket Debian (`scripts/build_deb.sh`) dan bundle macOS `.dmg` (`scripts/build_macos.sh`).
- GitHub Actions `.github/workflows/release.yml` untuk build artifact dan rilis tag `v*`.

### Fixed

- Sidebar tidak lagi "snap back" saat pembatas digeser; lebar disimpan persis per sesi.
- Tanggal di bawah kalender tidak terpotong; kartu kalender kini punya margin kanan.
- Warna gambar tidak rusak saat di-paste (konversi RGBA → RGB diperbaiki).
- Gambar bisa dihapus: fokus editor dipulihkan setelah klik overlay, tombol `×` ditambahkan,
  dan `Backspace`/`Delete` di tepi token menghapus seluruh token.
- Backspace pada konten kaya tidak lagi memicu panic akibat byte range basi di layouter.
- Checkbox checklist disejajarkan ke glyph teks, diberi hover state, dan tugas selesai
  otomatis ditandai coret.

### Documentation

- `README.md`, `CHANGELOG.md`, `SECURITY.md`, OpenSpec change `chillnote-mvp`.

[0.3.0]: https://github.com/amdkholil/chillnote/releases/tag/v0.3.0
[0.2.1]: https://github.com/amdkholil/chillnote/releases/tag/v0.2.1
[0.2.0]: https://github.com/amdkholil/chillnote/releases/tag/v0.2.0
[0.1.0]: https://github.com/amdkholil/chillnote/releases/tag/v0.1.0
