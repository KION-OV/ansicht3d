//! Vollständiges egui-Bedienelement ohne Bindung an ein Fachmodell.
//! SPDX-License-Identifier: AGPL-3.0-only
use super::*;
use egui::{Align2, Color32, FontId, Rect, Sense, Stroke, Ui, Vec2};
use std::collections::BTreeMap;

#[derive(Clone, Debug)]
pub struct Treffer {
    pub kennung: Kennung,
    pub punkt_m: Punkt,
    pub staende: BTreeMap<String, Stand>,
    sicht: Sichtbezug,
}
#[derive(Clone, Debug, PartialEq)]
struct Sichtbezug {
    generation: u64,
    blick: Blick,
    schnitt: Schnitt,
    glas: Option<String>,
    size: [usize; 2],
}
impl Treffer {
    pub fn pruefen<'a>(&self, m: &'a Modell, v: &Viewer) -> Result<&'a Kennung, String> {
        let bild = v
            .bild
            .as_ref()
            .ok_or("Bitte die aktuelle Ansicht zuerst zeichnen.")?;
        if self.sicht.generation != m.generation
            || self.sicht != v.bezug(bild.size)
            || self
                .staende
                .iter()
                .any(|(k, s)| m.staende.get(k) != Some(s))
            || self
                .kennung
                .bezuege
                .iter()
                .any(|b| !self.staende.contains_key(&b.stand))
        {
            return Err("Stand, Ansicht oder Quelle geändert. Bitte erneut auswählen.".into());
        }
        m.obj
            .iter()
            .find(|k| **k == self.kennung)
            .ok_or_else(|| "Das gewählte Objekt ist nicht mehr sichtbar.".into())
    }
}
#[derive(Default)]
pub struct Aktion {
    pub geklickt: bool,
    /// Alte Bildschirmtreffer und Bezüge auf den Mauspunkt verwerfen.
    pub sicht_geaendert: bool,
    pub treffer: Option<Treffer>,
    /// Drei gerichtete Differenzen und der räumliche Abstand in m.
    pub mass: Option<[f64; 4]>,
}

#[derive(Default)]
pub struct Viewer {
    pub blick: Blick,
    pub schnitt: Schnitt,
    pub gruppe: Option<String>,
    pub glas: Option<String>,
    pub messen: bool,
    pub cpu: bool,
    pub fachfarben: bool,
    pub direktfarbe: bool,
    generation: u64,
    staende: BTreeMap<String, Stand>,
    bild: Option<Bild>,
    index: Option<treffer::Index>,
    zuletzt: (Schnitt, bool, bool),
    strecke: Vec<Punkt>,
    hinweis: Option<&'static str>,
    #[cfg(feature = "gpu")]
    gpu: Option<std::sync::Arc<gpu::Model>>,
}

