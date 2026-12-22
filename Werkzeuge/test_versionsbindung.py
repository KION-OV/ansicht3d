"""Unabhängige Paketstände auf zwei Anwendungen anwenden, ganz ohne Netzwerk."""

import contextlib
import io
import json
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

import uebernehmen as paket
import versionsbindung as bindung


class Bindung(unittest.TestCase):
    def test_staffelung_und_drift(self):
        # Die beiden Stände teilen dieselbe API. Nur der Inhalt der Bibliothek
        # und ihre Versionsnummer ändern sich. Jede Anwendung behält ihre Version.
        with tempfile.TemporaryDirectory() as tmp, contextlib.redirect_stdout(io.StringIO()):
            basis = Path(tmp)
            repo = basis / "engine"
            repo.mkdir()
            with patch.object(paket, "QUELLE", repo):
                git = bindung.git
                git("init", "--quiet", "--initial-branch=main")
                git("config", "--local", "core.autocrlf", "false")
                git("remote", "add", "origin", paket.REPO + ".git")
                (repo / "src").mkdir()
                (repo / "tests").mkdir()
                for name in (".gitattributes", "README.md", "LICENSE", "tests/bild.rs"):
                    (repo / name).write_bytes(b"\n")
                ziele = []
                for i in [1, 2]:
                    version = f"1.0.{i}"
                    (repo / "Cargo.toml").write_bytes(
                        f'[package]\nname="{paket.CRATE}"\nversion="{version}"\npublish=false\n'.encode()
                    )
                    (repo / "src/lib.rs").write_bytes(f"pub const WERT: i32 = {i};\n".encode())
                    # Nachbildung eines älteren Pakets ohne Beispiele in der Crate.
                    inhalt = {k: (repo / k).read_bytes() for k in
                              (*paket.WURZEL, "src/lib.rs", "tests/bild.rs")}
                    (repo / paket.LISTE).write_bytes(paket.liste(inhalt))
                    git("add", "--", *paket.WURZEL, paket.LISTE, "src", "tests")
                    git("-c", "user.name=Beispiel", "-c", "user.email=test@example.invalid",
                        "-c", "commit.gpgsign=false", "commit", "-qm", version)
                    commit = git("rev-parse", "HEAD").decode().strip()
                    git("update-ref", "refs/remotes/origin/main", commit)
                    ziel = basis / f"programm-{i}"
                    ziel.mkdir()
                    (ziel / "Cargo.toml").write_bytes((
                        f'[package]\nname="test-{i}"\nversion="1.0.0"\n[dependencies]\n'
                        f'ansicht3d={{package="{paket.CRATE}",path="{paket.ORDNER}",version="={version}"}}\n'
                    ).encode())
                    (ziel / "Cargo.lock").write_bytes(
                        f'[[package]]\nname="{paket.CRATE}"\nversion="{version}"\n'.encode()
                    )
                    paket.aktualisieren(ziel, bindung.quellstand(commit), True)
                    ziele.append(ziel)

                def inhalte():
                    return {f: f.read_bytes() for ziel in ziele for f in ziel.rglob("*") if f.is_file()}

                vorher = inhalte()
                bindung.pruefen(ziele)
                self.assertEqual(inhalte(), vorher)
                (ziele[0] / paket.ORDNER / "src/lib.rs").write_bytes(b"// Fremde Kopie\n")
                with self.assertRaises(ValueError):
                    bindung.pruefen(ziele)
                beleg = ziele[1] / "module/ansicht3d.json"
                info = json.loads(beleg.read_bytes())
                info["commit"] = "HEAD"
                beleg.write_text(json.dumps(info), encoding="utf-8")
                with self.assertRaisesRegex(ValueError, "Commit-ID"):
                    bindung.pruefen([ziele[1]])


if __name__ == "__main__":
    unittest.main()
