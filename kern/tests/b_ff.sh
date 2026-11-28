#!/bin/bash
# Start Firefox zonder venster op een profiel en laat hem één adres laden
# (schermafdrukstand: Firefox sluit daarna netjes af en schrijft zijn cookies weg).
# Gebruik: b_ff.sh <firefox> <profielmap> <pad> <serverlog>
F="$1"; PROF="$2"; PAD="$3"; LOG="$4"
MOZ_NO_REMOTE=1 perl -e 'alarm 120; exec @ARGV' -- "$F" --headless --no-remote --profile "$PROF" \
  --screenshot "$PROF/../schermafdruk.png" "http://127.0.0.1:18732$PAD" > /dev/null 2>&1
echo "firefox $PAD: exit $?, $(grep "^$PAD	" "$LOG" | head -1)"
