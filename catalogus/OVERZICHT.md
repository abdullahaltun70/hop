# Catalogus: overzicht

De catalogus zegt welke app welke is en waar je hem officieel installeert: op de Mac via een
Homebrew-cask of de Mac App Store, op Windows via winget of de Microsoft Store, met de koppeling
tussen beide. Gegenereerd op 2026-11-28.

## Aantallen

| | aantal |
|---|---|
| Apps in de catalogus | 22.526 |
| Homebrew-casks (zonder verouderde en uitgeschakelde) | 6.939 |
| winget-pakketten | 16.584 |
| Handmatige lijst | 341 |
| Automatisch gekoppeld (cask met winget) | 818 |
| Gekoppeld in totaal (Mac en Windows, inclusief handmatig) | 1.032 |
| Met Mac App Store-id | 380 |
| Met Microsoft Store-id | 14 |
| Bestandsgrootte `kern/data/catalogus.json.gz` | 768 kB (3,7 MB uitgepakt) |
| Laden in een release-bouw (uitpakken en indexeren) | 26 ms, onder belasting (load 9,9) |
| Opzoeken | ongeveer 0,1 microseconde |

## Draaien

Vanuit de repo-wortel, met alleen de standaardbibliotheek van Python 3:

```
python3 -I catalogus/genereer.py --cache ~/.cache/hop-catalogus          # met cache
python3 -I catalogus/genereer.py --cache ~/.cache/hop-catalogus --vers   # alles vers
```

Het script haalt op:

1. `https://formulae.brew.sh/api/cask.json` (ongeveer 20 MB);
2. `https://cdn.winget.microsoft.com/cache/source.msix` en `source2.msix` (samen 27 MB, zip met
   een SQLite-index; v2 geeft de laatste versie per pakket, v1 het pad naar het manifest);
3. per winget-pakket het samengevoegde manifest van de laatste versie van dezelfde CDN, voor
   homepage, uitgever en de weergavenamen uit `AppsAndFeaturesEntries` (16.584 kleine bestanden,
   24 tegelijk; de eerste keer ongeveer drie minuten, daarna alleen wat veranderd is);
4. Mac App Store-id's per bundel-id via `https://itunes.apple.com/lookup` (50 per keer, met
   pauze; de eerste keer ongeveer zeven minuten);
5. ter controle de Microsoft Store-id's uit de handmatige lijst via
   `https://storeedgefd.dsx.mp.microsoft.com/v9.0/packageManifests/<id>`.

Daarna schrijft het `kern/data/catalogus.json.gz` en `<cache>/verslag.json` (alle koppelingen en
eventuele fouten). Een fout in de handmatige lijst (cask, winget-id, Store-id of App Store-id die
niet bestaat) laat het script met code 1 eindigen. `catalogus/zoek.py <term>` zoekt casks en
winget-pakketten op, handig bij het bijwerken van `handmatig.json`.

Een nieuwere catalogus kan de app later laden met `catalogus::ververs(&bytes)` (gzip of gewone
JSON, zelfde formaat).

## Hoe er gekoppeld wordt (de drempel)

Een cask en een winget-pakket worden alleen automatisch gekoppeld als alles hieronder klopt:

1. **Naam:** na normaliseren (kleine letters, zonder wat tussen haakjes staat, zonder versie,
   architectuur en taalcode, alleen letters en cijfers) is een naam van de cask (naam of
   app-bestand) gelijk aan een naam van het winget-pakket (naam, pakketnaam of weergavenaam).
   Een voorgevoegde uitgever mag wegvallen ("Microsoft Visual Studio Code" is "Visual Studio Code").
2. **Domein:** het domein van de cask-homepage is gelijk aan het domein van de PackageUrl of
   PublisherUrl van het winget-pakket. Bij GitHub, GitLab, SourceForge en dergelijke telt
   eigenaar plus project, bij `*.github.io` en vergelijkbare het subdomein. Bij domeinen met
   veel producten (microsoft.com, google.com, apple.com, adobe.com, jetbrains.com, mozilla.org,
   ...) alleen de PackageUrl, niet het domein van de uitgever.
