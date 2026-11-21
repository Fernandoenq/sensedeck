# SenseDeck

Ultra-lightweight, 1000Hz low-latency PlayStation controller utility for PC, built with native Rust.

## Features

- **Extreme Lightweight:** ~6MB standalone binary, 0.0% background CPU in tray, <25MB RAM.
- **1000Hz Real Polling Rate:** Sub-millisecond (1.0ms) input latency on USB with high-precision Windows multimedia timer.
- **Auto-Profile Switcher:** Automatically applies custom trigger presets, LED modes, and emulation settings based on active game executables (.exe).
- **Anti-Drift Stick Calibration:** Configurable deadzone with Euclidean distance normalization.
- **Procedural Vector UI:** Real-time visual controller representation in egui with customizable skins (Classic White, Midnight Black, Cosmic Red, Nova Pink, Starlight Blue, Galactic Purple, Spider Edition, Custom).
- **Virtual Gamepad Emulation:** Built-in ViGEm client support for Xbox 360 and DualShock 4 emulation (enabling full compatibility with Epic Games, Xbox Game Pass, and EA App).

## Building from Source

`ash
cargo build --release
`

The resulting executable will be available at 	arget/release/sensedeck.exe.

## License

MIT License.
