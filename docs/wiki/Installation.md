# Installation

Fastest path: [docs/SETUP.md](https://github.com/RustChrome/RustChrome/blob/development/docs/SETUP.md)
has one-command installers for both platforms (with SHA-256 verification).

## Windows 10 / 11 (portable, x64 and ARM64)

1. Download `rustchrome-0.2.5-x86_64-windows.zip` (x64) or
   `rustchrome-0.2.5-aarch64-windows.zip` (Windows 11 ARM64) from the
   [release](https://github.com/RustChrome/RustChrome/releases/latest).
2. Verify it (below).
3. Unzip anywhere and run `rustchrome.exe`.

Nothing is installed, nothing is written to the registry, there is no uninstaller —
delete the folder when you are done. The build links a static C runtime, so no
Visual C++ redistributable is needed.

**Requires the Microsoft Edge WebView2 Runtime.** It is a shared Windows component,
not the Edge browser; Edge does not need to be installed. It ships with Windows 11
and current Windows 10. If it is missing, run
`scripts\setup-windows.ps1 -InstallWebView2` or install Microsoft's Evergreen
bootstrapper from <https://developer.microsoft.com/microsoft-edge/webview2/>.

## Linux x86_64

```bash
sha256sum -c rustchrome-0.2.5-x86_64-linux.tar.gz.sha256
tar xzf rustchrome-0.2.5-x86_64-linux.tar.gz
cd rustchrome-0.2.5-x86_64-linux
./rustchrome
```

Requires GTK3 and WebKitGTK 4.1:

```bash
# Debian / Ubuntu
sudo apt install libgtk-3-0 libwebkit2gtk-4.1-0
# Arch
sudo pacman -S gtk3 webkit2gtk-4.1
# Fedora
sudo dnf install gtk3 webkit2gtk4.1
```

There is no `.deb`, `.rpm`, Flatpak or AppImage yet. It is a tarball.

## Verify the download

```bash
sha256sum -c rustchrome-0.2.5-x86_64-linux.tar.gz.sha256
```

```powershell
(Get-FileHash .\rustchrome-0.2.5-x86_64-windows.zip -Algorithm SHA256).Hash.ToLower()
# or: rustchrome-0.2.5-aarch64-windows.zip (ARM64)
# compare with the first field of the .sha256 file next to it
```

Each release lists its checksums in the release notes and on the assets themselves.

## Environment variables

| Variable | Effect |
| --- | --- |
| `RUSTCHROME_START_URL` | comma-separated URLs to open instead of the start page |
