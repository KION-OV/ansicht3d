//! Instanzierte gerade Rundstäbe für große Modelle. Alle Längen sind Meter.
//!
//! Jeder Host ordnet einer vom Fachmodell vergebenen Stabnummer seinen eigenen
//! Quellbezug zu. Pro geprüftem Modellstand einen neuen [`Bestand`] anlegen.
//! Die räumlichen Blöcke können z. B. Deckenfelder eines Geschosses sein.
//! Der feste Rahmen hält Kamera und lokalen Ursprung während des Ladens stabil.
//! SPDX-License-Identifier: AGPL-3.0-only
use crate::{abstand, grenzen, minus, norm, welt, Blick, Camera, Herkunft, Punkt, Rgb, Schnitt, V};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::Arc;
mod fenster;
#[cfg(feature = "gpu")]
mod geraet;
mod raster;
pub use fenster::{StabAktion, StabViewer};
pub use raster::{StabBild, StabTreffer};

/// Gerade Zylinderachse mit flachen Enden. Jeder Eintrag ergibt eine GPU-Instanz.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stab {
    /// Dauerhafte Nummer innerhalb des Modellstands. Null ist für Hintergrund reserviert.
    pub id: u32,
    /// Anfang und Ende in rechtshändigen Weltkoordinaten, Z nach oben.
    pub achse: [Punkt; 2],
    /// Radius in Metern.
    pub radius: f32,
    /// Grundfarbe in sRGB.
    pub farbe: Rgb,
}

/// Austauschbare räumliche Einheit mit konservativer Hülle und eigener GPU-Geometrie.
#[derive(Debug)]
pub struct Block {
    nummer: u32,
    daten: Vec<Stab>,
    radius: f32,
    min: Punkt,
    max: Punkt,
}
impl Block {
    /// Prüft bis zu 16 384 Instanzen. Für wirksame Ausblendung kurze räumlich
    /// benachbarte Gruppen bilden. Ein Block darf mehrere Durchmesser enthalten.
    pub fn neu(nummer: u32, daten: Vec<Stab>) -> Result<Self, String> {
        if daten.is_empty() || daten.len() > 16384 {
            return Err("Ein Block benötigt 1 bis 16 384 Stäbe.".into());
        }
        let mut ids = HashSet::with_capacity(daten.len());
        let mut min = [f64::INFINITY; 3];
        let mut max = [f64::NEG_INFINITY; 3];
        for s in &daten {
            let r = f64::from(s.radius);
            let [a, b] = s.achse;
            if s.id == 0
                || !ids.insert(s.id)
                || !r.is_finite()
                || r <= 0.
                || norm(minus(a, b)) < 1e-6
            {
                return Err(format!(
                    "Stab {} hat eine ungültige Kennung, Länge oder einen ungültigen Radius.",
                    s.id
                ));
            }
            for p in s.achse {
                for j in 0..3 {
                    if !p[j].is_finite() {
                        return Err("Stabkoordinate ist nicht endlich.".into());
                    }
                    min[j] = min[j].min(p[j] - r);
                    max[j] = max[j].max(p[j] + r);
                }
            }
        }
        let radius = daten.iter().map(|s| s.radius).fold(0., f32::max);
        Ok(Self {
            nummer,
            daten,
            min,
            max,
            radius,
        })
    }
}

