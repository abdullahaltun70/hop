# Verslag stroom E: eindproef van een hele verhuizing

Tak `s/e2e`, werkmap `/Users/prive/Prive/Verhuis-worktrees/e2e`. Workflow `.github/workflows/e2e.yml`
(draait bij een push van `s/e2e` die `kern/**` raakt, of met de hand).

## Wat er staat

| Bestand | Wat |
|---|---|
| `kern/examples/e2e.rs` | Standen `oud <map>`, `nieuw internet\|bestand <code-of-bestand> <map>`, `terug <map>`. Alleen publieke functies van `werk` (`apparaat`, `omgeving`, `scan`, `verstuur_bestand`, `verstuur_internet`, `ontvang_*`, `ontvangst`, `Doel::echt`, `neerzetten`, `bewaar_verslag`, `terugdraaien`), met `platform::verzamelaars()` en `platform::herstellers()`. Elke externe opdracht loopt via `Begrensd`: zoals `Echt`, met een tijdgrens (`E2E_GRENS`, 300 s) en een logregel, zodat een systeemvraag die niemand beantwoordt zichtbaar wordt in plaats van de job te laten hangen. Schrijft `keuze.json`, `verslag.json`, `ontvangst.json`, `opdrachten.json`, `terug.json` en het html-verslag. |
| `kern/tests/e_e2e/e2e.py` | `bereid` (oude runner: nepgegevens), `voor` (nieuwe runner: stand vastleggen), `na` (nakijken), `terug` (nakijken na terugdraaien). |
| `kern/tests/e_naden.rs` | Een test per gevonden naadfout. |
| `.github/workflows/e2e.yml` | `mac-oud` en `win-oud` versturen elk via internet (relay `hop-site.a-altun70.workers.dev`) en via een `.hop`-bestand; code en bestand gaan als artefact naar vier nieuwe jobs. Mac naar Mac en Windows naar Windows via internet, Mac naar Windows en Windows naar Mac via het bestand. Elke job hooguit 25 minuten. |

## Nepgegevens (voorbereiding op de oude runner)

- Documents: twee bestanden, een in een map met spaties en accenten in de naam ("café crème déjà vu.txt"),
  een twee mappen diep. Desktop: een bestand met accent en 3 MB uit een vaste reeks.
- Chrome en Firefox: een cookie `verhuis=ingelogd-42` op een servertje op 127.0.0.1 (aanpak van b-proef),
  in het gewone profiel (Mac: Chrome met venster, want zonder venster gebruikt Chrome een tijdelijk profiel).
- git-config (`user.name`, `user.email`, een alias), nep-ssh-sleutel `~/.ssh/id_hopproef` (600) met `.pub`
  en een `Host hop-proef` in `~/.ssh/config`, VS Code `settings.json` met drie instellingen.
- Systeem: donker uiterlijk en natuurlijk scrollen UIT (de standaard is aan, zo is te zien dat het overkomt).
- KeePassXC geïnstalleerd (Mac `brew install --cask`, Windows `choco`), zodat er een programma vers
  geïnstalleerd moet worden; Firefox staat er al.
- Mac: de Chrome-sleutel ("mock_password", zoals `--use-mock-keychain`) met `-A` in de inlogsleutelhanger,
  zodat Hop hem zonder vraag leest. Windows: beleid `ApplicationBoundEncryptionEnabled` 0, zie "Eerlijk".

## Keuze op de oude runner

Alles wat standaard aan staat, behalve:
- onderdelen die Beheerder, Volledige schijftoegang of de sleutelhanger vragen (niemand beantwoordt die
  vraag op een runner), met als uitzondering `browser:chrome` (sleutel zonder vraag leesbaar, zie boven);
- programma's buiten `app:keepassxc,app:firefox` en app-gegevens van andere programma's;
- persoonlijke mappen buiten Documents en Desktop (de thuismap van een runner bevat zijn werkmappen);
- `dev:homebrew`, `dev:npm`, `dev:pipx`, `dev:cargo`, `dev:config`, `dev:cli:*` (honderden pakketten van de
  runner; dat installeren past niet in een job) en `sleutels:*` (het referentiebeheer van de runner: de repo
  is openbaar, dus niets van de runner zelf in een artefact).

Mac-bron (run 2): 20 onderdelen, 18 MB. Windows-bron: 18 onderdelen, 20 MB. Bestand 10 en 11 MB,
internet 6 en 8 seconden.

## Wat er per paar is nagekeken

Op het doel, na het neerzetten: elk bestand met dezelfde inhoud (sha256), git-config, ssh-sleutel en
`.pub` gelijk, rechten 600 (Mac) of alleen jij, SYSTEM en Administrators (Windows, icacls), `Host hop-proef`
in de ssh-config, VS Code-instellingen, donker uiterlijk, natuurlijk scrollen uit, KeePassXC geïnstalleerd,
Chrome en Firefox sturen het cookie mee naar 127.0.0.1, en geen `mislukt` in het verslag.
Na terugdraaien: niets niet gelukt, de bestanden weg, ssh, git, VS Code, systeem, Firefox-profielen en
KeePassXC zoals voor het neerzetten, en Chrome stuurt het cookie niet meer.

