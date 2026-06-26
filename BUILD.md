# Build Instructions

This guide covers how to set up the development environment and build **Kelva Handy** from source across different platforms. Kelva Handy is a fork of [Handy by cjpais](https://github.com/cjpais/Handy).

## Prerequisites

### All Platforms

- [Rust](https://rustup.rs/) (latest stable)
- [Bun](https://bun.sh/) package manager
- [Tauri Prerequisites](https://tauri.app/start/prerequisites/)

### Platform-Specific Requirements

#### macOS

- Xcode Command Line Tools
- Install with: `xcode-select --install`

##### Intel Mac (x86_64)

Prebuilt ONNX Runtime binaries are not available for Intel Macs. Install ONNX Runtime via Homebrew and link dynamically:

```bash
brew install onnxruntime
ORT_LIB_LOCATION=$(brew --prefix onnxruntime)/lib ORT_PREFER_DYNAMIC_LINK=1 bun run tauri dev
```

The same environment variables apply for production builds:

```bash
ORT_LIB_LOCATION=$(brew --prefix onnxruntime)/lib ORT_PREFER_DYNAMIC_LINK=1 bun run tauri build
```

#### Windows

- **Rust** (stable, MSVC toolchain): install via [rustup](https://rustup.rs/). After installation run `rustup default stable-msvc`.
- **Visual Studio 2022** with the **"Desktop development with C++"** workload (provides the MSVC linker and Windows SDK). Visual Studio Build Tools 2022 also works.
- **Bun**: [https://bun.sh/](https://bun.sh/)
- **Vulkan SDK 1.4.309.0**: download from [https://vulkan.lunarg.com/](https://vulkan.lunarg.com/) and set the `VULKAN_SDK` environment variable to its install directory (e.g. `C:\VulkanSDK\1.4.309.0`).
- **cmake**: available via `winget install Kitware.CMake` or the Visual Studio installer.
- **Long paths**: enable Git long-path support once after installing Git:
  ```powershell
  git config --system core.longpaths true
  ```

> **WebView2**: pre-installed on Windows 10 1803+ and Windows 11. The Kelva Handy installer bootstraps it for end users automatically; you do not need to install it manually to build.

#### Linux

- Build essentials
- ALSA development libraries
- Install with:

  ```bash
  # Ubuntu/Debian
  sudo apt update
  sudo apt install build-essential libasound2-dev pkg-config libssl-dev libvulkan-dev vulkan-tools glslc libgtk-3-dev libwebkit2gtk-4.1-dev libayatana-appindicator3-dev librsvg2-dev libgtk-layer-shell0 libgtk-layer-shell-dev patchelf cmake

  # Fedora/RHEL
  sudo dnf groupinstall "Development Tools"
  sudo dnf install alsa-lib-devel pkgconf openssl-devel vulkan-devel \
    gtk3-devel webkit2gtk4.1-devel libappindicator-gtk3-devel librsvg2-devel \
    gtk-layer-shell gtk-layer-shell-devel \
    cmake

  # Arch Linux
  sudo pacman -S base-devel alsa-lib pkgconf openssl vulkan-devel \
    gtk3 webkit2gtk-4.1 libappindicator-gtk3 librsvg gtk-layer-shell \
    cmake
  ```

## Setup Instructions

### 1. Clone the Repository

```bash
git clone https://github.com/cybernexcorps/kelva-handy.git
cd kelva-handy
```

### 2. Install Dependencies

```bash
bun install
```

### 3. Download the VAD Model

The Silero VAD model is not included in the repository (it is gitignored). You must download it before building:

```bash
# From the repo root:
curl -L https://blob.handy.computer/silero_vad_v4.onnx \
  -o src-tauri/resources/models/silero_vad_v4.onnx
```

Verify the SHA-256 checksum before proceeding:

```bash
# Linux / macOS
sha256sum src-tauri/resources/models/silero_vad_v4.onnx
# Expected: a35ebf52fd3ce5f1469b2a36158dba761bc47b973ea3382b3186ca15b1f5af28

# Windows (PowerShell)
Get-FileHash src-tauri\resources\models\silero_vad_v4.onnx -Algorithm SHA256
# Expected: A35EBF52FD3CE5F1469B2A36158DBA761BC47B973EA3382B3186CA15B1F5AF28
```

The CI workflow (`build.yml`) performs this download and checksum verification automatically.

### 4. Start Dev Server

```bash
bun run tauri dev
```

### 5. Build for Production

```bash
bun run tauri build
```

This compiles a release binary and generates platform-specific bundles (deb, rpm, AppImage on Linux; dmg on macOS; NSIS installer on Windows).

#### Windows installer output

The installer is written to:

```
src-tauri/target/release/bundle/nsis/Kelva*-setup.exe
```

For ARM64 Windows, add the target first and pass `--target`:

```powershell
rustup target add aarch64-pc-windows-msvc
bun run tauri build -- --target aarch64-pc-windows-msvc
```

#### SmartScreen / unsigned binary note

The installer is **not Authenticode-signed**. Windows SmartScreen will show a warning on first run. Users can click **"More info → Run anyway"** to proceed. Code signing is disabled in CI (`sign-binaries=false`).

Auto-updater builds (`createUpdaterArtifacts=true`) additionally require a minisign private key via the `TAURI_SIGNING_PRIVATE_KEY` environment variable.

#### CI alternative

The GitHub Actions workflow (`.github/workflows/release.yml`, triggered via `workflow_dispatch`) builds installers for all platforms without a local toolchain. Use it for official releases.

## Linux Install (from source)

The raw binary (`src-tauri/target/release/handy`) cannot run standalone — it needs Tauri resource files (tray icons, sounds, VAD model) to be co-located at the expected path.

**Install from the deb bundle** (works on any Linux distro):

```bash
cd /tmp
ar x /path/to/Handy/src-tauri/target/release/bundle/deb/Handy_*_amd64.deb data.tar.gz
tar xzf data.tar.gz
sudo cp usr/bin/handy /usr/bin/
sudo cp -r usr/lib/Handy /usr/lib/
sudo cp -r usr/share/icons/hicolor/* /usr/share/icons/hicolor/
sudo cp usr/share/applications/Handy.desktop /usr/share/applications/
```

After subsequent rebuilds, only the binary needs re-copying:

```bash
sudo cp src-tauri/target/release/handy /usr/bin/
```

Resources only need re-copying if they change upstream (new icons, sounds, etc.).

## Troubleshooting

### AppImage build fails on Arch / rolling-release distros

`linuxdeploy` bundles its own `strip` binary which is too old to process system libraries built with newer toolchains on rolling-release distros (Arch, CachyOS, Manjaro, EndeavourOS).

The error from Tauri:

```
Bundling Handy_*_amd64.AppImage
failed to bundle project `failed to run linuxdeploy`
```

Tauri swallows the real linuxdeploy error. To see it, run linuxdeploy manually:

```bash
cd src-tauri/target/release/bundle/appimage
~/.cache/tauri/linuxdeploy-x86_64.AppImage --appimage-extract-and-run \
  --appdir Handy.AppDir --plugin gtk --output appimage
```

**Workaround:** The binary, deb, and rpm bundles all build fine — only the AppImage step fails. To skip it:

```bash
bun run tauri build -- --bundles deb
```

Then install using the deb extraction method above.
