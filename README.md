# Mix 6i6

A read-only Linux monitor for the Focusrite Scarlett 6i6 (2nd Gen), built with Rust and egui.

## Status

Early prototype. View live levels, inspect the five stereo mixes and trace
signals to their destinations. Use your existing controller for edits.
Mix 6i6 is independent of Focusrite and is not endorsed by the manufacturer.

## Quick start

Connect one Scarlett 6i6 Gen 2. Use a recent stable Rust toolchain, Linux
with ALSA and a Wayland or X11 desktop with OpenGL.

```sh
cargo run --locked -- --probe
cargo run --locked
```

See [setup](docs/deployment.md) and the [usage guide](docs/usage.md).

## Development

The [core](crates/mix66-core) handles the device and the [GUI](crates/mix66-gui)
renders snapshots. Read the [architecture](docs/architecture.md),
[roadmap](docs/roadmap.md) and [changelog](CHANGELOG.md).

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
```

## Project information

[MIT licence](LICENSE) · [Privacy](PRIVACY.md) · [Security](SECURITY.md)
