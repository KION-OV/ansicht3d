#!/usr/bin/env python3
"""Vergleiche jedes Fachprogramm mit seiner eigenen veröffentlichten Engine-Version."""

import argparse
import io
import json
from pathlib import Path
import re
import subprocess
import sys
import tomllib

import uebernehmen as paket


def git(*args: str, eingabe: bytes | None = None) -> bytes:
    return subprocess.check_output(
        ["git", "--no-replace-objects", "-C", str(paket.QUELLE), *args],
        input=eingabe, timeout=60,
    )


def oeffentliche_quelle() -> None:
    """Der Vergleich bleibt offline und bezieht sich auf den letzten Abruf von main."""
    remote = git("remote", "get-url", "--all", "origin").decode().strip()
    if remote not in {paket.REPO, paket.REPO + ".git", "git@github.com:KION-OV/ansicht3d.git",
                      "ssh://git@github.com/KION-OV/ansicht3d.git"}:
        raise ValueError("Das öffentliche Engine-Repository als origin prüfen")


def dateien_lesen(eintraege: dict[str, str]) -> dict[str, bytes]:
    """Ein Git-Aufruf für alle Blobs. Jede Antwort muss zur angeforderten ID passen."""
    ids = "".join(oid + "\n" for oid in eintraege.values()).encode("ascii")
    daten = io.BytesIO(git("cat-file", "--batch", eingabe=ids))
    dateien = {}
    for name, oid in eintraege.items():
        kopf = daten.readline().split()
        if len(kopf) != 3 or kopf[:2] != [oid.encode(), b"blob"] or not kopf[2].isdigit():
            raise ValueError(f"{name} fehlt oder ist keine reguläre Git-Datei")
        n = int(kopf[2])
        inhalt = daten.read(n)
        if len(inhalt) != n or daten.read(1) != b"\n":
            raise ValueError(f"Unvollständige Git-Datei {name}")
        dateien[name] = inhalt
    if daten.read(1):
        raise ValueError("Zusätzliche Daten in der Git-Antwort")
    return dateien


def quellstand(commit: str) -> tuple[dict[str, bytes], str, str]:
    """Lies das Paket aus Git, ohne Zweige zu wechseln oder alten Code auszuführen."""
    if not isinstance(commit, str) or not re.fullmatch(r"[0-9a-f]{40}", commit):
        raise ValueError("Vollständige Commit-ID für die 3D-Engine erforderlich")
    try:
        git("merge-base", "--is-ancestor", commit, "refs/remotes/origin/main")
    except subprocess.CalledProcessError as e:
        raise ValueError(f"{commit} fehlt in der lokalen Historie von origin/main. "
                         "Den öffentlichen Hauptzweig vollständig abrufen und die Bindung prüfen.") from e

    # Nur Paketpfade aus dem Git-Baum übernehmen. Die Prüfliste liefert keine
    # Dateinamen oder Befehle. Version 0.2.1 enthält noch keine Cargo-Beispiele.
    baum = git("ls-tree", "-r", "-z", commit, "--", *paket.WURZEL,
               paket.LISTE, "src", "tests", "examples")
    eintraege = {}
    namen = set()
    for zeile in filter(None, baum.split(b"\0")):
        kopf, name = zeile.decode("utf-8").split("\t", 1)
        art, typ, oid = kopf.split()
        if (art not in {"100644", "100755"} or typ != "blob"
                or not re.fullmatch(r"[0-9a-f]{40}", oid)
                or not re.fullmatch(r"[A-Za-z0-9._/-]+", name)
                or set(name.split("/")) & {"", ".", ".."}
                or name.casefold() in namen):
            raise ValueError(f"Unzulässiger Paketeintrag in {commit}")
        namen.add(name.casefold())
        eintraege[name] = oid
    dateien = dateien_lesen(eintraege)
    liste = dateien.pop(paket.LISTE)
    if liste != paket.liste(dateien):
        raise ValueError(f"Prüfliste stimmt nicht mit dem Git-Stand {commit} überein")
    meta = tomllib.loads(dateien["Cargo.toml"].decode())["package"]
    if meta["name"] != paket.CRATE or meta["publish"] is not False:
        raise ValueError("Unerwartetes Cargo-Paket")
    dateien[paket.LISTE] = liste
    return dateien, meta["version"], commit


def pruefen(ziele: list[Path]) -> None:
    """Eine Revision nur einmal lesen, jeden tatsächlichen Einbau einzeln prüfen."""
    oeffentliche_quelle()
    quellen = {}
    for ziel in ziele:
        ziel = ziel.absolute()
        beleg = paket.direkt(paket.direkt(ziel / "module") / "ansicht3d.json")
        eintrag = json.loads(beleg.read_bytes())
        if (not isinstance(eintrag, dict) or eintrag.get("repository") != paket.REPO
                or not isinstance(eintrag.get("commit"), str)):
            raise ValueError(f"{ziel} · Quelle oder Versionsangabe prüfen")
        commit = eintrag["commit"]
        if commit not in quellen:
            quellen[commit] = quellstand(commit)
        # Derselbe Vertrag wie bei der Übernahme inklusive Cargo.lock, Merkmalen
        # und exakter Prüfliste. False schaltet jedes Schreiben im Ziel aus.
        paket.aktualisieren(ziel, quellen[commit], False)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("ziele", type=Path, nargs="+", help="Fachprojekt mit Cargo.toml")
    try:
        pruefen(parser.parse_args().ziele)
    except (OSError, KeyError, TypeError, ValueError, subprocess.SubprocessError) as fehler:
        sys.exit(f"Versionsprüfung abgebrochen. {fehler}")
