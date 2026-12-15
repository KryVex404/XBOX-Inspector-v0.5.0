# XBOX-Inspector: the NVIDIA driver check (embedded in Inspector.exe, run by `engine::core_driver`).
# DLSS 5 (DLSS-NR) needs a recent driver. On an NVIDIA card whose driver is older than
# $Min, the player is asked (Yes/No); on Yes the official driver for their card is looked up
# on NVIDIA's own driver service, downloaded from download.nvidia.com, its signature checked
# (NVIDIA Corporation) and its installer started with Windows' administrator prompt, which
# the player confirms or not. Nothing else is changed. Exit 0 always.
param([string]$Min = '621.47', [string]$Dir)
$ErrorActionPreference = 'Stop'
try {
    $gpu = Get-CimInstance Win32_VideoController | Where-Object { $_.Name -like '*NVIDIA*' } | Select-Object -First 1
    if (-not $gpu) { exit 0 }
    $os = [Environment]::OSVersion.Version
    if ($os.Major -lt 10 -or -not [Environment]::Is64BitOperatingSystem) { Write-Output "driver: this Windows is not one NVIDIA's current drivers support; skipped"; exit 0 }
    $digits = ($gpu.DriverVersion -replace '\.', '')
    $have = [double]('{0}.{1}' -f $digits.Substring($digits.Length - 5, 3), $digits.Substring($digits.Length - 2))
    if ($have -ge [double]$Min) { Write-Output "driver: NVIDIA $have (DLSS 5 ready)"; exit 0 }
    $name = $gpu.Name.Trim()
    # The card's product and series ids on NVIDIA's lookup service.
    $xml = [xml](Invoke-WebRequest -UseBasicParsing 'https://www.nvidia.com/Download/API/lookupValueSearch.aspx?TypeID=3').Content
    $hit = $xml.LookupValueSearch.LookupValues.LookupValue | Where-Object { $_.Name -eq $name } | Select-Object -First 1
    if (-not $hit) { Write-Output "driver: $name not found on NVIDIA's driver service; skipped"; exit 0 }
    $q = "https://gfwsl.geforce.com/services_toolkit/services/com/nvidia/services/AjaxDriverService.php?func=DriverManualLookup&psid=$($hit.ParentID)&pfid=$($hit.Value)&osID=57&languageCode=1033&isWHQL=1&dch=1&sort1=0&numberOfResults=1"
    $info = (Invoke-WebRequest -UseBasicParsing $q).Content | ConvertFrom-Json
    $d = $info.IDS[0].downloadInfo
    if (-not $d -or [double]$d.Version -le $have) { Write-Output "driver: no newer NVIDIA driver than $have offered; skipped"; exit 0 }
    $url = [string]$d.DownloadURL
    if ($url -notmatch '^https://(us|international)\.download\.nvidia\.com/') { Write-Output "driver: unexpected download host; skipped"; exit 0 }
    Add-Type -AssemblyName System.Windows.Forms
    $text = "XBOX-Inspector: DLSS 5 needs a newer NVIDIA driver.`n`nYour driver: $have`nOfficial NVIDIA driver for $name : $($d.Version) ($($d.DownloadURLFileSize))`n`nDownload it from nvidia.com and install it now? Windows will ask you to confirm the install."
    $answer = [System.Windows.Forms.MessageBox]::Show($text, 'XBOX-Inspector v0.5.0', 'YesNo', 'Question')
    if ($answer -ne 'Yes') { Write-Output "driver: the player said no; asked again next start"; exit 0 }
    New-Item -ItemType Directory -Force $Dir | Out-Null
    $file = Join-Path $Dir ([IO.Path]::GetFileName($url))
    Write-Output "driver: downloading $($d.Version) ($($d.DownloadURLFileSize)) from NVIDIA..."
    $ProgressPreference = 'SilentlyContinue'
    Invoke-WebRequest -UseBasicParsing $url -OutFile $file
    $sig = Get-AuthenticodeSignature $file
    if ($sig.Status -ne 'Valid' -or $sig.SignerCertificate.Subject -notmatch 'O=NVIDIA Corporation') { Write-Output "driver: the download is not signed by NVIDIA; not run"; exit 0 }
    Write-Output "driver: installing $($d.Version) (confirm Windows' prompt; the screen may flicker)"
    Start-Process -FilePath $file -ArgumentList '-s', '-noreboot' -Verb RunAs -Wait
    Write-Output "driver: installer finished"
} catch {
    Write-Output "driver: check skipped ($($_.Exception.Message))"
}
exit 0
