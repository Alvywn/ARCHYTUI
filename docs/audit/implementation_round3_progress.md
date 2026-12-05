# Laporan Progres Perbaikan Audit Ronde 3

Tanggal: 2026-12-05  
Branch: `main`  
Status kerja: dua commit lokal, belum di-push.

## Ringkasan

| Item | Status | Commit | Catatan |
|---|---|---|---|
| BH-17 — kompleksitas parser LRC | Fixed | `6a5c4e1` | Pemindaian timestamp satu arah, batas baris 4 KiB, tes pola rusak dan UTF-8. |
| BH-19 — pembacaan bundle tanpa batas | Partial | `0325832` | Batas baca bersama dipakai pada impor settings, tema, dan paket ikon. Audit pola baca lain dan verifikasi lengkap belum selesai. |
| BH-18 — Snap dari Quick Search | Belum dikerjakan | — | — |
| H1 — pemeriksaan ulang installer sebelum launch | Belum dikerjakan | — | — |
| H2 — batas dimensi WIC dan aritmetika checked | Belum dikerjakan | — | — |
| H3 — pemulihan saat panic | Belum dikerjakan | — | Belum diverifikasi ulang pada rangkaian ini. |
| H4 — margin batas ZIP32 | Belum dikerjakan | — | — |

## BH-17 — Parser LRC

`strip_word_stamps` kini memajukan cursor melewati setiap rentang sekali, termasuk ketika tag rusak, sehingga tidak mencari ulang dari setiap `<`. Parser biasa membatasi panjang baris yang diproses menjadi 4 KiB dan mempertahankan batas input 1 MiB serta batas jumlah baris yang ada.

Tes baru mencakup 1 MiB karakter `<`, pasangan `<>`, tag bertumpuk/rusak, teks kosong, dan karakter UTF-8 di sekitar timestamp. Tes terarah terakhir lulus. `cargo check --workspace`, `cargo test --workspace`, `cargo clippy --workspace --all-targets`, dan `cargo build --release` juga selesai pada rangkaian verifikasi sebelumnya; Clippy menampilkan peringatan yang telah ada. Build tersebut dilakukan sebelum koreksi encoding satu baris tes; setelah koreksi, tes terarah dijalankan lagi.

Parser tetap dipanggil sinkron pada jalur UI. Pemindahan ke worker tidak dilakukan karena membutuhkan perubahan alur state/asinkron yang lebih luas.

## BH-19 — Impor Bundle

Helper `bundle_io::read_limited` membaca paling banyak `MAX_BUNDLE_BYTES + 1` byte, menolak jika melewati batas, dan dipakai oleh impor setelan serta jalur impor tema/paket ikon. Tes helper memeriksa input kosong, ukuran tepat di batas, dan satu byte di atas batas.

`cargo check --workspace` lulus setelah perubahan helper. Tes terarah helper dan tes workspace lengkap, Clippy, serta release build belum seluruhnya diverifikasi setelah commit BH-19. Pengujian file tidak ada dan file terkunci belum ditambahkan. Pembacaan penuh lain belum diaudit lengkap, sehingga syarat “tidak ada jalur impor tak terbatas” belum dapat diklaim selesai.

## BH-18 dan H1–H4

Belum dikerjakan. Tidak ada klaim bahwa Snap, keamanan peluncuran installer, dekode WIC, pemulihan panic, atau batas ZIP32 sudah diperbaiki atau diuji pada Windows nyata.

## Daftar pembacaan penuh yang terlihat saat penelusuran BH-19

Daftar ini hasil pencarian awal, bukan audit final atas seluruh file:

- `crates/app/src/settings_bundle.rs`: impor bundle (sudah dialihkan ke helper terbatas).
- `crates/app/src/appearance_bundle.rs`: impor bundle (sudah dialihkan); pembacaan file PNG ikon masih memiliki pembatasan tersendiri.
- `crates/platform/src/lyrics.rs`: `read_to_string` untuk file cache LRCLIB; batas/validasi sebelum baca perlu diperiksa.
- `crates/app/src/widgets.rs`: pembacaan `notes.txt`, `events.txt`, dan daftar widget; perlu cek batas serta asal file.
- `crates/app/src/spotlight.rs`: pembacaan konfigurasi quick keys dan beberapa file data konfigurasi; perlu cek batas serta asal file.
- `crates/app/src/widget_editor.rs`: pembacaan catatan; perlu cek jalur batas sebelum alokasi.
- `crates/app/src/recovery.rs`: pembacaan PID melalui teks dan pembacaan tail log sudah memakai batas untuk log.
- `crates/platform/src/update.rs` dan `crates/app/src/updates.rs`: pembacaan file update/manifest; perlu cek ukuran dan asal file per jalur.

## Hasil pemeriksaan

- `cargo check --workspace`: lulus pada perubahan BH-19.
- Tes terarah parser LRC: lulus setelah koreksi teks UTF-8.
- Tes terarah pembaca bundle: lulus pada rangkaian verifikasi BH-19.
- `cargo test --workspace`, `cargo clippy --workspace --all-targets`, dan `cargo build --release`: belum dijalankan ulang setelah perubahan BH-19.
- `cargo audit`: belum dijalankan dalam rangkaian ini.
- Tes manual Windows: belum dilakukan.

## Keputusan

- Helper bersama diletakkan di `crates/app/src/bundle_io.rs` agar hanya file bundle yang memakai batas bundle 8 MiB.
- Parser LRC tetap sinkron; risiko implementasi pindah ke worker lebih besar daripada perubahan linear dan batas baris ini.
- Dua commit lokal belum dipush dan belum termasuk seluruh ruang lingkup permintaan.
