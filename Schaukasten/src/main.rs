//! Ein eigenständiges Programm mit einer rein synthetischen Szene.
//! SPDX-License-Identifier: AGPL-3.0-only
use ansicht3d::{bau, Ansicht, Bezug, Blick, Kennung, Objekt, Paket, Punkt, Quelle, Stand};
use std::collections::BTreeMap;

#[cfg(feature = "fenster")]
mod fenster;

type Quellen = BTreeMap<String, Stand>;

fn objekt(name: &str, ebene: &str) -> Objekt {
    Objekt::neu(Kennung {
        id: name.into(),
        layer: ebene.into(),
        titel: name.into(),
        gruppe: name.into(),
        bezuege: vec![Bezug {
            stand: "formen".into(),
            quelle: Quelle::Fach {
                modul: "Schaukasten".into(),
                objekt: name.into(),
            },
        }],
    })
}

fn szene() -> Result<(Ansicht, Quellen), String> {
    let quellen = Quellen::from([(
        "formen".into(),
        Stand {
            projekt: "Farben".into(),
            modell: "Formen".into(),
            revision: "1".into(),
            pruefwert: "synthetisch-v1".into(),
        },
    )]);
    let mut paket = Paket {
        staende: quellen.clone(),
        ..Default::default()
    };
    let mut basis = objekt("Sockel", "Basis");
    let rand = [[-3., -2.], [3., -2.], [3., 2.], [-3., 2.]];
    bau::koerper(
        &mut basis,
        rand.map(|[x, y]| [x, y, -0.25]),
        rand.map(|[x, y]| [x, y, 0.]),
        [58, 82, 106],
    );
    for i in -2..=2 {
        basis.linien.push((
            [[i as f64, -2., 0.], [i as f64, 2., 0.]],
            [95, 123, 148],
            1.,
        ));
    }
    for i in -1..=1 {
        basis.linien.push((
            [[-3., i as f64, 0.], [3., i as f64, 0.]],
            [95, 123, 148],
            1.,
        ));
    }
    paket.objekte.push(basis);

    let mut w = objekt("Würfel", "Körper");
    bau::stab(
        &mut w,
        [-1.5, -0.5, 0.],
        [-1.5, -0.5, 1.5],
        1.5,
        1.5,
        [242, 107, 63],
    )?;
    paket.objekte.push(w);
    let mut rund = objekt("Zylinder", "Körper");
    let ring = |i: usize, z| {
        let t = i as f64 * std::f64::consts::TAU / 48.;
        [1.5 + 0.8 * t.cos(), -0.5 + 0.8 * t.sin(), z]
    };
    for i in 0..48 {
        let c = [29, 177, 163];
        bau::flaeche(
            &mut rund,
            [ring(i, 0.), ring(i + 1, 0.), ring(i + 1, 1.5), ring(i, 1.5)],
            c,
        );
        rund.dreiecke
            .push(([[1.5, -0.5, 1.5], ring(i, 1.5), ring(i + 1, 1.5)], c));
        rund.dreiecke
            .push(([[1.5, -0.5, 0.], ring(i + 1, 0.), ring(i, 0.)], c));
    }
    paket.objekte.push(rund);
    let mut spitze = objekt("Pyramide", "Spitze");
    let ecken = [
        [-0.8, 0.35, 0.],
        [0.8, 0.35, 0.],
        [0.8, 1.95, 0.],
        [-0.8, 1.95, 0.],
    ];
    for i in 0..4 {
        spitze.dreiecke.push((
            [ecken[i], ecken[(i + 1) % 4], [0., 1.15, 2.4]],
            [250, 193, 51],
        ));
    }
    bau::flaeche(&mut spitze, ecken, [250, 193, 51]);
    paket.objekte.push(spitze);
    Ok((Ansicht::neu(paket, &quellen)?, quellen))
}

