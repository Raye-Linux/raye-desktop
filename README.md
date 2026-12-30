# Raye Desktop

The standalone desktop environment of Raye Linux: taskbar, Start, quick settings, clock, tray, clipboard history, notifications, and wallpaper in one lightweight Wayland shell of our own.

The core logic and Wayland/D-Bus protocols are written in **Rust**, the UI host in **Qt Quick (`LayerShellQt`)**, and the Wayland compositor is **`labwc`** (wlroots).

## Architecture

- **`core/` (Rust)**: `labwc` window management (`zwlr_foreign_toplevel_management_v1`), multi-monitor output tracking, native `show_desktop`, Wayland clipboard manager (`ext_data_control_v1` + `zwlr_data_control_v1` fallback), desktop icon placement, XDG application index, native StatusNotifier watcher, tray menus and notification server.
- **`host/` (C++ / Qt Quick)**: lightweight layer-shell windows loading the Raye views (`raye-shell`) and exposing `org.raye.Desktop` over D-Bus (`--toggle`, `--activate-task`, `--osd`).
- **`data/` (`labwc` & session)**: standalone Wayland session (`raye-desktop-session`), `labwc` configuration (`rc.xml` with zero-flicker output settings, centered placement, Windows-style Raye shortcuts, and window rules), and `RayeNight` / `RayeDay` window themes.

## Session services

The shell owns `org.freedesktop.Notifications` and provides `org.kde.StatusNotifierWatcher` on the session bus.
An existing watcher keeps its name until it exits. The application index searches XDG application directories in order.
GIO launches the original desktop entries, actions and URLs. The desktop terminal shortcut uses Debian’s `x-terminal-emulator`.

The clock and quick settings share notification history and Do Not Disturb. The shell keeps up to 200 entries in
`$XDG_STATE_HOME/raye-desktop/notifications.json` (normally under `~/.local/state`). This private file contains
notification text. Transient notifications stay in memory. Clearing history removes the saved entries.
The native views and the compatibility types used by raye-shell API 2 read the same Rust state.
Removable drives come from UDisks2 through the Rust core.

## Building & Testing

```bash
export TMPDIR=/var/tmp CARGO_TARGET_DIR=/var/tmp/raye-desktop-target
build=/var/tmp/raye-desktop-build
cmake -S . -B "$build" -G Ninja -DBUILD_TESTING=ON
cmake --build "$build" -j4
QT_QPA_PLATFORM=offscreen dbus-run-session ctest --test-dir "$build" --output-on-failure
```

To run only the Rust core tests:

```bash
cargo test --locked --manifest-path core/Cargo.toml
cargo clippy --locked --manifest-path core/Cargo.toml --all-targets -- -D warnings
```

## Packages & Links

- Package: `raye-desktop-preview`
- Map of Raye repositories: [github.com/Raye-Linux](https://github.com/Raye-Linux)
- Contributing: [CONTRIBUTING.md](CONTRIBUTING.md)
- Community: `#development` on [Discord](https://discord.gg/rayelinux)
- Issues: [GitHub Issues](https://github.com/Raye-Linux/raye-desktop/issues)

Licence: GPL-3.0. Every author and licence is listed in `debian/copyright`.

Website: https://www.rayelinux.com
