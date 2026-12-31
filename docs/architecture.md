# Architecture

[Core](../crates/scarlett-rs-core/src/lib.rs) defines the device snapshot and
backend contract. [Mixer](../crates/scarlett-rs-core/src/mixer.rs) translates
edits into validated changes. It maintains logical fader values separately
from the effective gains under mute and solo. It compares the actual device
with its prior snapshot before writing, applies attenuations before boosts
and checks the result. Changes span several ALSA operations and cannot
exclude concurrent writes between the check and the last operation.
Failures do not trigger automatic replay.

[Linux](../crates/scarlett-rs-core/src/linux.rs) identifies one USB model 1235:8203
and opens its control handle read-only. Arming verifies the card index
and USB bus address before and after reopening. The code checks control
type, count, permissions, ranges and source names. No PCM stream is opened.

[Simulator](../crates/scarlett-rs-core/src/simulator.rs) applies the same control
changes in memory. Its deterministic synthetic amplitudes exercise routing,
pad, mixing and the meter display. They do not emulate analogue circuitry.

[Session](../crates/scarlett-rs-desktop/src/session.rs) owns the backend on a worker
thread. The GUI and worker exchange a single command and its resulting
snapshot under a mutex and condition variable. The worker samples meters
every 40 ms while idle and checks external changes every 500 ms. It retries
lost connections after two seconds. Meters follow analogue outputs, digital outputs, mixer slots and USB capture channels.

## Desktop frontends

The egui and GTK binaries use one implementation of session management,
tray actions, translations, settings and recovery. Each process has its own
worker. GTK signals enqueue events on the main thread. Only the worker
owns the backend. Meter refreshes update existing widgets with callbacks
guarded against accidental writes. The GTK routing preview remains local
until the user confirms it. A new session generation clears stale previews.

## Device profiles

The [profile registry](../crates/scarlett-rs-core/src/profile.rs) derives sources,
destination ranges, stereo pairs and matrix sizes at runtime from each
model's port counts. The counts follow the base-rate entries in the
[Linux Scarlett driver](https://github.com/torvalds/linux/blob/master/sound/usb/mixer_scarlett2.c).
New models start in simulation. Verify controls and meter order against
real hardware before adding a USB ID to the hardware allowlist. A simulator
profile cannot grant hardware access. Each model change creates a new
backend and invalidates the previous routing draft.
