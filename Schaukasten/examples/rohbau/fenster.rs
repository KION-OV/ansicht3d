use super::*;
use eframe::{egui, wgpu};
use std::time::Duration;

struct App {
    m: Bestand,
    v: StabViewer,
    laden: Option<Ladung>,
    test: bool,
    geraet: Option<wgpu::Device>,
    frame: usize,
    start: Instant,
    alt: Instant,
    intervalle: Vec<f64>,
    bild: usize,
    rate: f64,
    nummer: u32,
    fertig: std::sync::Arc<std::sync::atomic::AtomicBool>,
}
impl App {
    fn pruefbild(&mut self, ctx: &egui::Context) {
        let Some(b) = ctx.input(|i| {
            i.events.iter().find_map(|e| {
                if let egui::Event::Screenshot { image, .. } = e {
                    Some(image.clone())
                } else {
                    None
                }
            })
        }) else {
            return;
        };
        let [w, h] = b.size;
        let rgb: Vec<u8> = b
            .pixels
            .iter()
            .flat_map(|x| [x.r(), x.g(), x.b()])
            .collect();
        let anzahl = rgb
            .chunks_exact(3)
            .filter(|p| p[0] < 230 || p[1] < 230 || p[2] < 230)
            .count();
        assert!(anzahl > 1000, "Leere GPU-Ausgabe");
        println!("Bild {} · {w} × {h} · belegte Pixel {anzahl}", self.bild);
        if let Some(dir) = std::env::args_os().nth(2) {
            let path = std::path::PathBuf::from(dir).join(format!("Rohbau-{}.png", self.bild));
            let mut enc =
                png::Encoder::new(std::fs::File::create_new(path).unwrap(), w as u32, h as u32);
            enc.set_color(png::ColorType::Rgb);
            let mut writer = enc.write_header().unwrap();
            writer.write_image_data(&rgb).unwrap();
            writer.finish().unwrap();
        }
        if self.bild >= 6 {
            // Farbkennungen unabhängig von der CPU aus dem echten Fenster lesen.
            let c = self.m.kamera(self.v.blick, [w, h]);
            let cpu = self.m.rendern(&c, [w, h], self.v.schnitt, None).unwrap();
            let mut passend = 0;
            let mut abweichungen = std::collections::BTreeMap::new();
            let mut belegt = Vec::new();
            let mut arten = std::collections::BTreeMap::new();
            for (i, p) in b.pixels.iter().enumerate() {
                // egui dithert die Hintergrundfläche um einen Farbwert.
                // Alle Test-IDs liegen unter 2^22, der Blaukanal damit unter 64.
                let id = if p.r().abs_diff(243) <= 1
                    && p.g().abs_diff(247) <= 1
                    && p.b().abs_diff(250) <= 1
                {
                    0
                } else {
                    u32::from_le_bytes([p.r(), p.g(), p.b(), 0])
                };
                if id == 0 && cpu.ids[i] == 0 {
                    continue;
                }
                if id == cpu.ids[i] {
                    passend += 1
                } else {
                    let art = |n| if n == 0 { "Hintergrund" } else { name(n) };
                    *abweichungen.entry((art(id), art(cpu.ids[i]))).or_insert(0) += 1;
                }
                if id != 0 {
                    *arten.entry(name(id)).or_insert(0) += 1
                }
                belegt.push((i, id));
            }
            let mut treffer = 0;
            for j in 0..200 {
                let (i, id) = belegt[j * belegt.len() / 200];
                if id != 0
                    && self
                        .m
                        .auswahl(&c, [w, h], [i % w, i / w], self.v.schnitt)
                        .is_some_and(|t| t.id == id)
                {
                    treffer += 1
                }
            }
            println!(
                "CPU/GPU gleiche IDs {passend}/{} · Klicks {treffer}/200 · {arten:?}",
                belegt.len()
            );
            println!("Abweichende Objektarten (GPU, CPU) {abweichungen:?}");
            assert!(passend * 1000 >= belegt.len() * 995 && treffer >= 198);
            if self.bild == 6 {
                assert!(
                    arten
                        .keys()
                        .all(|art| matches!(*art, "Decke" | "Unterzug" | "Stütze" | "Wand")),
                    "Stahl scheint durch Beton"
                );
            }
            for art in match self.bild {
                6 => &["Decke", "Wand", "Unterzug"][..],
                7 => &["Bügel", "Randeinfassung", "Längseisen", "Zulage"][..],
                _ => &["Bügel", "Unterzug", "Decke"][..],
            } {
                assert!(arten.contains_key(art), "{art} fehlt")
            }
        }
        let modus = match self.bild {
            0 => Ansicht::Offen,
            1 => Ansicht::Korb,
            2 => Ansicht::Rand,
            3 => Ansicht::Schnitt,
            4 => Ansicht::Stahl,
            5 => Ansicht::Gesamt,
            6 => Ansicht::Korb,
            7 => Ansicht::Schnitt,
            8 => {
                assert!(
                    self.rate >= 30.,
                    "Ziel von 30 FPS in der Gesamtansicht verfehlt"
                );
                self.fertig
                    .store(true, std::sync::atomic::Ordering::Release);
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                return;
            }
            _ => unreachable!(),
        };
        ansicht(&mut self.m, &mut self.v, modus);
        if self.bild >= 5 {
            self.m.kennfarben(true)
        }
        self.intervalle.clear();
        self.bild += 1;
        self.frame = 0;
    }
    fn messen(&mut self, ctx: &egui::Context) {
        // Auf die vorherige GPU-Einreichung warten. So zählt eine lange
        // Warteschlange keine bloß vorbereiteten Frames als fertige Bilder.
        let _ = self.geraet.as_ref().unwrap().poll(wgpu::Maintain::Wait);
        let jetzt = Instant::now();
        let messen = matches!(self.bild, 0 | 5);
        if messen {
            if self.frame == 0 && self.bild == 0 {
                println!("Alle Stäbe geladen nach {:?}", self.start.elapsed());
            }
            if (21..=140).contains(&self.frame) {
                self.intervalle
                    .push((jetzt - self.alt).as_secs_f64() * 1000.);
            }
            self.v.blick.yaw = -0.68 + self.frame.min(140) as f32 * 0.01;
            if self.frame == 140 {
                self.intervalle.sort_by(f64::total_cmp);
                let rate = 120000. / self.intervalle.iter().sum::<f64>();
                if self.bild == 0 {
                    self.rate = rate
                }
                println!(
                    "120 Frames · {:.2} FPS · Median {:.2} ms · P95 {:.2} ms",
                    rate, self.intervalle[60], self.intervalle[113]
                );
            }
        }
        self.alt = jetzt;
        if self.frame == if messen { 140 } else { 5 } {
            ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(Default::default()));
        }
        self.frame += 1;
        assert!(self.frame < 300, "Kein GPU-Prüfbild erhalten");
        self.pruefbild(ctx);
    }
}
impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        if let Some(l) = &mut self.laden {
            if l.weiter(&mut self.m, 24).unwrap() {
                self.laden = None;
            }
            ctx.request_repaint_after(Duration::from_millis(5));
        }
        if self.test {
            if self.laden.is_none() {
                self.messen(ctx);
            }
            ctx.request_repaint();
        }
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE)
            .show(ctx, |ui| {
                if !self.test {
                    ui.heading(format!(
                        "Rohbau  ·  50 Geschosse  ·  {} Objekte",
                        self.m.anzahl()
                    ));
                    ui.add_enabled_ui(self.laden.is_none(), |ui| {
                        ui.horizontal_wrapped(|ui| {
                            for (label, modus) in [
                                ("Gesamt", Ansicht::Gesamt),
                                ("Vorne freilegen", Ansicht::Offen),
                                ("Unterzug", Ansicht::Korb),
                                ("Rand", Ansicht::Rand),
                                ("Schnitt", Ansicht::Schnitt),
                                ("Nur Stahl", Ansicht::Stahl),
                            ] {
                                if ui.button(label).clicked() {
                                    ansicht(&mut self.m, &mut self.v, modus)
                                }
                            }
                            ui.checkbox(&mut self.v.cpu, "CPU");
                        });
                        ui.horizontal_wrapped(|ui| {
                            ui.label("Objekt");
                            ui.add(
                                egui::DragValue::new(&mut self.nummer).range(1..=ETAGE * ETAGEN),
                            );
                            ui.label(name(self.nummer));
                            if ui.button("Einzeln").clicked() {
                                self.m.isolieren(Some(self.nummer)).unwrap();
                                self.v.schnitt = None;
                                self.v.blick = Blick::default();
                                let spanne = match name(self.nummer) {
                                    "Randeinfassung" | "Bügel" => 1.3,
                                    "Zulage" | "Stütze" => 4.,
                                    _ => 13.,
                                };
                                self.v.fokus(&self.m, self.nummer, spanne);
                            }
                            if let Some((_, y, rev)) = &mut self.v.schnitt {
                                ui.label("Schnitt Y");
                                ui.add(egui::DragValue::new(y).speed(0.005).suffix(" m"));
                                ui.checkbox(rev, "Gegenseite");
                            }
                            ui.label("Ziehen zum Drehen · Rad zum Zoomen · Klick zur Auswahl");
                        });
                    });
                }
                let a = self.v.zeigen(ui, &self.m, ui.available_size()).unwrap();
                if let Some(t) = a.treffer {
                    self.nummer = t.id;
                }
                if self.test {
                    assert!(a.gpu);
                    if self.laden.is_none() && matches!(self.bild, 0 | 5) {
                        let pro = if self.bild == 0 { ETAGE } else { STAHL };
                        assert_eq!(a.instanzen, (pro * ETAGEN) as usize);
                    }
                }
            });
    }
}
pub(super) fn start(test: bool) -> Result<(), Box<dyn std::error::Error>> {
    let fertig = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let ende = fertig.clone();
    ansicht3d::nativ::starten(
        "Rohbau · Bewehrung und Beton",
        eframe::NativeOptions {
            viewport: egui::ViewportBuilder::default().with_inner_size([960., 600.]),
            ..Default::default()
        },
        false,
        Box::new(move |cc| {
            if let Some(cfg) = ansicht3d::gpu::config(&cc.egui_ctx) {
                println!("{} · Software={}", cfg.name, cfg.software);
                if test && cfg.software {
                    return Err("Hardwareadapter erforderlich".into());
                }
            } else if test {
                return Err("Kein WGPU-Gerät".into());
            }
            let geraet = cc.wgpu_render_state.as_ref().map(|s| s.device.clone());
            Ok(Box::new(App {
                m: bestand(),
                v: Default::default(),
                laden: Some(laden()),
                test,
                geraet,
                frame: 0,
                start: Instant::now(),
                alt: Instant::now(),
                intervalle: vec![],
                bild: 0,
                rate: 0.,
                nummer: OBEN + GERADE + 5,
                fertig: ende,
            }))
        }),
    )?;
    if test && !fertig.load(std::sync::atomic::Ordering::Acquire) {
        return Err("GPU-Prüfung unvollständig".into());
    }
    Ok(())
}
