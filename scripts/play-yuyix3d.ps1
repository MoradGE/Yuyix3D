# Yuyix3D: starts your own copy of the title with the settings this fork was tuned with (Series S profile,
# DLSS Quality, no frame generation made ready), on top of scripts\play-foxhound.ps1.
#
#   .\scripts\play-yuyix3d.ps1 -Exe 'D:\MyDump\game_scarlett_master.exe'
#   .\scripts\play-yuyix3d.ps1 -Exe ... -Dlss balanced          another DLSS mode (off, dlaa, quality, balanced, performance)
#   .\scripts\play-yuyix3d.ps1 -Exe ... -FrameGen               frame generation from the start (RTX 40/50: DLSS FG)
#   .\scripts\play-yuyix3d.ps1 -Exe ... -SeriesX                the Series X profile instead of Series S
#   .\scripts\play-yuyix3d.ps1 -Exe ... -More @{VICTORY_SHOW_AFTER='1'}   add or override switches
#
# The switches it adds (each is described where the code reads it):
#   VICTORY_SHOW_AFTER=0             a slot shows its new texture at once instead of a 1x1 gray stand-in (alpha
#                                    0.5) while it uploads: with 1, faces vanished for 1-3 frames (only eyes and
#                                    mouth left), 124,000 times in an 8-minute run
#   VICTORY_SMALL_HOST=1             spare upload memory kept at 128 MB (from Project Neptune VI)
#   VICTORY_XMEM_SECTION_KB=20000-21000   the upscaler's 21 MB block as a view of its own section (from Neptune)
#   VICTORY_TRIM_BELOW_MB=8192       the working set given back a piece at a time while less than 8 GB of RAM is
#                                    free (from advantyx/VIctyx)
# The F1 menu's choices (victory-settings.txt) still apply over all of this.
param(
    [Parameter(Mandatory = $true)][string]$Exe,
    [ValidateSet('off', 'dlaa', 'quality', 'balanced', 'performance')][string]$Dlss = 'quality',
    [ValidateSet('diag', 'release')][string]$Build = 'release',
    [switch]$SeriesX,
    [switch]$FrameGen,
    [hashtable]$More = @{}
)
$switches = [ordered]@{
    VICTORY_SHOW_AFTER       = '0'
    VICTORY_SMALL_HOST       = '1'
    VICTORY_XMEM_SECTION_KB  = '20000-21000'
    VICTORY_TRIM_BELOW_MB    = '8192'
}
foreach ($k in $More.Keys) { $switches[$k] = $More[$k] }
$play = @{ Exe = $Exe; Dlss = $Dlss; Build = $Build; More = [hashtable]$switches }
if (-not $SeriesX) { $play.SeriesS = $true }
if ($FrameGen) { $play.FrameGen = $true } else { $play.NoFrameGenReady = $true }
& (Join-Path $PSScriptRoot 'play-foxhound.ps1') @play
