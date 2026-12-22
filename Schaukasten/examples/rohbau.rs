//! Synthetisches Darstellungsmodell. Keine Bewehrungsplanung oder Bemessung.
//! SPDX-License-Identifier: AGPL-3.0-only
use ansicht3d::{staebe::*, Blick, Punkt, Rgb};
use std::time::Instant;

const GROSS: bool = cfg!(feature = "gross");
const ETAGEN: u32 = if GROSS { 200 } else { 50 };
const ZULAGEN: u32 = if GROSS { 32 } else { 8 };
const FELD: u32 = 408 + ZULAGEN;
const GERADE: u32 = 100 * FELD;
const BUEGEL: u32 = 4000;
const STAHL: u32 = GERADE + BUEGEL + 2000;
const ETAGE: u32 = STAHL + 320;
#[cfg(feature = "fenster")]
const OBEN: u32 = (ETAGEN - 1) * ETAGE;
const HOEHE: f64 = 3.2;
const Z: f64 = (ETAGEN - 1) as f64 * HOEHE;
const BLAU: Rgb = [28, 105, 154];
const KUPFER: Rgb = [194, 101, 49];
const GRUEN: Rgb = [18, 144, 114];
const GOLD: Rgb = [227, 152, 23];
const VIOLETT: Rgb = [121, 66, 156];
const ROT: Rgb = [181, 52, 66];
fn bestand() -> Bestand {
    Bestand::neu([-1., -1., -3.2], [101., 101., Z + 1.]).unwrap()
}

