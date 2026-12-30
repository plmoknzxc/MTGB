"""Build or verify the data-only client and dedicated server catalogs.

Export uses the original, read-only authoring data. Verification uses just the
player payload and the SA special-zone registry. No JVM is started in either path.
"""
import argparse
from contextlib import contextmanager
import hashlib
import io
import json
import os
from pathlib import Path
import re
import shutil
import struct
import tempfile
import zipfile

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
STREAM = ROOT / "Assets/StreamingAssets"
DATABASE = "catalog.mtgbcache"
ARCHIVE = "Construction.zip"
MANIFEST = "data.json"
FORMAT = 1


def require(ok, message):
    if not ok:
        raise ValueError(message)


def digest(path):
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


# Only the build tools need the original face identities (type order, printed P/T
# expressions and reminder text). The player database is optimized for queries
# and is not a lossless representation of those records.
PRINTINGS = HERE / "data" / "printing-faces.zip"


@contextmanager
def printing_catalog(path=PRINTINGS, manifest=STREAM / "CardData" / MANIFEST):
    info = json.loads(manifest.read_bytes())
    require(info["version"] == FORMAT, "Unknown printing manifest")
    with zipfile.ZipFile(path) as archive:
        require(archive.namelist() == ["catalog.jsonl"], "Unexpected printing catalog entries")
        with archive.open("catalog.jsonl") as source:
            require(hashlib.file_digest(source, "sha256").hexdigest() == info["catalogHash"],
                    "Printing reference and player data differ")
        yield zipfile.Path(archive, "catalog.jsonl")


def export_printings(source, output=PRINTINGS, manifest=STREAM / "CardData" / MANIFEST):
    output.parent.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(dir=output.parent) as work:
        pending = Path(work) / output.name
        with zipfile.ZipFile(pending, "w") as archive:
            archive.writestr(zipfile.ZipInfo("catalog.jsonl"), (source / "catalog.jsonl").read_bytes(),
                             compress_type=zipfile.ZIP_DEFLATED, compresslevel=7)
        with printing_catalog(pending, manifest):
            unchanged = output.exists() and digest(pending) == digest(output)
        if not unchanged:
            os.replace(pending, output)


def read_index(path, catalog_hash, flavor_hash):
    # See CardCatalogStore.Write. Check the actual card keys and names in the
    # player database, not only the upstream catalog's header hash.
    data = io.BytesIO(path.read_bytes())

    def integer():
        return struct.unpack("<i", data.read(4))[0]

    def string():
        length = integer()
        require(0 <= length <= 1024 * 1024, "Invalid string length")
        return data.read(length).decode()

    require((integer(), integer()) == (0x4247544D, 1), "Wrong catalog format")
    require(string() == catalog_hash and string() == flavor_hash, "Stale card database")
    count = integer()
    require(2 <= count <= 2000000, "String table length")
    strings = [None, ""] + [string() for _ in range(count - 2)]
    count = integer()
    require(0 < count <= 2000000, "Card count")
    names = {}
    for _ in range(count):
        data.read(4)
        name = strings[integer()]
        data.read(8)
        require(data.read(1) == b"\x00", f"Ambiguous card: {name}")
        data.read(12)
        key = strings[integer()] + "/" + strings[integer()]
        require(name and key not in names, f"Duplicate or unnamed printing: {key}")
        names[key] = name
        data.read(40)
        faces = integer()
        require(0 < faces <= 64, f"Bad face count for {key}")
        data.seek(60 * faces, 1)
    require(integer() == 0x454E4421 and not data.read(1), "Invalid end of database")
    return names


def construction_files(source):
    assets = source / "assets"
    res = assets / "res"
    paths = list((res / "editions").glob("*.txt"))
    paths += list((res / "formats").rglob("*.txt"))
    paths += [res / "lists/TypeLists.txt"]
    # Only the pools exposed by the picker may appear in new installations.
    script = (ROOT / "Assets/Scripts/Data/LimitedDraft.cs").read_text(encoding="utf-8-sig")
    pools = script.split("string CubeName =", 1)[1].split("string label, int size) CubeInfo", 1)[0]
    cubes = [s for s in re.findall(r'"([^"\n]+)"', pools) if (res / "cube" / (s + ".dck")).is_file()]
    require(len(cubes) == len(set(cubes)) == 9, "Check the registered Cube list")
    paths += [res / "cube" / (s + ".dck") for s in cubes]
    files = {path.relative_to(res).as_posix(): path for path in paths}
    for name in ("LICENSE.txt", "README.txt"):
        files["notices/" + name] = assets / name
    return files


