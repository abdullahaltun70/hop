# Verslag stroom E: eindproef van een hele verhuizing

Tak `s/e2e`, werkmap `/Users/prive/Prive/Verhuis-worktrees/e2e`.

## Wat er staat

| Bestand | Wat |
|---|---|
| `kern/examples/e2e.rs` | Standen `oud`, `nieuw`, `terug`. Alleen publieke functies van `werk`, met `platform::verzamelaars()` en `platform::herstellers()`. Elke externe opdracht loopt via `Begrensd` (zoals `Echt`, met tijdgrens `E2E_GRENS` en een logregel), zodat een systeemvraag die niemand beantwoordt zichtbaar wordt in plaats van de job te laten hangen. |
| `kern/tests/e_e2e/e2e.py` | Nepgegevens klaarzetten (`bereid`), stand vastleggen (`voor`), nakijken (`na`), nakijken na terugdraaien (`terug`). |
| `.github/workflows/e2e.yml` | `mac-oud` en `win-oud` versturen elk via internet en via een `.hop`-bestand; vier nieuwe jobs ontvangen: Mac naar Mac en Windows naar Windows via internet, Mac naar Windows en Windows naar Mac via het bestand. |

## Keuze op de oude runner

Alles wat standaard aan staat, behalve:
- onderdelen die Beheerder, Volledige schijftoegang of de sleutelhanger vragen (op een runner beantwoordt
  niemand die vraag). Uitzondering `browser:chrome` op de Mac: de voorbereiding zet de Chrome-sleutel met
  `-A` in de inlogsleutelhanger, zodat hij zonder vraag leesbaar is;
- programma's buiten `app:keepassxc,app:firefox` en app-gegevens van andere programma's;
- persoonlijke mappen buiten Documents en Desktop (de thuismap van een runner bevat zijn werkmappen);
- `dev:homebrew`, `dev:npm`, `dev:pipx`, `dev:cargo`, `dev:config`, `dev:cli:*` (de runner heeft honderden
  pakketten; dat installeren past niet in een job) en `sleutels:*` (op Windows het referentiebeheer van de
  runner: de repo is openbaar, dus niets van de runner zelf in een artefact).

## Runs

(volgt)
