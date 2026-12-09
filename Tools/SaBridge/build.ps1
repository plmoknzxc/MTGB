$ErrorActionPreference = 'Stop'
$manifest = Join-Path $PSScriptRoot 'Cargo.toml'
$output = Join-Path $PSScriptRoot '../../Assets/StreamingAssets/SaRuntime'
if (-not $env:CARGO_TARGET_DIR) {
    $env:CARGO_TARGET_DIR = Join-Path ([IO.Path]::GetTempPath()) 'mtgb-sa-build'
}
$metadataText = cargo metadata --manifest-path $manifest --locked --format-version 1
if ($LASTEXITCODE -ne 0) { throw 'Could not read locked dependencies' }
$metadata = $metadataText | ConvertFrom-Json
$engine = $metadata.packages | Where-Object name -eq 'mtg-engine'
$engineDir = Split-Path $engine.manifest_path
# Ask the pinned checkout for face headers only. The match never scans the scripts on disk.
$env:MTGB_SA_NAME_INDEX = Join-Path $metadata.target_directory 'mtgb-name-faces.txt'
python -X utf8 (Join-Path $PSScriptRoot 'name_index.py') $engineDir $env:MTGB_SA_NAME_INDEX
if ($LASTEXITCODE -ne 0) { throw 'SA card name index generation failed' }
cargo build --manifest-path $manifest --locked --release
if ($LASTEXITCODE -ne 0) { throw 'SA build failed' }
$notices = foreach ($package in $metadata.packages | Sort-Object name) {
    if ($package.source -notlike 'registry+*') { continue }
    $dir = Split-Path $package.manifest_path
    $licenses = @(Get-ChildItem -LiteralPath $dir -File | Where-Object Name -Match '^LICENSE(-MIT|-UNICODE)?(\.txt)?$')
    if (!$licenses.Count) { throw "Review license for $($package.name)" }
    foreach ($license in $licenses) {
        "$($package.name) $($package.version) — $($license.Name)"
        [IO.File]::ReadAllText($license.FullName)
    }
}
[IO.Directory]::CreateDirectory($output) | Out-Null
[IO.File]::WriteAllText((Join-Path $output 'Rust-Licenses.txt'), ($notices -join [Environment]::NewLine))
Copy-Item -LiteralPath (Join-Path $metadata.target_directory 'release/mtgb-sa.exe') -Destination $output -Force
