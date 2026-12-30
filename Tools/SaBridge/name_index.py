"""Collect Oracle face names and printed characteristics from the locked SA scripts."""
from pathlib import Path
import subprocess
import sys
from catalog import build

engine, destination = map(Path, sys.argv[1:])
root = subprocess.check_output(["git", "-C", engine, "rev-parse", "--show-toplevel"], encoding="utf-8").strip()
build(root, destination)
