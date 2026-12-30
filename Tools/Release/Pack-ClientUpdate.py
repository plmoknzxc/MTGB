"""Build a full Windows update or a file-level patch against a published package."""
import argparse
import hashlib
import json
import os
import re
import tempfile
import zipfile
from pathlib import Path


PATCH_INDEX = "mtgb-patch.json"
VERSION_FILE = "MTGB_Data/mtgb-version.txt"
RETIRED = ("ForgeRuntime/runtime.json", "ForgeRuntime/jre/bin/java.exe")
RECEIPT = "MTGB_Data/mtgb-retire.json"
BATTLE_FILES = (
    "MTGB_Data/StreamingAssets/SaRuntime/mtgb-sa.exe",
    "MTGB_Data/StreamingAssets/SaRuntime/printings.tsv",
    "MTGB_Data/StreamingAssets/SaRuntime/SA-LICENSE.txt",
    "MTGB_Data/StreamingAssets/SaRuntime/SA-NOTICE.txt",
    "MTGB_Data/StreamingAssets/SaRuntime/Rust-Licenses.txt",
    "MTGB_Data/StreamingAssets/CardData/catalog.mtgbcache",
    "MTGB_Data/StreamingAssets/CardData/Construction.zip",
    "MTGB_Data/StreamingAssets/CardData/data.json",
    "MTGB_Data/StreamingAssets/DeckEditorRules.json",
    "MTGB_Data/StreamingAssets/CardFlavor.jsonl",
    "MTGB_Data/StreamingAssets/SealedBoosters.json",
)


def base_inventory(package):
    with zipfile.ZipFile(package) as archive:
        if PATCH_INDEX in archive.namelist():
            manifest = json.loads(archive.read(PATCH_INDEX))
            if manifest["schema"] != 1:
                raise ValueError("Unknown patch schema")
            return manifest["to"], {name: (size, digest) for name, size, digest in manifest["files"]}
        version = archive.read(VERSION_FILE).decode("utf-8-sig").strip()
        files = {}
        for entry in archive.infolist():
            with archive.open(entry) as stream:
                files[entry.filename] = (entry.file_size, hashlib.file_digest(stream, "sha256").hexdigest())
        return version, files


