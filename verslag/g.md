# Verslag stroom G: beweging, Over Hop en bijwerken (ronde 2)

Stand 28-11-2026. Tak `r2/g`. Alleen `app/src`, `app/gereedschap`, `app/schermen`, `app/proefbeeld` en dit verslag
zijn aangeraakt; `app/src-tauri`, `kern/` en `site/` niet.

## Wat er staat

| Pad | Wat |
|---|---|
| `app/src/beweging.ts` | De afspraken en het gereedschap: `speel`, `boog` (een sprong), `loopOp` (tellers), `schuifMee` (meegroeien na een herbouw), `tijdlijn`, `rustig()` |
| `app/src/stijl/beweging.css` | Alle beweging in de opmaak, met onderaan de regels voor "minder beweging" en de stille proefstand |
| `app/src/delen/hop.ts` | De doos die op Welkom van het oude naar het nieuwe apparaat springt |
| `app/src/delen/feest.ts` | Het moment Klaar: een handvol spullen springt uit de doos |
| `app/src/wijzigingen.json` | Wat er per versie nieuw is, in het Nederlands en Engels (ook bedoeld voor de site) |
| `app/src/bijwerken.ts` | Versie, zoeken naar een nieuwe versie (bij de start en elke zes uur), bijwerken, "net bijgewerkt" |
| `app/src/delen/overhop.ts` | Eén venster in drie gedaanten: Over Hop, de nieuwe versie, Bijgewerkt |
| `app/gereedschap/film.mjs` | Neemt de proefstand op met Playwright en maakt er met ffmpeg een mp4 van |
| `app/gereedschap/vite.proef.mjs` | Proefserver op een eigen poort (5330), ook als `node_modules` een koppeling is |
| `app/proefbeeld/animatie-welkom.mp4` | Welkom: oud vol, nieuw leeg, inpakken, de sprong, uitpakken, twee gelijke schermen (vervangt animatie-proef.mp4) |
| `app/proefbeeld/animatie-verloop.mp4` | Het hele verloop, eerst oud, dan nieuw, met de definitieve beweging |
| `app/proefbeeld/animatie-bijwerken.mp4` | Het pilletje, wat er nieuw is, bijwerken, opnieuw openen, Bijgewerkt en Over Hop |

## Wat er beweegt, en waarom

De bewegingstaal is de hop: dozen en vinkjes komen met een klein boogje of een veertje aan, zoals een doos die
wordt neergezet. Tekst schuift alleen. Drie vormen, vast in `beweging.ts` en `beweging.css`: zacht (aankomen), veer
(een klein beetje doorschieten) en weg (vertrekken).

- **Van scherm naar scherm.** De richting volgt het verloop: vooruit komt van rechts, terug van links, hetzelfde
  scherm opnieuw komt rustig omhoog (`PLEK` in `kader.ts`). Het oude blad gaat als schim weg in 130 ms; het nieuwe
  staat er meteen en is meteen te bedienen. De delen van een blad komen kort na elkaar binnen.
- **De rit bovenin.** Het doosje hopt naar de volgende halte; de halte die gehaald is krijgt een tikje. Tijdens
  versturen, ontvangen en neerzetten huppelt het doosje op zijn plek.
- **Welkom** (herzien op 28-11 na de proef). De twee tekeningen vertellen het verhaal: het oude apparaat begint
  vol (zes tegels in groen, geel en paars), het nieuwe begint leeg (dezelfde zes plekken, gestreept). De doos pakt
  van elke tegel een kopie in, en het oude scherm blijft vol: Hop wist niets. De doos springt naar het nieuwe
  apparaat en daar vullen de plekken zich één voor één met dezelfde tegel op dezelfde plek, elk met een plop.
  Eindbeeld: twee gelijke, volle schermen. Na een pauze van ongeveer drie seconden begint het rustig opnieuw
  (ronde van 8,4 seconden); het stopt als het venster niet in beeld is. De tekening in de opmaak is het eindbeeld:
  dat zie je bij "minder beweging" en op schermfoto's. De maten staan in `TEKENING` in `delen/iconen.ts`.
