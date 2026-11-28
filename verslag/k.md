# Verslag stroom K (kern en routes)

Tak `s/k`, werkmap `/Users/prive/Prive/Verhuis-worktrees/k`.

## Af

| Bestand | Wat |
|---|---|
| `kern/src/crypto.rs` | STREAM-frames XChaCha20-Poly1305 (1 MiB, nonce = voorvoegsel 19 bytes, teller u32, laatste-vlag), SPAKE2 (`Handdruk`, rollen verzender/ontvanger) met sleutelbevestiging, Argon2id (64 MiB, 3 rondes, parameters in de kop, onredelijke parameters geweigerd), HKDF-SHA256, `InternetCode` (Crockford-base32, 20 tekens, `XXXXX-XXXXX-XXXXX-XXXXX`, invoer ongevoelig voor hoofdletters, streepjes, spaties, O/0, I/L/1). Codes uit `OsRng`. |
| `kern/src/bundel.rs` | `Plan` (plan.json, zonder `meta`), `BundelSchrijver` (Inpakker op tar binnen de frames; plan eerst, manifest laatst; Unix-modus, wijzigingstijd, koppelingen als koppeling; `met_overslaan` voor hervatten; leesfout midden in een bronbestand vult aan zodat de stroom heel blijft), `pak_uit` (strenge padcontrole), `compleet_in` (hervatten), `lees_plan`, `lees_manifest`. `onderdeel_map` ongewijzigd. |
| `kern/src/route/mod.rs` | `Melding` (fout met `Tekst`), `nieuwe_sessie`, `rfc3339`. |
| `kern/src/route/direct.rs` | `Ontvanger` (TCP v4 en v6 op alle kaarten, mDNS `_hop._tcp.local.` met TXT naam/os/v), `Zoeker` (gevonden en weg), `verbind` + `Verbinding::verstuur`, drie foute codes geeft een nieuwe code, hervatten met `zending`-id, keepalive, annuleren sluit de lijn meteen. |
| `kern/src/route/internet.rs` | `Relay`, `Verzender` (delen van 16 MiB, elk een eigen stroom met deelindex en laatste-vlag in het voorvoegsel, opnieuw proberen met terugval), `Ophaler` (wacht op delen die nog komen, controleert index en einde, wist na succes). Grens 1489 delen (net onder 25 GB). |
| `kern/src/route/bestand.rs` | `.hop` met kop (magie `HOP1`, versie, Argon2id-parameters, zout), schrijft eerst naar `.deel` en hernoemt aan het eind, controleert het wachtwoord meteen. |
| `kern/src/werk.rs` | Alles hieronder, met een koppeltabel naar SPEC 6 bovenaan het bestand. |
| `site/` | Worker `hop-site` (TypeScript) met de relay-API en de pagina "Verhuis komt eraan". R2-bucket `hop-zendingen` aangemaakt, levenscyclusregel `na-3-dagen`. Uitgerold op https://hop-site.a-altun70.workers.dev (nog geen eigen domein; een voorbeeldregel staat als commentaar in `site/wrangler.jsonc`). De oude `verhuis-site` en `verhuis-zendingen` zijn verwijderd.. |
| `.github/workflows/k-tests.yml` | Op push van `s/k` en met de hand: tests op `windows-latest` en `macos-latest`, plus een bouwcontrole voor Intel-Macs met `MACOSX_DEPLOYMENT_TARGET=11.0`. `timeout-minutes: 20`. |

## Publieke API van werk.rs en hoe de dirigent hem aanroept

Alles synchroon, aanroepen vanuit een eigen draad. `Klus::new(melder)` geeft melder (seintje
`voortgang`) en `stop` (voor `annuleer`: `klus.stop.store(true, Relaxed)`). Fouten: `als_tekst(&e)`
geeft de `Tekst` voor het scherm. Verzamelaars en herstellers zijn een parameter: geef
`platform::verzamelaars()` en `platform::herstellers()`.

