# Verslag stroom B: browsers, sleutels, wifi (Hop)

Stand: 28-11-2026. Tak `s/b`. Code in `kern/src/platform/browsers/`, tests in `kern/tests/b_*.rs`.

## Wat er is

| Onderdeel | Code | Bron | Doel |
|---|---|---|---|
| `browser:chrome`, `edge`, `brave`, `arc`, `vivaldi`, `opera`, `chromium` | `browser.chromium` | Mac, Windows | Mac, Windows |
| `browser:firefox`, `zen`, `librewolf`, `waterfox`, `floorp` | `browser.firefox` | Mac, Windows | Mac, Windows |
| `browser:safari` | `browser.safari` | Mac | Mac (alles), Windows (bladwijzers) |
| `sleutels:<cask>` (Slack, Discord, VS Code, Notion, ...) | `sleutels.app` | Mac, Windows | zelfde OS |
| `sleutels:cli-gh`, `cli-docker`, `cli-supabase`, `cli-claude`, `git`, `ssh` (onder `dev:*` van S) | `sleutels.sleutelhanger` | Mac | Mac; Claude Code ook naar Windows (bestand) |
| `sleutels:sleutelhanger` (de rest) | `sleutels.sleutelhanger` | Mac | Mac |
| `sleutels:referenties` | `sleutels.referenties` | Windows | Windows |
| `wifi` | `wifi` | Mac, Windows | Mac, Windows |

## Oude apparaten (macOS 11 en nieuwer ook Intel, Windows 10 1809 en nieuwer)

- Geen code die een nieuwe macOS of Windows vraagt: `security`, `networksetup`, `netsh`, DPAPI en
  CredEnumerate bestaan al op macOS 11 en Windows 10. Rust-code is niet aan de chip gebonden.
- Cookiedatabases van oudere Chrome (versie lager dan 24, zonder hostvoorvoegsel) gaan ongewijzigd
  mee; de nieuwe Chrome zet ze zelf om. Getest met versie 16 en 11.
- Chrome van voor versie 80 op Windows (geen `os_crypt`-sleutel, elke waarde rauwe DPAPI): op de
  bron maken we een sleutel en zetten we elke waarde om, zodat ze buiten dat apparaat leesbaar
  zijn. Getest naar Mac en naar Windows.
- Chrome zonder app-gebonden versleuteling (ouder dan 127, of met het beleid uit): v10, komt mee.
  Op de runner gemeten met het beleid `ApplicationBoundEncryptionEnabled` op 0.

## CLI-sleutels (afspraak met stroom S)

Elk een eigen onderdeel met `hoort_bij` op het onderdeel van S: gh (`gh:<host>`), Docker
(internetwachtwoord met label `Docker Credentials`), Supabase CLI, Claude Code
(`Claude Code-credentials`), git (internetwachtwoorden van git-credential-osxkeychain) en
ssh-wachtzinnen (label `SSH: <pad>`). Op het doel: oude thuismap in account en label wordt de
nieuwe, een account gelijk aan de oude gebruikersnaam wordt de nieuwe. Internetwachtwoorden
schrijven we met dezelfde server, protocol, poort en pad (gemeten met de echte `security` in een
testsleutelhanger). Naar Windows: Claude Code in `~/.claude/.credentials.json` (zo bewaart Claude
Code het daar); de rest krijgt de stap "Log opnieuw in: typ `gh auth login`" (of `docker login`,
`supabase login`, `ssh-add`).

## Gemeten op deze Mac (Chrome 158.0.8127.37, Zen)

1. **Chrome-formaat op de Mac, gemeten.** Chrome 158 schrijft cookies in `Default/Cookies`
   (niet `Network/Cookies` zoals op Windows), `meta.version` 24, met SHA-256 van de host vóór
   de waarde. Met een eigen `--user-data-dir` schrijft Chrome **"v11"** in plaats van "v10":
   AES-128-CBC zoals v10, maar met zout **"pepper"** in plaats van "saltysalt". In de bron van
   Chromium (`chrome/browser/browser_process_impl.cc`, `KeychainKeyProvider`) staat waarom: met een
   eigen gebruikersmap weigert Chrome v10 (bescherming tegen gegevensdieven die Chrome met een
   eigen map starten). Op de gewone profielmap blijft het v10 met "saltysalt". De code leest
   beide en schrijft op het doel v10 (instelbaar voor de proef).
2. **`--use-mock-keychain`** gebruikt het wachtwoord "mock_password" (gemeten: daarmee ontsleutelt
   ons eigen codepad het cookie dat Chrome 158 schreef).
