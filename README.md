# GTA VI Launcher

A desktop launcher, build manager and live performance monitor for community GTA VI compatibility layers on Windows. Written in Rust (egui).

> **Unofficial community tool.** Not affiliated with, endorsed by or sponsored by Rockstar Games, Take-Two Interactive, Microsoft, Xbox, NVIDIA, AMD, or the authors of the projects it downloads. It contains **no game files, code or assets of any game**. You need your own legally obtained copy of the game. All trademarks and product names belong to their respective owners. Use at your own risk.

## What it does

- **Play**: choose a build, launch it, and see GPU, VRAM, CPU and memory use at a glance. The backdrop is read from `xbs_splash.png` in your own game folder at runtime and is never copied.
- **Guided tour**: on first launch the app asks whether you want a tour; an animated mouse pointer then shows where everything is. Replay it any time from Settings. Only Home shows the game art, other pages use the dark themed backdrop.
- **Extras**: a compatibility chip per build, a crash detector that reads the build's logs, roll back and remove old versions, per-build launch arguments, benchmark history, a running pill on Home, keyboard shortcuts (1-6 for pages, Enter to launch) and an optional start with Windows. Live stats glide smoothly instead of jumping once a second.
- **Discover filters**: choose NVIDIA, AMD or All, and add the top 10 tracker builds in one click.
- **Settings**: a section rail with modules and switches (game, builds, launcher, privacy, about).
- **PortWatch watcher**: checks the tracker every 20 minutes, flags new projects, and marks builds that were taken down (install and build are disabled for them). It never installs anything by itself.
- **Builds**: lists the releases of third-party projects (two built in, any tracker build you add) straight from GitHub and installs the one you pick.
  - [Foxhound](https://github.com/readmet3xt-lab/foxhound)
  - [VIctory NVIDIA](https://github.com/trustno1-coder/VIctory-NVIDIA)
  - Each download is checked against the SHA-256 the publisher gives. A mismatch deletes the file. If no hash is published you are told. Nothing is started until you press Launch.
  - Optional desktop shortcuts with each project's logo.
- **Build the newest version**: next to each project's releases, a button clones the latest commit and compiles it on your PC with the project's own documented build command (needs Git, Rust and the Visual Studio C++ build tools). It asks for confirmation first, shows live progress and can be cancelled.
- **Builds, best first**: the Builds page opens with the two best matches for your GPU (match score, fps, Verified badge) and lists every other build for your PC, which you can use or add. The home screen stays free: just the title, your live numbers and the Launch button.
- **Guided setup**: after a first install the launcher opens a short "what to do next" guide for that build (game folder, where files go, DLSS files, what to expect on first start). It stays available as "Next steps".
- **Any tracker build**: projects found in Discover can be added with one click, then installed from a release or built from source.
- **Discover**: reads the community tracker at [portwatch-vi.xyz](https://portwatch-vi.xyz), drops removed or archived projects, keeps the ones made for your GPU vendor and ranks them by reported fps, rendering, stability and verification. The figures are community reports that this launcher does not check.
- **Live stats**: GPU load, VRAM, temperature, power and clocks (through `nvidia-smi`), CPU per thread, memory, and the CPU and memory use of a running build. Sampled once a second on your machine, nothing is sent anywhere.
- **Benchmark**: short CPU, memory and disk tests plus a system report, with an export that bundles the logs both projects ask for in bug reports.
- **Build updates**: when a newer release (or a newer commit, for a build you made from source) exists for an installed build, the start screen, top bar and Builds page say so and update it in one click. An opt-in setting installs newer releases automatically; source builds are never rebuilt without asking.
- **Self-update**: checks this repository's latest release and updates itself after verifying the SHA-256.

## Install

Download from the [latest release](https://github.com/B1progame/vi-launcher/releases/latest):

| File | Use |
| --- | --- |
| `vi-launcher-setup.exe` | Installer (Inno Setup). Installs for the current user, no admin rights needed, so in-app updates work. |
| `vi-launcher-windows-x64.exe` | Portable single file. This is also what the in-app updater downloads. |
| `SHA256SUMS.txt` | Checksums of the files above. |

The executables are not code-signed, so Windows SmartScreen may warn on first start ("More info", then "Run anyway"). You can verify the files against `SHA256SUMS.txt` or build them yourself.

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

The intro is a [HyperFrames](https://hyperframes.heygen.com) project in `intro-video/` (HTML, SVG and GSAP). Its frames are captured at 30 fps, packed as JPEGs into `assets/intro_frames.zip` and embedded in the executable, which plays them back while the real startup work finishes. To change it, edit `intro-video/index.html`, capture the frames again and rebuild the archive.

## Privacy and safety

- Network access is limited to the GitHub API and release downloads of the projects listed on the Builds page (built in or added by you) and of this repository's updates.
- Your settings and downloaded builds live in `%LOCALAPPDATA%\GTA6-Launcher`.
- The launcher only copies a file into your game folder if you press the explicit button for it on the Builds page.

## Background pictures

Put your own screenshots (jpg, png, webp) in `assets\backgrounds` next to the executable. They are not part of this repository.

## License

MIT, see [LICENSE](LICENSE). This license covers the launcher's own code and its logos only. It grants no rights to any game, trademark or third-party project.
