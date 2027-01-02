# Changelog

Versions follow [Semantic Versioning](https://semver.org/).

## Unreleased

- Use the interface icon for the app and three faders for the tray in GTK and egui.

## 0.3.1

- Select analogue output pairs independently, including OUT 3 + 4 and the 18i8 simulator’s OUT 5 + 6. Each linked strip shares a fader, Mute and Solo.
- Journal Linux standalone updates in GTK and egui and check the candidate version before replacing the executable.
- Restore the last verified backup after interrupted installation, failed startup or a startup timeout. Offer manual recovery under Settings → Updates.

## 0.3.0

- Require zip 9.0.5 or later in the 9.x series for desktop updates to address five security advisories.
- Show a single fader for linked monitor outputs while retaining separate meters, mute and solo controls.
- Add optional four-hour GitHub release checks, manual checks from settings
  and the Linux tray, release notes, verified upgrades and explicit restart.
- Store the automatic check preference separately for each frontend.

## 0.2.0

- Confirm egui tray exits, report shutdown reasons and restart crashed UI sessions with bounded retries.
- Build Linux ZIP, DEB and AppImage artifacts and simulator-only Windows ZIP and universal macOS DMG artifacts with checksums.

### Changed

- Default to Scarlett Red and offer Graphite in GTK and egui. Optional display sharing now includes the colour scheme.

- Use `scarlett-rs` for GTK and `scarlett-rs-egui` for the alternative frontend.

- Renamed the repository to `scarlett-rs` and retained existing installation and settings paths.

- Made GTK 4 the default Linux frontend and retained the egui package.
- Aligned mixer controls, channel navigation, scales and routing previews.
- Added numeric level entry, separate utility windows, tab restoration,
  diagnostics and opt-in sharing of language, theme and tray icon.
- Coordinate writes between updated controllers, holding an advisory lock
  across mute and solo isolation.

### Added

- Native GTK 4 desktop frontend with a dedicated tray, isolated preferences,
  shared mixer controls, all eight pages and simulator profiles.
- Shared desktop library for both Rust frontends.

- Live matrix and direct monitoring sends, monitor routing on the Monitors tab,
  and common keyboard shortcuts for tabs and settings.

- Extend the mixer colours and section headers to meters, monitoring, routing, matrix, inputs, outputs, USB capture and settings.

- Light and dark mixer redesign with pinned monitors, calibrated fader scales, segmented peak meters and input navigation.

- Link OUT 1/2 faders across Mixer, Monitors and Outputs. Align channel labels, navigation, input selectors and faders with the Python mixer.

- Optional per-device live control at startup, including tray launches.

- Linux tray with linked volume, scroll and middle-click controls, icon styles and opt-in autostart.
- German and English UI with system, dark and light appearance preferences.
- Direct monitoring, matrix previews, input and USB routing pages, peak hold and digital grouping.
- Per-device mute and solo recovery after matching the observed mixer state.

- Dynamic mixer profiles with a simulator picker for the 6i6 Gen 2, 8i6 Gen 3 and 18i8 Gen 2.
- Interactive mixer, input modes, monitor controls, solo and staged routing on Linux.
- Hardware-free simulator and automated mixer tests.
- Optional read-only ALSA layout check.
- Linux monitoring for Scarlett 6i6 Gen 2 with live levels, routing and five mix pairs.
- Read-only command-line probe and egui desktop interface.
