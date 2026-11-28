#!/bin/zsh
# Echte proef stroom B: Chrome op deze Mac, met een eigen profiel en eigen
# testsleutelhangers. Raakt het echte Chrome-profiel en de echte sleutelhanger niet.
# Gebruik: kern/tests/b_echte_chrome.sh <lege proefmap>
set -u
P=${1:?proefmap}
WERK=${0:A:h:h:h}
C="/Applications/Google Chrome.app/Contents/MacOS/Google Chrome"
POORT=18732
mkdir -p "$P"
LOG="$P/server.log"; : > "$LOG"
python3 -I "$WERK/kern/tests/b_server.py" $POORT "$LOG" &
SERVER=$!
perl -e 'select(undef,undef,undef,1)'

chrome() { # $1 = user-data-dir, $2 = pad
  perl -e 'alarm 90; exec @ARGV' -- "$C" --user-data-dir="$1" --headless=new --use-mock-keychain \
    --no-first-run --no-default-browser-check --disable-sync --dump-dom "http://127.0.0.1:$POORT$2" 2>/dev/null
}

# 1. Bron: Chrome zet een cookie.
BRON="$P/bron/Library/Application Support/Google/Chrome"
mkdir -p "$BRON"
chrome "$BRON" /zet > /dev/null
echo "bron leest: $(chrome "$BRON" /bron)"

# 2. Testsleutelhangers. Zonder -T, zodat `security` ze zonder vraag leest.
for k in bron doel-a doel-b doel-d; do
  security delete-keychain "$P/$k.keychain-db" 2>/dev/null
  security create-keychain -p proef "$P/$k.keychain-db"
  security set-keychain-settings "$P/$k.keychain-db"
done
for k in bron doel-b doel-d; do
  printf 'add-generic-password -a "Chrome" -s "Chrome Safe Storage" -w "mock_password" "%s"\n' "$P/$k.keychain-db" | security -i
done

# 3. Inpakken en neerzetten met de echte code.
export PATH="$HOME/.cargo/bin:$PATH"
cd "$WERK"
B_PROEF="$P" perl -e 'alarm 600; exec @ARGV' -- cargo test -q -p verhuis-kern --test b_echte_chrome -- --ignored --nocapture 2>&1 | grep -E 'kop van|doel-|bundel|test result|panicked|assert'

# 4. Chrome start op elk doel en stuurt het cookie mee?
for d in doel-a doel-b doel-d; do
  echo "$d leest: $(chrome "$P/$d/doel/Library/Application Support/Google/Chrome" /$d)"
done
echo '--- wat de server ontving (pad, Cookie-kop):'
grep -v favicon "$LOG"
echo '--- toegangslijst van het teruggezette item (doel-a):'
security dump-keychain -a "$P/doel-a.keychain-db" 2>/dev/null | grep -E 'svce|applications|requirement' | head -6
kill $SERVER
for k in bron doel-a doel-b doel-d; do security delete-keychain "$P/$k.keychain-db" 2>/dev/null; done
