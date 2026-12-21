//! Vollständige Ansicht mit Ebenenauswahl und geprüftem fachlichem Rückweg.
//! SPDX-License-Identifier: AGPL-3.0-only
use super::*;
use std::collections::{BTreeMap, BTreeSet};

/// Der Host prüft die Leserechte und liefert die tatsächlich geöffneten Stände.
/// Die Geometrie bleibt bis zum nächsten Modellwechsel unverändert. Eine
/// Filteränderung wechselt nur die sichtbare Geometrie.
pub struct Ansicht {
    paket: Paket,
    modell: Modell,
    ebenen: BTreeSet<String>,
    aus: BTreeSet<String>,
    pub viewer: Viewer,
}
impl Ansicht {
    pub fn neu(paket: Paket, erwartet: &BTreeMap<String, Stand>) -> Result<Self, String> {
        paket.abgleichen(erwartet)?;
        let aus = BTreeSet::new();
        let modell = paket.aufbauen(&aus);
        let ebenen = modell.schichten().into_iter().map(str::to_owned).collect();
        let mut viewer = Viewer::default();
        viewer.aktualisieren(&modell);
        Ok(Self {
            paket,
            modell,
            ebenen,
            aus,
            viewer,
        })
    }
    pub fn paket(&self) -> &Paket {
        &self.paket
    }
    pub fn sichtbar(&self) -> &Modell {
        &self.modell
    }
    pub fn ebenen(&self) -> impl Iterator<Item = (&str, bool)> {
        self.ebenen
            .iter()
            .map(|k| (k.as_str(), !self.aus.contains(k)))
    }
    /// Diese Prüfung vergleicht nur den Stand. Die Strukturprüfung erfolgt
    /// bereits beim Anlegen und das Paket ist danach nicht veränderlich.
    pub fn abgleichen(&self, erwartet: &BTreeMap<String, Stand>) -> Result<(), String> {
        if self.paket.staende != *erwartet {
            return Err(
                "Der Bezug der 3D-Geometrie hat sich geändert. Modell neu aufbauen.".into(),
            );
        }
        Ok(())
    }
    pub fn filtern(&mut self, aus: BTreeSet<String>) -> Result<bool, String> {
        if !aus.is_subset(&self.ebenen) {
            return Err("Unbekannte Ebene im 3D-Filter.".into());
        }
        if self.aus == aus {
            return Ok(false);
        }
        self.aus = aus;
        self.modell = self.paket.aufbauen(&self.aus);
        self.viewer.aktualisieren(&self.modell);
        Ok(true)
    }
    /// Alle sichtbar dargestellten Objekte desselben Ursprungs, zum Beispiel
    /// ein Fenster, seine Messung und mehrere Varianten. Nie das erste raten.
    pub fn objekte<'a>(&'a self, bezug: &'a Bezug) -> impl Iterator<Item = &'a Kennung> {
        self.modell
            .obj
            .iter()
            .filter(move |k| k.bezuege.contains(bezug))
    }
    pub fn fokus(&mut self, gruppe: &str) -> bool {
        self.viewer.auf_gruppe(&self.modell, gruppe)
    }
    /// Spätere Aktionen müssen die aktuelle Sicht und die geöffneten Quellen
    /// berücksichtigen, auch wenn ein Objekt weiterhin gleich heißt.
    pub fn aufloesen<'a>(
        &'a self,
        t: &Treffer,
        erwartet: &BTreeMap<String, Stand>,
    ) -> Result<&'a Kennung, String> {
        self.abgleichen(erwartet)?;
        t.pruefen(&self.modell, &self.viewer)
    }
    pub fn werkzeuge(&mut self, ui: &mut egui::Ui) -> Result<bool, String> {
        let mut aus = self.aus.clone();
        ui.horizontal_wrapped(|ui| {
            for (name, an) in self.ebenen() {
                if ui.selectable_label(an, name).clicked() {
                    if an {
                        aus.insert(name.into());
                    } else {
                        aus.remove(name);
                    }
                }
            }
            if !aus.is_empty() && ui.small_button("Alle zeigen").clicked() {
                aus.clear();
            }
        });
        let wechsel = self.filtern(aus)?;
        self.viewer.werkzeuge(ui, &self.modell);
        Ok(wechsel)
    }
    pub fn zeigen(
        &mut self,
        ui: &mut egui::Ui,
        erwartet: &BTreeMap<String, Stand>,
        groesse: egui::Vec2,
    ) -> Result<Aktion, String> {
        self.abgleichen(erwartet)?;
        let wechsel = self.werkzeuge(ui)?;
        let mut a = self.viewer.zeigen(ui, &self.modell, groesse);
        a.sicht_geaendert |= wechsel;
        Ok(a)
    }
}
