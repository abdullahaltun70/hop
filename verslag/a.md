# Verslag stroom A (programma's en hun instellingen)

Stand 28-11-2026. Tak `s/a`. Alles onder `kern/src/platform/apps/`, tests `kern/tests/a_*.rs`,
workflow `.github/workflows/a-windows.yml` (staat klaar, NIET gestart).

## Wat er is

| Bestand | Wat |
|---|---|
| `mod.rs` | registratie, trait `Catalogus` (standaard `catalogus::zoek_*`), trait `Netwerk` (standaard `curl`), `Diensten`, `AppMeta`, `app_id`, verzamelaar |
| `mac.rs` | Mac-inventaris: `/Applications`, `~/Applications` en één niveau dieper; Info.plist, App Store (`_MASReceipt` en `kMDItemAppStoreAdamID` via `mdls`, anders iTunes-opzoekdienst bij inpakken), architectuur uit de Mach-O-kop, pictogram via `sips` (64 px, data-URL), app-groepen via `codesign`; parallel |
| `windows.rs` | Windows-inventaris: register (PowerShell, JSON), `winget list` (kolommen op de kop, in elke taal) en `winget export`; filter op systeemonderdelen, updates, runtimes, stuurprogramma's |
| `installeer_mac.rs` | cask vers van formulae.brew.sh, variant per macOS-versie en processor (`variations`, `supported_platforms`, `depends_on`), download met voortgang, sha256, bij `no_check` `codesign --verify` plus `spctl`, dmg (`hdiutil attach -nobrowse -readonly -mountpoint`), zip (`ditto -x -k`), tar, pkg als beheerdersstap, quarantaine-vlag, App Store (`mas` of knop), meegenomen bundel met architectuurcontrole |
| `installeer_win.rs` | `winget install --id ... -e --source winget|msstore --silent ...`, stond er al, geen winget: stap met de website; ongedaan maken via `winget uninstall` |
| `app.rs` | hersteller `app` |
| `gegevens.rs` | `appdata.mac` (defaults export/import met tegenopdracht, Application Support, Containers, Group Containers, zonder caches) en `appdata.win` (%APPDATA%, %LOCALAPPDATA%, niet de programmamap van Squirrel-apps) |
| `kruis.rs` | kruislings: VS Code, Cursor, VSCodium, Windsurf (instellingen, sneltoetsen omgezet, snippets, profielen, extensies via de opdrachtregel), JetBrains (nieuwste map per product), Zed (keymap omgezet), Sublime Text, Obsidian (kluispaden omgezet, losse kluizen gaan mee). Paden per OS in één tabel |

Id's: `app:<catalogussleutel>`, zonder treffer `app:<bundel-id in kleine letters>` (Mac) of
`app:<winget-id of naam>` (Windows), via `apps::app_id`. Gegevens: `appdata:<bundel-id>`,
`appdata:<sleutel>` (Windows), `appdata:vscode`, `appdata:jetbrains.<Product>`, enz.

## Getest en hoe

- `a_mac.rs` (nagemaakte thuis- en programmamap, MapInpakker, Herstel op tijdelijke map):
  Mac-app via catalogus uit dmg (met terugdraaien), verkeerde sha256 installeert niets, zip zonder
  controlegetal vraagt ondertekening, App Store-app (knop en `mas`), app zonder treffer (bundel gaat
  heel mee, Intel-doel weigert arm64, Windows-doel krijgt zoekknop), appdata Mac (met
  terugdraaien), en een ECHTE `defaults`-rondgang op domein `nl.aaltun.verhuis.proef.a<pid>` (opgeruimd).
- `a_kruis.rs`: Windows-app via winget met vastgelegde register- en winget-uitvoer (opname),
  appdata Windows, VS Code Mac naar Windows en Windows naar Mac, Obsidian Mac naar Windows,
  JetBrains en Zed Mac naar Windows, sneltoetsen omzetten.
