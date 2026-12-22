//! Gemeinsame Geometrie für Softwarebild, Zeigerprobe und Gerätepass.
use super::*;
use egui::{pos2, vec2};
use std::sync::OnceLock;

/// Ergebnis der vordersten abgedeckten Probe, ohne zusätzlichen Fangradius.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StabTreffer {
    /// Dauerhafte Stabnummer.
    pub id: u32,
    /// Weltpunkt auf der facettierten Oberfläche, im Fernbild auf der Achse.
    pub punkt: Punkt,
    /// True bei einer schematischen Achslinie. Für Oberflächenmaße zuerst heranzoomen.
    pub schematisch: bool,
}

/// Farb- und Kennungspuffer eines Softwarebilds mit einer Probe je Pixel.
pub struct StabBild {
    /// Breite und Höhe in Pixeln.
    pub groesse: [usize; 2],
    /// RGB8 in Zeilenfolge von links oben.
    pub farben: Vec<Rgb>,
    /// Stabnummer je Pixel. Hintergrund ist null.
    pub ids: Vec<u32>,
}

// X/Y sind Querschnittskoordinaten, Z ist der Achsanteil. Die vierte
// Komponente ist der Beleuchtungsfaktor der jeweiligen ebenen Facette.
pub(super) fn mantel() -> &'static [[f32; 4]] {
    static MESH: OnceLock<Vec<[f32; 4]>> = OnceLock::new();
    MESH.get_or_init(|| {
        let ring: [_; 12] =
            std::array::from_fn(|i| (std::f32::consts::TAU * i as f32 / 12.).sin_cos());
        let mut v = Vec::with_capacity(132);
        for i in 0..12 {
            let j = (i + 1) % 12;
            let l = 0.78 + 0.20 * (ring[i].1 + ring[j].1) * 0.5;
            for (k, z) in [(i, 0.), (i, 1.), (j, 1.), (i, 0.), (j, 1.), (j, 0.)] {
                v.push([ring[k].0, ring[k].1, z, l]);
            }
        }
        for z in [0., 1.] {
            for i in 1..11 {
                for k in [0, i, i + 1] {
                    v.push([ring[k].0, ring[k].1, z, 0.86])
                }
            }
        }
        v
    })
}
impl Block {
    pub(super) fn fern(&self, c: &Camera) -> bool {
        self.radius * c.scale < 0.5
    }
}

fn kreuz(a: V, b: V) -> V {
    V(
        a.1 * b.2 - a.2 * b.1,
        a.2 * b.0 - a.0 * b.2,
        a.0 * b.1 - a.1 * b.0,
    )
}
fn normiert(a: V) -> V {
    a * (1. / a.len())
}

