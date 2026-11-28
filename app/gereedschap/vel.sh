#!/bin/zsh
# Maakt overzichtsvellen (2 bij 2) van de schermfoto's van één variant, om ze snel na te kijken.
# Gebruik: gereedschap/vel.sh licht-nl /pad/naar/uitvoermap
variant=${1:-licht-nl}
uit=${2:-/private/tmp}
cd "$(dirname "$0")/../schermen" || exit 1
bestanden=(*-${variant}.png(N))
n=1
i=1
while [ $i -le ${#bestanden[@]} ]; do
  a=${bestanden[$i]}; b=${bestanden[$((i+1))]:-$a}; c=${bestanden[$((i+2))]:-$a}; d=${bestanden[$((i+3))]:-$a}
  magick \( "$a" "$b" +append \) \( "$c" "$d" +append \) -append -resize 50% "$uit/vel-${variant}-$(printf '%02d' $n).png"
  echo "vel $n: ${a%-$variant.png} | ${b%-$variant.png} | ${c%-$variant.png} | ${d%-$variant.png}"
  n=$((n+1)); i=$((i+4))
done
