# Mix 6i6

An independent, read-only Linux monitor for the Focusrite Scarlett 6i6 (2nd Gen).
The Rust application uses egui with eframe and reads Linux ALSA controls directly.
It is not affiliated with or endorsed by Focusrite.

## Run

Use a current stable Rust toolchain, a Linux desktop with OpenGL, the ALSA
runtime library (`libasound.so.2`) and a kernel that exposes the Scarlett mixer.
Connect one supported device (USB model ID `1235:8203`). Run as your desktop user.

```sh
cargo run --locked -- --probe
cargo run --locked
```

The probe prints sync and output settings, then exits. The GUI retries the
connection every two seconds. It opens the ALSA control device read-only,
does not open a recording stream and does not install an autostart entry.

- **Levels** shows four analogue inputs and four monitor outputs. Meters show
  signal before analogue output attenuation. An input without a mapped
  destination displays “No route” instead of silence.
- **Mixer** shows occupied slots, their source meters and left/right gains
  for A/B through I/J. These are hardware values. A channel reduced to
  minimum by another controller may be muted or excluded by solo.
- **Routing** lists all 30 meter destinations, including S/PDIF and USB capture.

The UI targets a 40 ms meter sampling interval and refreshes routing every
500 ms. Multiple viewers may compete for hardware peak readings.

## Development

```sh
cargo fmt --check
cargo test --locked
cargo clippy --locked --all-targets -- -D warnings
```

The tests do not require hardware. The Linux implementation in
`src/linux.rs` owns the ALSA handles on a background thread. The UI consumes
snapshots through the backend interface in `src/main.rs`.
Windows and macOS backends, hardware writes, tray controls and localisation
are outside this first milestone. Keep existing controllers available for edits.

## Distribution

This repository contains original source and a dependency lockfile. No
project licence has been selected yet. Before distributing builds, review
the notices for the selected dependencies, including the bundled egui fonts.