3. **Variant:** dezelfde variantwoorden (beta, nightly, dev, canary, insiders, preview, esr,
   portable, ...). Firefox wordt nooit Firefox Nightly.
4. **Eenduidig:** blijven er meer winget-pakketten over, dan alleen het id waarvan alle andere een
   verlenging zijn (Mozilla.Firefox boven Mozilla.Firefox.nl en Mozilla.Firefox.MSIX); anders
   geen koppeling. Een winget-pakket hoort bij hooguit één cask-familie.

Waarom zo streng: een verkeerde app installeren is erger dan geen. Zonder koppeling krijgt de
gebruiker een stap met de website van de maker. De handmatige lijst gaat altijd voor.

Bij opzoeken in de kern geldt dezelfde lijn. Een bundel-id, app-bestand of weergavenaam die bij
meer dan één app hoort, kiest eerst de handmatige lijst, dan een automatische koppeling, dan de
stam (cask zonder `@`, of het kortste winget-id waarvan de rest een verlenging is), en anders
niets. Een bundel-id hoort bij de cask-familie met het meeste bewijs (quit of signal, launchctl,
pkgutil, voorkeur- en containerpaden, en of het id op de naam lijkt), met een voorsprong van
minstens 2 punten; zo is `com.google.Chrome` van Chrome en niet van een omzetter die Chrome
afsluit, en vallen gedeelde updaters (`com.microsoft.autoupdate2`, Keystone) weg.

## Gecontroleerd

- Alle 818 automatische koppelingen waarvan de naam niet exact gelijk is of het domein alleen via
  de uitgever klopt (ongeveer 140) zijn met de hand nagelopen: geen foute gevonden.
- De apps in `/Applications` van deze Mac (43): 31 gevonden; elke app die een cask of App
  Store-id heeft, wijst naar de juiste. Niet gevonden: eigen apps, Safari en TestFlight (horen bij
  macOS), en apps die geen cask hebben.
- Elk id in de handmatige lijst is tegen de echte bron gecontroleerd door `genereer.py`.
- Een echte Windows-machine (GitHub-runner `windows-latest`, workflow `c-catalogus`, 28-11):
  van 109 regels uit "Apps en onderdelen" en `winget export` 89 gevonden, alle juist (onder meer
  "7-Zip 26.06 (x64)", "Mozilla Firefox (x64 en-US)", "Unity Hub 3.22.6", "R for Windows 4.6.2").
  Niet gevonden: vooral runtimes en onderdelen van Visual Studio en SQL Server, die stroom A
  toch weglaat. "PowerShell 7-x64" staat sindsdien in de handmatige lijst. Laden op de runner:
  90 ms in een release-bouw.

### 30 steekproeven uit de automatische koppelingen

Willekeurig getrokken (vaste seed 20261128), elk nagekeken op naam, maker en homepage. Alle 30 kloppen.

