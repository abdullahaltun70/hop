// Nagemaakte gegevens voor de proefstand: een Mac met 60 programma's, drie browsers,
// 120 GB aan bestanden waarvan 40 GB in iCloud, en een paar dingen die niet naar Windows kunnen.

import type { Apparaat, Dekking, Onderdeel, Os, Soort, Stap, Tekst, Uitkomst, Verslag } from "../model";

const MB = 1000 * 1000;
const GB = 1000 * MB;

const T = (nl: string, en: string): Tekst => ({ nl, en });
const vol: Dekking = { soort: "volledig" };
const deels = (nl: string, en: string): Dekking => ({ soort: "deels", uitleg: T(nl, en) });
const niet = (nl: string, en: string): Dekking => ({ soort: "niet", uitleg: T(nl, en) });

export function apparaatOud(): Apparaat {
  return {
    os: "mac",
    os_versie: "15.6",
    arch: "x86_64",
    naam: "iMac van Sara",
    gebruiker: "sara",
    thuis: "/Users/sara",
    verhuis_versie: "1.0.0",
  };
}

export function apparaatNieuw(os: Os): Apparaat {
  if (os === "windows") {
    return {
      os: "windows",
      os_versie: "10.0.26100",
      arch: "x86_64",
      naam: "Laptop van Sara",
      gebruiker: "sara",
      thuis: "C:\\Users\\sara",
      verhuis_versie: "1.0.0",
    };
  }
  return {
    os: "mac",
    os_versie: "27.2",
    arch: "aarch64",
    naam: "MacBook Air van Sara",
    gebruiker: "sara",
    thuis: "/Users/sara",
    verhuis_versie: "1.0.0",
  };
}

function deel(
  id: string,
  soort: Soort,
  naam: Tekst,
  uitleg: Tekst | null,
  grootte: number,
  extra: Partial<Onderdeel> = {},
): Onderdeel {
  return {
    id,
    soort,
    naam,
    uitleg,
    grootte,
    aantal: null,
    standaard_aan: true,
    hoort_bij: null,
    naar_mac: vol,
    naar_windows: vol,
    icoon: null,
    vraagt: [],
    sluit_eerst: [],
    ...extra,
  };
}

/** Een eenvoudig pictogram als data-URL, om het pad met echte pictogrammen te proeven. */
function proefIcoon(kleur: string, teken: string): string {
  const s = `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64"><rect width="64" height="64" rx="15" fill="${kleur}"/><text x="32" y="43" font-family="Arial, sans-serif" font-size="30" font-weight="700" text-anchor="middle" fill="#fff">${teken}</text></svg>`;
  return `data:image/svg+xml;utf8,${encodeURIComponent(s)}`;
}

// sleutel, naam, MB aan instellingen (0 = geen), bron, Windows, blijft ingelogd via eigen sleutel
type Bron = "cask" | "store" | "kopie";
type AppRij = [string, string, number, Bron, "ja" | "nee", boolean];