fn pruefen(a: &mut Ansicht, quellen: &Quellen) -> Result<(), String> {
    use ansicht3d::egui::{self, pos2, vec2, Event, PointerButton, RawInput};
    a.viewer.blick = Blick {
        yaw: 0.,
        pitch: std::f32::consts::FRAC_PI_2,
        ..Default::default()
    };
    a.viewer.messen = true;
    let ctx = egui::Context::default();
    let size = vec2(600., 400.);
    // Zwei echte Press/Release-Folgen durch die egui-Ereignisverarbeitung.
    // Die Projektion in Ausgabepixeln bleibt unabhängig von der Abtastrate.
    let kamera = a.viewer.blick.kamera(&a.sichtbar().szene(), [600, 400]);
    let mitte = a.sichtbar().szene().mitte;
    let mut erster = None;
    for (x, name) in [(-1.5, "Würfel"), (1.5, "Zylinder")] {
        let p: Punkt = [x, -0.5, 1.5];
        let pos = kamera.screen(ansicht3d::welt(p, mitte));
        let mut aktion = Ok(ansicht3d::Aktion::default());
        for taste in [None, Some(true), Some(false)] {
            let mut events = vec![Event::PointerMoved(pos)];
            if let Some(pressed) = taste {
                events.push(Event::PointerButton {
                    pos,
                    button: PointerButton::Primary,
                    pressed,
                    modifiers: Default::default(),
                });
            }
            let _ = ctx.run(
                RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(pos2(0., 0.), size)),
                    events,
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default()
                        .frame(egui::Frame::NONE)
                        .show(ctx, |ui| {
                            aktion = a.bild(ui, quellen, size);
                        });
                },
            );
        }
        let t = aktion?.treffer.ok_or("Klick ohne Treffer")?;
        assert_eq!(a.aufloesen(&t, quellen)?.id, name);
        assert!((t.punkt_m[2] - 1.5).abs() < 1e-5);
        erster.get_or_insert(t);
    }
    let mass = a.viewer.messung().ok_or("Messung fehlt")?;
    for (ist, soll) in mass.into_iter().zip([3., 0., 0., 3.]) {
        assert!((ist - soll).abs() < 1e-5);
    }
    let t = erster.unwrap();
    let mut neu = quellen.clone();
    neu.get_mut("formen").unwrap().revision = "2".into();
    assert!(a.aufloesen(&t, &neu).is_err());
    let ort = kamera.screen(ansicht3d::welt([-1.5, -0.5, 1.5], mitte));
    let pixel = [ort.x as usize, ort.y as usize];
    let blick = a.viewer.blick;
    let pruefe = |a: &Ansicht, schnitt, name: &str| -> Result<(), String> {
        let bild = a.sichtbar().rendern(blick, [600, 400], schnitt)?;
        assert_eq!(bild.pixel(pixel).ok_or("Raster leer")?.0.id, name);
        assert_eq!(bild.auswahl(pixel).ok_or("Auswahl leer")?.0.id, name);
        Ok(())
    };
    pruefe(a, None, "Würfel")?;
    pruefe(a, Some((2, 0.5, false)), "Würfel")?;
    pruefe(a, Some((2, -0.1, false)), "Sockel")?;
    a.filtern(["Körper".into()].into())?;
    assert!(a.aufloesen(&t, quellen).is_err());
    pruefe(a, None, "Sockel")?;
    println!(
        "Würfel → Zylinder {:.4} m · Schnitt, Filter und Revisionswechsel geprüft",
        mass[3]
    );
    Ok(())
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let (mut a, quellen) = szene()?;
    let args: Vec<_> = std::env::args().skip(1).collect();
    match args.as_slice() {
        #[cfg(feature = "fenster")]
        [modus] if modus == "--fenster" || modus == "--glow" => {
            fenster::start(a, quellen, modus == "--glow")?;
        }
        [modus, pfad] if modus == "--pruefen" => {
            a.abgleichen(&quellen)?;
            let bild = a.sichtbar().rendern(Blick::default(), [960, 640], None)?;
            for id in 1..=4 {
                assert!(bild.bild().ids.iter().filter(|&&i| i == id).count() > 1000);
            }
            let rgb = bild.farben().as_flattened().to_vec();
            drop(bild);
            pruefen(&mut a, &quellen)?;
            let mut png = png::Encoder::new(std::fs::File::create_new(pfad)?, 960, 640);
            png.set_color(png::ColorType::Rgb);
            let mut writer = png.write_header()?;
            writer.write_image_data(&rgb)?;
            writer.finish()?;
            println!("Vier sichtbare Objekte · {pfad} (960 × 640)");
        }
        _ => {
            return Err(
                "Aufruf mit --pruefen bild.png oder mit Feature fenster und --fenster bzw. --glow"
                    .into(),
            )
        }
    }
    Ok(())
}
