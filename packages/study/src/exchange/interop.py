"""Run with the anki Python package installed. All collections are disposable."""

import base64
import os
import subprocess
import tempfile
from pathlib import Path

from anki.collection import Collection
from anki.import_export_pb2 import (
    ExportAnkiPackageOptions,
    ImportAnkiPackageOptions,
    ImportAnkiPackageRequest,
)


def make_packages(folder: Path, legacy: bool):
    version = "legacy" if legacy else "current"
    collection = Collection(str(folder / f"{version}.anki2"))
    note = collection.new_note(collection.models.current())
    note["Front"] = (
        'Real <b>deck</b> <img src="test.png" onerror="bad()"><script>bad()</script>'
    )
    note["Back"] = "Answer"
    note.tags = ["test", "more"]
    collection.add_note(note, collection.decks.id("Topic::Unit"))
    card = note.cards()[0]
    card.type = card.queue = 2
    card.ivl, card.reps, card.lapses = 14, 5, 1
    card.due = collection.sched.today + 6
    collection.update_card(card)
    collection.media.write_data(
        "test.png",
        base64.b64decode(
            "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVQIW2P4z8DwHwAFAAH/iZk9HQAAAABJRU5ErkJggg=="
        ),
    )
    collection.export_anki_package(
        out_path=str(folder / f"{version}.apkg"),
        options=ExportAnkiPackageOptions(
            with_scheduling=True, with_media=True, legacy=legacy
        ),
        limit=None,
    )
    collection.export_collection_package(str(folder / f"{version}.colpkg"), True, legacy)


def check_import(folder: Path):
    collection = Collection(str(folder / "verify.anki2"))
    try:
        for index in [1, 2]:
            collection.import_anki_package(
                ImportAnkiPackageRequest(
                    package_path=str(folder / f"output{index}.apkg"),
                    options=ImportAnkiPackageOptions(),
                )
            )
            assert collection.note_count() == collection.card_count() == 2
            assert {deck.name for deck in collection.decks.all_names_and_ids()} == {
                "Default", "Topic", "Topic::Unit", "Topic::Second"
            }
            assert len(list((folder / "verify.media").iterdir())) == 1
            notes = [collection.get_note(nid) for nid in collection.find_notes("note:Cogore")]
            assert len(notes) == 2
            assert any(note["Back"] == f"Answer {index}" for note in notes)
            assert any("<code>" in note["Back"] for note in notes)
            for note in notes:
                assert len(note.fields) == 4 and "math" in note.tags
                assert r"\(n^2\)" in note["Front"]
                rendered = note.cards()[0].answer()
                assert "/lessons/one" in rendered and "Multiply twice." in rendered
    finally:
        collection.close()


if __name__ == "__main__":
    source = Path(__file__).resolve().parent
    previous = Path.cwd()
    with tempfile.TemporaryDirectory() as tmp:
        folder = Path(tmp).resolve()
        try:
            make_packages(folder, False)
            make_packages(folder, True)
            subprocess.run(["node", "interop.mjs", folder], cwd=source, check=True)
            check_import(folder)
            print("Four Anki packages read. Two notes, four fields, two subdecks and one image after both imports.")
        finally:
            os.chdir(previous)