const APPS: AppRij[] = [
  ["google-chrome", "Google Chrome", 0, "cask", "ja", false],
  ["slack", "Slack", 640, "cask", "ja", true],
  ["zoom", "Zoom", 85, "cask", "ja", false],
  ["spotify", "Spotify", 1900, "cask", "ja", true],
  ["microsoft-word", "Microsoft Word", 120, "cask", "ja", false],
  ["microsoft-excel", "Microsoft Excel", 64, "cask", "ja", false],
  ["microsoft-powerpoint", "Microsoft PowerPoint", 48, "cask", "ja", false],
  ["microsoft-outlook", "Microsoft Outlook", 3400, "cask", "ja", false],
  ["microsoft-teams", "Microsoft Teams", 410, "cask", "ja", true],
  ["onedrive", "OneDrive", 22, "cask", "ja", false],
  ["visual-studio-code", "Visual Studio Code", 780, "cask", "ja", true],
  ["figma", "Figma", 310, "cask", "ja", true],
  ["notion", "Notion", 260, "cask", "ja", true],
  ["1password", "1Password", 35, "cask", "ja", false],
  ["dropbox", "Dropbox", 140, "cask", "ja", false],
  ["whatsapp", "WhatsApp", 2100, "store", "ja", false],
  ["signal", "Signal", 880, "cask", "ja", false],
  ["telegram", "Telegram", 1200, "cask", "ja", false],
  ["discord", "Discord", 350, "cask", "ja", true],
  ["firefox", "Firefox", 0, "cask", "ja", false],
  ["vlc", "VLC", 4, "cask", "ja", false],
  ["adobe-acrobat-reader", "Adobe Acrobat Reader", 30, "cask", "ja", false],
  ["adobe-photoshop", "Adobe Photoshop", 1400, "cask", "ja", false],
  ["adobe-lightroom", "Adobe Lightroom", 5200, "cask", "ja", false],
  ["obsidian", "Obsidian", 18, "cask", "ja", false],
  ["raycast", "Raycast", 45, "cask", "nee", false],
  ["rectangle", "Rectangle", 1, "cask", "nee", false],
  ["iterm2", "iTerm", 6, "cask", "nee", false],
  ["docker", "Docker Desktop", 0, "cask", "ja", false],
  ["postman", "Postman", 220, "cask", "ja", false],
  ["tableplus", "TablePlus", 12, "cask", "ja", false],
  ["sublime-text", "Sublime Text", 9, "cask", "ja", false],
  ["zed", "Zed", 14, "cask", "ja", false],
  ["intellij-idea", "IntelliJ IDEA", 940, "cask", "ja", false],
  ["github-desktop", "GitHub Desktop", 60, "cask", "ja", false],
  ["affinity-photo", "Affinity Photo", 75, "cask", "ja", false],
  ["pixelmator-pro", "Pixelmator Pro", 130, "store", "nee", false],
  ["things3", "Things", 28, "store", "nee", false],
  ["bear", "Bear", 190, "store", "nee", false],
  ["keynote", "Keynote", 15, "store", "nee", false],
  ["pages", "Pages", 11, "store", "nee", false],
  ["numbers", "Numbers", 8, "store", "nee", false],
  ["davinci-resolve", "DaVinci Resolve", 310, "kopie", "ja", false],
  ["obs", "OBS", 16, "cask", "ja", false],
  ["handbrake", "HandBrake", 2, "cask", "ja", false],
  ["audacity", "Audacity", 5, "cask", "ja", false],
  ["steam", "Steam", 0, "cask", "ja", false],
  ["calibre", "calibre", 420, "cask", "ja", false],
  ["transmission", "Transmission", 1, "cask", "ja", false],
  ["the-unarchiver", "The Unarchiver", 0, "store", "nee", false],
  ["cleanshot", "CleanShot X", 24, "cask", "nee", false],
  ["loom", "Loom", 70, "cask", "ja", false],
  ["miro", "Miro", 95, "cask", "ja", false],
  ["linear-linear", "Linear", 55, "cask", "ja", false],
  ["todoist", "Todoist", 20, "cask", "ja", false],
  ["tailscale", "Tailscale", 3, "cask", "ja", false],
  ["libreoffice", "LibreOffice", 40, "cask", "ja", false],
  ["blender", "Blender", 260, "cask", "ja", false],
  ["zotero", "Zotero", 1500, "cask", "ja", false],
  ["boekhouden-2019", "Boekhouden 2019", 85, "kopie", "nee", false],
];

const ECHTE_ICONEN: Record<string, [string, string]> = {
  "google-chrome": ["#3b7de9", "C"],
  slack: ["#5b2a63", "S"],
  spotify: ["#1c9c50", "S"],
  zoom: ["#2d74e0", "Z"],
};

