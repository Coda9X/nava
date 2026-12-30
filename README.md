# Nava

[فارسی](README.fa.md)

**Nava** is a lightweight, offline desktop app for Windows built with Tauri v2 and Rust. It handles local speech recognition (ASR) and audio recording directly on your machine—no cloud upload, no account, and no internet connection required after you have the model.

> **Status:** Early release (`v0.1.1`). Text-to-Speech (TTS) and voice cloning are planned for future versions.

## What it does
- Runs speech-to-text completely offline on Windows.
- Captures audio from your microphone or system audio (loopback) and saves local WAV recordings for review.
- Includes a library view to browse and manage recorded clips and settings.
- Sits quietly in the system tray when closed and uses minimal background resources.
- Built with an RTL-friendly Persian interface.

## Getting Started
1. Go to the [Releases](https://github.com/Coda9X/nava/releases) page.
2. Download either the installer (`Nava_..._x64-setup.exe`) or the standalone portable binary (`Nava-portable.exe`).
3. Run the app. Windows may show an **Unknown Publisher** warning until code signing is set up; you can verify the download checksum if provided on the release page.

## Building from Source
Requirements: [Rust](https://www.rust-lang.org/), [Node.js](https://nodejs.org/), and the Tauri v2 Windows prerequisites.

```powershell
git clone https://github.com/Coda9X/nava.git
cd nava
npm ci
npm run tauri build -- --features hardened
```

## Credits
Special thanks to **Dmytro Karaush (`dkaraush`)** and **Telegram Messenger** for open-sourcing **TinyASR**:
- GitHub: [dkaraush/tinyasr](https://github.com/dkaraush/tinyasr)
- Hugging Face: [TelegramMessenger/TinyASR](https://huggingface.co/TelegramMessenger/TinyASR)

## License & AI Policy
- Licensed under **GNU AGPL-3.0**. See [LICENSE](LICENSE) for the full text.
- Please read [AI-POLICY.md](AI-POLICY.md) regarding our reservation of rights for Text and Data Mining (TDM) and AI model training/evaluation.

## Other Docs
- [Contributing](CONTRIBUTING.md)
- [Security Policy](SECURITY.md)
- [Code of Conduct](CODE_OF_CONDUCT.md)
