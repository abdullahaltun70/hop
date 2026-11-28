# Verslag stroom B: browsers, sleutels, wifi

Stand: 28-11-2026. Tak `s/b`. Code in `kern/src/platform/browsers/`, tests in `kern/tests/b_*.rs`.

## Wat er is

| Onderdeel | Code | Bron | Doel |
|---|---|---|---|
| `browser:chrome`, `edge`, `brave`, `arc`, `vivaldi`, `opera`, `chromium` | `browser.chromium` | Mac, Windows | Mac, Windows |
| `browser:firefox`, `zen`, `librewolf`, `waterfox`, `floorp` | `browser.firefox` | Mac, Windows | Mac, Windows |
| `browser:safari` | `browser.safari` | Mac | Mac (alles), Windows (bladwijzers) |
| `sleutels:<cask>` (Slack, Discord, VS Code, Notion, ...) | `sleutels.app` | Mac, Windows | zelfde OS |
| `sleutels:sleutelhanger` | `sleutels.sleutelhanger` | Mac | Mac |
| `sleutels:referenties` | `sleutels.referenties` | Windows | Windows |
| `wifi` | `wifi` | Mac, Windows | Mac, Windows |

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

## Open punten

(wordt bijgewerkt)
