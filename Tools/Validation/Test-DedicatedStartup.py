"""Reject a broken dedicated install before opening the lobby. Uses only a disposable build copy."""
import argparse
import os
from pathlib import Path
import shutil
import socket
import subprocess
import tempfile
import time


def stage(build, root, suffix):
    # Do not import replays, client profiles, or data directories from the host.
    for name in ("MTGBServer" + suffix, "MTGBServer_Data", "UnityPlayer.dll", "UnityPlayer.so",
                 "MonoBleedingEdge", "UnityCrashHandler64.exe", "D3D12", "DirectML.dll", "Themes",
                 "libdecor-0.so.0", "libdecor-cairo.so"):
        source = build / name
        if source.is_symlink():
            raise ValueError("Expected a standalone build, not a link: " + name)
        if source.is_file():
            shutil.copy2(source, root / name)
        elif source.is_dir():
            shutil.copytree(source, root / name, symlinks=True)
    return root / ("MTGBServer" + suffix)


def expect_closed(exe, tag):
    root = exe.parent
    log = root / (tag + ".log")
    with socket.socket() as tcp, socket.socket(type=socket.SOCK_DGRAM) as udp:
        tcp.bind(("127.0.0.1", 0))
        udp.bind(tcp.getsockname())
        port = str(tcp.getsockname()[1])
    env = os.environ.copy()
    env.pop("JAVA_HOME", None)
    if os.name != "nt":
        env.update(HOME=str(root), XDG_CONFIG_HOME=str(root / ".config"))
    args = [str(exe), "-batchmode", "-nographics", "-mtgb-server", "-mtgb-loopback",
            "-port", port, "-logFile", str(log)]
    with subprocess.Popen(args, cwd=root, env=env, creationflags=getattr(subprocess, "CREATE_NO_WINDOW", 0),
                          stdout=subprocess.DEVNULL, stderr=subprocess.STDOUT) as proc:
        try:
            end = time.monotonic() + 45
            while proc.poll() is None:
                if log.exists() and "独立服务器正在监听 UDP" in log.read_text("utf8", errors="replace"):
                    raise AssertionError(tag + ": opened lobby with an invalid worker")
                if time.monotonic() > end:
                    raise TimeoutError(tag + ": expected startup to stop")
                time.sleep(.1)
        finally:
            if proc.poll() is None:
                proc.kill()
                proc.wait(timeout=10)
            if os.name == "nt":
                # UnityCrashHandler releases its own executable just after the player exits.
                time.sleep(1)
    text = log.read_text("utf8", errors="replace")
    if proc.returncode == 0 or "[SA-STARTUP]" not in text or "独立服务器正在监听 UDP" in text:
        raise AssertionError(f"{tag}: exit {proc.returncode}\n{text[-800:]}")
    print("PASS", tag, "closed before listening, exit", proc.returncode, flush=True)


def main(build):
    suffix = ".exe" if os.name == "nt" else ""
    with tempfile.TemporaryDirectory(prefix="mtgb-startup-") as tmp:
        root = Path(tmp).resolve()
        exe = stage(build.resolve(strict=True), root, suffix)
        folder = root / "MTGBServer_Data" / "StreamingAssets" / "SaRuntime"
        worker, table = folder / ("mtgb-sa" + suffix), folder / "printings.tsv"
        for item in (exe, worker, table):
            if not item.is_file() or item.is_symlink() or not item.resolve().is_relative_to(root):
                raise ValueError("Expected local build file " + str(item))
        if os.name != "nt":
            exe.chmod(0o700)
            worker.chmod(0o700)
        subprocess.run([str(worker), "--check-catalog"], cwd=root, timeout=90, check=True,
                       creationflags=getattr(subprocess, "CREATE_NO_WINDOW", 0))
        # A worker from the wrong platform must not be used as a fallback.
        other = worker.with_name("mtgb-sa" if suffix else "mtgb-sa.exe")
        if other.exists() or other.is_symlink():
            raise ValueError("Unexpected second worker in " + str(folder))
        worker.rename(other)
        expect_closed(exe, "wrong-platform")
        other.rename(worker)
        if os.name != "nt":
            worker.chmod(0o600)
            expect_closed(exe, "not-executable")
            worker.chmod(0o700)
        header, body = table.read_bytes().split(b"\n", 1)
        fields = header.split(b"\t")
        fields[1] = b"0" * 64
        table.write_bytes(b"\t".join(fields) + b"\n" + body)
        expect_closed(exe, "worker-digest")
        table.write_bytes(header + b"\n" + body + b"x")
        expect_closed(exe, "table-digest")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("build", type=Path, help="Dedicated server build for the current platform")
    main(parser.parse_args().build)
