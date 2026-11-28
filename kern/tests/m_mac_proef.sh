#!/bin/zsh
# Echte proef certificaten op de Mac, met een zelfgemaakt proefcertificaat in een
# eigen proefsleutelhanger. Raakt de inlogsleutelhanger niet aan.
#
#   m_mac_proef.sh bron <werkmap> <artefact>   proefcertificaat maken en inpakken
#   m_mac_proef.sh doel <werkmap> <artefact>   neerzetten, controleren, ondertekenen, terugdraaien
#
# M_ONDERTEKEN=1: na het neerzetten ook echt ondertekenen met codesign (alleen op een runner).
set -eu
stap=$1; W=$2; A=$3
mkdir -p "$W" "$A"
grens() { perl -e 'alarm shift; exec @ARGV' -- "$@"; }
kern() { grens 900 cargo test -q -p verhuis-kern --test m_runner -- --ignored --nocapture "$1"; }

if [[ $stap == bron ]]; then
  cd "$W"
  openssl req -x509 -newkey rsa:2048 -nodes -keyout k.pem -out c.pem -days 30 \
    -subj "/CN=Proefcertificaat Hop M" -addext "keyUsage=critical,digitalSignature" \
    -addext "extendedKeyUsage=codeSigning,emailProtection,clientAuth" 2>/dev/null
  openssl pkcs12 -export -legacy -inkey k.pem -in c.pem -out p.p12 -passout pass:proef -name "Proefcertificaat Hop M" 2>/dev/null \
    || openssl pkcs12 -export -inkey k.pem -in c.pem -out p.p12 -passout pass:proef -name "Proefcertificaat Hop M"
  K="$W/bron.keychain-db"
  security delete-keychain "$K" 2>/dev/null || true
  security create-keychain -p proef "$K"
  security set-keychain-settings "$K"
  # -A alleen hier, voor de proef op de bron: dan vraagt de export niets.
  security import p.p12 -k "$K" -P proef -A >/dev/null
  security find-identity "$K"
  cd - >/dev/null
  M_SLEUTELHANGER="$K" M_ARTEFACT="$A" kern m_pak
  security delete-keychain "$K"
  echo "bron klaar"
  exit 0
fi

# Doel.
K="$W/doel.keychain-db"
D="$W/doel"
security delete-keychain "$K" 2>/dev/null || true
rm -rf "$D"; mkdir -p "$D"
security create-keychain -p proef "$K"
security set-keychain-settings "$K"
HASHES=$(python3 -I -c 'import json,sys; print(" ".join(e["sha1"] for e in json.load(open(sys.argv[1]))))' "$A/map/certificaten.json")
echo "verwacht: $HASHES"
M_SLEUTELHANGER="$K" M_ARTEFACT="$A" M_DOEL="$D" kern m_zet_neer
security find-identity "$K"
for h in ${=HASHES}; do
  security find-identity "$K" | grep -q "$h" || { echo "FOUT: $h staat niet als identiteit in de doelsleutelhanger"; exit 1; }
  echo "identiteit $h staat er (certificaat met passende sleutel)"
done
if [[ ${M_ONDERTEKEN:-} == 1 ]]; then
  # Zoals de gebruiker die Altijd toestaan kiest: apple-tools mogen de sleutel gebruiken.
  grens 60 security set-key-partition-list -S apple-tool:,apple: -s -k proef "$K" >/dev/null
  # codesign zoekt de identiteit via de zoeklijst; zet de proefsleutelhanger erop (alleen runner).
  security list-keychains -d user -s "$K" ${(f)"$(security list-keychains -d user | tr -d '" ')"}
  security find-identity -p codesigning "$K"
  for h in ${=HASHES}; do
    cp /bin/echo "$W/proef-$h"
    grens 120 codesign --force --sign "$h" --keychain "$K" --timestamp=none "$W/proef-$h"
    codesign -dvv "$W/proef-$h" 2>&1 | grep -E 'Authority|Signature size'
    grens 60 codesign --verify --verbose=2 "$W/proef-$h"
    echo "ondertekend en geverifieerd met $h"
  done
fi
M_DOEL="$D" kern m_terug
for h in ${=HASHES}; do
  if security find-identity "$K" | grep -q "$h"; then echo "FOUT: $h staat er na terugdraaien nog"; exit 1; fi
done
echo "teruggedraaid: identiteiten weg"
security delete-keychain "$K"
echo "doel klaar"
