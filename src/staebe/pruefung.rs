//! Geometrische Vorprüfung ausgewählter Stäbe, unabhängig von Sichtfiltern.
//! SPDX-License-Identifier: AGPL-3.0-only
use super::*;
use crate::{kreuz, mal, plus};

/// Kleinster freier Abstand für ein beanstandetes Paar. Alle Maße in Metern.
#[derive(Clone, Copy, Debug)]
pub struct Befund {
    /// Erste Stabnummer.
    pub stab: u32,
    /// Zweiter Stab oder der zugeordnete Betonkörper.
    pub gegenueber: u32,
    /// Negativ bei Durchdringung oder einer außerhalb liegenden Achse.
    pub abstand: f64,
}
/// Ergebnis für genau die übergebene Teilmenge eines unveränderten Modells.
#[derive(Default, Debug)]
pub struct Pruefbericht {
    /// Abstände unter dem geforderten freien Abstand. Jedes Paar erscheint einmal.
    pub kollisionen: Vec<Befund>,
    /// Unterschreitungen der vorgegebenen Betondeckung.
    pub deckung: Vec<Befund>,
}
fn dot(a: Punkt, b: Punkt) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn punkt(p: Punkt, [a, b]: [Punkt; 2]) -> f64 {
    let d = minus(b, a);
    let t = (dot(minus(p, a), d) / dot(d, d)).clamp(0., 1.);
    norm(minus(p, plus(a, mal(d, t))))
}
// Im Inneren beider Segmente steht die kürzeste Verbindung senkrecht
// auf beiden Geraden. Sonst genügt das Minimum der vier Randfälle.
fn abstand2(x: [Punkt; 2], y: [Punkt; 2]) -> f64 {
    let [a, b] = x;
    let [c, d] = y;
    let u = minus(b, a);
    let v = minus(d, c);
    let n = kreuz(u, v);
    let q = dot(n, n);
    if q > 0. {
        let w = minus(c, a);
        let s = dot(kreuz(w, v), n) / q;
        let t = dot(kreuz(w, u), n) / q;
        if (0. ..=1.).contains(&s) && (0. ..=1.).contains(&t) {
            return dot(w, n).abs() / q.sqrt();
        }
    }
    punkt(a, y)
        .min(punkt(b, y))
        .min(punkt(c, x))
        .min(punkt(d, x))
}
fn kanten([a, b, c]: [Punkt; 3]) -> [[Punkt; 2]; 3] {
    [[a, b], [b, c], [c, a]]
}
fn innen(p: Punkt, t: [Punkt; 3], n: Punkt) -> bool {
    kanten(t)
        .iter()
        .all(|&[a, b]| dot(kreuz(minus(b, a), minus(p, a)), n) >= 0.)
}
fn strahl(p: Punkt, d: Punkt, t: [Punkt; 3]) -> Option<f64> {
    let [a, b, c] = t;
    let n = kreuz(minus(b, a), minus(c, a));
    let nenner = dot(d, n);
    if nenner == 0. {
        return None;
    }
    let s = dot(minus(a, p), n) / nenner;
    (s >= 0. && innen(plus(p, mal(d, s)), t, n)).then_some(s)
}
fn flaeche(x: [Punkt; 2], t: [Punkt; 3]) -> f64 {
    if strahl(x[0], minus(x[1], x[0]), t).is_some_and(|s| s <= 1.) {
        return 0.;
    }
    let [a, b, c] = t;
    let n = kreuz(minus(b, a), minus(c, a));
    let mut min = f64::INFINITY;
    for p in x {
        if innen(p, t, n) {
            min = min.min(dot(minus(p, a), n).abs() / norm(n))
        }
    }
    for e in kanten(t) {
        min = min.min(abstand2(x, e))
    }
    min
}
fn enthalten(p: Punkt, o: &Bauteil) -> bool {
    // Ungerade Zahl der Durchtritte. Treffer beider Dreiecke derselben
    // Diagonale zählen nur einmal. Geschlossene Hülle vorausgesetzt.
    let mut werte: Vec<_> = o
        .dreiecke
        .iter()
        .filter_map(|(t, _)| strahl(p, [1., 0.413273, 0.297461], *t))
        .collect();
    werte.sort_by(f64::total_cmp);
    werte.dedup_by(|a, b| (*a - *b).abs() < 1e-8);
    werte.len() % 2 == 1
}
struct Teil {
    stab: Stab,
    min: Punkt,
    max: Punkt,
}
impl Bestand {
    /// Prüft freie Abstände zwischen den angegebenen Stäben und optional
    /// ihre Deckung in einem zugeordneten geschlossenen Dreiecksnetz.
    /// `beton` enthält Bauteilnummer und geforderte Deckung in Metern.
    /// Für Abschnitte einer Bewehrungskorbgruppe aufrufen. Die Achsenstücke
    /// werden als Kapseln mit runden Enden angenähert. Bögen folgen der
    /// Detailunterteilung. Keine normgerechte Bemessung oder Freigabe.
    pub fn pruefen(
        &self,
        ids: &[u32],
        frei: f64,
        beton: Option<(u32, f64)>,
    ) -> Result<Pruefbericht, String> {
        if !frei.is_finite() || frei < 0. || beton.is_some_and(|(_, d)| !d.is_finite() || d < 0.) {
            return Err("Ungültige Abstände.".into());
        }
        let mut aus = Pruefbericht::default();
        let mut teile = Vec::new();
        let mut gesehen = HashSet::new();
        let koerper = beton
            .map(|(id, d)| self.bauteil(id).map(|o| (o, d)).ok_or("Betonkörper fehlt."))
            .transpose()?;
        for &id in ids {
            if !gesehen.insert(id) {
                continue;
            }
            let start = teile.len();
            let mut add = |s: Stab| {
                let [a, b] = s.achse;
                let r = f64::from(s.radius);
                teile.push(Teil {
                    stab: s,
                    min: std::array::from_fn(|j| a[j].min(b[j]) - r),
                    max: std::array::from_fn(|j| a[j].max(b[j]) + r),
                });
            };
            let &(nr, i) = self.objekt.get(&id).ok_or("Stab fehlt.")?;
            match &self.bloecke[&nr].inhalt {
                Inhalt::Gerade(s) => add(s[i]),
                Inhalt::Gebogen(k, _) => k[i].teile(false, |s, _| add(s)),
                _ => return Err("Eine Stabnummer verweist auf ein Bauteil.".into()),
            }
            if let Some((o, soll)) = koerper {
                let mut d = f64::INFINITY;
                for t in &teile[start..] {
                    for &(p, _) in &o.dreiecke {
                        d = d.min(flaeche(t.stab.achse, p))
                    }
                }
                let s = teile[start].stab;
                if !enthalten(s.achse[0], o) {
                    d = -d
                }
                d -= f64::from(s.radius);
                if d + 1e-9 < soll {
                    aus.deckung.push(Befund {
                        stab: id,
                        gegenueber: o.id,
                        abstand: d,
                    })
                }
            }
        }
        // Entlang X auskehren, Y und Z vor dem exakten Segmenttest ausschließen.
        teile.sort_unstable_by(|a, b| a.min[0].total_cmp(&b.min[0]));
        let mut paare = BTreeMap::new();
        for (i, a) in teile.iter().enumerate() {
            for b in &teile[i + 1..] {
                if b.min[0] > a.max[0] + frei {
                    break;
                }
                if a.stab.id == b.stab.id
                    || (1..3).any(|j| a.min[j] > b.max[j] + frei || b.min[j] > a.max[j] + frei)
                {
                    continue;
                }
                let d = abstand2(a.stab.achse, b.stab.achse)
                    - f64::from(a.stab.radius)
                    - f64::from(b.stab.radius);
                if d + 1e-9 < frei {
                    let (u, v) = (a.stab.id, b.stab.id);
                    let alt = paare.entry((u.min(v), u.max(v))).or_insert(d);
                    *alt = alt.min(d);
                }
            }
        }
        aus.kollisionen = paare
            .into_iter()
            .map(|((stab, gegenueber), abstand)| Befund {
                stab,
                gegenueber,
                abstand,
            })
            .collect();
        Ok(aus)
    }
    /// Färbt Deckungsfehler violett und Kollisionen rot. Ein leerer Bericht
    /// entfernt die Markierungen. Nach Geometrieänderungen erneut prüfen.
    pub fn markieren(&mut self, bericht: &Pruefbericht) {
        self.marken.clear();
        let mut mark = |id, f| {
            if let Some(&(nr, _)) = self.objekt.get(&id) {
                Arc::make_mut(self.marken.entry(nr).or_default()).insert(id, f);
            }
        };
        for b in &bericht.deckung {
            mark(b.stab, [195, 32, 211])
        }
        for b in &bericht.kollisionen {
            for id in [b.stab, b.gegenueber] {
                mark(id, [255, 16, 30])
            }
        }
        self.stand = Arc::new(());
    }
}
