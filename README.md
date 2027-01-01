<p align="center"><img src="docs/images/banner.webp" width="100%" alt="Smooth floating bar and pill over three wallpapers"></p>
<h1 align="center">Smooth — Private Offline Edition</h1>
<p align="center">A fast, private, zero-network desktop shell for Windows 11 built in Rust.<br>A floating bar of glass islands, one dynamic pill, and ultra-low RAM usage.</p>
<p align="center"><a href="https://github.com/ahmedabbas358/smooth/releases/latest">Releases</a> · <a href="https://github.com/ahmedabbas358/smooth/actions">Actions Builds</a> · <a href="docs/DESIGN.md">Architecture</a> · <a href="CHANGELOG.md">Changelog</a></p>

![Dark theme: quick settings, home panel and Start above the bar](docs/images/dark.jpg)

Smooth replaces the taskbar, Start menu, Alt+Tab, and quick settings with a single native Rust binary drawn directly by the Windows compositor. **No browser engine, no background service, no account, no external servers, no telemetry, and no auto-updater.**

> **Security & Privacy First:** This private edition removes all outbound network code (`Win32_Networking_WinHttp`), geolocation (`Devices_Geolocation`), auto-update checks, Discord webhooks, remote weather/lyrics/GitHub fetches, and hidden external CLI spawning (`claude.exe`, `codex.exe`, `wsl.exe`) at compile time.

---

## Highlights

- **100% Offline & Private**
  - `Win32_Networking_WinHttp`, `Devices_Geolocation`, and `Win32_System_JobObjects` are removed from `Cargo.toml`.
  - GitHub release checking and self-updating are completely disabled.
  - External `http://`, `https://`, `webcal://`, and `ftp://` links are blocked by default (`privacy.allow_web_links = false`) — local folders, apps, and `ms-settings:` always work.
  - Calendars (`.ics`) and custom AI limit files (`.json`) work with **local files only**.
  - Clipboard history stays encrypted on disk for your Windows user via DPAPI, skips password-manager secrets and expanded API key/token patterns (`ghp_`, `github_pat_`, `sk-`, `sk-ant-`, `xox*`, `dop_v1_`, `sbp_`, `lin_api_`, private keys, JWTs), and offers optional auto-clear on exit.
  - CI and Release workflows automatically verify the compiled binary contains **no `winhttp`** and **no `vcruntime140`** dependency.
- **Ultra-Low RAM Engineering**
  - Uses WARP software D2D rasterization (saves ~80 MB vs a GPU driver device) and direct icon extraction (saves ~48 MB vs `IShellItemImageFactory`).
  - **Low-memory mode** (`privacy.low_ram = true` by default): lightweight wallpaper glass instead of live DWM backdrop blur, tight icon cache cap (`96` vs `500` upstream), automatic eviction of transient preview/avatar/wallpaper bitmaps on panel close (within `2s`), periodic idle working-set compaction (`SetProcessWorkingSetSize`), and idle stat-polling pause (`pause_when_idle = true`).
  - **Live RAM readout & one-click `Trim`:** visible in both the **Memory island** panel and **Settings → Privacy / About**, showing exact private memory usage and savings compared to the Windows 11 native shell baseline.
- **Polished UI/UX & Full Arabic RTL**
  - Integrated **Offline Shield** & **Memory & Performance** control center in Settings, plus an **Offline mode** badge in the Settings header.
  - Updated **Welcome** onboarding highlighting offline guarantees and a **Low-memory mode** switch from first launch.
  - Full right-to-left (RTL) Arabic (`العربية`) and Persian (`فارسی`) layout support alongside 38 other languages.
- **Taskbar Safety Guarantee**
  - Previous taskbar state is saved before hiding.
  - A tiny guard process (`< 1 MB`) waits for Smooth and restores the Windows taskbar immediately on exit, crash, or `End process tree`.
  - No system files modified, no DLL injection, no administrator rights required.
  - Recovery command: `smooth.exe --restore`.

---

## Download from GitHub

1. **From Releases (tagged versions `v*`):**
   Go to [Releases](https://github.com/ahmedabbas358/smooth/releases/latest) and download:
   - `smooth.exe` (Windows 11 x64)
   - `smooth-arm64.exe` (Windows 11 ARM64)
   - `SHA256SUMS.txt` (verify integrity with PowerShell: `(Get-FileHash .\smooth.exe -Algorithm SHA256).Hash`)

2. **From GitHub Actions (any branch build):**
   Open the [Actions](https://github.com/ahmedabbas358/smooth/actions) tab → select the **release** or **ci** workflow → click **Run workflow** (for manual builds) and download the `smooth-x64` / `smooth-arm64` artifact.

3. **Run safely:**
   ```powershell
   .\smooth.exe --try        # Runs beside the Windows taskbar; changes nothing
   .\smooth.exe              # Real shell mode
   .\smooth.exe --install    # Copies to %LOCALAPPDATA%\Programs\Smooth with shortcut
   .\smooth.exe --restore    # Restores the Windows taskbar if needed
   .\smooth.exe --quit       # Exits Smooth and restores the taskbar
   .\smooth.exe --uninstall  # Removes Smooth and its shortcut
   ```

## Building from Source (Windows 11)

Requirements: [Rust](https://rustup.rs) (1.90+) and Visual Studio C++ Build Tools.

```powershell
cargo test --workspace --locked
cargo build --release --locked -p smooth-shell
```

The standalone binary is produced at `target\release\smooth.exe` (statically linked CRT — no VC++ redistributable required).

---

## Dependency Audit (`Cargo.lock`)

- **46 total packages:** 6 workspace crates (`smooth-shapes`, `smooth-motion`, `smooth-compose`, `smooth-core`, `smooth-platform`, `smooth-shell`) + 40 standard crates from `crates.io` with SHA-256 checksums.
- **0 git dependencies**, **0 third-party registries**, **0 HTTP/TLS/async networking crates**.
- Core external crates: `windows` (0.62.2, without `WinHttp` / `Geolocation` / `JobObjects`), `serde`, `serde_json`, `toml`, `miniz_oxide`, `memchr`, `hashbrown`, `indexmap`, `winresource`.

## Configuration (`%LOCALAPPDATA%\Smooth\config.toml`)

All settings are local TOML and reload automatically on save:

```toml
[privacy]
allow_web_links = false
low_ram = true
trim_interval_secs = 60
clear_clips_on_exit = false
pause_when_idle = true
```

## Architecture

| Crate | Responsibility |
|---|---|
| [`crates/motion`](crates/motion) | Interruptible springs (zero dependencies) |
| [`crates/shapes`](crates/shapes) | Colors, wallpaper palettes, geometry |
| [`crates/compose`](crates/compose) | Glass, shadows, text, DirectComposition visuals |
| [`crates/core`](crates/core) | OS-independent config, memory policies, i18n, secret detection, search (unit-tested) |
| [`crates/platform`](crates/platform) | Local Win32 integration (windows, audio, media, tray, taskbar, DPAPI vault) |
| [`crates/shell`](crates/shell) | State, views, input, guard process, and event loop |

## Licence

Smooth is free software under the [GNU GPL, version 3](LICENSE). `motion`, `shapes`, and `compose` are dual-licensed MIT / Apache-2.0.
Smooth is an independent project, not affiliated with Microsoft. Windows is a trademark of Microsoft.
