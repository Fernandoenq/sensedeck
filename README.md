# SenseDeck

[![License: MIT](https://img.shields.io/badge/License-MIT-blue.svg)](LICENSE)
[![Rust](https://img.shields.io/badge/Built%20with-Rust%20%2B%20egui-orange?logo=rust)](Cargo.toml)
[![Platform](https://img.shields.io/badge/Platform-Windows%20%7C%20Linux%20(Wayland%20%26%20X11)-informational)](#installation)

**SenseDeck** is an ultra-lightweight, native **1000Hz** PlayStation controller driver, adaptive-trigger manager, and virtual gamepad emulator for **Windows and Linux**, written in pure **Rust + `egui`**.

Designed as a zero-bloat open-source alternative to heavy background suites: a **~6 MB single stripped binary**, **0.0% idle background CPU** in the system tray, and **< 25 MB RAM**.

<p>
  <a href="https://github.com/Fernandoenq/sensedeck/releases/tag/v1.0.0">
    <img src="https://img.shields.io/badge/%E2%AC%87_Download_Release-v1.0.0_(Windows_%26_Linux)-22D3EE?style=for-the-badge" alt="Download Release v1.0.0" />
  </a>
</p>

![SenseDeck Main Dashboard](docs/screenshots/dashboard.png)

| Live 1000Hz Controller Telemetry | Sense2Key Profiles & Mapping |
| :---: | :---: |
| ![Controller Telemetry](docs/screenshots/controller.png) | ![Sense2Key Profiles](docs/screenshots/sense2key.png) |

---

## Highlights

- **4 Official Sony Controller Families (USB & Bluetooth):**
  - **DualSense** (`0x0CE6`) — full Adaptive Triggers, RGB lightbar, player LEDs, mic mute LED, battery telemetry, and BT CRC-32 (`0xA2` seed).
  - **DualSense Edge** (`0x0DF2`) — pro controller support with hardware profile awareness.
  - **DualShock 4 v1 & v2** (`0x05C4` / `0x09CC`) — lightbar RGB, rumble motors, touchpad, and gyro/accel parsing.
  - **DualShock 3** (`0x0268`) — automatic USB `0xF2` Feature Report wakeup handshake and 8-bit analog pressure-sensitive buttons.
- **21 Adaptive Trigger Modes:** `Normal`, `GameCube`, `VerySoft`, `Soft`, `Hard`, `VeryHard`, `Hardest`, `Rigid`, `Choppy`, `Medium`, `Resistance`, `Bow`, `Galloping`, `SemiAutomaticGun`, `AutomaticGun`, `Machine`, `VibrateTrigger`, `VibrateTriggerPulse`, `VibrateTrigger10`, 7-zone `CustomTriggerValue`, and `Calibrate`.
- **Mod & Game Telemetry Bridge (UDP + Text Protocol):** Built-in UDP listener and 1ms file watcher compatible with community adaptive-trigger game mods out of the box.
- **Steam Library Auto-Discovery & Per-Game Profiles:** Reads Steam `libraryfolders.vdf` automatically and switches trigger presets, LED colors, deadzones, and virtual controller mode based on the active game executable (`.exe`).
- **Virtual Gamepad Emulation:**
  - **Windows:** Native **ViGEmBus** client emulating **Xbox 360 (XInput)** or **DualShock 4** for instant compatibility with Xbox Game Pass, Epic Games, EA App, and legacy PC titles (with Steam double-input avoidance).
  - **Linux:** Native **`evdev` / `uinput`** virtual device integration, **`ksni`** StatusNotifierItem system tray (Wayland & X11), and included [`70-sensedeck.rules`](70-sensedeck.rules) `udev` permissions.
- **Anti-Drift Euclidean Stick Calibration:** Configurable inner/outer deadzones with radial Euclidean normalization.
- **Procedural Vector Controller UI:** Hardware-accurate real-time vector rendering in `egui` (zero external heavy assets) with official colorway themes (*Classic White, Midnight Black, Cosmic Red, Nova Pink, Starlight Blue, Galactic Purple, Spider Edition*, and custom palettes).

---

## Installation

### Prebuilt Binaries
Download the latest standalone binary from [**GitHub Releases**](../../releases).
- **Windows:** Install [ViGEmBus Driver](https://github.com/nefarius/ViGEmBus/releases) if you want virtual Xbox 360 / DS4 emulation, then run `sensedeck.exe`.
- **Linux:** Copy the `udev` rules for non-root HID & `uinput` access:
  ```bash
  sudo cp 70-sensedeck.rules /etc/udev/rules.d/
  sudo udevadm control --reload-rules && sudo udevadm trigger
  ```

### Building from Source

Requires **Rust 1.85+** (Edition 2024).

```bash
git clone https://github.com/Fernandoenq/sensedeck.git
cd sensedeck
cargo build --release
```

The stripped LTO binary will be generated at:
- Windows: `target/release/sensedeck.exe`
- Linux: `target/release/sensedeck`

*(Linux build dependencies: `libudev-dev`, `libx11-dev`, `libwayland-dev`, `libxkbcommon-dev`, `libgl1-mesa-dev` on Debian/Ubuntu, or equivalents on Arch/Fedora).*

---

## Architecture & Hardware Protocol Study

- `src/protocol.rs` — USB (48/64-byte) and Bluetooth (78-byte + CRC-32) HID input/output report encoders & decoders across DS3, DS4, DualSense, and DualSense Edge.
- `src/device.rs` — Lock-free/low-contention 1000Hz HID polling loop, auto-reconnect, and virtual controller dispatch.
- `src/remote.rs` — External UDP socket & 1ms text-command parser for third-party game mods.
- `src/platform.rs` — OS-specific Steam VDF scanner, active process watcher, Windows ViGEm / Linux `evdev` backends.
- `src/ui.rs` & `src/tray.rs` — Immediate-mode procedural vector UI (`eframe`/`egui`) and native OS tray integration.
- [`SONY_CONTROLLERS_STUDY.md`](SONY_CONTROLLERS_STUDY.md) — Complete reverse-engineering & HID byte-layout reference for Sony PlayStation controllers (PT-BR).

---

## License

Released under the [MIT License](LICENSE).
