# Traffic Monitor: network speed monitor for the Windows taskbar

Traffic Monitor is a free, open source internet speed meter for Windows. It shows live upload and download speed in the taskbar, next to the clock, and keeps a history of how much data you use. One small portable exe, no installation, made with Rust and Win32.

**[Download](https://github.com/muhakbarcom/traffic-monitor/releases/latest/download/traffic-monitor.exe)** · [Website](https://muhakbarcom.github.io/traffic-monitor/) · [Bahasa Indonesia](README.id.md)

![Traffic Monitor history window with daily upload, download, and total data usage](docs/history.png)

## Features

- Live upload and download speed in the Windows taskbar, or in a floating window.
- Data usage history by day, month, and year.
- CPU and RAM usage.
- NVIDIA GPU usage and temperature, without admin rights.
- Bandwidth of all physical network adapters together, or of one you pick: Ethernet, Wi-Fi, or VPN.
- Portable: a single exe of about 350 KB that keeps its data in its own folder.
- English and Indonesian, following the display language of Windows. Every other language gets English.

Tested on 64-bit Windows 10 with a horizontal taskbar. There is code for Windows 11, but it is untested.

## Download and install

[Download `traffic-monitor.exe`](https://github.com/muhakbarcom/traffic-monitor/releases/latest/download/traffic-monitor.exe), put it in its own folder, and run it. History and options are saved in a `data` folder next to it. The file is not signed, so Windows may show a SmartScreen warning: choose **More info**, then **Run anyway**.

## How to use

- Hover over the numbers: today's traffic, CPU, and RAM.
- Double-click them, or click the tray icon: history by day, month, and year.
- Right-click the numbers or the tray icon: all options.
  - **Network adapter**: Automatic adds up all physical adapters. VPN and virtual machine traffic already passes through those, so it is not counted twice.
  - **Show in the taskbar** or **as a floating window**: you can drag the floating one, and it hides while an app is full screen. Use it if the taskbar is hidden or stands on the side of the screen.
  - **Show CPU and RAM**.
  - **Show NVIDIA GPU and temperature**: only there if the NVIDIA driver is installed, and reads the first card. On a laptop, the GPU cannot sleep while this is on.
  - **Import history from TrafficMonitor**: copies the history of the original app. Where both have a day the larger numbers win, so repeating it is safe. The original data is not changed.
  - **Start with Windows**: off by default. If you move the exe, turn it on again from the new place.

## Compared to the original TrafficMonitor

Inspired by [TrafficMonitor](https://github.com/zhongyang219/TrafficMonitor) (C++) and rewritten from scratch in Rust. This one is smaller and does less: see below for what is not included. It can import your old history, and both can run at the same time, with a small empty space between them.

## Not included

CPU temperature (takes a kernel driver and admin rights), GPUs other than NVIDIA, disks, skins, plugins, and traffic limit alerts.

## Build from source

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

In `src`: `main.rs` app, tray, and menu, `view.rs` the numbers, `taskbar.rs` the place in the taskbar, `net.rs` traffic counter, `history.rs` history, `history_window.rs` history window, `gpu.rs` GPU, `system.rs` CPU, RAM, and theme, `settings.rs` options, `startup.rs` starting with Windows, `units.rs` units, `lang.rs` languages.
