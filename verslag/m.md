# Verslag stroom M: certificaten met sleutel, passkeys en wachtwoordbeheer

Vraag: "Gaan dingen als passkeys of dingen die normaal alleen op de laptop staan,
zoals geheime sleutels, ook mee?" Kort antwoord dat Hop nu geeft: certificaten met sleutel gaan
mee (ook kruislings); passkeys in een beveiligingschip kunnen nergens heen, en Hop zegt dat met
precies wat je op het nieuwe apparaat doet.

## Wat er gebouwd is

Twee nieuwe onderdelen in het domein browsers (soort Sleutels), geregistreerd in
`kern/src/platform/browsers/mod.rs`:

1. `sleutels:certificaten` (`certificaten.rs`, code `sleutels.certificaten`)
   - Mac, scan: `security find-identity <inlogsleutelhanger>` (geen vraag, geen geheim). Weg blijven
     `com.apple.*`, namen die een UUID zijn, `MS-Organization-*` en Intune.
   - Mac, inpakken: per identiteit `SecItemExport` (Security-framework, via de crates
     `security-framework` en `security-framework-sys`, alleen op macOS) als PKCS#12 met een
     willekeurig wachtwoord van 32 tekens. `security export` kan niet één identiteit kiezen en zou
     ook de sleutels van Apple zelf exporteren.
   - Mac, neerzetten: `security -i` met `import <p12> -f pkcs12 -P <wachtwoord> -k <kc> -T
     /usr/bin/codesign -T /usr/bin/security -T /usr/bin/productsign` op stdin; het wachtwoord staat
     nooit in een opdrachtregel. Daarna opnieuw `find-identity` om te zien wat er echt staat.
     Tegen-opdracht: `security delete-identity -Z <sha1> <kc>`.
   - Windows: `Cert:\CurrentUser\My` via Windows PowerShell 5.1 (`-EncodedCommand`, alleen scripts
     zonder geheimen). Scan kijkt per sleutel of hij eruit mag (CNG `ExportPolicy` of CSP
     `Exportable`) en welke sleutelopslag het is. Export met `X509Certificate2.Export(Pkcs12)`; het
     wachtwoord maakt PowerShell zelf en komt via stdout terug. Neerzetten met
     `Import-PfxCertificate -Exportable`, het script leest de wachtwoorden uit `certificaten.json`
     in de ontvangen map. Tegen-opdracht: `Remove-Item Cert:\CurrentUser\My\<sha1> -DeleteKey`.
   - Niet-exporteerbare sleutels (TPM, smartcard) gaan niet mee; het onderdeel zegt dat al bij het
     scannen (Dekking Deels) en het verslag geeft een stap met de namen.
   - Bundel: `<sha1>.p12` per certificaat plus `certificaten.json` (sha1, naam, bestand,
     wachtwoord). De bundel zelf is versleuteld (stroom K).
2. `sleutels:passkeys` (`wachtwoordbeheer.rs`, code `sleutels.passkeys`), altijd aanwezig, standaard
   aan, vraagt niets:
   - Mac: iCloud-sleutelhanger aan, uit of niet ingelogd (`defaults export MobileMeAccounts -`,
     dienst `KEYCHAIN_SYNC`).
   - Chrome en Edge met een ingelogd account en of ze synchroniseren (`Preferences`: `account_info`,
     `google.services.consented_to_sync`, `sync.has_setup_completed`). Geen e-mailadressen in de
     bundel.
   - Wachtwoordbeheerders: 1Password, Bitwarden, LastPass, Dashlane, Proton Pass, KeePassXC, KeePass,
     als app of als extensie in een Chromium-profiel (extensie-ids nagekeken in de Chrome Web Store).
   - KeePassXC (`keepassxc.ini`) en KeePass (`KeePass.config.xml`): het `.kdbx`-bestand gaat als
     bestand mee als het onder de thuismap staat maar niet in een persoonlijke map (die neemt stroom S
     mee) of cloudmap. Op het doel op hetzelfde pad; kruislings vanuit Library of AppData naar
     Documenten. Terugdraaien haalt het weg.
   - Windows Hello: `certutil -csp "Microsoft Passport Key Storage Provider" -key -user`; regels met
     `FIDO_AUTHENTICATOR` zijn passkeys.
   - Op het doel: stappen met knop (iCloud-instellingen, iCloud voor Windows, Google
     Wachtwoordmanager, Emergency Kit van 1Password, downloadpagina's, Touch ID-instellingen,
     aanmeldingsopties van Windows).

