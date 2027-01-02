# The running client copies this installed helper into its verified staging folder.
$ErrorActionPreference = 'Stop'
$stage = [IO.Path]::GetFullPath($PSScriptRoot)
if ([IO.Path]::GetFileName($stage) -cnotmatch '^\.mtgb-update-[0-9a-f]{32}$') { throw 'Invalid update directory.' }
$root = [IO.Directory]::GetParent($stage).FullName
$payload = Join-Path $stage 'payload'
$backup = Join-Path $stage 'backup'
$client = Join-Path $root 'MTGB.exe'
$ready = Join-Path $stage 'ready'
$commit = Join-Path $stage 'commit'
$entries = Get-Content -LiteralPath (Join-Path $root 'MTGB_Data/StreamingAssets/ClientProgramFiles.txt')
$lock = $null
$clean = $false

function Move-Entry([string]$from, [string]$to) {
    # File and directory handles may be released shortly after the game exits.
    $delay = 100
    $elapsed = [Diagnostics.Stopwatch]::StartNew()
    while ($true) {
        try {
            if ([IO.Directory]::Exists($from)) { [IO.Directory]::Move($from, $to) }
            else { [IO.File]::Move($from, $to) }
            return
        } catch {
            $cause = $_.Exception.GetBaseException()
            $code = $cause.HResult -band 0xffff
            if ($code -notin 5, 32, 33, 1224 -or [IO.Directory]::Exists($to) -or [IO.File]::Exists($to)) { throw }
            if ($elapsed.ElapsedMilliseconds -ge 8000) {
                $failure = [IO.IOException]::new($cause.Message, $cause)
                $failure.Data['BlockedEntry'] = [IO.Path]::GetFileName($from)
                throw $failure
            }
            Start-Sleep -Milliseconds $delay
            $delay = [Math]::Min(1000, $delay * 2)
        }
    }
}

function Get-InstallEntries {
    $files = @(Get-ChildItem -LiteralPath $payload -Force)
    foreach ($item in $files) {
        if ($entries -cnotcontains $item.Name -or ($item.Attributes -band [IO.FileAttributes]::ReparsePoint)) { throw 'Unexpected update entry.' }
        $target = Join-Path $root $item.Name
        if ((Test-Path -LiteralPath $target) -and ((Get-Item -LiteralPath $target -Force).Attributes -band [IO.FileAttributes]::ReparsePoint)) {
            throw 'Cannot replace a linked program entry.'
        }
    }
    if (!$files.Count) { throw 'Update payload is empty.' }
    return $files
}

function Install-Entries {
    # A managed top-level entry may have disappeared entirely in the new release.
    foreach ($name in $entries) {
        if (!$name -or $name -ne [IO.Path]::GetFileName($name) -or $name -in '.', '..') { throw 'Invalid program entry.' }
        if ($files.Name -ccontains $name) { continue }
        $target = Join-Path $root $name
        if (Test-Path -LiteralPath $target) {
            if ((Get-Item -LiteralPath $target -Force).Attributes -band [IO.FileAttributes]::ReparsePoint) { throw 'Cannot replace a linked program entry.' }
            Move-Entry $target (Join-Path $backup $name)
            $old.Add($name)
        }
    }
    foreach ($item in $files) {
        $target = Join-Path $root $item.Name
        if (Test-Path -LiteralPath $target) {
            Move-Entry $target (Join-Path $backup $item.Name)
            $old.Add($item.Name)
        }
        Move-Entry $item.FullName $target
        $new.Add($item.Name)
    }
}

function Restore-Entries {
    # Restore independent entries even if one of the rollback moves fails.
    $failures = [Collections.Generic.List[string]]::new()
    foreach ($name in $new) {
        try { Move-Entry (Join-Path $root $name) (Join-Path $payload $name) }
        catch { $failures.Add($_.Exception.Message) }
    }
    foreach ($name in $old) {
        try { Move-Entry (Join-Path $backup $name) (Join-Path $root $name) }
        catch { $failures.Add($_.Exception.Message) }
    }
    if ($failures.Count) {
        throw ("未能完全恢复旧版。请保留备份目录，暂时不要启动游戏。`n$backup`n" + ($failures -join "`n"))
    }
}

function Request-InstallRetry([string]$name) {
    Add-Type -AssemblyName System.Windows.Forms
    $message = "无法替换 $name，旧版已恢复。`n`n请关闭仍在运行的游戏和占用文件的程序，暂停此目录的同步，并确认安装目录可写。`n$root`n`n选择「重试」可继续安装，无需重新下载。选择「取消」将启动旧版。"
    return [Windows.Forms.MessageBox]::Show($message, 'MTGB 更新', 'RetryCancel', 'Warning') -eq 'Retry'
}

function Start-InstalledClient {
    Start-Process -FilePath $client -WorkingDirectory $root
}

function Invoke-ClientInstall {
    while ($true) {
        $old = [Collections.Generic.List[string]]::new()
        $new = [Collections.Generic.List[string]]::new()
        try {
            Install-Entries
            Start-InstalledClient
            return
        } catch {
            $failure = $_.Exception
            Restore-Entries
            $blocked = $failure.Data['BlockedEntry']
            if ($blocked -and (Request-InstallRetry $blocked)) {
                $restored = @(Get-InstallEntries)
                if (Compare-Object $files.Name $restored.Name -CaseSensitive) {
                    throw 'The update payload changed. Please download it again.'
                }
                $files = $restored
                continue
            }
            Start-InstalledClient
            $script:clean = $true
            if (!$blocked) { throw $failure }
            return
        }
    }
}

try {
    Set-Location -LiteralPath $root
    if (!(Test-Path -LiteralPath $client -PathType Leaf)) { throw 'Client executable is missing.' }
    # Keep the process handle across the handshake, even if Windows later recycles its PID.
    $player = [Diagnostics.Process]::GetProcessById([int]$env:MTGB_UPDATE_PID)
    $null = $player.Handle
    $lock = [IO.FileStream]::new((Join-Path $root '.mtgb-install.lock'), 'OpenOrCreate', 'ReadWrite', 'None', 4096, 'DeleteOnClose')
    $files = @(Get-InstallEntries)
    [IO.Directory]::CreateDirectory($backup) | Out-Null
    [IO.File]::WriteAllText($ready, '')
    $timer = [Diagnostics.Stopwatch]::StartNew()
    while (![IO.File]::Exists($commit)) {
        if (($player.HasExited -and ![IO.File]::Exists($commit)) -or ![IO.Directory]::Exists($stage) -or $timer.Elapsed.TotalSeconds -gt 40) { return }
        Start-Sleep -Milliseconds 100
    }
    if (!$player.WaitForExit(120000)) { throw 'The game is still running. Close it and retry the update.' }
    Invoke-ClientInstall
    $clean = $true
} catch {
    $reason = $_.Exception.Message
    if ([IO.File]::Exists($commit)) {
        Add-Type -AssemblyName System.Windows.Forms
        [Windows.Forms.MessageBox]::Show($reason, 'MTGB - Update failed') | Out-Null
    }
    exit 1
} finally {
    if ($null -ne $lock) { $lock.Dispose() }
    if ($clean -and ([IO.Directory]::GetParent($stage).FullName -eq $root) -and ([IO.Path]::GetFileName($stage) -cmatch '^\.mtgb-update-[0-9a-f]{32}$')) {
        Remove-Item -LiteralPath $stage -Recurse -Force -ErrorAction SilentlyContinue
    }
}
