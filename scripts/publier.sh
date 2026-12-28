#!/bin/bash
# Fabrique Rotulus pour Mac, l'ajoute à la version préparée par le PC, puis la publie.
#
#   scripts/publier.sh            fabrique origin/main, envoie et publie
#   scripts/publier.sh --essai    fabrique et contrôle les fichiers, sans rien envoyer
#
# Le PC passe d'abord (scripts/publier.ps1) : il crée la version en brouillon, avec Rotulus-Setup.exe et les paquets de
# mise à jour de Windows. Ce script ajoute Rotulus-macOS.dmg (téléchargement) et Rotulus-macOS.zip (mise à jour, voir
# src/maj_mac.rs), puis publie quand tout est là : les copies installées ne voient que des versions complètes.
#
# Prérequis : Rust, CMake, Xcode ou ses outils, gh. La fabrication se fait dans une copie propre, hors du dépôt :
# ROTULUS_BUILD_DIR, sinon ~/Library/Caches/venacity-build/rotulus.
set -euo pipefail

ATTENDUS="Rotulus-Setup.exe releases.win.json Rotulus-macOS.dmg Rotulus-macOS.zip"
ESSAI=0
case "${1:-}" in
  "") ;;
  --essai) ESSAI=1 ;;
  *) echo "Option inconnue : $1" >&2; exit 2 ;;
esac

export PATH="$HOME/.cargo/bin:$HOME/.local/bin:/opt/homebrew/bin:/usr/local/bin:$PATH"
etape() { printf '\n[*] %s\n' "$1"; }
stop() { printf '\n[!] %s\n' "$1" >&2; exit 1; }

DEPOT="$(cd "$(dirname "$0")/.." && pwd)"
BASE="${ROTULUS_BUILD_DIR:-$HOME/Library/Caches/venacity-build/rotulus}"
COPIE="$BASE/copie"
NOM="venaciteam/rotulus"

etape "État du dépôt ($DEPOT)"
for c in git gh cargo cmake; do command -v "$c" >/dev/null || stop "$c introuvable"; done
git -C "$DEPOT" fetch -q origin --tags
COMMIT="$(git -C "$DEPOT" rev-parse origin/main)"
if [ "$ESSAI" = 1 ]; then
  # En essai : la branche en cours, même pas encore envoyée.
  COMMIT="$(git -C "$DEPOT" rev-parse HEAD)"
  [ -z "$(git -C "$DEPOT" status --porcelain)" ] || echo "    !! modifications non commitées : elles ne sont pas dans cet essai"
else
  [ -z "$(git -C "$DEPOT" status --porcelain)" ] || stop "modifications non commitées dans le dépôt local"
  [ "$(git -C "$DEPOT" rev-parse main)" = "$COMMIT" ] || stop "main local différent de origin/main"
fi
echo "    commit fabriqué : $(git -C "$DEPOT" log -1 --format='%h %s' "$COMMIT")"

etape "Copie propre dans $COPIE"
[ -d "$COPIE/.git" ] || { mkdir -p "$BASE"; git clone -q --no-checkout "$DEPOT" "$COPIE"; }
git -C "$COPIE" fetch -q "$DEPOT" "$COMMIT"
git -C "$COPIE" checkout -q --force --detach "$COMMIT"
git -C "$COPIE" clean -q -ffdx

etape "Version"
VERSION="$(sed -n 's/^version *= *"\(.*\)"/\1/p' "$COPIE/Cargo.toml" | head -1)"
ETIQUETTE="v$VERSION"
NOTES="$COPIE/notes/$ETIQUETTE.md"
echo "    $ETIQUETTE"
if [ "$ESSAI" = 0 ]; then
  [ -f "$NOTES" ] || stop "notes de version manquantes : notes/$ETIQUETTE.md"
  [ "$(git -C "$DEPOT" rev-parse "$ETIQUETTE^{commit}" 2>/dev/null || true)" = "$COMMIT" ] \
    || stop "l'étiquette $ETIQUETTE manque ou vise un autre commit : lancer d'abord scripts\\publier.ps1 sur le PC"
fi

etape "Tests et fabrication"
ROTULUS_BUILD_DIR="$BASE" bash "$COPIE/scripts/app-mac.sh"
APP="$BASE/dist/Rotulus.app"
if LC_ALL=C grep -aqF ROTULUS_MAJ_SOURCE "$APP/Contents/MacOS/Rotulus"; then stop "l'option d'essai des mises à jour est restée dans le programme"; fi

etape "Fichiers à publier"
SORTIE="$(dirname "$BASE")/sorties/rotulus-$VERSION"
TEMP="$(mktemp -d)"
trap 'hdiutil detach -quiet "$TEMP/dmg" 2>/dev/null || true; rm -rf "$TEMP"' EXIT
rm -rf "$SORTIE" && mkdir -p "$SORTIE" "$TEMP/image" "$TEMP/dmg" "$TEMP/zip"
ditto -c -k --keepParent --norsrc "$APP" "$SORTIE/Rotulus-macOS.zip"
ditto "$APP" "$TEMP/image/Rotulus.app"
ln -s /Applications "$TEMP/image/Applications"
hdiutil create -quiet -volname Rotulus -srcfolder "$TEMP/image" -format UDZO -ov "$SORTIE/Rotulus-macOS.dmg"
# Les deux fichiers sont rouverts : même version, signature intacte.
ditto -x -k "$SORTIE/Rotulus-macOS.zip" "$TEMP/zip"
hdiutil attach -quiet -readonly -nobrowse -mountpoint "$TEMP/dmg" "$SORTIE/Rotulus-macOS.dmg"
for a in "$TEMP/zip/Rotulus.app" "$TEMP/dmg/Rotulus.app"; do
  codesign --verify --strict "$a" || stop "signature abîmée : $a"
  [ "$(plutil -extract CFBundleShortVersionString raw -o - "$a/Contents/Info.plist")" = "$VERSION" ] || stop "mauvaise version : $a"
done
ls -lh "$SORTIE" | awk 'NR > 1 { print "    " $9, $5 }'

if [ "$ESSAI" = 1 ]; then printf '\nEssai terminé, rien n’est envoyé : %s\n' "$SORTIE"; exit 0; fi

etape "Publication $ETIQUETTE sur $NOM"
gh release upload "$ETIQUETTE" "$SORTIE/Rotulus-macOS.dmg" "$SORTIE/Rotulus-macOS.zip" -R "$NOM" --clobber
FICHIERS="$(gh release view "$ETIQUETTE" -R "$NOM" --json assets -q '.assets[].name')"
for f in $ATTENDUS; do
  printf '%s\n' "$FICHIERS" | grep -qx "$f" || stop "il manque $f : la version reste en brouillon"
done
case "$VERSION" in
  *-*) RANG=(--prerelease) ;;
  *) RANG=(--latest) ;;
esac
gh release edit "$ETIQUETTE" -R "$NOM" --notes-file "$NOTES" --draft=false "${RANG[@]}"
printf '\nPubliée : https://github.com/%s/releases/tag/%s\n' "$NOM" "$ETIQUETTE"
