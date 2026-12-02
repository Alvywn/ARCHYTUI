# Panduan rilis ARCHYT

## Membuat kunci penandatangan

1. Jalankan `powershell -NoProfile -File installer\new-release-key.ps1` satu kali pada akun rilis. Skrip membuat kunci P-256 di `%LOCALAPPDATA%\ARCHYT\release-signing\private-key.xml`, menolak menimpa berkas yang ada, dan hanya mencetak koordinat publik. Untuk rotasi, pilih nama file baru di direktori yang sama.
2. Simpan cadangan kunci privat pada penyimpanan rahasia terenkripsi yang aksesnya dibatasi. Jangan menyalinnya ke repo, artefak build, log CI, atau output percakapan. Pola `*private-key.xml` dan ekstensi kunci umum diabaikan Git.
3. Untuk penandatanganan, set variabel `ARCHYT_UPDATE_SIGNING_KEY` ke path privat lalu jalankan `installer\build-installer.ps1 -Version <versi>`. Skrip membuat `dist\SHA256SUMS.txt` dan `dist\SHA256SUMS.txt.sig` dalam format ECDSA P-256/SHA-256 (signature IEEE P1363).
4. Unggah setup, ZIP portable, `SHA256SUMS.txt`, dan `SHA256SUMS.txt.sig` ke aset rilis dengan tag stabil yang sama. Nama setup harus persis `ARCHYT-Setup-<versi>.exe`.

Jika variabel kunci tidak tersedia, setup dan ZIP tetap dibuat, tetapi skrip menghapus signature lama dan memberi peringatan. Aplikasi menolak instalasi otomatis untuk rilis tersebut dan tetap menyediakan halaman rilis.

## Widget cuaca dan persyaratan distribusi

Widget cuaca ARCHYT memakai Free API Open-Meteo tanpa API key, secara opt-in dan hanya ketika widget terlihat. API gratis tersebut dibatasi untuk penggunaan nonkomersial, serta data forecast memakai lisensi CC BY 4.0 dan memerlukan atribusi di aplikasi. Jangan mendistribusikan build beriklan atau komersial dengan Free API; tinjau [syarat Open-Meteo](https://open-meteo.com/en/terms) dan lisensi API berbayar sebelum mengubah model distribusi. Tidak ada secret cuaca yang perlu dimasukkan ke pipeline rilis.

## Lirik: sumber dan sinkronisasi kata

Bagian E menambahkan parsing enhanced LRC dan sorotan per kata/perkiraan tanpa menambahkan API atau host jaringan. Sumber lokal pilihan hanya membaca `.lrc` yang ukurannya paling banyak 1 MiB dan menyimpan path pilihannya di `%APPDATA%\ARCHYT\lyrics_folder.txt`; direktori dipilih dengan dialog folder Windows. Folder dan toggle sumber lokal tidak dibagikan dalam bundle setelan. Penyedia lirik online kedua tidak ditambahkan karena syarat lisensi tampilan yang dapat diverifikasi belum jelas. Jika integrasi online baru dipertimbangkan, lakukan tinjauan API, terms, privasi, dan kewajiban atribusi terlebih dahulu, lalu dokumentasikan host/data baru pada README Privacy.

## Rotasi kunci

Kunci publik rilis ditanam pada `crates/platform/src/update.rs`. Untuk rotasi, buat kunci baru dengan path baru, tinjau dan commit koordinat publik dari output generator, build dan uji aplikasi yang memakai kunci baru, lalu gunakan pasangan privat baru untuk semua rilis berikutnya. Aplikasi lama tidak menerima signature kunci baru; rilis pertama setelah rotasi perlu diumumkan melalui halaman rilis dan pengguna memperbarui secara manual sebelum unduhan otomatis berikutnya. Jangan menghapus cadangan privat lama sampai semua pengguna yang masih didukung sudah pindah.
