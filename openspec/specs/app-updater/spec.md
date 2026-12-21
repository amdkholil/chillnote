# app-updater Specification

## Purpose

Memberi aplikasi cara mengetahui keberadaan rilis baru tanpa mengunduh atau mengganti pemasangan, sehingga pengguna bisa memutuskan sendiri kapan memperbarui ChillNote.

## Requirements

### Requirement: Pemeriksaan versi rilis terbaru

Aplikasi SHALL membandingkan versi yang berjalan dengan rilis stabil terbaru yang dipublikasikan di repositori GitHub proyek. Pemeriksaan SHALL dijalankan saat startup bila diaktifkan, dan SHALL dapat dipicu ulang secara manual oleh pengguna. Versi lokal SHALL berasal dari metadata paket aplikasi.

#### Scenario: Startup dengan pengecekan aktif

- **GIVEN** pengguna mengaktifkan pengecekan versi dan perangkat terhubung ke internet
- **WHEN** aplikasi selesai dibuka
- **THEN** aplikasi melakukan satu permintaan ke endpoint rilis GitHub dan menyimpan hasilnya untuk sesi tersebut

#### Scenario: Pengecekan manual

- **GIVEN** pengguna berada di halaman Pengaturan
- **WHEN** pengguna menekan tombol periksa pembaruan
- **THEN** aplikasi melakukan pengecekan baru dan menampilkan status hasil terakhir

### Requirement: Penentuan versi lebih baru

Aplikasi SHALL menganggap rilis baru tersedia hanya bila nomor versi rilis tersebut lebih tinggi secara numerik per komponen (major, minor, patch) dibanding versi lokal. Rilis pratinjau atau tag bukan rilis stabil SHALL diabaikan.

#### Scenario: Rilis stabil lebih baru

- **GIVEN** versi lokal `0.1.0` dan rilis stabil terbaru `0.2.0`
- **WHEN** hasil pengecekan diterima
- **THEN** aplikasi menandai pembaruan tersedia dengan versi `0.2.0`

#### Scenario: Versi lokal sama atau lebih baru

- **GIVEN** versi lokal `0.2.0` dan rilis stabil terbaru `0.1.0`
- **WHEN** hasil pengecekan diterima
- **THEN** aplikasi tidak menampilkan notifikasi pembaruan

### Requirement: Notifikasi non-invasif

Aplikasi SHALL menampilkan notifikasi yang tidak memblokir input ketika versi baru tersedia, memuat nomor versi terbaru, dan menyediakan aksi untuk membuka halaman rilis di browser default. Notifikasi SHALL dapat ditutup oleh pengguna.

#### Scenario: Versi baru ditemukan

- **GIVEN** pengecekan menemukan rilis lebih baru
- **WHEN** notifikasi ditampilkan
- **THEN** pengguna melihat versi terbaru dan tombol yang membuka halaman rilis di browser

#### Scenario: Pengguna menutup notifikasi

- **GIVEN** notifikasi pembaruan sedang tampil
- **WHEN** pengguna memilih untuk menutupnya
- **THEN** notifikasi hilang dan editor tetap dapat dipakai tanpa hambatan

### Requirement: Penanganan kegagalan jaringan

Aplikasi SHALL memperlakukan ketiadaan koneksi, timeout, dan respons API yang tidak valid sebagai kondisi normal. Kegagalan SHALL tidak menampilkan dialog error, tidak mengubah data catatan, dan tidak mengganggu pengetikan.

#### Scenario: Perangkat offline

- **GIVEN** perangkat tidak memiliki koneksi internet
- **WHEN** pengecekan versi dijalankan
- **THEN** aplikasi tetap berfungsi normal dan tidak menampilkan error modal

#### Scenario: Respons API rusak

- **GIVEN** endpoint rilis mengembalikan data yang bukan daftar rilis valid
- **WHEN** aplikasi memproses respons tersebut
- **THEN** pengecekan dianggap gagal, tidak ada notifikasi pembaruan, dan status terakhir ditandai gagal

### Requirement: Preferensi pengguna

Aplikasi SHALL mengizinkan pengguna mengaktifkan atau menonaktifkan pengecekan otomatis, serta SHALL menyimpan preferensi tersebut bersama waktu pengecekan terakhir dan versi terakhir yang diberitahukan.

#### Scenario: Menonaktifkan pengecekan otomatis

- **GIVEN** pengecekan otomatis sedang aktif
- **WHEN** pengguna menonaktifkannya di Pengaturan
- **THEN** startup berikutnya tidak melakukan pengecekan otomatis, sementara pengecekan manual tetap tersedia

#### Scenario: Versi yang sama tidak diberitahukan ulang

- **GIVEN** versi `0.2.0` sudah pernah diberitahukan
- **WHEN** pengecekan berikutnya masih menemukan versi `0.2.0`
- **THEN** aplikasi tidak menampilkan notifikasi lagi

### Requirement: Pengecekan tidak memblokir antarmuka

Aplikasi SHALL menjalankan permintaan jaringan di luar thread antarmuka dan SHALL membatalkan atau mengabaikan hasil bila aplikasi ditutup atau pengguna berpindah mode sebelum hasil tiba.

#### Scenario: Pengecekan berlangsung saat pengguna mengetik

- **GIVEN** pengecekan sedang berjalan
- **WHEN** pengguna mengetik di editor
- **THEN** antarmuka tetap responsif dan hasil tidak menyisipkan teks ke catatan

#### Scenario: Aplikasi ditutup sebelum hasil tiba

- **GIVEN** permintaan pengecekan masih berjalan
- **WHEN** aplikasi ditutup
- **THEN** proses keluar tidak menunggu permintaan dan tidak menghasilkan error

### Requirement: Batasan privasi jaringan

Aplikasi SHALL hanya melakukan koneksi keluar ke endpoint publik repositori proyek untuk pengecekan versi. Aplikasi SHALL tidak mengirim isi catatan, pengaturan, atau data identitas pengguna.

#### Scenario: Permintaan pengecekan dibuat

- **GIVEN** pengecekan versi dijalankan
- **WHEN** permintaan dikirim
- **THEN** satu-satunya data keluar adalah permintaan ke endpoint rilis publik tanpa muatan data pengguna
