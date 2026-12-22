//! Offline-Probe für die CityJSONSeq-Datei Delft (3DBAG, LoD 2.2).
//! Nur Geometrie, ohne Adressen oder Objektattribute. Keine allgemeine Import-API.
//! SPDX-License-Identifier: AGPL-3.0-only
use ansicht3d::{staebe::*, Blick, Punkt};
use serde_json::Value;
use std::fs::File;
use std::io::{BufRead, BufReader};

type Ergebnis<T> = Result<T, Box<dyn std::error::Error>>;
fn liste(v: &Value) -> Ergebnis<&Vec<Value>> {
    v.as_array().ok_or("Array fehlt".into())
}
fn punkt(v: &Value) -> Ergebnis<Punkt> {
    let mut p = [0.; 3];
    for j in 0..3 {
        p[j] = v[j].as_f64().ok_or("Koordinate fehlt")?
    }
    Ok(p)
}
fn polygon(v: &Value, p: &[Punkt], o: &mut Bauteil) -> Ergebnis<()> {
    let mut ecken = Vec::new();
    let mut loch = Vec::new();
    for ring in liste(v)? {
        if !ecken.is_empty() {
            loch.push(ecken.len())
        }
        for i in liste(ring)? {
            let n = usize::try_from(i.as_u64().ok_or("Index fehlt")?)?;
            ecken.push(*p.get(n).ok_or("Index außerhalb der Punktliste")?);
        }
    }
    // Newell-Normale. Auf die Koordinatenebene mit der größten Fläche
    // projizieren, damit auch lotrechte Fassaden stabil trianguliert werden.
    let a = &ecken[..loch.first().copied().unwrap_or(ecken.len())];
    if a.len() < 3 {
        return Err("Unvollständiger Ring".into());
    }
    let mut n = [0f64; 3];
    for (x, y) in a.iter().zip(a.iter().cycle().skip(1)) {
        for j in 0..3 {
            let (u, w) = ((j + 1) % 3, (j + 2) % 3);
            n[j] += (x[u] - y[u]) * (x[w] + y[w]);
        }
    }
    let achse = (0..3)
        .max_by(|&i, &j| n[i].abs().total_cmp(&n[j].abs()))
        .unwrap();
    let xy: Vec<_> = ecken
        .iter()
        .flat_map(|x| [x[(achse + 1) % 3], x[(achse + 2) % 3]])
        .collect();
    let rgb = if achse == 2 {
        [184, 109, 66]
    } else {
        [186, 195, 205]
    };
    for t in earcutr::earcut(&xy, &loch, 2)
        .map_err(|_| "Triangulierung fehlgeschlagen")?
        .chunks_exact(3)
    {
        o.dreiecke
            .push(([ecken[t[0]], ecken[t[1]], ecken[t[2]]], rgb));
    }
    Ok(())
}
fn main() -> Ergebnis<()> {
    let mut args = std::env::args_os().skip(1);
    let mut zeilen = BufReader::new(File::open(
        args.next().ok_or("Datei delft.city.jsonl angeben")?,
    )?)
    .lines();
    let kopf: Value = serde_json::from_str(&zeilen.next().ok_or("Leere Datei")??)?;
    let mass = punkt(&kopf["transform"]["scale"])?;
    let ort = punkt(&kopf["transform"]["translate"])?;
    let mut objekte = Vec::new();
    let mut min = [f64::INFINITY; 3];
    let mut max = [f64::NEG_INFINITY; 3];
    let mut teile = 0;
    for zeile in zeilen {
        let f: Value = serde_json::from_str(&zeile?)?;
        let mut o = Bauteil {
            id: objekte.len() as u32 + 1,
            dreiecke: Vec::new(),
        };
        let mut p = Vec::new();
        for v in liste(&f["vertices"])? {
            let mut q = punkt(v)?;
            for j in 0..3 {
                q[j] = q[j] * mass[j] + ort[j];
                min[j] = min[j].min(q[j]);
                max[j] = max[j].max(q[j]);
            }
            p.push(q)
        }
        for teil in f["CityObjects"]
            .as_object()
            .ok_or("Objekte fehlen")?
            .values()
        {
            if teil["type"] != "BuildingPart" {
                continue;
            }
            for g in liste(&teil["geometry"])? {
                if g["type"] != "Solid" || g["lod"] != "2.2" {
                    continue;
                }
                teile += 1;
                for schale in liste(&g["boundaries"])? {
                    for ringe in liste(schale)? {
                        polygon(ringe, &p, &mut o)?
                    }
                }
            }
        }
        objekte.push(o);
    }
    let dreiecke: usize = objekte.iter().map(|o| o.dreiecke.len()).sum();
    let mut m = Bestand::neu(min, max)?;
    for (i, block) in objekte.chunks(32).enumerate() {
        m.setzen(Block::bauteile(i as u32, block.to_vec())?)?
    }
    assert_eq!(m.anzahl(), 1115);
    assert_eq!(teile, 1116);
    m.raumlicht(true);
    let size = [1280, 900];
    let c = m.kamera(Blick::default(), size);
    let b = m.rendern_glatt(&c, size, None, None)?;
    let mut sichtbar = std::collections::BTreeSet::new();
    for (i, &id) in b.ids.iter().enumerate() {
        if id != 0 && sichtbar.insert(id) && sichtbar.len() <= 32 {
            let t = m
                .auswahl(&c, size, [i % size[0], i / size[0]], None)
                .ok_or("Leere Auswahl")?;
            assert_eq!(t.id, id);
        }
    }
    assert!(sichtbar.len() >= 32);
    println!(
        "Delft · {} Gebäude · {teile} Teile · {dreiecke} Dreiecke · {} sichtbar · 32 Treffer",
        m.anzahl(),
        sichtbar.len()
    );
    if let Some(datei) = args.next() {
        let mut enc = png::Encoder::new(File::create_new(datei)?, size[0] as u32, size[1] as u32);
        enc.set_color(png::ColorType::Rgb);
        let mut writer = enc.write_header()?;
        writer.write_image_data(b.farben.as_flattened())?;
        writer.finish()?;
    }
    Ok(())
}
