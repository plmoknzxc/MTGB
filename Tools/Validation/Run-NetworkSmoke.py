"""Run real Windows processes against the existing MTGB network transport."""
import argparse
import csv
import ctypes
import json
from pathlib import Path
import subprocess
import time


class MemoryCounters(ctypes.Structure):
    # Windows PROCESS_MEMORY_COUNTERS_EX, including PrivateUsage. Unity Mono
    # can report zero for both in-game WorkingSet64 readings.
    _fields_ = [("cb", ctypes.c_uint32), ("faults", ctypes.c_uint32),
                ("peak_rss", ctypes.c_size_t), ("rss", ctypes.c_size_t),
                ("quotas_and_pagefile", ctypes.c_size_t * 6), ("private", ctypes.c_size_t)]


def wait_for_listener(process, log, port, timeout=90):
    # Both host modes log this only after the transport and room directory start.
    # Cold SA startup may take longer than the client's connection timeout.
    markers = tuple(f"正在监听 UDP {port}{end}".encode("utf-8") for end in ("。", "，"))
    started = time.monotonic()
    while time.monotonic() - started < timeout:
        code = process.poll()
        if code is not None:
            raise RuntimeError(f"Host exited with status {code} before listening on UDP {port}. See {log}")
        try:
            data = log.read_bytes()
        except (FileNotFoundError, PermissionError):
            data = b""
        if any(marker in data for marker in markers):
            print(f"Host ready on UDP {port} in {time.monotonic() - started:.1f}s", flush=True)
            return
        time.sleep(0.1)
    raise TimeoutError(f"No listener on UDP {port} after {timeout}s. See {log}")


def sample_memory(writer, processes, elapsed):
    for role, process in processes:
        if process.poll() is not None:
            continue
        counters = MemoryCounters()
        counters.cb = ctypes.sizeof(counters)
        # Use the existing child handle, never a new lookup by a recycled PID.
        if ctypes.windll.psapi.GetProcessMemoryInfo(ctypes.c_void_p(int(process._handle)),
                                                    ctypes.byref(counters), counters.cb):
            writer.writerow([elapsed, role, process.pid, counters.rss, counters.private])
        elif process.poll() is None:
            raise ctypes.WinError()


parser = argparse.ArgumentParser()
parser.add_argument("--mode", choices=["dedicated", "lan", "mismatch", "multiroom"], default="dedicated")
parser.add_argument("--build-dir", type=Path)
parser.add_argument("--best-of", type=int, choices=[1, 3], default=3)
parser.add_argument("--rooms", type=int, choices=(2, 3, 4),
                    help="Number of two-player rooms for multiroom mode (default 2)")
parser.add_argument("--memory-actions", type=int, default=0,
                    help="Exercise the long-match fixture instead of reconnects. Requires --best-of 1.")
server = parser.add_mutually_exclusive_group()
server.add_argument("--server-exe", type=Path)
server.add_argument("--connect-port", type=int,
                    help="Use a test server already listening on 127.0.0.1, for example a Linux build in WSL. "
                         "Launch and stop only the Windows clients.")
parser.add_argument("--output-dir", type=Path, help="Separate evidence directory; defaults to the historical smoke path")
args = parser.parse_args()
if args.connect_port is not None and not 1 <= args.connect_port <= 65535:
    parser.error("--connect-port must be between 1 and 65535")
if args.mode == "lan" and (args.server_exe or args.connect_port is not None):
    parser.error("LAN smoke starts its own host and cannot use a separate server")
if args.rooms and args.mode != "multiroom":
    parser.error("--rooms requires --mode multiroom")
if args.memory_actions and (args.best_of != 1 or args.mode == "mismatch" or not 10 <= args.memory_actions <= 10000):
    parser.error("--memory-actions requires 10 to 10000 actions, a playable mode and --best-of 1")
root = Path(__file__).resolve().parents[2]
build = args.build_dir.resolve() if args.build_dir else root / "Builds/ClientValidation"
output = args.output_dir.resolve() if args.output_dir else root / ".tools/network-smoke" / (args.mode + ("-bo1" if args.best_of == 1 else ""))
output.mkdir(parents=True, exist_ok=True)
roles = ["server", "client1", "client2"] if args.mode == "dedicated" else ["host", "client2"]
if args.mode == "mismatch":
    roles = ["server", "incompatible"]
if args.mode == "multiroom":
    roles = ["server"] + [f"client{i+1}" for i in range(2 * (args.rooms or 2))]
processes = []
port = "17877" if args.mode == "dedicated" else "17878"
if args.connect_port is not None:
    roles.remove("server")
    port = str(args.connect_port)
memory = None
try:
    if args.memory_actions:
        memory = (output / "process-memory.csv").open("w", encoding="utf-8", newline="")
        writer = csv.writer(memory)
        writer.writerow(["elapsed_ms", "role", "pid", "working_set_bytes", "private_bytes"])
        started = time.monotonic()
    for role in roles:
        report = output / (role + ".json")
        report.unlink(missing_ok=True)
        log = output / (role + ".log")
        # An earlier run in this output directory must not signal readiness.
        if role in ("server", "host"):
            log.unlink(missing_ok=True)
        cmd = [str(build / "MTGB.exe"), "-batchmode", "-nographics", "-mtgb-loopback",
               "-name", "smoke-" + role, "-mtgb-profile", "forge-smoke-" + role, "-forge-smoke", role,
               "-forge-report", str(report), "-forge-port", port,
               "-forge-bestof", str(args.best_of),
               "-forge-memory-actions", str(args.memory_actions),
               "-forge-room", "forge-" + args.mode,
               "-logFile", str(log)]
        if args.mode == "multiroom" and role.startswith("client"):
            pair = (int(role[6:]) - 1) // 2
            cmd[cmd.index("-forge-room") + 1] = "forge-multi-" + "abcd"[pair]
        process_directory = build
        if role == "server" and args.server_exe:
            executable = args.server_exe.resolve()
            cmd[0] = str(executable)
            process_directory = executable.parent
            # Use the dedicated entry point, without the optional client test driver.
            cmd = [str(executable), "-batchmode", "-nographics", "-mtgb-server", "-mtgb-loopback",
                   "-port", port, "-logFile", str(log)]
        process = subprocess.Popen(cmd, cwd=process_directory, creationflags=subprocess.CREATE_NO_WINDOW)
        processes.append((role, process))
        print("Started", role, process.pid, flush=True)
        if role in ("server", "host"):
            wait_for_listener(process, log, port)
    deadline = time.monotonic() + (620 if args.memory_actions else 200)
    while time.monotonic() < deadline:
        if memory:
            sample_memory(writer, processes, round((time.monotonic() - started) * 1000))
            memory.flush()
        clients = [(role, p) for role, p in processes if role != "server"]
        if all(p.poll() is not None for _, p in clients):
            break
        time.sleep(1)
    successful = True
    for role, process in processes:
        if role == "server":
            continue
        path = output / (role + ".json")
        result = json.loads(path.read_text(encoding="utf-8-sig")) if path.exists() else {"success": False, "detail": "No report"}
        print(role, json.dumps(result, ensure_ascii=False), flush=True)
        successful &= result["success"] and process.poll() == 0
        if role != "incompatible":
            successful &= result.get("games") == args.best_of // 2 + 1
        if args.memory_actions:
            successful &= result.get("responseSamples", 0) >= args.memory_actions - 5
    if not successful:
        raise SystemExit(1)
finally:
    if memory:
        memory.close()
    for role, process in processes:
        if process.poll() is None:
            subprocess.run(["taskkill", "/PID", str(process.pid), "/T", "/F"], capture_output=True)