| cask | naam | homepage cask | winget | naam winget | homepage winget |
|---|---|---|---|---|---|
| adlock | AdLock | adlock.com | AdLock.AdLock | AdLock | adlock.com/adlock-for-windows |
| ares-emulator | ares | ares-emu.net | ares-emulator.ares | ares | ares-emu.net |
| aw-edid-editor | AW EDID Editor | analogway.com | AnalogWay.EdidEditor | AW EDID Editor | analogway.com |
| cad-assistant | CAD Assistant | opencascade.com | OpenCascade.CADAssistant | CAD Assistant | opencascade.com |
| cadcraft | CADCraft | github.com/storytold/cadcraft | ArtCraft.CadCraft | CADCraft | github.com/storytold/cadcraft |
| clawd-on-desk | Clawd on Desk | github.com/rullerzhou-afk/clawd-on-desk | rullerzhou-afk.clawd-on-desk | Clawd on Desk | idem |
| cmake-app | CMake | cmake.org | Kitware.CMake | CMake | cmake.org |
| empoche | Empoche | empoche.com | Empoche.Empoche | Empoche | empoche.com |
| freelens | Freelens | freelens.app | Freelensapp.Freelens | Freelens | github.com/freelensapp (uitgever freelens.app) |
| gamemaker | GameMaker | gamemaker.io | YoYoGames.GameMaker.Studio.2 | GameMaker | gamemaker.io |
| grok-bot | Grok Bot | x.ai/bot | xAI.GrokBot | Grok Bot | x.ai/bot |
| linphone | Linphone | linphone.org | BelledonneCommunications.Linphone | Linphone | linphone.org |
| lm-studio-bionic | LM Studio Bionic | lmstudio.ai | ElementLabs.Bionic | Bionic | lmstudio.ai |
| mendeley-reference-manager | Mendeley Reference Manager | mendeley.com | Elsevier.MendeleyReferenceManager | Mendeley Reference Manager | mendeley.com |
| mgba-app | mGBA | mgba.io | JeffreyPfau.mGBA | mGBA | mgba.io |
| mongodb-compass-isolated-edition | MongoDB Compass Isolated | mongodb.com | MongoDB.Compass.Isolated | MongoDB Compass Isolated Edition | mongodb.com |
| nvidia-nsight-compute | NVIDIA Nsight Compute | developer.nvidia.com | Nvidia.Nsight.Compute | Nsight Compute | developer.nvidia.com |
| opencpn | OpenCPN | opencpn.org | OpenCPN.OpenCPN | OpenCPN | opencpn.org |
| openwhispr | OpenWhispr | github.com/OpenWhispr/openwhispr | OpenWhispr.OpenWhispr | OpenWhispr | idem |
| pokemon-tcg-live | Pokemon Trading Card Game Live | tcg.pokemon.com | ThePokemonCompany.PokemonTCGLive | Pokemon Trading Card Game Live | tcg.pokemon.com |
| psysonic | Psysonic | psysonic.de | Psychotoxical.Psysonic | Psysonic | psysonic.de |
| scratch | Scratch | scratch.mit.edu | MITMediaLab.Scratch.3 | Scratch 3 | scratch.mit.edu |
| soulseek | Soulseek | slsknet.org | Soulseek.SoulseekQt | SoulseekQt | slsknet.org |
| splashtop-business | Splashtop Business | splashtop.com | Splashtop.SplashtopBusiness | Splashtop Business | splashtop.com |
| studio-3t | Studio 3T | studio3t.com | 3TSoftwareLabs.Studio3T | Studio 3T | studio3t.com |
| thinlinc-client | ThinLinc | cendio.com | Cendio.ThinLincClient | ThinLinc client | cendio.com |
| tunnelbear | TunnelBear | tunnelbear.com | TunnelBear.TunnelBear | TunnelBear | tunnelbear.com |
| upload-remote | Upload Remote | ntwind.com | ntwind.UploadRemote | Upload Remote | ntwind.com |
| vesta | VESTA | jp-minerals.org | KoichiMomma.VESTA | VESTA | jp-minerals.org |
| wox | Wox | github.com/Wox-launcher/Wox | Wox.Wox | Wox | idem |

## Niet gecontroleerd

- Bestandsnaam en bundel-id van Adobe Creative Cloud (`Creative Cloud.app`,
  `com.adobe.acc.AdobeCreativeCloud`) en een paar andere pakket-apps uit de handmatige lijst
  komen uit kennis, niet van een echte installatie.

## Formaat van het gegevensbestand

`{"versie":1, "datum", "bronnen", "aantallen", "apps":[...]}` met per app korte velden:
`s` sleutel, `n` naam, `h` homepage, `p` rang (2 handmatig, 1 automatisch gekoppeld, 0 de rest),
`c` cask, `m` Mac App Store-id, `a` app-bestanden, `b` bundel-ids, `w` winget-id, `st`
Microsoft Store-id, `wn` weergavenamen, `ws` Windows-kant gedeeld met een regel die voorgaat
(Word en Excel delen Microsoft.Office met de Office-regel). Lege velden ontbreken. Sleutels: de
cask-token, anders `winget:<id>`, `msstore:<id>` of een vaste sleutel uit de handmatige lijst.
