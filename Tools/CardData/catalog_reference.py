"""Read the same pinned, data-only sources as the SA build and Unity."""

from contextlib import contextmanager
import hashlib
import json
from pathlib import Path
import runpy
from zipfile import ZipFile

ROOT = Path(__file__).resolve().parents[2]
DATA = ROOT / "Assets/StreamingAssets/CardData"
printing_catalog = runpy.run_path(str(ROOT / "Tools/SaBridge/card_data.py"))["printing_catalog"]


@contextmanager
def open_printings():
    with printing_catalog() as catalog, catalog.open(encoding="utf-8-sig") as stream:
        yield stream


def printing_lines():
    with open_printings() as stream:
        for line in stream:
            yield line.rstrip("\r\n")


@contextmanager
def construction(directory=DATA):
    expected = json.loads((directory / "data.json").read_bytes())
    with (directory / "Construction.zip").open("rb") as stream:
        if hashlib.file_digest(stream, "sha256").hexdigest() != expected["constructionHash"]:
            raise ValueError("Construction resources differ from the client manifest")
        stream.seek(0)
        with ZipFile(stream) as archive:
            yield archive


def editions():
    with construction() as archive:
        for name in sorted(archive.namelist()):
            if name.startswith("editions/") and name.endswith(".txt"):
                yield archive.read(name).decode("utf-8-sig")