export function onderdelenVanMac(): Onderdeel[] {
  const uit: Onderdeel[] = [];

  for (const [sleutel, naam, mb, bron, win, ingelogd] of APPS) {
    const id = `app:${sleutel}`;
    const naarWindows: Dekking =
      win === "ja"
        ? vol
        : bron === "kopie"
          ? niet(
              `${naam} is er alleen voor de Mac. Je krijgt een knop om naar een vervanger te zoeken.`,
              `${naam} only exists for Mac. You get a button to look for a replacement.`,
            )
          : niet(`${naam} bestaat niet voor Windows.`, `${naam} doesn't exist for Windows.`);
    const uitleg =
      bron === "store"
        ? T("Uit de App Store", "From the App Store")
        : bron === "kopie"
          ? T("Wordt gekopieerd, er is geen officiële download", "Will be copied, there is no official download")
          : T("Wordt vers geïnstalleerd", "Will be freshly installed");
    const echt = ECHTE_ICONEN[sleutel];
    uit.push(
      deel(id, "apps", T(naam, naam), uitleg, bron === "kopie" ? 310 * MB : 0, {
        naar_windows: naarWindows,
        icoon: echt ? proefIcoon(echt[0], echt[1]) : null,
      }),
    );
    if (mb > 0) {
      uit.push(
        deel(
          `appdata:${sleutel}`,
          "app_gegevens",
          T(naam, naam),
          T("Instellingen en gegevens", "Settings and data"),
          mb * MB,
          {
            hoort_bij: id,
            sluit_eerst: ["Slack", "Spotify", "Microsoft Outlook"].includes(naam) ? [naam] : [],
            naar_windows:
              win === "nee"
                ? niet(`${naam} bestaat niet voor Windows.`, `${naam} doesn't exist for Windows.`)
                : sleutel === "microsoft-outlook"
                  ? deels(
                      "Je accounts gaan mee. Je mail wordt op Windows opnieuw opgehaald.",
                      "Your accounts come along. Your mail is downloaded again on Windows.",
                    )
                  : vol,
            vraagt: ["whatsapp", "bear", "things3"].includes(sleutel) ? [{ soort: "volledige_schijftoegang" }] : [],
            icoon: echt ? proefIcoon(echt[0], echt[1]) : null,
          },
        ),
      );
    }
    if (ingelogd) {
      uit.push(
        deel(`sleutels:${sleutel}`, "sleutels", T(naam, naam), T("Blijft ingelogd", "Stays signed in"), 0, {
          hoort_bij: id,
          vraagt: [{ soort: "sleutelhanger", aantal: 1 }],
          naar_windows: deels(
            "Op Windows log je één keer opnieuw in.",
            "On Windows you sign in again once.",
          ),
          icoon: echt ? proefIcoon(echt[0], echt[1]) : null,
        }),
      );
    }
  }

  // Browsers
  uit.push(
    deel(
      "browser:chrome",
      "browsers",
      T("Google Chrome", "Google Chrome"),
      T("3 profielen, 212 bladwijzers, ingelogd op 64 sites", "3 profiles, 212 bookmarks, signed in to 64 sites"),
      1800 * MB,
      {
        sluit_eerst: ["Google Chrome"],
        vraagt: [{ soort: "sleutelhanger", aantal: 1 }],
        icoon: proefIcoon("#3b7de9", "C"),
        naar_windows: deels(
          "Bladwijzers, geschiedenis, wachtwoorden en instellingen gaan mee. Op een paar sites log je opnieuw in.",
          "Bookmarks, history, passwords and settings come along. You sign in again on a few sites.",
        ),
      },
    ),
    deel(
      "browser:safari",
      "browsers",
      T("Safari", "Safari"),
      T("96 bladwijzers, leeslijst en geschiedenis", "96 bookmarks, reading list and history"),
      420 * MB,
      {
        vraagt: [{ soort: "volledige_schijftoegang" }],
        naar_mac: deels(
          "Je wachtwoorden komen vanzelf via iCloud-sleutelhanger.",
          "Your passwords arrive by themselves through iCloud Keychain.",
        ),
        naar_windows: deels(
          "Alleen je bladwijzers gaan mee. Ze komen in je standaardbrowser.",
          "Only your bookmarks come along. They go into your default browser.",
        ),
      },
    ),
    deel(
      "browser:firefox",
      "browsers",
      T("Firefox", "Firefox"),
      T("41 bladwijzers, ingelogd op 12 sites", "41 bookmarks, signed in to 12 sites"),
      310 * MB,
      { sluit_eerst: ["Firefox"] },
    ),
  );

  // Sleutels en wifi
  uit.push(
    deel(
      "sleutels:sleutelhanger",
      "sleutels",
      T("Sleutelhanger", "Keychain"),
      T("41 opgeslagen wachtwoorden van programma's", "41 saved app passwords"),
      1 * MB,
      {
        aantal: 41,
        vraagt: [{ soort: "sleutelhanger", aantal: 9 }],
        naar_windows: deels(
          "Wachtwoorden van programma's die ook op Windows bestaan gaan mee.",
          "Passwords for apps that also exist on Windows come along.",
        ),
      },
    ),
    deel(
      "wifi",
      "sleutels",
      T("Wifi-netwerken", "Wi-Fi networks"),
      T("14 bekende netwerken met wachtwoord", "14 known networks with their passwords"),
      1 * MB,
      { aantal: 14, vraagt: [{ soort: "beheerder" }] },
    ),
  );

  // Systeem
  const sys = (id: string, nl: string, en: string, unl: string, uen: string, w: Dekking, extra: Partial<Onderdeel> = {}) =>
    deel(`systeem:${id}`, "systeem", T(nl, en), T(unl, uen), 0, { naar_windows: w, ...extra });
  uit.push(
    sys("dock", "Dock", "Dock", "18 programma's, links, klein", "18 apps, on the left, small",
      niet("Windows heeft geen Dock. Je taakbalk richt je daar zelf in.", "Windows has no Dock. You set up your taskbar there yourself.")),
    sys("trackpad", "Trackpad en muis", "Trackpad and mouse", "Richting, snelheid en tikken", "Direction, speed and tapping",
      deels("Scrolrichting en snelheid gaan mee.", "Scroll direction and speed come along.")),
    sys("toetsenbord", "Toetsenbord", "Keyboard", "Herhaling, invoerbronnen en sneltoetsen", "Repeat, input sources and shortcuts",
      deels("De herhaalsnelheid gaat mee. Sneltoetsen werken op Windows anders.", "Key repeat comes along. Shortcuts work differently on Windows.")),
    sys("uiterlijk", "Uiterlijk", "Appearance", "Donker, accentkleur groen", "Dark, green accent colour", vol),
    sys("achtergrond", "Achtergrond", "Wallpaper", "Je eigen foto", "Your own photo", vol, { grootte: 12 * MB }),
    sys("finder", "Finder", "Finder", "Weergave, zijbalk en extensies tonen", "View, sidebar and showing extensions",
      niet("De Finder is er alleen op de Mac.", "Finder only exists on the Mac.")),
    sys("schermafbeeldingen", "Schermafbeeldingen", "Screenshots", "Bewaarplek en formaat", "Save location and format",
      niet("Windows regelt schermafbeeldingen op zijn eigen manier.", "Windows handles screenshots in its own way.")),
    sys("hoeken", "Actieve hoeken", "Hot corners", "2 hoeken ingesteld", "2 corners set up",
      niet("Windows heeft geen actieve hoeken.", "Windows has no hot corners.")),
    sys("lettertypen", "Lettertypen", "Fonts", "23 eigen lettertypen", "23 fonts of your own", vol, { grootte: 86 * MB, aantal: 23 }),
    sys("tekstvervanging", "Tekstvervanging", "Text replacement", "17 afkortingen", "17 shortcuts",
      niet("Windows kent geen tekstvervanging voor het hele systeem.", "Windows has no system-wide text replacement.")),
    sys("inlogonderdelen", "Opstarten bij inloggen", "Login items", "6 programma's", "6 apps",
      deels("Alleen programma's die ook op Windows staan.", "Only apps that are also on Windows.")),
  );

  // Bestanden: 120 GB op de schijf, waarvan 40 GB alleen in iCloud staat.
  const map = (id: string, nl: string, en: string, gb: number, aantal: number, unl: string, uen: string, extra: Partial<Onderdeel> = {}) =>
    deel(`bestanden:${id}`, "bestanden", T(nl, en), T(unl, uen), gb * GB, { aantal, ...extra });
  uit.push(
    map("Desktop", "Bureaublad", "Desktop", 2.1, 148, "148 bestanden", "148 files"),
    map("Documents", "Documenten", "Documents", 17.6, 8420,
      "8.420 bestanden. 31 GB staat al in iCloud en blijft daar.",
      "8,420 files. 31 GB is already in iCloud and stays there."),
    map("Downloads", "Downloads", "Downloads", 8.9, 612, "612 bestanden", "612 files"),
    map("Pictures", "Afbeeldingen", "Pictures", 41.5, 23180,
      "Met je Foto's-bibliotheek. 9 GB staat al in iCloud en blijft daar.",
      "Including your Photos library. 9 GB is already in iCloud and stays there.",
      {
        naar_windows: deels(
          "Van je Foto's-bibliotheek gaan de originele foto's mee, niet de albums.",
          "From your Photos library the original photos come along, not the albums.",
        ),
      }),
    map("Music", "Muziek", "Music", 5.8, 1904, "1.904 bestanden", "1,904 files"),
    map("Movies", "Films", "Movies", 3.2, 37, "37 bestanden", "37 files"),
    map("Projecten", "Projecten", "Projecten", 0.9, 2260, "Eigen map, 2.260 bestanden", "Your own folder, 2,260 files"),
  );

  // Ontwikkelaar
  const dev = (id: string, nl: string, en: string, unl: string, uen: string, mb: number, extra: Partial<Onderdeel> = {}) =>
    deel(`dev:${id}`, "ontwikkelaar", T(nl, en), T(unl, uen), mb * MB, extra);
  uit.push(
    dev("shell", "Terminalinstellingen", "Shell settings", ".zshrc, .zprofile en aliassen", ".zshrc, .zprofile and aliases", 1,
      { naar_windows: niet("zsh-instellingen werken niet in Windows. Ze gaan mee als bestand in je thuismap.", "zsh settings don't work on Windows. They come along as files in your home folder.") }),
    dev("ssh", "SSH-sleutels", "SSH keys", "3 sleutels, bekende servers", "3 keys, known hosts", 1),
    dev("gpg", "GPG-sleutels", "GPG keys", "1 sleutelpaar", "1 key pair", 2),
    dev("git", "Git", "Git", "Naam, mailadres en aliassen", "Name, email address and aliases", 1),
    dev("config", "Map .config", ".config folder", "14 programma's", "14 tools", 38),
    dev("homebrew", "Homebrew", "Homebrew", "86 pakketten", "86 packages", 1,
      { naar_windows: niet("Homebrew bestaat niet voor Windows. Je krijgt de lijst met pakketten in het verslag.", "Homebrew doesn't exist for Windows. You get the list of packages in the report.") }),
    dev("npm", "npm", "npm", "12 globale pakketten", "12 global packages", 1),
    dev("cargo", "Cargo", "Cargo", "7 geïnstalleerde tools", "7 installed tools", 1),
    dev("cli-gh", "GitHub CLI", "GitHub CLI", "Ingelogd", "Signed in", 1, { vraagt: [{ soort: "sleutelhanger", aantal: 1 }] }),
    dev("cli-docker", "Docker", "Docker", "Ingelogd bij 2 registers", "Signed in to 2 registries", 1, { vraagt: [{ soort: "sleutelhanger", aantal: 1 }] }),
    dev("cli-wrangler", "Wrangler", "Wrangler", "Ingelogd", "Signed in", 1),
    dev("claude-code", "Claude Code", "Claude Code", "Instellingen en inlog", "Settings and sign-in", 24, { vraagt: [{ soort: "sleutelhanger", aantal: 1 }] }),
  );

  return uit;
}

