# Using Mix 6i6

## Choose a mode

- **Simulator** runs with `cargo run --locked -- --simulate`. Its generated
  meters respond to routing and mix levels. No sound is generated. The
  simulator never opens the Scarlett and resets when the process exits.
- **Read only** is the default for hardware. Connect exactly one supported
  interface. The window continues to follow device changes.
- **Live** requires choosing **Enable controls** and confirming. Lower your
  monitor and headphone levels first. Avoid editing in another control app
  at the same time. **Lock** reopens the device read-only. Reconnection
  also resets write access.

## Device profiles

Use `cargo run --locked -- --profiles` to list built-in layouts. In simulation,
select a model next to the app title or start with a profile ID, for example
`cargo run --locked -- --simulate 8i6-gen3`. Switching resets the simulation,
clears staged routes and returns to mix A/B. An unknown ID fails without
opening hardware. Hardware mode automatically uses the verified USB profile.

| Profile | Analogue in / out | Slots | Mix pairs | Meter destinations | Access |
| --- | --- | --- | --- | --- | --- |
| `6i6-gen2` | 4 / 4 | 18 | 5 | 30 | Linux and simulator |
| `8i6-gen3` | 6 / 4 | 8 | 4 | 24 | Simulator only |
| `18i8-gen2` | 8 / 6 | 18 | 5 | 44 | Simulator only |

These are base-rate layouts. The simulator models the shared mixer controls,
not all device-specific features such as Air, phantom power or sample-rate changes.

## Mixer

Choose a mix pair. A strip corresponds to one mixer slot or a
linked pair. Use **Routing** to assign an input that has no strip. The
meters show source levels before the fader. Faders adjust the selected mix
from −80 to +12 dB in 0.5 dB steps. Double-click the pan slider or click
its value for centre. The 0 dB button resets the fader to unity gain.

- **Channels** links two uniquely assigned analogue, playback or digital
  sources. Linking places them left and right at the lower gain. Unlinking
  centres each source. Stereo balance attenuates one side.
- **Line/Inst** and **Pad** apply across all mixes on supported inputs.
  The 18i8 simulation also offers Pad on inputs 3 and 4.
- **M** lowers a strip to the hardware minimum. **S** isolates one or more
  strips within the mix. The latest choice on each strip takes precedence.
  Fader changes under mute or solo take effect when audible again.
- **Clear mix isolation** restores the underlying input gains and clears
  output solos. Explicit output mutes stay in place.

The app keeps temporary isolation gains in memory. **Clear isolation before
exiting or unplugging.** Hardware settings can outlive the process. Closing
with isolation active, losing the device or reloading after a conflict can
leave lowered gains on the interface. The original values cannot be recovered
from the lowered hardware gains alone. Stereo links are inferred on startup
from equal gains and hard left/right routing. Asymmetric or silent pairs
may reopen as separate channels.

## Outputs and routing

The linked monitor trim keeps the difference between outputs 1 and 2.
The 6i6 and 8i6 share these with headphones 1. The 18i8 has separate
monitor outputs and two headphone pairs.
The Outputs tab controls individual gains and mutes. Solo on an output
affects only its partner. Meter levels are upstream of analogue attenuation.

The Routing tab stages changes for the current analogue outputs, digital
outputs, mixer inputs and USB capture channels. Check the current
and proposed sources before **Apply routing**. Clear isolation before
changing mixer sources. Mix buses cannot feed mixer inputs. Changes to a
slot's source retain that slot's gain settings across all mixes.

If another controller changes a setting, inspect the status message and
reload if requested. ALSA writes are sequential. After an interrupted edit,
verify hardware levels and routing before resuming.
