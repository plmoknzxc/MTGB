"""Apply reviewed changes to a private Cargo output tree. Never edit the git cache."""
import hashlib
import io
import json
import os
from pathlib import Path
import subprocess
import tarfile


def prepare():
    here = Path(__file__).resolve().parent
    out = Path(os.environ["OUT_DIR"])
    meta = json.loads(subprocess.check_output([
        os.environ["CARGO"], "metadata", "--locked", "--offline", "--format-version", "1",
        "--manifest-path", here.parent / "Cargo.toml",
    ]))
    meter, = [p for p in meta["packages"] if p["name"] == "mtg-meter"]
    root = Path(meter["manifest_path"]).parents[2]
    revision = meter["source"].split("#")[1]
    tree = revision + ":crates/mtg-engine"
    raw = subprocess.check_output(["git", "-C", root, "archive", "--format=tar", tree,
                                    "src", "data", "name-fold.json"])
    with tarfile.open(fileobj=io.BytesIO(raw)) as archive:
        for entry in archive:
            if not entry.isfile():
                continue
            dest = out / entry.name
            if not dest.resolve().is_relative_to(out.resolve()):
                raise ValueError(entry.name)
            dest.parent.mkdir(parents=True, exist_ok=True)
            data = archive.extractfile(entry).read()
            if dest.suffix == ".rs":
                data = data.replace(b'env!("CARGO_MANIFEST_DIR")', b'env!("OUT_DIR")')
                if entry.name == "src/lib.rs":
                    # The engine root is included after the wrapper's crate attributes.
                    data = data.replace(b"//!", b"//")
            dest.write_bytes(data)
    # A Cargo target inside the checkout can silently skip git-style headers
    # whose paths are relative to the extracted tree. Use unified diffs only.
    patch = here / "engine.patch"
    if any(line.startswith(b"diff --git ") for line in patch.read_bytes().splitlines()):
        raise ValueError("Use unified diff headers for the extracted SA source")
    subprocess.run(["git", "apply", "--no-index", "--whitespace=error", patch],
                   cwd=out, check=True)

    # Apply the reviewed table rules to the same private tree on both platforms.
    variants = here.parent / "variants"
    env = dict(os.environ, GIT_CEILING_DIRECTORIES=str(out.resolve().parent))
    for filename, digest in json.loads((variants / "overlays.json").read_bytes()):
        patch = variants / "rules" / filename
        if patch.parent != variants / "rules" or hashlib.sha256(patch.read_bytes()).hexdigest() != digest:
            raise ValueError("Unexpected SA rules overlay " + filename)
        # A previous build may have created files absent from the upstream archive.
        for added in patch.read_text(encoding="utf8").split("--- /dev/null\n+++ b/")[1:]:
            path = (out / added.splitlines()[0]).resolve()
            if not path.is_relative_to((out / "src").resolve()) or path.suffix != ".rs":
                raise ValueError(path)
            path.unlink(missing_ok=True)
        subprocess.run(["git", "apply", "--no-index", "--whitespace=error", patch],
                       cwd=out, env=env, check=True)


if __name__ == "__main__":
    prepare()
