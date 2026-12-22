#!/usr/bin/env python3
"""Geprüfte, offline baubare KIONOV-3D-Pakete übernehmen. Python ab 3.11."""
from __future__ import annotations

import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import stat
import subprocess
import sys
import tempfile
import tomllib

QUELLE = Path(__file__).resolve().parents[1]
REPO = "https://github.com/KION-OV/ansicht3d"
CRATE = "kionov-ansicht3d"
ORDNER = "module/ansicht3d"
LISTE = "SHA256SUMS"
WURZEL = (".gitattributes", "Cargo.toml", "LICENSE", "README.md")


def pruefe(ok, hinweis):
    if not ok:
        raise ValueError(hinweis)


def direkt(p: Path):
    # Keine symbolischen Links, Abzweigungen oder Windows-Verzeichnisverweise.
    if os.path.lexists(p):
        s = p.lstat()
        pruefe(not stat.S_ISLNK(s.st_mode) and not getattr(s, "st_file_attributes", 0)
               & stat.FILE_ATTRIBUTE_REPARSE_POINT, f"Verweis im Paketpfad · {p}")
    return p


def sha(daten: bytes) -> str:
    return hashlib.sha256(daten).hexdigest()


def inhalt(root: Path, quelle=False) -> dict[str, bytes]:
    """Dateiliste immer selbst ermitteln. Kein Pfad wird aus der Prüfliste geöffnet."""
    ergebnis = {}
    direkt(root)
    # Bis 0.2.1 gehörten keine Cargo-Beispiele zum installierten Paket.
    ordner = ["src", "tests"]
    if quelle or os.path.lexists(root / "examples"):
        ordner.append("examples")
    if not quelle:
        pruefe({p.name for p in root.iterdir()} == {*WURZEL, LISTE, *ordner},
               f"Zusätzliche oder fehlende Paketdateien · {root}")
    def datei(p: Path):
        name = p.relative_to(root).as_posix()
        pruefe(direkt(p).is_file() and re.fullmatch(r"[a-zA-Z0-9._/-]+", name),
               f"Unzulässige Datei · {p}")
        ergebnis[name] = p.read_bytes()
    def baum(p: Path):
        pruefe(direkt(p).is_dir() and any(p.iterdir()), f"Leerer oder fehlender Ordner · {p}")
        for q in p.iterdir():
            if direkt(q).is_dir():
                baum(q)
            else:
                datei(q)
    for n in WURZEL:
        datei(root / n)
    for n in ordner:
        baum(root / n)
    pruefe(len(ergebnis) == len({n.casefold() for n in ergebnis}), "Mehrdeutige Pfade")
    return ergebnis


def liste(daten: dict[str, bytes]) -> bytes:
    return "".join(f"{sha(daten[n])}  {n}\n" for n in sorted(daten)).encode()


def paket(root: Path, quelle=False):
    dateien = inhalt(root, quelle)
    wert = direkt(root / LISTE).read_bytes()
    pruefe(liste(dateien) == wert, f"Geänderte, fehlende oder zusätzliche Dateien · {root}")
    dateien[LISTE] = wert
    meta = tomllib.loads(dateien["Cargo.toml"].decode())
    pruefe(meta["package"]["name"] == CRATE and meta["package"]["publish"] is False,
           f"Falsches Paket · {root}")
    return dateien, meta["package"]["version"]


def git(*args):
    return subprocess.check_output(["git", "-C", str(QUELLE), *args]).decode().strip()


def stand():
    dateien, version = paket(QUELLE, True)
    pruefe(Path(git("rev-parse", "--show-toplevel")).resolve() == QUELLE, "Kein Kernel-Repository")
    pruefe(not git("status", "--porcelain", "--untracked-files=all", "--",
                   *WURZEL, LISTE, "src", "tests", "examples"), "Paketänderungen zuerst prüfen und committen")
    commit = git("rev-parse", "HEAD")
    erfasst = set(git("ls-tree", "-r", "--name-only", commit, "--",
                      *WURZEL, LISTE, "src", "tests", "examples").splitlines())
    pruefe(erfasst == dateien.keys(), "Nicht alle Paketdateien gehören zum Commit")
    belegt = subprocess.check_output(["git", "-C", str(QUELLE), "show", f"{commit}:{LISTE}"])
    pruefe(belegt == dateien[LISTE], "Die Prüfliste gehört nicht zum gewählten Commit")
    return dateien, version, commit