impl Viewer {
    fn bezug(&self, size: [usize; 2]) -> Sichtbezug {
        Sichtbezug {
            generation: self.generation,
            blick: self.blick,
            schnitt: self.schnitt,
            glas: self.glas.clone(),
            size,
        }
    }
    pub fn einpassen(&mut self) {
        self.blick.einpassen()
    }
    pub fn auf_gruppe(&mut self, m: &Modell, gruppe: &str) -> bool {
        self.aktualisieren(m);
        if let Some(rahmen) = m.rahmen(gruppe) {
            self.gruppe = Some(gruppe.into());
            self.einpassen();
            self.blick.ziel = Some(rahmen);
            true
        } else {
            false
        }
    }
    pub fn aktualisieren(&mut self, m: &Modell) {
        if m.generation == self.generation {
            return;
        }
        self.bild = None;
        self.index = None;
        #[cfg(feature = "gpu")]
        {
            self.gpu = None;
        }
        let anfang = self.generation == 0;
        self.generation = m.generation;
        self.hinweis = None;
        self.strecke.clear();
        // Gleiches Projekt, neue Revision: Kamera bleibt, Treffer neu zuordnen.
        if self.staende != m.staende {
            if !self.staende.is_empty() {
                self.gruppe = None;
                self.glas = None;
                self.schnitt = None;
                if !m.staende.values().any(|a| {
                    self.staende
                        .values()
                        .any(|b| a.projekt == b.projekt && a.modell == b.modell)
                }) {
                    self.blick = Blick::default();
                    self.blick.startwinkel(&m.szene());
                }
            }
            self.staende = m.staende.clone();
        }
        if anfang {
            self.blick.startwinkel(&m.szene());
        }
        let bekannt = |s: &String| m.obj.iter().any(|o| o.gruppe == *s);
        if self.gruppe.as_ref().is_some_and(|s| !bekannt(s)) {
            self.gruppe = None
        }
        if self.glas.as_ref().is_some_and(|s| !bekannt(s)) {
            self.glas = None
        }
    }
    pub fn messung(&self) -> Option<[f64; 4]> {
        let [a, b] = self.strecke.as_slice() else {
            return None;
        };
        let q = minus(*b, *a);
        Some([q[0], q[1], q[2], norm(q)])
    }
    pub fn werkzeuge(&mut self, ui: &mut Ui, m: &Modell) {
        self.aktualisieren(m);
        ui.horizontal_wrapped(|ui| {
            if ui.button("Einpassen").clicked() {
                self.einpassen()
            }
            for (name, yaw, pitch) in [
                ("Iso", -0.68, 0.54),
                ("XY", 0., std::f32::consts::FRAC_PI_2),
                ("XZ", 0., 0.),
                ("YZ", -std::f32::consts::FRAC_PI_2, 0.),
            ] {
                if ui.button(name).clicked() {
                    self.blick.yaw = yaw;
                    self.blick.pitch = pitch
                }
            }
            if ui
                .add_enabled(self.gruppe.is_some(), egui::Button::new("Zum Objekt"))
                .clicked()
            {
                if let Some(k) = self.gruppe.clone() {
                    self.auf_gruppe(m, &k);
                }
            }
            if ui
                .button("Breitseite")
                .on_hover_text("Gerade auf die Wand oder das längliche Bauteil sehen")
                .clicked()
            {
                if self.blick.breitseite(&m.szene(), self.gruppe.as_deref()) {
                    self.hinweis = None;
                    if let Some(k) = self.gruppe.clone() {
                        self.auf_gruppe(m, &k);
                    } else {
                        self.einpassen();
                    }
                } else {
                    self.hinweis =
                        Some("Keine eindeutige Längsrichtung. Wähle eine Wand oder einen Träger.");
                }
            }
            ui.menu_button("Schnitt", |ui| {
                if ui.selectable_label(self.schnitt.is_none(), "Aus").clicked() {
                    self.schnitt = None
                }
                for (j, key) in ["X", "Y", "Z"].into_iter().enumerate() {
                    if ui
                        .selectable_label(self.schnitt.is_some_and(|(i, _, _)| i == j), key)
                        .clicked()
                    {
                        self.schnitt = Some((j, m.szene().mitte[j], false))
                    }
                }
                if let Some((_, h, rev)) = &mut self.schnitt {
                    ui.add(egui::DragValue::new(h).speed(0.01).suffix(" m"));
                    ui.checkbox(rev, "Gegenseite");
                }
            });
            ui.toggle_value(&mut self.messen, "Messen");
            if self.messen && ui.small_button("Neu messen").clicked() {
                self.strecke.clear()
            }
            if let Some([_, _, _, l]) = self.messung() {
                ui.label(format!("{l:.4} m"));
            }
            #[cfg(feature = "gpu")]
            if gpu::config(ui.ctx()).is_some() {
                ui.checkbox(&mut self.cpu, "CPU");
            }
        });
        if let Some(text) = self.hinweis {
            ui.horizontal_wrapped(|ui| {
                ui.label(text);
                if ui.small_button("Schließen").clicked() {
                    self.hinweis = None;
                }
            });
        }
    }
    /// Führt keine Datei- oder Netzoperation aus und verändert das Quellmodell
    /// nicht. Ein Klick gibt die vollständigen Bezüge an den Host zurück.
    pub fn zeigen(&mut self, ui: &mut Ui, m: &Modell, groesse: Vec2) -> Aktion {
        self.aktualisieren(m);
        let mut z = m.szene();
        z.fachfarben = self.fachfarben;
        z.direktfarbe = self.direktfarbe;
        let size = [groesse.x, groesse.y].map(|x| x.round().clamp(4., 4096.) as usize);
        let (r, a) = ui.allocate_exact_size(
            Vec2::new(size[0] as f32, size[1] as f32),
            Sense::click_and_drag(),
        );
        if a.clicked() || a.dragged() {
            self.hinweis = None;
        }
        let mouse = a.hover_pos().filter(|p| r.contains(*p));
        let scroll = self.blick.steuern(ui, &a, mouse, true);
        #[cfg(feature = "gpu")]
        let gpu_aktiv = {
            if let Some(c) = gpu::config(ui.ctx()).filter(|_| !self.cpu && gpu::Model::moeglich(&z))
            {
                self.gpu.get_or_insert_with(|| gpu::Model::new(c, &z));
                true
            } else {
                self.gpu = None;
                false
            }
        };
        #[cfg(not(feature = "gpu"))]
        let gpu_aktiv = false;
        if self
            .schnitt
            .is_some_and(|(i, h, _)| i > 2 || !h.is_finite())
        {
            self.schnitt = None
        }
        let ss = if gpu_aktiv || a.dragged() || scroll != 0. || size[0] * size[1] > 780000 {
            1
        } else {
            2
        };
        let parameter = (self.schnitt, self.fachfarben, self.direktfarbe);
        let sicht_geaendert = self.bild.as_ref().is_none_or(|b| {
            self.zuletzt.0 != self.schnitt
                || b.blick != self.blick
                || b.glas != self.glas
                || b.size != size
        });
        if self.bild.as_ref().is_none_or(|b| {
            self.zuletzt != parameter
                || b.blick != self.blick
                || b.size != size
                || b.ss != ss
                || b.wahl != self.gruppe
                || b.glas != self.glas
                || b.texture.is_none() != gpu_aktiv
        }) {
            self.zuletzt = parameter;
            self.bild = Some(Bild::bauen(
                ui.ctx(),
                &z,
                self.blick,
                Darstellung {
                    size,
                    ss,
                    wahl: self.gruppe.as_ref(),
                    glas: self.glas.as_ref(),
                    schnitt: self.schnitt,
                    gpu: gpu_aktiv,
                },
                |_| {},
            ));
        }
        let b = self.bild.as_ref().unwrap();
        let p = ui.painter_at(r);
        p.rect_filled(r, 0., Color32::from_rgb(243, 247, 250));
        if let Some(t) = &b.texture {
            p.image(
                t.id(),
                r,
                Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1., 1.)),
                Color32::WHITE,
            );
        }
        #[cfg(feature = "gpu")]
        if let Some(modell) = &self.gpu {
            modell.paint(&p, r, b, &z, self.schnitt)
        }
        let mut wert = Aktion {
            geklickt: a.clicked(),
            sicht_geaendert,
            ..Default::default()
        };
        if let Some(q) = mouse.filter(|_| !a.dragged()) {
            #[cfg(feature = "gpu")]
            let index = self.gpu.as_ref().map(|g| &g.index);
            #[cfg(not(feature = "gpu"))]
            let index: Option<&treffer::Index> = None;
            let index =
                index.unwrap_or_else(|| self.index.get_or_insert_with(|| treffer::Index::neu(&z)));
            let (id, _, ort) = index.punkt(&z, b, (q - r.min) * ss as f32, self.schnitt, true);
            if let (Some(k), Some(punkt_m)) = (m.kennung(id), ort) {
                if !k.titel.is_empty() {
                    a.clone().on_hover_text(&k.titel);
                }
                if wert.geklickt {
                    self.gruppe = Some(k.gruppe.clone());
                    wert.treffer = Some(Treffer {
                        sicht: self.bezug(size),
                        kennung: k.clone(),
                        punkt_m,
                        staende: k
                            .bezuege
                            .iter()
                            .filter_map(|bezug| {
                                m.quelle(bezug).map(|s| (bezug.stand.clone(), s.clone()))
                            })
                            .collect(),
                    });
                    if self.messen {
                        if self.strecke.len() >= 2 {
                            self.strecke.clear()
                        }
                        self.strecke.push(punkt_m);
                    }
                }
            } else if wert.geklickt {
                self.gruppe = None
            }
        }
        if !self.messen {
            self.strecke.clear()
        }
        let pos = |&q| r.min + b.cam.screen(welt(q, z.mitte)).to_vec2() / ss as f32;
        let c = Color32::from_rgb(17, 105, 126);
        for q in &self.strecke {
            p.circle_filled(pos(q), 3.7, c);
        }
        if let [a, b] = self.strecke.as_slice() {
            let q = [pos(a), pos(b)];
            p.line_segment(q, Stroke::new(1.7_f32, c));
            let ort = q[0] + (q[1] - q[0]) * 0.5;
            p.text(
                ort,
                Align2::CENTER_BOTTOM,
                format!("{:.4} m", norm(minus(*a, *b))),
                FontId::proportional(14.),
                c,
            );
        }
        wert.mass = self.messung();
        wert
    }
}
