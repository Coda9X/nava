# Nava

[فارسی](README.fa.md)

Nava is a lightweight, offline speech-to-text app for Windows built with Tauri v2 and Rust. It uses TinyASR and Silero VAD to run live dictation and audio file transcription locally—no cloud, no account, and no internet needed after downloading a model.

> Early release (`v0.1.1`). Text-to-Speech (TTS) and voice cloning are planned for future updates.

## Features
- **Offline speech recognition:** Runs TinyASR with Silero VAD on your CPU with configurable thread count and model caching.
- **Floating dictation bar (`Nava Bar`):** Always-on-top overlay that doesn't steal focus. Supports free placement and edge-docking, adjustable scale (`70%`–`150%`) and corner radius, sound cues, mic/model switchers, mute, and window lock.
- **Global hotkey typing:** Press `CommandOrControl+Shift+Space` (default) to start or stop dictation. Types straight into the active or locked window, automatically falling back to clipboard paste for Unicode text like Persian.
- **Playground (live & files):** Transcribe live mic input or local audio files (`mp3`, `ogg`, `opus`, `m4a`/`mp4`, `aac`, `wav`/`pcm`). Includes a fast direct path for 16 kHz mono WAV files.
- **Recording & Library:** Record microphone or system audio (loopback) with adjustable mic gain (`0.5x`–`3.0x`) and optional monitoring. Recordings are saved as 16 kHz mono WAV files in the Library view.
  - *Note:* Per-window loopback checks for Windows build 20348+, but currently still captures the default desktop output rather than isolating a single app.
- **Model manager:** Pulls the catalog from Hugging Face with GitHub as fallback, supports system proxy toggle, downloads/extracts `.gz` models (plus `silero_vad.onnx`), and lets you import local `.gz`/`.tzf`/`.onnx` files. Models are validated in a separate subprocess before use.
- **Interface & tray:** Six RTL Persian views (Dashboard, Playground, Library, Models, Settings, Info/Stats) with dark and light themes. Closing the main window keeps Nava running in the system tray (Show / Hide and Quit).
- **Update check & hardened builds:** Checks GitHub Releases (`latest.json`, Minisign signature) for new versions and notifies you (in-place auto-install isn't hooked up yet). Building with `--features hardened` disables WebView2 DevTools, default context menus, and browser shortcuts.

## Local Data
Everything is stored in `%APPDATA%\Nava\`:
- `config.json` — app and floating bar settings
- `models\` — installed `.tzf` models and `silero_vad.onnx`
- `recordings\` — saved 16 kHz mono WAV clips (if recording is enabled)

## Download & Run
1. Grab the latest build from [Releases](https://github.com/Coda9X/nava/releases): either the installer (`Nava_<version>_x64-setup.exe`, current-user) or the standalone executable (`Nava-portable.exe`).
2. Run it. Windows may show an **Unknown Publisher** warning until code signing is set up.
3. Open the **Models** tab and download a language model (e.g. `fa.tzf`) plus `silero_vad.onnx`, or import them from disk.

## Build from Source
You need [Rust](https://www.rust-lang.org/), [Node.js](https://nodejs.org/) (v20 in CI), and the Tauri v2 Windows prerequisites (MSVC build tools and WebView2).

```powershell
git clone https://github.com/Coda9X/nava.git
cd nava
npm ci
npm run tauri build -- --features hardened
```

Or use the helper script:

```powershell
# Build both installer and dist\Nava-portable.exe
.\nava.ps1

# Hardened build (disables WebView2 DevTools and context menus)
.\nava.ps1 -DisableDevTools

# Build only one target
.\nava.ps1 -Target portable -DisableDevTools
.\nava.ps1 -Target installer -DisableDevTools
```

## Credits
Thanks to **Dmytro Karaush (`dkaraush`)** and **Telegram Messenger** for creating and open-sourcing **TinyASR**:
- GitHub: [dkaraush/tinyasr](https://github.com/dkaraush/tinyasr)
- Hugging Face: [TelegramMessenger/TinyASR](https://huggingface.co/TelegramMessenger/TinyASR)

TinyASR is licensed under **Apache-2.0**. `silero_vad.onnx` is downloaded at runtime from the upstream repository and isn't bundled here.

## License & Docs
- **License:** [GNU AGPL-3.0](LICENSE) (`AGPL-3.0-only`)
- **AI & TDM Policy:** [AI-POLICY.md](AI-POLICY.md)
- **Contributing:** [CONTRIBUTING.md](CONTRIBUTING.md)
- **Security:** [SECURITY.md](SECURITY.md)
- **Code of Conduct:** [CODE_OF_CONDUCT.md](CODE_OF_CONDUCT.md)
