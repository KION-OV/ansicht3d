//! Eine unabhängige Messanwendung mit zwei übereinanderliegenden Flächen.
//! Die Szene und alle Bezüge sind synthetisch. Die Engine kommt per Git.
//! SPDX-License-Identifier: AGPL-3.0-only
mod einbau;

use ansicht3d::{
    bau, treffer, welt, Bezug, Bild, Blick, Darstellung, Kennung, Objekt, Paket, Quelle, Stand,
};
use std::collections::BTreeSet;

fn platte(name: &str, y: f64, farbe: [u8; 3]) -> Objekt {
    // Die Fachkennung bleibt bei einer neuen Rasterung oder einem Ebenenwechsel
    // erhalten. Die numerische Treffer-ID gilt nur für das aktuelle Modell.
    let mut teil = Objekt::neu(Kennung {
        id: name.into(),
        layer: name.into(),
        titel: name.into(),
        gruppe: "Messplatz".into(),
        bezuege: vec![Bezug {
            stand: "Pruefstand".into(),
            quelle: Quelle::Fach {
                modul: "Messung".into(),
                objekt: name.into(),
            },
        }],
    });
    // Die XZ-Querschnitte stehen 10 mm auseinander. Die Eckreihenfolge ergibt
    // eine Normale in +Y, der Richtung vom ersten zum zweiten Querschnitt.
    let ebene = |t| {
        [[-1.0, -0.5], [-1.0, 0.5], [1.0, 0.5], [1.0, -0.5]]
            .map(|[x, z]| [730000. + x, y + t, 900. + z])
    };
    bau::koerper(&mut teil, ebene(0.), ebene(0.01), farbe);
    teil
}

fn main() -> Result<(), String> {
    let mut szene = Paket::default();
    szene.staende.insert(
        "Pruefstand".into(),
        Stand {
            projekt: "Labor".into(),
            modell: "Schichten".into(),
            revision: "1".into(),
            pruefwert: "synthetisch-1".into(),
        },
    );
    szene
        .objekte
        .push(platte("Traeger", 5100000.025, [25, 70, 120]));
    szene
        .objekte
        .push(platte("Messblech", 5100000.000, [255, 166, 0]));
    // Eine CPU-Zeichenfläche genügt. Die Anwendung öffnet kein Fenster.
    let kontext = egui::Context::default();
    for (aus, ziel, tiefe) in [
        (BTreeSet::new(), "Messblech", 5100000.000),
        (
            BTreeSet::from(["Messblech".to_owned()]),
            "Traeger",
            5100000.025,
        ),
    ] {
        // Zuerst muss die vordere Platte getroffen werden. Beim zweiten
        // Durchlauf blendet der Host ihre Ebene aus und trifft den Träger.
        let modell = szene.bauen(&aus)?;
        let z = modell.szene();
        let blick = Blick {
            yaw: 0.,
            pitch: 0.,
            ..Default::default()
        };
        let bild = Bild::bauen(
            &kontext,
            &z,
            blick,
            Darstellung {
                size: [400, 240],
                ss: 1,
                wahl: None,
                glas: None,
                schnitt: None,
                gpu: false,
            },
            |_| {},
        );
        // Erst den großen Weltursprung in f64 abziehen, dann in den
        // Bildschirmraum projizieren. So bleiben 25 mm auflösbar.
        let pos = bild
            .cam
            .screen(welt([730000., 5100000., 900.], z.mitte))
            .to_vec2();
        let (id, _, ort) = treffer::Index::neu(&z).punkt(&z, &bild, pos, None, true);
        let y = ort.ok_or("Kein Messpunkt")?[1];
        // Zwei getrennte Wege müssen dasselbe Objekt liefern. Der Strahl
        // liefert zusätzlich die getroffene Oberfläche in Weltkoordinaten.
        assert_eq!(id, bild.hit(pos));
        assert_eq!(modell.kennung(id).ok_or("Keine Kennung")?.id, ziel);
        assert!((y - tiefe).abs() < 1e-6);
        println!("{ziel} bei y = {y:.6} m. Auswahl und Tiefenpuffer stimmen überein.");
    }
    // Zusätzlich die normale egui-Einbindung aus der Anleitung ausführen.
    // Nur der Messplatz kennt den erwarteten Stand schon beim Aufbau.
    // Im Fachprogramm kommt er unabhängig aus dem geöffneten Projekt.
    let mut erwartet = szene.staende.clone();
    let mut ansicht = einbau::laden(szene, &erwartet)?;
    let zeichnen = |ansicht: &mut _, erwartet: &_| {
        let eingabe = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(720., 600.),
            )),
            ..Default::default()
        };
        let mut ergebnis = None;
        let ausgabe = kontext.run(eingabe, |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                ergebnis = Some(einbau::zeichnen(ui, ansicht, erwartet));
            });
        });
        (
            ergebnis.expect("Die Ansicht wurde nicht aufgerufen"),
            ausgabe,
        )
    };
    let (wahl, ausgabe) = zeichnen(&mut ansicht, &erwartet);
    assert!(wahl?.is_none()); // Ohne Mausklick gibt es keinen Rücksprung.
    assert!(ausgabe
        .textures_delta
        .set
        .iter()
        .any(|(id, bild)| { *id != egui::TextureId::default() && bild.image.width() > 400 }));

    // Nach einer Revision darf das alte Modell keine Auswahl mehr liefern.
    erwartet.get_mut("Pruefstand").unwrap().revision = "2".into();
    assert!(zeichnen(&mut ansicht, &erwartet).0.is_err());
    println!("egui hat das Modell gezeichnet und die veraltete Revision zurückgewiesen.");
    Ok(())
}
