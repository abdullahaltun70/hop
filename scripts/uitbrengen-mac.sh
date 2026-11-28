#!/bin/bash
# Bouwt Hop voor de Mac (Apple silicon en Intel in één app), ondertekent met het
# Developer ID, laat app en schijfkopie door Apple keuren en zet het resultaat in
# build/Hop-<versie>.dmg. Gebruikt de sleutelhanger en keuringsgegevens van Velo.
set -euo pipefail
cd "$(dirname "$0")/.."
export PATH="$HOME/.cargo/bin:$PATH"
KEYCHAIN="$HOME/Library/Keychains/velo-signing.keychain-db"
security unlock-keychain -p velo "$KEYCHAIN"

IDENTITY=$(security find-identity -v -p codesigning "$KEYCHAIN" | grep "Developer ID Application" | head -1 | sed 's/.*"\(.*\)".*/\1/')
[ -n "$IDENTITY" ] || { echo "Geen Developer ID gevonden"; exit 1; }
APPLE_PASSWORD=$(security find-generic-password -s velo-notarize -w "$KEYCHAIN")
APPLE_ID=$(security find-generic-password -s velo-notarize "$KEYCHAIN" | sed -n 's/.*"acct"<blob>="\(.*\)"/\1/p')
export APPLE_SIGNING_IDENTITY="$IDENTITY" APPLE_ID APPLE_PASSWORD APPLE_TEAM_ID="ZF2TQF5Y2P"
VERSIE=$(python3 -c "import json;print(json.load(open('app/src-tauri/tauri.conf.json'))['version'])")
echo "▸ Hop $VERSIE bouwen, ondertekenen met: $IDENTITY"

rustup target add x86_64-apple-darwin aarch64-apple-darwin >/dev/null
(cd app && npx --no-install tauri build --target universal-apple-darwin --bundles app,dmg)

BUNDEL=target/universal-apple-darwin/release/bundle
DMG=$(ls "$BUNDEL"/dmg/Hop_*.dmg | head -1)
echo "▸ Schijfkopie ondertekenen en laten keuren: $DMG"
codesign --force --sign "$IDENTITY" --timestamp "$DMG"
xcrun notarytool submit "$DMG" --apple-id "$APPLE_ID" --password "$APPLE_PASSWORD" --team-id "$APPLE_TEAM_ID" --wait
xcrun stapler staple "$DMG"
spctl -a -t open --context context:primary-signature -v "$DMG"
spctl -a -t exec -v "$BUNDEL/macos/Hop.app"
mkdir -p build
cp "$DMG" "build/Hop-$VERSIE.dmg"
shasum -a 256 "build/Hop-$VERSIE.dmg"
lipo -archs "$BUNDEL/macos/Hop.app/Contents/MacOS/hop"
echo "Klaar: build/Hop-$VERSIE.dmg"
