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

The **Release packages** workflow builds test artifacts, not public releases.
Run it manually or on a matching push. A version tag must equal the workspace
version prefixed with `v`. Download the three platform archives and the
SHA256SUMS artifact from the same run, extract them together and verify
with `sha256sum -c SHA256SUMS.txt`.

| Platform | Package | Frontend |
| --- | --- | --- |
| Linux x86-64 | ZIP, DEB, AppImage | GTK 4 and egui, ALSA and simulator |
| Windows x86-64 | ZIP | egui simulator only |
| macOS Apple Silicon and Intel | Universal DMG | egui simulator only |

Linux packages target Ubuntu 24.04 or a compatible system with GTK 4.12+,
ALSA and a desktop graphics stack. The AppImage relies on those host libraries.
Make it executable and run it normally for GTK or pass `--egui` first for
egui. If FUSE is unavailable, pass `--appimage-extract-and-run` first.
Use the installed DEB or extracted ZIP for login startup. Extract the Windows
ZIP before launching the executable. On macOS copy the app to Applications.
Windows binaries are unsigned. The macOS app is ad hoc signed, not notarized.

To reproduce the Linux packages, install Python 3, curl, squashfs-tools
and dpkg alongside the build prerequisites. Run
`cargo build --locked --release --workspace` then `python3 packaging/package.py`.
The script verifies the pinned AppImage runtime, includes crate and font
notices and probes the simulator. See the workflow for native Windows and
macOS commands. Review notices and platform signing before public distribution.

## egui session recovery

Choosing **Quit** in the tray opens a confirmation dialog even when the
mixer is hidden. **Keep open** cancels. Closing the main window hides it
when a tray host is available. On Linux, inspect standard error or
`journalctl --user -u scarlett-rs-egui` for a service of that name.

A small parent process watches the egui UI and starts it again with the
original arguments on failure. It retries after 2, 4 and 8 seconds, then
stops. A run of at least two minutes resets the budget. Confirmed exits and
Unix session termination (HUP, INT, TERM) do not restart the UI. Probes and
profile listings run directly. Restart uses normal startup permissions and
does not replay unsaved edits. The guard cannot recover if the entire
process group is stopped.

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

## GitHub updates

Open **Settings → Updates** or choose **Check for updates** from the Linux tray.
Each frontend checks the latest stable release of `m411s/scarlett-rs` after
one minute and then every four hours. Disable **Check automatically** per
frontend to use manual checks only. The settings button and tray menu indicate
a newer release. Expand **Release notes** to read the GitHub text.

**Update now** downloads the selected platform asset and verifies its SHA-256
against the release manifest and the GitHub asset digest when available.
Downloads run outside the mixer UI. Probes and version listings never check
GitHub. The updater rejects drafts, prereleases and downgrades.

- An extracted ZIP updates the current executable and keeps a sibling
  `.old` backup. Update GTK and egui separately when using both ZIP binaries.
  Cargo development builds must be updated from source.
- A writable AppImage is replaced as a single file for both frontends.
  Its previous version remains alongside it with the suffix `.old`.
- For DEB installations, the app opens the verified package in the desktop
  handler. Complete the upgrade in the system package manager. If necessary,
  open the DEB in the frontend's configuration directory under `downloads`.
- A writable installed macOS bundle is copied from the verified DMG and
  checked with codesign. The previous bundle is kept in an adjacent backup
  folder. Finder handles installations that cannot be replaced in place.

Choose **Restart now** only after installation is complete. Apply or discard
routing drafts and clear mixer isolation first. Updating leaves device access,
display preferences, monitor links and recovery files in place.

### Linux recovery from 0.3.1

Updates installed by version 0.3.1 or later from an extracted ZIP or a
writable AppImage keep an installation journal, a backup and its SHA-256
checksum alongside the executable. Leave these files together. The next
normal start recovers an interrupted swap. A supervised first launch must
reach the UI or tray loop within 45 seconds. An early exit or timeout
restores the verified backup and launches it once.

After a successful launch, use **Settings → Updates → Restore previous
version**, then **Restart now**. The AppImage is shared by both frontends.
Separate ZIP executables each have their own backup. A restore consumes
the backup. DEB packages remain under system package manager control.
The 0.3.0 updater did not create this journal.
