# Laporan Diagnosis Steam Tidak Menampilkan Jendela saat ARCHYT Berjalan

**Tanggal:** 3 Desember 2026  
**Jenis:** Pemeriksaan kode, tanpa perubahan perilaku

## Gejala

Steam dapat menampilkan jendelanya ketika ARCHYT tidak digunakan. Saat ARCHYT berjalan, Steam terlihat aktif di latar belakang melalui panel **Ikon Tersembunyi**, tetapi jendela utamanya tidak muncul. Perbedaan ini mengarah pada kemungkinan interaksi antara panel tray ARCHYT dan Steam.

## Temuan dari kode

Panel **Ikon Tersembunyi** adalah menu tray ARCHYT. Ketika pengguna memilih sebuah ikon, handler di `crates/app/src/traymenu.rs` memanggil `tray::open_or_focus(&a)` ([traymenu.rs](../crates/app/src/traymenu.rs#L434)).

Fungsi `open_or_focus` di `crates/platform/src/tray.rs` melakukan hal berikut ([tray.rs](../crates/platform/src/tray.rs#L215)):

1. Mencari jendela aplikasi yang terdaftar dalam daftar jendela ARCHYT.
2. Jika menemukan jendela dengan path executable yang cocok, mencoba mengaktifkannya.
3. Jika tidak menemukan jendela, menjalankan executable aplikasi lagi.

Dalam kondisi Steam masih berjalan di latar belakang atau jendelanya tidak masuk daftar jendela yang ditemukan ARCHYT, alur ini dapat menjalankan `steam.exe` tanpa meminta ikon tray Steam yang sudah ada untuk memulihkan jendela utamanya. Ini merupakan penjelasan yang masuk akal untuk gejala yang dilaporkan.

## Kesimpulan sementara

Dugaan utama adalah handler generik ikon tray ARCHYT tidak memulihkan jendela Steam yang sedang tersembunyi, lalu memilih menjalankan executable Steam. Temuan ini cocok dengan perbedaan perilaku Steam saat ARCHYT tidak berjalan.

Diagnosis ini **belum membuktikan penyebab secara langsung**. Pemeriksaan ini hanya membaca alur kode; tidak ada pengujian interaktif di Windows yang memastikan langkah mana yang dilakukan Steam pada mesin pengguna.

## Pemeriksaan lanjutan yang disarankan

Untuk memastikan alurnya, amati apakah memilih Steam dari panel **Ikon Tersembunyi** ARCHYT membuat proses Steam tambahan atau hanya mempertahankan proses yang ada. Bandingkan dengan membuka Steam melalui ikon tray Steam Windows saat ARCHYT tidak berjalan. Catat apakah jendela Steam muncul pada masing-masing kondisi.

Jika perbaikan diminta, titik yang relevan untuk ditinjau adalah `tray::open_or_focus` dan cara memulihkan jendela aplikasi yang sudah aktif di latar belakang. Perubahan belum dibuat dalam laporan ini.

## Berkas yang diubah

- Ditambahkan `docs/DIAGNOSIS-STEAM-ARCHYT.md`.
- Kode aplikasi tidak diubah.
- Build dan tes tidak dijalankan karena pekerjaan ini hanya menyusun laporan diagnosis.
