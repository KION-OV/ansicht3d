"""Synthetische Cargo-Projekte für die Update- und Driftprüfung."""
import contextlib
import io
import json
from pathlib import Path
import tempfile
import unittest

import uebernehmen as u


class PaketTest(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory(prefix="kionov-3d-test-")
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)
        daten, v = u.paket(u.QUELLE, True)
        self.quelle = daten, v, "a" * 40
        self.ziel = self.root / u.ORDNER
        self.info = self.root / "module/ansicht3d.json"
        projekt = f'''[package]
name = "kionov-test"
version = "1.2.3"

[features]
native = ["ansicht3d/nativ"]

[dependencies]
ansicht3d = {{ package = "{u.CRATE}", path = "{u.ORDNER}", version = "={v}", features = ["plan"] }}
'''
        (self.root / "Cargo.toml").write_bytes(projekt.encode())
        self.lock(v)
        self.lauf(True)

    def lock(self, v):
        text = f'[[package]]\nname = "{u.CRATE}"\nversion = "{v}"\n'
        (self.root / "Cargo.lock").write_bytes(text.encode())

    def lauf(self, installieren=False):
        with contextlib.redirect_stdout(io.StringIO()):
            u.aktualisieren(self.root, self.quelle, installieren)

    def test_nachweis_und_wiederholung(self):
        self.lauf()
        beleg = self.info.read_bytes()
        self.lauf(True)
        self.assertEqual(self.info.read_bytes(), beleg)
        self.assertEqual(json.loads(beleg)["host_features"], {"native": ["nativ"]})
        self.assertEqual(u.paket(self.ziel)[0], self.quelle[0])

    def test_windows_zeilenenden_fuer_beleg(self):
        beleg = self.info.read_bytes().replace(b"\n", b"\r\n")
        self.info.write_bytes(beleg)
        self.lauf()
        self.lauf(True)
        self.assertEqual(self.info.read_bytes(), beleg)
        self.info.write_bytes(beleg.replace(b"a" * 40, b"b" * 40))
        with self.assertRaises(ValueError):
            self.lauf()

    def test_eigene_aenderung_schuetzen(self):
        f = self.ziel / "src/lib.rs"
        f.write_bytes(b"// Eigene Arbeit\n")
        for installieren in (False, True):
            with self.assertRaises(ValueError):
                self.lauf(installieren)
        self.assertEqual(f.read_bytes(), b"// Eigene Arbeit\n")

    def test_zusatzdatei_schuetzen(self):
        f = self.ziel / "tests/eigen.rs"
        f.write_bytes(b"// Lokal\n")
        with self.assertRaises(ValueError):
            self.lauf(True)
        self.assertTrue(f.exists())

    def test_stand_und_cargo_gemeinsam_wechseln(self):
        daten, alt, _ = self.quelle
        daten = daten.copy()
        neu = "0.99.1"
        daten["Cargo.toml"] = daten["Cargo.toml"].replace(
            f'version = "{alt}"'.encode(), f'version = "{neu}"'.encode(), 1)
        daten.pop(u.LISTE)
        daten[u.LISTE] = u.liste(daten)
        self.quelle = daten, neu, "b" * 40
        self.lauf(True)
        self.assertIn(f'version = "={neu}"', (self.root / "Cargo.toml").read_text())
        with self.assertRaises(ValueError):
            self.lauf()
        self.lock(neu)
        self.lauf()

    def test_falsche_herkunft_und_fehlendes_paket(self):
        beleg = json.loads(self.info.read_bytes())
        beleg["repository"] = "anderes"
        self.info.write_bytes(json.dumps(beleg).encode())
        with self.assertRaises(ValueError):
            self.lauf(True)
        (self.ziel / u.LISTE).write_bytes(b"0000  ../../Cargo.toml\n")
        with self.assertRaises(ValueError):
            self.lauf()


if __name__ == "__main__":
    unittest.main()
