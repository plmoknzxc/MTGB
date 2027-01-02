# Run with Windows PowerShell 5.1 from the checkout. Only test a fresh D: fixture.
$ErrorActionPreference = 'Stop'
$repo = [IO.Path]::GetFullPath((Join-Path $PSScriptRoot '../../..'))
$installer = Join-Path $repo 'Assets/StreamingAssets/InstallClientUpdate.ps1'
$testRoot = Join-Path $repo '.tools/client-update-install-tests'
if ([IO.Path]::GetPathRoot($testRoot) -ne 'D:\') { throw 'Tests require the D: workspace.' }
$null = [IO.Directory]::CreateDirectory($testRoot)
$testRoot = (Resolve-Path -LiteralPath $testRoot).Path
$fixture = Join-Path $testRoot ([Guid]::NewGuid().ToString('N'))
$null = [IO.Directory]::CreateDirectory($fixture)

# Load the actual file operations without running the process handshake or launching the game.
$tokens = $null
$errors = $null
$ast = [Management.Automation.Language.Parser]::ParseFile($installer, [ref]$tokens, [ref]$errors)
if ($errors.Count) { throw $errors[0] }
foreach ($definition in $ast.EndBlock.Statements) {
    if ($definition -is [Management.Automation.Language.FunctionDefinitionAst] -and
        $definition.Name -in 'Move-Entry','Get-InstallEntries','Install-Entries','Restore-Entries','Invoke-ClientInstall') {
        . ([scriptblock]::Create($definition.Extent.Text))
    }
}

function Assert-InstallState([string]$version) {
    foreach ($name in 'MTGB.exe', 'UnityPlayer.dll', 'MTGB_Data/globalgamemanagers') {
        if ([IO.File]::ReadAllText((Join-Path $root $name)) -ne $version) { throw "Unexpected $name for $version" }
    }
    if ([IO.File]::Exists((Join-Path $root 'retired.dll')) -ne ($version -eq 'old')) { throw 'Retired entry mismatch.' }
    if ([IO.File]::ReadAllText((Join-Path $root 'Decks/user.mdk')) -ne 'player') { throw 'Player data changed.' }
}

function Start-InstalledClient {
    Assert-InstallState $expected
    $result.Starts++
}

function Request-InstallRetry([string]$name) {
    if ($name -ne 'MTGB_Data' -or $result.Prompts -ne 0) { throw "Unexpected retry: $name" }
    Assert-InstallState 'old'
    if ([IO.File]::ReadAllText((Join-Path $payload 'MTGB.exe')) -ne 'new') { throw 'Staged program not restored.' }
    $result.Prompts++
    $held.Dispose()
    return $mode -eq 'retry'
}

function Test-InstallCase([string]$mode) {
    $root = Join-Path $fixture ("MTGB(不含卡图) " + $mode)
    $payload = Join-Path $root 'stage/payload'
    $backup = Join-Path $root 'stage/backup'
    $entries = @('MTGB.exe','MTGB_Data','UnityPlayer.dll','retired.dll')
    $expected = if ($mode -eq 'cancel') { 'old' } else { 'new' }
    $result = @{Starts=0; Prompts=0}
    foreach ($folder in $root, $payload) {
        $null = [IO.Directory]::CreateDirectory((Join-Path $folder 'MTGB_Data'))
        foreach ($name in 'MTGB.exe','UnityPlayer.dll','MTGB_Data/globalgamemanagers') {
            $version = if ($folder -eq $root) { 'old' } else { 'new' }
            [IO.File]::WriteAllText((Join-Path $folder $name), $version)
        }
    }
    $null = [IO.Directory]::CreateDirectory($backup)
    $null = [IO.Directory]::CreateDirectory((Join-Path $root 'Decks'))
    [IO.File]::WriteAllText((Join-Path $root 'Decks/user.mdk'), 'player')
    [IO.File]::WriteAllText((Join-Path $root 'retired.dll'), 'old')
    # Force a partial install before reaching the locked directory.
    $files = @(Get-InstallEntries | Sort-Object { if ($_.Name -eq 'MTGB_Data') { 1 } else { 0 } })
    $held = $null
    $release = $null
    try {
        if ($mode -ne 'normal') {
            $path = Join-Path $payload 'MTGB_Data/globalgamemanagers'
            $held = [IO.File]::Open($path,'Open','Read','None')
        }
        if ($mode -eq 'transient') {
            $release = [PowerShell]::Create()
            $null = $release.AddScript('param($handle) Start-Sleep -Milliseconds 600; $handle.Dispose()').AddArgument($held)
            $task = $release.BeginInvoke()
        }
        $clock = [Diagnostics.Stopwatch]::StartNew()
        Invoke-ClientInstall
        if ($release) { $null = $release.EndInvoke($task) }
        $prompts = if ($mode -in 'retry','cancel') { 1 } else { 0 }
        if ($result.Starts -ne 1 -or $result.Prompts -ne $prompts) { throw "Unexpected result in $mode" }
        if ($mode -eq 'transient' -and $clock.ElapsedMilliseconds -lt 500) { throw 'Lock not exercised.' }
        Write-Output "PASS installer $mode ($($clock.ElapsedMilliseconds) ms)"
    } finally {
        if ($held) { $held.Dispose() }
        if ($release) { $release.Dispose() }
    }
}

function Test-PartialRestore {
    $root = Join-Path $fixture 'rollback'
    $backup = Join-Path $root 'backup'
    $null = [IO.Directory]::CreateDirectory($backup)
    $new = @()
    $old = @('MTGB.exe','UnityPlayer.dll')
    foreach ($name in $old) { [IO.File]::WriteAllText((Join-Path $backup $name), 'old') }
    [IO.File]::WriteAllText((Join-Path $root 'MTGB.exe'), 'occupied')
    $reported = $false
    try { Restore-Entries }
    catch { $reported = $_.Exception.Message.Contains($backup) }
    if (!$reported -or [IO.File]::ReadAllText((Join-Path $backup 'MTGB.exe')) -ne 'old' -or
        [IO.File]::ReadAllText((Join-Path $root 'MTGB.exe')) -ne 'occupied' -or
        [IO.File]::ReadAllText((Join-Path $root 'UnityPlayer.dll')) -ne 'old') {
        throw 'Rollback did not protect backup files or restore unrelated entries.'
    }
    Write-Output 'PASS installer incomplete rollback preserves the backup and restores independent entries'
}

try {
    foreach ($case in 'normal','transient','retry','cancel') { Test-InstallCase $case }
    Test-PartialRestore
} finally {
    $actual = (Resolve-Path -LiteralPath $fixture).Path
    if ([IO.Directory]::GetParent($actual).FullName -eq $testRoot -and
        [IO.Path]::GetFileName($actual) -cmatch '^[a-f0-9]{32}$') {
        Remove-Item -LiteralPath $actual -Recurse -Force
    }
}