fn name(id: u32) -> &'static str {
    let i = (id - 1) % ETAGE;
    if i < GERADE {
        match i % FELD {
            0..=399 => "Deckenstab",
            400..=407 => "Längseisen",
            _ => "Zulage",
        }
    } else if i < GERADE + BUEGEL {
        "Bügel"
    } else if i < STAHL {
        "Randeinfassung"
    } else {
        match i - STAHL {
            0..=99 => "Decke",
            100..=199 => "Unterzug",
            200..=299 => "Stütze",
            _ => "Wand",
        }
    }
}
fn quader(id: u32, a: Punkt, b: Punkt, farbe: Rgb) -> Bauteil {
    let [x, y, z] = a;
    let [u, v, w] = b;
    let p = [
        [x, y, z],
        [u, y, z],
        [u, v, z],
        [x, v, z],
        [x, y, w],
        [u, y, w],
        [u, v, w],
        [x, v, w],
    ];
    // Identische Kontaktflächen mit derselben Diagonalen und Reihenfolge
    // triangulieren. So interpolieren beide Seiten genau die gleiche Tiefe.
    let mut dreiecke = Vec::with_capacity(16);
    let mut unten = |a, b, c, d| {
        dreiecke.push(([[a, b, z], [c, b, z], [c, d, z]], farbe));
        dreiecke.push(([[a, b, z], [c, d, z], [a, d, z]], farbe));
    };
    match name(id) {
        "Decke" => {
            for (a, b) in [(y, y + 0.1), (y + 0.1, y + 0.58), (y + 0.58, v)] {
                unten(x, a, u, b)
            }
        }
        "Unterzug" => {
            for (a, b) in [(x, x + 0.1), (x + 0.1, x + 0.58), (x + 0.58, u)] {
                unten(a, y, b, v)
            }
        }
        _ => unten(x, y, u, v),
    }
    for [a, b, c, d] in [
        [4, 5, 6, 7],
        [0, 1, 5, 4],
        [1, 2, 6, 5],
        [2, 3, 7, 6],
        [3, 0, 4, 7],
    ] {
        dreiecke.push(([p[a], p[b], p[c]], farbe));
        dreiecke.push(([p[a], p[c], p[d]], farbe));
    }
    Bauteil { id, dreiecke }
}
fn beton(nr: u32, base: u32, z: f64) -> Result<Block, String> {
    let mut teile = Vec::new();
    for i in 0..100 {
        let x = (i % 10) as f64 * 10.;
        let y = (i / 10) as f64 * 10.;
        let id = base + STAHL + i + 1;
        let art = nr % 100;
        if (art == 0 && i < 10) || (art == 2 && i >= 10) {
            teile.push(quader(
                id,
                [x, y, z],
                [x + 10., y + 10., z + 0.28],
                [193, 202, 210],
            ));
        }
        if (art == 1 && i < 10) || (art == 2 && i >= 10) {
            teile.push(quader(
                id + 100,
                [x, y + 0.1, z - 0.58],
                [x + 10., y + 0.58, z],
                [152, 170, 182],
            ));
        }
        if art == 3 {
            teile.push(quader(
                id + 200,
                [x + 0.1, y + 0.1, z - HOEHE + 0.28],
                [x + 0.58, y + 0.58, z - 0.58],
                [134, 150, 166],
            ));
            if i % 10 == 0 || i % 10 == 5 {
                teile.push(quader(
                    base + STAHL + 301 + i / 10 * 2 + i % 10 / 5,
                    [x + 2., y + 1., z - HOEHE + 0.28],
                    [x + 2.25, y + 9., z],
                    [178, 182, 188],
                ));
            }
        }
    }
    Block::bauteile(nr, teile)
}
fn block(nr: u32) -> Result<Block, String> {
    let g = nr / 100;
    let z = g as f64 * HOEHE;
    let base = g * ETAGE;
    let art = nr % 100;
    if art < 4 {
        return beton(nr, base, z);
    }
    if art >= 54 {
        // Vier Gebäudekanten mit je 500 U-förmigen Randeinfassungen.
        let mut rand = Vec::new();
        for i in 0..500 {
            let t = 0.1 + 0.2 * i as f64;
            let p = |s, h| match art {
                54 => [t, s, z + h],
                55 => [100. - s, t, z + h],
                56 => [t, 100. - s, z + h],
                _ => [s, t, z + h],
            };
            rand.push(Biegestab {
                id: base + GERADE + BUEGEL + (art - 54) * 500 + i + 1,
                punkte: vec![
                    p(0.94, 0.043),
                    p(0.04, 0.043),
                    p(0.04, 0.237),
                    p(0.94, 0.237),
                ],
                radius: 0.007,
                biegeradius: 0.042,
                farbe: GRUEN,
            });
        }
        return Block::gebogen(nr, rand);
    }
    let feld = (art - 4) % 25;
    let mut st = Vec::new();
    let mut b = Vec::new();
    for k in 0..4 {
        let i = (feld / 5 * 2 + k / 2) * 10 + feld % 5 * 2 + k % 2;
        let x = 10. * (i % 10) as f64;
        let y = 10. * (i / 10) as f64;
        if art >= 29 {
            for j in 0..40 {
                let t = x + 0.125 + j as f64 * 0.25;
                let p = |s, h| [t, y + s, z + h];
                b.push(Biegestab {
                    id: base + GERADE + i * 40 + j + 1,
                    punkte: vec![
                        p(0.15, -0.53),
                        p(0.53, -0.53),
                        p(0.53, 0.145),
                        p(0.15, 0.145),
                        p(0.15, -0.53),
                    ],
                    radius: 0.006,
                    biegeradius: 0.04,
                    farbe: GOLD,
                });
            }
            continue;
        }
        let mut id = base + i * FELD;
        let mut eintrag = |achse, radius, farbe| {
            id += 1;
            st.push(Stab {
                id,
                achse,
                radius,
                farbe,
            });
        };
        for lage in [0., 0.124] {
            for quer in [false, true] {
                for j in 0..100 {
                    let a = 0.05 + 0.1 * j as f64;
                    let p = |s| {
                        if quer {
                            [x + a, y + s, z + lage + 0.088]
                        } else {
                            [x + s, y + a, z + lage + 0.068]
                        }
                    };
                    eintrag([p(0.05), p(9.95)], 0.008, if quer { KUPFER } else { BLAU });
                }
            }
        }
        for h in [-0.50, 0.115] {
            for j in 0..4 {
                let s = y + 0.185 + 0.103 * j as f64;
                eintrag([[x + 0.05, s, z + h], [x + 9.95, s, z + h]], 0.012, ROT);
            }
        }
        for j in 0..ZULAGEN {
            let t = x + 0.20 + j as f64 * 0.20;
            eintrag(
                [[t, y + 0.07, z + 0.17], [t, y + 3.1, z + 0.17]],
                0.009,
                VIOLETT,
            );
        }
    }
    if art >= 29 {
        Block::gebogen(nr, b)
    } else {
        Block::neu(nr, st)
    }
}
fn nummern() -> impl Iterator<Item = u32> {
    (0..ETAGEN).flat_map(|g| (0..58).map(move |typ| g * 100 + typ))
}
#[cfg(feature = "fenster")]
fn laden() -> Ladung {
    Ladung::gepuffert(nummern().map(block), 32)
}
// Die Schenkel liegen vollständig in der Vereinigung von Platte und Unterzug.
#[cfg(feature = "fenster")]
fn einschluss(m: &mut Bestand) {
    for g in 0..ETAGEN {
        let n = g * 100;
        if m.blocknummer(g * ETAGE + 1).is_none() {
            continue;
        }
        for nr in n + 4..n + 58 {
            m.eingeschlossen(nr, &[n, n + 1, n + 2]).unwrap()
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Ansicht {
    Gesamt,
    Offen,
    Korb,
    Rand,
    Schnitt,
    Stahl,
}
fn oberstes(m: &Bestand) -> u32 {
    (0..ETAGEN)
        .rev()
        .find(|g| m.blocknummer(g * ETAGE + 1).is_some())
        .unwrap_or(0)
}
fn ansicht(m: &mut Bestand, v: &mut StabViewer, modus: Ansicht) {
    let g = oberstes(m);
    let z = g as f64 * HOEHE;
    m.isolieren(None).unwrap();
    m.kennfarben(false);
    m.schneiden(None);
    m.markieren(&Pruefbericht::default());
    for nr in nummern() {
        m.durchsicht(nr, false);
        let oben = nr / 100 == g;
        let art = nr % 100;
        let an = match modus {
            Ansicht::Gesamt => true,
            Ansicht::Offen => art >= 2,
            Ansicht::Korb | Ansicht::Rand => oben && art >= 2,
            Ansicht::Schnitt => oben,
            Ansicht::Stahl => art >= 4,
        };
        m.sichtbar(nr, an);
    }
    v.blick = Blick::default();
    if m.anzahl() == ETAGE as usize {
        v.blick.ziel = Some(([50., 50., z], 115.));
    }
    v.wahl = None;
    v.schnitt = None;
    let (ziel, spanne, yaw, pitch) = match modus {
        Ansicht::Korb => ([1.2, 0.36, z - 0.19], 1.45, -0.72, 0.23),
        Ansicht::Rand => ([1.1, 0.18, z + 0.14], 0.64, -0.58, 0.37),
        Ansicht::Schnitt => {
            v.schnitt = Some((1, 0.32, true));
            ([1.3, 0.32, z - 0.25], 2.1, -0.52, 0.28)
        }
        _ => return,
    };
    v.blick.ziel = Some((ziel, spanne));
    v.blick.yaw = yaw;
    v.blick.pitch = pitch;
}

// Prüfbereich im vorderen Deckenfeld. Die Grenzwerte sind Testparameter.
fn prueffeld(m: &mut Bestand) -> Result<Pruefbericht, String> {
    let basis = oberstes(m) * ETAGE;
    let ids: Vec<_> = (basis + 1..=basis + 400)
        .chain(basis + 409..=basis + FELD)
        .collect();
    let mut bericht = m.pruefen(&ids, 0., Some((basis + STAHL + 1, 0.05)))?;
    // Die vier benachbarten Felder des Eckblocks gemeinsam prüfen.
    let g = oberstes(m);
    let felder = [0, 1, 10, 11].map(|i| feld_ids(g, i));
    bericht.kollisionen = m.pruefen_felder(&felder, 0.)?.kollisionen;
    m.markieren(&bericht);
    Ok(bericht)
}
// Jeder Randstab gehört zu genau einem angrenzenden Feld. Die Zuordnung
// berücksichtigt, dass die vier Randblöcke jeweils 500 Stäbe enthalten.
fn feld_ids(g: u32, i: u32) -> Vec<u32> {
    let basis = g * ETAGE;
    let reihe = i / 10;
    let spalte = i % 10;
    let start = basis + i * FELD;
    let mut ids: Vec<_> = (start + 1..=start + FELD).collect();
    let b = basis + GERADE + i * 40;
    ids.extend(b + 1..=b + 40);
    for (seite, am_rand, index) in [
        (0, reihe == 0, spalte),
        (1, spalte == 9, reihe),
        (2, reihe == 9, spalte),
        (3, spalte == 0, reihe),
    ] {
        if am_rand {
            let u = basis + GERADE + BUEGEL + seite * 500 + index * 50;
            ids.extend(u + 1..=u + 50)
        }
    }
    ids
}
// Gegenprobe über alle Felder und Geschosse. Der zweite Lauf verlängert
// ein Längseisen je Geschoss absichtlich bis ins nächste Feld.
fn kollisionen() -> Result<(), String> {
    let mut m = bestand();
    for n in nummern() {
        m.setzen(block(n)?)?
    }
    let gruppen: Vec<_> = (0..ETAGEN)
        .flat_map(|g| (0..100).map(move |i| feld_ids(g, i)))
        .collect();
    let summe: usize = gruppen.iter().map(Vec::len).sum();
    assert_eq!(summe, (ETAGEN * STAHL) as usize);
    let start = Instant::now();
    let bericht = m.pruefen_felder(&gruppen, 0.)?;
    let basis = bericht.kollisionen.len();
    println!(
        "{summe} Stäbe · {} Felder · {basis} Paare in {:?}",
        gruppen.len(),
        start.elapsed()
    );
    if GROSS {
        assert_eq!(basis, 1_628_000)
    }
    for g in 0..ETAGEN {
        let mut st = Vec::new();
        for i in [0, 1, 10, 11] {
            let a = g * ETAGE + i * FELD;
            for id in a + 1..=a + FELD {
                st.push(*m.stab(id).ok_or("Stab fehlt")?)
            }
        }
        st[400].achse[1][0] = 10.10;
        m.setzen(Block::neu(g * 100 + 4, st)?)?;
    }
    let start = Instant::now();
    let nachher = m.pruefen_felder(&gruppen, 0.)?;
    let mut neu = Vec::new();
    let mut alt = bericht.kollisionen.iter().peekable();
    for p in &nachher.kollisionen {
        if alt
            .peek()
            .is_some_and(|b| (b.stab, b.gegenueber) == (p.stab, p.gegenueber))
        {
            alt.next();
        } else {
            neu.push((p.stab, p.gegenueber))
        }
    }
    assert!(alt.next().is_none(), "Vorhandenes Paar verloren");
    let erwartet: Vec<_> = (0..ETAGEN)
        .map(|g| {
            let a = g * ETAGE + 401;
            (a, a + FELD)
        })
        .collect();
    assert_eq!(neu, erwartet);
    println!(
        "{} Paare · alle {} zusätzlichen Feldübertritte gefunden in {:?}",
        nachher.kollisionen.len(),
        neu.len(),
        start.elapsed()
    );
    Ok(())
}
fn felder() -> Result<(), String> {
    let start = Instant::now();
    let mut m = bestand();
    let mut geprueft = 0;
    let mut paare = 0;
    let mut deckung = 0;
    for g in 0..ETAGEN {
        let n = g * 100;
        for nr in n..n + 58 {
            m.setzen(block(nr)?)?
        }
        let mut gesehen = std::collections::HashSet::new();
        for i in 0..100 {
            let ids = feld_ids(g, i);
            assert!(ids.iter().all(|&id| gesehen.insert(id)));
            // Deckung gegen die geschlossene Außenhaut des T-Querschnitts.
            // Das mittlere Feld der Plattenunterseite und die Oberseite
            // des Unterzugs liegen im Inneren und entfallen auf beiden Seiten.
            let slab = g * ETAGE + STAHL + i + 1;
            let mut platte = m.bauteil(slab).unwrap().dreiecke.clone();
            let mut balken = m.bauteil(slab + 100).unwrap().dreiecke.clone();
            platte.drain(2..4);
            balken.drain(6..8);
            platte.extend(balken);
            let id = ETAGEN * ETAGE + 1;
            m.setzen(Block::bauteile(
                n + 58,
                vec![Bauteil {
                    id,
                    dreiecke: platte,
                }],
            )?)?;
            let bericht = m.pruefen(&ids, 0., Some((id, 0.05)))?;
            paare += bericht.kollisionen.len();
            deckung += bericht.deckung.len();
        }
        assert_eq!(gesehen.len(), STAHL as usize);
        geprueft += gesehen.len();
        for nr in n..=n + 58 {
            m.entfernen(nr);
        }
        if (g + 1) % 10 == 0 || g == 0 {
            println!(
                "Geschoss {} · {geprueft} Stäbe · {paare} Paare · {deckung} Deckungsfehler · {:?}",
                g + 1,
                start.elapsed()
            );
        }
    }
    assert_eq!(geprueft, (STAHL * ETAGEN) as usize);
    assert!(paare > 0 && deckung > 0);
    Ok(())
}
fn pruefen() -> Result<(), String> {
    let mut m = bestand();
    let start = Instant::now();
    for nr in nummern() {
        m.setzen(block(nr)?)?
    }
    println!("{} Objekte in {:?}", m.anzahl(), start.elapsed());
    assert_eq!(m.anzahl(), (ETAGE * ETAGEN) as usize);
    for id in 1..=ETAGE * ETAGEN {
        let i = (id - 1) % ETAGE;
        if i < GERADE {
            assert_eq!(m.stab(id).unwrap().id, id)
        } else if i < STAHL {
            assert_eq!(m.biegestab(id).unwrap().id, id)
        } else {
            assert_eq!(m.bauteil(id).unwrap().id, id)
        }
    }
    if GROSS {
        assert_eq!(ETAGEN * STAHL, 10_000_000)
    }
    let mut v = StabViewer::default();
    m.raumlicht(true);
    for (modus, art) in [
        (Ansicht::Gesamt, "Decke"),
        (Ansicht::Offen, "Unterzug"),
        (Ansicht::Korb, "Bügel"),
        (Ansicht::Rand, "Randeinfassung"),
        (Ansicht::Schnitt, "Bügel"),
        (Ansicht::Stahl, "Deckenstab"),
    ] {
        ansicht(&mut m, &mut v, modus);
        let size = [960, 600];
        let c = m.kamera(v.blick, size);
        let start = Instant::now();
        let b = m.rendern(&c, size, v.schnitt, None)?;
        let zeit = start.elapsed();
        let orte: Vec<_> = b
            .ids
            .iter()
            .enumerate()
            .filter(|(_, id)| **id != 0 && name(**id) == art)
            .map(|(i, _)| i)
            .collect();
        println!("{art} · {zeit:?} · {} Pixel", orte.len());
        assert!(orte.len() >= 32);
        for j in 0..32 {
            let i = orte[j * orte.len() / 32];
            let t = m
                .auswahl(&c, size, [i % 960, i / 960], v.schnitt)
                .ok_or("Leeres Pixel")?;
            assert_eq!(t.id, b.ids[i]);
        }
    }
    let bericht = prueffeld(&mut m)?;
    println!(
        "Prüffeld · {} Paare · {} Deckungsfehler",
        bericht.kollisionen.len(),
        bericht.deckung.len()
    );
    assert!(!bericht.deckung.is_empty() && !bericht.kollisionen.is_empty());
    let mut l = Ladung::wechsel(&mut m, 0..58, block);
    while !l.weiter(&mut m, 32)? {
        std::thread::yield_now()
    }
    assert_eq!(m.anzahl(), ETAGE as usize);
    let mut l = Ladung::wechsel(&mut m, 100..158, block);
    while !l.weiter(&mut m, 32)? {
        std::thread::yield_now()
    }
    assert!(m.stab(1).is_none() && m.stab(ETAGE + 1).is_some());
    println!("Geschosswechsel · {} Objekte", m.anzahl());
    Ok(())
}
#[cfg(feature = "fenster")]
#[path = "rohbau/fenster.rs"]
mod fenster;
fn main() -> Result<(), Box<dyn std::error::Error>> {
    match std::env::args().nth(1).as_deref() {
        Some("--pruefen") => pruefen()?,
        Some("--felder")=>felder()?,
        Some("--kollisionen")=>kollisionen()?,
        #[cfg(feature = "fenster")]
        Some("--fenster") => fenster::start(false)?,
        #[cfg(feature = "fenster")]
        Some("--stahl-test"|"--stahl-glatt"|"--gpu-test"|"--glatt-test") => fenster::start(true)?,
        _ => {
            return Err(
                "Option --pruefen, --felder, --kollisionen oder mit Feature fenster --fenster, --glatt-test, --gpu-test, --stahl-glatt bzw. --stahl-test wählen."
                    .into(),
            )
        }
    }
    Ok(())
}
