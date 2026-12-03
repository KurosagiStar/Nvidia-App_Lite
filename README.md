# NVIDIA App Lite

Lightweight, portable, zero-telemetry alternative to NVIDIA App and NVIDIA Profile Inspector, written in pure Rust.

## Features

- **Direct NVAPI Driver Profile Control (`nvapi64.dll`):**
  - 25 curated essential settings across **Performance & Sync**, **DLSS & Upscaling**, **Quality & Image**, and **RTX & System**.
  - Global settings and per-program profiles with automatic detection of installed games (Steam, Epic, custom folders) and real `.exe` icons.
  - Export and import profile configurations (`.nvlite`).
- **DLSS DLL Manager:**
  - Fetches recent DLSS, DLSS Ray Reconstruction (`dlss_d`), and DLSS Frame Generation (`dlss_g`) versions.
  - Downloads and swaps DLLs directly with automatic `.bak` backup/restore.
- **NVCleanstall-style Driver Updater & Reinstaller:**
  - Checks for driver updates via NVIDIA `AjaxDriverService`.
  - Downloads official packages temporarily, extracts 7-Zip SFX in pure Rust (`sevenz-rust`), strips unselected components (`NVApp`, `GFExperience`, `NvTelemetry`, `HDAudio`, `PhysX`, `ShadowPlay`, `FrameView`), disables telemetry tasks, and runs unattended installation (`setup.exe -passive -noreboot -noeula`).
  - **Driver-only** mode automatically strips bloatware, disables telemetry scheduled tasks, and disables Windows **MPO (Multiplane Overlay)**.
- **Bilingual UI:** Instant **Español / English** switcher in Settings.
- **Portable Single Executable:** ~4.5 MB standalone binary with Windows 11 Acrylic/Dark DWM styling.

## Download

Get the latest portable executable from [Releases](https://github.com/KurosagiStar/Nvidia-App_Lite/releases/latest).

> **Note:** Requires Administrator privileges (embedded manifest) to write NVAPI driver profiles and manage driver packages.

## Build from Source

Requirements:
- Rust toolchain (`cargo` / `rustc`, MSVC target on Windows)

```powershell
cargo build --release
```

Output binary: `target/release/nvidia-app-lite.exe`

## Project Structure

- `src/main.rs` — UI layout, navigation, modals, and state management (`eframe` / `egui` 0.29)
- `src/nvapi.rs` — Direct `nvapi64.dll` FFI bindings via `libloading`
- `src/catalog.rs` — Curated NVAPI setting definitions and exact DWORD mappings
- `src/system_info.rs` — Driver update checks, NVCleanstall-style packager, DLSS manager, MPO/telemetry tweaks, game scanner
- `src/ui_glass.rs` — Fluent dark glass theme and custom controls
- `src/i18n.rs` — Spanish / English localization
