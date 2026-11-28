# Verslag stroom C (app-catalogus)

## Af
- `catalogus/genereer.py` en `catalogus/bronnen.py`: casks, winget-index en -manifesten, Mac App
  Store-id's, strenge koppeling, handmatige lijst met controle tegen de echte bronnen,
  `kern/data/catalogus.json.gz` (768 kB) met datum en aantallen. `catalogus/zoek.py` als hulp.
- `catalogus/handmatig.json`: 341 apps (eerste 50 op beide systemen; daarna cross-platform,
  alleen Mac met cask of App Store, alleen Windows met winget of Microsoft Store).
- `kern/src/catalogus.rs`: `zoek_mac`, `zoek_windows`, `op_sleutel` (signaturen ongewijzigd),
  plus nieuw `normaliseer_naam`, `stand()` en `ververs(&[u8])`. Indexen bij eerste gebruik
  (`OnceLock` met `RwLock`), verversen vervangt de catalogus; oude verwijzingen blijven geldig.
- `catalogus/OVERZICHT.md`: aantallen, drempel en waarom, draaien, 30 nagekeken steekproeven.
- Workflow `.github/workflows/c-catalogus.yml` (met de hand en bij push op s/c).

## Getest
- `kern/tests/c_catalogus.rs`: top 50 in beide richtingen (bundel-id, bestandsnaam, pad,
  winget-id ook in hoofdletters, weergavenaam, weergavenaam met versie en "(x64)"), de hele
  handmatige lijst, lastige namen ("Mozilla Firefox (x64 nl)", "Zoom Workplace",
  "7-Zip 24.08 (x64)", "Python 3.12.4 (64-bit)", "Microsoft 365 Apps for enterprise - en-us",
  ...), Mac-gevallen (Word, Pages, WhatsApp), kruislings, onbekend geeft None, grootte < 4 MB.
- `kern/tests/c_ververs.rs`: kapotte invoer geweigerd, gzip en gewone JSON, vervangt de inhoud.
- `kern/tests/c_laadtijd.rs`: release-bouw 26 ms laden (load 9,9), opzoeken ongeveer 0,1 µs.
- Proef met de 43 apps in `/Applications` van deze Mac (alleen lezen): 31 gevonden, alle juist.
- Handmatig nagelopen: 138 automatische koppelingen met afwijkende naam of domein via de
  uitgever, en 30 willekeurige. Geen foute.

- Windows-runner (workflow c-catalogus, run 46145948306, geslaagd): alle catalogustests groen,
  laden 90 ms; echte lijst van de runner 89 van 109 gevonden, alle juist; gemist zijn vooral
  runtimes. "PowerShell 7-x64" daarna toegevoegd aan de handmatige lijst.

## Niet getest
- App-bestand en bundel-id van een paar pakket-apps in de handmatige lijst (Adobe Creative
  Cloud, Acrobat Reader, TeamViewer, Google Drive) komen uit kennis, niet van een installatie.

## Open punten en opmerkingen
- De site (stroom K) moet voor `ververs` op https://hop.aaltun.nl/catalogus.json hetzelfde bestand serveren: `catalogus.json.gz` uit
  `kern/data/`, of uitgepakt als `catalogus.json`; beide werken.
- Casks voor lettertypen zitten erin (alle casks), maar doen niet mee aan koppelen.
- Office op Windows is één pakket: Word, Excel, PowerPoint, Outlook en OneNote van de Mac
  worden op Windows `Microsoft.Office`; andersom wordt Office de suite-cask `microsoft-office`.
- Telegram op de Mac (native) koppelt aan Telegram Desktop op Windows; de cask
  `telegram-desktop` blijft zonder Windows-kant.
