# Inventaris tema dan paket ikon ARCHYT

Inventaris ini dicatat sebelum perubahan kode untuk Bagian C. Nilai dan daftar diambil dari `crates/core/src/settings.rs`, UI halaman Tampilan di `crates/app/src/settings_win.rs`, dan pemetaan ikon di `crates/platform/src/iconpack.rs`.

## Data tampilan yang tersedia

| Pengaturan/data | Rentang atau pilihan sekarang | Aman dibagikan sebagai tema? | Keputusan |
| --- | --- | --- | --- |
| Mode warna aplikasi (`theme`) | `auto`, `light`, `dark` | Ya | Sertakan. |
| Aksen (`accent`) | Delapan warna bawaan; `255` mengikuti warna sistem | Ya, sebagian | Sertakan hanya indeks 0–7 agar hasil konsisten lintas perangkat. |
| Material Deck dan Visor | `blur`, `glass`, `black` | Ya | Sertakan masing-masing. |
| Tingkat blur dan transparansi | Bilangan 0–100 | Ya | Sertakan dan validasi rentang. |
| Radius Deck dan Visor | Bilangan 0–100 | Ya | Sertakan dan validasi rentang. |
| Material dan gaya Rail | Material on/off dan `light`/`dark` | Ya | Sertakan `menubar_material` dan `menubar_style`. Abaikan flag `menubar_glass` lama yang dinormalisasi untuk kompatibilitas. |
| Refraksi dan pelat ikon Deck | Boolean | Ya | Sertakan `refraction` dan `dock_plates`. |
| Gaya ikon dan tint | `default`, `dark`, `clear`, `tinted`; tint 0–4 | Ya | Sertakan gaya, tint, dan varian `auto`/`light`/`dark` (0–2). |
| Gaya widget | `Original`/`Crystal` (0–1) | Ya | Sertakan. |
| Font | Tidak ada preferensi font di Settings; renderer memilih font bawaan yang dipatok | Tidak | Tidak menambahkan font eksternal atau font tertanam. |
| Skala UI | 100%, 125%, 150% saat ini; parser lama membatasi 75–200 | Tidak | Tetap preferensi aksesibilitas/perangkat lokal. |
| Logo Rail, paket ikon kustom, monitor, layout, hot corner, perilaku fitur | File/perangkat atau fungsi tertentu | Tidak untuk tema | Tidak dimasukkan ke data tema. Paket ikon mendapat format dan alur terpisah. |
| Kode, skrip, URL, atau path file | Bukan bagian dari model tema | Tidak | Format tema menolak kunci tersebut; tidak ada path aset eksternal. |

`settings.cfg` tetap menjadi sumber nilai aktif. Tema hanya mengubah kunci tampilan pada allowlist; toggle fitur, jaringan, clipboard, startup, posisi, skala UI, dan pilihan perangkat tidak ikut berubah. Reset tema mengembalikan hanya kunci allowlist ke nilai bawaan aplikasi.

## Inventaris paket ikon

Paket saat ini dibaca dari `%APPDATA%\\ARCHYT\\iconpack`. Loader hanya memakai nama yang dikenali melalui seluruh alias internal (Finder, Calculator, TextEdit, Activity Monitor, Terminal, System Settings, Screenshot, Maps, Music, Calendar, Mail, Photos, Weather, News, dan lainnya); ikon aplikasi pihak ketiga tidak diganti. Format Bagian C membatasi nama ke daftar internal yang sama, menyimpan byte PNG di dalam bundle, membatasi setiap ikon 256 KiB, total input ke batas bundle 8 MiB, dimensi sumber 1–512 pada tiap sisi, serta menolak symlink, nama berkas, dan format selain PNG.

Pemeriksaan WIC memeriksa signature PNG, membaca dimensi frame sumber, membatasi tiap sisi hingga 512 piksel, dan mendekode gambar sebelum menyimpan berkas. Tidak ada dependensi gambar baru.

## Batasan dan keputusan

- Tema tanpa font dan aset arbitrer mencegah bundle memasukkan file yang dapat dieksekusi atau mengubah jalur aset aplikasi.
- Bundle teks Bagian B memerlukan representasi teks untuk byte PNG. Paket ikon akan memakai potongan hex bernama yang dibatasi panjang parser; kapasitas byte gambar efektif lebih rendah dari batas file `.archyt` 8 MiB.
- Pratinjau tema memperlihatkan jumlah perubahan dan nilai mode/aksen/material/blur/transparansi sebelum konfirmasi. Pratinjau paket ikon menampilkan nama serta dimensi; semua file tetap didekode oleh WIC sebelum konfirmasi dan pemasangan. UI belum menampilkan thumbnail ikon.
- Tema dan paket ikon lokal; tidak ada unduh atau koneksi jaringan.
