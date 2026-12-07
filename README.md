<div align="center">

<img src="docs/banner.svg" width="100%" alt="VI Launcher" />

<br/>

**One calm window for community compatibility builds: find them, install or compile them, and watch them run.**

[![Latest release](https://img.shields.io/github/v/release/B1progame/vi-launcher?style=for-the-badge&color=ff3d8b)](https://github.com/B1progame/vi-launcher/releases/latest)
[![Downloads](https://img.shields.io/github/downloads/B1progame/vi-launcher/total?style=for-the-badge&color=ff8a3d)](https://github.com/B1progame/vi-launcher/releases)
![Rust](https://img.shields.io/badge/made%20with-Rust-7c5cff?style=for-the-badge)
![Windows](https://img.shields.io/badge/Windows-10%20%7C%2011-4aa3ff?style=for-the-badge)

### [Download for Windows](https://github.com/B1progame/vi-launcher/releases/latest)

[What it does](#what-it-does) · [Safety](#safety) · [Install](#install) · [Legal](#legal)

</div>

> **Independent and unofficial.** Not affiliated with, endorsed by or connected to PortWatch VI, Rockstar Games, Take-Two Interactive, Microsoft, NVIDIA, AMD, GitHub or any project it lists. No game files are included. [Read the full disclaimer](DISCLAIMER.md).

<div align="center">
<img src="docs/live-stats.png" width="92%" alt="Live stats page: GPU, VRAM, CPU and memory with history" />
</div>

## What it does

<table>
<tr>
<td width="50%" valign="top">

### Play
One button starts the build you chose. It is always named, so you know whether a **release download** or **your own build** runs.

</td>
<td width="50%" valign="top">

### Builds
Download a release (checked against the publisher's SHA-256) or compile the newest commit. Delete single versions or whole projects.

</td>
</tr>
<tr>
<td valign="top">

### Discover
Shows the [PortWatch VI](https://portwatch-vi.xyz) community results: score, testers, frame rate and crashes, filtered by what really runs on NVIDIA or AMD.

</td>
<td valign="top">

### Notifications
Downloads and builds show their progress at the top of the window and tell you when they are done.

</td>
</tr>
<tr>
<td valign="top">

### Live stats
GPU load, VRAM, temperature, power, clocks, every CPU thread, memory and the running build.

</td>
<td valign="top">

### Care
Crash hints from the logs, benchmark with history, bug-report zip, roll back, self-update and a guided tour.

</td>
</tr>
</table>

Shortcuts: `1`–`6` switch pages, `Enter` launches from Play, `Esc` skips the intro or closes the tour.

## Safety

- **Nothing runs by itself.** No download or build starts without you (unless you switch auto-update on).
- **Checked downloads.** SHA-256 is verified before use; if a publisher gives none, you are told.
- **Asked before compiling.** Building runs the project's own commands, so you confirm first.
- **Takedowns respected.** Projects removed after a copyright notice are marked and cannot be installed or built.
- **Beware of fakes.** Many "GTA VI PC installer" copies carry malware. Only use projects whose source you can read.

<details>
<summary><b>Read more: what goes over the network, and where your files live</b></summary>

<br/>

The launcher talks to the GitHub API and release downloads of the projects on your Builds page, to this repository for updates, to `github.com/<owner>.png` for project pictures, and to portwatch-vi.xyz for the tracker. If your DNS cannot find the tracker, it asks Cloudflare's DNS-over-HTTPS for that one public host name. There is no telemetry and no account.

Settings, downloads and source trees live in `%LOCALAPPDATA%\GTA6-Launcher`. A file is copied into your game folder only when you press the button that says so.

</details>

## Install

| File | Use |
| --- | --- |
| `vi-launcher-setup.exe` | Installer for the current user, no admin rights, updates itself. |
| `vi-launcher-windows-x64.exe` | Portable single file. |
| `SHA256SUMS.txt` | Checksums of both. |

The executables are not code-signed, so SmartScreen may warn on first start ("More info", then "Run anyway").

<details>
<summary><b>Read more: build it yourself</b></summary>

<br/>

You need the Rust toolchain (edition 2024) on Windows.

```powershell
cargo build --release
```

The installer needs [Inno Setup 6](https://jrsoftware.org/isinfo.php):

```powershell
iscc /DAppVersion=1.0.0 installer\vi-launcher.iss
```

Releases come from GitHub Actions: bump `version` in `Cargo.toml` and push a matching tag.

The start animation is a [HyperFrames](https://hyperframes.heygen.com) project in `intro-video/`; its frames are packed into `assets/intro_frames.zip`. Put your own screenshots in `assets\backgrounds` next to the program to use them as the Play backdrop.

</details>

## Legal

Made by one independent developer. Not a product, partner or spokesperson of anyone named above. Listed projects are other people's work, unchecked and used at your own risk. No warranty.

<details>
<summary><b>Read more</b></summary>

<br/>

The full text is in [DISCLAIMER.md](DISCLAIMER.md). The launcher's own code is under the [MIT license](LICENSE), which grants no rights to any game, trademark, data or third-party project.

</details>
