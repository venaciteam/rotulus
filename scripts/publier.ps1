# Fabrique Rotulus sur ce PC et envoie la version sur GitHub (installateur Velopack et paquets
# de mise à jour).
#
# Deux machines : le PC d'abord (ce script, qui crée la version en brouillon), le Mac ensuite (scripts/publier.sh, qui
# ajoute ses fichiers et publie). Les copies installées et les liens de téléchargement ne voient ainsi que des
# versions complètes.
#
# Le code et les versions sont sur le même dépôt public (origin) : Rotulus y cherche ses mises à jour
# (src/maj.rs). Ne pas changer cette adresse, les copies déjà installées ne connaissent qu'elle.
#
#   .\scripts\publier.ps1             fabrique origin/main et envoie la version de Cargo.toml, en brouillon
#   .\scripts\publier.ps1 -Essai      fabrique tout et copie les fichiers, sans rien envoyer
#   .\scripts\publier.ps1 -SansTests  saute les tests (déconseillé pour une publication)
#
# Avant : commit de version sur main (Cargo.toml + Cargo.lock, notes\vX.Y.Z.md), push. Le script
# pose ensuite l'étiquette vX.Y.Z sur origin/main et envoie le brouillon.
#
# Prérequis : Rust, Visual Studio Build Tools (C++), CUDA Toolkit 12.9, CMake, .NET 8 (pour vpk), gh.
# La fabrication se fait dans une copie propre, hors du dépôt : $env:ROTULUS_BUILD_DIR s'il existe, sinon
# $env:VENACITY_BUILD\rotulus (dossier commun aux fabrications de toutes les applis, réglé sur chaque machine),
# sinon %LOCALAPPDATA%\venacity-build\rotulus. target y reste d'une version à l'autre (~6 Go).
# Fichiers produits : sorties\rotulus-<version>\, à côté de la copie propre.
param([switch]$Essai, [switch]$SansTests)

$ErrorActionPreference = "Stop"
[Console]::OutputEncoding = [Text.UTF8Encoding]::new()
$env:PATH = "$env:USERPROFILE\.cargo\bin;$env:USERPROFILE\.dotnet\tools;$env:PATH"
$vpkVersion = '1.2.161'   # même version que la bibliothèque velopack de l'application (Cargo.lock)
$packId = 'RotulusApp'    # dossier d'installation %LOCALAPPDATA%\RotulusApp (%LOCALAPPDATA%\Rotulus garde les téléchargements)
function Etape($t) { Write-Host "`n[*] $t" -ForegroundColor Cyan }
function Alerte($t) { Write-Host "    !! $t" -ForegroundColor Yellow }
function Arreter($t) { Write-Host "`n[!] $t" -ForegroundColor Red; exit 1 }
function Verifier($quoi) { if ($LASTEXITCODE -ne 0) { Arreter "$quoi a échoué (code $LASTEXITCODE)" } }

$Depot = Split-Path -Parent $PSScriptRoot
# VENACITY_BUILD est aussi lue dans les réglages de l'utilisateur : un programme ouvert avant qu'elle soit
# posée ne l'a pas dans son environnement.
$Racine = if ($env:VENACITY_BUILD) { $env:VENACITY_BUILD } else { [Environment]::GetEnvironmentVariable("VENACITY_BUILD", "User") }
if (-not $Racine) { $Racine = Join-Path $env:LOCALAPPDATA "venacity-build" }
$Cible = if ($env:ROTULUS_BUILD_DIR) { $env:ROTULUS_BUILD_DIR } else { Join-Path $Racine "rotulus" }

