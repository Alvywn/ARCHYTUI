# Bagian E - Inventaris lirik

## Kondisi awal

- Parser `crates/core/src/notch/lyrics.rs` membaca timestamp LRC per baris dan saat ini menghapus tag `<mm:ss.xx>` dari teks tampilan. Struktur hasil hanya menyimpan waktu dan teks baris.
- Worker `crates/platform/src/lyrics.rs` mencari file berdasarkan nama `Artis - Judul.lrc` atau `Judul.lrc` pada `%APPDATA%\\ARCHYT\\lyrics`, sebelum memakai cache/jaringan LRCLIB. Saat ini pembacaan tidak membatasi ukuran file.
- Settings telah menyediakan toggle pencarian LRCLIB, sementara tombol folder hanya membuka direktori bawaan. `IFileOpenDialog` dengan opsi `FOS_PICKFOLDERS` sudah tersedia di `nacre-platform::pick`.
- Renderer lirik memusatkan tampilan pada baris aktif dan menyimpan perilaku sorotan per baris. Perubahan akan mempertahankan jalur ini sebagai default.

## Keputusan implementasi

1. Tambah parser enhanced LRC murni di `nacre-core`; parse ketat menolak tag waktu rusak dan urutan waktu mundur. Parser LRC lama tetap menjadi jalur default yang kompatibel.
2. Tambah pilihan sorotan `Per baris` (default), `Per kata`, dan `Perkiraan`. Perkiraan membagi interval baris ke kata-kata secara proporsional terhadap jumlah karakter. Pilihan berada di Settings dan stringnya tersedia dalam bahasa Indonesia dan Inggris.
3. Tambah sumber folder `.lrc` lokal opsional, tidak ada permintaan jaringan untuk fitur ini. Folder hanya dipilih lewat `IFileOpenDialog` (`FOS_PICKFOLDERS`), disimpan sebagai pilihan lokal terpisah yang tidak ikut bundle/ekspor, dan nama file dicocokkan dari metadata trek. Berkas dibatasi ukurannya dan harus berkas biasa.
4. Tidak menambahkan API lirik online. Dokumentasi resmi LRCLIB menetapkan identifikasi klien dan rate limit yang dapat berubah; materi publik yang ditemukan juga belum menjelaskan hak tampilan komersial lirik. Musixmatch menyediakan dokumen API dan terms tetapi integrasinya memerlukan API key dan syarat atribusi/lisensi yang perlu persetujuan tersendiri. Menambah host baru tidak memenuhi kebutuhan default aman dan nonkomersial ARCHYT. Tidak ada scraping.

## Sumber

- [Dokumentasi resmi LRCLIB API](https://lrclib.net/docs.txt): HTTPS, identifikasi client, rate limits, endpoint, dan format respons. Tidak menetapkan lisensi hak cipta lirik yang disediakan.
- [Musixmatch API terms](https://about.musixmatch.com/apiterms) dan [API docs](https://developer.musixmatch.com/documentation): persyaratan API/licensing dan integrasi; tidak dipakai pada Bagian E.

## Batas

- Tidak ada sumber online kedua.
- File `.lrc` tetap data lokal milik/pilihan pengguna; aplikasi tidak menyertakan lirik dalam repo dan tidak menyalin file sumber ke cache.
- Verifikasi otomatis tidak menggantikan pemeriksaan klik UI, pembacaan folder yang dipilih, atau playback nyata di Windows.
