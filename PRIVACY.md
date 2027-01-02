# Privacy

scarlett-rs reads USB model identifiers, mixer settings, routing and numeric
peak levels locally. Live edits can persist on the hardware. The app opens
no audio capture stream and saves no recordings.

The GTK frontend uses `$XDG_CONFIG_HOME/scarlett-rs` and the optional login entry
`autostart/io.github.m411s.ScarlettRs.desktop`. All storage rules below apply
separately to that directory.

The egui process reports lifecycle events, process IDs, exit status and
retry times on standard error. A service manager may retain these messages.
On Windows and macOS the simulator uses the user AppData roaming directory
and Library/Application Support respectively.

On Linux the egui preferences live in `$XDG_CONFIG_HOME/scarlett-rs-egui` (normally
`~/.config/scarlett-rs-egui`). In the absence of Rust preferences the app reads
language, theme, colour scheme, monitor link and icon defaults from `scarlett-py/settings.json`. It never edits
that file. The optional startup permission is stored as a boolean in a local
file named with the model and serial number. During isolation the Rust directory can contain a file named
with the device serial number holding routing, gains, stereo links and
listening state. Clearing isolation removes that record. Do not publish it.

The optional login entry is `autostart/io.github.m411s.ScarlettRsEgui.desktop`
under the same XDG config root. Tray status and commands use the local
desktop session bus.

The last hardware tab is stored locally in `tab`. The frontends coordinate
writes using `$XDG_CONFIG_HOME/scarlett-shared/control.lock`. Optional display
sharing stores language, theme, colour scheme and icon in `scarlett-shared/appearance.json`.

The application has no analytics. By default each UI queries GitHub for the
latest stable release one minute after launch and every four hours. Disable
automatic checks in Settings → Updates. This preference is stored separately
in each frontend's auto-update file. Manual checks and requested downloads
use HTTPS. GitHub receives standard request information including the IP
address and application version. No device identifiers, mixer settings or
audio are included.
Cargo downloads dependencies during the initial build. Probe output and
errors can remain in your terminal history or logs.
