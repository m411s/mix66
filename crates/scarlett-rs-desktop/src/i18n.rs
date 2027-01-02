use crate::settings::Lang;
use std::cell::Cell;
thread_local! {static LANGUAGE:Cell<Lang>=const {Cell::new(Lang::En)};}
pub fn set(lang: Lang) {
    LANGUAGE.set(lang);
}
pub fn tr(s: &str) -> &str {
    if LANGUAGE.get() == Lang::En {
        return s;
    }
    match s {
        "Check for updates" => "Nach Updates suchen",
        "Update available" => "Update verfügbar",
        "Check automatically" => "Automatisch nach Updates suchen",
        "Installed" => "Installiert",
        "Latest release" => "Neuester Release",
        "Release notes" => "Versionshinweise",
        "Update now" => "Jetzt aktualisieren",
        "Restore previous version" => "Vorherige Version wiederherstellen",
        "Restoring previous version…" => "Vorherige Version wird wiederhergestellt…",
        "Previous version restored. Restart when ready." => {
            "Vorherige Version wiederhergestellt. Neustart ausstehend."
        }
        "Restart now" => "Jetzt neu starten",
        "Open DEB in package manager" => "DEB in der Paketverwaltung öffnen",
        "Download and open DMG" => "DMG laden und öffnen",
        "Checking GitHub…" => "GitHub wird geprüft…",
        "Up to date" => "Auf dem neuesten Stand",
        "Downloading and verifying…" => "Wird heruntergeladen und geprüft…",
        "Installed. Restart when ready." => "Installiert. Neustart ausstehend.",
        "Finish installation before restarting." => "Installation vor dem Neustart abschliessen.",
        "Finish pending edits and clear mute/solo before restarting." => {
            "Vor dem Neustart Änderungen abschliessen und Mute/Solo aufheben."
        }
        "Update failed" => "Update fehlgeschlagen",
        "No published release yet" => "Noch kein Release veröffentlicht",
        "Start a new session now?" => "App jetzt neu starten?",
        "Apply or discard source changes first." => "Zuerst die Quellen übernehmen oder verwerfen.",
        "Another mixer is writing or using mute/solo." => {
            "Eine andere App schreibt gerade oder verwendet Mute/Solo."
        }
        "Share language, theme, colour scheme and tray icon" => {
            "Sprache, Design, Farbschema und Tray-Symbol teilen"
        }
        "Diagnostics" => "Diagnose",
        "PLAYBACK" => "WIEDERGABE",
        "Group USB / S/PDIF" => "USB / S/PDIF gruppieren",
        "Reload" => "Neu laden",
        "Levels" => "Pegel",
        "Monitors" => "Monitore",
        "Use one fader for both outputs and preserve the level difference." => {
            "Ein Fader für beide Ausgänge. Der Pegelunterschied bleibt erhalten."
        }
        "Outputs" => "Ausgänge",
        "Inputs" => "Eingänge",
        "Device control" => "Gerätesteuerung",
        "Settings" => "Einstellungen",
        "USB recording" => "USB-Aufnahme",
        "No route" => "Keine Quelle",
        "Connecting…" => "Verbindung wird aufgebaut…",
        "Enable Scarlett controls?" => "Scarlett-Steuerung aktivieren?",
        "Use one controller at a time. Lower your monitor volume first." => {
            "Nur eine Steuerung gleichzeitig verwenden. Zuerst die Monitorlautstärke reduzieren."
        }
        "Faders, switches and pairing change the interface immediately." => {
            "Fader, Schalter und Kanalpaare wirken sofort am Gerät."
        }
        "Enable live controls" => "Live-Steuerung aktivieren",
        "Cancel" => "Abbrechen",
        "Switching resets the simulation" => "Ein Modellwechsel setzt die Simulation zurück",
        "Lock" => "Sperren",
        "Clear isolation before returning to read-only mode" => {
            "Zuerst Mute und Solo im Mix aufheben"
        }
        "Read only  /  Enable controls" => "Nur lesen  /  Steuerung aktivieren",
        "Reload hardware" => "Gerät neu laden",
        "Mute / solo active" => "Mute / Solo aktiv",
        "Clear mix isolation" => "Mute und Solo aufheben",
        "Analogue outputs" => "Analoge Ausgänge",
        "Mixer inputs" => "Mixer-Eingänge",
        "Analogue inputs" => "Analoge Eingänge",
        "Monitor outputs" => "Monitorausgänge",
        " / Pad on" => " / Pad ein",
        " / Pad off" => " / Pad aus",
        "MUTED" => "STUMM",
        "Output meters show the routed signal before analogue attenuation." => {
            "Ausgangspegel vor der analogen Absenkung."
        }
        "Peak hold 0.85 s" => "Spitzenwerte bleiben 0,85 s sichtbar",
        "Signal to computer · PipeWire stays unchanged" => {
            "Signal zum Rechner · PipeWire bleibt unverändert"
        }
        "Mute monitors" => "Monitore stummschalten",
        "Includes headphones 1" => "Inklusive Kopfhörer 1",
        "Muted" => "Stumm",
        "Monitor solo affects the other side of its output pair only. Meters are pre-attenuation." => {
            "Solo wirkt nur auf das jeweilige Ausgangspaar. Pegel vor der Absenkung."
        }
        "Channels" => "Kanäle",
        "Stereo pairs" => "Stereopaare",
        "Link at lower gain. Unlink to centre." => {
            "Stereo übernimmt den tieferen Pegel. Mono setzt beide Kanäle in die Mitte."
        }
        "Assign mixer sources in Routing." => "Quellen im Routing zuweisen.",
        "Line / Inst and Pad affect every mix. Pairing and listening controls apply to the selected mix." => {
            "Line / Inst und Pad gelten für alle Mixe. Paarwahl, Mute und Solo gelten für den gewählten Mix."
        }
        "Centre" => "Mitte",
        "Muted in mix" => "Im Mix stumm",
        "pending changes" => "offene Änderungen",
        "Discard" => "Verwerfen",
        "Apply" => "Übernehmen",
        "Apply changes?" => "Änderungen übernehmen?",
        "Lower monitor volume before applying routes." => {
            "Vor dem Übernehmen die Monitore leise stellen."
        }
        "Destination" => "Ziel",
        "Current" => "Aktuell",
        "New source" => "Neue Quelle",
        "Level" => "Pegel",
        "Direct monitoring" => "Direktmonitoring",
        "OUT 1 + 2 routed differently" => "OUT 1 + 2 anders geroutet",
        "Stereo · 3 left / 4 right" => "Stereo · 3 links / 4 rechts",
        "Dual mono · centred" => "2 × Mono · mittig",
        "Custom mix" => "Individuelle Mischung",
        "Assign inputs 3 and 4 once each in the matrix." => {
            "IN 3 und 4 in der Matrix je einmal zuweisen."
        }
        "Levels are live. Individual sends split stereo pairs. Apply source changes separately." => {
            "Pegel wirken sofort. Einzelne Send-Pegel trennen Stereopaare. Quellen separat übernehmen."
        }
        "Source for all mixes" => "Quelle für alle Mixe",
        "Analogue out" => "Analogausgang",
        "S/PDIF out" => "S/PDIF-Ausgang",
        "Mixer input" => "Mixer-Eingang",
        "USB capture" => "USB-Aufnahme",
        "Quit mixer?" => "Mixer beenden?",
        "Pending changes will be discarded." => "Offene Änderungen werden verworfen.",
        "Closing now leaves hardware gains at their current values." => {
            "Beim Beenden bleiben die aktuellen Pegel am Gerät bestehen."
        }
        "Keep open" => "Geöffnet lassen",
        "Quit" => "Beenden",
        "Monitor volume" => "Monitorlautstärke",
        "Open mixer" => "Mixer öffnen",
        "Controls changed. Reconnecting read-only." => {
            "Gerätestand geändert. Neue Verbindung im Lesemodus."
        }
        "External monitor or input settings loaded." => {
            "Externe Monitor- oder Eingangseinstellungen geladen."
        }
        "External change during solo/mute. Reload adopts actual hardware gains." => {
            "Externe Änderung bei Solo/Mute. Neu laden übernimmt die Gerätepegel."
        }
        "External settings loaded. Routing preview reset." => {
            "Externe Einstellungen geladen. Routing-Vorschau zurückgesetzt."
        }
        "Waiting for a supported Scarlett interface" => {
            "Warte auf ein unterstütztes Scarlett-Interface"
        }
        "Connect only one supported interface" => "Nur ein unterstütztes Interface anschliessen",
        "Match mute/solo before linking" => "Vor dem Koppeln Mute und Solo angleichen",
        "Clear mute and solo before changing mixer sources" => {
            "Vor dem Quellenwechsel Mute und Solo aufheben"
        }
        "Device changed externally. Reload before editing." => {
            "Externe Änderung am Gerät. Bitte neu laden."
        }
        "Readback mismatch. Check hardware levels." => "Rücklesen weicht ab. Gerätepegel prüfen.",
        "Locked" => "Synchronisiert",
        "Unlocked" => "Nicht synchronisiert",
        "Simulated" => "Simuliert",
        "Device changed" => "Gerät gewechselt",
        "Unsupported meter layout" => "Unbekannte Pegelanordnung",
        "Unexpected ALSA control layout" => "Unerwartete ALSA-Steuerung",
        "Recovery unavailable. Keep the mixer open during mute or solo." => {
            "Wiederherstellung nicht verfügbar. Mixer bei Mute oder Solo geöffnet lassen."
        }
        "Settings could not be saved." => "Einstellungen konnten nicht gespeichert werden.",
        _ => s,
    }
}
#[test]
fn switch_language_without_translating_hardware_ids() {
    set(Lang::De);
    assert_eq!(tr("Inputs"), "Eingänge");
    assert_eq!(tr("Analogue 3"), "Analogue 3");
    set(Lang::En);
    assert_eq!(tr("Inputs"), "Inputs");
}
pub fn german() -> bool {
    LANGUAGE.get() == Lang::De
}
