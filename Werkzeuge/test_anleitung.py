"""Die kopierbaren Beispiele müssen mit dem separat baubaren Messplatz übereinstimmen."""

from pathlib import Path
import re
import tomllib
import unittest


ROOT = Path(__file__).resolve().parents[1]
APP = ROOT / "Messplatz"


class Anleitung(unittest.TestCase):
    def test_git_und_ansicht_wie_im_messplatz(self):
        text = (ROOT / "README.md").read_text(encoding="utf-8")
        git = text.split("### Direkt aus Git\n", 1)[1].split("\n### ", 1)[0]
        [beispiel] = re.findall(r"```toml\n(.*?)\n```", git, re.S)
        manifest = tomllib.loads((APP / "Cargo.toml").read_text(encoding="utf-8"))
        self.assertEqual(tomllib.loads(beispiel)["dependencies"], manifest["dependencies"])

        # Nur die Versionsnummer zu vergleichen reicht bei mehreren Revisionen nicht.
        dep = manifest["dependencies"]["ansicht3d"]
        self.assertRegex(dep["rev"], r"^[0-9a-f]{40}$")
        lock = tomllib.loads((APP / "Cargo.lock").read_text(encoding="utf-8"))
        [paket] = [p for p in lock["package"] if p["name"] == dep["package"]]
        self.assertEqual("=" + paket["version"], dep["version"])
        self.assertEqual(paket["source"], f"git+{dep['git']}?rev={dep['rev']}#{dep['rev']}")

        anschluss = text.split("### Mit Ebenen und Rücksprung zum Bauteil\n", 1)[1]
        code = anschluss.split("```rust\n", 1)[1].split("\n```", 1)[0]
        quelle = (APP / "src" / "einbau.rs").read_text(encoding="utf-8")
        self.assertEqual(code, "\n".join(z for z in quelle.splitlines() if not z.startswith("//!")))


if __name__ == "__main__":
    unittest.main()
