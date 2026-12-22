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
        let p = b.pixels[h / 2 * w + w / 2];
        println!(
            "GPU-Bild {} · {w} × {h} · belegte Pixel {anzahl} · Mitte {p:?}",
            self.bild
        );
        if let Some(dir) = std::env::args_os().nth(2) {
            let path = std::path::PathBuf::from(dir).join(format!("Staebe-{}.png", self.bild));
            let mut enc =
                png::Encoder::new(std::fs::File::create_new(path).unwrap(), w as u32, h as u32);
            enc.set_color(png::ColorType::Rgb);
            let mut writer = enc.write_header().unwrap();
            writer.write_image_data(&rgb).unwrap();
            writer.finish().unwrap();
        }
        match self.bild {
            0 => detail(&mut self.m, &mut self.v, true),
            1 => {
                // Entspricht einem Klick in der Mitte der tatsächlichen GPU-Auflösung.
                let c = self.m.kamera(self.v.blick, [w, h]);
                let t = self.m.auswahl(&c, [w, h], [w / 2, h / 2], None).unwrap();
                assert_eq!(t.id, ZIEL);
                assert!(!t.schematisch && p.r() > p.g() * 2);
                self.m.setzen(block(N - 1, true).unwrap()).unwrap();
                self.v.wahl = None;
            }
            2 => {
                assert!(p.g() > p.r() * 2);
                // Auch die unterste Lage muss direkt über ihre ID erreichbar sein.
                self.m.isolieren(Some(1)).unwrap();
                self.v.fokus(&self.m, 1, 2.);
            }
            3 => {
                assert!(p.r() > p.g() * 2);
                detail(&mut self.m, &mut self.v, false);
                // Für eine unabhängige Stichprobe erhält jede Achse im
                // unbeleuchteten Fernbild ihre eigene 24-Bit-Farbkennung.
                for nr in 0..N {
                    self.m
                        .setzen(blockfarben(nr, false, true).unwrap())
                        .unwrap();
                }
            }
            4 => {
                let c = self.m.kamera(self.v.blick, [w, h]);
                let orte: Vec<_> = b
                    .pixels
                    .iter()
                    .enumerate()
                    .filter(|(_, p)| p.b() < 16)
                    .collect();
                const PROBEN: usize = 2000;
                assert!(orte.len() >= PROBEN);
                let mut richtig = 0;
                for j in 0..PROBEN {
                    let (i, p) = orte[j * orte.len() / PROBEN];
                    let id = u32::from_le_bytes([p.r(), p.g(), p.b(), 0]);
                    if self
                        .m
                        .auswahl(&c, [w, h], [i % w, i / w], None)
                        .is_some_and(|t| t.id == id)
                    {
                        richtig += 1
                    } else if j - richtig < 8 {
                        let t = self.m.auswahl(&c, [w, h], [i % w, i / w], None);
                        println!(
                            "Abweichung bei {},{} · GPU {id} · CPU {:?}",
                            i % w,
                            i / w,
                            t.map(|q| q.id)
                        );
                    }
                }
                println!("GPU-Farbkennung und Zeigerprobe {richtig}/{PROBEN}");
                assert!(
                    richtig * 1000 >= 995 * PROBEN,
                    "Mehr als 0,5 Prozent Abweichung zur GPU"
                );
                assert!(self.rate >= 30., "Ziel von 30 FPS verfehlt");
                self.fertig
                    .store(true, std::sync::atomic::Ordering::Release);
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
            _ => return,
        }
        self.bild += 1;
        self.frame = 0;
    }
    fn messen(&mut self, ctx: &egui::Context) {
        // Auf die vorherige GPU-Einreichung warten. So zählt eine lange
        // Warteschlange keine bloß vorbereiteten Frames als fertige Bilder.
        let _ = self.geraet.as_ref().unwrap().poll(wgpu::Maintain::Wait);
        let jetzt = Instant::now();
        if self.bild == 0 {
            if self.frame == 0 {
                println!("Alle Stäbe geladen nach {:?}", self.start.elapsed());
            }
            if (21..=140).contains(&self.frame) {
                self.intervalle
                    .push((jetzt - self.alt).as_secs_f64() * 1000.);
            }
            self.v.blick.yaw = -0.68 + self.frame.min(140) as f32 * 0.01;
            if self.frame == 140 {
                self.intervalle.sort_by(f64::total_cmp);
                self.rate = 120000. / self.intervalle.iter().sum::<f64>();
                println!(
                    "120 Frames · {:.2} FPS · Median {:.2} ms · P95 {:.2} ms",
                    self.rate, self.intervalle[60], self.intervalle[113]
                );
            }
        }
        self.alt = jetzt;
        if self.frame == if self.bild == 0 { 140 } else { 5 } {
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
            if l.weiter(&mut self.m, 10).unwrap() {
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
                    ui.horizontal_wrapped(|ui| {
                        ui.heading(format!("{} Stäbe", self.m.anzahl()));
                        if ui.button("Gesamt").clicked() {
                            detail(&mut self.m, &mut self.v, false);
                        }
                        if ui
                            .add_enabled(self.laden.is_none(), egui::Button::new("Detail oben"))
                            .clicked()
                        {
                            detail(&mut self.m, &mut self.v, true);
                        }
                        if ui.button("XY").clicked() {
                            self.v.blick.yaw = 0.;
                            self.v.blick.pitch = std::f32::consts::FRAC_PI_2;
                        }
                        if ui.button("Einpassen").clicked() {
                            self.v.blick.einpassen();
                        }
                        ui.checkbox(&mut self.v.cpu, "CPU");
                        if let Some(id) = self.v.wahl {
                            ui.label(format!("Stab {id}"));
                            if ui.button("Fokus").clicked() {
                                self.v.fokus(&self.m, id, 2.);
                            }
                        }
                    });
                    ui.horizontal_wrapped(|ui| {
                        let mut aktiv = self.v.schnitt.is_some();
                        if ui.checkbox(&mut aktiv, "Z-Schnitt").changed() {
                            self.v.schnitt = aktiv.then_some((2, 38.4, false));
                        }
                        if let Some((_, z, rev)) = &mut self.v.schnitt {
                            ui.add(egui::DragValue::new(z).speed(0.01).suffix(" m"));
                            ui.checkbox(rev, "Gegenseite");
                        }
                        ui.label("Stabnummer");
                        ui.add(egui::DragValue::new(&mut self.nummer).range(1..=N * PRO_BLOCK));
                        if ui
                            .add_enabled(self.laden.is_none(), egui::Button::new("Einzeln zeigen"))
                            .clicked()
                        {
                            self.m.isolieren(Some(self.nummer)).unwrap();
                            self.v.schnitt = None;
                            self.v.blick = Blick::default();
                            self.v.fokus(&self.m, self.nummer, 2.);
                        }
                        ui.label("Ziehen zum Drehen · Rad zum Zoomen · Klick zur Auswahl");
                    });
                }
                let a = self.v.zeigen(ui, &self.m, ui.available_size()).unwrap();
                if let Some(t) = a.treffer {
                    self.nummer = t.id;
                }
                if self.test {
                    assert!(a.gpu);
                    if self.bild == 3 {
                        assert_eq!(a.instanzen, 1);
                    }
                    if self.laden.is_none() && self.bild == 0 {
                        assert_eq!(a.instanzen, 1_000_000);
                    } else if self.bild == 1 && self.frame == 1 {
                        println!(
                            "Detail · {} Instanzen nach räumlicher Filterung",
                            a.instanzen
                        );
                        assert!(a.instanzen < 40_000);
                    }
                }
            });
    }
}
pub(super) fn start(test: bool) -> Result<(), Box<dyn std::error::Error>> {
    let fertig = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let ende = fertig.clone();
    ansicht3d::nativ::starten(
        "Eine Million Stäbe",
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
                nummer: ZIEL,
                fertig: ende,
            }))
        }),
    )?;
    if test && !fertig.load(std::sync::atomic::Ordering::Acquire) {
        return Err("GPU-Prüfung unvollständig".into());
    }
    Ok(())
}