Etape "Outils"
foreach ($c in "git", "gh", "cargo", "dotnet") {
    if (-not (Get-Command $c -ErrorAction SilentlyContinue)) { Arreter "$c introuvable (prérequis : Rust, Build Tools C++, CUDA 12.9, CMake, .NET 8, gh)." }
}
$cuda = if ($env:CUDA_PATH) { $env:CUDA_PATH } else { "C:\Program Files\NVIDIA GPU Computing Toolkit\CUDA\v12.9" }
if (-not (Test-Path "$cuda\bin\cudart64_12.dll")) { Arreter "CUDA Toolkit 12.9 introuvable ($cuda)." }
$Nom = (git -C $Depot remote get-url origin) -replace '^.*github\.com[:/]', '' -replace '\.git$', ''
if (-not $Essai) {
    gh auth status *> $null; if ($LASTEXITCODE -ne 0) { Arreter "gh n'est pas connecté : gh auth login" }
    $vis = gh repo view $Nom --json visibility --jq .visibility 2>$null
    if ($vis -ne 'PUBLIC') { Arreter "le dépôt $Nom est introuvable ou n'est pas public : Rotulus ne pourrait pas y lire ses mises à jour." }
}
# Place libre sur le disque de la copie propre (pas de contrôle pour un dossier réseau).
$disque = $null
try { $disque = [IO.DriveInfo]::new([IO.Path]::GetPathRoot([IO.Path]::GetFullPath($Cible))) } catch { }
if ($disque -and $disque.IsReady -and -not (Test-Path (Join-Path $Cible "target")) -and $disque.AvailableFreeSpace -lt 10GB) {
    Arreter ("{0:N1} Go libres sur {1} ; la première fabrication en prend environ 6. Libérer de la place ou choisir un autre dossier (VENACITY_BUILD ou ROTULUS_BUILD_DIR)." -f ($disque.AvailableFreeSpace / 1GB), $disque.Name)
}

Etape "État du dépôt ($Depot)"
git -C $Depot fetch -q origin --tags; Verifier "git fetch"
$Commit = git -C $Depot rev-parse origin/main
$Probleme = @()
if (git -C $Depot status --porcelain) { $Probleme += "modifications non commitées dans le dépôt local" }
if (git -C $Depot rev-parse -q --verify "refs/heads/main") {
    $avance = git -C $Depot rev-list --count "origin/main..main"
    if ([int]$avance -gt 0) { $Probleme += "main a $avance commit(s) non poussé(s)" }
}
if ($Probleme) {
    $texte = $Probleme -join " ; "
    if ($Essai) { Alerte "$texte (ignoré en essai : la fabrication part de origin/main)" }
    else { Arreter "$texte. Pousser d'abord : la version publiée est origin/main." }
}
Write-Host "    commit fabriqué : $(git -C $Depot log -1 --format='%h %s' $Commit)"

Etape "Copie propre dans $Cible"
if (-not (Test-Path (Join-Path $Cible ".git"))) {
    New-Item -ItemType Directory -Force (Split-Path $Cible) | Out-Null
    gh repo clone $Nom $Cible -- --quiet -c core.autocrlf=false; Verifier "gh repo clone"
}
git -C $Cible config core.autocrlf false
git -C $Cible fetch -q origin --tags; Verifier "git fetch (copie)"
git -C $Cible checkout -q --force --detach $Commit; Verifier "git checkout"
git -C $Cible clean -q -ffdx -e target; Verifier "git clean"
Set-Location $Cible

Etape "Version"
$Version = ((cargo metadata --no-deps --format-version 1 | ConvertFrom-Json).packages | Where-Object name -eq 'rotulus').version
$Etiquette = "v$Version"
$core, $suffix = $Version.Split('+')[0].Split('-', 2)
$Beta = [bool]$suffix
$Titre = "Rotulus $core"
if ($suffix -match '^beta\.(\d+)$') { $Titre += " bêta $($Matches[1])" } elseif ($Beta) { $Titre += " $suffix" }
$Notes = "notes\$Etiquette.md"
Write-Host "    $Etiquette, page « $Titre », bêta : $Beta, notes : $(Test-Path $Notes)"
if (-not $Essai) {
    if (-not (Test-Path $Notes)) { Arreter "notes de version manquantes : $Notes" }
    git rev-parse -q --verify "refs/tags/$Etiquette" *> $null
    if ($LASTEXITCODE -eq 0 -and (git rev-parse "$Etiquette^{commit}") -ne $Commit) { Arreter "l'étiquette $Etiquette existe déjà sur un autre commit" }
}

if (-not $SansTests) {
    Etape "Tests"
    & (Join-Path $Cible "build-cuda.cmd") tests; Verifier "tests"
}

