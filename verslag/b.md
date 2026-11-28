# Verslag stroom B: browsers, sleutels, wifi (Hop)

Stand: 28-11-2026. Tak `s/b`. Code in `kern/src/platform/browsers/`, tests in `kern/tests/b_*.rs`,
runnerproef in `.github/workflows/b-proef.yml` (vervangt b-mac.yml en b-windows.yml).
Laatste runs na samenvoegen met main: b-proef 46149112934 groen (alle vier jobs), alles.yml
46148698283 op `s/b`: alle tests van B groen op Mac en Windows (rood alleen door `k_direct` van K).

## Wat er is

| Onderdeel | Code | Bron | Doel |
|---|---|---|---|
| `browser:chrome`, `edge`, `brave`, `arc`, `vivaldi`, `opera`, `chromium` | `browser.chromium` | Mac, Windows | Mac, Windows |
| `browser:firefox`, `zen`, `librewolf`, `waterfox`, `floorp` | `browser.firefox` | Mac, Windows | Mac, Windows |
| `browser:safari` | `browser.safari` | Mac | Mac (alles), Windows (bladwijzers) |
| `sleutels:<cask>` (Slack, Discord, VS Code, Notion, ... 18 apps), `hoort_bij: app:<cask>` | `sleutels.app` | Mac, Windows | zelfde OS |
| `sleutels:cli-gh`, `cli-docker`, `cli-supabase`, `cli-claude`, `git`, `ssh` (onder `dev:*` van S) | `sleutels.sleutelhanger` | Mac | Mac; Claude Code ook naar Windows (bestand) |
| `sleutels:sleutelhanger` (de rest) | `sleutels.sleutelhanger` | Mac | Mac |
| `sleutels:referenties` | `sleutels.referenties` | Windows | Windows |
| `wifi` | `wifi` | Mac, Windows | Mac, Windows |

Arc voor Windows staat in een Store-pakketmap (`Packages/TheBrowserCompany.Arc_*/...`); is Arc
daar niet, dan gaan alleen de bladwijzers mee naar de standaardbrowser.

## Bewezen op de runners (runs 46148004638 en 46149112934, alles groen)

Elke proef: een browser zet via een lokaal servertje een nepcookie, Hop pakt het profiel in, zet het
neer in een andere gebruikersmap (of op het andere OS, de bundel gaat als artefact van job naar
job), de browser start daarop en de server ziet `Cookie: verhuis=ingelogd-42`.

| Paar | Chrome | Firefox |
|---|---|---|
| Mac naar Mac (macOS 26.7, Chrome 158.0.8127.37, Firefox 160.0.1) | ja, drie doelen: sleutel teruggezet, omgezet naar een bestaande sleutel, omgezet vanuit het Windows-formaat | ja |
| Windows naar Windows (Windows Server 2025, Chrome 158.0.8127.89) | ja, met en zonder app-gebonden versleuteling | ja |
| Mac naar Windows | ja (onze AES-GCM-waarden worden door Chrome op Windows gelezen) | ja |
| Windows naar Mac | ja (beide Windows-bundels) | ja |

Ook echt op Windows: DPAPI heen en terug, en referentiebeheer (CredWrite, CredRead, CredEnumerate)
met `cmdkey /delete:<doel>` als tegen-opdracht bij terugdraaien: het item is daarna weg.

## Gemeten op deze Mac en de runners

1. **Chrome met een eigen `--user-data-dir` op de Mac:** Chrome 158 schrijft "v11" (AES-128-CBC
   met zout "pepper") en weigert dan v10; Chrome 157 schrijft daar nog "v10" ("saltysalt").
   Bron: `chrome/browser/browser_process_impl.cc`. Op de gewone profielmap is het in beide v10.
   Hop schrijft op het doel v10 (de gewone map); de proeven meten de kop van de Chrome op het doel.
2. **Chrome op Windows met een eigen map** schreef v10, ook met app-gebonden versleuteling aan.
   v20 is dus niet op de runner gezien; die gevallen zijn alleen met nagemaakte gegevens getest.
3. `--use-mock-keychain` gebruikt het wachtwoord "mock_password".
4. Een item dat Hop schrijft met `-T "/Applications/Google Chrome.app"` krijgt de
   codehandtekening van Chrome (team EQHXZ8M8AV) in de toegangslijst.
5. `security -i` met internetwachtwoorden (server, protocol, poort, pad) schrijft en leest goed;
   een fout (dubbel item) geeft een andere code dan 0.

## Oude apparaten (macOS 11 en nieuwer ook Intel, Windows 10 1809 en nieuwer)

- Geen code die een nieuwe macOS of Windows vraagt: `security`, `networksetup`, `netsh`, DPAPI en
  CredEnumerate bestaan al op macOS 11 en Windows 10.
- Cookiedatabases van oudere Chrome (versie lager dan 24, zonder hostvoorvoegsel) gaan ongewijzigd
  mee; de nieuwe Chrome zet ze zelf om. Getest met versie 16 en 11.
- Chrome van voor versie 80 op Windows (geen `os_crypt`-sleutel, elke waarde rauwe DPAPI): op de
  bron maakt Hop een sleutel en zet elke waarde om. Getest naar Mac en naar Windows.
- Chrome zonder app-gebonden versleuteling (beleid `ApplicationBoundEncryptionEnabled` 0): op de
  runner bewezen.