- **Overzicht en "Dit is aangekomen".** De zeven dozen komen na elkaar binnen en landen met een veertje; de som in
  de voet telt op.
- **Groepen uitklappen.** De groep groeit zichtbaar mee en de groepen eronder schuiven op, zonder schokken
  (`schuifMee`: de opmaak staat al goed, alleen transform en clip-path bewegen). De rijen komen na elkaar in beeld.
  Dichtklappen: een kopie van de inhoud rolt op onder de kop terwijl de groepen eronder omhoog schuiven. In het
  verslag op Klaar (de lijst "Wat er is neergezet") schuiven de groepen eronder mee, maar rolt de inhoud niet op.
- **Schakelaars, vinkjes en knoppen.** Het bolletje schuift met een veertje naar zijn nieuwe stand, ook als een
  groepsschakelaar tien rijen tegelijk omzet. Knoppen, kaarten en vinkjes geven een tikje terug bij indrukken.
- **Voortgang.** Het doosje huppelt over de weg en er lopen lichte strepen mee, zodat je ook bij een trage
  verbinding ziet dat het leeft. Onder de balk wipt de doos van de groep die nu gaat; wie weg is krijgt een vink
  met een plopje. Bij neerzetten hetzelfde per rij.
- **Tellers.** De som op het overzicht en op "Dit is aangekomen", de cijfers in de uitslag op Klaar. Getallen staan in vakjes van vaste
  breedte, er verspringt niets.
- **De zes cijfers.** Verschijnen rustig, een voor een. Een nieuwe code na drie foute pogingen ook. Bij typen geeft
  elk vakje een tikje; een foute code schudt even.
- **Gevonden apparaten** komen met een hupje in de lijst.
- **Klaar.** De doos komt neer, de vink komt uit de doos omhoog, een handvol tegels en stukjes plakband springt
  mee omhoog en valt weer (één worp van ruim een seconde, geen regen over het scherm), de balk groeit en de cijfers
  lopen op. Is er niets gelukt, dan blijft de worp weg. "Alles is verstuurd" op het oude apparaat is kleiner: de
  doos komt neer en de vink plopt.
- **Vensters** (de vraag, Over Hop, bijwerken) komen met een klein veertje; de achtergrond vervaagt.

### Afspraken die overal gelden

- Alleen `transform` en `opacity` bewegen. Uitzonderingen zonder nieuwe opmaak: `clip-path` bij het meegroeien van
  een groep, en kleur bij schakelaars en bij aanwijzen. De voortgangsbalken gebruikten `width` en `left`; dat is
  omgezet naar `transform`.
- Niets wacht op een animatie. Het nieuwe scherm staat er direct; de schim heeft geen knoppen, geen id's en geen
  `data-focus`. Een wijziging tijdens een binnenkomst breekt de binnenkomst af (klasse `komt` gaat weg).
- **Minder beweging** (`prefers-reduced-motion`): geen verplaatsing. Schermen en vensters vervagen rustig, tellers
  staan meteen goed, geen hop, geen worp, de balken verspringen in stappen.
- **`?snel=1` en `?stil=1`** in de proefstand zetten alle beweging uit (klasse `stil` op de wortel). Daardoor tonen
  de schermfoto's altijd de eindstand.

## Over Hop, Wat is er nieuw en bijwerken

- In de titelbalk staat naast het taalknopje een knop Over Hop (i in een cirkel). Het venster toont het
  versienummer, één zin over de app, "Zoek naar een nieuwe versie", de lijst per versie (nieuwste bovenaan, alleen
  versies tot en met de huidige) en de weg naar hop.aaltun.nl en de broncode.
