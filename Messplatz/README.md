# Messplatz

Diese kleine Rust-Anwendung lädt die öffentliche 3D-Engine über Cargo. Der Ordner `Messplatz` funktioniert auch allein. Seine [Cargo.toml](Cargo.toml) enthält eine feste Git-Revision und einen eigenen Workspace. Es gibt keine Abhängigkeit von PLAN, STRUCT oder einem benachbarten Quellordner.

## Ausführen

Mit einer eingerichteten Rust-Toolchain im Ordner `Messplatz` ausführen.

```sh
cargo fetch --locked
cargo tree --locked --offline --depth 1
cargo run --locked --offline
```

Der erste Befehl lädt die Quellen. Der zweite zeigt die direkten Abhängigkeiten `egui` und `kionov-ansicht3d` aus Git. Der dritte läuft ohne Netzwerk, Fenster und Grafikkarte. Er endet bei einer abweichenden Auswahl oder Messung mit einem Fehler.

## Was der Versuch zeigt

Ein Messblech liegt vor einem Träger. Beide sind zehn Millimeter dick. Die Kamera blickt entlang der Y-Achse auf ihre gemeinsame Mitte. Der [Quelltext](src/main.rs) erzeugt aus synthetischen Koordinaten ein Bild mit 400 × 240 Pixeln. Er prüft für den mittleren Bildpunkt sowohl die gerasterte Objektkennung als auch den Schnitt eines geometrischen Strahls mit der Oberfläche.

| Sichtbare Ebenen | Erwarteter Treffer | Y der Vorderfläche |
|---|---|---:|
| Messblech und Träger | `Messblech` | 5.100.000,000 m |
| Nur der Träger | `Traeger` | 5.100.000,025 m |

Die Vorderflächen liegen 25 mm auseinander. Bei diesen großen Weltkoordinaten ist eine frühe Umwandlung in `f32` zu ungenau. Deshalb zieht die Engine den Modellursprung vor der Projektion ab. Für die Koordinate des geometrischen Treffers gilt hier eine Toleranz von einem Mikrometer.

Anschließend ruft der Messplatz die [egui-Einbindung](src/einbau.rs) aus der Anleitung auf. Mit einem synthetischen Fensterbereich von 720 × 600 Punkten prüft er, ob die Ansicht tatsächlich eine Modelltextur erzeugt. Wechselt die erwartete Revision von 1 auf 2, muss der Aufruf mit der alten Szene fehlschlagen. Eine Fachanwendung lädt dann die Geometrie aus der neuen, geprüften Revision.

## Eigene Anwendung

1. Übernimm die Abhängigkeiten aus `Cargo.toml`. Für ein vorhandenes Cargo-Projekt gelten dessen eigene Workspace-Einstellungen.
2. Erzeuge für deine Daten eine Quelle mit Projekt, Modell, Revision und Prüfwert. Gib jeder dargestellten Geometrie eine stabile Fachkennung und einen Bezug zu dieser Quelle.
3. Ersetze die beiden Beispielplatten durch deine Anzeigegeometrie in Metern. Bei einem Ebenenwechsel entsteht ein neues Modell. Für Rücksprünge in die Fachanwendung zählt die Fachkennung.
4. Bei einer Aktualisierung die gewünschte Git-Revision und gegebenenfalls die Versionsangabe ändern. Danach `cargo update -p kionov-ansicht3d` und erneut `cargo run --locked --offline` ausführen. Die geprüfte Sperrdatei gemeinsam mit der Änderung einchecken.

Das Beispiel bindet bewusst die Version 0.2.1 der Anwendungen ein. Es prüft die CPU-Darstellung und die Auswahl. Der WGPU-Pass, das Lesen von Projektdateien und Berechnungen der Fachprogramme sind eigene Prüfaufgaben.