| SPEC 6 | Aanroep |
|---|---|
| `apparaat` | `werk::apparaat(&Echt)` |
| `toegang` | `{ volledige_schijftoegang: werk::volledige_schijftoegang(&apparaat.thuis) }` |
| `open_toegang` | `werk::open_toegang(&Echt)` |
| `scan` | `let s = werk::scan(&platform::verzamelaars(), &werk::omgeving(&apparaat), &klus);` bewaar `s` in de app-staat; geef `s.voor_scherm()` (zonder `meta`) |
| `draaiende_apps` | `werk::draaiende_apps(&namen, &Echt)` |
| `sluit_apps` | `werk::sluit_apps(&namen, &Echt, Duration::from_secs(20))` (netjes, nooit hard) |
| `zoek_ontvangers` | draad: `let z = direct::Zoeker::start()?; z.zoek(&stop, &\|b\| ...)`; `Zoekbericht::Gevonden(g)` is seintje `ontvanger` (`serde_json::to_value(&g)`: id, naam, os, adres), `Weg(id)` is `ontvanger_weg` |
| `stop_zoeken` | stopvlag van die draad aan |
| `verstuur_direct` | `werk::verstuur_direct(&ontvanger, &code, &scan, &keuze, &verzamelaars, &omg, &klus, &DirectOpties::default())`; `ontvanger` is een id van de zoeker of "adres:poort" |
| `verstuur_internet` | `let code = InternetCode::nieuw();` antwoord meteen `{ code: code.weergave(), qr_svg: werk::qr_svg(&code.weergave()) }`; dan draad: `werk::verstuur_internet(&code, &Relay::standaard()?, &scan, &keuze, ...)`; daarna seintje `verzonden` |
| `verstuur_bestand` | `werk::verstuur_bestand(Path::new(&pad), &wachtwoord, &scan, &keuze, ...)` |
| `ontvang_direct` | `let o = DirectOntvangst::start(&apparaat, &werk::ontvangen_map(), true)?;` antwoord `{ code: o.code(), naam: o.naam(), adres: o.adres() }`; dan draad: `o.wacht(&klus, &\|g\| ...)` met `Gebeurtenis::Verbonden { van }` als seintje `verbonden`; de uitkomst (sessie) als seintje `ontvangen { sessie }`. Bij `NieuweCode { code }` het scherm de nieuwe code laten tonen. |
| `ontvang_internet` | `werk::ontvang_internet(&code, &Relay::standaard()?, &werk::ontvangen_map(), &klus)` geeft sessie |
| `ontvang_bestand` | `werk::ontvang_bestand(Path::new(&pad), &wachtwoord, &werk::ontvangen_map(), &klus)` geeft sessie |
| `ontvangst` | `werk::ontvangst(&werk::sessie_map(&sessie)?, &platform::herstellers())` geeft `{ bron, onderdelen, sluit_eerst, beheerder, mislukt }` |
| `neerzetten` | `werk::neerzetten(&sessie, &keuze, &platform::herstellers(), &Doel::echt(apparaat, &sessie, nl)?, &klus)` geeft `Verslag` |
| `terugdraaien` | `{ fouten: werk::terugdraaien(&sessie, &Echt)? }` |
| `bewaar_verslag` | `werk::bewaar_verslag(&sessie, None, nl)` (in Documenten, anders de thuismap) |
| `open` | `werk::open_adres(&adres, &Echt)` |

Vaste mappen: `werk::hop_map()`, `ontvangen_map()`, `terug_map()`, `sessie_map(sessie)` (weigert
onveilige ids). Mac `~/Library/Application Support/Hop/{ontvangen,terug}/<sessie>`, Windows
`%LOCALAPPDATA%\Hop\...`.

Neerzetten: volgorde Apps, AppGegevens, Browsers, Sleutels, Systeem, Ontwikkelaar, Bestanden
(`werk::VOLGORDE`); falen of paniek van een hersteller geeft `Mislukt` met reden en de rest gaat door;
een code zonder hersteller wordt eerlijk "kan dit nog niet". Daarna alle beheerdersstappen samen in
`voer_beheer_uit` (Mac: één `osascript -e 'do shell script "/bin/sh <script>" with administrator
privileges with prompt "..."'`; Windows: één `powershell.exe -EncodedCommand` met daarin
`Start-Process powershell -Verb RunAs -Wait` die `beheer.ps1` draait; alleen Windows PowerShell 5.1
nodig, script met BOM, elke stap via `ProcessStartInfo` met een opdrachtregel volgens de regels
van CommandLineToArgvW, dus geen verbouwde aanhalingstekens), per stap een uitkomstbestand; een stap die faalt maakt het onderdeel `Deels`
met een regel. Dan de `na`-opdrachten (dubbele één keer). `verslag.json` komt in de sessiemap.