def verify(stream=STREAM, directory=None, server=False):
    directory = directory or stream / "CardData"
    info = json.loads((directory / MANIFEST).read_bytes())
    require(info["version"] == FORMAT, "Unknown data manifest")
    for file, field in ((DATABASE, "databaseHash"), (ARCHIVE, "constructionHash")):
        require(info[field] == digest(directory / file), f"Stale {file}")
    if not server:
        require(info["flavorHash"] == digest(stream / "CardFlavor.jsonl"), "Stale flavor text")
    names = read_index(directory / DATABASE, info["catalogHash"], info["flavorHash"])
    facets = json.loads((stream / "DeckEditorRules.json").read_bytes())
    require(facets["catalogHash"] == info["catalogHash"], "Stale deck rules")
    require(len(names) == info["printings"] and len(facets["cards"]) == len(set(names.values()))
            and {r["name"] for r in facets["cards"]} == set(names.values()), "Deck rules coverage")
    require(info["deckRulesHash"] == digest(stream / "DeckEditorRules.json"), "Deck rules digest")
    with zipfile.ZipFile(directory / ARCHIVE) as archive:
        files = archive.namelist()
        require(len(files) == info["resources"] == len({p.lower() for p in files}), "Duplicate resource")
        require(archive.testzip() is None and "lists/TypeLists.txt" in files and "notices/LICENSE.txt" in files,
                "Bad construction archive")
        for name in files:
            require(re.fullmatch(r"(?:(?:editions|formats|notices|lists)/.+\.txt|cube/[^/]+\.dck)", name)
                    and ".." not in Path(name).parts and "\\" not in name, "Unknown resource: " + name)
    runtime = stream / "SaRuntime"
    manifest, raw = (runtime / "printings.tsv").read_bytes().replace(b"\r\n", b"\n").split(b"\n", 1)
    version, worker, rows = manifest.decode().split("\t")
    require(version == "SA27" and rows.lower() == hashlib.sha256(raw).hexdigest(), "Invalid SA version or rows")
    binary = runtime / ("mtgb-sa" if server and (runtime / "mtgb-sa").is_file() else "mtgb-sa.exe")
    require(worker.lower() == digest(binary), "SA executable and manifest differ")
    for file in ("SA-NOTICE.txt", "SA-LICENSE.txt", "Rust-Licenses.txt"):
        require((runtime / file).stat().st_size > 0, f"Missing {file}")
    ordinary = dict(row.split("\t", 1) for row in raw.decode().splitlines())
    require(len(ordinary) == len(raw.splitlines()), "Duplicate SA registration")
    special = [json.loads(line) for line in (HERE / "variants/special.jsonl").read_bytes().splitlines()]
    for card in special:
        for key in card["printings"]:
            require(names.get(key) == card["name"] and (key in ordinary) == (card["kind"] == "Host"),
                    "Incorrect mode for " + key)
    extras = [key for card in special if card["kind"] != "Host" for key in card["printings"]]
    stickers = {f"SUNF/{i}" for i in range(1, 49)}
    require(ordinary.items() <= names.items() and len(set(extras)) == len(extras)
            and set(names) - set(ordinary) - set(extras) == stickers, "Unclassified SA printing")
    print(f"{len(names)} printings, {len(facets['cards'])} names, {len(ordinary)} ordinary, "
          f"{len(extras)} mode, {len(stickers)} sticker sheets, {len(files)} construction files")
    return info


def export(source, output):
    rules = STREAM / "DeckEditorRules.json"
    with tempfile.TemporaryDirectory(prefix="card-data-") as work:
        stage = Path(work)
        shutil.copyfile(source / DATABASE, stage / DATABASE)
        files = construction_files(source)
        with zipfile.ZipFile(stage / ARCHIVE, "w") as archive:
            for name, path in sorted(files.items()):
                archive.writestr(zipfile.ZipInfo(name), path.read_bytes(), compress_type=zipfile.ZIP_DEFLATED,
                                 compresslevel=7)
        info = dict(version=FORMAT, catalogHash=digest(source / "catalog.jsonl"),
                    printings=len((source / "catalog.jsonl").read_bytes().splitlines()),
                    flavorHash=digest(STREAM / "CardFlavor.jsonl"), resources=len(files),
                    constructionHash=digest(stage / ARCHIVE), databaseHash=digest(stage / DATABASE),
                    deckRulesHash=digest(rules))
        (stage / MANIFEST).write_bytes((json.dumps(info, indent=2) + "\n").encode())
        verify(STREAM, stage)
        if output.resolve() == (STREAM / "CardData").resolve():
            export_printings(source, manifest=stage / MANIFEST)
        output.mkdir(parents=True, exist_ok=True)
        for filename in (DATABASE, ARCHIVE, MANIFEST):
            destination = output / filename
            if destination.exists() and digest(destination) == digest(stage / filename):
                continue
            with tempfile.NamedTemporaryFile(dir=output, delete=False) as part:
                part.write((stage / filename).read_bytes())
            os.replace(part.name, destination)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--export", type=Path, help="Read-only authoring source")
    parser.add_argument("--streaming", type=Path, default=STREAM)
    parser.add_argument("--output", type=Path)
    parser.add_argument("--server", action="store_true")
    args = parser.parse_args()
    if args.export:
        export(args.export, args.output or STREAM / "CardData")
    else:
        verify(args.streaming, args.output, args.server)
