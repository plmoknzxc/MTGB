param([string]$OutputDirectory, [switch]$LinuxServer, [string]$StageLinuxDirectory)
$ErrorActionPreference = 'Stop'
$manifest = Join-Path $PSScriptRoot 'Cargo.toml'
$client = Join-Path $PSScriptRoot '../../Assets/StreamingAssets/SaRuntime'
$output = if ($LinuxServer) { Join-Path $PSScriptRoot '../../.tools/sa-server-linux' } else { $client }
if ($OutputDirectory) { $output = $OutputDirectory }
if ($StageLinuxDirectory) {
    # Only pipeline.py may stage the two platforms together. Never skip the
    # standalone regression when writing directly to a runtime directory.
    $stage = [IO.Path]::GetFullPath((Join-Path $PSScriptRoot '../../.tools/sa-check-current'))
    if ($LinuxServer -or !$env:MTGB_SA_TRIAL -or !$OutputDirectory -or
        [IO.Path]::GetFullPath($output) -ne (Join-Path $stage ('worker' + $env:MTGB_SA_BATCH)) -or
        [IO.Path]::GetFullPath($StageLinuxDirectory) -ne (Join-Path $stage ('linux' + $env:MTGB_SA_BATCH)) -or
        $env:MTGB_SA_BATCH -notmatch '^[0-9]+$') {
        throw 'Paired builds require separate batch staging folders.'
    }
}
if ($LinuxServer -and ([IO.Path]::GetFullPath($output) -eq [IO.Path]::GetFullPath($client) -or
        (Test-Path -LiteralPath (Join-Path $output 'mtgb-sa.exe')))) {
    throw 'Use a separate output directory for the Linux server.'
}
if (-not $env:CARGO_TARGET_DIR) {
    $env:CARGO_TARGET_DIR = Join-Path ([IO.Path]::GetTempPath()) 'mtgb-sa-build'
}
$metadataText = cargo metadata --manifest-path $manifest --locked --format-version 1
if ($LASTEXITCODE -ne 0) { throw 'Could not read locked dependencies' }
$metadata = $metadataText | ConvertFrom-Json
$engine = $metadata.packages | Where-Object name -eq 'mtg-meter'
$engineDir = Split-Path $engine.manifest_path
# Generate both the name index and the worker's printing table from the locked tree.
$env:MTGB_SA_NAME_INDEX = Join-Path $metadata.target_directory 'mtgb-name-faces.txt'
$env:MTGB_SA_CARDS = Join-Path $metadata.target_directory 'mtgb-cards.rs'
$env:MTGB_SA_PRINTINGS = Join-Path $metadata.target_directory 'mtgb-printings.tsv'
python -X utf8 (Join-Path $PSScriptRoot 'name_index.py') $engineDir $env:MTGB_SA_NAME_INDEX
if ($LASTEXITCODE -ne 0) { throw 'SA card name index generation failed' }
cargo build --manifest-path $manifest --locked --release
if ($LASTEXITCODE -ne 0) { throw 'SA build failed' }
$worker = Join-Path $metadata.target_directory 'release/mtgb-sa.exe'
& $worker --check-catalog
if ($LASTEXITCODE -ne 0) { throw 'SA printing/script validation failed' }
if (!$StageLinuxDirectory) {
    # catalog_suite imports the same generated tests without compiling the
    # entire catalog a second time in a separate lib test binary.
    # Match migration.py's test stack for recursive trigger scenarios. Keep
    # the override local to libtest, including when a regression fails.
    $previousStack = $env:RUST_MIN_STACK
    try {
        if (!$previousStack) { $env:RUST_MIN_STACK = '67108864' }
        cargo test --manifest-path $manifest --locked --release -j 1 --bin mtgb-sa --test catalog_suite -- --nocapture --test-threads=2
        if ($LASTEXITCODE -ne 0) { throw 'SA rules regression failed' }
    } finally {
        $env:RUST_MIN_STACK = $previousStack
    }
}
$windowsWorker = $worker
if ($LinuxServer -or $StageLinuxDirectory) {
    $env:CARGO_TARGET_X86_64_UNKNOWN_LINUX_MUSL_LINKER = 'rust-lld'
    cargo build --manifest-path $manifest --locked --release --target x86_64-unknown-linux-musl
    if ($LASTEXITCODE -ne 0) { throw 'SA Linux build failed' }
    $worker = Join-Path $metadata.target_directory 'x86_64-unknown-linux-musl/release/mtgb-sa'
    rustc --edition 2021 -C linker=rust-lld -O --target x86_64-unknown-linux-musl (Join-Path $PSScriptRoot 'match_relay.rs') -o ($worker + '-relay')
    if ($LASTEXITCODE -ne 0) { throw 'SA Linux relay build failed' }
}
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
function Write-SaRuntime([string]$output, [string]$worker) {
    if ([IO.Path]::GetFullPath($output).TrimEnd('\','/') -ne [IO.Path]::GetFullPath($client).TrimEnd('\','/')) {
        foreach ($name in 'SA-LICENSE.txt', 'SA-NOTICE.txt') {
            Copy-Item -LiteralPath (Join-Path $client $name) -Destination $output -Force
        }
    }
    [IO.File]::WriteAllText((Join-Path $output 'Rust-Licenses.txt'), ($notices -join [Environment]::NewLine))
    Copy-Item -LiteralPath $worker -Destination $output -Force
    if ([IO.Path]::GetFileName($worker) -eq 'mtgb-sa') {
        Copy-Item -LiteralPath ($worker + '-relay') -Destination $output -Force
    }
    $digest = (Get-FileHash -LiteralPath $worker -Algorithm SHA256).Hash
    $indexDigest = (Get-FileHash -LiteralPath $env:MTGB_SA_PRINTINGS -Algorithm SHA256).Hash
    $rows = [IO.File]::ReadAllText($env:MTGB_SA_PRINTINGS)
    [IO.File]::WriteAllText((Join-Path $output 'printings.tsv'), "SA27`t$digest`t$indexDigest`n$rows")
}
if ($StageLinuxDirectory) {
    Write-SaRuntime $output $windowsWorker
    [IO.Directory]::CreateDirectory($StageLinuxDirectory) | Out-Null
    Write-SaRuntime $StageLinuxDirectory $worker
} else {
    Write-SaRuntime $output $worker
}
