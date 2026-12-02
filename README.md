<div align="center">

<img src="assets/logo_installer.png" width="132" alt="GTA VI Launcher logo" />

# GTA VI Launcher

**One window for community GTA VI compatibility builds: find them, install them, watch them run.**

[![Latest release](https://img.shields.io/github/v/release/B1progame/vi-launcher?style=for-the-badge&color=ff3d8b)](https://github.com/B1progame/vi-launcher/releases/latest)
[![Downloads](https://img.shields.io/github/downloads/B1progame/vi-launcher/total?style=for-the-badge&color=ff8a3d)](https://github.com/B1progame/vi-launcher/releases)
![Rust](https://img.shields.io/badge/made%20with-Rust-7c5cff?style=for-the-badge)
![Windows](https://img.shields.io/badge/Windows-10%20%7C%2011-4aa3ff?style=for-the-badge)

[**Download**](https://github.com/B1progame/vi-launcher/releases/latest) · [Features](#features) · [Safety](#safety-first) · [Build it yourself](#build-from-source)

</div>

> **Unofficial community tool.** Not affiliated with, endorsed by or sponsored by Rockstar Games, Take-Two Interactive, Microsoft, Xbox, NVIDIA, AMD, or the authors of the projects it downloads. It contains **no game files, code or assets of any game**. You need your own legally obtained copy of the game. All trademarks and product names belong to their respective owners. Use at your own risk.

---

## Features

| | |
| --- | --- |
| **Play** | Pick a build, press Launch. GPU, VRAM, CPU and memory run live along the bottom. The backdrop is read from your own game folder at runtime and never copied. |
| **Builds** | Releases of third-party projects (Foxhound and VIctory NVIDIA built in, any tracker build you add) straight from GitHub. Each download is checked against the publisher's SHA-256, and a mismatch deletes the file. |
| **Build the newest** | Compile the latest commit on your PC with the project's own documented command. It asks first, shows live progress and can be cancelled. |
| **Discover** | Reads the [PortWatch VI](https://portwatch-vi.xyz) tracker, filters by NVIDIA, AMD or All, ranks by reported fps, rendering, stability and verification, and adds builds with one click. |
| **PortWatch watcher** | Re-checks the tracker every 20 minutes, flags new projects, and marks builds that were taken down. Install and build are disabled for those. It never installs anything by itself. |
| **Live stats** | GPU load, VRAM, temperature, power and clocks, per-thread CPU, memory, and the CPU and memory of a running build. Everything glides instead of jumping. |
| **Benchmark** | Short CPU, memory and disk tests, a history chart, and a bug-report zip with the logs the projects ask for. |
| **Crash detector** | If a build stops early, it reads the logs and tells you the likely cause (driver reset, out of memory, missing DLSS or DLL files). |
| **Housekeeping** | Compatibility chip per build, launch arguments per build, roll back, remove old versions, optional start with Windows. |
| **Guided tour** | A mouse pointer walks you through every page on first launch. Replay it from Settings. |
| **Self-update** | Checks this repository's releases and updates itself after verifying the SHA-256. |

Shortcuts: `1`–`6` switch pages, `Enter` launches from Play, `Esc` skips the intro or closes the tour.

## Install

Download from the [latest release](https://github.com/B1progame/vi-launcher/releases/latest):

| File | Use |
| --- | --- |
| `vi-launcher-setup.exe` | Installer (Inno Setup). Installs for the current user, no admin rights needed, so in-app updates work. |
| `vi-launcher-windows-x64.exe` | Portable single file. This is also what the in-app updater downloads. |
| `SHA256SUMS.txt` | Checksums of the files above. |

The executables are not code-signed, so Windows SmartScreen may warn on first start ("More info", then "Run anyway"). You can verify the files against `SHA256SUMS.txt` or build them yourself.

## Safety first

- **Nothing runs by itself.** Downloads are never started automatically, and the tracker watcher only tells you what it found.
- **Checked downloads.** SHA-256 is verified before use. If a publisher gives no hash, you are told.
- **Asked before building.** Building from source runs the project's own commands, so a consent dialog comes first.
- **Taken-down projects are marked.** If a project was removed after a copyright notice, its card says so and install is disabled.
- **Limited network use.** If your network's DNS cannot find the tracker, the launcher asks Cloudflare's DNS-over-HTTPS for that one public host name (nothing about you is sent). Otherwise only the GitHub API and release downloads of projects on the Builds page, the PortWatch tracker, and this repository's updates.
- **Local data.** Settings and builds live in `%LOCALAPPDATA%\GTA6-Launcher`. A file is copied into your game folder only if you press the explicit button for it.

The tracker itself warns that many copycat "GTA VI PC installers" ship malware. Only use projects whose source you can read.

## Build from source

Requires the Rust toolchain (edition 2024) on Windows.

```powershell
cargo build --release
```

The installer needs [Inno Setup 6](https://jrsoftware.org/isinfo.php):

```powershell
iscc /DAppVersion=1.0.0 installer\vi-launcher.iss
```

Releases are produced by GitHub Actions: bump `version` in `Cargo.toml`, then push a matching tag such as `v1.0.1`.

## The start animation

The intro is a [HyperFrames](https://hyperframes.heygen.com) project in `intro-video/` (HTML, SVG and GSAP). Its frames are captured at 30 fps, packed as WebP into `assets/intro_frames.zip` and embedded in the executable. To change it, edit `intro-video/index.template.html`, run `intro-video/tools/build.py`, capture the frames again and rebuild the archive.

## Background pictures

Put your own screenshots (jpg, png, webp) in `assets\backgrounds` next to the executable. They are not part of this repository.

## License

MIT, see [LICENSE](LICENSE). This license covers the launcher's own code and its logos only. It grants no rights to any game, trademark or third-party project.
