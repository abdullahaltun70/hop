# Verslag stroom S (systeem, bestanden, ontwikkelaar)

Tak `s/s`. Code in `kern/src/platform/systeem/`,
tests in `kern/tests/s_*.rs`, workflows `.github/workflows/s-mac.yml` en `s-windows.yml` (niet gestart).

## Wat er is

| Bestand | Wat |
|---|---|
| `instellingen.rs` | catalogus per OS (domeinen en sleutels, registersleutels), scan, inpakken, neerzetten van `systeem.mac` en `systeem.win`, Dock herschrijven |
| `extra.rs` | achtergrond, lettertypen, tekstvervanging, inlogonderdelen, standaardbrowser (`systeem.achtergrond`, `.lettertypen`, `.tekstvervanging`, `.inlog`, `.browser`) |
| `kruis.rs` | vertaaltabel Mac en Windows |
| `defaults.rs` | `defaults export` lezen, per sleutel `defaults write <dom> <sleutel> '<xml-fragment>'`, tegen-opdracht = vorige waarde of `delete` |
| `register.rs` | HKCU lezen met één PowerShell-aanroep (JSON, UTF-8), schrijven met `reg add`, tegen-opdracht = vorige waarde of `reg delete` |
| `bestanden.rs` | persoonlijke mappen, Foto's-bibliotheek, OneDrive en iCloud Drive als melding (`bestanden.map`, `.foto`, `.info`) |
| `dev.rs` | shell, ssh, gpg, git, .config, npm, pipx, cargo, Homebrew, 17 CLI's (`dev.bestanden`) |
| `wolk.rs` | herkennen van cloudbestanden aan de vlag uit `lstat` (trait `Wolk`) |
| `gemeen.rs` | hulpjes (teksten, paden, base64, PowerShell, nieuwe mappen in het logboek) |

Onderdelen Mac: `systeem:dock`, `hoeken`, `trackpad`, `toetsenbord`, `uiterlijk`, `regio`, `finder`,
`schermafbeeldingen`, `achtergrond`, `lettertypen`, `tekstvervanging`, `inlogonderdelen`, `standaardbrowser`.
Windows: `systeem:uiterlijk`, `taakbalk`, `verkenner`, `muis`, `toetsenbord`, `regio`, `achtergrond`,
`lettertypen`, `inlogonderdelen`, `standaardbrowser`. Alleen wat er is (een domein zonder sleutels valt weg).

Kruislings (tabel in `kruis.rs`): donker of licht, natuurlijk scrollen, herhaalsnelheid en wachttijd,
24-uursklok; achtergrond en lettertypen (ttf, otf, ttc) als bestand; Films en Video's op elkaar.
Dock, taakbalk, Finder, Verkenner, hoeken, schermafbeeldingen, inlogonderdelen: eerlijk `Niet`.
Standaardbrowser: Mac laat het systeem vragen (AppKit via `osascript -l JavaScript`), Windows een
`Stap` naar `ms-settings:defaultapps`.

## Lijst voor stroom B: tokens van CLI's in de Mac-sleutelhanger

Staat ook in `meta.sleutelhanger` van het onderdeel (scan en inpakken). Ik lees of schrijf ze niet.

| Onderdeel | Dienst (service) | Account | Soort |
|---|---|---|---|
| `dev:cli:gh` | `gh:github.com` | GitHub-gebruikersnaam | algemeen wachtwoord |
| `dev:cli:docker` | label `Docker Credentials`, server = registeradres (bv. `index.docker.io`) | gebruikersnaam | internetwachtwoord (docker-credential-osxkeychain en Docker Desktop) |
| `dev:cli:supabase` | `Supabase CLI` | profielnaam (meestal `supabase`) | algemeen wachtwoord |
| `dev:cli:claude` | `Claude Code-credentials` | macOS-gebruikersnaam | algemeen wachtwoord |
| `dev:git` (geen meta) | git-credential-osxkeychain: server `github.com` enz., protocol https | gebruikersnaam | internetwachtwoord |
| `dev:ssh` (geen meta) | wachtzinnen van sleutels: label `SSH: /Users/<naam>/.ssh/<sleutel>` | sleutelpad | algemeen wachtwoord |

Zeker over gh, Supabase en Claude Code (zo staan ze in hun broncode of documentatie); Docker, git en
ssh zijn de gangbare plekken, niet op deze Mac nagekeken (er staan hier geen tokens gelezen).

