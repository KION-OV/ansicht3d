"""Prüft Rückgabewerte ohne ein Desktopprogramm zu starten."""
import json
from pathlib import Path
import subprocess
import tempfile
import unittest
from unittest.mock import patch

import abgleich as a


class AnzeigeTest(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory(prefix="ansicht3d-abgleich-")
        self.addCleanup(tmp.cleanup)
        self.projekt = Path(tmp.name) / "Probe.kplan"
        self.programme = [Path(tmp.name) / f"{n}.exe" for n in ("A", "B")]
        for f in [self.projekt, *self.programme]:
            f.touch()
        self.werte = dict(schema="kionov.ansicht3d/1", version=a.VERSION,
                          sha256="a" * 64, objekte=1, dreiecke=2, linien=0, punkte=0, hinweise=0)

    def bericht(self, **neu):
        return subprocess.CompletedProcess([], 0, json.dumps(self.werte | neu).encode())

    def vergleich(self, werte, streng=False):
        with patch.object(a.subprocess, "run", side_effect=werte):
            return a.pruefen(self.projekt, self.programme, streng)

    def test_gleich_oder_abweichend(self):
        ergebnis = self.vergleich([self.bericht(), self.bericht()])
        self.assertEqual(ergebnis["abgleich"], self.werte)
        for neu in (dict(sha256="b" * 64), dict(objekte=2), dict(version="alt"),
                    dict(hinweise=-1), dict(dreiecke=0), dict(punkte=False)):
            with self.assertRaises(ValueError):
                self.vergleich([self.bericht(), self.bericht(**neu)])

    def test_hinweise(self):
        with self.assertRaisesRegex(ValueError, "offene Hinweise"):
            self.vergleich([self.bericht(hinweise=1)] * 2, True)

    def test_dateiaenderung(self):
        def geaendert(*_, **__):
            self.projekt.write_bytes(b"Revision 2")
            return self.bericht()
        with self.assertRaisesRegex(ValueError, "geändert"):
            self.vergleich(geaendert)


if __name__ == "__main__":
    unittest.main()
