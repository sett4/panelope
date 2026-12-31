param([Parameter(Mandatory)][System.IO.FileInfo]$Zip)

$ErrorActionPreference = 'Stop'
if ($Zip.BaseName -notmatch '^Panelope-(\d+\.\d+\.\d+)-windows-x64$') {
    throw "Expected a stable Windows x64 ZIP: $Zip"
}
$version = $Matches[1]
$output = Join-Path $Zip.DirectoryName "$($Zip.BaseName).msix"
$work = New-TemporaryFile
Remove-Item -LiteralPath $work.FullName
try {
    Expand-Archive -LiteralPath $Zip.FullName -DestinationPath $work.FullName
    $app = Join-Path $work.FullName $Zip.BaseName
    $manifest = Join-Path $app 'AppxManifest.xml'
    [xml]$xml = Get-Content -Raw -LiteralPath "$PSScriptRoot/../packaging/AppxManifest.xml"
    $xml.Package.Identity.Version = "$version.0"
    $xml.Save($manifest)

    Add-Type -AssemblyName System.Drawing
    $assets = New-Item -ItemType Directory -Path (Join-Path $app 'Assets')
    $icon = [Drawing.Image]::FromFile((Resolve-Path "$PSScriptRoot/../packaging/io.github.sett4.panelope.png").Path)
    try {
        foreach ($logo in @{StoreLogo=50; SmallLogo=44; MediumLogo=150}.GetEnumerator()) {
            $bitmap = [Drawing.Bitmap]::new($icon, $logo.Value, $logo.Value)
            try {
                $bitmap.Save((Join-Path $assets.FullName "$($logo.Key).png"), [Drawing.Imaging.ImageFormat]::Png)
            } finally {
                $bitmap.Dispose()
            }
        }
    } finally {
        $icon.Dispose()
    }

    $sdk = Join-Path ${env:ProgramFiles(x86)} 'Windows Kits/10/bin'
    $makeappx = Get-ChildItem "$sdk/10.*/x64/makeappx.exe" |
        Sort-Object { [version]$_.Directory.Parent.Name } -Descending |
        Select-Object -First 1
    if (!$makeappx) { throw 'Install the Windows SDK with MakeAppx.exe' }
    & $makeappx.FullName pack /d $app /p $output /o
    if ($LASTEXITCODE) { throw 'MSIX packaging failed' }

    $unpacked = Join-Path $work.FullName 'unpacked'
    & $makeappx.FullName unpack /p $output /d $unpacked
    if ($LASTEXITCODE) { throw 'MSIX unpacking failed' }
    foreach ($file in Get-ChildItem -LiteralPath $app -Recurse -File) {
        $relative = [IO.Path]::GetRelativePath($app, $file.FullName)
        $copy = Join-Path $unpacked $relative
        if ((Get-FileHash -LiteralPath $file.FullName).Hash -ne (Get-FileHash -LiteralPath $copy).Hash) {
            throw "MSIX file mismatch: $relative"
        }
    }
} finally {
    Remove-Item -LiteralPath $work.FullName -Recurse -Force -ErrorAction SilentlyContinue
}
