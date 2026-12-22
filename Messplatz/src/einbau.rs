//! Derselbe Einstieg wie in der Anleitung der Bibliothek.
//! SPDX-License-Identifier: AGPL-3.0-only
use ansicht3d::{Ansicht, Kennung, Paket, Stand};
use std::collections::BTreeMap;

pub fn laden(paket: Paket, erwartet: &BTreeMap<String, Stand>) -> Result<Ansicht, String> {
    Ansicht::neu(paket, erwartet)
}

pub fn zeichnen(
    ui: &mut egui::Ui,
    ansicht: &mut Ansicht,
    erwartet: &BTreeMap<String, Stand>,
) -> Result<Option<Kennung>, String> {
    let groesse = egui::vec2(ui.available_width(), 420.);
    let aktion = ansicht.zeigen(ui, erwartet, groesse)?;
    if let Some(treffer) = aktion.treffer {
        let objekt = ansicht.aufloesen(&treffer, erwartet)?;
        return Ok(Some(objekt.clone()));
    }
    Ok(None)
}
