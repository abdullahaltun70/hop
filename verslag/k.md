# Verslag stroom K (kern en routes)

Stand wordt tijdens het werk bijgehouden.

## Af
- `crypto.rs`: STREAM-frames XChaCha20-Poly1305 (1 MiB, teller en laatste-vlag in de nonce),
  SPAKE2 (`Handdruk`, asymmetrisch met rollen verzender en ontvanger) plus sleutelbevestiging,
  Argon2id, HKDF-SHA256, internetcode (Crockford-base32, 20 tekens).
- `bundel.rs`: `BundelSchrijver` (Inpakker op een tar-stroom, plan.json eerst, manifest.json laatst,
  modus, wijzigingstijd, koppelingen), `pak_uit` met strenge padcontrole, `compleet_in` voor hervatten.

## Getest
- `kern/tests/k_crypto.rs`: rondgang over frame-grenzen, afkappen, verwisselen, bitfout, ander
  voorvoegsel, verkeerde sleutel, niet voorbij het laatste frame lezen, SPAKE2 goed en fout,
  Argon2id, internetcode (invoer, O/0, I/L/1, afleiding).
- `kern/tests/k_bundel.rs`: rondgang met rechten 600/755, wijzigingstijd, koppeling, lange namen,
  filter; hervatten; aanvallen: `..`, absoluut pad, pad buiten `onderdelen/`, koppeling naar
  buiten (relatief en absoluut), schrijven via een koppeling, geplante koppeling met de tijdelijke
  naam, koppelingketen (`punt -> .`, `ontsnap -> punt/../../..`), map-kop op een koppeling,
  harde koppelingen naar buiten en naar binnen.
