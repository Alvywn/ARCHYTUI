# Laporan Build Setup ARCHYT

**Tanggal:** 3 Desember 2026  
**Versi:** 0.4.1  
**Commit sumber:** `248b6e248b6144f6074bc6a30a1347aa5ea68666` (`chore(smart): add smart-mode diagnostics`)

## Hasil

Build setup berhasil. Skrip `installer\build-installer.ps1 -Version 0.4.1` membangun aplikasi release, lulus pemeriksaan privasi binary, lalu mengompilasi installer dengan Inno Setup 6.7.3.

## Artefak

| File | Ukuran | SHA-256 |
|---|---:|---|
| `dist\ARCHYT-Setup-0.4.1.exe` | 3,682,171 byte | `60a9aa7a68829fa9acb1fb032561a8bd6feb3d4b307f0142455fc1a5111b389e` |
| `dist\ARCHYT-0.4.1-win-x64.zip` | 2,271,497 byte | `aaed2ac4e40cce6e779742898cc52dd6d4bd9d968e15fec1e8bab1eef452d3db` |

Manifest SHA-256 untuk kedua artefak tersedia di `dist\SHA256SUMS.txt` (180 byte).

## Pemeriksaan

- Build release selesai dengan kode keluar 0.
- Pemeriksaan privasi binary lulus: tidak ditemukan path lokal atau nama pengguna di dalam binary.
- Inno Setup berhasil mengompilasi `ARCHYT-Setup-0.4.1.exe`.
- Status Git setelah build bersih; artefak di folder `dist` tidak membuat perubahan sumber yang belum di-commit.
- Installer tidak dijalankan untuk uji pemasangan interaktif.

## Catatan tanda tangan

`ARCHYT_UPDATE_SIGNING_KEY` tidak tersedia saat build. Karena itu, skrip tidak membuat `SHA256SUMS.txt.sig` dan mengeluarkan peringatan bahwa klien update tidak akan memasang otomatis rilis yang manifest-nya belum ditandatangani. Setup tetap berhasil dibuat untuk distribusi manual.

## Peringatan build

Compiler menampilkan warning lama dari workspace, termasuk unused import/field dan variabel yang tidak perlu mutable. Warning tersebut tidak menghentikan build.
