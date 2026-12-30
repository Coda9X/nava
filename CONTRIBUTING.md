# Contributing to Nava

Issues, bug reports, and pull requests are welcome.

## Reporting Bugs
Open an issue on GitHub and include:
- Windows version and build number (especially for audio loopback issues)
- App version and whether you used the NSIS installer or `Nava-portable.exe`
- Capture source (microphone or desktop loopback) and model filename (e.g. `fa.tzf`)
- Steps to reproduce, plus any relevant log or exported diagnostic report

## Making Changes
1. Fork the repository and create a branch from `main`.
2. Keep pull requests focused on a single fix or feature.
3. Run checks before opening a PR:
   ```powershell
   npm ci
   cargo test --manifest-path src-tauri/Cargo.toml
   .\nava.ps1 -DisableDevTools
   ```
   (Use `npm run tauri build -- --features hardened` if you prefer invoking Tauri directly.)
4. By submitting a pull request, you agree that your contribution will be licensed under **GNU AGPL-3.0** (`AGPL-3.0-only`).