3. **Echte rondgang Chrome** (`kern/tests/b_echte_chrome.sh`): Chrome zet een cookie via een
   lokaal servertje; onze code pakt het profiel in (SQLite via de backup-API, sleutel gelezen met
   de echte `security` uit een testsleutelhanger) en zet het neer in een tweede map; Chrome start
   daarop en stuurt het cookie mee (de server ziet `Cookie: verhuis=ingelogd-42`). Drie doelen,
   alle drie geslaagd:
   - A: doel zonder sleutel: wij zetten het wachtwoord terug via `security -i` (geheim als hex op
     stdin, niet in de opdrachtregel), met `-T` naar Chrome.
   - B: bron met een andere sleutel, doel heeft al een sleutel: wij zetten elk cookie om naar de
     sleutel van het doel. Chrome accepteert onze versleuteling.
   - D: alsof de bron Windows was (AES-256-GCM): omgezet naar het Mac-formaat, Chrome leest het.
4. **Toegangslijst** van een item dat wij met `-T "/Applications/Google Chrome.app"` schrijven
   (gemeten in een testsleutelhanger): de lijst bevat de codehandtekening van Chrome (team
   EQHXZ8M8AV), dus Chrome zelf mag het item lezen. Een item met `-T` is daarna voor `security`
   niet meer zonder vraag leesbaar (gemeten: er kwam een venster).
5. **Echte rondgang Zen** (`kern/tests/b_echte_firefox.sh`): Zen zet een cookie, onze code pakt
   het profiel in (cookies.sqlite met WAL via de backup-API) en zet het neer met een nieuwe
   `profiles.ini`; Zen start op het neergezette profiel en stuurt het cookie mee.

## Aangenomen, niet gemeten

- Dat Chrome op een **nieuwe Mac** het item dat wij schreven zonder vraag leest. De toegangslijst
  klopt (punt 4), maar moderne macOS heeft daarnaast een "partitielijst". In de testsleutelhanger
  stond geen partitie-regel. Kan het toch vragen, dan ziet de gebruiker één keer de vraag om zijn
  wachtwoord; daarvoor staat een stap in het verslag ("kies Altijd toestaan"). Niet te meten
  zonder de echte inlogsleutelhanger te veranderen; dat doen we hier niet.
- Dat Chrome op Windows onze **v10-waarden (AES-GCM)** nog leest naast v20. Volgens de bron van
  Chromium wel (v10 blijft leesbaar voor migratie). Moet op de runner (`b-windows.yml`).
- DPAPI, referentiebeheer en `netsh`: geschreven en gecompileerd voor Windows, met nagemaakte
  versies getest op de Mac. Echt draaien moet op de runner.
- Google-inlog: Chrome 158 heeft `Device Bound Sessions`; Google-sessies zijn aan een sleutel in de
  hardware gebonden. Daarom zegt de dekking bij elk OS-paar behalve Mac naar Mac "Sommige sites,
  zoals je Google-account, kunnen vragen om opnieuw in te loggen", en staat er een stap.

## Wat niet kan (en wat de gebruiker ziet)

- **v20 (app-gebonden, Chrome 127+ op Windows):** komt niet mee. Die cookies halen we weg zodat
  Chrome geen kapotte rijen tegenkomt. Tekst: "N inloggegevens waren aan het oude apparaat gebonden
  en kwamen niet mee" plus "Open Chrome en log opnieuw in waar dat gevraagd wordt. Zet
  synchronisatie aan".
- **Sleutel geweigerd op de bron** (de gebruiker klikt Weigeren): profiel gaat mee, inlog niet.
  Tekst: "Zonder de sleutel van het oude apparaat komen ingelogde sites en wachtwoorden niet mee".
- **Safari-wachtwoorden:** via iCloud-sleutelhanger, met knop naar de iCloud-instellingen; naar
  Windows: stap "installeer iCloud voor Windows".
- **Arc naar Windows, Safari naar Windows:** alleen bladwijzers, in de standaardbrowser (uit het
  register). Is dat een Chromium-browser: map "Uit Arc" of "Uit Safari" in de bladwijzerbalk.
  Anders: HTML-bestand in Documenten plus stap om het te importeren.
- **Electron-inlog kruislings** en **sleutelhanger/referenties kruislings:** `Dekking::Niet`,
  "log opnieuw in". Stond de app op het doel al gestart (eigen sleutel), dan overschrijven we
  niets: "log in de app opnieuw in".

## Ontwerpkeuzes die afwijken van de letter van SPEC 4.2

