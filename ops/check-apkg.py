#!/usr/bin/env python3
"""Proves that an exported .apkg opens in Anki.

Imports the file with the official `anki` package into an empty collection and
compares what arrived with what the file holds. Exits 0 when the numbers of
notes, cards and reviews match, and when each deck of the file arrived by name.

Run it in a throwaway virtual environment outside the project:

    python3 -m venv /tmp/anki-check && /tmp/anki-check/bin/pip install anki
    /tmp/anki-check/bin/python ops/check-apkg.py deck.apkg

The numbers can also be given, as `--notes N --cards N --reviews N`.
"""

import argparse
import json
import sqlite3
import sys
import tempfile
import zipfile
from pathlib import Path

from anki.collection import Collection, ImportAnkiPackageOptions, ImportAnkiPackageRequest


def what_the_file_holds(package: Path, work: Path) -> dict:
    with zipfile.ZipFile(package) as archive:
        if sorted(archive.namelist()) != ["collection.anki2", "media"]:
            sys.exit(f"unexpected files in the package: {archive.namelist()}")
        if archive.read("media") != b"{}":
            sys.exit("media is not an empty map")
        archive.extract("collection.anki2", work)
    db = sqlite3.connect(work / "collection.anki2")
    (decks,) = db.execute("select decks from col").fetchone()
    held = {
        "notes": db.execute("select count(*) from notes").fetchone()[0],
        "cards": db.execute("select count(*) from cards").fetchone()[0],
        "reviews": db.execute("select count(*) from revlog").fetchone()[0],
        "decks": sorted(deck["name"] for deck in json.loads(decks).values() if deck["name"] != "Default"),
    }
    db.close()
    return held


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    parser.add_argument("package", type=Path)
    for name in ("notes", "cards", "reviews"):
        parser.add_argument(f"--{name}", type=int, help=f"the number of {name} expected")
    args = parser.parse_args()

    with tempfile.TemporaryDirectory() as folder:
        work = Path(folder)
        held = what_the_file_holds(args.package, work)
        expected = {name: getattr(args, name) if getattr(args, name) is not None else held[name]
                    for name in ("notes", "cards", "reviews")}

        col = Collection(str(work / "empty.anki2"))
        try:
            col.import_anki_package(
                ImportAnkiPackageRequest(package_path=str(args.package), options=ImportAnkiPackageOptions(with_scheduling=True))
            )
            arrived = {
                "notes": col.note_count(),
                "cards": col.card_count(),
                "reviews": col.db.scalar("select count() from revlog"),
            }
            names = sorted(deck.name for deck in col.decks.all_names_and_ids() if deck.name != "Default")
            by_type = dict(col.db.all("select type, count() from cards group by type"))
        finally:
            col.close()

    print(f"in the file:   {held['notes']} notes, {held['cards']} cards, {held['reviews']} reviews")
    print(f"imported:      {arrived['notes']} notes, {arrived['cards']} cards, {arrived['reviews']} reviews")
    print(f"decks:         {names}")
    print(f"cards by type (0 new, 1 learning, 2 review, 3 relearning): {by_type}")

    ok = True
    if arrived != expected:
        print(f"MISMATCH: expected {expected}", file=sys.stderr)
        ok = False
    # Anki makes the parents of a deck named `A::B` too.
    if not set(held["decks"]) <= set(names):
        print(f"MISMATCH: decks {held['decks']} did not all arrive", file=sys.stderr)
        ok = False
    print("OK" if ok else "FAILED")
    return 0 if ok else 1


if __name__ == "__main__":
    sys.exit(main())
