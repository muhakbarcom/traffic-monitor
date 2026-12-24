# Traffic Monitor

Internet speed in the Windows taskbar, with traffic history per day. One small exe, no installation. Made with Rust and Win32.

**[Download](https://github.com/muhakbarcom/traffic-monitor/releases/latest/download/traffic-monitor.exe)** · [Website](https://muhakbarcom.github.io/traffic-monitor/) · [Bahasa Indonesia](README.id.md)

![History window with sample data](docs/history.png)

Inspired by [TrafficMonitor](https://github.com/zhongyang219/TrafficMonitor) (C++), rewritten from scratch.

Tested on 64-bit Windows 10 with a horizontal taskbar. There is code for Windows 11, but it is untested. The app itself is in Indonesian for now; see [Menu](#menu) for what each item means.

## Install

Put `traffic-monitor.exe` in its own folder and run it. History and options are saved in a `data` folder next to it. The file is not signed, so Windows may show a SmartScreen warning: choose **More info**, then **Run anyway**.

## Use

- Hover over the numbers: today's traffic, CPU, and RAM.
- Double-click them, or click the tray icon: history by day, month, and year.
- Right-click the numbers or the tray icon: the menu.

## Menu

| In the app | Meaning |
| --- | --- |
| **Riwayat trafik** | Traffic history. |
| **Adaptor jaringan** | Network adapter. *Otomatis* adds up all physical adapters. VPN and virtual machine traffic already passes through those, so it is not counted twice. |
| **Tampil di taskbar** | Show in the taskbar. |
| **Tampil sebagai jendela melayang** | Show as a floating window. You can drag it, and it hides while an app is full screen. Use this if the taskbar is hidden or stands on the side of the screen. |
| **Tampilkan CPU dan RAM** | Show CPU and RAM. |
| **Tampilkan GPU NVIDIA dan suhunya** | Show NVIDIA GPU usage and temperature (*Suhu*). Only there if the NVIDIA driver is installed, and reads the first card. On a laptop, the GPU cannot sleep while this is on. |
| **Ambil riwayat dari TrafficMonitor** | Import history from the original TrafficMonitor, if it is there. Where both have a day the larger numbers win, so repeating it is safe. The original data is not changed. |
| **Nyala bareng Windows** | Start with Windows. Off by default. If you move the exe, turn it on again from the new place. |
| **Task Manager** | Open Task Manager. |
| **Tutup Traffic Monitor** | Close the app. |

It can run next to the original TrafficMonitor, with a small empty space between them.

## Not included

CPU temperature (takes a kernel driver and admin rights), GPUs other than NVIDIA, disks, skins, plugins, and traffic limit alerts.

## Build

Needs [Rust](https://rustup.rs) with the MSVC toolchain.

```
cargo test
cargo test -- --ignored   # needs the original TrafficMonitor and an NVIDIA card on this PC
cargo build --release
```

The result is `target/release/traffic-monitor.exe`. Copy it to another folder before daily use: `cargo clean` also deletes the `data` folder there.

## Release

Raise `version` in `Cargo.toml`, run `cargo build` so `Cargo.lock` follows, commit, then push a tag with the same version, such as `v0.1.0`. GitHub Actions runs the tests, builds the exe, and publishes it. The website comes from the `docs` folder on `main`.

## Code

In `src`: `main.rs` app, tray, and menu, `view.rs` the numbers, `taskbar.rs` the place in the taskbar, `net.rs` traffic counter, `history.rs` history, `history_window.rs` history window, `gpu.rs` GPU, `system.rs` CPU, RAM, and theme, `settings.rs` options, `startup.rs` starting with Windows, `units.rs` units.
