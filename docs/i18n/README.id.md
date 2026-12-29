<div align="center">

[简体中文](../../README.md) · [繁體中文](README.zh-TW.md) · [English](README.en.md) · [日本語](README.ja.md) · [한국어](README.ko.md) · [Deutsch](README.de.md) · [Español](README.es.md) · [Français](README.fr.md) · [Italiano](README.it.md) · [Português (Brasil)](README.pt-BR.md) · [Polski](README.pl.md) · [Русский](README.ru.md) · [Українська](README.uk.md) · [Türkçe](README.tr.md) · [Tiếng Việt](README.vi.md) · **Bahasa Indonesia** · [ไทย](README.th.md) · [हिन्दी](README.hi.md) · [বাংলা](README.bn.md) · [العربية](README.ar.md)

<img src="../../crates/app/assets/klio.svg" width="112" alt="">

# Klio

**Memahami log peristiwa Windows**

Layar biru, komputer yang mati mendadak, dan program yang crash dalam satu linimasa, lengkap dengan penjelasan sederhana tentang apa yang terjadi.

[![Pemeriksaan otomatis](https://img.shields.io/github/actions/workflow/status/matsuokajuri/klio/check.yml?branch=main&label=checks)](https://github.com/matsuokajuri/klio/actions/workflows/check.yml)
![Windows 10 dan 11](https://img.shields.io/badge/Windows-10%20%7C%2011-0078D4)
[![Lisensi MIT](https://img.shields.io/badge/license-MIT-3DA639)](../../LICENSE)

[Unduh](#download) · [Cara memakai](#usage) · [Dump layar biru](#dumps) · [Untuk agen AI](#agents) · [Ikut berkontribusi](../../CONTRIBUTING.md)

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../images/en/main-dark.png">
  <img src="../images/en/main-light.png" alt="Jendela utama Klio: linimasa enam jenis masalah di bagian atas, daftar masalah di sebelah kiri, dan di sebelah kanan penjelasan satu kejadian layar biru beserta driver yang kemungkinan besar menyebabkannya">
</picture>

<sub>Tangkapan layar ini menampilkan antarmuka bahasa Inggris. Program, driver, dan perusahaan di dalamnya hanya rekaan.</sub>

</div>

## Apa yang bisa dilakukan Klio

- **Menunjukkan apa yang terjadi dan kapan**: enam jenis masalah tampil di satu linimasa, jadi Anda langsung melihat apa lagi yang bermasalah di sekitar waktu layar biru.
- **Menunjukkan apa yang berubah sebelumnya**: pembaruan, driver, dan program yang diinstal juga ada di linimasa, dan penjelasan suatu masalah mencantumkan apa saja yang diinstal dalam tiga hari sebelumnya. Klio hanya mengatakan mana yang lebih dulu, bukan bahwa itulah penyebabnya.
- **Menjelaskan penyebabnya**: setiap masalah disertai penjelasan tentang apa yang terjadi, kemungkinan penyebab, bukti dalam log, dan langkah berikutnya. Jika log tidak membuktikan apa-apa, Klio tidak menarik kesimpulan.
- **Menganalisis dump layar biru**: Klio mencari file dump yang sesuai, menunjukkan driver yang dicurigai, dan menyebutkan seberapa yakin dugaannya.
- **Memberi tahu apa yang bisa diabaikan**: banyak “kesalahan” sebenarnya tidak berbahaya. Untuk yang dikenalinya, Klio menjelaskan apakah boleh diabaikan.
- **Bisa dipakai agen AI**: melalui MCP, agen dapat membaca diagnosis yang sama beserta entri aslinya.
- **Tersedia dalam 20 bahasa**: tampilan dan diagnosis sudah diterjemahkan, dan secara bawaan mengikuti bahasa tampilan Windows.

Klio masih berupa prototipe. Klio hanya membaca log peristiwa dan dump layar biru, tidak pernah mengubah atau menghapus entri, dan tidak pernah terhubung ke internet.

## <a id="download"></a>Unduh

Ambil `klio-v<versi>-windows-x64.zip` dari [Releases](https://github.com/matsuokajuri/klio/releases), ekstrak, lalu jalankan `klio.exe`. Tidak perlu diinstal. Klio berjalan di Windows 10 dan 11 versi 64-bit.

Program ini tidak memiliki tanda tangan digital, jadi saat pertama kali dijalankan, Windows mungkin menampilkan pesan SmartScreen “Windows melindungi PC Anda” (Windows protected your PC). Pastikan file berasal dari halaman di atas, lalu pilih “Info selengkapnya” (More info) > “Tetap jalankan” (Run anyway). Jika Kontrol Aplikasi Pintar (Smart App Control) di Windows 11 aktif, program tanpa tanda tangan bisa saja diblokir sepenuhnya, dan satu-satunya cara adalah [mengompilasi Klio sendiri](../../CONTRIBUTING.md#编译和运行) (panduannya berbahasa Tionghoa).

Untuk memastikan file terunduh dengan utuh, hitung SHA-256-nya, lalu cocokkan dengan file `.sha256` di halaman yang sama:

```powershell
Get-FileHash klio-v0.3.0-windows-x64.zip
```

## <a id="usage"></a>Cara memakai

Dari atas ke bawah, susunan jendela mengikuti urutan melacak sebuah masalah:

1. **Bilah atas** menentukan apa yang Anda lihat: log PC ini atau file `.evtx`, kata pencarian, dan rentang waktu. Ikon roda gigi di sebelah kanan membuka pengaturan.
2. **Linimasa** menampilkan enam jenis masalah dalam baris-baris dengan sumbu waktu yang sama, jadi terlihat apa saja yang bermasalah pada saat yang sama.
   - Seret pada satu rentang atau gulir untuk memperbesar, dan pakai Shift + gulir untuk bergeser ke kiri dan kanan.
   - Animasi mengikuti sakelar “Efek animasi” (Animation effects) di Windows (Pengaturan > Aksesibilitas > Efek visual). Anda juga bisa mematikannya khusus untuk Klio lewat pengaturan Klio.
   - Klik sebuah tanda untuk membuka masalah itu, atau klik nama baris untuk melihat jenis masalah itu saja.
   - Area berarsir adalah waktu yang tidak terjangkau log, bukan berarti saat itu tidak ada masalah. Batang merah adalah jeda antara komputer berhenti dan dinyalakan lagi.
   - Baris paling bawah adalah perubahan sistem: pembaruan, driver, dan program yang diinstal, serta program yang dihapus. Klik namanya untuk melihat semuanya di sebelah kiri. Program yang tidak memakai paket MSI biasanya tidak meninggalkan catatan di log, jadi daftarnya mungkin tidak lengkap.
3. **Daftar di sebelah kiri** menampilkan “Masalah” atau “Semua entri”. Keduanya memakai pilihan yang sama, jadi Anda bisa bolak-balik untuk membandingkan.
4. **Panel baca** menjelaskan apa yang terjadi, kemungkinan penyebab, dan buktinya, diikuti entri asli sebelum dan sesudahnya. Klik sebuah entri untuk langsung membaca pesan asli dari sistem di tempat itu juga.

Log PC ini diperbarui otomatis saat ada entri baru.

Saat Anda memilih entri yang dikenali Klio di “Semua entri”, Klio menjelaskan artinya dan apakah entri itu bisa diabaikan:

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../images/en/records-dark.png">
  <img src="../images/en/records-light.png" alt="Halaman semua entri: sebuah peringatan DistributedCOM dipilih, sisi kanan menjelaskan bahwa peringatan ini biasanya bisa diabaikan, diikuti entri sebelum dan sesudahnya serta pesan asli dari sistem">
</picture>

## <a id="dumps"></a>Dump layar biru

Saat Anda memilih satu kejadian layar biru, Klio mencari file dump yang waktunya cocok, memeriksa instruksi yang gagal berada di driver mana, lalu menyebutkan seberapa yakin dugaannya:

- Jika instruksinya ada di dalam sebuah driver, atau sistem langsung menyebut driver itu, Klio mengatakan “kemungkinan besar”.
- Jika driver itu hanya terlihat di stack thread yang gagal, Klio mengatakan “mungkin, tetapi belum pasti”.
- Jika kodenya berasal dari laporan perangkat keras oleh prosesor atau motherboard, Klio tidak menyalahkan driver mana pun.
- Jika yang ada hanya komponen Windows sendiri, Klio mengatakan bahwa tidak terlihat driver mana penyebabnya.

Kadang folder tempat dump disimpan hanya bisa dilihat oleh administrator. Dalam hal ini, Anda bisa memilih “Baca sebagai admin”. Setelah Anda menyetujuinya di Windows, sebuah proses Klio lain yang bersifat sementara membaca satu file itu dan menyerahkan isinya. Jendela Klio sendiri tidak pernah mendapat hak administrator.

Anda juga bisa membuka file `.dmp` kiriman orang lain. Klio hanya menganalisis dump kecil 64-bit (jenis yang ada di `C:\Windows\Minidump`). Untuk dump yang lebih besar, Klio hanya menampilkan kode dan parameternya.

## <a id="agents"></a>Untuk agen AI

`klio.exe --mcp` menyediakan antarmuka MCP melalui input dan output standar, dan seluruhnya hanya bisa membaca. Di halaman pengaturan ada konfigurasi siap salin, kira-kira seperti ini:

```json
{
  "mcpServers": {
    "klio": { "command": "D:\\Tools\\klio.exe", "args": ["--mcp"] }
  }
}
```

| Alat | Yang diberikan |
| --- | --- |
| `get_overview` | Waktu saat ini, sejauh mana log tersedia, jumlah masalah per jenis, serta masalah yang paling sering dan yang terbaru |
| `list_incidents` | Daftar masalah menurut jenis, teks, dan waktu |
| `get_incident` | Penjelasan lengkap satu masalah: penyebab, saran, bukti, analisis dump, dan pesan asli dari sistem |
| `list_changes` | Pembaruan, driver, dan program yang diinstal, serta program yang dihapus |
| `search_records` | Entri asli yang cocok dengan pencarian |
| `get_record` | Teks asli satu entri, beserta entri sebelum dan sesudahnya |

Isi log diserahkan ke program yang memintanya. Jika program itu memakai model di cloud, isinya juga akan dikirim ke cloud. Jika Anda tidak menginginkannya, pilih “Jangan izinkan” di pengaturan; perubahan ini langsung berlaku.

## Bahasa

Klio mengikuti bahasa tampilan Windows. Anda juga bisa memilih salah satu bahasa di bawah ini di pengaturan, dan tampilan langsung berganti. Jika bahasa Windows Anda tidak ada dalam daftar, Klio memakai bahasa Inggris.

简体中文 · 繁體中文 · English · 日本語 · 한국어 · Deutsch · Español · Français · Italiano · Português (Brasil) · Polski · Русский · Українська · Türkçe · Tiếng Việt · Bahasa Indonesia · ไทย · हिन्दी · বাংলা · العربية

Diagnosis, analisis dump, laporan yang disalin, dan keluaran MCP semuanya memakai bahasa yang sama. Dalam bahasa Arab, seluruh tampilan dicerminkan.

Teks aslinya berbahasa Tionghoa Sederhana. Bahasa lain, termasuk halaman ini, diterjemahkan oleh AI dan belum diperiksa oleh penutur asli. Jika ada yang keliru, silakan [perbaiki terjemahannya](../../CONTRIBUTING.md#翻译).

## Pintasan keyboard

| Tombol | Fungsi |
| --- | --- |
| Ctrl+F | Cari |
| ↑, ↓ | Memindahkan pilihan, juga saat sedang mencari |
| Ctrl+1, Ctrl+2 | Masalah, Semua entri |
| Ctrl+O | Membuka log `.evtx` atau dump `.dmp`. Anda juga bisa menyeret file ke jendela |
| Ctrl+C | Menyalin seluruh diagnosis masalah yang dipilih, atau teks asli entri yang dipilih |
| Esc | Keluar dari pengaturan, atau membatalkan pencarian, pilihan, kategori, dan zoom satu per satu |
| F5 | Membaca ulang |
| Ctrl+, | Pengaturan |

## Batasan yang diketahui

- Di PC ini, Klio membaca log Sistem dan Aplikasi. Dari dua log yang lebih kecil, `Setup` dan `Kernel-PnP/Configuration`, Klio hanya mengambil pembaruan dan driver yang diinstal. Log Keamanan memerlukan hak administrator dan tidak dibaca.
- Pencarian mencakup parameter yang disertakan pada peristiwa, bukan teks keterangan dari sistem.
- Nama pembuat driver diambil dari file bernama sama di PC ini, jadi bisa saja kosong saat Anda menganalisis dump dari komputer lain.
- Pesan asli dari sistem memakai bahasa tampilan Windows. Saat Anda membuka file dari komputer lain, keterangannya bisa tidak ada jika program terkait tidak terinstal di PC ini.
- Windows menimpa entri terlama, jadi seberapa jauh Anda bisa melihat ke belakang bergantung pada batas ukuran log. Halaman pengaturan menampilkan batas saat ini dan cara menaikkannya.

## Ikut berkontribusi

Cara mengompilasi Klio, susunan kodenya, dan langkah-langkah merilis versi baru dijelaskan di [CONTRIBUTING.md](../../CONTRIBUTING.md) (dalam bahasa Tionghoa).

## Lisensi

[MIT](../../LICENSE). Komponen pihak ketiga memiliki lisensi masing-masing, yang tercantum di dalam file unduhan (`THIRD-PARTY-LICENSES.html`).