| Paar | Route | Run 4 (46152428252), eindstand |
|---|---|---|
| Mac naar Mac | internet | 17 van 17 en 15 van 15 controles goed. 18 gelukt, 1 deels (tekstvervanging: zelf het bestand in de lijst slepen, zo ontworpen), 1 overgeslagen (Firefox stond er al). |
| Windows naar Windows | internet | 17 van 17 en 15 van 15. 17 gelukt, 1 overgeslagen (Firefox). |
| Mac naar Windows | bestand | 17 van 17 en 15 van 15. 11 gelukt, 9 overgeslagen (Mac-instellingen zonder Windows-tegenhanger: Dock, hoeken, toetsenbord, regio, Finder, schermafbeeldingen, tekstvervanging, inlogonderdelen; Firefox stond er al). |
| Windows naar Mac | bestand | 17 van 17 en 15 van 15. 14 gelukt, 4 overgeslagen (taakbalk, Verkenner, inlogonderdelen; Firefox). |

## Gevonden en gerepareerd

| # | Fout | Waar | Commit |
|---|---|---|---|
| 1 | KeePassXC installeren op de Mac mislukte: "tar: Unrecognized archive format". Een schijfkopie met bzip2-blokken (UDBZ) begint met "BZh" en werd als tar herkend voordat het koly-blok aan het eind bekeken werd. Geldt voor elke cask met zo'n dmg. | `platform/apps/installeer_mac.rs` (`container_van`) | `2624754` |
| 2 | Safari stond aan op een Mac waar Safari nooit gebruikt was (map bestaat, bestanden niet) en mislukte dan bij het inpakken met "geef Hop Volledige schijftoegang". Nu: alle bestanden afwezig betekent geen onderdeel. | `platform/browsers/safari.rs` | `8d0fa65` |
| 3 | Terugdraaien telde een tegen-opdracht met een foutcode als gelukt: "0 regels niet gelukt" terwijl KeePassXC op Windows bleef staan. `werk::terugdraaien_in` telt nu ook foutcodes (`herstel.rs` is bevroren). | `werk.rs` | `6d7cf35` |
| 4 | `winget uninstall` bij terugdraaien stopte op een verse Windows met 0x8A150042. Nu met dezelfde `--source` als bij installeren, `--accept-source-agreements` en `--disable-interactivity`. | `platform/apps/installeer_win.rs` | `03f3083` |

Tests: `kern/tests/e_naden.rs` (1, 2, 3) en `kern/tests/a_kruis.rs` (4). `cargo test -p verhuis-kern`,
de Windows-check en clippy blijven groen.

Ook gevonden, in de proef zelf (geen fout van Hop): `firefox.exe` op Windows keert meteen terug; de proef
wacht nu met `--wait-for-browser` (`dd15aef`).

## Open

- Terugdraaien terwijl Firefox of Chrome nog open staat: een browser die daarna afsluit, schrijft zijn
  bestanden opnieuw (gezien in run 3, door de proef veroorzaakt). Hop vraagt bij terugdraaien niet om
  browsers te sluiten zoals bij neerzetten (`sluit_eerst`). Niet gerepareerd: buiten deze proef, voor stroom K/U.
- `E2E_MAG_MISLUKKEN` en `E2E_ZACHT` zijn leeg: niets hoeft verklaard te worden.

## Eerlijk: wat deze proef niet laat zien

- **Sleutelhanger op de Mac.** Op een runner beantwoordt niemand een vraag van de sleutelhanger. De proef
  zet daarom de Chrome-sleutel vooraf met `-A` neer en start Chrome met `--use-mock-keychain`. Het pad
  waarin Hop zelf de sleutel met `-T Chrome` terugzet en Chrome bij de eerste start "Altijd toestaan" vraagt
  (de stap die Hop dan in het verslag zet), is niet doorlopen; stroom B bewees dat met testsleutelhangers.
  `sleutels:*` (generieke items, Electron-inlog) en wifi (beheerder) zijn niet meegenomen.
- **Chrome op Windows met app-gebonden versleuteling (v20).** De proef zet het beleid uit, anders komen
  cookies van Windows nergens mee (SPEC 4.2, staat eerlijk in het verslag van Hop). Met het beleid aan is
  niet gemeten.
- **Beheerdersstappen en Volledige schijftoegang** kwamen in deze keuze niet voor; de gezamenlijke
  wachtwoordvraag is dus niet echt gezien.
- **Pakketten van ontwikkelaars** (Homebrew, npm, pipx, cargo) en CLI-configuraties zijn overgeslagen.
- Het systeem is nagekeken in de instellingen zelf (defaults, register), niet op het scherm.

## Runs

| Run | Commit | Uitkomst |
|---|---|---|
| 46150336595 | `10edd68` | Bronnen groen; Windows naar Windows groen; de andere drie rood door fout 1 (Mac-doelen) en 2 (Mac-bron). Al het andere kwam over en terugdraaien werkte. |
| 46151265339 | `e222af4` | Alle zes jobs groen. Fout 3 en 4 gezien in het log van het terugdraaien op Windows (de controle keek toen nog niet naar KeePassXC). |
| 46151908765 | `e7dde75` | Fout 3 en 4 opgelost: `winget uninstall` geeft code 0 en KeePassXC is na terugdraaien weg op beide Windows-doelen. Vijf jobs groen; Mac naar Windows rood op `profiles.ini` van Firefox die na terugdraaien weer bestond. Oorzaak in de proef zelf: `firefox.exe` op Windows is een starter die meteen terugkeert, de browser sloot pas na het terugdraaien af en schreef het bestand opnieuw (in run 2 viel de timing goed uit). Proef wacht nu met `--wait-for-browser` en tot er geen `firefox.exe` meer draait. |
| 46152428252 | `dd15aef` | **Alle zes jobs groen.** Per paar 17 van 17 controles na het neerzetten en 15 van 15 na terugdraaien, 0 mislukt in het verslag, 0 regels niet teruggedraaid, geen opdracht over de tijdgrens. |