/// Ein Modell mit konstantem Bezugsrahmen und direktem Zugriff über Stabnummern.
pub struct Bestand {
    min: Punkt,
    max: Punkt,
    mitte: Punkt,
    rahmen: [V; 8],
    #[cfg(feature = "gpu")]
    mass: f32,
    bloecke: BTreeMap<u32, Arc<Block>>,
    objekt: HashMap<u32, (u32, usize)>,
    ausgeblendet: HashSet<u32>,
    einzeln: Option<u32>,
    stand: Arc<()>,
}
impl Bestand {
    /// Erstellt ein leeres Modell. Die Grenzen müssen die Achsen samt
    /// Radiusreserve in allen Richtungen umfassen.
    pub fn neu(min: Punkt, max: Punkt) -> Result<Self, String> {
        if (0..3).any(|j| {
            min[j] >= max[j]
                || !min[j].is_finite()
                || !max[j].is_finite()
                || min[j] < -1e9
                || max[j] > 1e9
        }) {
            return Err("Ungültige Weltgrenzen des Stabmodells.".into());
        }
        let (mitte, _mass) = grenzen([min, max].into_iter());
        let rahmen = std::array::from_fn(|i| {
            welt(
                std::array::from_fn(|j| if i & (1 << j) == 0 { min[j] } else { max[j] }),
                mitte,
            )
        });
        Ok(Self {
            min,
            max,
            mitte,
            rahmen,
            #[cfg(feature = "gpu")]
            mass: _mass as f32,
            bloecke: BTreeMap::new(),
            objekt: HashMap::new(),
            ausgeblendet: HashSet::new(),
            einzeln: None,
            stand: Arc::new(()),
        })
    }
    /// Fügt einen Block ein oder ersetzt nur den gleich nummerierten Block.
    /// Bei ungültigen Grenzen oder fremden IDs bleibt der alte Stand erhalten.
    pub fn setzen(&mut self, block: Block) -> Result<(), String> {
        if (0..3).any(|j| block.min[j] < self.min[j] || block.max[j] > self.max[j]) {
            return Err("Stabblock außerhalb des Modellrahmens.".into());
        }
        let nr = block.nummer;
        for s in &block.daten {
            if self.objekt.get(&s.id).is_some_and(|(b, _)| *b != nr) {
                return Err(format!(
                    "Stab {} gehört bereits zu einem anderen Block.",
                    s.id
                ));
            }
            if (welt(s.achse[0], self.mitte) - welt(s.achse[1], self.mitte)).len() == 0. {
                return Err("Der Modellrahmen ist für diese Stablänge zu groß.".into());
            }
        }
        if let Some(alt) = self.bloecke.get(&nr) {
            for s in &alt.daten {
                self.objekt.remove(&s.id);
            }
        }
        for (i, s) in block.daten.iter().enumerate() {
            self.objekt.insert(s.id, (nr, i));
        }
        self.bloecke.insert(nr, Arc::new(block));
        self.stand = Arc::new(());
        Ok(())
    }
    /// Entfernt Geometrie, Zuordnung und Filterstatus eines Blocks.
    pub fn entfernen(&mut self, nr: u32) -> bool {
        let Some(alt) = self.bloecke.remove(&nr) else {
            return false;
        };
        for s in &alt.daten {
            self.objekt.remove(&s.id);
        }
        self.ausgeblendet.remove(&nr);
        self.stand = Arc::new(());
        true
    }
    /// Schaltet einen geladenen Block ohne Geometrieumbau um. Liefert true bei Änderung.
    pub fn sichtbar(&mut self, nr: u32, an: bool) -> bool {
        if !self.bloecke.contains_key(&nr) {
            return false;
        }
        let wechsel = if an {
            self.ausgeblendet.remove(&nr)
        } else {
            self.ausgeblendet.insert(nr)
        };
        if wechsel {
            self.stand = Arc::new(());
        }
        wechsel
    }
    /// Findet auch verdeckte und ausgeblendete Stäbe ohne geometrische Suche.
    pub fn stab(&self, id: u32) -> Option<&Stab> {
        let (b, i) = self.objekt.get(&id)?;
        Some(&self.bloecke.get(b)?.daten[*i])
    }
    /// Beschränkt Ausgabe und Auswahl auf eine Nummer, auch aus einem ausgeblendeten
    /// Block. None stellt die Blockfilter wieder her. Eine unbekannte Nummer wird
    /// abgelehnt. Verschwindet der isolierte Stab später, bleibt das Bild leer.
    pub fn isolieren(&mut self, id: Option<u32>) -> Result<(), String> {
        if id.is_some_and(|id| !self.objekt.contains_key(&id)) {
            return Err("Unbekannte Stabnummer.".into());
        }
        if self.einzeln != id {
            self.einzeln = id;
            self.stand = Arc::new(());
        }
        Ok(())
    }
    fn bereich(&self, b: &Block) -> std::ops::Range<usize> {
        if let Some(id) = self.einzeln {
            if let Some(&(nr, i)) = self.objekt.get(&id) {
                if nr == b.nummer {
                    return i..i + 1;
                }
            }
            return 0..0;
        }
        if self.ausgeblendet.contains(&b.nummer) {
            0..0
        } else {
            0..b.daten.len()
        }
    }
    /// Anzahl aller geladenen Stäbe einschließlich ausgeblendeter Blöcke.
    pub fn anzahl(&self) -> usize {
        self.objekt.len()
    }
    /// Stellt die Kamerabasis für die tatsächliche Rastergröße in Pixeln bereit.
    pub fn kamera(&self, blick: Blick, size: [usize; 2]) -> Camera {
        blick.projektion(&self.rahmen, self.mitte, Herkunft::ZOben, size)
    }
    /// Mittelpunkt des festen Bezugsrahmens in Weltmetern.
    pub fn ursprung(&self) -> Punkt {
        self.mitte
    }
    // Projektion eines achsenparallelen Quaders durch die absoluten Basisvektoren.
    // Ein Pixel Rand sichert die Mindestbreite der Fernansicht ab.
    fn kandidaten<'a>(
        &'a self,
        c: &'a Camera,
        lo: [f32; 2],
        hi: [f32; 2],
        schnitt: Schnitt,
    ) -> impl Iterator<Item = &'a Arc<Block>> + 'a {
        self.bloecke.values().filter(move |b| {
            if self.bereich(b).is_empty()
                || (abstand(b.min, schnitt) < 0. && abstand(b.max, schnitt) < 0.)
            {
                return false;
            }
            let m = crate::mitte(b.min, b.max);
            let p = c.project(welt(m, self.mitte));
            let h = welt(b.max, m);
            let span = |v: V| h.dot(V(v.0.abs(), v.1.abs(), v.2.abs())) * c.scale + 1.;
            let (x, y) = (span(c.right), span(c.down));
            p.0 + x >= lo[0] && p.0 - x <= hi[0] && p.1 + y >= lo[1] && p.1 - y <= hi[1]
        })
    }
}

