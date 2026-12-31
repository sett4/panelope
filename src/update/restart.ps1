$ErrorActionPreference = 'Stop'
$stage = $env:PANELOPE_STAGE
$root = [IO.Path]::GetDirectoryName($stage)
$new = [IO.Path]::Combine($stage, 'new')
$exe = [IO.Path]::Combine($root, 'panelope.exe')
$process = Get-Process -Id $env:PANELOPE_PID -ErrorAction SilentlyContinue
if ($process) { $process.WaitForExit() }

$changes = [Collections.Stack]::new()
try {
    $lockPath = [IO.Path]::Combine($root, '.panelope-update.lock')
    $lock = [IO.FileStream]::new(
        $lockPath, [IO.FileMode]::CreateNew, [IO.FileAccess]::Write,
        [IO.FileShare]::None, 4096, [IO.FileOptions]::DeleteOnClose
    )
    if ($env:PANELOPE_TIMESTAMP -and [IO.File]::GetLastWriteTimeUtc($exe).ToFileTimeUtc() -ne [long]$env:PANELOPE_TIMESTAMP) {
        throw 'Panelope has changed. Please check for updates again.'
    }
    foreach ($source in [IO.Directory]::GetFiles($new, '*', 'AllDirectories')) {
        $relative = $source.Substring($new.Length + 1)
        $target = [IO.Path]::Combine($root, $relative)
        $backup = [IO.Path]::Combine($stage, 'old', $relative)
        [void][IO.Directory]::CreateDirectory([IO.Path]::GetDirectoryName($target))
        if ([IO.File]::Exists($target)) {
            [void][IO.Directory]::CreateDirectory([IO.Path]::GetDirectoryName($backup))
            [IO.File]::Replace($source, $target, $backup)
        } else {
            [IO.File]::Move($source, $target)
        }
        $changes.Push(@{ Target = $target; Backup = $backup; Source = $source })
    }
    [void][Diagnostics.Process]::Start($exe)
} catch {
    $failure = $_
    while ($changes.Count) {
        $change = $changes.Pop()
        if ([IO.File]::Exists($change.Backup)) {
            [IO.File]::Replace($change.Backup, $change.Target, $change.Source)
        } else {
            [IO.File]::Delete($change.Target)
        }
    }
    [void][Diagnostics.Process]::Start($exe)
    if ($env:PANELOPE_TIMESTAMP) {
        [void](New-Object -ComObject WScript.Shell).Popup([string]$failure, 0, 'Panelope update failed', 16)
    }
    [Console]::Error.WriteLine($failure)
    exit 1
} finally {
    if ($lock) { $lock.Dispose() }
}
[IO.Directory]::Delete($stage, $true)
