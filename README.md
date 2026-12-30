# Nava

[فارسی](README.fa.md)

Nava is a lightweight offline desktop app for Windows built with Tauri v2 and Rust. It runs local speech recognition (TinyASR + Silero VAD), live dictation, and audio file transcription directly on your machine—no cloud upload, no account, and no internet connection required once models are downloaded.

> **Status:** Early release (`v0.1.1`). Text-to-Speech (TTS) and voice cloning are planned for future versions.

## What is implemented
- **Offline ASR engine:** Runs `tinyasr` with `silero_vad.onnx` locally on CPU with configurable thread count (`cpu_threads`) and model caching.
- **Floating dictation bar (`Nava Bar`):** Always-on-top, non-activating overlay (`WS_EX_NOACTIVATE` / `WS_EX_TOOLWINDOW`) with `free` and edge-snapping `dock` modes, scale (`70%`–`150%`), corner radius, optional sound cues, mic/model pickers, mute toggle, and target window lock.
- **Global shortcut & direct typing:** Defaults to `CommandOrControl+Shift+Space` to start or stop dictation. Inserts text into the active or locked window via `enigo`, falling back to clipboard paste (`arboard`) for non-ASCII/Unicode text such as Persian.
- **Playground (live & file):** Supports live streaming capture and offline file transcription (`mp3`, `ogg`, `opus`, `m4a`/`mp4`, `aac`, `wav`/`pcm` decoded via `symphonia` and `opus-pure`, resampled to 16 kHz mono via `rubato`). Includes a direct bypass option for 16 kHz mono WAV files.
- **Audio capture & recordings:** Captures microphone input or desktop output loopback via `cpal`, with configurable mic gain (`0.5x`–`3.0x`), optional mic monitoring, and local 16 kHz mono WAV recording saved to the Library view.
  - *Note on loopback:* Window-target mode checks for Windows build 20348+, but currently still opens the default output loopback device rather than true per-process/per-window audio isolation.
- **Model management:** Fetches the catalog from Hugging Face (`TelegramMessenger/TinyASR`) with GitHub (`dkaraush/tinyasr`) fallback, supports toggling system proxy usage, downloads/extracts `.gz` archives (plus `silero_vad.onnx`), and imports local `.gz`/`.tzf`/`.onnx` files manually. Downloaded and imported files are checked in an isolated subprocess (`--validate-model`).
- **UI & system tray:** Six RTL Persian views (Dashboard, Playground, Library, Models, Settings, Info/Stats) with dark/light themes. Closing the main window destroys it while keeping Nava running in the system tray (Show / Hide and Quit).
- **Update check & hardening:** Configured with `tauri-plugin-updater` against GitHub Releases (`latest.json`, Minisign public key). The current `check_for_updates` command checks and reports availability without installing in-place. Building with `--features hardened` disables WebView2 DevTools, default context menus, and browser accelerator keys.

## Local Data
Nava stores all user data under `%APPDATA%\Nava\`:
- `config.json` — app and floating bar settings
- `models\` — installed `.tzf` language models and `silero_vad.onnx`
- `recordings\` — saved 16 kHz mono WAV clips (when recording is enabled)

## Getting Started
1. Open the [Releases](https://github.com/Coda9X/nava/releases) page.
2. Download either the NSIS installer (`Nava_<version>_x64-setup.exe`, current-user install mode) or the standalone binary (`Nava-portable.exe`).
3. Run the app. Windows may show an **Unknown Publisher** warning until code signing is configured.
4. Open the **Models** view to download a language model (e.g. `fa.tzf`) and `silero_vad.onnx`, or import them manually offline.

## Building from Source
Requirements: [Rust](https://www.rust-lang.org/), [Node.js](https://nodejs.org/) (v20 used in CI), and the Tauri v2 Windows prerequisites (MSVC build tools and WebView2).

```powershell
git clone https://github.com/Coda9X/nava.git
cd nava
npm ci
npm run tauri build -- --features hardened
```

You can also use the included PowerShell helper script:

```powershell
# Build both NSIS installer and dist\Nava-portable.exe
.\nava.ps1

# Build hardened release (disables WebView2 DevTools and context menus)
.\nava.ps1 -DisableDevTools

# Build only the portable executable or only the installer
.\nava.ps1 -Target portable -DisableDevTools
.\nava.ps1 -Target installer -DisableDevTools
```

Release workflow outputs (`.github/workflows/release.yml`):
- NSIS installer via `tauri-apps/tauri-action` (`Nava_<version>_x64-setup.exe`)
- Standalone binary copied from `src-tauri\target\release\nava.exe` as `Nava-portable.exe`

## Credits
Special thanks to **Dmytro Karaush (`dkaraush`)** and **Telegram Messenger** for creating and open-sourcing **TinyASR**:
- GitHub: [dkaraush/tinyasr](https://github.com/dkaraush/tinyasr)
- Hugging Face: [TelegramMessenger/TinyASR](https://huggingface.co/TelegramMessenger/TinyASR)

TinyASR is distributed under the **Apache License 2.0**. `silero_vad.onnx` is downloaded at runtime from the upstream TinyASR repository and is not bundled in this repository.

## License & AI Policy
- Nava is licensed under **GNU AGPL-3.0** (`AGPL-3.0-only`). See [LICENSE](LICENSE) for the full text.
- See [AI-POLICY.md](AI-POLICY.md) for the separate EU DSM Directive Article 4(3) Text and Data Mining (TDM) rights reservation and AI training/evaluation policy.

## Other Docs
- [Contributing](CONTRIBUTING.md)
- [Security Policy](SECURITY.md)
- [Code of Conduct](CODE_OF_CONDUCT.md)
