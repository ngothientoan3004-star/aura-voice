# Installs or updates Aura Voice for the current Windows user, and starts it.
# Run it next to "Aura Voice.exe" (release package), or in the source folder after `cargo build --release`.
$ErrorActionPreference = 'Stop'
$new = 'Aura Voice.exe', 'target\release\aura-voice.exe' | ForEach-Object { Join-Path $PSScriptRoot $_ } |
    Where-Object { Test-Path $_ } | Select-Object -First 1
if (-not $new) { throw 'Aura Voice.exe is not next to this script.' }

$folder = Join-Path $env:LOCALAPPDATA 'Aura Voice'
$app = Join-Path $folder 'Aura Voice.exe'

# Asked to quit, the app hangs up properly. Speakers refuse control for a while after a connection was cut.
if ((Get-Process 'Aura Voice' -ErrorAction SilentlyContinue) -and (Test-Path $app)) {
    Start-Process $app '--quit'
    Wait-Process 'Aura Voice' -Timeout 8 -ErrorAction SilentlyContinue
}
Get-Process 'Aura Voice' -ErrorAction SilentlyContinue | Stop-Process -Force -PassThru | Wait-Process

New-Item -ItemType Directory -Force $folder | Out-Null
# Windows can hold on to the old file for a few seconds after the app has ended.
for ($try = 1; ; $try++) {
    try { Copy-Item $new $app -Force; break }
    catch { if ($try -ge 15) { throw }; Start-Sleep 1 }
}
$shell = New-Object -ComObject WScript.Shell
foreach ($place in 'Programs', 'Desktop') {
    $link = $shell.CreateShortcut((Join-Path ([Environment]::GetFolderPath($place)) 'Aura Voice.lnk'))
    $link.TargetPath = $app
    $link.WorkingDirectory = $folder
    $link.Save()
}
Start-Process explorer.exe "`"$app`""
Write-Host "Aura Voice is installed in $folder"