- **Ontsleutelen op het doel, met de sleutel van de bron.** SPEC zegt "ontsleutelen op de bron".
  Wij nemen de sleutel van de bron mee in de (versleutelde) bundel (`geheim.json`) en zetten op het
  doel om naar de sleutel en het formaat van het doel. Zelfde veiligheid (de bundel is versleuteld),
  maar één codepad voor alle vier OS-paren, en Mac naar Mac hoeft zo niets om te zetten: het
  wachtwoord gaat terug in de sleutelhanger. Uitzondering die wel op de bron moet: oude
  Windows-waarden zonder kop (rauwe DPAPI, van voor Chrome 80) worden op de bron omgezet naar v10.
- **Bestaande sleutel op het doel blijft staan.** Draaide de browser al op de nieuwe Mac, dan lezen
  we die sleutel (de Mac vraagt dan één keer) en zetten de cookies om. We overschrijven geen
  sleutelhangeritem, want het oude terugzetten zou het geheim op schijf vragen.
- **Sleutelhanger lezen en schrijven via `/usr/bin/security`**, niet via het Security-framework,
  zodat alles via de `Uitvoerder` gaat en testbaar is. Gevolg: de vraag van de Mac noemt
  "security" in plaats van "Verhuis". Generieke items die wij schrijven vertrouwen `security`
  zelf; CLI's die via `security` werken (gh, Claude Code) lezen ze zonder vraag. Apps die het
  framework zelf gebruiken vragen één keer.

## Windows-proeven die nog op de runner moeten (`.github/workflows/b-windows.yml`, niet gestart)

- Alle gewone tests op Windows.
- DPAPI echt (beschermen en terug) en referentiebeheer echt, plus of `cmdkey /delete:<doel>` (de
  tegen-opdracht bij terugdraaien) een generieke referentie weghaalt.
- Chrome op de runner: cookie zetten, inpakken, neerzetten in een tweede gebruikersmap, terug
  lezen. Laat ook zien of Chrome op Windows met een eigen map v20 schrijft (dan komt het cookie
  eerlijk niet mee, de stap meldt dat).
- Kruislings: de vastgelegde bundel van Chrome 158 op deze Mac (`kern/tests/b_data/mac-chrome`,
  wachtwoord "mock_password", geen echt geheim) neerzetten op Windows en het cookie in Chrome
  terug lezen. Dit is de proef of Chrome op Windows onze v10 met AES-GCM accepteert.
- `b-mac.yml`: dezelfde Chrome-proef als hier, op een verse Mac.

## Niet getest

- Wifi: niets echt gedraaid (vraagt beheerder op deze Mac; de runner heeft geen wifi). Of macOS
  bij het lezen als beheerder per netwerk nog een venster toont, is niet gemeten. De code raadt
  niets: zonder wachtwoord en zonder bekende soort slaat het doel het netwerk over met de melding
  "kies ze zelf in de wifi-lijst". Mac naar Mac met dezelfde Apple Account synchroniseert wifi
  ook via iCloud.
- Safari op een echte Mac (vraagt Volledige schijftoegang; Verhuis heeft die hier niet).
- Edge, Brave, Arc, Vivaldi, Opera, Chromium: zelfde code als Chrome, alleen paden en namen uit
  een tabel; niet met de echte browser gedraaid. Opera met het profiel in de wortel is alleen
  via de code ondersteund.
- Firefox zelf (alleen Zen, dezelfde motor en hetzelfde profielformaat). Of een verse
  Firefox-installatie zonder `[Install...]`-sectie ons profiel met `Default=1` kiest: aangenomen.
- Kruislings Chrome-profiel: `Secure Preferences` heeft controlewaarden die aan het apparaat
  gebonden zijn; Chrome kan daardoor enkele instellingen terugzetten. Niet gemeten.

## Open punten

- Electron-inlog op Windows schrijft de sleutel in `Local State` van de app. Dat bestand komt
  van stroom A; onze hersteller draait na AppGegevens (volgorde 3.4). Staat de map van de app er
  niet, dan slaan we over met een regel.
- `sleutels:<cask>` gebruikt de cask-token als sleutel (`hoort_bij: app:<cask>`), uit een tabel
  van 18 bekende apps; onbekende "<Naam> Safe Storage"-items krijgen `sleutels:<naam>` zonder
  `hoort_bij`.
- Standaardbrowser op een Mac-doel wordt niet bepaald (niet nodig: alleen Safari en Arc hebben
  geen tegenhanger, en die bestaan op de Mac).
