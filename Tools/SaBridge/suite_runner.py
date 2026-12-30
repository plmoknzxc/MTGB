"""Opt-in resumable execution of the complete Rust migration test inventory."""
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
import hashlib
import json
import re
import subprocess


def digest(data):
    return hashlib.sha256(data).hexdigest()


def inputs(env):
    # Rust also reads trial data, multiplayer plans and interaction records
    # at run time. The binary hash alone cannot identify those inputs.
    result = {}
    for key, val in sorted(env.items()):
        if not key.startswith("MTGB_SA_") or key.endswith(("_FRAMES", "_REPORT")):
            continue
        result[key] = str(val)
        if val and Path(val).is_file():
            result[key] += ":" + digest(Path(val).read_bytes())
    return result


def inventory(exe, env):
    lines = subprocess.check_output([exe, "--list", "--format", "terse"], env=env)
    names = [line[:-6] for line in lines.decode().splitlines() if line.endswith(": test")]
    if not names or len(set(names)) != len(names):
        raise ValueError(f"Incomplete test manifest for {exe}")
    return sorted(names)


def passed(names, stdout):
    text = stdout.decode("utf-8", "replace")
    seen = re.findall(r"^test (\S+) \.\.\. ", text, re.M)
    return (sorted(seen) == sorted(names) and
            f"test result: ok. {len(names)} passed; 0 failed; 0 ignored; 0 measured;" in text)


def run(command, env, out, threads):
    work = out / "rust-tests"
    work.mkdir(parents=True, exist_ok=True)
    build = subprocess.run([*command, "--no-run", "--message-format=json-render-diagnostics"],
                           env=env, stdout=subprocess.PIPE, check=True)
    executables = {}
    for line in build.stdout.splitlines():
        row = json.loads(line)
        if (row.get("reason") == "compiler-artifact" and row.get("executable")
                and row["profile"]["test"]):
            name = row["target"]["name"]
            if name in executables:
                raise ValueError(f"Duplicate test target {name}")
            executables[name] = Path(row["executable"])
    if set(executables) != {"mtgb-sa", "catalog_suite"}:
        raise ValueError(f"Unexpected test targets: {sorted(executables)}")
    context = inputs(env)
    jobs = []
    for target, exe in sorted(executables.items(), reverse=True):
        binary = digest(exe.read_bytes())
        names = inventory(exe, env)
        step = 4 if target == "catalog_suite" else 1
        for start in range(0, len(names), step):
            group = names[start:start+step]
            key = dict(binary=binary, inputs=context, names=group)
            jobs.append((exe, work / f"{target}-{start:03}", key))
        print(f"{target}: {len(names)} tests ({binary[:12]})", flush=True)

    def execute(job):
        exe, base, key = job
        names = key["names"]
        receipt = base.with_suffix(".json")
        stdout, stderr = base.with_suffix(".stdout"), base.with_suffix(".stderr")
        # Always regenerate externally consumed files, including Unity frames.
        writes = any("four_seat" in name or any(
            k.endswith("_FRAMES") and k[8:-7].lower() in name.lower() for k in env
            if k.startswith("MTGB_SA_")) for name in names)
        if not writes and receipt.exists() and stdout.exists() and stderr.exists():
            a, b = stdout.read_bytes(), stderr.read_bytes()
            expected = dict(**key, stdout=digest(a), stderr=digest(b))
            try:
                if json.loads(receipt.read_bytes()) == expected and passed(names, a):
                    return 0, a, b
            except ValueError:
                pass  # Interrupted write. Rerun the whole group.
        result = subprocess.run([exe, "--test-threads=1", "--nocapture", "--exact", *names],
                                env=env, capture_output=True)
        a, b = result.stdout, result.stderr
        stdout.write_bytes(a)
        stderr.write_bytes(b)
        code = result.returncode or int(not passed(names, a))
        if not code:
            meta = dict(**key, stdout=digest(a), stderr=digest(b))
            tmp = receipt.with_suffix(".tmp")
            tmp.write_text(json.dumps(meta), encoding="utf8")
            tmp.replace(receipt)
        print(base.name, names[0], code, flush=True)
        return code, a, b

    with ThreadPoolExecutor(max_workers=threads) as pool:
        results = list(pool.map(execute, jobs))
    if inputs(env) != context or any(
            digest(exe.read_bytes()) != key["binary"] for exe, _, key in
            {job[0]: job for job in jobs}.values()):
        raise ValueError("Migration inputs changed during Rust tests")
    return subprocess.CompletedProcess(command, int(any(r[0] for r in results)),
                                       b"\n".join(r[1] for r in results),
                                       b"\n".join(r[2] for r in results))