## Getest (allemaal groen)

- `k_crypto.rs` (10): frame-grenzen, afkappen (laatste frame weg, halverwege, alleen kop, leeg),
  verwisselen, bitfout, ander voorvoegsel, verkeerde sleutel, niet voorbij het laatste frame lezen,
  SPAKE2 goed en fout, Argon2id, internetcode.
- `k_bundel.rs` (10): rondgang met rechten 600/755, wijzigingstijd, koppeling, lange namen, é en
  spaties, filter; hervatten; aanvallen: `..`, absoluut pad, pad buiten `onderdelen/`, koppeling naar
  buiten (relatief en absoluut), schrijven via een koppeling, geplante koppeling met de tijdelijke
  naam, koppelingketen (`punt -> .`, `ontsnap -> punt/../../..`), map-kop op een koppeling, harde
  koppelingen naar buiten en binnen, halve bestanden tellen niet.
- `k_direct.rs` (5 + 1 op verzoek): rondgang over 127.0.0.1 tussen twee draden met nep-verzamelaar
  (inclusief een verzamelaar die faalt), verkeerde code, verbinding breekt na 3 MiB en hervat;
  drie foute codes geven een nieuwe code (oude werkt niet meer, nieuwe wel); hervatten slaat
  complete bestanden aantoonbaar over; annuleren; verkeerd adres. mDNS-vondst op deze Mac
  (`--ignored`, groen).
- Hernoemd naar Hop (28-11): mDNS `_hop._tcp.local.`, extensie `.hop`, magie `HOP1`, mappen `Hop`, HKDF-info `hop id` en `hop sleutel`, beheerdersvraag noemt Hop. Rondgang internet en grenstest opnieuw groen op hop-site.
- `k_bestand.rs` (2): goed en fout wachtwoord, geen klare tekst in het bestand, afgekapt bestand,
  vreemd bestand, leeg wachtwoord.
- `k_werk.rs` (7): scan met een kapotte verzamelaar; `neerzetten` en `terugdraaien` van begin tot
  eind met nep-herstellers (volgorde, falen en paniek, één wachtwoordvraag die het script echt
  draait, een falende stap geeft Deels, `na` één keer, html-verslag, alles terug, twee keer
  terugdraaien kan niet); beheerdersvraag geweigerd; onbekende code; stoppen; Windows-script
  opgebouwd; apps netjes sluiten; fouttekst uit de keten.
- `k_internet.rs` (1 + 2 op verzoek): delen met index en laatste-vlag; rondgang tegen de relay op
  workers.dev (ruim 20 MiB, ontvanger begint terwijl de verzender nog bezig is, zending na afloop
  gewist); onbekende code. Groen op 28-11.
- Relay met curl (28-11): deel boven 16 MiB plus kop 413 (ook chunked), deelnummer 1489 413,
  klaar met 26 GB 413, klaar met 1490 delen 413, ontbrekend deel 409, deel na klaar 409, status,
  ophalen, wissen, 404 na wissen; elfde nieuwe zending van hetzelfde IP op één dag 429. Daarna de
  teller voor mijn IP en alle proefzendingen gewist; de bucket is leeg.
- Snelheid (`k_snelheid.rs`, release, `--ignored`): 2,08 GB (60 x 32 MiB plus 4000 x 16 KiB)
  direct over 127.0.0.1 in 5,71 s = **364 MB/s**, met de Mac onder belasting (load 10). Geheugen
  (`/usr/bin/time -l`, heel testproces met beide kanten en een testbuffer van 32 MiB): **117 MiB
  piek**. De buffers zijn vast (frames 1 MiB, lees- en schrijfbuffers 1 MiB, socketbuffers 4 MiB),
  dus het geheugen groeit niet mee met de grootte.

