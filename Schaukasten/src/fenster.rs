//! Interaktive Ansicht derselben Geometrie.
//! SPDX-License-Identifier: AGPL-3.0-only
use super::{Ansicht, Quellen};
use eframe::egui;

struct Ausstellung {
    ansicht: Ansicht,
    quellen: Quellen,
    auswahl: String,
}

impl eframe::App for Ausstellung {
    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        egui::CentralPanel::default().show(ctx, |ui| {
            ui.heading("Schaukasten");
            ui.label("Ziehen zum Drehen · Rad zum Zoomen · Rechts ziehen zum Verschieben");
            ui.horizontal_wrapped(|ui| {
                ui.label(format!("Auswahl · {}", self.auswahl));
                if ui.button("Startansicht").clicked() {
                    self.ansicht.viewer.blick = Default::default();
                }
            });
            ui.separator();
            let a = &mut self.ansicht;
            let mut zeichnen = || -> Result<(), String> {
                a.abgleichen(&self.quellen)?;
                if a.werkzeuge(ui)? {
                    self.auswahl.clear();
                }
                let aktion = a.bild(ui, &self.quellen, ui.available_size())?;
                if aktion.geklickt {
                    self.auswahl = match aktion.treffer {
                        Some(t) => a.aufloesen(&t, &self.quellen)?.titel.clone(),
                        None => String::new(),
                    };
                    ctx.request_repaint();
                }
                Ok(())
            };
            if let Err(e) = zeichnen() {
                ui.colored_label(egui::Color32::RED, e);
            }
        });
    }
}

pub fn start(ansicht: Ansicht, quellen: Quellen, cpu: bool) -> eframe::Result {
    ansicht3d::nativ::starten(
        "Schaukasten",
        eframe::NativeOptions {
            viewport: egui::ViewportBuilder::default().with_inner_size([960., 740.]),
            ..Default::default()
        },
        cpu,
        Box::new(move |_| {
            Ok(Box::new(Ausstellung {
                ansicht,
                quellen,
                auswahl: String::new(),
            }))
        }),
    )
}
