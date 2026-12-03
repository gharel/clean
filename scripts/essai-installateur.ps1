# Essai réel de l'installateur (spec 004), sur la machine jetable de l'intégration continue SEULEMENT :
# il installe Clean, le lance, le désinstalle deux fois (données gardées, puis données supprimées).
# Ne pas lancer sur un vrai PC : il efface %LOCALAPPDATA%\Clean à la fin.
param([Parameter(Mandatory)] [string] $Installateur)

$ErrorActionPreference = 'Stop'
if (-not $env:GITHUB_ACTIONS) { throw "Réservé à l'intégration continue (GITHUB_ACTIONS absent)." }

$dossier = Join-Path $env:LOCALAPPDATA 'Clean'
$webview = Join-Path $env:LOCALAPPDATA 'io.github.gharel.clean'
$raccourci = Join-Path $env:APPDATA 'Microsoft\Windows\Start Menu\Programs\Clean.lnk'

function Attendre([scriptblock] $Condition, [string] $Quoi) {
  for ($i = 0; $i -lt 120; $i++) {
    if (& $Condition) { return }
    Start-Sleep -Seconds 1
  }
  throw "Délai dépassé : $Quoi"
}

function Installer {
  Start-Process -FilePath $Installateur -ArgumentList '/S' -Wait
  Attendre { Get-ChildItem $dossier -Filter '*.exe' -ErrorAction SilentlyContinue | Where-Object Name -ne 'uninstall.exe' } "installation"
}

function Desinstaller([string[]] $Options) {
  Start-Process -FilePath (Join-Path $dossier 'uninstall.exe') -ArgumentList (@('/S') + $Options) -Wait
  Attendre {
    -not (Get-Process -Name 'Un_A', 'Au_' -ErrorAction SilentlyContinue) -and
    -not (Test-Path (Join-Path $dossier 'uninstall.exe'))
  } "désinstallation"
}

Write-Host "1. Installation pour l'utilisateur, sans droits"
Installer
$appli = Get-ChildItem $dossier -Filter '*.exe' | Where-Object Name -ne 'uninstall.exe' | Select-Object -First 1
Write-Host "   installé : $($appli.FullName)"
if (-not (Test-Path $raccourci)) { throw "Raccourci du menu Démarrer absent : $raccourci" }
$cle = Get-ChildItem 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall' |
  Where-Object { (Get-ItemProperty $_.PSPath).DisplayName -eq 'Clean' }
if (-not $cle) { throw "Désinstallation absente de HKCU." }
$machine = Get-ChildItem 'HKLM:\Software\Microsoft\Windows\CurrentVersion\Uninstall' -ErrorAction SilentlyContinue |
  Where-Object { (Get-ItemProperty $_.PSPath -ErrorAction SilentlyContinue).DisplayName -eq 'Clean' }
if ($machine) { throw "Installé pour toute la machine (HKLM) : interdit." }
$version = (Get-Item $appli.FullName).VersionInfo.ProductVersion
Write-Host "   version du fichier : $version"
if ($env:VERSION -and -not $version.StartsWith($env:VERSION)) { throw "Version du fichier $version au lieu de $env:VERSION." }

Write-Host "2. Lancement réel"
$processus = Start-Process -FilePath $appli.FullName -PassThru
Start-Sleep -Seconds 10
if ($processus.HasExited) { throw "Clean s'est arrêté au lancement (code $($processus.ExitCode))." }
Stop-Process -Id $processus.Id
# Les processus de WebView2 de la fenêtre se ferment peu après : les attendre (machine jetable).
Start-Sleep -Seconds 3
Get-Process -Name 'msedgewebview2' -ErrorAction SilentlyContinue | Stop-Process -Force
Start-Sleep -Seconds 2

Write-Host "2 bis. Rappel (spec 009) : vérification sous le seuil, puis tâche planifiée de l'utilisateur"
$tache = 'Clean - rappel disque plein'
$verif = Start-Process -FilePath $appli.FullName -ArgumentList '--verifier', '--seuil', '100' -PassThru -Wait
if ($verif.ExitCode -ne 0) { throw "La vérification du rappel a rendu $($verif.ExitCode)." }
& schtasks.exe /Create /F /SC DAILY /ST 12:00 /TN $tache /TR "`"$($appli.FullName)`" --verifier" | Out-Null
& schtasks.exe /Query /TN $tache | Out-Null
if ($LASTEXITCODE -ne 0) { throw "Tâche du rappel non créée." }

Write-Host "3. Désinstallation : les données de Clean restent"
Set-Content -Path (Join-Path $dossier 'journal.jsonl') -Value '{"essai":true}'
Desinstaller @()
if (Test-Path $appli.FullName) { throw "L'application est restée après la désinstallation." }
if (-not (Test-Path (Join-Path $dossier 'journal.jsonl'))) { throw "Le journal a disparu alors que la case n'était pas cochée." }
if (Test-Path $raccourci) { throw "Le raccourci est resté." }
if (Test-Path $webview) { throw "Le cache WebView2 est resté : $webview" }
& schtasks.exe /Query /TN $tache 2>$null | Out-Null
if ($LASTEXITCODE -eq 0) { throw "La tâche du rappel est restée après la désinstallation." }
$global:LASTEXITCODE = 0

Write-Host "4. Désinstallation avec « supprimer les données » : rien ne reste"
Installer
Desinstaller @('/DELETEAPPDATA')
if (Test-Path $dossier) { throw "Il reste $dossier après la désinstallation complète." }
if (Test-Path $webview) { throw "Le cache WebView2 est resté : $webview" }

Write-Host "Installateur : tout est en ordre."
