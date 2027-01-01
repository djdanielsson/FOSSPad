# Installation

FOSSPad provides pre-built binary archives for macOS, Linux, and Windows. Download the latest from the [Releases page](https://github.com/djdanielsson/FOSSPad/releases) or from CI artifacts on the [Actions tab](https://github.com/djdanielsson/FOSSPad/actions).

Release archives contain the raw `fosspad` executable — there are no OS installers (`.dmg`, `.deb`, `.AppImage`, `.msi`, `.exe`). Extract the archive and run the binary from anywhere, or place it on your `PATH`.

---

## macOS (Apple Silicon)

**Archive:** `FOSSPad-<version>-macOS-arm64.tar.gz`

```bash
tar -xzf FOSSPad-<version>-macOS-arm64.tar.gz
./fosspad
```

To install system-wide, move the binary to `/usr/local/bin` or `/Applications` and run it from
there.

### Remove Quarantine

Release binaries are not signed or notarized with an Apple Developer certificate. If macOS blocks
the binary on first launch, remove the quarantine attribute:

```bash
xattr -d com.apple.quarantine ./fosspad
```

Alternatively, right-click the binary in Finder → Open, then confirm. You only need to do this once.

---

## Linux

**Archives:**

- `FOSSPad-<version>-Linux-x64.tar.gz`
- `FOSSPad-<version>-Linux-arm64.tar.gz`

```bash
tar -xzf FOSSPad-<version>-Linux-x64.tar.gz
./fosspad
```

You can move the binary anywhere, for example to `~/.local/bin/fosspad`.

### Runtime Libraries

Rune loads keyboard and windowing libraries at runtime. Install them if the app does not start:

| Distro | Packages |
| --- | --- |
| Ubuntu / Debian | `sudo apt-get install libxkbcommon0 libwayland-client0` (plus `libxkbcommon-x11-0` and `mesa-vulkan-drivers` for X11 or software Vulkan) |
| Fedora | `sudo dnf install libxkbcommon wayland-client` |
| Arch | `sudo pacman -S libxkbcommon wayland` |

---

## Windows

**Archive:** `FOSSPad-<version>-Windows-x64.zip`

1. Extract `fosspad.exe` from the zip.
2. Run `fosspad.exe` from the extracted folder, or move it to a folder on your `PATH`.

**Requirements:** Windows 10 or later.

---

## Building from Source

If no binary matches your platform, build from source with [Rust](https://rustup.rs) 1.99 or newer:

```bash
git clone https://github.com/djdanielsson/FOSSPad.git
cd FOSSPad
cargo build --release
# Binary: target/release/fosspad (fosspad.exe on Windows)
```

Or install directly into Cargo's bin directory:

```bash
cargo install --path .
```

See [development.md](development.md) for system prerequisites and headless verification commands.

---

## Verifying Downloads

All release assets are built by GitHub Actions from the public source. You can compare file hashes
against the CI logs if you want to verify integrity.

## Updating

FOSSPad does not auto-update. To update, download the new version from the Releases page and
replace the existing binary. Your workspace data is stored separately and will not be affected.

## Uninstalling

Delete the `fosspad` binary. Your workspace folder and notes are independent of the application
and will remain on disk.
