# A2: studi kelayakan dan inventaris

Tanggal: 2026-12-02

## Kondisi sebelum perubahan

- A1 menyediakan cek rilis stabil opt-in pada `api.github.com`; kartu pembaruan hanya membuka halaman browser.
- `nacre-platform::update` memakai `HttpClient::new()` dengan redirect otomatis, sehingga tidak memenuhi persyaratan A2 untuk validasi setiap tujuan redirect.
- API GitHub memberi nama aset, URL unduh, dan ukuran aset. Unduhan perlu menerima URL aset GitHub Releases dan URL CDN setelah memvalidasi setiap host.
- `installer/build-installer.ps1` membuat setup dan ZIP, tetapi belum membuat daftar hash atau signature.
- Loop pesan utama melakukan `release_all("exit")` sebelum `TerminateProcess`; ini adalah titik untuk membuka installer setelah shutdown normal.
- `ARCHYT.iss` memasang ke `%LOCALAPPDATA%\Programs\ARCHYT` dan entri uninstall Inno Setup tersedia per pengguna.
- Pengujian baca-saja `GET Range: bytes=0-0` terhadap aset publik GitHub mengamati redirect `github.com` ke `release-assets.githubusercontent.com`. Dokumentasi GitHub juga menyebut `objects.githubusercontent.com` untuk aset rilis.
- `Alvywn/ARCHYTUI` belum menerbitkan rilis `latest` saat inventaris dijalankan (API mengembalikan 404). Karena itu uji penuh terhadap aset repo ini menunggu rilis; unit test dan jalur gagal-aman tetap bisa diverifikasi.

## Pilihan signature

ECDSA P-256 + SHA-256 melalui Windows CNG dipilih. Aplikasi hanya mendukung Windows, fitur `Win32_Security_Cryptography` sudah aktif pada crate platform, API CNG didokumentasikan Microsoft, dan pilihan ini tidak menambah dependency. Kunci publik ditanam di binary; kunci privat disimpan terpisah dari repo. Signature menggunakan format IEEE P1363 (`r || s`, 64 byte) yang cocok untuk `BCryptVerifySignature`.

Ed25519 via crate baru tidak dipilih: ia menambah dependency dan implementasi/primitive kriptografi kedua di aplikasi Windows ini tanpa keuntungan operasional yang berarti untuk kebutuhan ini.

## Batas keamanan yang diterapkan

- HTTPS saja; host tepat `github.com`, `release-assets.githubusercontent.com`, atau `objects.githubusercontent.com`; redirect manual dibatasi maksimum lima lompatan.
- Installer dibatasi 100 MiB; manifest/signature dibatasi; nama aset harus persis sesuai versi.
- Signature SHA256SUMS dan hash installer keduanya wajib benar sebelum installer dapat dijalankan.
- Portable ZIP hanya diarahkan ke halaman rilis. Setup berjalan dengan UI normal setelah konfirmasi dan shutdown normal ARCHYT.
- Pembatalan atau kegagalan menghapus file parsial dan menampilkan opsi membuka halaman rilis.
