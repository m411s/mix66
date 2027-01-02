# scarlett-rs

A Linux mixer for the Focusrite Scarlett 6i6 (2nd Gen), built with Rust and GTK 4. An alternative egui frontend is available.

GTK 4 is the primary Linux frontend. See [scarlett-py](https://github.com/m411s/scarlett-py) for the Python edition.
The GTK executable is `scarlett-rs`. The alternative egui executable is `scarlett-rs-egui`.

![Mixer running with synthetic signals](docs/gtk-simulator.png)

## Status

Early prototype. **Hardware starts read-only by default.** The simulator provides a working
mixer without opening an audio device. Live ALSA writes are experimental.
The 8i6 Gen 3 and 18i8 Gen 2 are available as [simulator profiles](docs/usage.md#device-profiles).
Use one active controller at a time and lower the monitor and headphone
levels before enabling live control. This project is independent of Focusrite.

## Packages

[Release builds](https://github.com/m411s/scarlett-rs/actions/workflows/release.yml)
provide Linux ZIP, DEB and AppImage packages plus **simulator-only** Windows
ZIP and universal macOS DMG artifacts. See [package requirements](docs/deployment.md#releases).
The egui frontend asks before quitting from the tray and retries failed UI
sessions with a [bounded delay](docs/deployment.md#egui-session-recovery).

## Quick start

Use stable Rust, GTK 4.12 or later with development headers, pkg-config and the ALSA runtime.

```sh
cargo run --locked -- --simulate
cargo run --locked -- --probe
cargo run --locked
```

The first command runs the simulator. The second checks a connected device
without writing. The third starts the hardware UI with your saved startup preference.
See [setup](docs/deployment.md) and the [usage guide](docs/usage.md).

List models with `cargo run --locked -- --profiles`. Use the model picker
in simulation or pass a profile ID after `--simulate`.

The mixer includes direct monitoring, live matrix levels, staged routing,
peak meters and a Linux tray. In **Settings** choose German or English
and a system, dark or light appearance. Choose Scarlett Red (default) or Graphite independently. See [desktop controls](docs/usage.md#desktop).

Both frontends support [GitHub updates](docs/deployment.md#github-updates-in-030)
with optional background checks, release notes and verified downloads.

## Alternative egui frontend

![egui mixer with simulated channels](docs/simulator.png)

The [egui frontend](crates/scarlett-rs-egui) uses the same mixer, simulator
and hardware worker. Install GTK 4.12 or newer with development files and
pkg-config for the GTK build or full workspace checks. See [setup](docs/deployment.md#gtk-4).

```sh
cargo run -p scarlett-rs-egui --locked -- --simulate
cargo run -p scarlett-rs-egui --locked
```

The default `cargo run` launches GTK 4. Each frontend has separate startup permissions,
preferences, login entry, tray icon and recovery files.

## Development

The [core](crates/scarlett-rs-core) owns the mixer model, simulation and ALSA access.
The [desktop library](crates/scarlett-rs-desktop) supports [egui](crates/scarlett-rs-egui) and [GTK](crates/scarlett-rs).
See [architecture](docs/architecture.md), [roadmap](docs/roadmap.md) and
[changelog](CHANGELOG.md).

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
```

The default tests run without a sound card. The separate, ignored hardware
check is documented in [deployment](docs/deployment.md).

## Project information

[MIT licence](LICENSE) · [Privacy](PRIVACY.md) · [Security](SECURITY.md)