def pack(client, destination, mirror_manifest=False, base=None, history=None):
    client = client.resolve(strict=True)
    data = client / "MTGB_Data"
    version = (data / "mtgb-version.txt").read_text(encoding="utf-8-sig").strip()
    if not re.fullmatch(r"(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)", version):
        raise ValueError("Invalid client build version")
    roots = (data / "StreamingAssets/ClientProgramFiles.txt").read_text(encoding="utf-8-sig").splitlines()
    if "ForgeRuntime" in roots or (client / RECEIPT).exists():
        raise ValueError("Build the update from a clean SA client")
    for required in ("MTGB.exe", "UnityPlayer.dll", "MTGB_Data/globalgamemanagers", "MTGB_Data/Managed/Assembly-CSharp.dll",
                     "MTGB_Data/StreamingAssets/InstallClientUpdate.ps1", "MonoBleedingEdge/EmbedRuntime/mono-2.0-bdwgc.dll",
                     *BATTLE_FILES):
        if not (client / required).is_file():
            raise ValueError(f"Incomplete client build: {required}")
    destination = destination.resolve()
    if destination.is_relative_to(client):
        raise ValueError("Choose an output directory outside the installed client")
    destination.mkdir(parents=True, exist_ok=True)
    previous, old_files = base_inventory(base) if base else (None, {})
    # The updater shipped before the switch requires these files after every
    # intermediate step. Reuse only the exact installed copies. Never package them.
    legacy = any(name in old_files for name in RETIRED)
    if legacy and not all(name in old_files and old_files[name][0] > 0 and
                          re.fullmatch(r"[a-fA-F0-9]{64}", old_files[name][1]) for name in RETIRED):
        raise ValueError("The legacy update base is incomplete")
    releases = []
    if base:
        if not re.fullmatch(r"(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)", previous) or (
                tuple(map(int, previous.split("."))) >= tuple(map(int, version.split(".")))):
            raise ValueError("The patch base must be an older client version")
        if mirror_manifest:
            if not history:
                raise ValueError("Supply the existing mirror releases.json with --history")
            releases = json.loads(Path(history).read_bytes())
            if not any(r["tag_name"] in ("v" + previous, "patch-v" + previous) for r in releases):
                raise ValueError("Mirror history is missing the patch base")
    name = f"MTGB-Windows-x64-from-{previous}.zip" if base else "MTGB-Windows-x64.zip"
    package = destination / name
    with tempfile.NamedTemporaryFile(dir=destination, suffix=".partial", delete=False) as temp:
        pending = Path(temp.name)
    try:
        with zipfile.ZipFile(pending, "w", zipfile.ZIP_DEFLATED, compresslevel=5) as archive:
            inventory = []
            for name in roots:
                root = client / name
                if root.parent != client:
                    raise ValueError(f"Invalid program entry: {name}")
                for entry in ([root] if root.is_file() else sorted(root.rglob("*"))):
                    if entry.is_symlink() or not entry.resolve().is_relative_to(client):
                        raise ValueError(f"Linked program file: {entry}")
                    if entry.is_file():
                        relative = entry.relative_to(client).as_posix()
                        if base:
                            with entry.open("rb") as source:
                                digest = hashlib.file_digest(source, "sha256").hexdigest()
                            inventory.append([relative, entry.stat().st_size, digest])
                            # Both public 2.0.5 revisions use the same version string. Their only
                            # different managed file is the updater's player assembly.
                            mixed_base = previous == "2.0.5" and relative == "MTGB_Data/Managed/Assembly-CSharp.dll"
                            if old_files.get(relative) == (entry.stat().st_size, digest) and not mixed_base:
                                continue
                        archive.write(entry, relative)
            if base:
                patch = {"schema": 1, "from": previous, "to": version, "files": inventory}
                if legacy:
                    patch["legacyBase"] = 1
                    for name in RETIRED:
                        inventory.append([name, *old_files[name]])
                    record = json.dumps({"schema": 1, "metadata": old_files[RETIRED[0]][1],
                                         "launcher": old_files[RETIRED[1]][1]}, separators=(",", ":")).encode()
                    inventory.append([RECEIPT, len(record), hashlib.sha256(record).hexdigest()])
                    archive.writestr(RECEIPT, record)
                archive.writestr(PATCH_INDEX, json.dumps(patch, separators=(",", ":"), ensure_ascii=False))
        with zipfile.ZipFile(pending) as archive:
            failed = archive.testzip()
            if failed:
                raise ValueError(f"ZIP readback failed: {failed}")
        with pending.open("rb") as stream:
            digest = hashlib.file_digest(stream, "sha256").hexdigest()
        os.replace(pending, package)
        if mirror_manifest:
            asset = {"name": package.name, "state": "uploaded", "size": package.stat().st_size,
                     "digest": "sha256:" + digest}
            tag = ("patch-v" if base else "v") + version
            release = {"tag_name": tag, "draft": False, "prerelease": False, "assets": [asset]}
            releases = [release] + [r for r in releases if r["tag_name"] != tag]
            with tempfile.NamedTemporaryFile(dir=destination, suffix=".tmp", mode="w", encoding="utf-8",
                                             delete=False) as manifest:
                json.dump(releases, manifest)
            os.replace(manifest.name, destination / "releases.json")
        print(f"v{version}  {package}  {package.stat().st_size} bytes  sha256:{digest}")
    finally:
        pending.unlink(missing_ok=True)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("client", type=Path)
    parser.add_argument("destination", type=Path)
    parser.add_argument("--base", type=Path, help="Previous published full or patch ZIP; emit only changed files")
    parser.add_argument("--history", type=Path, help="Current mirror releases.json to retain the bootstrap and patch chain")
    parser.add_argument("--mirror-manifest", action="store_true",
                        help="Also write releases.json for the game's HTTPS update mirror")
    args = parser.parse_args()
    pack(args.client, args.destination, args.mirror_manifest, args.base, args.history)