struct Raster<'a> {
    cam: &'a Camera,
    mitte: Punkt,
    schnitt: Schnitt,
    wahl: Option<u32>,
    start: [usize; 2],
    bild: StabBild,
    tiefen: Vec<f32>,
}
impl Raster<'_> {
    fn zeichnen(&mut self, stab: &Stab, fern: bool) {
        let [a, b] = stab.achse.map(|p| welt(p, self.mitte));
        let c = self.cam;
        let [w, h] = self.bild.groesse;
        let offset = V(self.start[0] as f32, self.start[1] as f32, 0.);
        let proj = |p| c.project(p) - offset;
        let (p, q) = (proj(a), proj(b));
        let r = (c.scale * stab.radius).max(1.);
        if p.0.min(q.0) > w as f32 + r
            || p.0.max(q.0) < -r
            || p.1.min(q.1) > h as f32 + r
            || p.1.max(q.1) < -r
        {
            return;
        }
        let farbe = if self.wahl == Some(stab.id) {
            [255, 65, 15]
        } else {
            stab.farbe
        };
        if fern {
            // Ein Pixel breites Band. Bei axialer Sicht bleibt ein Quadrat
            // um die Projektion der Mittellinie erhalten.
            // Die Achse und den seitlichen Versatz getrennt quantisieren.
            // Damit liegen alle vier Ecken auch nach dem Runden in einer Ebene.
            let achse = |V(x, y, z)| {
                V(
                    (x * 32.).round_ties_even() / 32.,
                    (y * 32.).round_ties_even() / 32.,
                    z,
                )
            };
            let (p, q) = (achse(p), achse(q));
            let d = vec2(q.0 - p.0, q.1 - p.1);
            let dir = if d.length() < 1e-6 {
                vec2(1., 0.)
            } else {
                d.normalized()
            };
            let v = V(-dir.y * 0.5, dir.x * 0.5, 0.);
            let e = V(dir.x, dir.y, 0.) * ((1. - d.length()).max(0.) * 0.5);
            let (p, q) = (p - e, q + e);
            // Dieselbe Unterteilung wie im Shader. So kippt die Abdeckung
            // an fast pixelmittigen Kanten seltener durch f32-Rundungen.
            let band = [p - v, q - v, q + v, p + v].map(|V(x, y, z)| {
                V(
                    (x * 256.).round_ties_even() / 256.,
                    (y * 256.).round_ties_even() / 256.,
                    z,
                )
            });
            self.flaeche(band, stab, farbe, true);
        } else {
            let t = normiert(b - a);
            let u = if t.2.abs() > 0.99 {
                normiert(kreuz(V(0., 1., 0.), t))
            } else {
                normiert(kreuz(V(0., 0., 1.), t))
            };
            let v = kreuz(t, u);
            for dreieck in mantel().chunks_exact(3) {
                let punkt = |p: [f32; 4]| {
                    proj((if p[2] == 0. { a } else { b }) + (u * p[0] + v * p[1]) * stab.radius)
                };
                let [x, y, z] = [punkt(dreieck[0]), punkt(dreieck[1]), punkt(dreieck[2])];
                let rgb = farbe.map(|k| (f32::from(k) * dreieck[0][3]).round() as u8);
                self.flaeche([x, y, z, z], stab, rgb, false);
            }
        }
    }

    fn flaeche(&mut self, q: [V; 4], s: &Stab, farbe: Rgb, fern: bool) {
        let a = q[0];
        let b = q[1] - a;
        let d = q[3] - a;
        let det = b.0 * d.1 - b.1 * d.0;
        if det.abs() < 1e-9 {
            return;
        }
        let dx = (b.2 * d.1 - d.2 * b.1) / det;
        let dy = (b.0 * d.2 - d.0 * b.2) / det;
        let [w, h] = self.bild.groesse;
        crate::spans(q, w, h, |y, x0, x1| {
            for x in x0..x1 {
                let i = y * w + x;
                let tiefe = a.2 + dx * (x as f32 + 0.5 - a.0) + dy * (y as f32 + 0.5 - a.1);
                if tiefe < self.tiefen[i] {
                    continue;
                }
                if self.schnitt.is_some() {
                    let xy = [x + self.start[0], y + self.start[1]];
                    let punkt = ort(self.cam, self.mitte, xy, tiefe, fern, s);
                    if abstand(punkt, self.schnitt) < 0. {
                        continue;
                    }
                }
                self.tiefen[i] = tiefe;
                self.bild.ids[i] = s.id;
                self.bild.farben[i] = farbe;
            }
        });
    }
}
fn ort(c: &Camera, mitte: Punkt, [x, y]: [usize; 2], tiefe: f32, fern: bool, s: &Stab) -> Punkt {
    let pixel = pos2(x as f32 + 0.5, y as f32 + 0.5);
    if fern {
        let [a, b] = s.achse.map(|p| c.screen(welt(p, mitte)));
        let achse = |p: egui::Pos2| {
            pos2(
                (p.x * 32.).round_ties_even() / 32.,
                (p.y * 32.).round_ties_even() / 32.,
            )
        };
        let (a, b) = (achse(a), achse(b));
        let d = b - a;
        let t = if d.length() < 1e-6 {
            pixel.x - a.x + 0.5
        } else {
            0.5 + (pixel - a - d * 0.5).dot(d.normalized()) / d.length().max(1.)
        };
        return crate::plus(
            s.achse[0],
            crate::mal(minus(s.achse[1], s.achse[0]), t.clamp(0., 1.) as f64),
        );
    }
    let (a, d) = c.strahl(pixel, mitte);
    crate::plus(a, crate::mal(d, tiefe as f64))
}

impl Bestand {
    fn raster<'a>(
        &self,
        c: &'a Camera,
        start: [usize; 2],
        groesse: [usize; 2],
        schnitt: Schnitt,
        wahl: Option<u32>,
    ) -> Raster<'a> {
        let n = groesse[0] * groesse[1];
        let mut r = Raster {
            cam: c,
            mitte: self.mitte,
            schnitt,
            wahl,
            start,
            bild: StabBild {
                groesse,
                farben: vec![[243, 247, 250]; n],
                ids: vec![0; n],
            },
            tiefen: vec![f32::NEG_INFINITY; n],
        };
        let lo = start.map(|v| v as f32);
        let hi = std::array::from_fn(|j| lo[j] + groesse[j] as f32);
        for b in self.kandidaten(c, lo, hi, schnitt) {
            let fern = b.fern(c);
            for s in &b.daten[self.bereich(b)] {
                r.zeichnen(s, fern);
            }
        }
        r
    }
    /// Zeichnet in RGB ohne Fenster. Größe je Seite 1 bis 4096 Pixel.
    /// Kamera mit [`Self::kamera`] für dieselbe Auflösung erzeugen.
    pub fn rendern(
        &self,
        c: &Camera,
        size: [usize; 2],
        schnitt: Schnitt,
        wahl: Option<u32>,
    ) -> Result<StabBild, String> {
        if !size.iter().all(|n| (1..=4096).contains(n)) || !c.scale.is_finite() || c.scale <= 0. {
            return Err("Bildgröße oder Kameramaßstab ungültig.".into());
        }
        Ok(self.raster(c, [0, 0], size, schnitt, wahl).bild)
    }
    /// Rastert genau ein Pixel der sichtbaren Blöcke mit derselben Tiefenregel.
    /// Ein benachbarter Stab erhält keinen Vorrang über das sichtbare Pixel.
    pub fn auswahl(
        &self,
        c: &Camera,
        size: [usize; 2],
        xy: [usize; 2],
        schnitt: Schnitt,
    ) -> Option<StabTreffer> {
        if xy[0] >= size[0] || xy[1] >= size[1] {
            return None;
        }
        let r = self.raster(c, xy, [1, 1], schnitt, None);
        let id = r.bild.ids[0];
        let &(b, i) = self.objekt.get(&id)?;
        let block = &self.bloecke[&b];
        let schematisch = block.fern(c);
        Some(StabTreffer {
            id,
            schematisch,
            punkt: ort(c, self.mitte, xy, r.tiefen[0], schematisch, &block.daten[i]),
        })
    }
}
