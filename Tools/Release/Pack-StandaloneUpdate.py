"""Package a verified Windows delta with the standalone updater and player instructions."""
import argparse
import os
from pathlib import Path
import shutil
import subprocess
import tempfile
import zipfile


def player_instructions(notes):
    version = notes.read_text(encoding="utf-8-sig").strip() if notes else "MTGB Windows 客户端更新"
    text = f"""{version}

怎样更新
1. 关闭 MTGB，把这个 ZIP 解压到一个临时文件夹。
2. 双击「MTGB更新.exe」，选择原来装游戏的文件夹。打开该文件夹时应当能直接看到「MTGB.exe」。
3. 点击「开始更新」。看到「MTGB 已更新」后即可启动游戏。

已经把新版程序覆盖到旧目录了怎么办？
照上面三步运行一次，选择刚刚覆盖过的游戏目录。更新器会核对文件，清理旧版残留，并保留已有的卡图、卡组、录像、自定义残局和主题。

更新完成后
默认勾选「更新成功并关闭窗口后，删除本更新器（保留 ZIP）」。如需保留解压出来的更新器，请在开始更新前取消勾选。
"""
    return text.replace("\n", "\r\n").encode("utf-8-sig")


def pack(delta, destination, icon, notes=None):
    delta = delta.resolve(strict=True)
    destination = destination.resolve()
    if delta == destination:
        raise ValueError("Use a separate output path to retain the original until installation is tested")
    with zipfile.ZipFile(delta) as archive:
        names = archive.namelist()
        if len(names) != len(set(names)) or not {"update.ps1", "MTGB/client-update-manifest.json"}.issubset(names):
            raise ValueError("Expected the verified standalone delta and its installer")
        bad = archive.testzip()
        if bad:
            raise ValueError(f"Corrupt delta entry: {bad}")
    source = Path(__file__).with_name("StandaloneUpdate.cs").resolve()
    compiler = Path(os.environ["SystemRoot"]) / "Microsoft.NET/Framework64/v4.0.30319/csc.exe"
    icon = icon.resolve(strict=True) if icon else None
    notes = notes.resolve(strict=True) if notes else None
    destination.parent.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(prefix="MTGB-wrap-", dir=destination.parent) as folder:
        work = Path(folder)
        try:
            os.link(delta, work / "delta.zip")
        except OSError:
            shutil.copyfile(delta, work / "delta.zip")
        cmd = [str(compiler), "/nologo", "/target:winexe", "/platform:x64", "/optimize+",
               "/utf8output", "/codepage:65001", "/out:MTGBUpdater.exe", "/resource:delta.zip,MTGB.Update",
               "/reference:System.IO.Compression.dll", "/reference:System.Drawing.dll",
               "/reference:System.Windows.Forms.dll"]
        if icon:
            shutil.copyfile(icon, work / "updater.ico")
            cmd.extend(["/win32icon:updater.ico", "/resource:updater.ico,MTGB.Icon"])
        if notes:
            shutil.copyfile(notes, work / "notes.txt")
            cmd.append("/resource:notes.txt,MTGB.Notes")
        subprocess.run([*cmd, str(source)], cwd=work, check=True)
        pending = work / "delivery.zip"
        with zipfile.ZipFile(pending, "w", zipfile.ZIP_STORED) as archive:
            archive.write(work / "MTGBUpdater.exe", "MTGB更新.exe")
            archive.writestr("更新说明.txt", player_instructions(notes), zipfile.ZIP_DEFLATED)
        with zipfile.ZipFile(pending) as archive:
            if archive.namelist() != ["MTGB更新.exe", "更新说明.txt"] or archive.testzip():
                raise ValueError("Update package verification failed")
        os.replace(pending, destination)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("delta", type=Path)
    parser.add_argument("destination", type=Path)
    parser.add_argument("--icon", type=Path)
    parser.add_argument("--notes", type=Path, help="UTF-8 release notes displayed before installation")
    args = parser.parse_args()
    pack(args.delta, args.destination, args.icon, args.notes)