/// Begrenzte Übergabe aus einem Hintergrundthread. Beim Verwerfen des
/// Empfängers endet der Produzent nach dem gerade bearbeiteten Block.
#[cfg(not(target_arch = "wasm32"))]
pub struct Ladung(std::sync::mpsc::Receiver<Result<Option<Block>, String>>);
#[cfg(not(target_arch = "wasm32"))]
impl Ladung {
    /// Der Iterator wird auf einem Arbeitsthread ausgewertet. Höchstens zwei
    /// fertige Blöcke warten in der Schlange. Der erste Fehler beendet den Strom.
    pub fn starten(quelle: impl Iterator<Item = Result<Block, String>> + Send + 'static) -> Self {
        let (tx, rx) = std::sync::mpsc::sync_channel(2);
        std::thread::spawn(move || {
            for block in quelle {
                let fehler = block.is_err();
                if tx.send(block.map(Some)).is_err() || fehler {
                    return;
                }
            }
            let _ = tx.send(Ok(None));
        });
        Self(rx)
    }
    /// Übernimmt maximal `budget` Blöcke ohne auf den Produzenten zu warten.
    /// Bei true ist die Ladung abgeschlossen. Nach Abschluss oder Fehler
    /// die Ladung verwerfen. Vorher übernommene Blöcke bleiben erhalten.
    pub fn weiter(&mut self, ziel: &mut Bestand, budget: usize) -> Result<bool, String> {
        use std::sync::mpsc::TryRecvError;
        if budget == 0 {
            return Err("Das Ladebudget muss positiv sein.".into());
        }
        for _ in 0..budget {
            match self.0.try_recv() {
                Ok(Ok(Some(b))) => ziel.setzen(b)?,
                Ok(Ok(None)) => return Ok(true),
                Ok(Err(e)) => return Err(e),
                Err(TryRecvError::Empty) => return Ok(false),
                Err(TryRecvError::Disconnected) => return Err("Stabimport abgebrochen.".into()),
            }
        }
        Ok(false)
    }
}
