"""Collect Oracle face names and printed characteristics from the locked SA scripts."""
from pathlib import Path
import subprocess
import sys

engine, destination = map(Path, sys.argv[1:])
root = subprocess.check_output(["git", "-C", engine, "rev-parse", "--show-toplevel"], encoding="utf-8").strip()
headers = subprocess.check_output([
    "git", "-C", root, "grep", "-h", "-E",
    "^(Name|Types|Colors|ManaCost):", "HEAD", "--", "cards/cardsfolder/*.txt",
])
if not headers.startswith(b"Name:"):
    raise ValueError("SA script headers unavailable")
destination.parent.mkdir(parents=True, exist_ok=True)
if not destination.exists() or destination.read_bytes() != headers:
    destination.write_bytes(headers)
