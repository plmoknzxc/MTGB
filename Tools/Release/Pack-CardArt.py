"""Build immutable official card-art shards. Never read player galleries."""
import argparse
import gzip
import hashlib
import importlib.util
import io
import json
import os
from pathlib import Path
import zipfile

from PIL import Image

ROOT = Path(__file__).resolve().parents[2]
spec = importlib.util.spec_from_file_location("release_images", Path(__file__).with_name("Package-Client.py"))
images = importlib.util.module_from_spec(spec)
spec.loader.exec_module(images)
LIMIT = 32 * 1024 * 1024


def groups():
    base = {row["source"] for row in images.select_images()["images"]}
    inventory = images.inventory()
    # HD is optional and preserves the same language/set/number layout.
    hd = images.IMAGES / "HD"
    if hd.is_dir():
        for p in hd.rglob("*"):
            parts = p.relative_to(hd).parts
            if p.is_file() and p.suffix.lower() in images.EXTENSIONS and (
                len(parts) == 2 or len(parts) == 3 and parts[0] == "zh-CN"
            ):
                inventory[p.relative_to(images.IMAGES).as_posix()] = p, p.stat().st_size
    for tier, names in (("base", base), ("extra", inventory.keys() - base)):
        batch, size = [], 0
        for name in sorted(names):
            path, length = inventory[name]
            if batch and size + length > LIMIT:
                yield tier, batch
                batch, size = [], 0
            batch.append((name, path))
            size += length
        if batch:
            yield tier, batch


def build_shard(entries):
    buffer = io.BytesIO()
    files = []
    with zipfile.ZipFile(buffer, "w", zipfile.ZIP_STORED) as archive:
        for name, path in entries:
            data = path.read_bytes()
            with Image.open(io.BytesIO(data)) as img:
                if img.format not in ("JPEG", "PNG") or not all(16 <= n <= 8192 for n in img.size):
                    raise ValueError(f"Invalid packaged image {name}")
                img.load()
            # Conflux's CON directory is a reserved Windows device name.
            safe_name = "/".join("_CON" if part == "CON" else part for part in name.split("/"))
            archive.writestr(zipfile.ZipInfo(safe_name), data,
                             compress_type=zipfile.ZIP_DEFLATED, compresslevel=9)
            files.append([safe_name, len(data), hashlib.sha256(data).hexdigest()])
    data = buffer.getvalue()
    return {"id": hashlib.sha256(data).hexdigest(), "size": len(data), "files": files}, data


def write_index(path, index, client_copy=None):
    tmp = path.with_suffix(".tmp")
    tmp.write_bytes(gzip.compress(json.dumps(index, ensure_ascii=False, separators=(",", ":")).encode(), mtime=0))
    os.replace(tmp, path)
    if client_copy is not None:
        # nginx static ETags use the file mtime (seconds) and byte length.
        # Publish with the mtime preserved. A different server tag simply causes a fresh GET.
        body = path.read_bytes()
        tag = f'"{int(path.stat().st_mtime):x}-{len(body):x}"'
        header = f"{tag}\n{hashlib.sha256(body).hexdigest()}\n".encode("ascii")
        client_copy.parent.mkdir(parents=True, exist_ok=True)
        client_copy.write_bytes(header + body)


def write_presence(index, path):
    # Also recognize the neutral filenames used by the old Chinese-first base archive.
    base_keys = set()
    lines = []
    for tier in ("base", "extra"):
        for shard in index[tier]:
            for name, length, _ in shard["files"]:
                if tier == "base":
                    base_keys.add((name, length))
                    base_keys.add((name.removeprefix("zh-CN/"), length))
                elif (name, length) in base_keys:
                    continue
                lines.append(f"{int(tier == 'extra')}\t{name}\t{length}\n")
    path.write_bytes(gzip.compress("".join(lines).encode(), mtime=0))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("output", type=Path)
    dest = parser.parse_args().output
    dest.mkdir(parents=True, exist_ok=True)
    index = {"format": 1, "base": [], "extra": []}
    for tier, entries in groups():
        chunk, data = build_shard(entries)
        (dest / (chunk["id"] + ".zip")).write_bytes(data)
        index[tier].append(chunk)
    seeds = ROOT / "Assets/StreamingAssets/CardArtIndexes"
    write_index(dest / "index.json.gz", index, seeds / "full.index")
    write_index(dest / "base-index.json.gz", {"format": 1, "base": index["base"], "extra": []}, seeds / "base.index")
    write_presence(index, ROOT / "Assets/StreamingAssets/CardArtPresence.gz")
