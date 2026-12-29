# Raye Desktop

The standalone desktop environment of Raye Linux: taskbar, Start, quick settings, clock, tray, clipboard history, notifications, and wallpaper in one lightweight Wayland shell of our own.

The core logic and Wayland/D-Bus protocols are written in **Rust**, the UI host in **Qt Quick (`LayerShellQt`)**, and the Wayland compositor is **`labwc`** (wlroots).

## Architecture

- **`core/` (Rust)**: `labwc` window management (`zwlr_foreign_toplevel_management_v1`), multi-monitor output tracking, native `show_desktop`, Wayland clipboard manager (`ext_data_control_v1` + `zwlr_data_control_v1` fallback), desktop icon placement, system tray (`StatusNotifierItem` / `dbusmenu`), and notification store.
- **`host/` (C++ / Qt Quick)**: lightweight layer-shell windows loading the Raye views (`raye-shell`) and exposing `org.raye.Desktop` over D-Bus (`--toggle`, `--activate-task`, `--osd`).
- **`data/` (`labwc` & session)**: standalone Wayland session (`raye-desktop-session`), `labwc` configuration (`rc.xml` with zero-flicker output settings, centered placement, Windows-style Raye shortcuts, and window rules), and `RayeNight` / `RayeDay` window themes.

## Building & Testing

```bash
cmake -S . -B build -G Ninja -DBUILD_TESTING=ON
cmake --build build
QT_QPA_PLATFORM=offscreen ctest --test-dir build --output-on-failure
```

To run only the Rust core tests:

```bash
cargo test --manifest-path core/Cargo.toml
```

## Packages & Links

- Package: `raye-desktop-preview`
- Map of Raye repositories: [github.com/Raye-Linux](https://github.com/Raye-Linux)
- Contributing: [CONTRIBUTING.md](CONTRIBUTING.md)
- Community: `#development` on [Discord](https://discord.gg/rayelinux)
- Issues: [GitHub Issues](https://github.com/Raye-Linux/raye-desktop/issues)

Licence: GPL-3.0. Every author and licence is listed in `debian/copyright`.

Website: https://www.rayelinux.com
