# Hop: bindende afspraken

> Naam: de app heet **Hop** (besluit 28-11-2026). Overal waar hieronder "Verhuis" als productnaam staat, lees Hop: site hop.aaltun.nl, bundel-id nl.aaltun.hop, bestand `.hop`, mDNS `_hop._tcp.local.`, Worker `hop-site`, R2 `hop-zendingen`, mappen `Hop`. Crate- en mapnamen in de code (verhuis-kern) blijven.

Verhuis zet alles van je oude computer over naar je nieuwe: programma's, hun instellingen,
browsers met ingelogde sites en wachtwoorden, sleutels, wifi, systeeminstellingen, bestanden
en ontwikkelaarsspullen. Mac naar Mac, Windows naar Windows, en kruislings. Gratis, voor
iedereen, te downloaden op https://verhuis.aaltun.nl. Eigenaar: Abdullah Altun (aaltun).

## 1. De lat

- **Voor wie:** iedereen. De oma die een nieuwe laptop krijgt en de ontwikkelaar met 40 CLI's.
  Simpel voor de eerste, compleet voor de tweede.
- **Wat we moeten verslaan:** Apple's Migratie-assistent (Mac naar Mac, kopieert het hele account
  inclusief rommel, geen Windows als doel, wachtwoorden niet van Windows) en Windows Back-up
  (zet wachtwoorden en inlogs uitdrukkelijk niet over). Verhuis installeert programma's VERS en
  OFFICIEEL (niet de oude kopie), neemt alleen mee wat ertoe doet, werkt kruislings, en draait
  alles terug met één knop.
- **Eén knop:** op het oude apparaat "Verhuis naar mijn nieuwe apparaat", op het nieuwe
  "Ontvang". Alles staat standaard goed; uitvinken mag, hoeft niet.
- **Eerlijk:** wat niet kan (bijvoorbeeld Google-inlog die aan het apparaat vastzit) staat in
  gewone taal in het verslag, met een knop naar de plek waar je het zelf doet. Nooit stil iets
  laten vallen.
- **Veilig:** niets onversleuteld over de lijn of op schijf buiten de ontvangen map. Onze server
  ziet nooit inhoud. Geen telemetrie. Niets van de gebruiker wordt ooit verwijderd: wat
  overschreven wordt gaat naar de terugzetmap.

## 2. Mappen en eigenaren

Elke stroom bouwt alleen in haar eigen bestanden. Het contract in `kern/src/model.rs`,
`kern/src/pak.rs`, `kern/src/herstel.rs`, `kern/src/uitvoer.rs` en `kern/src/platform/mod.rs`
is van de dirigent en BEVROREN. Mis je iets: los het op in je eigen module en meld het in je
eindbericht.