Etape "Compilation (build-cuda.cmd, noyaux pour les cartes RTX 30 et plus récentes)"
$env:CUDA_COMPUTE_CAP = '80'
& (Join-Path $Cible "build-cuda.cmd") --locked; Verifier "compilation"
$ptx = Get-ChildItem target\release\build\candle-kernels-*\out\*.ptx | Sort-Object LastWriteTime -Descending | Select-Object -First 1
if (-not (Select-String -Path $ptx.FullName -Pattern '^\.target sm_80' -Quiet)) {
    Arreter "noyaux de calcul compilés pour une autre génération que 8.0 : cargo clean -p candle-kernels --release dans $Cible, puis relancer"
}

Etape "Installateur Velopack"
$installe = dotnet tool list -g | Select-String -Pattern "^vpk\s+$([regex]::Escape($vpkVersion))\b"
if (-not $installe) { dotnet tool update -g vpk --version $vpkVersion; Verifier "installation de vpk" }
$dist = 'dist\Rotulus'
if (Test-Path dist) { Remove-Item -Recurse -Force dist }
New-Item -ItemType Directory -Force $dist | Out-Null
Copy-Item target\release\rotulus.exe, target\release\cudart64_12.dll, EXCEPTION.md $dist
Copy-Item LICENSE "$dist\LICENSE.txt"
$releases = 'target\releases'
if (Test-Path $releases) { Remove-Item -Recurse -Force $releases }
$pre = @(); if ($Beta) { $pre += '--pre' }
if (-not $Essai) {
    # Paquets de mise à jour partielle : télécharger la version précédente (la première n'en a pas).
    $precedente = @(gh release list --repo $Nom --exclude-drafts --limit 1 --json tagName | ConvertFrom-Json)
    Verifier "lecture des publications précédentes"
    if ($precedente.Count -gt 0) {
        vpk download github --repoUrl "https://github.com/$Nom" --token (gh auth token) --outputDir $releases @pre
        Verifier "téléchargement de la version précédente"
    }
}
$releaseNotes = @(); if (Test-Path $Notes) { $releaseNotes += '--releaseNotes', $Notes }
vpk pack --packId $packId --packVersion $Version --packDir $dist `
    --mainExe rotulus.exe --packTitle Rotulus --packAuthors Rotulus --icon assets\logo\rotulus.ico `
    --runtime win10.0.19041-x64 @releaseNotes --outputDir $releases
Verifier "vpk pack"

$Sortie = Join-Path (Split-Path $Cible) "sorties\rotulus-$Version"
if (Test-Path $Sortie) { Remove-Item -Recurse -Force $Sortie }
New-Item -ItemType Directory -Force $Sortie | Out-Null
Copy-Item "$releases\$packId-win-Setup.exe" "$Sortie\Rotulus-Setup.exe"
Get-ChildItem $Sortie | ForEach-Object { Write-Host ("    {0}  {1:N1} Mo" -f $_.Name, ($_.Length / 1MB)) }

if ($Essai) { Write-Host "`nEssai terminé, rien n'est envoyé : $Sortie" -ForegroundColor Green; exit 0 }

Etape "Brouillon $Etiquette sur $Nom"
git rev-parse -q --verify "refs/tags/$Etiquette" *> $null
if ($LASTEXITCODE -ne 0) { git tag $Etiquette $Commit; Verifier "git tag" }
git push origin "refs/tags/$Etiquette"; Verifier "git push de l'étiquette"
# Sans --publish : la version reste en brouillon jusqu'à l'envoi des fichiers du Mac.
vpk upload github --repoUrl "https://github.com/$Nom" --token (gh auth token) `
    --outputDir $releases --tag $Etiquette --releaseName $Titre @pre
Verifier "vpk upload"
# Installateur sous le nom du README. La mise à jour automatique n'utilise que les paquets (.nupkg)
# et releases.win.json, qui gardent leur nom.
gh release upload $Etiquette "$Sortie\Rotulus-Setup.exe" --repo $Nom --clobber
Verifier "envoi de Rotulus-Setup.exe"
$assets = (gh release view $Etiquette --repo $Nom --json assets | ConvertFrom-Json).assets.name
foreach ($f in "$packId-win-Setup.exe", "$packId-win-Portable.zip") {
    if ($assets -contains $f) { gh release delete-asset $Etiquette $f --repo $Nom --yes; Verifier "suppression de $f" }
}
Write-Host "`nBrouillon prêt. Reste à lancer scripts/publier.sh sur le Mac, sur le même commit : il publie." -ForegroundColor Green