## Getest en hoe

`cargo test -p verhuis-kern`: 42 tests groen (27 rondgangstests van stroom S plus unit-tests).
Windows-check en clippy zonder waarschuwingen in mijn bestanden. Alles met nagemaakte thuismappen
en `Opname`, Windows-bronnen nagebootst op de Mac (registeruitvoer als JSON).

- Systeem (`s_systeem.rs`): Dock Mac naar Mac (programma's naar het doel, wat er niet is valt weg
  en wordt gemeld, mappen naar de nieuwe thuismap, oude bladwijzer weg, ontbrekende sleutel wordt
  `delete`, tegen-opdrachten en terugdraaien); Finder met thuismap; trackpad met `-currentHost`;
  taakbalk Windows naar Windows; kruis Mac naar Windows en Windows naar Mac (uiterlijk,
  toetsenbord, regio, scrollen); achtergrond Mac naar Mac (terugdraaien zet Index.plist terug) en
  naar Windows; standaardachtergrond van macOS; lettertypen beide kanten met registratie;
  tekstvervanging als sleepbestand; inlogonderdelen; standaardbrowser.
- Bestanden (`s_bestanden.rs`): cloudbestand en cloudmap worden niet meegenomen en de cloudmap
  wordt niet eens ingelopen (eigen `Wolk` houdt bij waarnaar gevraagd is); geen Library, AppData of
  verborgen mappen; OneDrive alleen gemeld; samenvoegen en terugdraaien; Films naar Video's met
  namen die Windows niet toestaat; Foto's-bibliotheek nooit samengevoegd maar ernaast, en naar
  Windows alleen de originelen.
- Ontwikkelaar (`s_dev.rs`): ssh 600, 644 en 700 blijven ook als de bundel de rechten kwijtraakt
  (rechten staan in `meta`); bestaande `~/.ssh` krijgt 700 met `chmod` terug; Windows naar Mac
  wordt 600; Mac naar Windows krijgt `IgnoreUnknown UseKeychain` en `icacls`; git `osxkeychain`
  wordt `manager`; gh naar `AppData\Roaming\GitHub CLI`; `.config` zonder gh; Claude Code zonder
  rommel; npm met en zonder npm op het doel; Homebrew alleen kranen en formules (casks zijn van
  stroom A) met terugdraaien; cargo en pipx.
- Echt op deze Mac (`s_echt.rs`, `#[ignore]`): `defaults` schrijven, teruglezen, terugdraaien en
  opruimen op `nl.aaltun.verhuis.proef.s`, gewoon en `-currentHost`, met geneste waarden, data en
  tekens als `&`. Groen. Plus een alleen-lezen scan van de bouw-Mac: alle Mac-onderdelen herkend,
  in een kwart seconde.
  Echte Dock, trackpad en achtergrond van deze Mac zijn niet gewijzigd.

## Oude systemen (macOS 11 en nieuwer, Windows 10 vanaf 1809)

- Lezen wat er is: achtergrond uit `Index.plist` (macOS 14 en nieuwer) of uit
  `Dock/desktoppicture.db` (macOS 11 tot en met 13). Tekstvervanging met `hex()` in plaats van
  `sqlite3 -json` (die optie kent macOS 11 niet). `defaults export`, `/bin/zsh`, `osascript` met
  JavaScript en AppKit werken vanaf macOS 11, ook op Intel.
- Alleen schrijven wat het doel kent: `MAC_VANAF` (sleutels met een minimale macOS-versie) en
  `ALLEEN_WIN11` (uitlijning en knoppen van de taakbalk). Een overgeslagen sleutel staat met naam
  in de uitkomst. Een sleutel die `defaults` of `reg` weigert staat bij "Lukte niet".
- Knoppen gaan naar Systeeminstellingen (macOS 13 en nieuwer) of Systeemvoorkeuren (ouder).
  Standaardbrowser laten vragen kan pas vanaf macOS 12; daarvoor alleen de knop. Een
  standaardachtergrond van macOS 14 of nieuwer gaat niet naar een oudere Mac (eerlijke melding).
- Terugdraaien van de achtergrond: macOS 14 en nieuwer via Index.plist en WallpaperAgent, ouder via
  desktoppicture.db en de Dock.

## Hop

De app heet nu Hop. Mijn teksten voor gebruikers noemen de appnaam niet. De eigen mappen van Hop
(`~/Library/Application Support/Hop`, `%LOCALAPPDATA%\Hop`) gaan nooit mee: Library en AppData
vallen al buiten de persoonlijke mappen en buiten de ontwikkelaarsonderdelen.

