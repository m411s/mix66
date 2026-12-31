# Deployment

## Linux

Install current stable Rust and a native linker. The binary links to
`libasound.so.2` and requires a kernel exposing the Scarlett mixer controls.
Run as the desktop user with permission to read the sound card.

```sh
cargo build --release --locked
./target/release/scarlett-rs --probe
./target/release/scarlett-rs
```

If detection fails, check that exactly one supported device appears in
`/proc/asound/cards`. The probe does not need a graphical session.
On desktops with a StatusNotifier host use the tray menu to quit. In hardware
mode **Start at login** creates an XDG autostart entry pointing to the
currently running binary with `--tray`. Enable it from a stable installation
path. Toggle it off and on again after moving the binary. The Rust entry is
independent of any Python launcher. Keep only one controller active.

## Moving an existing installation

Before changing paths, quit the mixer and back up the existing configuration.
Under `$XDG_CONFIG_HOME` (normally `~/.config`), move the previous GTK and
egui settings directories to `scarlett-rs` and `scarlett-rs-egui` respectively.
Keep per-device startup and recovery files with the matching frontend.
Use `scarlett-shared` for the shared appearance and lock directory across all
three apps. Preserve any existing destination and check it before merging.
Update desktop and login entries to point at the new executables.

## GTK 4

On Ubuntu 24.04 or later, install `libgtk-4-dev` and `pkg-config`. GTK 4.12
or later is required. GTK 4 is the default Linux frontend.

```sh
cargo build --locked --release -p scarlett-rs
./target/release/scarlett-rs --simulate 6i6-gen2
./target/release/scarlett-rs
```

Use `--tray` to start hidden when a tray host is available. The GTK window and
tray can run alongside the egui frontend. Enable writes in one app at a time.
To exercise native widgets with simulated devices on a graphical desktop run
`cargo test --locked -p scarlett-rs native_views -- --ignored`.
Build the alternative egui binary with `cargo build --locked --release -p scarlett-rs-egui`.
Run `./target/release/scarlett-rs-egui`. This option does not require GTK development packages.

## Releases

This prototype runs from source. Before distributing binaries, review
third-party notices including the bundled egui fonts. Use the workspace
version and a matching vX.Y.Z tag for releases. Record changes in the
[changelog](../CHANGELOG.md).

## Control validation

Use `./target/release/scarlett-rs --simulate` to exercise the UI with synthetic
signals. Use the desktop user for hardware access. Live mode needs write
permission on the sound card control device. No installation is required.

With a Scarlett attached, this optional check prepares values in local
ALSA buffers using a read-only handle. It checks names, types and ranges,
then verifies the hardware snapshot is unchanged.

```sh
cargo test -p scarlett-rs-core validate_read_only_control_layout -- --ignored --nocapture
```

This does not validate physical writes or audibility. Hardware writes
require a separate supervised test. Closing the app does not undo edits.