## CLI-sleutels (afspraak met stroom S)

gh (`gh:<host>`), Docker (internetwachtwoord met label `Docker Credentials`), Supabase CLI,
Claude Code (`Claude Code-credentials`), git (internetwachtwoorden van git-credential-osxkeychain)
en ssh-wachtzinnen (label `SSH: <pad>`), elk een onderdeel met `hoort_bij` op het onderdeel van S.
Op het doel wordt de oude thuismap in account en label de nieuwe, en een account gelijk aan de oude
gebruikersnaam wordt de nieuwe. Naar Windows: Claude Code in `~/.claude/.credentials.json`; de rest
krijgt de stap "Log opnieuw in: typ `gh auth login`" (of `docker login`, `supabase login`, `ssh-add`).

## Ontwerpkeuzes die afwijken van de letter van SPEC 4.2

- **Ontsleutelen op het doel, met de sleutel van de bron.** De sleutel van de bron reist mee in de
  versleutelde bundel (`geheim.json`); het doel zet om naar zijn eigen sleutel en formaat. Zelfde
  veiligheid, één codepad voor de vier OS-paren, Mac naar Mac hoeft niets om te zetten. Alleen oude
  Windows-waarden (rauwe DPAPI) gaan al op de bron om.
- **Een bestaande sleutel op het doel blijft staan**; Hop leest hem (de Mac vraagt één keer) en
  zet de cookies om. Hop overschrijft geen sleutelhangeritems.
- **Sleutelhanger via `/usr/bin/security`**, zodat alles via de `Uitvoerder` loopt en testbaar is.
  De vraag van de Mac noemt daardoor "security". Items die Hop schrijft vertrouwen `security`; CLI's
  die via `security` werken (gh, Claude Code) lezen ze zonder vraag, andere apps vragen één keer.

## Aangenomen, niet gemeten

- Chrome op een nieuwe Mac leest het item dat Hop schreef zonder vraag. De toegangslijst klopt,
  maar de "partitielijst" van macOS is niet te meten zonder de echte inlogsleutelhanger te
  veranderen. Vraagt de Mac toch, dan ziet de gebruiker één keer de vraag; daar staat een stap voor.
- v20 (app-gebonden, gewone profielmap op Windows): komt niet mee, Hop haalt die cookies weg en meldt
  "N inloggegevens waren aan het oude apparaat gebonden". Alleen met nagemaakte gegevens getest.
- Google-sessies zijn aan de hardware gebonden (Chrome heeft `Device Bound Sessions`); daarom zegt de
  dekking bij elk paar behalve Mac naar Mac dat sommige sites om opnieuw inloggen vragen.
- Een verse Firefox zonder `[Install...]`-sectie kiest ons profiel met `Default=1`.

## Niet getest

- Wifi echt: vraagt een beheerder op deze Mac, de runners hebben geen wifi. Of macOS bij het lezen
  als beheerder per netwerk nog vraagt, is niet gemeten. De code raadt niets: zonder wachtwoord en
  zonder bekende soort slaat het doel het netwerk over met een melding.
- Safari echt (Hop heeft hier geen Volledige schijftoegang).
- Edge, Brave, Arc, Vivaldi, Opera met de echte browser: zelfde code als Chrome, andere paden.
- Kruislings Chrome-profiel: `Secure Preferences` heeft aan het apparaat gebonden controlewaarden;
  Chrome kan een paar instellingen terugzetten. Niet gemeten.

## Wat de gebruiker ziet als iets niet kan

- Sleutel geweigerd op de bron: "Zonder de sleutel van het oude apparaat komen ingelogde sites en
  wachtwoorden niet mee", plus "Open Chrome en log opnieuw in waar dat gevraagd wordt. Zet
  synchronisatie aan".
- Safari-wachtwoorden: via iCloud, knop naar de iCloud-instellingen; naar Windows "installeer
  iCloud voor Windows".
- Arc of Safari naar Windows: bladwijzers in de standaardbrowser (map "Uit Arc" of "Uit Safari"),
  of een HTML-bestand in Documenten met een stap om het te importeren.
- Electron-inlog en sleutelhanger kruislings: `Dekking::Niet`, "log opnieuw in". Draaide de app op
  het doel al: niets overschreven, "log in de app opnieuw in".

## Reparaties na samenvoegen met main (28-11)

- Wifi: de tijdelijke map had per proces één naam; twee taken tegelijk (in de tests: twee tests)
  gooiden elkaars map weg ("No such file" op de Mac, "Access is denied" op Windows). Nu met teller.
- Op Windows: een test hield de bundel open (Firefox), en `security -i` weigerde paden met een
  backslash (Mac-doel nagebootst op Windows). Beide waren al hersteld op `s/b`; geen fout in de
  hersteller zelf.
- De regel uit main "standaard uit bij meer dan vijf wachtwoordvragen" geldt nu per sleutelgroep.

## Open punten

- Electron-inlog op Windows schrijft de sleutel in `Local State` van de app; dat bestand komt van
  stroom A (onze hersteller draait na AppGegevens).
- De runnerproef start bij een codewijziging van stroom B op `s/b` (een workflow die nog niet op
  main staat kan niet met de hand gestart worden). Na samenvoegen kan de push-regel weg.
