<p align="center"><img src="docs/images/banner.webp" width="100%" alt="Smooth floating bar and pill over three wallpapers"></p>
<h1 align="center">Smooth</h1>
<p align="center">A fast, customizable Windows 11 desktop shell built in native Rust.<br>Familiar Windows taskbar startup, persistent glass desktop widgets, unified AI Command Center, smart online/offline hub, and ≤ 5% CPU & RAM footprint.</p>
<p align="center"><a href="https://github.com/ahmedabbas358/smooth/releases/latest">Releases</a> · <a href="https://github.com/ahmedabbas358/smooth/actions">Actions Builds</a> · <a href="docs/DESIGN.md">Architecture</a> · <a href="CHANGELOG.md">Changelog</a></p>

![Dark theme: quick settings, home panel and Start above the bar](docs/images/dark.jpg)

Smooth replaces the Windows 11 taskbar, Start menu, Alt+Tab switcher, and quick settings with a single native Rust executable drawn directly by the Windows compositor (`Direct2D` + `DirectComposition`). **No Electron, no WebView2, no background service, no account, and no telemetry.**

---

## Highlights

- **Familiar Windows Taskbar Startup — Fully Customizable**
  - Starts with a familiar Windows-style bar: Start (`Squares`) + Apps on the left, dynamic central Pill in the middle, and AI Hub + Tray (with overflow arrow) + Status/Clock + Show Desktop on the right, over a full-width glass strip docked cleanly at the bottom (`distance: 0`).
  - Every zone, island, glass backing, floating panel, autohide rule, and Win+X system tool can be customized live in Settings or dragged directly on the bar.
  - Hardened Z-order watchdog and fullscreen-entry hysteresis (`220 ms` debounce, instant `0 ms` restore) prevent the bar or open panels from disappearing or slipping behind apps during focus transitions, clicks, or tray interactions.
- **Professional Desktop Widgets (`Settings → Desktop widgets`)**
  - Nine persistent glass desktop cards: **Clock & World Time**, **System Monitor**, **AI Command Center**, **Live Weather**, **Media Controller**, **Tasks & Focus**, **Quick Apps**, **Online Hub**, and **Quick Notes**.
  - Full control over every widget: drag header to move with configurable grid snap, drag bottom-right corner to resize or cycle size presets (`Compact`, `Medium`, `Wide`, `Large`), pin **Desktop layer** (`HWND_BOTTOM`) or **Always on top** (`HWND_TOPMOST`), lock/unlock individually or globally, adjust opacity, hide automatically in fullscreen/games, and switch curated workspace presets (**Windows Pro**, **Developer & AI**, **Minimal**, **Productivity**, **Hide all**) in one click.
- **Unified AI Command Center (`Settings → AI Hub & limits`)**
  - Auto-discovers installed and running AI tools on your PC: **Claude Code**, **Claude Desktop**, **OpenAI Codex**, **ChatGPT**, **Antigravity**, **Gemini CLI**, **Cursor**, **Windsurf**, **GitHub Copilot**, **OpenCode**, **T3 Code**, **Orca**, **Ollama** (`127.0.0.1:11434`), **LM Studio** (`127.0.0.1:1234`), **DeepSeek**, and **OpenRouter**, plus custom local or HTTPS JSON limit endpoints.
  - Displays live plan quotas/limits, reset timers, active/waiting agents, loaded local models, capabilities, running status, and 1-click launch from both the **AI bar island** and the **AI Command Center desktop widget**.
- **Smart Online & Offline Mode (`Settings → Online & feeds`)**
  - One master `[online]` switch (also in the Settings header and Quick Settings) toggles between full online connectivity and 100% local offline operation with zero network requests.
  - Per-feature toggles for **Open-Meteo live weather & AQI**, **Windows geolocation**, **LRCLIB time-synced lyrics**, **GitHub contributions & streak**, **cached remote HTTPS/webcal `.ics` calendars**, **Online Hub** (RSS/Atom headlines, CoinGecko market quotes, website/API uptime & latency pings, custom JSON metrics), **local AI server probing**, and **SHA-256 verified GitHub release updates**.
- **Engineered for ≤ 5% CPU & RAM (`Settings → Performance & privacy`)**
  - **Eco CPU mode (`privacy.eco_cpu = true`)** + **Low-memory mode (`privacy.low_ram = true`)**: WARP software D2D rasterization, adaptive polling intervals, disables continuous 60 Hz audio FFT and DWM blur storms, skips redundant icon oversampling, diffs tray icons via FNV-1a bitmap hashing, caps icon caches without thrashing active task icons, and compacts idle working sets automatically.
  - Live **CPU % · RAM MB (% of total)** telemetry with ≤ 5% target indicator in the Settings header, Memory island, System Monitor widget, and Privacy page, plus one-click **Trim memory now**.
- **Polished UI/UX & Complete Arabic RTL**
  - Native right-to-left (RTL) Arabic (`العربية`) and Persian (`فارسی`) support alongside 38 additional languages, covering every desktop widget, AI Hub row, online feed control, and performance budget indicator.
  - Encrypted local clipboard history via Windows DPAPI, automatic secret/token skipping, local app protocol launching (`vscode://`, `steam://`, `obsidian://`, etc.), and **Keep awake** (`SetThreadExecutionState`).
- **Taskbar Safety Guarantee**
  - Previous taskbar state is saved before hiding.
  - A tiny guard process (`< 1 MB`) watches Smooth and restores the Windows taskbar immediately on exit, crash, or `End process tree`.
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
- **0 git dependencies**, **0 third-party registries**, **0 external HTTP/TLS/async runtimes** — networking uses Windows' built-in `WinHTTP` only when enabled in `[online]`.

## Configuration (`%LOCALAPPDATA%\Smooth\config.toml`)

All settings are local TOML and reload automatically on save:

```toml
[privacy]
allow_web_links = true
low_ram = true
eco_cpu = true
trim_interval_secs = 60
clear_clips_on_exit = false
pause_when_idle = true

[online]
enabled = true
weather = true
geolocation = true
lyrics = true
github = true
remote_calendars = true
local_ai_servers = true
feeds = true
refresh_minutes = 15

[widgets]
enabled = true
snap_grid = true
grid_size = 16.0
lock_all = false
opacity = 0.94
hide_in_fullscreen = true
```

## Architecture

| Crate | Responsibility |
|---|---|
| [`crates/motion`](crates/motion) | Interruptible springs (zero dependencies) |
| [`crates/shapes`](crates/shapes) | Colors, wallpaper palettes, geometry |
| [`crates/compose`](crates/compose) | Glass, shadows, text, DirectComposition visuals |
| [`crates/core`](crates/core) | OS-independent config, desktop widgets, AI catalog, online parsers, ≤ 5% resource budget policies, i18n, secret detection, search (unit-tested) |
| [`crates/platform`](crates/platform) | Native Win32 integration (windows, audio, media, tray, taskbar, WinHTTP, geolocation, AI app/server scanners, DPAPI vault) |
| [`crates/shell`](crates/shell) | State, bar/panel/widget views, desktop widgets host, input, guard process, and event loop |

## Licence

Smooth is free software under the [GNU GPL, version 3](LICENSE). `motion`, `shapes`, and `compose` are dual-licensed MIT / Apache-2.0.
Smooth is an independent project, not affiliated with Microsoft. Windows is a trademark of Microsoft.
