# Privacy

Mix 6i6 reads USB model identifiers, mixer settings, routing and numeric
peak levels locally. Live edits can persist on the hardware. The app opens
no audio capture stream and saves no recordings.

The GTK frontend uses `$XDG_CONFIG_HOME/mix66-gtk` and the optional login entry
`autostart/io.github.m411s.mix66-gtk.desktop`. All storage rules below apply
separately to that directory.

The egui preferences live in `$XDG_CONFIG_HOME/mix66-rust` (normally
`~/.config/mix66-rust`). In the absence of Rust preferences the app reads
language, theme, monitor link and icon defaults from `mix66/settings.json`. It never edits
that file. The optional startup permission is stored as a boolean in a local
file named with the model and serial number. During isolation the Rust directory can contain a file named
with the device serial number holding routing, gains, stereo links and
listening state. Clearing isolation removes that record. Do not publish it.

The optional login entry is `autostart/io.github.m411s.mix66-rust.desktop`
under the same XDG config root. Tray status and commands use the local
desktop session bus.

The last hardware tab is stored locally in `tab`. The frontends coordinate
writes using `$XDG_CONFIG_HOME/mix66-shared/control.lock`. Optional display
sharing stores language, theme and icon in `mix66-shared/appearance.json`.

The application has no analytics, update service or network client.
Cargo downloads dependencies during the initial build. Probe output and
errors can remain in your terminal history or logs.