| Pad | Stroom |
|---|---|
| `kern/src/bundel.rs`, `crypto.rs`, `route/`, `werk.rs`, `site/` (Worker en relay) | K (kern en routes) |
| `kern/src/platform/apps/` | A (programma's en hun instellingen) |
| `kern/src/platform/browsers/` | B (browsers, sleutels, wifi) |
| `kern/src/platform/systeem/` | S (systeem, bestanden, ontwikkelaar) |
| `kern/src/catalogus.rs`, `kern/data/`, `catalogus/` | C (app-catalogus) |
| `app/` (Tauri-app: scherm en schil) | U (scherm) |
| `kern/tests/<stroom>_*.rs` | die stroom |
| `.github/workflows/<stroom>-*.yml` | die stroom |
| `kern/Cargo.toml` | iedereen, alleen in het eigen blok `# ── stroom X ──` |

## 3. Werking

### 3.1 Rollen en schermen (stroom U)
1. **Welkom:** "Wat is dit apparaat?" Twee grote keuzes: *Mijn oude apparaat* (meenemen) en
   *Mijn nieuwe apparaat* (ontvangen).
2. **Oud, toegang (alleen Mac):** zonder Volledige schijftoegang kan Verhuis Safari, Mail en
   gegevens van veel apps niet lezen. Scherm met uitleg, knop "Open instellingen" en "Ik heb het
   aangezet" (herstart de app). Overslaan mag, dan staat bij de onderdelen die het nodig hebben
   "Vraagt Volledige schijftoegang".
3. **Oud, overzicht:** scannen (enkele seconden, met voortgang), dan de zeven groepen uit
   `Soort` als kaarten met aantal en grootte. Openklappen toont de onderdelen met schakelaar,
   pictogram, uitleg en, als het doel bekend is, de dekking voor dat OS. Instellingen van een
   app hangen onder die app (`hoort_bij`).
4. **Oud, route:** gevonden ontvangers in de buurt staan bovenaan ("MacBook Air van Sara, klaar
   om te ontvangen"). Daaronder: *Via internet* en *Via een bestand* (USB-schijf).
5. **Oud, code:** bij direct typt de gebruiker de zes cijfers die het nieuwe apparaat toont. Bij
   internet toont het oude apparaat een code plus QR-code die je op het nieuwe intypt. Bij een
   bestand kies je de plek en een wachtwoord.
6. **Oud, sluiten:** programma's uit `sluit_eerst` die nog open zijn: "Sluit ze voor me".
7. **Oud, versturen:** voortgang (wat, hoeveel, snelheid, resterend), annuleren. Sleutelhanger-
   vragen kondigt het scherm vooraf aan: "Je Mac vraagt zo een paar keer je wachtwoord. Kies
   Altijd toestaan."
8. **Nieuw, ontvangen:** groot de zes cijfers en de naam van dit apparaat, wachtend op het oude.
   Daaronder: "Ik heb een internetcode" en "Ik heb een bestand".
9. **Nieuw, wat er komt:** na ontvangst het overzicht van wat binnen is, met de dekking voor dit
   OS en wat de gebruiker zelf moet doen. Knop "Zet alles neer".
10. **Nieuw, neerzetten:** voortgang per groep; programma's installeren laat per app zien wat er
    gebeurt. Eén beheerdersvraag aan het eind, vooraf aangekondigd.
11. **Klaar:** verslag: wat gelukt is, wat de gebruiker nog moet doen (met knoppen), knop
    "Ongedaan maken", knop "Bewaar verslag".

Taal: Nederlands en Engels, gekozen naar de systeemtaal, te wisselen. Geen lange streepjes.
Licht en donker naar het systeem.

### 3.2 Routes (stroom K)
Alle drie dragen dezelfde bundelstroom (3.3).

- **Direct** (zelfde wifi, netwerkkabel, Thunderbolt- of USB-C-kabel tussen twee Macs): de
  ontvanger luistert op TCP (willekeurige poort, alle netwerkkaarten) en meldt zich via mDNS als
  `_verhuis._tcp.local.` met TXT `naam`, `os`, `v`. De verzender zoekt, de gebruiker kiest en typt
  de zescijferige code van de ontvanger. Sleutelafspraak met SPAKE2 (code als wachtwoord, crate
  `spake2`), daarna versleutelde frames. Verkeerde code: duidelijke melding, nieuwe code op de
  ontvanger na drie fouten. Terugval als zoeken niets vindt: adres en poort intypen (de ontvanger
  toont ze klein). Hervatten: valt de verbinding weg, dan kan de verzender opnieuw verbinden;
  de ontvanger meldt welke bestanden al compleet binnen zijn (pad en grootte) en de verzender
  slaat die over.
- **Via internet:** de verzender maakt een willekeurige code van 20 tekens (Crockford-base32,
  100 bits; getoond als `XXXXX-XXXXX-XXXXX-XXXXX`, plus QR). Uit de code leidt HKDF-SHA256 een
  zending-id (`info = "verhuis id"`, 16 bytes, hex) en een sleutel (`info = "verhuis sleutel"`)
  af. De stroom gaat in delen van 16 MiB, elk apart versleuteld, naar de relay. De ontvanger haalt
  de delen op met dezelfde code; na een geslaagde ontvangst wist hij de zending. Grens 25 GB per
  zending; past het niet, dan raadt het scherm Direct of Bestand aan.
- **Via een bestand:** één bestand `<naam>.verhuis`, versleuteld met een wachtwoord (Argon2id,
  zout in de kop). Openen op het nieuwe apparaat met hetzelfde wachtwoord.

**Relay-API** (Cloudflare Worker `verhuis-site` op verhuis.aaltun.nl, R2-bucket
`verhuis-zendingen`, objecten verlopen na 72 uur via een levenscyclusregel):
- `PUT /api/z/<id>/<n>`: deel n (0-gebaseerd), hooguit 16 MiB + kop. Mag alleen zolang de zending
  niet klaar is. Eerste PUT op deel 0 maakt de zending.
- `POST /api/z/<id>/klaar` met JSON `{"delen": n, "grootte": bytes}`.
- `GET /api/z/<id>`: `{"klaar": bool, "delen": n, "grootte": bytes, "verloopt": rfc3339}` of 404.
- `GET /api/z/<id>/<n>`: de bytes van deel n.
- `DELETE /api/z/<id>`: wist de zending.
- Grenzen: 25 GB per zending, maximaal 10 nieuwe zendingen per IP per dag, 404 na verlopen.

### 3.3 Bundel (stroom K)
- Versleuteling: XChaCha20-Poly1305 in frames van hooguit 1 MiB, met teller in de nonce en een
  vlag op het laatste frame (STREAM-constructie). Sleutel per route zoals hierboven.
- Inhoud: een tar-stroom (crate `tar`) met eerst `plan.json` (onderdelen met verwachte grootte,
  voor de voortgang), daarna per onderdeel de bestanden onder `onderdelen/<veilige id>/`
  (`bundel::onderdeel_map`), en als laatste `manifest.json` (`model::Manifest`).
- De ontvanger pakt uit naar de ontvangen map (Mac: `~/Library/Application Support/Verhuis/
  ontvangen/<sessie>/`, Windows: `%LOCALAPPDATA%\Verhuis\ontvangen\<sessie>\`), met
  padcontrole (`pak::veilig_relatief`): geen `..`, geen absolute paden, geen koppelingen die
  buiten de map wijzen.
- `MapInpakker` (in `pak.rs`) schrijft precies zo'n uitgepakte map, zonder stroom. Tests
  gebruiken die: inpakken naar een map is wat de hersteller na ontvangst ziet.

### 3.4 Neerzetten (stroom K bestuurt, domeinen leveren)
Volgorde: Apps, AppGegevens, Browsers, Sleutels, Systeem, Ontwikkelaar, Bestanden. Daarna alle
beheerdersstappen samen (Mac: één `osascript ... with administrator privileges`; Windows: één
verhoogde PowerShell), daarna de `na`-opdrachten. Terugzetmap: Mac
`~/Library/Application Support/Verhuis/terug/<sessie>/`, Windows `%LOCALAPPDATA%\Verhuis\terug\<sessie>\`.
Een hersteller die faalt, stopt de rest niet: zijn uitkomst wordt `Mislukt` met de reden.

### 3.5 Codes van herstellers
Elke code hoort bij één stroom. Een nieuwe code mag, in je eigen voorvoegsel.

| Code | Stroom | Wat |
|---|---|---|
| `app` | A | één programma installeren (catalogus, of de app-bundel kopiëren Mac naar Mac) |
| `appdata.*` | A | instellingen en gegevens van een programma (plist, Application Support, Containers, %APPDATA%), en overdraagbare app-instellingen kruislings (VS Code en afgeleiden, JetBrains, Zed, Sublime, Obsidian, Spotify niet nodig, enz.) |
| `browser.*` | B | Chromium-familie, Firefox, Safari, bladwijzers kruislings |
| `sleutels.*` | B | Mac-sleutelhanger (generieke items, "Safe Storage"-sleutels van Chromium en Electron-apps), Windows-referentiebeheer, DPAPI-sleutels |
| `wifi` | B | bekende wifi-netwerken met wachtwoord |
| `systeem.*` | S | Dock of taakbalk, trackpad en muis, toetsenbord, uiterlijk, achtergrond, lettertypen, schermafbeeldingen, actieve hoeken, standaard-apps, inlogonderdelen, tekstvervanging |
| `bestanden.*` | S | persoonlijke mappen |
| `dev.*` | S | dotfiles, ssh, gpg, git, Homebrew, npm/pipx/cargo, ingelogde CLI's |

## 4. Wat er per domein moet komen

### 4.1 Programma's (stroom A)
- **Mac inventaris:** `/Applications`, `~/Applications`, en submappen één niveau diep. Per app
  bundel-id, versie, naam, of hij uit de App Store komt (`Contents/_MASReceipt`), pictogram
  (klein, als data-URL). Systeemapps en Apple-apps die bij macOS horen niet als programma tonen.
- **Windows inventaris:** register-uninstallsleutels (HKLM 64 en 32 bit, HKCU) en, als winget er
  is, `winget export`. Systeemonderdelen, updates, runtimes en stuurprogramma's eruit.
- **Installeren op Mac:** via de catalogus de cask; download en sha256 vers van de Homebrew-API,
  zelf downloaden, sha256 controleren, dmg koppelen of zip uitpakken, `.app` naar
  `h.programmas` kopiëren, quarantaine-vlag laten staan zoals een gewone download. `.pkg` als
  beheerdersstap (`installer -pkg ... -target /`). Homebrew is NIET nodig. App Store-apps: als
  `mas` er is installeren, anders een stap "Installeer uit de App Store" met knop
  `macappstore://apps.apple.com/app/id<id>`. Geen catalogustreffer en Mac naar Mac: de
  app-bundel zelf meenemen en neerzetten (zoals de Migratie-assistent), met controle van de
  architectuur. Geen treffer en kruislings: stap met zoekknop naar de website van de maker.
- **Installeren op Windows:** `winget install --id <id> -e --silent --accept-package-agreements
  --accept-source-agreements` (per app, met voortgang), msstore-id via `winget ... --source
  msstore`. Geen winget: stap met de downloadpagina. Kruislings via de catalogus.
- **Al geïnstalleerd op het doel:** overslaan, regel "stond er al".
- **App-gegevens:** per app een `appdata`-onderdeel met `hoort_bij`. Mac: `defaults export` van
  het domein (niet het plist-bestand kopiëren, vanwege de cache van cfprefsd), Application
  Support, Containers en Group Containers van die app (vraagt Volledige schijftoegang), zonder
  caches (`pak::standaard_filter`). Windows: `%APPDATA%` en `%LOCALAPPDATA%` van die app.
  Kruislings alleen waar het formaat overdraagbaar is; zo niet, `Dekking::Niet` met uitleg.
  Browsers en Electron-inlog horen bij stroom B, niet hier.

### 4.2 Browsers en sleutels (stroom B)
- **Chromium-familie** (Chrome, Edge, Brave, Arc, Vivaldi, Opera, Chromium) op beide OS'en:
  het profiel (alle profielen) zonder caches; SQLite-bestanden via een consistente kopie (SQLite
  backup-API), want de browser kan open staan.
  - Mac naar Mac: plus de "<Browser> Safe Storage"-sleutel uit de sleutelhanger, zodat cookies
    (ingelogde sites) en wachtwoorden blijven werken. Op het doel de sleutel terugzetten met
    toegang voor die browser, VOORDAT de browser er voor het eerst start.
  - Windows naar Windows: de os_crypt-sleutel uit `Local State` met DPAPI ontsleutelen op de bron
    en opnieuw versleutelen op het doel. App-gebonden versleuteling (v20, Chrome 127+) is aan de
    machine gebonden: zulke cookies komen niet mee; eerlijk melden.
  - Kruislings: cookies en wachtwoorden ontsleutelen op de bron en in het formaat van het doel
    zetten, waar dat technisch kan; anders bladwijzers, geschiedenis, extensies (lijst) en
    instellingen, met de stap "Log opnieuw in" en het advies browsersynchronisatie aan te zetten.
- **Firefox** (beide OS'en): het profiel is overdraagbaar (cookies, logins.json en key4.db);
  `profiles.ini` op het doel aanpassen.
- **Safari** (alleen Mac): bladwijzers, geschiedenis, leeslijst, cookies (vraagt Volledige
  schijftoegang). Wachtwoorden komen via iCloud-sleutelhanger; zeg dat. Naar Windows:
  bladwijzers in de standaardbrowser van het doel zetten.
- **Electron- en Chromium-apps** (Slack, Discord, VS Code, Notion, Teams, Spotify, Figma, ...):
  hun "<App> Safe Storage"-sleutel (Mac) of `Local State`-sleutel (Windows), zodat ze ingelogd
  blijven als stroom A hun gegevens overzet. Lever een functie die stroom A niet nodig heeft:
  maak er een eigen onderdeel `sleutels:<app>` van met `hoort_bij` op `app:<sleutel>`.
- **Sleutelhanger (Mac):** generieke wachtwoorden van de inlogsleutelhanger voor de apps en
  CLI's die meegaan (lijst eerst zonder geheimen ophalen, daarna per item lezen met de vraag van
  de Mac). iCloud-items niet; die synchroniseren zelf. **Windows:** referentiebeheer (generieke
  referenties van de gebruiker via CredEnumerate en CredWrite).
- **Wifi:** Mac (vraagt beheerder) en Windows (`netsh wlan export profile key=clear`), kruislings
  als naam plus wachtwoord.

### 4.3 Systeem, bestanden, ontwikkelaar (stroom S)
- **Mac systeem:** Dock (apps herschreven naar paden op het doel, alleen apps die er zijn),
  trackpad en muis (richting, snelheid, tikken), toetsenbord (herhaling, invoerbronnen,
  sneltoetsen), uiterlijk (donker, accentkleur), achtergrond (afbeelding meenemen), Finder,
  schermafbeeldingen, actieve hoeken, lettertypen van de gebruiker, tekstvervanging,
  inlogonderdelen, standaardbrowser (laat het systeem vragen).
- **Windows systeem:** donker of licht, accentkleur, achtergrond, taakbalk (uitlijning),
  muis en toetsenbord, regionale notatie, lettertypen van de gebruiker, standaardapps (knop naar
  de instellingen).
- **Kruislings:** donker of licht, achtergrond, natuurlijk scrollen, herhaalsnelheid,
  lettertypen, 24-uursklok.
- **Bestanden:** Bureaublad, Documenten, Downloads, Afbeeldingen, Muziek, Films of Video's, plus
  andere mappen in de thuismap (geen verborgen mappen, geen Library, geen AppData). Bestanden die
  alleen in iCloud Drive, OneDrive of een andere cloud staan (Mac: `SF_DATALESS`; Windows:
  `FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS` of `OFFLINE`) NIET downloaden en niet meenemen: melden
  "staat al in iCloud/OneDrive". Apple Foto's-bibliotheek: Mac naar Mac als geheel; naar
  Windows de originelen. Samenvoegen met `Herstel::voeg_samen`.
- **Ontwikkelaar** (alleen tonen als het er is): shell-bestanden, `~/.ssh` (rechten 600
  behouden), `~/.gnupg`, `.gitconfig`, `~/.config`, npm, Homebrew (`brew bundle dump`, op het doel
  installeren als Homebrew er is, anders stap), globale npm-pakketten, pipx, cargo-installaties,
  ingelogde CLI's (gh, aws, gcloud, azure, docker, wrangler, vercel, railway, supabase, kubectl,
  Claude Code: configmappen plus hun sleutelhangeritems via stroom B's aanpak, of zelf als het
  bestanden zijn), kruislings vertaald naar de paden van het doel-OS waar dat bekend is.

### 4.4 Catalogus (stroom C)
- Gegenereerd uit de openbare Homebrew-cask-API (`https://formulae.brew.sh/api/cask.json`) en de
  winget-pakketbron (`microsoft/winget-pkgs` manifesten), gekoppeld op homepage-domein en naam,
  plus een handmatige lijst voor de top 300 die altijd klopt (Chrome, Slack, Zoom, Spotify,
  Office, Adobe, JetBrains, ...). Ook Mac App Store-id's waar bekend.
- `kern/data/catalogus.json` (gecomprimeerd mag) wordt meegebakken; `catalogus.rs` levert
  `zoek_mac`, `zoek_windows`, `op_sleutel` met de signaturen die er nu staan, snel (index bij
  eerste gebruik).

## 5. Bouwregels voor iedereen

- Rust 1.99.0 (staat vast). Eerst `export PATH="$HOME/.cargo/bin:$PATH"`. Cargo vanuit de
  werkmap-wortel.
- Controles: `cargo test -p verhuis-kern`, `cargo check -p verhuis-kern --target
  x86_64-pc-windows-gnu --tests`, `cargo clippy -p verhuis-kern --tests`.
- Echte Windows-code test je op GitHub Actions (`windows-latest`) in een eigen workflow
  `.github/workflows/<stroom>-*.yml`, met `workflow_dispatch` en push op je eigen tak. Repo:
  `abdullahaltun70/verhuis` (privé).
- Tests veranderen NOOIT het echte systeem van deze Mac: gebruik `Omgeving.thuis`,
  `Herstel.thuis`, `Herstel.programmas` op een tijdelijke map en `uitvoer::Opname`. Echte
  systeemproeven (sleutelhanger, defaults, installeren) alleen op een GitHub-runner, of op deze
  Mac in een eigen testsleutelhanger of een domeinnaam met voorvoegsel `nl.aaltun.verhuis.proef`
  die je na afloop opruimt.
- Nooit een pad uit `dirs::home_dir()` of een vaste `/Applications` in je logica: altijd uit
  `Omgeving` of `Herstel`. Paden voor Windows (`%APPDATA%` enz.) leid je af van `thuis`
  (`thuis/AppData/Roaming`).
- Geen `unwrap()` op gegevens van de gebruiker; een kapot bestand slaat dat ene ding over met een
  regel in de uitkomst. Geen paniek, geen afbreken van het geheel.
- Teksten voor de gebruiker: `Tekst::new(nl, en)`, kort, gewone woorden, geen lange streepjes,
  geen technische termen tenzij het onderdeel technisch is (Ontwikkelaar).
- Geheimen nooit in logboeken, foutmeldingen of tests met echte waarden.
- Elke stroom levert ten minste: een rondgangstest `scan -> inpakken (MapInpakker) ->
  neerzetten (Herstel op tijdelijke map)` per onderdeelsoort, voor elk OS-paar dat het domein
  ondersteunt (Mac-bronnen met nagemaakte mappen testen op de Mac, Windows-paden op de runner).

## 6. Brug tussen scherm en kern (Tauri-opdrachten)

Stroom U bouwt het scherm tegen deze opdrachten, met een nagemaakte versie (`app/src/proef/`)
zodat het scherm in een gewone browser te bekijken is. De dirigent koppelt ze aan `werk.rs`.
Alle namen precies zo. Fouten komen als `Tekst` (`{nl, en}`).

| Opdracht | Invoer | Uitvoer |
|---|---|---|
| `apparaat` | | `Apparaat` |
| `toegang` | | `{ volledige_schijftoegang: bool \| null }` (null op Windows) |
| `open_toegang` | | opent het juiste paneel van Systeeminstellingen |
| `herstart` | | start de app opnieuw |
| `scan` | | `{ apparaat, onderdelen: Onderdeel[] }`, seintjes `voortgang` |
| `draaiende_apps` | `{ namen: string[] }` | `string[]` (welke open zijn) |
| `sluit_apps` | `{ namen: string[] }` | `string[]` (welke nog open zijn) |
| `zoek_ontvangers` | | start zoeken; seintjes `ontvanger` `{id, naam, os, adres}` en `ontvanger_weg` `{id}` |
| `stop_zoeken` | | |
| `verstuur_direct` | `{ ontvanger: string, code: string, keuze: string[] }` (`ontvanger` is een id of "adres:poort") | klaar als alles verstuurd is; seintjes `voortgang` |
| `verstuur_internet` | `{ keuze: string[] }` | `{ code, qr_svg }` meteen; daarna seintjes `voortgang` en `verzonden` |
| `verstuur_bestand` | `{ keuze: string[], pad, wachtwoord }` | klaar als het bestand er staat; seintjes `voortgang` |
| `kies_opslaan` | `{ naam }` | pad of null |
| `kies_openen` | | pad of null |
| `ontvang_direct` | | `{ code, naam, adres }` meteen; daarna seintjes `verbonden` `{ van: Apparaat }`, `voortgang`, `ontvangen` `{ sessie }` |
| `ontvang_internet` | `{ code }` | `{ sessie }` als alles binnen is; seintjes `voortgang` |
| `ontvang_bestand` | `{ pad, wachtwoord }` | `{ sessie }`; seintjes `voortgang` |
| `ontvangst` | `{ sessie }` | `{ bron: Apparaat, onderdelen: Onderdeel[], sluit_eerst: string[], beheerder: bool }` (onderdelen uit `plan.json`, dekking voor dit OS staat in `naar_mac`/`naar_windows`) |
| `neerzetten` | `{ sessie, keuze: string[] }` | `Verslag`; seintjes `voortgang` |
| `terugdraaien` | `{ sessie }` | `{ fouten: string[] }` |
| `bewaar_verslag` | `{ sessie }` | pad van het verslag (html) |
| `annuleer` | | stopt wat er loopt |
| `open` | `{ adres }` | opent een adres of bestand met het systeem |

Seintje `voortgang` is `model::Voortgang`. Seintje `fout` is `Tekst` (iets ging mis tijdens een
lopende klus). `Verslag` is
`{ sessie, bron: Apparaat, doel: Apparaat, uitkomsten: Uitkomst[], handmatig: Stap[], seconden }`.
