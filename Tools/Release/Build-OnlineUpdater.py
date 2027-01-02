"""Build the single-file Windows x64 updater using .NET SDK 9 and .NET Framework 4.8."""
import os
import subprocess
import sys
from pathlib import Path

root = Path(__file__).resolve().parents[2]
net = root / 'Assets/Scripts/Networking'
assets = root / 'Assets/StreamingAssets'
sdk = Path(os.environ['ProgramFiles']) / 'dotnet/sdk'
version = subprocess.check_output(['dotnet', '--version'], text=True).strip()
compiler = sdk / version / 'Roslyn/bincore/csc.dll'
json_dll = sdk / version / 'Containers/tasks/net472/Newtonsoft.Json.dll'
refs = Path(os.environ['ProgramFiles(x86)']) / 'Reference Assemblies/Microsoft/Framework/.NETFramework/v4.8'
notice = next((root / 'Library/PackageCache').glob('com.unity.nuget.newtonsoft-json@*/Third Party Notices.md'))
out = Path(sys.argv[1]).resolve()
out.mkdir(parents=True, exist_ok=True)
sources = ['ClientReleaseUpdate.cs', 'ClientReleaseUpdate.Patch.cs', 'ClientReleaseUpdate.Download.cs',
           'ClientReleaseUpdate.Routes.cs', 'LegacyClientRetirement.cs', 'CardArtPackages.cs']
libs = ['mscorlib', 'System', 'System.Core', 'System.Net.Http', 'System.IO.Compression',
        'System.IO.Compression.FileSystem', 'System.Drawing', 'System.Windows.Forms',
        'System.Xml', 'System.Runtime.Serialization', 'System.Numerics']
subprocess.run([
    'dotnet', str(compiler), '/nologo', '/noconfig', '/nostdlib+', '/langversion:latest',
    '/target:winexe', '/platform:x64', '/optimize+', '/deterministic', '/utf8output',
    '/out:' + str(out / 'MTGBUpdater.exe'), *['/r:' + str(refs / (lib+'.dll')) for lib in libs],
    f'/r:{json_dll}', f'/resource:{json_dll},Json', f'/resource:{notice},Notices',
    f'/resource:{assets / "InstallClientUpdate.ps1"},Installer',
    f'/resource:{assets / "ClientProgramFiles.txt"},Entries',
    str(root / 'Tools/Release/OnlineUpdater.cs'), *[str(net / file) for file in sources]
], check=True)
