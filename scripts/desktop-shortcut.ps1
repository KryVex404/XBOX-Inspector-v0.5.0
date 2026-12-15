# Puts a shortcut to Inspector.exe on the desktop, named after the game and
# with the game's own logo as its icon (from the game folder's xbs_logo_480.png),
# so the game starts from the desktop like an installed program. Run by
# Inspector.exe once; a shortcut the player renamed or removed is left alone.
param(
    [Parameter(Mandatory = $true)][string]$Game,   # the game folder
    [Parameter(Mandatory = $true)][string]$IconDir # where the .ico is kept
)
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Drawing

$name = 'Grand Theft Auto VI'
$config = Join-Path $Game 'MicrosoftGame.Config'
if (Test-Path $config) {
    $m = Select-String -Path $config -Pattern 'DefaultDisplayName="([^"]+)"' | Select-Object -First 1
    if ($m) { $name = $m.Matches[0].Groups[1].Value }
}
$name = ($name -replace '[\\/:*?"<>|]', '').Trim()

# The icon: the logo at 256, 64, 48, 32 and 16 pixels, each a PNG inside the .ico.
New-Item -ItemType Directory -Force $IconDir | Out-Null
$ico = Join-Path $IconDir 'game.ico'
$logo = Join-Path $Game 'xbs_logo_480.png'
if (Test-Path $logo) {
    $src = [System.Drawing.Image]::FromFile($logo)
    $sizes = 256, 64, 48, 32, 16
    $pngs = foreach ($s in $sizes) {
        $bmp = New-Object System.Drawing.Bitmap $s, $s
        $g = [System.Drawing.Graphics]::FromImage($bmp)
        $g.InterpolationMode = 'HighQualityBicubic'
        $g.DrawImage($src, 0, 0, $s, $s)
        $ms = New-Object System.IO.MemoryStream
        $bmp.Save($ms, [System.Drawing.Imaging.ImageFormat]::Png)
        $g.Dispose(); $bmp.Dispose()
        , $ms.ToArray()
    }
    $src.Dispose()
    $out = New-Object System.IO.MemoryStream
    $w = New-Object System.IO.BinaryWriter $out
    $w.Write([uint16]0); $w.Write([uint16]1); $w.Write([uint16]$sizes.Count)
    $offset = 6 + 16 * $sizes.Count
    for ($i = 0; $i -lt $sizes.Count; $i++) {
        $s = $sizes[$i]; $len = $pngs[$i].Length
        $w.Write([byte]($(if ($s -ge 256) { 0 } else { $s })))
        $w.Write([byte]($(if ($s -ge 256) { 0 } else { $s })))
        $w.Write([byte]0); $w.Write([byte]0)
        $w.Write([uint16]1); $w.Write([uint16]32)
        $w.Write([uint32]$len); $w.Write([uint32]$offset)
        $offset += $len
    }
    foreach ($p in $pngs) { $w.Write($p) }
    $w.Flush()
    [System.IO.File]::WriteAllBytes($ico, $out.ToArray())
}

$desktop = [Environment]::GetFolderPath('Desktop')
$link = Join-Path $desktop "$name.lnk"
$shell = New-Object -ComObject WScript.Shell
$sc = $shell.CreateShortcut($link)
$sc.TargetPath = Join-Path $Game 'Inspector.exe'
$sc.WorkingDirectory = $Game
$sc.Description = "$name (XBOX-Inspector)"
if (Test-Path $ico) { $sc.IconLocation = "$ico,0" }
$sc.Save()
"shortcut: $link"