## Op de runners gedraaid (28-11-2026)

- `s-mac.yml` op macOS 26.7 (run 46145889318): `defaults`-proef groen; echte scan (Dock 18
  programma's, trackpad, toetsenbord, regio, Finder, tekstvervanging, inlogonderdelen); Dock-grootte
  echt gezet en terug, trackpad echt gezet en terug, achtergrond echt gezet via AppKit en na
  terugdraaien weer de oorspronkelijke achtergrond (WallpaperAgent las Index.plist opnieuw).
- `s-windows.yml` op windows-latest (run 46146140310): register echt schrijven en lezen (€,
  DWord ffffffff, QWord, MultiString, Binary, ExpandString) en terugdraaien; achtergrond echt gezet met
  SystemParametersInfo en terug; vlag Offline herkend zonder lezen; `icacls` haalt overgeërfde
  rechten van de ssh-sleutel weg; echte scan herkent uiterlijk, taakbalk, verkenner, muis,
  toetsenbord, regio, achtergrond en Docker.
- De workflows draaien alleen de tests van stroom S. Een eerdere run viel om op `a_windows.rs`
  (stroom A, "minstens één programma"), niet op code van stroom S.
- Twee tests zijn alleen voor Unix: Mac-bestandsnamen met `:` en `CON` kunnen op Windows niet
  bestaan, en het verwachte Dock-pad is een Mac-pad.

## Niet getest, open punten, eerlijk wat niet kan

- Niet echt gedraaid: inlogonderdelen via Systeemgebeurtenissen, standaardbrowser-vraag,
  `brew bundle install`, npm/pipx/cargo installeren. De opdrachten zijn getest via `Opname`.
- Inlogonderdelen op de Mac lezen vraagt bij het inpakken om toestemming voor
  "Systeemgebeurtenissen" (Automatisering). Het contract heeft geen `Toestemming` voor
  Automatisering; daarom staat `vraagt` leeg. Voorstel aan de dirigent: `Toestemming::Automatisering`.
- Nieuwe mappen in het logboek: inmiddels in `herstel.rs` opgelost door de dirigent; mijn eigen
  omweg is weer weg.
- Scrollrichting Windows: `PrecisionTouchPad\ScrollDirection` 0 is standaard ("omlaag vegen schuift
  omhoog", gelijk aan natuurlijk scrollen op de Mac), ffffffff omgekeerd. Uit Microsoft-documentatie
  en forums; op een echt touchpad nog na te kijken.
- Uiterlijk en sommige toetsenbordinstellingen zijn op de Mac pas helemaal zichtbaar na opnieuw
  inloggen; dat staat in de uitkomst. Accentkleur gaat niet kruislings.
- Tekstvervanging: macOS bewaart ze in `~/Library/KeyboardServices/TextReplacements.db`
  (Core Data, gesynchroniseerd met iCloud). Erin schrijven is niet veilig; we zetten een
  `Tekstvervanging.plist` op het bureaublad dat je in Instellingen sleept (ondersteunde route),
  met een `Stap`. Met iCloud komen ze ook vanzelf. Naar Windows: kan niet.
- Taakbalk: vastgezette programma's gaan niet mee (alleen uitlijning en knoppen).
- Plekken op Windows van wrangler (`AppData\Roaming\xdg.config\.wrangler`) en vercel
  (`AppData\Roaming\xdg.data\com.vercel.cli`) zijn afgeleid uit hun bibliotheek voor mappen, niet
  op Windows nagekeken.
- Annuleren tijdens het inpakken van een grote map kan niet vanuit het filter (de `Inpakker` is
  dan al geleend); stroom K kan tussen onderdelen stoppen, `voeg_samen` stopt zelf wel.
- `iCloud Drive` met "Bureaublad en Documenten": opgehaalde (niet-dataless) bestanden gaan wel mee
  en kunnen op het doel ook via iCloud binnenkomen. `voeg_samen` slaat gelijke bestanden over.
- `dev:config` laat `raycast` en `zed` weg (programma's, stroom A). Overlap met stroom A bij andere
  mappen in `~/.config` is mogelijk; graag afstemmen.
- Na `defaults delete` van een proefdomein blijft macOS soms een leeg plist-bestand achterlaten; die
  van mij heb ik met de hand weggehaald.
