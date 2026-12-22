//! Synthetische Lastprobe für die Stabbibliothek. Alle Maße in Metern.
//! SPDX-License-Identifier: AGPL-3.0-only
use ansicht3d::{staebe::*, Blick};
use std::time::Instant;

const N: u32 = 625;
const PRO_BLOCK: u32 = 1600;
const ZIEL: u32 = (N - 1) * PRO_BLOCK + 400;
fn bestand() -> Bestand {
    Bestand::neu([650000., 5100000., -0.1], [650100., 5100100., 77.2]).unwrap()
}

// 25 Geschosse mit 5 × 5 Blöcken zu je vier Feldern. Je Feld zwei Lagen,
// je Lage zwei Richtungen mit 100 Achsen im Abstand von zehn Zentimetern.
fn block(nr: u32, wechsel: bool) -> Result<Block, String> {
    blockfarben(nr, wechsel, false)
}
fn blockfarben(nr: u32, wechsel: bool, kennung: bool) -> Result<Block, String> {
    let mut daten = Vec::with_capacity(PRO_BLOCK as usize);
    for feld in 0..4 {
        let x = 650000. + f64::from(nr % 5 * 20 + feld % 2 * 10);
        let y = 5100000. + f64::from(nr / 5 % 5 * 20 + feld / 2 * 10);
        for lage in 0..2 {
            for richtung in 0..2 {
                let z =
                    f64::from(nr / 25) * 3.2 + f64::from(lage) * 0.17 + f64::from(richtung) * 0.02;
                for i in 0..100 {
                    let id = nr * PRO_BLOCK + daten.len() as u32 + 1;
                    let abstand = 0.05 + f64::from(i) * 0.1;
                    let ort = |t| {
                        if richtung == 0 {
                            [x + t, y + abstand, z]
                        } else {
                            [x + abstand, y + t, z]
                        }
                    };
                    let farbe = if kennung {
                        let [r, g, b, _] = id.to_le_bytes();
                        [r, g, b]
                    } else if wechsel && id == ZIEL {
                        [16, 225, 32]
                    } else if richtung == 0 {
                        [42, 119, 155]
                    } else {
                        [195, 108, 53]
                    };
                    daten.push(Stab {
                        id,
                        achse: [ort(0.05), ort(9.95)],
                        radius: 0.008,
                        farbe,
                    });
                }
            }
        }
    }
    Block::neu(nr, daten)
}
fn laden() -> Ladung {
    Ladung::starten((0..N).map(|nr| block(nr, false)))
}
fn detail(m: &mut Bestand, v: &mut StabViewer, an: bool) {
    m.isolieren(None).unwrap();
    for nr in 0..N {
        m.sichtbar(nr, !an || nr >= N - 25);
    }
    v.blick = Blick::default();
    v.wahl = None;
    v.schnitt = None;
    if an {
        v.blick.yaw = 0.;
        v.blick.pitch = std::f32::consts::FRAC_PI_2;
        assert!(v.fokus(m, ZIEL, 2.));
    }
}
fn pruefen() -> Result<(), String> {
    let mut m = bestand();
    let mut ladung = laden();
    let start = Instant::now();
    while !ladung.weiter(&mut m, 8)? {
        std::thread::yield_now();
    }
    assert_eq!(m.anzahl(), 1_000_000);
    println!("Eine Million Stäbe geladen in {:?}", start.elapsed());
    for id in 1..=N * PRO_BLOCK {
        assert_eq!(m.stab(id).unwrap().id, id);
    }
    let mut v = StabViewer::default();
    for nah in [false, true] {
        detail(&mut m, &mut v, nah);
        let size = [960, 600];
        let c = m.kamera(v.blick, size);
        let start = Instant::now();
        let b = m.rendern(&c, size, None, None)?;
        let dauer = start.elapsed();
        let orte: Vec<_> = b
            .ids
            .iter()
            .enumerate()
            .filter(|(_, id)| **id != 0)
            .map(|(i, _)| i)
            .collect();
        assert!(orte.len() >= 200);
        let start = Instant::now();
        for j in 0..200 {
            let i = orte[j * orte.len() / 200];
            let t = m
                .auswahl(&c, size, [i % 960, i / 960], None)
                .ok_or("Treffer fehlt")?;
            assert_eq!(t.id, b.ids[i], "Pixel {i}");
            assert_eq!(t.schematisch, !nah);
        }
        println!(
            "Detail={nah} · CPU-Bild {dauer:?} · 200/200 Treffer in {:?}",
            start.elapsed()
        );
    }
    let c = m.kamera(v.blick, [960, 600]);
    assert_eq!(
        m.auswahl(&c, [960, 600], [480, 300], None).unwrap().id,
        ZIEL
    );
    let start = Instant::now();
    m.setzen(block(N - 1, true)?)?;
    assert_eq!(m.stab(ZIEL).unwrap().farbe, [16, 225, 32]);
    println!("Ein Block ersetzt in {:?}", start.elapsed());
    Ok(())
}

#[cfg(feature = "fenster")]
#[path = "bewehrung/fenster.rs"]
mod fenster;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    match std::env::args().nth(1).as_deref() {
        Some("--pruefen") => pruefen()?,
        #[cfg(feature = "fenster")]
        Some("--fenster") => fenster::start(false)?,
        #[cfg(feature = "fenster")]
        Some("--gpu-test") => fenster::start(true)?,
        _ => {
            return Err(
                "Option --pruefen oder mit Feature fenster --fenster bzw. --gpu-test wählen."
                    .into(),
            )
        }
    }
    Ok(())
}
