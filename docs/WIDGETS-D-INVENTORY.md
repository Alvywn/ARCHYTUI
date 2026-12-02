# Studi kelayakan Bagian D — Widget tambahan

Worktree bersih pada awal Bagian D. Implementasi mengikuti katalog `nacre_core::widgets::Kind`, file layout `widgets.txt`, galeri, dan timer kontrol widget yang sudah ada. Pengguna mengaktifkan widget dengan menambahkannya dan menonaktifkan dengan menghapusnya; format `widgets.txt` yang ada dipertahankan.

## Urutan dan keputusan

| Widget | Sumber | Keputusan |
| --- | --- | --- |
| Pemantau jaringan | Counter interface Windows `GetIfTable2` | Layak. Jumlahkan counter interface yang sedang up, hitung delta dengan saturating arithmetic, simpan sampel ringkas untuk sparkline, dan hanya ambil sampel ketika window widget terlihat. Tidak membaca per-proses atau mengirim data ke jaringan. |
| Catatan tempel | `%APPDATA%\\ARCHYT\\notes.txt` | Layak. Teks lokal dibatasi 64 KiB; validasi UTF-8/karakter kontrol; penulisan temp + rename; pengeditan memakai kontrol edit multiline Windows. Teks disimpan sebagai teks biasa. |
| Kalender bulanan dengan acara | `%APPDATA%\\ARCHYT\\events.txt` | Layak sebagai acara lokal. Kalender bulanan memakai perhitungan murni yang sudah ada di `core`; acara sederhana ditambah/hapus manual. Integrasi kalender sistem tidak dipilih: repo tidak memiliki manifest paket aplikasi dan akses kalender sistem dapat membutuhkan identitas/capability paket tambahan, sedangkan mode instalasi saat ini adalah aplikasi desktop biasa. |
| Cuaca | Open-Meteo Forecast API | Layak bersyarat opt-in. API gratis mendukung penggunaan nonkomersial, dengan batas 10.000 panggilan/hari, atribusi CC BY 4.0, dan hak memblokir penyalahgunaan. Permintaan hanya mengirim koordinat, satuan, parameter forecast, serta IP jaringan normal; tidak mengirim kota, nama pengguna, atau identifier aplikasi. Gunakan HTTPS, cache lokal 30 menit, batas body dan timeout. Koordinat dimasukkan manual; tidak ada GPS/geocoding. Jika tujuan distribusi menjadi komersial/beriklan, endpoint gratis ini tidak sesuai dan cuaca perlu dinonaktifkan atau memakai lisensi API berbayar. |

Sumber persyaratan Open-Meteo: [Terms](https://open-meteo.com/en/terms), [Forecast API docs](https://open-meteo.com/en/docs), dan [Pricing](https://open-meteo.com/en/pricing). Tidak diperlukan dependency crate baru. Kalender sistem tidak diakses, sehingga tidak menambah capability atau izin platform.

## Batas lintas widget

- Widget memakai skala DPI tunggal yang telah ada; ukuran dan gambar mengikuti `Mgr::dpi`. Tidak ada perhitungan DPI khusus monitor baru.
- Timer kontrol sudah berjalan tiap detik. Sampel jaringan/cuaca hanya dilakukan ketika widget terkait terlihat dan sesuai throttle; tidak dibuat service/thread latar baru.
- Widget lama dan baris lama `widgets.txt` tetap didukung. Entri kind baru ditambahkan sebagai nama baru yang aman diparse.
- Cuaca default mati (`weather_enabled=false`) dan tidak aktif dalam safe mode. Atribusi sumber cuaca ditampilkan di UI widget.