- Bij de start (na 2,5 seconde) en daarna elke zes uur roept de app `zoek_update` aan. Is er een nieuwe versie, dan
  verschijnt een rustig pilletje "Nieuwe versie" in de titelbalk. Een klik opent "Wat is er nieuw in 1.1.0" met de
  punten en de knop "Bijwerken en opnieuw openen", met voortgang in bytes.
- **Nooit storen.** Loopt er iets (scannen, versturen, ontvangen, neerzetten, terugzetten, programma's sluiten, een
  code controleren: `erLooptIets()` in `staat.ts`), dan is er geen pilletje, wacht het zesuurlijkse zoeken tot het
  rustig is, en staat de knop Bijwerken uit met de regel "Bijwerken kan zodra je verhuizing klaar is". Begint er
  iets terwijl het venster open staat, dan gaat de knop alsnog uit.
- Tijdens het ophalen sluit Escape het venster niet. Mislukt het, dan staat er een melding en kan het opnieuw.
- Na een update toont de app één keer "Bijgewerkt naar 1.1.0" met de punten. De app onthoudt de laatst gestarte
  versie in `localStorage` (`hop.versie`); is de huidige versie nieuwer, dan verschijnt het venster.

## Proefstanden (adresparameters, bovenop die uit verslag U)

`?update=ja` (er is een nieuwe versie, bijwerken lukt), `?update=fout` (bijwerken breekt halverwege af),
`?update=klaar` (net bijgewerkt), `?paneel=over|update` (open meteen dat venster), `?tempo=0.5` (het nagemaakte
werk sneller, de beweging gewoon), `?stil=1` (geen beweging, gewone snelheid). `?snel=1` zet nu ook de beweging uit.

```
cd app
./node_modules/.bin/vite --config gereedschap/vite.proef.mjs        # proefserver op 5330
export HOP_BASIS=http://localhost:5330/ HOP_PLAYWRIGHT=<map van Playwright> HOP_FFMPEG=<pad naar ffmpeg>
node gereedschap/schermen.mjs            # doorloopt alles, ververst app/schermen
node gereedschap/film.mjs welkom         # proefbeeld/animatie-welkom.mp4
node gereedschap/film.mjs verloop        # proefbeeld/animatie-verloop.mp4
node gereedschap/film.mjs bijwerken      # proefbeeld/animatie-bijwerken.mp4
node gereedschap/film.mjs proef rustig   # dezelfde film met "minder beweging"
```

## Wat de dirigent moet weten

1. **Drie opdrachten en één seintje erbij**, zoals afgesproken. De vormen staan in `app/src/model.ts`:
   - `versie_info` geeft `{ versie }`. Ontbreekt de opdracht, dan neemt het scherm de nieuwste versie uit
     `wijzigingen.json`.
   - `zoek_update` geeft `{ versie, datum, punten } | null`. Het scherm vergelijkt zelf nog of `versie` echt nieuwer
     is dan de draaiende versie. Een fout (geen internet) blijft stil; over zes uur weer.
   - `installeer_update`: klaar als de nieuwe versie is neergezet; daarna start de schil zelf opnieuw. Het scherm
     toont dan "Gelukt. Hop gaat nu opnieuw open." en doet verder niets. Afwijzen met een `Tekst` toont die tekst.
   - Seintje `update_voortgang` `{ gedaan, totaal }` in bytes. Bij `gedaan >= totaal` wisselt de regel van "wordt
     opgehaald" naar "wordt neergezet".
2. **De links** in Over Hop gaan via de bestaande opdracht `open` met een webadres (`https://hop.aaltun.nl` en
   `https://github.com/abdullahaltun70/hop`). De schil moet dat dus ook voor webadressen doen.
3. **Versienummer.** `app/package.json` en de schil staan nog op 1.0.0; ik heb ze niet aangeraakt. In de echte app
   komt het nummer uit `versie_info`.