- `a_cask.rs`: echte cask-JSON van 28-11 (vscode, itsycal, zoom, chrome) voor varianten, pkg,
  `no_check`, minimale macOS, alleen-Intel.
- `a_echt.rs` (met `--ignored`, op deze Mac gedraaid en geslaagd): echte installatie van
  `rectangle` (dmg, 4,7 s) en `maccy` (zip, 1,1 s) via onze eigen code in een TIJDELIJKE
  programmamap: download, sha256, koppelen en loskoppelen, handtekening van de neergezette app
  heel (`codesign --verify --deep --strict`), quarantaine-vlag erop, voortgang gemeld, daarna
  ongedaan gemaakt. Niets in /Applications. Plus een alleen-lezen scan van deze Mac: 44 apps en
  27 appdata in 1,1 s, alle apps met pictogram behalve één.
- Controles: `cargo test -p verhuis-kern` groen, Windows-check groen, clippy zonder waarschuwingen
  in mijn bestanden, streepjescontrole 0.

## Windows op de runner (groen, run 46145866927)

- `a-windows.yml` draait bij push op `s/a` (alleen bij wijzigingen in `kern/`) en met de hand.
- `a_mac`, `a_kruis`, `a_cask` slagen ook op Windows.
- `a_windows.rs`: echte inventaris, 44 programma's waarvan 37 met winget-id, in 3,8 s (was 12 s:
  register, `winget list` en `winget export` lopen nu tegelijk). Namen en id's zonder versie,
  geen onderhoudsdiensten, frameworks of App Installer. Echte `winget install jqlang.jq` via onze
  hersteller, daarna ongedaan gemaakt.
- De code -1978335212 (0x8A150014) na ongedaan maken komt van de controle `winget list` daarna:
  "geen geïnstalleerd pakket gevonden", dus het verwijderen werkte. Geen fout.
- Gevonden en hersteld: de voortgangsdraaier van winget laat een regel met alleen spaties achter
  die als streepjesregel telde, waardoor niets herkend werd (de run van de dirigent, 46144902007,
  draaide nog op de code van daarvoor).

## Oude apparaten

- macOS 11: `codesign --xml` bestaat daar niet; terugval op `--entitlements :-` (getest met opname,
  Intel-bron met macOS 11.7).
- Windows 10: winget kan ontbreken (dan alleen het register, programma's met een link), en een oude
  winget kent `--disable-interactivity` niet (dan nog een keer zonder). Beide getest met opname.
- Hop zelf (`nl.aaltun.hop`, en "Hop" in het Windows-register) staat niet in de inventaris.

## Niet getest of niet gedaan

- `.pkg`-installatie echt (vraagt beheerder): alleen dat de stap klaarstaat.
- Een echte cask met `no_check` (Chrome is groot): alleen met opname.
- `mas install` echt; iTunes-opzoekdienst echt.
- Een echte Mac met macOS 11 (geen runner beschikbaar; macos-runners zijn nieuwer).
- Containers en Group Containers worden zonder Volledige schijftoegang niet gemeten (dat geeft
  een systeemvraag): grootte 0, dus ook een enorme container (Docker-schijf) staat dan standaard aan.
- App-groepen die meerdere apps delen (Office) gaan mee met de eerste app die ze noemt.
- Kruislings omzetten van sneltoetsen is eenvoudig: cmd wordt ctrl en andersom.

## Open punten voor anderen

- `Herstel::voeg_samen` legt de doelmap die het zelf aanmaakt niet vast, en `plaats`/`schrijf`
  de oudermappen niet: na Ongedaan maken blijven lege mappen staan. Ik los dat in mijn module op
  met `apps::leg_nieuwe_map_vast`; voor andere stromen geldt het ook (contract, dirigent).
- Stroom B: Zen (Firefox-familie) en Arc horen bij browsers; ik sla hun app-gegevens over. Als B
  Zen niet doet, valt het profiel weg. App-id's voor `hoort_bij` via `apps::app_id`.
- Stroom C: tot de catalogus gevuld is valt alles terug op bundel (Mac) of winget-herkenning (Windows).
