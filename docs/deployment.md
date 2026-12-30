# Deployment

## Linux

Install current stable Rust and a native linker. The binary links to
`libasound.so.2` and requires a kernel exposing the Scarlett mixer controls.
Run as the desktop user with permission to read the sound card.

```sh
cargo build --release --locked
./target/release/mix66 --probe
./target/release/mix66
```

If detection fails, check that exactly one supported device appears in
`/proc/asound/cards`. The probe does not need a graphical session.
Close the window to stop monitoring. There is no service or autostart entry.

## Releases

This prototype runs from source. Before distributing binaries, review
third-party notices including the bundled egui fonts. Use the workspace
version and a matching vX.Y.Z tag for releases. Record changes in the
[changelog](../CHANGELOG.md).
