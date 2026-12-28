#!/bin/bash
# Fabrique Rotulus.app sur un Mac à puce Apple, à partir de ce dossier.
#
#   scripts/app-mac.sh                tests, puis fabrication
#   scripts/app-mac.sh --sans-tests   fabrication seule
#   scripts/app-mac.sh --essai-maj    accepte ROTULUS_MAJ_SOURCE (essais de mise à jour) ; jamais pour une version publiée
#
# Prérequis : Rust, CMake et les outils de développement d'Apple. La signature est ad hoc.
# Fabrication hors du dépôt : ROTULUS_BUILD_DIR, sinon ~/Library/Caches/venacity-build/rotulus.
set -euo pipefail

cd "$(dirname "$0")/.."
export PATH="$HOME/.cargo/bin:/opt/homebrew/bin:/usr/local/bin:$PATH"
BASE="${ROTULUS_BUILD_DIR:-$HOME/Library/Caches/venacity-build/rotulus}"
APP="$BASE/dist/Rotulus.app"
TESTS=1
OPTIONS=(--release --locked --no-default-features)
for a in "$@"; do
  case "$a" in
    --sans-tests) TESTS=0 ;;
    --essai-maj) OPTIONS+=(--features essai-maj) ;;
    *) echo "Option inconnue : $a" >&2; exit 2 ;;
  esac
done
[ "$(uname -m)" = arm64 ] || { echo "Ce Mac n'a pas de puce Apple : Rotulus ne suivrait pas la voix." >&2; exit 1; }

# Les compilateurs écrivent le chemin des sources dans le programme : le dossier personnel devient /home.
case "$HOME" in *[[:space:]]*) echo "Dossier personnel avec une espace : fabrication impossible ici." >&2; exit 1 ;; esac
export CARGO_ENCODED_RUSTFLAGS="--remap-path-prefix=$HOME=/home"
for v in CFLAGS CXXFLAGS OBJCFLAGS; do export "$v=${!v:+${!v} }-ffile-prefix-map=$HOME=/home"; done
export MACOSX_DEPLOYMENT_TARGET=14.0
export CARGO_TARGET_DIR="$BASE/target"

if [ "$TESTS" = 1 ]; then
  echo "→ Tests…"
  cargo test "${OPTIONS[@]}"
fi
echo "→ Compilation…"
cargo build "${OPTIONS[@]}"

echo "→ Assemblage…"
VERSION="$(sed -n 's/^version *= *"\(.*\)"/\1/p' Cargo.toml | head -1)"
rm -rf "$APP"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"
cp "$CARGO_TARGET_DIR/release/rotulus" "$APP/Contents/MacOS/Rotulus"
strip -S -x "$APP/Contents/MacOS/Rotulus"
cp assets/mac/Info.plist "$APP/Contents/Info.plist"
for cle in CFBundleShortVersionString CFBundleVersion; do plutil -replace "$cle" -string "$VERSION" "$APP/Contents/Info.plist"; done
cp assets/logo/rotulus.icns "$APP/Contents/Resources/rotulus.icns"
cp LICENSE "$APP/Contents/Resources/LICENSE.txt"
printf 'APPL????' > "$APP/Contents/PkgInfo"
xattr -cr "$APP"
if LC_ALL=C grep -aqF "$HOME" "$APP/Contents/MacOS/Rotulus"; then
  echo "Le programme contient le chemin $HOME." >&2; exit 1
fi

echo "→ Signature ad hoc…"
codesign --force --sign - --timestamp=none "$APP"
codesign --verify --strict "$APP"
echo "✓ $APP ($VERSION, $(du -sh "$APP" | cut -f1 | tr -d ' '))"
