#!/usr/bin/env python3
"""Vergleicht die Modellübergabe der gebauten Desktopprogramme ohne Projektinhalte zu protokollieren."""
from __future__ import annotations

import argparse
import hashlib
import json
from pathlib import Path
import re
import subprocess
import sys
import tomllib

VERSION = tomllib.loads((Path(__file__).resolve().parents[1] / "Cargo.toml").read_text(
    encoding="utf-8-sig"))["package"]["version"]
ZAHLEN = {"objekte", "dreiecke", "linien", "punkte", "hinweise"}


def dateiwert(datei: Path) -> str:
    with datei.open("rb") as f:
        return hashlib.file_digest(f, "sha256").hexdigest()


def bericht(daten: bytes) -> dict:
    b = json.loads(daten)
    if (not isinstance(b, dict) or set(b) != (ZAHLEN | {"schema", "version", "sha256"})
            or b["schema"] != "kionov.ansicht3d/1" or b["version"] != VERSION
            or not isinstance(b["sha256"], str)
            or not re.fullmatch(r"[a-f0-9]{64}", b["sha256"])
            or any(type(b[n]) is not int or b[n] < 0 for n in ZAHLEN)
            or not b["objekte"] or not (b["dreiecke"] + b["linien"] + b["punkte"])):
        raise ValueError("Unvollständiger oder nicht passender Prüfbericht")
    return b


def pruefen(projekt: Path, programme: list[Path], vollstaendig: bool = False) -> dict:
    if projekt.suffix.lower() != ".kplan" or not projekt.is_file():
        raise ValueError("Bitte eine lokale PLAN-Datei angeben")
    if len(set(programme)) < 2 or len({p.stem.lower() for p in programme}) != len(programme):
        raise ValueError("Bitte mindestens zwei verschiedene Programme angeben")
    vorher = dateiwert(projekt)
    ergebnis = {}
    for prog in programme:
        if not prog.is_file():
            raise ValueError(f"{prog.name} fehlt")
        try:
            r = subprocess.run([str(prog), "--plan-3d", "--check", str(projekt)], cwd=prog.parent,
                               stdout=subprocess.PIPE, stderr=subprocess.PIPE, stdin=subprocess.DEVNULL,
                               timeout=180, creationflags=getattr(subprocess, "CREATE_NO_WINDOW", 0))
            if r.returncode:
                raise ValueError(f"Prüfung mit Code {r.returncode} beendet")
            b = bericht(r.stdout)
            if vollstaendig and b["hinweise"]:
                raise ValueError(f"{b['hinweise']} offene Hinweise zum Modell")
            ergebnis[prog.stem] = b
        except (ValueError, subprocess.TimeoutExpired) as e:
            raise ValueError(f"{prog.name} · " + (str(e) if isinstance(e, ValueError)
                                                 else "Zeitüberschreitung")) from e
        finally:
            if dateiwert(projekt) != vorher:
                raise ValueError(f"{prog.name} · Projektdatei während des Abgleichs geändert")
    referenz = next(iter(ergebnis.values()))
    anders = [name for name, b in ergebnis.items() if b != referenz]
    if anders:
        raise ValueError(f"Abweichung gegenüber {programme[0].stem} bei {', '.join(anders)}")
    return {"programme": list(ergebnis), "abgleich": referenz, "datei_unveraendert": True}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--ohne-hinweise", action="store_true",
                        help="Auch bei übereinstimmenden Hinweisen abbrechen")
    parser.add_argument("projekt", type=Path)
    parser.add_argument("programme", nargs="+", type=Path)
    args = parser.parse_args()
    ergebnis = pruefen(args.projekt.resolve(), [p.resolve() for p in args.programme],
                       args.ohne_hinweise)
    print(json.dumps(ergebnis, indent=2, ensure_ascii=False))


if __name__ == "__main__":
    try:
        main()
    except (OSError, ValueError) as e:
        sys.exit(str(e))