## Niet getest of nog op de runner

- `k_windows.rs` (alleen Windows): verhoogde PowerShell 5.1 met echte stappen (aanhalen van paden met
  spatie en apostrof), `tasklist`, mappen onder `%LOCALAPPDATA%`, Windows-versie. Compileert via de
  Windows-check; draait in `k-tests.yml`: groen op `windows-latest` op 28-11 (run 46145703105), ook de echte verhoogde PowerShell met een pad met spatie en apostrof en een stap met foutcode 3. Op `macos-latest` alle K-tests groen en de bouwcontrole voor Intel vanaf macOS 11 ook.
- De echte beheerdersvraag van de Mac (`osascript ... with administrator privileges`) is alleen
  getest met een proef-uitvoerder die het script zonder beheerder draait; de vraag zelf niet.
- Een echte Thunderbolt-brug of netwerkkabel tussen twee apparaten: niet beschikbaar. mDNS meldt
  link-local IPv4 (169.254.x.x) en `verbind` probeert die; link-local IPv6 zonder scope-id werkt niet
  (zie open punten).
- `sluit_apps` met een echt programma (AppleScript `quit`) niet gedraaid; alleen de opdracht.

## Open punten en eerlijk wat niet kan

1. **Relay-adres:** `internet::RELAY` is nu https://hop-site.a-altun70.workers.dev (werkt meteen). Komt er een eigen domein, dan alleen die constante en de routeregel in `site/wrangler.jsonc` aanpassen; `HOP_RELAY` overschrijft hem.
2. **`ontvangst.beheerder`:** kan pas zeker zijn na het neerzetten. Nu waar als een onderdeel
   `Toestemming::Beheerder` vraagt of de inpakker `"beheerder": true` in de `meta` van zijn
   `OnderdeelInhoud` zet. Graag doorgeven aan stroom A en B (pkg-installaties, wifi).
3. **Hervatten en de sleutelhanger:** bij opnieuw verbinden pakt de verzender alles opnieuw in en
   slaat alleen bestandsinhoud over die al binnen is. Een verzamelaar die de sleutelhanger leest,
   vraagt dan opnieuw (tenzij de gebruiker "Altijd toestaan" koos).
4. **Link-local IPv6:** mDNS-sd geeft geen scope-id mee; zulke adressen zijn onbruikbaar. IPv4
   link-local (wat macOS en Windows zelf toekennen op een kabel of Thunderbolt-brug) werkt wel.
5. **Koppelingen op Windows** worden bij uitpakken overgeslagen (vragen extra rechten) en staan in
   `Uitgepakt::overgeslagen`.
6. **Snelheid:** NEON voor ChaCha20 staat uit (vraagt `--cfg chacha20_force_neon` in de bouw); 364
   MB/s is ruim boven de lat, dus niet nodig.
7. De relay telt per IP per dag in R2 (`limiet/<datum>/<sha256 van het IP>`): het IP staat nooit
   leesbaar opgeslagen. Gaat het tellen ooit mis, dan is een tellerobject te wissen met
   `wrangler r2 object delete hop-zendingen/limiet/<datum>/<hash> --remote`.
8. `k_bestand.rs` duurt in debug ongeveer 5 s (Argon2id met 64 MiB, drie keer).

## Oudere systemen (macOS 11+, ook Intel; Windows 10 1809+ en 11)

- Mac: alleen `osascript` (`do shell script ... with administrator privileges with prompt`),
  `ps -axo comm=`, `scutil`, `sw_vers`, `open`; die bestaan allemaal op macOS 11. De workflow
  controleert de bouw voor `x86_64-apple-darwin` met `MACOSX_DEPLOYMENT_TARGET=11.0`.
- Windows: alleen Windows PowerShell 5.1, `cmd /c ver`, `tasklist`, `taskkill` zonder `/F`,
  `explorer`. Geen `pwsh`.
- mDNS-sd is pure Rust en werkt op beide.
