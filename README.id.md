# Traffic Monitor: pemantau kecepatan internet di taskbar Windows

Traffic Monitor adalah aplikasi gratis dan open source untuk melihat kecepatan internet di Windows. Upload dan download tampil langsung di taskbar, di samping jam, lengkap dengan riwayat pemakaian data. Satu file exe kecil, tanpa instalasi, dibuat dengan Rust dan Win32.

**[Download](https://github.com/muhakbarcom/traffic-monitor/releases/latest/download/traffic-monitor.exe)** · [Halaman web](https://muhakbarcom.github.io/traffic-monitor/id/) · [English](README.md)

![Jendela riwayat Traffic Monitor berisi pemakaian data harian: upload, download, dan total](docs/id/history.png)

## Fitur

- Kecepatan upload dan download di taskbar Windows, atau di jendela melayang.
- Riwayat pemakaian data harian, bulanan, dan tahunan.
- Pemakaian CPU dan RAM.
- Pemakaian dan suhu GPU NVIDIA, tanpa hak admin.
- Trafik semua adaptor fisik sekaligus, atau satu yang dipilih: Ethernet, Wi-Fi, atau VPN.
- Portabel: satu exe sekitar 350 KB yang menyimpan datanya di foldernya sendiri.
- Bahasa Indonesia dan Inggris, mengikuti bahasa tampilan Windows. Di Windows berbahasa lain, yang tampil bahasa Inggris.

Terinspirasi dari [TrafficMonitor](https://github.com/zhongyang219/TrafficMonitor) (C++), ditulis ulang dari nol.

Dites di Windows 10 64-bit dengan taskbar mendatar. Kode untuk Windows 11 ada, tapi belum dites.

## Pasang

Taruh `traffic-monitor.exe` di folder tersendiri, lalu jalankan. Riwayat dan pilihan disimpan di folder `data` di sebelah file itu.

## Cara pakai

- Sorot angkanya: trafik hari ini, CPU, dan RAM.
- Klik dua kali, atau klik ikon tray: riwayat harian, bulanan, dan tahunan.
- Klik kanan angkanya atau ikon tray: semua pilihan.
  - **Adaptor jaringan**: Otomatis menjumlahkan semua adaptor fisik. Trafik VPN dan mesin virtual sudah lewat adaptor fisik, jadi tidak dihitung dua kali.
  - **Tampil di taskbar** atau **sebagai jendela melayang**: yang melayang bisa digeser, dan sembunyi saat ada aplikasi layar penuh. Pakai ini kalau taskbar disembunyikan atau berdiri di sisi layar.
  - **Tampilkan CPU dan RAM**.
  - **Tampilkan GPU NVIDIA dan suhunya**: hanya muncul kalau driver NVIDIA terpasang, dan membaca kartu pertama. Di laptop, GPU-nya tidak bisa tidur selama ini nyala.
  - **Ambil riwayat dari TrafficMonitor**: menyalin riwayat aplikasi aslinya. Kalau satu hari ada di keduanya, angka terbesar yang dipakai, jadi aman diulang. Data aslinya tidak diubah.
  - **Nyala bareng Windows**: mati sejak awal. Kalau exe dipindah, nyalakan lagi dari tempat barunya.

Bisa jalan bareng TrafficMonitor asli, hanya ada sedikit ruang kosong di antaranya.

## Belum ada

Suhu CPU (butuh driver kernel dan hak admin), GPU selain NVIDIA, disk, skin, plugin, dan peringatan batas trafik.

## Build

Butuh [Rust](https://rustup.rs) dengan toolchain MSVC.

```
cargo test
cargo test -- --ignored   # butuh TrafficMonitor asli dan kartu NVIDIA di PC ini
cargo build --release
```

Hasilnya `target/release/traffic-monitor.exe`. Salin ke folder lain sebelum dipakai harian: `cargo clean` ikut menghapus folder `data` di sana.

## Rilis

Naikkan `version` di `Cargo.toml`, jalankan `cargo build` supaya `Cargo.lock` ikut, commit, lalu push tag dengan versi yang sama, misalnya `v0.1.0`. GitHub Actions menjalankan test, membuat exe, dan menerbitkannya. Halaman web diambil dari folder `docs` di branch `main`.

## Isi kode

Di `src`: `main.rs` aplikasi, tray, dan menu, `view.rs` jendela angka, `taskbar.rs` tempat di taskbar, `net.rs` penghitung trafik, `history.rs` riwayat, `history_window.rs` jendela riwayat, `gpu.rs` GPU, `system.rs` CPU, RAM, dan tema, `settings.rs` pilihan, `startup.rs` nyala bareng Windows, `units.rs` satuan, `lang.rs` bahasa.