4. **`wijzigingen.json`**: de tekst bij "certificaten en uitleg over passkeys" is algemeen gehouden ("Certificaten
   gaan mee, en Hop legt uit wat je met passkeys doet"), omdat ik niet weet wat er precies gebouwd wordt. Pas hem
   aan als het anders uitvalt. De datum van 1.0.0 staat op 2026-11-28; klopt die niet, dan daar aanpassen.
5. **"Bijgewerkt" na de eerste update.** Versie 1.0.0 bewaarde geen versienummer. Wie van 1.0.0 naar 1.1.0 gaat
   (met de hand, want 1.0.0 kan zichzelf niet bijwerken) ziet het venster dus niet; vanaf 1.1.0 werkt het.
6. **Samenvoegen.** Gewijzigd in gedeelde bestanden: `kader.ts` (overgang, titelbalk, haak `binnen` en veld
   `bezig` op `Beeld`), `staat.ts` (`scanBezig`, `erLooptIets`), `verloop.ts` (de scan zet `staat.scanBezig`),
   `model.ts`, `teksten.ts` (blok "Over Hop"), `main.ts`, `proef/kern.ts`, `delen/groepen.ts`, `delen/voortgang.ts`,
   `delen/code.ts`, `delen/iconen.ts` (de tekeningen hebben benoemde delen), `schermen/*`. In `basis.css` zijn de
   oude binnenkomst en de oude regel voor minder beweging weg; die staan nu in `beweging.css`.
7. **Vite.** `vite.config.ts` is niet aangeraakt. Staat `node_modules` als koppeling buiten de map, dan geeft de
   gewone proefserver 403 op de letterbestanden; `gereedschap/vite.proef.mjs` lost dat op.

## Getest, en hoe

- `npm run build` slaagt (tsc streng, geen waarschuwingen).
- `gereedschap/schermen.mjs` klikt het hele verloop door in vier varianten (licht, donker, Engels, smal), zonder
  consolefouten. Nieuw daarin: Over Hop met het toetsenbord (terug-Tab naar de knop, Enter, focus op Sluit, Escape,
  focus terug op de knop), zoeken naar een nieuwe versie, het pilletje, het venster van de nieuwe versie (focus op
  de knop Bijwerken), bijwerken op gewone snelheid met Escape halverwege, de herstart en "Bijgewerkt" (verschijnt
  niet een tweede keer), bijwerken dat mislukt, en "nooit storen": tijdens het versturen is er geen pilletje en
  staat de knop Bijwerken uit.
- De beweging is bekeken in de opnames, beeld voor beeld op overzichtsvellen: de hop, de wissel tussen schermen,
  uitklappen en dichtklappen, de schakelaar, de zes cijfers, versturen en Verzonden, neerzetten en Klaar.
- Minder beweging: dezelfde film opgenomen met `reducedMotion: reduce` en bekeken.

## Niet getest

- Niet in de echte app (Tauri): de opdrachten voor bijwerken bestaan daar nog niet. WebKit op de Mac en WebView2
  op Windows zijn niet gedraaid; alles is bekeken in Chrome. Twee dingen leunen op nieuwere mogelijkheden: de
  schakelaar animeert zijn bolletje via `pseudoElement` (lukt dat niet, dan springt hij gewoon om) en `inert` op
  de schim.
- Vloeiendheid is niet gemeten in beelden per seconde. De opname van Playwright is 25 beelden per seconde; ze laat
  zien wat er beweegt, niet hoe soepel het op een trage laptop loopt.
- Geen schermlezer gebruikt. Tellers die oplopen staan tijdens het tellen op `aria-busy`.
- Het zoeken om de zes uur is niet afgewacht; de regel dat het wacht als er iets loopt is in de code nagelopen.

## Open punten

- De worp op Klaar begint bij de doos linksboven en gaat deels over de titelbalk. Smaakpunt voor de eigenaar: meer,
  minder of weg is één getal in `feest.ts` (`aantal`).
