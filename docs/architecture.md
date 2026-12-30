# Architecture

[Core](../crates/mix66-core/src/lib.rs) defines the device snapshot and
backend contract. [Mixer](../crates/mix66-core/src/mixer.rs) translates
edits into validated changes. It maintains logical fader values separately
from the effective gains under mute and solo. It compares the actual device
with its prior snapshot before writing, applies attenuations before boosts
and checks the result. Changes span several ALSA operations and cannot
exclude concurrent writes between the check and the last operation.
Failures do not trigger automatic replay.

[Linux](../crates/mix66-core/src/linux.rs) identifies one USB model 1235:8203
and opens its control handle read-only. Arming verifies the card index
and USB bus address before and after reopening. The code checks control
type, count, permissions, ranges and source names. No PCM stream is opened.

[Simulator](../crates/mix66-core/src/simulator.rs) applies the same control
changes in memory. Its deterministic synthetic amplitudes exercise routing,
pad, mixing and the meter display. They do not emulate analogue circuitry.

[Session](../crates/mix66-gui/src/session.rs) owns the backend on a worker
thread. The GUI and worker exchange a single command and its resulting
snapshot under a mutex and condition variable. The worker samples meters
every 40 ms while idle and checks external changes every 500 ms. It retries
lost connections after two seconds. Meter order is four analogue outputs,
two digital outputs, 18 mixer slots and six USB capture channels.
