# Verslag stroom U: het scherm en de app-schil

Stand 28-11-2026: af volgens de opdracht. Tak `s/u`. De app heet **Hop** (besluit van de eigenaar, na het
eerste proefbeeld): productnaam Hop, bundel-id `nl.aaltun.hop`, bestanden eindigen op `.hop`, het programma
zelf heet `hop`. De crate- en mapnamen (`verhuis-app`, `verhuis-kern`) zijn gebleven.

## Wat er staat

| Pad | Wat |
|---|---|
| `app/src/` | Het scherm: vanilla TypeScript met Vite, eigen hulpje `ui.ts` (geen framework) |
| `app/src/schermen/` | `welkom`, `overzicht`, `oud` (toegang, route, code, bestand, voorbereiden, versturen, verzonden), `nieuw` (ontvangen, internetcode, openbestand, binnenkomen, watkomt, neerzetten), `klaar` (verslag, teruggezet) |
| `app/src/delen/` | Groepen met dozen, codes, voortgang, sluitblok, wachtwoordveld, pictogrammen en tekeningen |
| `app/src/verloop.ts`, `staat.ts`, `kader.ts` | Wat er gebeurt bij elke stap, de stand, en het vaste deel van het venster (titelbalk, de rit, voet, vraagvenster) |
| `app/src/teksten.ts`, `taal.ts` | Alle teksten in het Nederlands en Engels; getallen, groottes en tijd in gewone woorden |
| `app/src/model.ts`, `brug.ts` | De vormen uit `kern/src/model.rs` en SPEC 6, en de echte brug naar Tauri |
| `app/src/proef/` | De nagemaakte kern (`kern.ts`, `gegevens.ts`) en de sprong naar één scherm (`sprong.ts`) |
| `app/src-tauri/` | De schil: Tauri 2, "Hop", `nl.aaltun.hop`, 1.0.0, pictogrammen, `opdrachten.rs` met stubs |
| `app/gereedschap/` | `schermen.mjs` (doorloopt alles en maakt de schermfoto's), `vel.sh` (overzichtsvellen), `pictogram.mjs`, `proefbeeld.mjs` |
| `app/schermen/` | 113 schermfoto's (111 uit de proefstand, 2 van de echte app op een runner); `app/proefbeeld/` het proefbeeld |
| `.github/workflows/u-app.yml` | Bouwt scherm en schil op Windows en de Mac, start de echte app en maakt een schermfoto van het venster |

## Zo draai je het

```
cd app && npm install
npm run dev            # proefstand op http://localhost:5310
npm run build          # tsc en vite, uitvoer in app/dist
npm run schermen       # doorloopt het hele verloop en ververst app/schermen (vraagt npm run dev
                       # en HOP_PLAYWRIGHT=<map van Playwright>; die zit niet in package.json)
cargo check -p verhuis-app                                   # vanuit de wortel, na npm run build
cargo check -p verhuis-app --target x86_64-pc-windows-gnu
```

Proefstand, adresparameters: `?rol=oud|nieuw`, `?doel=windows`, `?fout=code|zoeken|sluiten|sturen|terug`,
`?taal=nl|en`, `?thema=licht|donker`, `?toegang=ja`, `?snel=1`, `?bevries=0.42`, `?wacht=1`,
`?schil=mac|windows` (titelbalk zoals in de echte app), `?scherm=klaar|watkomt`.

## Schermenlijst (nummers zijn de bestandsnamen in `app/schermen/`)

Oud apparaat: 01 welkom, 02 toegang, 03 scannen, 04 overzicht, 05 overzicht open (browsers, programma's),
06 overzicht naar Windows, 07 route (ook met adres intypen), 08 code (leeg, ingevuld, fout, ander systeem dan gedacht),
09 voorbereiden (programma's sluiten, bleef open, alles dicht, sleutelhanger en beheerder vooraf),
10 versturen (ook stoppen en afgebroken), 11 verzonden, 12 versturen via internet met code en QR,
13 verzonden via internet, 14 bestand, 15 verzonden als bestand.

Nieuw apparaat: 20 ontvangen (zes cijfers), 21 binnenkomen, 22 wat er komt (ook open en op Windows),
23 neerzetten (ook gestopt), 24 klaar (ook open, bewaard, op Windows), 25 ongedaan maken (vraag),
26 teruggezet (ook met wat niet lukte), 27 internetcode (ook fout), 28 bestand openen, 30 titelbalk Mac en Windows.

Varianten: alles in licht en donker in het Nederlands; een selectie in het Engels en bij een smal venster (720 bij 620).
40 is de echte app op een runner (Windows en Mac), niet de proefstand.

## Keuzes in de vormgeving

- **Beeld: een verhuisdag.** Saliegroene grond, karton voor de dozen, plakbandgeel voor de ene knop die telt.
  Geen crème met schreefletter en terracotta, geen bijna-zwart met gifgroen.
- **De doos is het ene terugkerende teken.** De zeven groepen zijn zeven dozen met een opdruk; bovenin staat
  "de rit" (waar je bent, wat nog komt) met een doosje bij de huidige stap; over de voortgangsbalk rijdt een doosje;
  bij versturen staan de dozen op een rij en krijgen ze een vink als ze weg zijn; het app-pictogram is dezelfde doos.
- **Letters:** Aleo (koppen, een vriendelijke blokschreef) en Atkinson Hyperlegible Next (lezen, gemaakt door het
  Braille Institute voor maximale leesbaarheid). Atkinson heeft alleen een nul met een streep, en die leest als
  een Ø. Daarom komen alle cijfers uit Aleo (`Hop Cijfers` in `stijl/basis.css`, een `unicode-range` op 0 tot 9):
  een gewone nul, in elke tekst, zonder dat er iets aan de schermen hoeft te veranderen. Aleo heeft geen cijfers
  van gelijke breedte; waar een getal oploopt (procent, hoeveel, snelheid, tellers) zet `vasteCijfers` in `ui.ts`
  elk cijfer in een vakje van vaste breedte, zodat er niets verspringt.
- **Rustig voor de oma, compleet voor de kenner.** Alles staat aan; één hoofdknop per scherm; een doos openklappen
  toont elk onderdeel met schakelaar, uitleg en dekking. Instellingen en "blijft ingelogd" hangen als vinkjes onder
  hun programma.
- **Veilig voelen.** Op elk scherm staat wat er met dit apparaat gebeurt ("er wordt niets veranderd of gewist").
  Bij een stopvraag heeft de veilige keuze de nadruk; alleen ongedaan maken is rood.
- **Eerlijke voortgang.** Procent, hoeveel van hoeveel, snelheid en resterende tijd uit echte metingen (venster van
  acht seconden); "wordt berekend" zolang het nog niet te zeggen is.
- **Toegankelijk.** Alles met Tab, Enter en spatie; zichtbare focusrand; schakelaars met `role="switch"` en een naam;
  voortgang als `progressbar`; stille omroep voor schermlezers bij een nieuw scherm en elke 25 procent; minder beweging
  als het systeem daarom vraagt; licht en donker naar het systeem.

## Wat de dirigent moet koppelen

1. **`app/src-tauri/src/opdrachten.rs`**: alle 23 opdrachten uit SPEC 6 staan er als stub, met de juiste namen en
   invoer. Echt zijn alleen `apparaat` (minimaal, zodat het venster de goede titelbalk kiest: vervangen door de kern)
   en `herstart` (`app.restart()`). De uitvoertypen (`Scan`, `Internetcode`, `Wachtcode`, `Sessie`, `Ontvangst`,
   `Verslag`, `Terug`) staan lokaal in dat bestand: vervang ze door de typen van de kern.
2. **Seintjes** met `app.emit`: `voortgang`, `fout`, `ontvanger`, `ontvanger_weg`, `verzonden`, `verbonden`, `ontvangen`.
3. **Voor `open`, `kies_opslaan`, `kies_openen`** is een plugin of crate nodig (opener, dialog); die staan nog niet in
   `Cargo.toml`. Voeg dan ook de permissies toe in `capabilities/default.json` als het een Tauri-plugin wordt.
4. **Wat het scherm van de kern verwacht** (staat niet allemaal in SPEC 6):
   - `voortgang` bij versturen, ontvangen en een bestand maken: `gedaan` en `totaal` in bytes over het geheel.
     Bij neerzetten: één seintje per onderdeel met `onderdeel` gezet; het scherm telt zelf per groep.
   - Een verkeerde code bij `verstuur_direct`: afwijzen met een `Tekst` vóór er bytes verstuurd zijn. Het scherm
     gaat dan terug naar de cijfers en toont die tekst. Een fout daarna toont "Het versturen is gestopt".
   - `verstuur_internet` geeft meteen `{code, qr_svg}`; een fout daarna komt als seintje `fout`, klaar als `verzonden`.
   - `annuleer`: de lopende opdracht mag afwijzen of gewoon eindigen; het scherm negeert beide na een stop.
     Bij `neerzetten` gaat het scherm na een stop naar "wat er komt" (als de opdracht afwijst) of naar het
     verslag (als hij een `Verslag` teruggeeft).
   - Nieuwe code na drie foute pogingen: het scherm luistert naar een extra seintje `nieuwe_code` `{code}`.
     Zonder dat seintje blijft de oude code in beeld.
   - `herstart`: het scherm onthoudt in `localStorage` dat de gebruiker op het oude apparaat bezig was en gaat
     na de herstart meteen door naar het overzicht.
   - `Onderdeel.icoon` als data-URL; ontbreekt het, dan tekent het scherm een lettertegel.
5. **Tauri-versies staan vast** in `app/src-tauri/Cargo.toml` (tauri 2.11.5 met runtime 2.11.3, runtime-wry 2.11.4,
   utils 2.9.3, macros en codegen 2.6.3, build 2.6.3) en `@tauri-apps/api` en `cli` op `~2.11.0`. Zonder die vaste
   regels kiest Cargo de runtime van 2.12 erbij en bouwt `tauri` niet. Bij het samenvoegen van `Cargo.lock`: de
   regels in `Cargo.toml` laten staan, dan komt het goed, ook als de lock opnieuw wordt gemaakt.
6. `cargo check -p verhuis-app` vraagt dat `app/dist` bestaat (`npm run build`), anders faalt `generate_context!`.

## Getest, en hoe

- `npm run build` slaagt (tsc streng, geen waarschuwingen).
- `gereedschap/schermen.mjs` klikt het hele verloop echt door in vier varianten, zonder één consolefout:
  oud via direct, internet en bestand; verkeerde code; geen ontvanger gevonden en adres intypen; programma dat open
  blijft; afgebroken verbinding en opnieuw; stoppen bij versturen, ontvangen en neerzetten; nieuw via de zes cijfers,
  internetcode (eerst fout) en bestand; neerzetten; verslag bewaren; ongedaan maken (ook met wat niet lukte) en
  opnieuw neerzetten; taal wisselen; Tab en Enter op het eerste scherm.
- Alle schermfoto's zelf bekeken op afgekapte tekst, overlap, contrast en lege plekken, en verbeterd waar nodig.
- `cargo check -p verhuis-app` en `--target x86_64-pc-windows-gnu` slagen; `cargo clippy -p verhuis-app` zonder
  waarschuwingen in de schil.

- **De echte app is gestart op een runner**, op Windows en op de Mac (workflow `u-app`, run 46149321879,
  geslaagd). De schermfoto's staan in `app/schermen/40-echte-app-windows.png` en `40-echte-app-mac.png`: eigen
  titelbalk met de drie knoppen op Windows, de drie Mac-knoppen op de hoogte van het merk, het scherm uit
  `app/dist` met de eigen letters, taal naar het systeem. De hoogte van de Mac-knoppen is daar gemeten en
  bijgesteld (`trafficLightPosition` y 25: het midden van de knoppen ligt op y min 2, de balk is 46 hoog).

## Niet getest

- De echte app is niet op deze Mac gestart (de Mac is gedeeld) en er is niet in geklikt: slepen aan de
  titelbalk en de vensterknoppen op Windows zijn niet bediend, en de stubs geven na Welkom een foutmelding.
- Geen schermlezer gebruikt; de namen en rollen zijn nagekeken in de code, niet beluisterd.
- De gereedschapsscripts vragen een Playwright van buiten (`HOP_PLAYWRIGHT`); ze draaien niet op een runner.
  In de eerste commits stond daar het pad van de npx-cache van deze Mac; daar staat niets persoonlijks in.

## Open punten en wat buiten de opdracht viel

- SPEC 6 mist een seintje voor de nieuwe code na drie fouten (zie hierboven, `nieuwe_code`).
- SPEC 6 zegt niet in welke eenheid `voortgang.gedaan` telt; zie de aannames hierboven.
- Het doel-OS is op het overzicht nog niet bekend. Het scherm vraagt het daar licht ("Mijn nieuwe apparaat is
  een Mac of Windows-pc", mag leeg blijven) en neemt het over van de gekozen ontvanger. Blijkt dat een ander
  systeem, dan zegt het codescherm hoeveel onderdelen achterblijven.
- Onderdelen die niet naar het doel kunnen, of die Volledige schijftoegang missen, stuurt het scherm niet mee
  (ze staan uit en zijn niet aan te zetten). Wil de kern ze toch krijgen: `kanMee` in `app/src/staat.ts`.
- Ondertekenen, bijwerken en de bundel (dmg, installer) zijn niet ingericht; `bundle.targets` staat op `all`.
- In de commitregel staat het model dat het werk deed (Fable 5.2), niet de naam uit het afsprakenblad.
- De proefgegevens zijn verzonnen (iMac, MacBook Air en Laptop "van Sara"); er staan geen echte namen, paden
  of sleutels in het scherm, de proefkern of de schermfoto's.
- De internetcode: wie een O, I of L typt krijgt 0 of 1 (Crockford kent die letters niet). De kern hoort dat
  ook te doen, voor codes die op een andere manier binnenkomen.
