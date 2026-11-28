# Yuyix3D: makes ahead, with `victory warm`, every pipeline the runs wrote down (VICTORY_PIPELINE_BOOK=1, set by
# play-foxhound.ps1), so the NVIDIA driver's shader cache has them before the game asks: no black areas or
# stutter while pipelines are made in play. Once per build of the translator and per driver update.
#
#   .\scripts\warm-yuyix3d.ps1 -Exe 'D:\MyDump\game_scarlett_master.exe'
#   .\scripts\warm-yuyix3d.ps1 -Exe ... -Used     only the pipelines earlier runs drew with (much faster)
#   .\scripts\warm-yuyix3d.ps1 -Exe ... -Again    those made before too (after the driver's cache dropped some)
#
# It takes the switches of the last run's log (%LOCALAPPDATA%\victory\logs), so the translation is the same, and
# the SAME victory.exe as play-yuyix3d.ps1 (target\<Build>\victory.exe): the driver keeps pipelines per program
# path. Play once with play-yuyix3d.ps1 first. Set the NVIDIA shader cache size to Unlimited (NVIDIA App >
# Graphics > Global settings > Shader cache), or the driver drops what this makes. Stops and resumes where it was.
param(
    [Parameter(Mandatory = $true)][string]$Exe,
    [ValidateSet('diag', 'release')][string]$Build = 'release',
    [int]$Jobs = 0,
    [switch]$Used,
    [switch]$Again
)
$repo = Split-Path $PSScriptRoot -Parent
$victory = Join-Path $repo "target\$Build\victory.exe"
if (-not (Test-Path $victory)) { Write-Host "No ${victory}: play once with play-yuyix3d.ps1 (it builds it)."; exit 1 }
$log = Get-ChildItem "$env:LOCALAPPDATA\victory\logs\*.log" -ErrorAction SilentlyContinue | Sort-Object LastWriteTime -Descending |
    Where-Object { (Get-Content -LiteralPath $_.FullName -TotalCount 1) -match 'switches: ' } | Select-Object -First 1
if (-not $log) { Write-Host 'No run log with a switches line in %LOCALAPPDATA%\victory\logs: play once first.'; exit 1 }
$head = Get-Content -LiteralPath $log.FullName -TotalCount 1
$null = $head -match 'switches: (.*)$'
Get-ChildItem Env:VICTORY_* -ErrorAction SilentlyContinue | ForEach-Object { Remove-Item "Env:$($_.Name)" }
foreach ($pair in ($Matches[1] -split ' ')) {
    if ($pair -match '^(VICTORY_[A-Z0-9_]+)=(.*)$' -and $Matches[1] -notlike 'VICTORY_MENU_*' -and $Matches[1] -notin 'VICTORY_KEYS', 'VICTORY_PROFILE', 'VICTORY_STACKS') {
        Set-Item "Env:$($Matches[1])" $Matches[2]
    }
}
$env:VICTORY_GAME_DIR = Split-Path -Parent (Resolve-Path $Exe)
$warm = @('warm'); if ($Used) { $warm += '--used' }; if ($Again) { $warm += '--again' }; if ($Jobs -gt 0) { $warm += @('--jobs', "$Jobs") }
Write-Host "victory warm with the switches of $($log.Name) ..."
Push-Location $repo
try { & $victory @warm } finally { Pop-Location }
