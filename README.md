# Mix 6i6

A Linux mixer for the Focusrite Scarlett 6i6 (2nd Gen), built with Rust and egui.

![Mixer running with synthetic signals](docs/simulator.png)

## Status

Early prototype. **Hardware starts read-only by default.** The simulator provides a working
mixer without opening an audio device. Live ALSA writes are experimental.
The 8i6 Gen 3 and 18i8 Gen 2 are available as [simulator profiles](docs/usage.md#device-profiles).
Use one active controller at a time and lower the monitor and headphone
levels before enabling live control. This project is independent of Focusrite.

## Quick start

Use current stable Rust on a Linux desktop with OpenGL and the ALSA runtime.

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
and a system, dark or light appearance. See [desktop controls](docs/usage.md#desktop).

## Development

The [core](crates/mix66-core) owns the mixer model, simulation and ALSA access.
The [GUI](crates/mix66-gui) renders the same controls for both backends.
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