## Wat aantoonbaar werkt

- `cargo test -p verhuis-kern`: alles groen (12 nieuwe tests in `m_certificaten.rs` en
  `m_passkeys.rs`, met nagemaakte sleutelhanger en certificaatopslag die ook stdin controleren).
  Windows-check en clippy zonder nieuwe waarschuwingen.
- Echt op deze Mac, in eigen proefsleutelhangers in de scratchpad (`kern/tests/m_mac_proef.sh`):
  zelfgemaakt RSA-certificaat (openssl) geïmporteerd, met de echte code geëxporteerd via
  `SecItemExport`. De `.p12` bevat certificaat en sleutel (openssl: ondertekenen met de sleutel
  uit de export, controleren met het oorspronkelijke certificaat: Verified OK). Neergezet in een
  tweede proefsleutelhanger, daar staat het als identiteit, `codesign` ondertekent er een bestand
  mee en `codesign --verify` keurt het goed. Terugdraaien haalt de identiteit weg. De zoeklijst
  van sleutelhangers is daarna weer zoals hij was.
- Gemeten (proefsleutelhangers, zonder scherm): export vroeg niets bij sleutels die met
  `security import` kwamen, ook niet als alleen codesign toegang had. Een sleutel die er niet uit
  mag (`security import -x`) faalt meteen, zonder te hangen, en komt als "niet gelezen" met naam in
  het verslag.
- Runners, run 46158921923 (commit e2e7b25), alle vier jobs groen, drie runs gebruikt:
  - mac-bron: zelfgemaakt certificaat in een proefsleutelhanger, ingepakt met `SecItemExport`
    (p12: RC2-40 voor het certificaat, 3DES voor de sleutel).
  - win-bron: twee certificaten via `New-SelfSignedCertificate`, een exporteerbaar en een vast
    (`NonExportable`). Alleen het exporteerbare ging mee; het vaste staat in `niet_mee`.
  - mac-doel (verse runner): Mac naar Mac en Windows naar Mac. Identiteit staat er,
    `codesign` ondertekent er een bestand mee (Authority = het proefcertificaat, "valid on disk"),
    terugdraaien haalt het weg. Bij Windows naar Mac staat de stap over "Proef vast" in het verslag.
  - win-doel (verse runner): Mac naar Windows en Windows naar Windows. Certificaat staat in
    `Cert:\CurrentUser\My` met sleutel, ondertekenen met RSA-SHA256 en controleren met de publieke
    sleutel klopt, terugdraaien haalt het weg.
  - Passkeys op echte runners: `defaults` en `certutil` draaien zonder fout; runners hebben geen
    iCloud, geen account in Chrome en geen Windows Hello, dus alleen de algemene stap.
  - Gevonden en opgelost: `New-SelfSignedCertificate -KeyExportPolicy Exportable` geeft een sleutel
    met alleen AllowPlaintextExport; die telt nu ook als exporteerbaar. `codesign` vindt een
    proefsleutelhanger alleen via de zoeklijst (alleen in de proef).

## Wat aangenomen is (niet gezien)

- Aantal vragen op een echte Mac: een sleutel die Xcode of Sleutelhangertoegang zelf maakte, kan
  bij export per sleutel om het wachtwoord van de inlogsleutelhanger vragen. Daarom staat
  `Toestemming::Sleutelhanger { aantal: n }` erbij en de tekst "Je Mac kan per certificaat om je
  wachtwoord vragen". Niet gemeten met een scherm.
- Na neerzetten op de Mac vraagt macOS bij het eerste gebruik door een programma waarschijnlijk om
  toestemming (partitielijst). De gebruiker ziet daarover een regel ("kies Altijd toestaan"). De
  runnerproef zet de partitielijst zelf, zoals die keuze, en ondertekent dan.
