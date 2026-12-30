"""Inventory registered SA checks. Only explicit --run starts real matches."""
import argparse
from collections import Counter
from datetime import datetime, timezone
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile

from card_data import STREAM, ROOT, HERE, digest, verify
from validate_runtime import suite_paths

MODES = HERE / "variants/protocol/run.py"
OUTPUT = ROOT / ".tools/sa-validation/coverage"


def profile_groups(data, registered):
    checks = data["checks"]
    if not checks or checks.keys() != data["cards"].keys() or checks.keys() - registered:
        raise ValueError("Profile names, script hashes or printing registrations disagree")
    if data["engine"] not in (HERE / "Cargo.lock").read_text(encoding="utf-8"):
        raise ValueError("Stale engine revision in profile manifest")
    return dict(sorted(Counter(spec.get("lane") or spec["kind"] for spec in checks.values()).items()))


def require_complete(report, identity, suites):
    if (not report["passed"] or not report["unchanged"] or report["sha256"] != identity
            or report["expected"] != len(suites) or set(report["exit_codes"]) != set(suites)
            or any(code != 0 for code in report["exit_codes"].values())):
        raise ValueError("Missing, failed or stale SA suite results")


def command(script, *args, env=None, log=None):
    return subprocess.run([sys.executable, "-B", "-X", "utf8", str(script), *map(str, args)],
                          stdout=log or subprocess.PIPE, stderr=subprocess.STDOUT if log else None,
                          check=True, encoding="utf-8", env=env, cwd=ROOT).stdout


def inventory(stream, server=False):
    info = verify(stream, server=server)
    directory = stream / "SaRuntime"
    exe = directory / ("mtgb-sa" if server and (directory / "mtgb-sa").is_file() else "mtgb-sa.exe")
    index = directory / "printings.tsv"
    version, *rows = index.read_text(encoding="utf-8-sig").splitlines()
    names = {line.split("\t", 1)[1] for line in rows}
    profiles = json.loads((HERE / "approved_keywords.json").read_bytes())
    groups = profile_groups(profiles, names)
    modes = json.loads(command(MODES, "--plan"))
    if sum(modes.values()) - modes["boundary"] + len(rows) + 48 != info["printings"]:
        raise ValueError("Unaccounted SA printings")
    suites = [p.name for p in suite_paths()]
    if len(set(suites)) != len(suites) or not all((HERE / name).is_file() for name in suites):
        raise ValueError("Invalid SA suite registry")
    return exe, dict(protocol=version.split("\t")[0], engine=profiles["engine"],
                     sha256={p.name: digest(p) for p in (exe, index)}, printings=info["printings"],
                     ordinary=len(rows), names=len(names), profiles=sum(groups.values()), groups=groups,
                     modes=modes, suites=suites, result="inventory")


def run(exe, plan, folder):
    env = dict(os.environ, MTGB_SA_WORKER=str(exe))
    for key in ("MTGB_SA_TRIAL", "MTGB_SA_PROFILE_CHECKPOINT", "PYTHONOPTIMIZE"):
        env.pop(key, None)
    env["MTGB_SA_PROFILE_PROGRESS"] = str((folder / "profiles.jsonl").resolve())
    report = folder / "protocol.json"
    with (folder / "protocol.log").open("w", encoding="utf-8") as log:
        command(HERE / "validate_runtime.py", "--worker", exe, "--report", report, env=env, log=log)
    require_complete(json.loads(report.read_bytes()), plan["sha256"], plan["suites"])
    records = folder / "modes.jsonl"
    with (folder / "modes.log").open("w", encoding="utf-8") as log:
        command(MODES, "--worker", exe, "--out", records, env=env, log=log)
        command(MODES, "--worker", exe, "--verify", records, env=env, log=log)
    if any(digest(exe.with_name(name)) != value for name, value in plan["sha256"].items()):
        raise ValueError("Worker changed during validation")


def summary(report):
    states = dict(inventory="仅盘点，未执行对局", running="运行中", failed="失败或中断", passed="对局测试通过")
    lines = [f'# {report["protocol"]} 机制验证', '', states[report["result"]], '',
             f'普通印刷 {report["ordinary"]} 个，涉及 {report["names"]} 个牌名。',
             f'双人配置覆盖 {report["profiles"]} 个牌名，另有独立专项验证。',
             '清单只反映已登记的测试。对局结果与 Unity 操作、显示证据分开记录。',
             '', '## 双人配置分组', '']
    lines.extend(f"- {key} × {count}" for key, count in report["groups"].items())
    lines.extend(["", "## 模式专属印刷与边界", ""])
    lines.extend(f"- {key} × {count}" for key, count in report["modes"].items())
    lines.extend(["", f'## 协议验证脚本（{len(report["suites"])} 组）', ""])
    lines.extend(f"- {name}" for name in report["suites"])
    return "\n".join(lines) + "\n"


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--run", action="store_true")
    parser.add_argument("--server", action="store_true")
    parser.add_argument("--streaming", type=Path, default=STREAM)
    parser.add_argument("--output", type=Path, default=OUTPUT)
    args = parser.parse_args()
    args.output = args.output.resolve()
    if not __debug__:
        parser.error("Python assertions must be enabled")
    exe, plan = inventory(args.streaming.resolve(), args.server)
    args.output.mkdir(parents=True, exist_ok=True)
    folder = None

    def record(state):
        plan["result"] = state
        for dest in ([folder, args.output] if folder else [args.output]):
            for name, text in (("coverage.json", json.dumps(plan, indent=2, ensure_ascii=False) + "\n"),
                               ("README.md", summary(plan))):
                tmp = dest / f".{name}.{os.getpid()}"
                tmp.write_text(text, encoding="utf-8")
                tmp.replace(dest / name)

    if args.run:
        tag = datetime.now(timezone.utc).strftime("%Y%m%dT%H%M%SZ-")
        folder = Path(tempfile.mkdtemp(dir=args.output, prefix=tag))
        plan["run"] = folder.name
        record("running")
        try:
            run(exe, plan, folder)
        except BaseException:
            record("failed")
            raise
        record("passed")
    else:
        record("inventory")
    print(plan["result"], plan["protocol"], len(plan["suites"]), "suites,", plan["profiles"],
          "profiles,", sum(plan["modes"].values()), "mode cases", folder or args.output)


if __name__ == "__main__":
    main()
