use super::*;
use eframe::{egui, wgpu};
use std::time::Duration;

struct App {
    m: Bestand,
    v: StabViewer,
    laden: Option<Ladung>,
    test: bool,
    glatt: bool,
    etage: u32,
    fenster: [[f64; 3]; 2],
    meldung: String,
    geraet: Option<wgpu::Device>,
    frame: usize,
    start: Instant,
    alt: Instant,
    intervalle: Vec<f64>,
    bild: usize,
    rate: f64,
    referenz: Vec<u8>,
    vergleich: Option<Vec<u8>>,
    nummer: u32,
    fertig: std::sync::Arc<std::sync::atomic::AtomicBool>,
}
fn vergleichen(a: &[u8], b: &[u8]) {
    assert_eq!(a.len(), b.len());
    let diff = a
        .chunks_exact(3)
        .zip(b.chunks_exact(3))
        .filter(|(x, y)| x != y)
        .count();
    println!(
        "Differenz zum direkten Zeichnen {diff} Pixel von {}",
        a.len() / 3
    );
    assert_eq!(diff, 0, "Abweichung im Vergleichsbild");
}
impl App {
    fn fertig(&self, ctx: &egui::Context) {
        self.fertig
            .store(true, std::sync::atomic::Ordering::Release);
        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
    }
    fn glas(&mut self) {
        ansicht(&mut self.m, &mut self.v, Ansicht::Korb);
        for n in 0..4 {
            let nr = oberstes(&self.m) * 100 + n;
            self.m.sichtbar(nr, true);
            self.m.durchsicht(nr, true);
        }
        self.m
            .schneiden(Some(Kasten::neu(self.fenster[0], self.fenster[1]).unwrap()));
    }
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
        let direkt = self.vergleich.take();
        if let Some(dir) = std::env::args_os().nth(2).filter(|_| direkt.is_none()) {
            let path = std::path::PathBuf::from(dir).join(format!("Rohbau-{}.png", self.bild));
            let mut enc =
                png::Encoder::new(std::fs::File::create_new(path).unwrap(), w as u32, h as u32);
            enc.set_color(png::ColorType::Rgb);
            let mut writer = enc.write_header().unwrap();
            writer.write_image_data(&rgb).unwrap();
            writer.finish().unwrap();
        }
        // Geschlossenen und teilweise freigelegten Rohbau bei derselben
        // Kameraposition einmal ohne den Tiefenvorlauf zeichnen.
        if self.bild <= 1 && !self.glatt {
            if let Some(original) = direkt {
                vergleichen(&original, &rgb);
                self.m.direkt_zeichnen(false);
            } else {
                self.vergleich = Some(rgb);
                self.m.direkt_zeichnen(true);
                self.frame = 0;
                return;
            }
        }
        if self.bild >= 13 {
            if self.bild == 15 {
                let c = self.m.kamera(self.v.blick, [w, h]);
                let punkte: Vec<_> = rgb
                    .chunks_exact(3)
                    .enumerate()
                    .filter(|(_, p)| p[2] < 160)
                    .collect();
                assert!(punkte.len() > 1000);
                let mut treffer = 0;
                for j in 0..200 {
                    let (i, p) = punkte[j * punkte.len() / 200];
                    let id = u32::from_le_bytes([p[0], p[1], p[2], 0]);
                    if self
                        .m
                        .auswahl(&c, [w, h], [i % w, i / w], None)
                        .is_some_and(|t| t.id == id)
                    {
                        treffer += 1;
                    }
                }
                println!("Stahl · {treffer}/200 Klicks mit passender GPU-Kennung");
                assert!(treffer >= 198);
            }
            if self.bild % 2 == 1 {
                self.referenz = rgb;
                self.m.direkt_zeichnen(true);
            } else {
                vergleichen(&self.referenz, &rgb);
                if self.bild == 18 || self.glatt {
                    println!("Stahl · {}/{:.2} FPS", STAHL * ETAGEN, self.rate);
                    assert!(
                        self.rate >= 30. && self.intervalle[119] <= 1000. / 30.,
                        "Ziel verfehlt"
                    );
                    self.fertig(ctx);
                    return;
                }
                self.m.direkt_zeichnen(false);
                self.m.kennfarben(true);
                if self.bild == 16 {
                    // Noch einmal mit Blick parallel zu den Feldachsen.
                    self.v.blick.yaw = 0.;
                }
            }
            self.bild += 1;
            self.frame = 0;
            return;
        }
        if self.bild == 0 {
            self.referenz = rgb.clone()
        }
        if self.bild == 11 {
            let diff = rgb
                .chunks_exact(3)
                .zip(self.referenz.chunks_exact(3))
                .filter(|(a, b)| a.iter().zip(*b).any(|(x, y)| x.abs_diff(*y) > 1))
                .count();
            println!("Geschlossene Hüllen · {diff} abweichende Pixel über einem Farbwert");
            assert!(diff * 10000 <= w * h);
        }
        if self.glatt {
            println!("Vierfache Kantenglättung mit Schnittkasten und Durchsicht");
            self.fertig(ctx);
            return;
        }
        if (6..=8).contains(&self.bild) {
            // Farbkennungen unabhängig von der CPU aus dem echten Fenster lesen.
            let c = self.m.kamera(self.v.blick, [w, h]);
            let cpu = self.m.rendern(&c, [w, h], self.v.schnitt, None).unwrap();
            let mut passend = 0;
            let mut abweichungen = std::collections::BTreeMap::new();
            let mut belegt = Vec::new();
            let mut arten = std::collections::BTreeMap::new();
            for (i, p) in b.pixels.iter().enumerate() {
                // egui dithert die Hintergrundfläche um einen Farbwert.
                // Alle Test-IDs haben einen Blauwert unter 160.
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
            8 => Ansicht::Korb,
            9 => Ansicht::Korb,
            10 => Ansicht::Gesamt,
            11 => Ansicht::Korb,
            12 => {
                println!(
                    "Gesamtmodell {:.2} FPS · Ziel 30 FPS {}",
                    self.rate,
                    if self.rate >= 30. {
                        "erreicht"
                    } else {
                        "verfehlt"
                    }
                );
                assert_eq!(self.m.anzahl(), ETAGE as usize);
                self.fertig(ctx);
                return;
            }
            _ => unreachable!(),
        };
        ansicht(&mut self.m, &mut self.v, modus);
        match self.bild {
            5..=7 => self.m.kennfarben(true),
            8 => self.glas(),
            9 => {
                let bericht = prueffeld(&mut self.m).unwrap();
                println!(
                    "Markiert · {} Paare · {} Deckungsfehler",
                    bericht.kollisionen.len(),
                    bericht.deckung.len()
                );
            }
            10 => einschluss(&mut self.m),
            11 => {
                let n = (ETAGEN - 1) * 100;
                self.laden = Some(Ladung::wechsel(&mut self.m, n..n + 58, block));
            }
            _ => {}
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
        let messen = self.vergleich.is_none() && matches!(self.bild, 0 | 5 | 11 | 12 | 13);
        if messen {
            if self.frame == 0 && self.bild == 0 {
                println!(
                    "{} Stäbe und {} Betonbauteile geladen nach {:?}",
                    ETAGEN * STAHL,
                    ETAGEN * 320,
                    self.start.elapsed()
                );
            }
            if (21..=140).contains(&self.frame) {
                self.intervalle
                    .push((jetzt - self.alt).as_secs_f64() * 1000.);
            }
            self.v.blick.yaw =
                -0.68 + self.frame.min(140) as f32 * if self.bild == 12 { 0.003 } else { 0.01 };
            if self.frame == 140 {
                self.intervalle.sort_by(f64::total_cmp);
                let rate = 120000. / self.intervalle.iter().sum::<f64>();
                if self.bild == 0 || self.bild == 13 {
                    self.rate = rate
                }
                println!(
                    "Ansicht {} · {} Objekte im Speicher",
                    self.bild,
                    self.m.anzahl()
                );
                println!(
                    "120 Frames · {:.2} FPS · Median {:.2} ms · P95 {:.2} ms",
                    rate, self.intervalle[60], self.intervalle[113]
                );
                println!(
                    "Maximum {:.2} ms · {} von 120 Bildern über 33⅓ ms",
                    self.intervalle[119],
                    self.intervalle
                        .iter()
                        .filter(|&&ms| ms > 1000. / 30.)
                        .count()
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
            if l.weiter(&mut self.m, if GROSS { 160 } else { 32 }).unwrap() {
                self.laden = None;
                if !self.test {
                    einschluss(&mut self.m);
                    let g = oberstes(&self.m);
                    self.nummer = g * ETAGE + GERADE + 5;
                    let z = g as f64 * HOEHE;
                    self.fenster = [[0.02, 0.01, z - 0.65], [2.25, 1.3, z + 0.29]];
                }
                if self.bild == 13 {
                    ansicht(&mut self.m, &mut self.v, Ansicht::Stahl)
                } else if self.glatt && self.test {
                    self.glas()
                }
            }
            ctx.request_repaint_after(Duration::from_millis(5));
        }
        if self.test {
            if self.laden.is_none() {
                self.messen(ctx);
            }
            ctx.request_repaint();
        }
        if self.laden.is_some() && self.test {
            return;
        }
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE)
            .show(ctx, |ui| {
                if !self.test {
                    ui.heading(format!(
                        "Rohbau  ·  {ETAGEN} Geschosse  ·  {} Objekte",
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
                                    self.meldung.clear();
                                    ansicht(&mut self.m, &mut self.v, modus)
                                }
                            }
                            if ui.button("Durchsicht").clicked() {
                                self.glas()
                            }
                            if ui.button("Prüffeld").clicked() {
                                ansicht(&mut self.m, &mut self.v, Ansicht::Korb);
                                self.meldung = match prueffeld(&mut self.m) {
                                    Ok(b) => format!(
                                        "Rot · {} Kollisionen    Violett · {} Deckungsfehler",
                                        b.kollisionen.len(),
                                        b.deckung.len()
                                    ),
                                    Err(e) => e,
                                };
                            }
                            ui.checkbox(&mut self.v.cpu, "CPU");
                            if self.v.cpu {
                                ui.checkbox(&mut self.v.glatt, "Glätten");
                            }
                        });
                        ui.horizontal_wrapped(|ui| {
                            ui.label("Geschoss");
                            ui.add(egui::DragValue::new(&mut self.etage).range(1..=ETAGEN));
                            if ui.button("Nur dieses laden").clicked() {
                                ansicht(&mut self.m, &mut self.v, Ansicht::Gesamt);
                                let n = (self.etage - 1) * 100;
                                self.laden = Some(Ladung::wechsel(&mut self.m, n..n + 58, block));
                                self.v.blick.ziel =
                                    Some(([50., 50., (self.etage - 1) as f64 * HOEHE], 115.));
                            }
                            if ui.button("Alles laden").clicked() {
                                ansicht(&mut self.m, &mut self.v, Ansicht::Gesamt);
                                self.laden = Some(Ladung::wechsel(&mut self.m, nummern(), block));
                            }
                            if ui.button("Block freilegen").clicked() {
                                if let Some(n) = self.m.blocknummer(self.nummer) {
                                    self.m.durchsicht(n, true);
                                }
                            }
                            let mut aktiv = self.m.kasten().is_some();
                            if ui.checkbox(&mut aktiv, "Schnittkasten").changed() {
                                self.m.schneiden(aktiv.then(|| {
                                    Kasten::neu(self.fenster[0], self.fenster[1]).unwrap()
                                }));
                            }
                            ui.label(&self.meldung);
                        });
                        if self.m.kasten().is_some() {
                            ui.horizontal_wrapped(|ui| {
                                for j in 0..3 {
                                    ui.label(["X", "Y", "Z"][j]);
                                    for i in 0..2 {
                                        let mut wert = self.fenster[i][j];
                                        if ui
                                            .add(
                                                egui::DragValue::new(&mut wert)
                                                    .speed(0.01)
                                                    .suffix(" m"),
                                            )
                                            .changed()
                                        {
                                            let mut neu = self.fenster;
                                            neu[i][j] = wert;
                                            if let Ok(k) = Kasten::neu(neu[0], neu[1]) {
                                                self.fenster = neu;
                                                self.m.schneiden(Some(k))
                                            }
                                        }
                                    }
                                }
                            });
                        }
                        ui.horizontal_wrapped(|ui| {
                            ui.label("Objekt");
                            ui.add(
                                egui::DragValue::new(&mut self.nummer).range(1..=ETAGE * ETAGEN),
                            );
                            ui.label(name(self.nummer));
                            if ui
                                .add_enabled(
                                    self.m.blocknummer(self.nummer).is_some(),
                                    egui::Button::new("Einzeln"),
                                )
                                .clicked()
                            {
                                self.m.isolieren(Some(self.nummer)).unwrap();
                                self.v.schnitt = None;
                                self.m.schneiden(None);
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
                    if self.bild == 11 {
                        assert_eq!(a.instanzen, (320 * ETAGEN) as usize)
                    }
                    if self.laden.is_none() && matches!(self.bild, 0 | 5 | 13..=18) {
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
    let stahl = matches!(
        std::env::args().nth(1).as_deref(),
        Some("--stahl-test" | "--stahl-glatt")
    );
    let glatt = !test
        || matches!(
            std::env::args().nth(1).as_deref(),
            Some("--glatt-test" | "--stahl-glatt")
        );
    let start = if glatt {
        ansicht3d::nativ::geglaettet
    } else {
        ansicht3d::nativ::starten
    };
    start(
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
                m: {
                    let mut m = bestand();
                    m.raumlicht(true);
                    m
                },
                glatt,
                etage: ETAGEN,
                fenster: [[0.02, 0.01, Z - 0.65], [2.25, 1.3, Z + 0.29]],
                meldung: String::new(),
                v: Default::default(),
                laden: Some(if glatt && test && !stahl {
                    Ladung::starten(nummern().filter(|n| n / 100 == ETAGEN - 1).map(block))
                } else {
                    laden()
                }),
                test,
                geraet,
                frame: 0,
                start: Instant::now(),
                alt: Instant::now(),
                intervalle: vec![],
                bild: if stahl {
                    13
                } else if glatt && test {
                    9
                } else {
                    0
                },
                rate: 0.,
                referenz: Vec::new(),
                vergleich: None,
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
