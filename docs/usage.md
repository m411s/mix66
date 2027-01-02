# Using scarlett-rs

GTK 4 is the default Linux application. For egui, add `-p scarlett-rs-egui` after `cargo run`.
Both frontends remember the last hardware tab. Settings and monitor volume open
in separate windows. Use **Settings → Diagnostics** or `--probe` for a read-only
summary of sync, meter count, output routing, gain and mute.

## Choose a mode

- **Simulator** runs with `cargo run --locked -- --simulate`. Its generated
  meters respond to routing and mix levels. No sound is generated. The
  simulator never opens the Scarlett and resets when the process exits.
- **Read only** is the default for hardware. Connect exactly one supported
  interface. The window continues to follow device changes.
- **Live** can be enabled by choosing **Enable controls** and confirming. Lower your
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

Select the dB value and type a level. Press Enter to confirm. Mix levels
use 0.5 dB steps and output levels use 1 dB steps. The arrows step through
the input bank while both monitor channels stay visible. The mixer displays
active sources during routing previews. Resolve a pending source change
before editing the corresponding fader.

Use Ctrl+1 through Ctrl+8 to select tabs in display order and Ctrl+, for settings.

The two monitor strips stay on the right. When inputs overflow, scroll
horizontally or use the arrow buttons below the input bank. Teal marks
analogue inputs, violet marks USB playback and coral marks monitors.
The scale beside each fader shows gain in dB. The segmented meter and
the separate dBFS readout show signal level. The horizontal marker
holds the recent peak.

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

On Linux, the app saves the logical levels during mute or solo when it
can identify the device. On reconnection it accepts them only for the
same unit with matching routes, mix gains and output mutes. Loading
this record never writes to hardware. Review levels before clearing
isolation, especially if other controllers have been used. **Clear isolation before
exiting or unplugging.** Hardware settings can outlive the process. Closing
with isolation active, losing the device or reloading after a conflict can
leave lowered gains on the interface. The original values cannot be recovered
from the lowered hardware gains alone. Stereo links are inferred on startup
from equal gains and hard left/right routing. Asymmetric or silent pairs
may reopen as separate channels.

## Outputs and routing

Choose **OUT 1 + 2 · Stereo** in Mixer, Monitors or Outputs. Use the single
monitor fader to move both by the same number of dB. The mixer keeps
separate left and right meters. One **M** button mutes both channels, and
one **S** button toggles solo for both without affecting other output pairs. The pair stops when
either channel reaches its limit. Uncheck the box for independent gains.
Toggling the link does not change gain, routing, mute or solo. Other output
pairs stay independent. The master trim and tray always adjust both monitors.
The app saves the link locally. If Rust settings are absent, it reads the
initial preference from the Python mixer when available.
The 6i6 and 8i6 share these with headphones 1. The 18i8 has separate
monitor outputs and two headphone pairs.
The Outputs tab controls individual gains and mutes. Solo on an output
affects only its partner. Meter levels are upstream of analogue attenuation.

The Routing tab stages changes for the current analogue outputs, digital
outputs, mixer inputs and USB capture channels. Check the current
and proposed sources before **Apply**. Clear isolation before
changing mixer sources. Mix buses cannot feed mixer inputs. Changes to a
slot's source retain that slot's gain settings across all mixes.

If another controller changes a setting, inspect the status message and
reload if requested. ALSA writes are sequential. After an interrupted edit,
verify hardware levels and routing before resuming.


## Monitoring and matrix

**Monitors** shows IN 3/4 against OUT 1/2 and the direct sends to A/B.
Check the output sources before expecting this mix on the monitors.
Use **Inputs** or the buttons above the mixer to switch each analogue
pair between two centred mono strips and linked stereo. The **Channels**
menu can group compatible USB and digital channels without altering levels.

**Matrix** and **Monitors** change send levels immediately in live mode.
Source changes stay in the preview. Apply or discard a pending source
before editing its send in the matrix. Monitors also offers OUT 1/2 routing. Changing an
individual send splits a linked pair in that mix. **USB recording** edits
the capture routes without starting a recording or changing PipeWire.
**Outputs** includes analogue and digital routing. All these views share
one preview. Review the old and new values with **Apply**, or **Discard**
the preview. Mixer faders and switches remain immediate in live mode.
The peak marker in the meters holds for 0.85 seconds.

## Desktop

Use **Settings** for German or English, system/light/dark appearance
and red, white or system speaker tray icons. Changes save immediately.
Under **Colour scheme**, select **Scarlett Red** (default) or **Graphite**.
The scheme changes accents independently of the theme and tray icon.
Level meters, mute and solo retain their signal colours.
On a StatusNotifier desktop, closing the window hides it. Choose **Quit**
from the tray to exit. Without a tray, closing the window exits the app.

- Start hidden with `cargo run --locked -- --tray`. The app opens a
  window instead if no tray host is available.
- Use **Monitor volume** for a compact linked slider. Scrolling over
  the icon changes both monitors by 1 dB per event. Middle-click toggles
  mute for OUT 1/2 and clears solo on this pair. Gesture support depends
  on the desktop. These controls also affect headphones 1 on the 6i6.
- Hardware defaults to read-only, including at login. A locked tray
  gesture opens the enable dialog. It does not replay the gesture.
- The simulator has its own tray and never enables login startup.

## Running multiple frontends

Enable **Share language, theme, colour scheme and tray icon** in each participating app.
The first app seeds the shared preferences. Others adopt them on opt-in.
Monitor linking, device access, startup and last tab remain local.

The updated GTK, egui and local Python builds coordinate hardware writes
through an advisory file lock. During mix isolation, clear mute and solo
in the controller that activated them before editing in another app.
Other ALSA software and older builds can bypass the lock. Recovery data
is local to each frontend. After a crash, reopen the same frontend and
check levels before continuing.

## Automatic control at startup

In hardware mode open **Settings** and select **Automatically enable
controls for this device at startup**. The setting applies from the next
launch, including login and tray startup. It affects only the identified
unit. Uncheck it to return to read-only startup. Use **Lock** to stop
live control in the current session.

The first successful device connection checks the saved preference and
the current mixer state before enabling controls. No levels or routes are
written at startup. Reloading, reconnecting or failing the check returns
to read-only mode. The probe always stays read-only.