def merkmale(manifest):
    dep = manifest["dependencies"]["ansicht3d"]
    pruefe(dep["package"] == CRATE and dep["path"] == ORDNER and
           not ({"git", "registry", "workspace"} & dep.keys()), "Lokale Cargo-Abhängigkeit fehlt")
    optional = {name: sorted(e.split("/", 1)[1] for e in eintraege if e.startswith("ansicht3d/"))
                for name, eintraege in manifest.get("features", {}).items()
                if any(e.startswith("ansicht3d/") for e in eintraege)}
    return {"features": sorted(dep.get("features", [])), "host_features": optional}


def aktualisieren(ziel, quelle, installieren):
    dateien, version, commit = quelle
    root = direkt(ziel.absolute()).resolve(strict=True)
    pruefe(root != QUELLE and QUELLE not in root.parents, f"Ziel liegt im Kernel · {root}")
    cargo = direkt(root / "Cargo.toml")
    vorher = cargo.read_bytes()
    meta = tomllib.loads(vorher.decode("utf-8-sig"))
    eigenschaften = merkmale(meta)
    pin = meta["dependencies"]["ansicht3d"]["version"]
    verzeichnis = direkt(root / "module")
    ziel = direkt(verzeichnis / "ansicht3d")
    beleg = direkt(verzeichnis / "ansicht3d.json")
    pruefe(ziel.resolve() == root / ORDNER, "Ziel außerhalb des Projekts")
    info = {"repository": REPO, "commit": commit, "package": CRATE,
            "version": version, "path": ORDNER,
            "sha256sums": sha(dateien[LISTE]), **eigenschaften}
    nachher = (json.dumps(info, indent=2, sort_keys=True) + "\n").encode()
    alt = beleg.read_bytes() if beleg.exists() else None
    # Git kann den Herkunftsnachweis auf Windows mit CRLF auschecken.
    passend = alt is not None and alt.replace(b"\r\n", b"\n") == nachher
    bestand = None
    if ziel.exists():
        bestand, v = paket(ziel)
        if alt is None:
            pruefe(bestand == dateien, "Vorhandene abweichende Kopie hat keinen Herkunftsnachweis")
        else:
            eintrag = json.loads(alt)
            pruefe(eintrag["repository"] == REPO and eintrag["version"] == v and
                   eintrag["sha256sums"] == sha(bestand[LISTE]) and
                   eintrag["package"] == CRATE and eintrag["path"] == ORDNER,
                   f"Eigene Änderungen im Modul · {ziel}")
    else:
        pruefe(alt is None, "Herkunftsnachweis ohne Paket")
    if not installieren:
        pruefe(bestand == dateien and pin == "=" + version and passend,
               f"Paket, Versionsbindung oder Herkunft weichen ab · {root}")
        lock = tomllib.loads(direkt(root / "Cargo.lock").read_text(encoding="utf-8-sig"))
        eintraege = [p for p in lock["package"] if p["name"] == CRATE]
        pruefe(len(eintraege) == 1 and eintraege[0]["version"] == version
               and "source" not in eintraege[0], f"Cargo.lock prüfen · {root}")
    elif bestand != dateien or pin != "=" + version or not passend:
        neu = vorher
        if pin != "=" + version:
            pruefe(bestand is not None and pin == "=" + v, "Vorherige Versionsbindung prüfen")
            muster = rb'(?m)^([ \t]*ansicht3d[ \t]*=[^\r\n]*\bversion[ \t]*=[ \t]*")' + re.escape(pin.encode()) + b'"'
            neu, anzahl = re.subn(muster, rb'\g<1>=' + version.encode() + b'"', vorher)
            pruefe(anzahl == 1, "Version in Cargo.toml eindeutig binden")
        verzeichnis.mkdir(exist_ok=True)
        with tempfile.TemporaryDirectory(prefix=".ansicht3d-", dir=verzeichnis) as tmp:
            tmp = Path(tmp)
            kopie = tmp / "neu"
            for name, daten in dateien.items():
                p = kopie / name
                p.parent.mkdir(parents=True, exist_ok=True)
                p.write_bytes(daten)
            pruefe(paket(kopie)[0] == dateien, "Neue Kopie ist unvollständig")
            (tmp / "beleg").write_bytes(nachher)
            if neu != vorher:
                (tmp / "manifest").write_bytes(neu)
            pruefe(cargo.read_bytes() == vorher and
                   (beleg.read_bytes() if beleg.exists() else None) == alt and
                   (paket(ziel)[0] if ziel.exists() else None) == bestand,
                   "Projekt wurde während der Übernahme geändert")
            # Bei Fehlern vor dem Austausch bleiben gerade geöffnete Daten unberührt.
            verschoben = eingesetzt = geschrieben = False
            try:
                if bestand != dateien:
                    if bestand is not None:
                        ziel.rename(tmp / "alt")
                        verschoben = True
                    kopie.rename(ziel)
                    eingesetzt = True
                (tmp / "beleg").replace(beleg)
                geschrieben = True
                if neu != vorher:
                    (tmp / "manifest").replace(cargo)
            except BaseException:
                if eingesetzt:
                    ziel.rename(kopie)
                if verschoben:
                    (tmp / "alt").rename(ziel)
                if geschrieben:
                    if alt is None:
                        beleg.unlink()
                    else:
                        beleg.write_bytes(alt)
                raise
        if neu != vorher or bestand is None:
            print(f"{root} · Cargo.lock aktualisieren und anschließend --check ausführen")
    print(f"{meta['package']['name']} · {version} · {commit[:12]} · {info['sha256sums']}")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    modus = parser.add_mutually_exclusive_group(required=True)
    modus.add_argument("--pruefliste", action="store_true", help="Prüfliste im zentralen Repository erzeugen")
    modus.add_argument("--installieren", action="store_true", help="Paket und Herkunft im Ziel aktualisieren")
    modus.add_argument("--cargo", action="store_true", help="Git-Abhängigkeit für den geprüften Commit ausgeben")
    modus.add_argument("--check", action="store_true", help="Alle Dateien und Versionsbindungen vergleichen")
    parser.add_argument("ziele", nargs="*", type=Path, help="Fachprojekt mit Cargo.toml")
    opt = parser.parse_args()
    if opt.pruefliste:
        pruefe(not opt.ziele, "Die Prüfliste wird im zentralen Repository erzeugt")
        daten = inhalt(QUELLE, True)
        pruefe(not any(b"\r" in v for v in daten.values()), "Paket bitte mit LF-Zeilenenden speichern")
        direkt(QUELLE / LISTE).write_bytes(liste(daten))
        return 0
    quelle = stand()
    if opt.cargo:
        pruefe(not opt.ziele, "Die Ausgabe der Cargo-Zeile braucht kein Ziel")
        print(f'ansicht3d = {{ package = "{CRATE}", git = "{REPO}", '
              f'rev = "{quelle[2]}", version = "={quelle[1]}" }}')
        return 0
    pruefe(opt.ziele or opt.check, "Mindestens ein Ziel angeben")
    print(f"{CRATE} · {quelle[1]} · {quelle[2]}")
    fehler = 0
    for ziel in opt.ziele:
        try:
            aktualisieren(ziel, quelle, opt.installieren)
        except (ValueError, KeyError, TypeError, OSError) as exc:
            fehler = 1
            print(f"{ziel} · {exc}", file=sys.stderr)
    return fehler


if __name__ == "__main__":
    try:
        sys.exit(main())
    except (ValueError, KeyError, TypeError, OSError, subprocess.CalledProcessError) as exc:
        sys.exit(str(exc))
