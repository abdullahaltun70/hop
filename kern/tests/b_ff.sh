#!/bin/bash
# Start Firefox zonder venster op een profiel en laat hem één adres laden
# (schermafdrukstand: Firefox sluit daarna netjes af en schrijft zijn cookies weg).
# Firefox kan na een start nog even doorlopen (gemeten op de Mac-runner); een
# nieuwe start op hetzelfde profiel stopt dan meteen. Daarom eerst wachten tot geen
# proces dit profiel meer gebruikt, en opnieuw proberen als het verzoek uitbleef.
# Gebruik: b_ff.sh <firefox> <profielmap> <pad> <serverlog>
F="$1"; PROF="$2"; PAD="$3"; LOG="$4"
vrij() {
  n=0
  while ps -axo command | grep -F -- "$PROF" | grep -v -e grep -e b_ff.sh > /dev/null && [ $n -lt 60 ]; do sleep 1; n=$((n+1)); done
}
for poging in 1 2 3; do
  vrij
  MOZ_NO_REMOTE=1 perl -e 'alarm 120; exec @ARGV' -- "$F" --headless --no-remote --profile "$PROF" \
    --screenshot "$PROF/../schermafdruk.png" "http://127.0.0.1:18732$PAD" > /dev/null 2>&1
  code=$?
  sleep 1
  grep -q "^$PAD	" "$LOG" && break
  echo "firefox $PAD: poging $poging zonder verzoek (exit $code)"
  sleep 3
done
vrij
echo "firefox $PAD: exit $code, $(grep "^$PAD	" "$LOG" | head -1)"
