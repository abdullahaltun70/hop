#!/bin/zsh
# Echte proef stroom B: Zen (Firefox-familie) op deze Mac met een eigen profiel.
# Gebruik: kern/tests/b_echte_firefox.sh <lege proefmap>
set -u
P=${1:?proefmap}
WERK=${0:A:h:h:h}
Z=/Applications/Zen.app/Contents/MacOS/zen
POORT=18734
mkdir -p "$P"
LOG="$P/server.log"; : > "$LOG"
python3 -I "$WERK/kern/tests/b_server.py" $POORT "$LOG" 2>/dev/null &
SERVER=$!
perl -e 'select(undef,undef,undef,1)'
zen() { MOZ_NO_REMOTE=1 perl -e 'alarm 120; exec @ARGV' -- $Z --headless --no-remote --profile "$1" --screenshot "$P/s.png" "http://127.0.0.1:$POORT$2" >/dev/null 2>&1; }

BASIS="$P/bron/Library/Application Support/zen"
mkdir -p "$BASIS/Profiles/proef.default-release"
printf '[General]\nStartWithLastProfile=1\nVersion=2\n\n[Profile0]\nName=Standaard\nIsRelative=1\nPath=Profiles/proef.default-release\nDefault=1\n\n[InstallABCDEF]\nDefault=Profiles/proef.default-release\nLocked=1\n' > "$BASIS/profiles.ini"
zen "$BASIS/Profiles/proef.default-release" /zet
zen "$BASIS/Profiles/proef.default-release" /bron

export PATH="$HOME/.cargo/bin:$PATH"
cd "$WERK"
B_PROEF="$P" perl -e 'alarm 600; exec @ARGV' -- cargo test -q -p verhuis-kern --test b_echte_firefox -- --ignored --nocapture 2>&1 | grep -vE '^\s*$|running|^\.$'
zen "$P/doel/Library/Application Support/zen/Profiles/proef.default-release" /doel
echo '--- wat de server ontving (pad, Cookie-kop):'
grep -v favicon "$LOG"
kill $SERVER