- `MobileMeAccounts` met `KEYCHAIN_SYNC`: vorm uit de praktijk; deze Mac is in dit account niet
  bij iCloud ingelogd, dus niet live gezien.
- Windows Hello: de naamgeving `FIDO_AUTHENTICATOR` in de Passport-sleutelopslag en dat `certutil`
  die lijst zonder beheerder geeft. Lukt het niet, dan staat er toch een algemene stap over
  passkeys in Windows Hello.
- KeePassXC bewaart de laatste databases in `keepassxc.ini` in Application Support of Caches
  (Mac) en Roaming of Local (Windows); beide plekken worden gelezen.
- Scan op Windows opent per certificaat de sleutel om te zien of hij eruit mag. Bij een smartcard
  die er niet in zit kan Windows in theorie om de kaart vragen; niet gezien.

## Teksten die de gebruiker ziet (NL, de EN staat ernaast in de code)

- Onderdeel: "Certificaten met sleutel". Uitleg: "2 certificaten met sleutel: "Developer ID
  Application: ...", "VPN". Je Mac kan per certificaat om je wachtwoord vragen." Boven de vijf staat
  het uit: "Staat uit: je Mac kan 7 keer om je wachtwoord vragen."
- Windows met chip: "1 certificaten kunnen niet mee: hun sleutel mag het apparaat niet uit
  (bijvoorbeeld omdat hij in de beveiligingschip of op een smartcard zit)."
- Verslag: "1 certificaten gezet: ...", "De eerste keer dat een programma een certificaat gebruikt,
  kan je Mac vragen of dat mag. Typ je wachtwoord en kies Altijd toestaan."
- Stap: "Deze certificaten konden niet mee, ook niet met Hop: "Werkplek". Hun sleutel mag je oude
  computer niet uit, bijvoorbeeld omdat hij in de beveiligingschip of op een smartcard zit. Vraag een
  nieuw certificaat aan bij wie het je gaf, bijvoorbeeld je werk of school."
- Onderdeel: "Passkeys en wachtwoordbeheer". Uitleg bijvoorbeeld: "iCloud-sleutelhanger staat aan,
  Google Chrome met account, 1Password. Je krijgt stappen voor je nieuwe computer." Dekking:
  "Passkeys in een beveiligingschip (Windows Hello, of Touch ID zonder iCloud) kunnen nergens heen,
  ook niet met Hop. Je krijgt stappen om ze op je nieuwe computer opnieuw te maken."
- Stappen (voorbeelden):
  - "Log in bij iCloud met dezelfde Apple Account en zet Wachtwoorden en sleutelhanger aan. Je
    wachtwoorden en passkeys komen dan vanzelf terug." [Open iCloud-instellingen]
  - "Log in bij Google Chrome met je Google-account. Wachtwoorden en passkeys uit Google
    Wachtwoordmanager komen dan vanzelf terug." [Open Google Wachtwoordmanager]
  - "Log in bij 1Password. Je kluis staat online en komt dan vanzelf terug. Houd je Secret Key bij
    de hand; die staat in je Emergency Kit." [Waar vind ik mijn Emergency Kit?]
  - "Je 3 passkeys in Windows Hello kunnen nergens heen, ook niet met Hop: ze zitten vast in de
    beveiligingschip van je oude computer, zodat niemand ze kan kopiëren. Stel op je nieuwe Mac Touch
    ID in, log bij elke site in met je wachtwoord of een code en kies daar Passkey maken. Haal daarna
    de oude passkey weg in de instellingen van die site." [Open Touch ID-instellingen]
  - "Open <pad> in KeePassXC met je hoofdwachtwoord. Gebruik je ook een sleutelbestand, neem dat dan
    zelf mee."

## Open punten

- KeePassXC-instellingen op het doel wijzen niet naar het nieuwe pad (stroom A zet `keepassxc.ini`
  eventueel over); de gebruiker opent het bestand zelf via de stap.
- Firefox-extensies van wachtwoordbeheerders worden niet herkend (alleen Chromium-profielen).
