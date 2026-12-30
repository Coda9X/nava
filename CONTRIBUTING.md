# Contributing to Nava

Thanks for checking out Nava. Issues, bug reports, and pull requests are welcome.

## Reporting Bugs
Open an issue on GitHub and include:
- Windows version (e.g., Windows 10 / 11)
- App version and whether you used the installer or portable build
- Steps to reproduce the problem (and any relevant log or screenshot)

## Making Changes
1. Fork the repository and create a branch from `main`.
2. Keep pull requests focused on a single fix or feature.
3. Make sure the project builds cleanly before opening a PR:
   ```powershell
   npm ci
   npm run tauri build
   ```
4. By submitting a pull request, you agree that your contribution will be licensed under **GNU AGPL-3.0**.