export const SCAN_STAPPEN: Tekst[] = [
  T("Programma's bekijken", "Looking at apps"),
  T("Instellingen van programma's bekijken", "Looking at app settings"),
  T("Browsers bekijken", "Looking at browsers"),
  T("Sleutelhanger en wifi bekijken", "Looking at keychain and Wi-Fi"),
  T("Systeeminstellingen bekijken", "Looking at system settings"),
  T("Bestanden tellen", "Counting files"),
  T("Ontwikkelaarsspullen bekijken", "Looking at developer tools"),
];

const stap = (nl: string, en: string, open: string | null, knl?: string, ken?: string): Stap => ({
  tekst: T(nl, en),
  open,
  knop: knl && ken ? T(knl, ken) : null,
});

/** Verslag na het neerzetten, met een mislukte installatie en een paar dingen voor de gebruiker. */
export function maakVerslag(sessie: string, bron: Apparaat, doel: Apparaat, gekozen: Onderdeel[]): Verslag {
  const naarWin = doel.os === "windows";
  const uitkomsten: Uitkomst[] = [];
  for (const o of gekozen) {
    const dekking = naarWin ? o.naar_windows : o.naar_mac;
    const u: Uitkomst = { id: o.id, status: "gelukt", regels: [], handmatig: [] };
    const naam = o.naam.nl;

    if (dekking.soort === "niet") {
      u.status = "overgeslagen";
      u.regels.push(dekking.uitleg);
    } else if (o.id === "app:zoom") {
      u.status = "mislukt";
      u.regels.push(T("Installeren is mislukt: de download brak twee keer af.", "Installing failed: the download broke off twice."));
      u.handmatig.push(stap("Installeer Zoom zelf vanaf de website van Zoom.", "Install Zoom yourself from the Zoom website.", "https://zoom.us/download", "Open de downloadpagina", "Open the download page"));
    } else if (o.id === "app:spotify") {
      u.status = "overgeslagen";
      u.regels.push(T("Stond er al", "Was already installed"));
    } else if (o.soort === "apps" && o.uitleg?.nl === "Uit de App Store") {
      u.status = "deels";
      u.regels.push(T("Staat klaar in de App Store", "Waiting for you in the App Store"));
      u.handmatig.push(stap(`Installeer ${naam} uit de App Store.`, `Install ${naam} from the App Store.`, "macappstore://apps.apple.com/app/id904280696", "Open de App Store", "Open the App Store"));
    } else if (o.soort === "apps") {
      u.regels.push(T("Vers geïnstalleerd", "Freshly installed"));
    } else if (o.id === "browser:chrome") {
      u.status = "deels";
      u.regels.push(
        T("212 bladwijzers, 3 profielen en je wachtwoorden staan erin", "212 bookmarks, 3 profiles and your passwords are in place"),
        T("Ingelogd op 58 van de 64 sites", "Signed in to 58 of 64 sites"),
      );
      u.handmatig.push(stap("Log in Chrome opnieuw in bij Google. Die inlog zit vast aan je oude apparaat.", "Sign in to Google again in Chrome. That sign-in is tied to your old device.", "https://accounts.google.com", "Open Google", "Open Google"));
    } else if (o.id === "browser:safari") {
      u.status = "deels";
      u.regels.push(T("96 bladwijzers, leeslijst en geschiedenis staan erin", "96 bookmarks, reading list and history are in place"));
      if (!naarWin) {
        u.handmatig.push(stap("Zet iCloud-sleutelhanger aan. Dan komen je Safari-wachtwoorden vanzelf.", "Turn on iCloud Keychain. Your Safari passwords will then arrive by themselves.", "x-apple.systempreferences:com.apple.preferences.AppleIDPrefPane", "Open iCloud-instellingen", "Open iCloud settings"));
      }
    } else if (o.id === "browser:firefox") {
      u.regels.push(T("41 bladwijzers, ingelogd op 12 sites", "41 bookmarks, signed in to 12 sites"));
    } else if (o.id === "wifi") {
      u.regels.push(T("14 netwerken toegevoegd", "14 networks added"));
    } else if (o.id === "sleutels:sleutelhanger") {
      u.regels.push(T("41 wachtwoorden teruggezet", "41 passwords put back"));
    } else if (o.id === "dev:homebrew" && !naarWin) {
      u.status = "deels";
      u.regels.push(T("Homebrew staat nog niet op dit apparaat", "Homebrew isn't on this device yet"));
      u.handmatig.push(stap("Installeer Homebrew. Daarna zet Verhuis je 86 pakketten erop.", "Install Homebrew. Then Verhuis will add your 86 packages.", "https://brew.sh", "Open brew.sh", "Open brew.sh"));
    } else if (dekking.soort === "deels") {
      u.status = "deels";
      u.regels.push(dekking.uitleg);
    } else if (o.soort === "bestanden") {
      u.regels.push(T(`${(o.aantal ?? 0).toLocaleString("nl-NL")} bestanden neergezet`, `${(o.aantal ?? 0).toLocaleString("en-GB")} files put in place`));
    } else if (o.soort === "app_gegevens") {
      u.regels.push(T("Instellingen en gegevens neergezet", "Settings and data put in place"));
    } else if (o.soort === "sleutels") {
      u.regels.push(T("Blijft ingelogd", "Stays signed in"));
    } else {
      u.regels.push(T("Neergezet", "Put in place"));
    }
    uitkomsten.push(u);
  }

  const handmatig: Stap[] = [
    stap(
      "Kies je standaardbrowser. Dat mag alleen jijzelf doen.",
      "Choose your default browser. Only you are allowed to do that.",
      naarWin ? "ms-settings:defaultapps" : "x-apple.systempreferences:com.apple.Desktop-Settings.extension",
      "Open instellingen",
      "Open settings",
    ),
  ];
  return { sessie, bron, doel, uitkomsten, handmatig, seconden: 23 * 60 + 12 };
}
