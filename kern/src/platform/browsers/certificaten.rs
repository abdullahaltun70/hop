//! Certificaten met privésleutel (`sleutels:certificaten`), stroom M.
//!
//! Een certificaat met zijn sleutel heet een identiteit: Developer ID en Apple
//! Development, VPN, S/MIME (ondertekende mail), klantcertificaten van je werk.
//! Zo'n paar is overdraagbaar als PKCS#12 (een `.p12` met een wachtwoord), dus
//! Mac naar Mac, Windows naar Windows en kruislings.
//!
//! - Mac, scannen: `security find-identity <inlogsleutelhanger>` geeft de lijst
//!   (SHA-1 en naam) zonder geheimen en zonder vraag. Certificaten van Apple zelf
//!   (`com.apple.*`) en van het apparaat (namen die een UUID zijn, `MS-Organization-*`)
//!   blijven staan.
//! - Mac, inpakken: per identiteit `SecItemExport` als PKCS#12 met een willekeurig
//!   wachtwoord (`security export` kan niet één identiteit kiezen). De Mac kan per
//!   sleutel om het wachtwoord vragen (gemeten in proefsleutelhangers: niet bij sleutels
//!   die met `security import` kwamen; een sleutel die er niet uit mag (`-x`) faalt
//!   meteen en staat dan als "niet gelezen" in het verslag).
//! - Mac, neerzetten: `security -i` met `import ... -P` op stdin (wachtwoord niet in
//!   de opdrachtregel), met `-T` voor codesign en security. Tegen-opdracht:
//!   `security delete-identity -Z <sha1>`.
//! - Windows: `Cert:\CurrentUser\My` via PowerShell 5.1. Alleen sleutels die eruit
//!   mogen; sleutels in de TPM of op een smartcard kunnen niet mee en dat zeggen we.
//!   Neerzetten met `Import-PfxCertificate -Exportable`; tegen-opdracht
//!   `Remove-Item Cert:\CurrentUser\My\<sha1> -DeleteKey`.
//!
//! Het wachtwoord van elke `.p12` staat in `certificaten.json` in de bundel; de bundel
//! zelf is versleuteld (zie `bundel.rs`).

use super::{onder, os_str, t};
use crate::bundel::onderdeel_map;
use crate::herstel::Herstel;
use crate::model::{Dekking, Onderdeel, OnderdeelInhoud, Os, Soort, Stap, Status, Toestemming, Uitkomst};
use crate::pak::Inpakker;
use crate::platform::{Hersteller, Omgeving, Verzamelaar};
use crate::uitvoer::Uitvoerder;
use anyhow::{bail, Result};
use base64::Engine;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

const B64: base64::engine::GeneralPurpose = base64::engine::general_purpose::STANDARD;
pub const ID: &str = "sleutels:certificaten";
pub const CODE: &str = "sleutels.certificaten";
/// Boven dit aantal wachtwoordvragen staat het onderdeel op de Mac standaard uit.
const VEEL_VRAGEN: usize = 5;

/// Eén certificaat met sleutel.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Identiteit {
    /// SHA-1 van het certificaat in hoofdletters (zoals `find-identity` en Windows hem tonen).
    pub sha1: String,
    pub naam: String,
    #[serde(default)]
    pub verlopen: bool,
    /// Mag de sleutel eruit? Op de Mac altijd; op Windows niet bij TPM of smartcard.
    #[serde(default = "ja")]
    pub exporteerbaar: bool,
    /// Windows: de sleutelopslag ("Microsoft Software Key Storage Provider", ...).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub aanbieder: Option<String>,
}

fn ja() -> bool {
    true
}

/// Leest de uitvoer van `security find-identity`: alleen het eerste blok
/// ("Matching identities"), niet de herhaling onder "Valid identities only".
pub fn lees_find_identity(tekst: &str) -> Vec<Identiteit> {
    let mut uit: Vec<Identiteit> = vec![];
    for regel in tekst.lines() {
        let r = regel.trim();
        if r.starts_with("Valid identities only") {
            break;
        }
        let Some((nr, rest)) = r.split_once(") ") else { continue };
        if nr.is_empty() || !nr.chars().all(|c| c.is_ascii_digit()) {
            continue;
        }
        let Some((hash, rest)) = rest.split_once(' ') else { continue };
        if hash.len() != 40 || !hash.chars().all(|c| c.is_ascii_hexdigit()) {
            continue;
        }
        let rest = rest.trim();
        let (Some(begin), Some(eind)) = (rest.find('"'), rest.rfind('"')) else { continue };
        if eind <= begin {
            continue;
        }
        let naam = rest[begin + 1..eind].to_string();
        let status = &rest[eind + 1..];
        let sha1 = hash.to_ascii_uppercase();
        if uit.iter().any(|i| i.sha1 == sha1) {
            continue;
        }
        uit.push(Identiteit { sha1, naam, verlopen: status.contains("EXPIRED"), exporteerbaar: true, aanbieder: None });
    }
    uit
}

fn is_uuid(s: &str) -> bool {
    let delen: Vec<&str> = s.split('-').collect();
    delen.len() == 5 && delen.iter().zip([8, 4, 4, 4, 12]).all(|(d, n)| d.len() == n && d.chars().all(|c| c.is_ascii_hexdigit()))
}

/// Is dit een certificaat van de gebruiker zelf (niet van Apple, Microsoft of het apparaat)?
pub fn is_eigen(naam: &str) -> bool {
    const NIET: &[&str] = &["com.apple.", "MS-Organization-", "Microsoft Intune"];
    !naam.is_empty() && !is_uuid(naam) && !NIET.iter().any(|n| naam.starts_with(n))
}

/// Export van één identiteit als PKCS#12 op de Mac. In tests een nagemaakte.
pub trait MacExport: Send + Sync {
    fn exporteer(&self, sleutelhanger: Option<&Path>, sha1: &str, wachtwoord: &str) -> Result<Vec<u8>>;
}

/// De echte export via het Security-framework.
pub struct EchtMacExport;

impl MacExport for EchtMacExport {
    #[cfg(target_os = "macos")]
    fn exporteer(&self, sleutelhanger: Option<&Path>, sha1: &str, wachtwoord: &str) -> Result<Vec<u8>> {
        mac::exporteer(sleutelhanger, sha1, wachtwoord)
    }
    #[cfg(not(target_os = "macos"))]
    fn exporteer(&self, _: Option<&Path>, _: &str, _: &str) -> Result<Vec<u8>> {
        bail!("alleen op de Mac")
    }
}

#[cfg(target_os = "macos")]
mod mac {
    use anyhow::{anyhow, bail, Result};
    use core_foundation::base::TCFType;
    use core_foundation::data::CFData;
    use core_foundation::string::CFString;
    use security_framework::item::{ItemClass, ItemSearchOptions, Limit, Reference, SearchResult};
    use security_framework::os::macos::keychain::SecKeychain;
    use security_framework_sys::import_export::{kSecFormatPKCS12, SecItemExport, SecItemImportExportKeyParameters, SEC_KEY_IMPORT_EXPORT_PARAMS_VERSION};
    use sha1::{Digest, Sha1};
    use std::path::Path;
    use std::ptr;

    pub fn exporteer(sleutelhanger: Option<&Path>, sha1: &str, wachtwoord: &str) -> Result<Vec<u8>> {
        let mut zoek = ItemSearchOptions::new();
        zoek.class(ItemClass::identity()).load_refs(true).limit(Limit::All);
        let kc;
        if let Some(p) = sleutelhanger {
            kc = SecKeychain::open(p).map_err(|e| anyhow!("sleutelhanger openen: {e}"))?;
            zoek.keychains(std::slice::from_ref(&kc));
        }
        let gevonden = zoek.search().map_err(|e| anyhow!("identiteiten zoeken: {e}"))?;
        for r in gevonden {
            let SearchResult::Ref(Reference::Identity(id)) = r else { continue };
            let Ok(cert) = id.certificate() else { continue };
            let hash: String = Sha1::digest(cert.to_der()).iter().map(|b| format!("{b:02X}")).collect();
            if !hash.eq_ignore_ascii_case(sha1) {
                continue;
            }
            let pw = CFString::new(wachtwoord);
            let params = SecItemImportExportKeyParameters {
                version: SEC_KEY_IMPORT_EXPORT_PARAMS_VERSION,
                flags: 0,
                passphrase: pw.as_CFTypeRef(),
                alertTitle: ptr::null(),
                alertPrompt: ptr::null(),
                accessRef: ptr::null_mut(),
                keyUsage: ptr::null(),
                keyAttributes: ptr::null(),
            };
            let mut data = ptr::null();
            // SAFETY: id en pw leven tot na de aanroep; data is een CFData volgens de create-regel.
            let status = unsafe { SecItemExport(id.as_CFTypeRef(), kSecFormatPKCS12, 0, &params, &mut data) };
            if status != 0 || data.is_null() {
                bail!("export geweigerd of mislukt (OSStatus {status})");
            }
            let data = unsafe { CFData::wrap_under_create_rule(data) };
            return Ok(data.bytes().to_vec());
        }
        bail!("identiteit niet gevonden")
    }
}

/// Een willekeurig wachtwoord voor één `.p12`.
pub fn nieuw_wachtwoord() -> String {
    use rand::Rng;
    const TEKENS: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz23456789";
    let mut r = rand::rngs::OsRng;
    (0..32).map(|_| TEKENS[r.gen_range(0..TEKENS.len())] as char).collect()
}

/// Opdrachtregel voor PowerShell 5.1 met het script als UTF-16LE in base64.
/// Alleen voor scripts zonder geheimen: de opdrachtregel is zichtbaar.
pub fn powershell(script: &str) -> Vec<String> {
    let mut b = Vec::with_capacity(script.len() * 2);
    for u in script.encode_utf16() {
        b.extend_from_slice(&u.to_le_bytes());
    }
    ["powershell", "-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-EncodedCommand"]
        .iter()
        .map(|s| s.to_string())
        .chain([B64.encode(&b)])
        .collect()
}

fn ps_tekst(s: &str) -> String {
    format!("'{}'", s.replace('\'', "''"))
}

fn draai_ps(uit: &dyn Uitvoerder, script: &str) -> Result<String> {
    let a = powershell(script);
    let args: Vec<&str> = a[1..].iter().map(|s| s.as_str()).collect();
    let u = uit.draai(&a[0], &args, None)?;
    if !u.ok() {
        bail!("powershell: {}", u.fout().trim());
    }
    Ok(u.tekst())
}

const PS_KOP: &str = "$ErrorActionPreference = 'Stop'\n[Console]::OutputEncoding = [System.Text.Encoding]::UTF8\n";

/// Lijst van `Cert:\CurrentUser\My` met privésleutel, als JSON. Leest geen geheimen.
pub const PS_LIJST: &str = r#"
$uit = @()
foreach ($c in Get-ChildItem Cert:\CurrentUser\My) {
  if (-not $c.HasPrivateKey) { continue }
  $exp = $false; $prov = ''
  # CngExportPolicies: AllowExport (1) of AllowPlaintextExport (2); beide mogen naar een .pfx.
  try {
    $k = [System.Security.Cryptography.X509Certificates.RSACertificateExtensions]::GetRSAPrivateKey($c)
    if (-not $k) { $k = [System.Security.Cryptography.X509Certificates.ECDsaCertificateExtensions]::GetECDsaPrivateKey($c) }
    if ($k -is [System.Security.Cryptography.RSACng] -or $k -is [System.Security.Cryptography.ECDsaCng]) {
      $prov = $k.Key.Provider.Provider
      $exp = ([int]$k.Key.ExportPolicy -band 3) -ne 0
    } elseif ($k -is [System.Security.Cryptography.RSACryptoServiceProvider]) {
      $prov = $k.CspKeyContainerInfo.ProviderName
      $exp = $k.CspKeyContainerInfo.Exportable
    }
  } catch { }
  $naam = $c.FriendlyName
  if (-not $naam) { $naam = $c.GetNameInfo([System.Security.Cryptography.X509Certificates.X509NameType]::SimpleName, $false) }
  if ($c.Issuer -match 'MS-Organization-|Microsoft Intune') { $naam = 'MS-Organization-' + $naam }
  $uit += [pscustomobject]@{ sha1 = $c.Thumbprint; naam = [string]$naam; verlopen = ($c.NotAfter -lt (Get-Date)); exporteerbaar = [bool]$exp; aanbieder = [string]$prov }
}
ConvertTo-Json -InputObject @($uit) -Compress
"#;

/// Exporteert één certificaat; het wachtwoord maakt PowerShell zelf en komt via stdout.
fn ps_export(sha1: &str) -> String {
    format!(
        r#"{PS_KOP}$c = Get-Item -LiteralPath ('Cert:\CurrentUser\My\' + {sha})
$b = New-Object byte[] 24
[System.Security.Cryptography.RandomNumberGenerator]::Create().GetBytes($b)
$pw = [Convert]::ToBase64String($b).Replace('+','a').Replace('/','b').Replace('=','')
$s = ConvertTo-SecureString -String $pw -AsPlainText -Force
$d = $c.Export([System.Security.Cryptography.X509Certificates.X509ContentType]::Pkcs12, $s)
ConvertTo-Json -Compress -InputObject ([pscustomobject]@{{ wachtwoord = $pw; p12 = [Convert]::ToBase64String($d) }})
"#,
        sha = ps_tekst(sha1)
    )
}

/// Zet alle certificaten uit `certificaten.json` neer die er nog niet zijn. Het script
/// leest de wachtwoorden zelf uit het bestand in de ontvangen map.
fn ps_import(map: &Path) -> String {
    format!(
        r#"{PS_KOP}$map = {map}
$lijst = ConvertFrom-Json ([System.IO.File]::ReadAllText((Join-Path $map 'certificaten.json')))
$uit = @()
foreach ($e in $lijst) {{
  $pad = 'Cert:\CurrentUser\My\' + $e.sha1
  if (Test-Path -LiteralPath $pad) {{ $uit += [pscustomobject]@{{ sha1 = $e.sha1; uitkomst = 'stond' }}; continue }}
  try {{
    $s = ConvertTo-SecureString -String $e.wachtwoord -AsPlainText -Force
    Import-PfxCertificate -FilePath (Join-Path $map $e.bestand) -CertStoreLocation Cert:\CurrentUser\My -Password $s -Exportable | Out-Null
    if ((Test-Path -LiteralPath $pad) -and (Get-Item -LiteralPath $pad).HasPrivateKey) {{ $u = 'gezet' }} else {{ $u = 'mislukt' }}
  }} catch {{ $u = 'mislukt' }}
  $uit += [pscustomobject]@{{ sha1 = $e.sha1; uitkomst = $u }}
}}
ConvertTo-Json -InputObject @($uit) -Compress
"#,
        map = ps_tekst(&map.to_string_lossy())
    )
}

/// Tegen-opdracht op Windows: certificaat en sleutel weg.
pub fn ps_verwijder(sha1: &str) -> Vec<String> {
    powershell(&format!("Remove-Item -LiteralPath ('Cert:\\CurrentUser\\My\\' + {}) -DeleteKey -ErrorAction SilentlyContinue", ps_tekst(sha1)))
}

/// Lees de JSON van PowerShell: een lijst, één object of niets.
fn lees_ps_lijst<T: for<'de> Deserialize<'de>>(tekst: &str) -> Result<Vec<T>> {
    let s = tekst.trim().trim_start_matches('\u{feff}');
    if s.is_empty() {
        return Ok(vec![]);
    }
    let v: serde_json::Value = serde_json::from_str(s)?;
    Ok(match v {
        serde_json::Value::Array(a) => a.into_iter().filter_map(|x| serde_json::from_value(x).ok()).collect(),
        serde_json::Value::Null => vec![],
        x => serde_json::from_value(x).map(|i| vec![i]).unwrap_or_default(),
    })
}

/// De inlogsleutelhanger: een opgegeven proefsleutelhanger, anders die in de thuismap.
fn inlogsleutelhanger(eigen: &Option<PathBuf>, thuis: &Path) -> Option<PathBuf> {
    if let Some(p) = eigen {
        return Some(p.clone());
    }
    let login = onder(thuis, "Library/Keychains/login.keychain-db");
    login.is_file().then_some(login)
}

/// Identiteiten in een Mac-sleutelhanger (zonder vraag).
pub fn mac_lijst(uit: &dyn Uitvoerder, kc: Option<&Path>) -> Result<Vec<Identiteit>> {
    let mut args = vec!["find-identity".to_string()];
    if let Some(k) = kc {
        args.push(k.to_string_lossy().into_owned());
    }
    let a: Vec<&str> = args.iter().map(|s| s.as_str()).collect();
    let u = uit.draai("security", &a, None)?;
    if !u.ok() {
        bail!("find-identity: {}", u.fout().trim());
    }
    Ok(lees_find_identity(&u.tekst()))
}

pub fn windows_lijst(uit: &dyn Uitvoerder) -> Result<Vec<Identiteit>> {
    lees_ps_lijst(&draai_ps(uit, &format!("{PS_KOP}{PS_LIJST}"))?)
}

/// Wat er per certificaat in `certificaten.json` staat.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Bewaard {
    pub sha1: String,
    pub naam: String,
    /// Bestandsnaam van de `.p12` in de map van het onderdeel.
    pub bestand: String,
    pub wachtwoord: String,
}

fn namen(lijst: &[&Identiteit]) -> String {
    let mut n: Vec<String> = lijst.iter().take(3).map(|i| format!("\"{}\"", i.naam)).collect();
    if lijst.len() > 3 {
        n.push("...".into());
    }
    n.join(", ")
}

fn tekst_niet_mee(n: usize) -> crate::model::Tekst {
    t(
        &format!("{n} certificaten kunnen niet mee: hun sleutel mag het apparaat niet uit (bijvoorbeeld omdat hij in de beveiligingschip of op een smartcard zit)."),
        &format!("{n} certificates cannot move: their key may not leave the device (for example because it is in the security chip or on a smart card)."),
    )
}

pub struct CertificatenVerzamelaar {
    /// Mac: een andere sleutelhanger dan de inlogsleutelhanger (tests en proeven).
    pub sleutelhanger: Option<PathBuf>,
    pub export: Arc<dyn MacExport>,
}

impl CertificatenVerzamelaar {
    pub fn echt(sleutelhanger: Option<PathBuf>) -> Self {
        CertificatenVerzamelaar { sleutelhanger, export: Arc::new(EchtMacExport) }
    }
}

impl Verzamelaar for CertificatenVerzamelaar {
    fn naam(&self) -> &'static str {
        "certificaten"
    }

    fn scan(&self, omg: &Omgeving) -> Result<Vec<Onderdeel>> {
        let lijst = match omg.apparaat.os {
            Os::Mac => {
                let Some(kc) = inlogsleutelhanger(&self.sleutelhanger, &omg.thuis) else { return Ok(vec![]) };
                mac_lijst(omg.uitvoerder.as_ref(), Some(&kc)).unwrap_or_default()
            }
            Os::Windows => windows_lijst(omg.uitvoerder.as_ref()).unwrap_or_default(),
        };
        let eigen: Vec<Identiteit> = lijst.into_iter().filter(|i| is_eigen(&i.naam)).collect();
        let mee: Vec<&Identiteit> = eigen.iter().filter(|i| i.exporteerbaar).collect();
        let vast: Vec<&Identiteit> = eigen.iter().filter(|i| !i.exporteerbaar).collect();
        if eigen.is_empty() {
            return Ok(vec![]);
        }
        let n = mee.len();
        let mac = omg.apparaat.os == Os::Mac;
        let mut uitleg = if n == 0 {
            tekst_niet_mee(vast.len())
        } else if mac && n > VEEL_VRAGEN {
            t(
                &format!("{n} certificaten met sleutel, zoals {}. Staat uit: je Mac kan {n} keer om je wachtwoord vragen.", namen(&mee)),
                &format!("{n} certificates with key, such as {}. Off by default: your Mac may ask for your password {n} times.", namen(&mee)),
            )
        } else if mac {
            t(
                &format!("{n} certificaten met sleutel: {}. Je Mac kan per certificaat om je wachtwoord vragen.", namen(&mee)),
                &format!("{n} certificates with key: {}. Your Mac may ask for your password for each one.", namen(&mee)),
            )
        } else {
            t(&format!("{n} certificaten met sleutel: {}", namen(&mee)), &format!("{n} certificates with key: {}", namen(&mee)))
        };
        if n > 0 && !vast.is_empty() {
            let v = tekst_niet_mee(vast.len());
            uitleg = t(&format!("{} {}", uitleg.nl, v.nl), &format!("{} {}", uitleg.en, v.en));
        }
        let dekking = if vast.is_empty() { Dekking::Volledig } else { Dekking::Deels(tekst_niet_mee(vast.len())) };
        Ok(vec![Onderdeel {
            id: ID.into(),
            soort: Soort::Sleutels,
            naam: t("Certificaten met sleutel", "Certificates with private key"),
            uitleg: Some(uitleg),
            grootte: 4096 * n as u64,
            aantal: Some(n as u64),
            standaard_aan: !mac || n <= VEEL_VRAGEN,
            hoort_bij: None,
            naar_mac: dekking.clone(),
            naar_windows: dekking,
            icoon: None,
            vraagt: if mac && n > 0 { vec![Toestemming::Sleutelhanger { aantal: n as u32 }] } else { vec![] },
            sluit_eerst: vec![],
            meta: serde_json::json!({ "identiteiten": eigen }),
        }])
    }

    fn inpakken(&self, o: &Onderdeel, pak: &mut dyn Inpakker, omg: &Omgeving) -> Result<OnderdeelInhoud> {
        let lijst: Vec<Identiteit> = serde_json::from_value(o.meta.get("identiteiten").cloned().unwrap_or_default()).unwrap_or_default();
        let kc = inlogsleutelhanger(&self.sleutelhanger, &omg.thuis);
        let mut bewaard = vec![];
        let mut niet_gelezen = vec![];
        let niet_mee: Vec<String> = lijst.iter().filter(|i| !i.exporteerbaar).map(|i| i.naam.clone()).collect();
        for i in lijst.iter().filter(|i| i.exporteerbaar) {
            if pak.geannuleerd() {
                bail!("geannuleerd");
            }
            if omg.proef {
                continue;
            }
            let r: Result<(Vec<u8>, String)> = match omg.apparaat.os {
                Os::Mac => {
                    let pw = nieuw_wachtwoord();
                    self.export.exporteer(kc.as_deref(), &i.sha1, &pw).map(|d| (d, pw))
                }
                Os::Windows => (|| {
                    #[derive(Deserialize)]
                    struct Uit {
                        wachtwoord: String,
                        p12: String,
                    }
                    let u: Uit = serde_json::from_str(draai_ps(omg.uitvoerder.as_ref(), &ps_export(&i.sha1))?.trim().trim_start_matches('\u{feff}'))?;
                    Ok((B64.decode(u.p12.trim())?, u.wachtwoord))
                })(),
            };
            match r {
                Ok((data, wachtwoord)) if !data.is_empty() => {
                    let bestand = format!("{}.p12", i.sha1);
                    pak.gegevens(&bestand, &data)?;
                    bewaard.push(Bewaard { sha1: i.sha1.clone(), naam: i.naam.clone(), bestand, wachtwoord });
                }
                _ => niet_gelezen.push(i.naam.clone()),
            }
        }
        pak.gegevens("certificaten.json", &serde_json::to_vec(&bewaard)?)?;
        Ok(OnderdeelInhoud {
            id: o.id.clone(),
            soort: o.soort,
            naam: o.naam.clone(),
            code: CODE.into(),
            map: onderdeel_map(&o.id),
            hoort_bij: None,
            grootte: 0,
            meta: serde_json::json!({ "os": os_str(omg.apparaat.os), "aantal": bewaard.len(), "niet_gelezen": niet_gelezen, "niet_mee": niet_mee }),
        })
    }
}

pub struct CertificatenHersteller {
    /// Mac: een andere sleutelhanger dan de inlogsleutelhanger (tests en proeven).
    pub sleutelhanger: Option<PathBuf>,
}

/// Zet een waarde tussen aanhalingstekens voor `security -i`.
fn citeer(s: &str) -> Result<String> {
    if s.contains('"') || s.contains('\n') {
        bail!("pad met een teken dat security -i niet aankan");
    }
    Ok(format!("\"{s}\""))
}

/// Opdrachten voor `security -i` die alle `.p12`'s importeren. Geheimen alleen hierin (stdin).
pub fn mac_import_invoer(lijst: &[&Bewaard], map: &Path, kc: Option<&Path>) -> Result<String> {
    let mut s = String::new();
    for b in lijst {
        s.push_str(&format!("import {} -f pkcs12 -P {}", citeer(&map.join(&b.bestand).to_string_lossy())?, citeer(&b.wachtwoord)?));
        if let Some(k) = kc {
            s.push_str(&format!(" -k {}", citeer(&k.to_string_lossy())?));
        }
        s.push_str(" -T /usr/bin/codesign -T /usr/bin/security -T /usr/bin/productsign\n");
    }
    Ok(s)
}

fn lijst_namen(n: &[String]) -> String {
    n.iter().map(|x| format!("\"{x}\"")).collect::<Vec<_>>().join(", ")
}

impl Hersteller for CertificatenHersteller {
    fn codes(&self) -> &'static [&'static str] {
        &[CODE]
    }

    fn neerzetten(&self, inhoud: &OnderdeelInhoud, map: &Path, h: &mut Herstel) -> Result<Uitkomst> {
        let mut u = Uitkomst::gelukt(&inhoud.id);
        let lijst: Vec<Bewaard> = serde_json::from_slice(&fs::read(map.join("certificaten.json"))?)?;
        let strings = |k: &str| -> Vec<String> { serde_json::from_value(inhoud.meta.get(k).cloned().unwrap_or_default()).unwrap_or_default() };
        let (niet_gelezen, niet_mee) = (strings("niet_gelezen"), strings("niet_mee"));
        let uit = h.uitvoerder.clone();
        let (mut gezet, mut stond, mut mislukt) = (vec![], 0usize, vec![]);
        match h.doel.os {
            Os::Mac => {
                let kc = inlogsleutelhanger(&self.sleutelhanger, &h.thuis);
                let voor: BTreeSet<String> = mac_lijst(uit.as_ref(), kc.as_deref())?.into_iter().map(|i| i.sha1).collect();
                let nieuw: Vec<&Bewaard> = lijst.iter().filter(|b| !voor.contains(&b.sha1.to_ascii_uppercase())).collect();
                stond = lijst.len() - nieuw.len();
                if !nieuw.is_empty() {
                    let invoer = mac_import_invoer(&nieuw, map, kc.as_deref())?;
                    uit.draai("security", &["-i"], Some(invoer.as_bytes()))?;
                    let na: BTreeSet<String> = mac_lijst(uit.as_ref(), kc.as_deref())?.into_iter().map(|i| i.sha1).collect();
                    for b in nieuw {
                        if na.contains(&b.sha1.to_ascii_uppercase()) {
                            let mut tegen = vec!["delete-identity".to_string(), "-Z".into(), b.sha1.clone()];
                            if let Some(k) = &kc {
                                tegen.push(k.to_string_lossy().into_owned());
                            }
                            let r: Vec<&str> = tegen.iter().map(|s| s.as_str()).collect();
                            h.bij_terugdraaien("security", &r);
                            gezet.push(b.naam.clone());
                        } else {
                            mislukt.push(b.naam.clone());
                        }
                    }
                }
            }
            Os::Windows => {
                #[derive(Deserialize)]
                struct Regel {
                    sha1: String,
                    uitkomst: String,
                }
                let regels: Vec<Regel> = if lijst.is_empty() { vec![] } else { lees_ps_lijst(&draai_ps(uit.as_ref(), &ps_import(map))?)? };
                for b in &lijst {
                    match regels.iter().find(|r| r.sha1.eq_ignore_ascii_case(&b.sha1)).map(|r| r.uitkomst.as_str()) {
                        Some("gezet") => {
                            let tegen = ps_verwijder(&b.sha1);
                            let r: Vec<&str> = tegen[1..].iter().map(|s| s.as_str()).collect();
                            h.bij_terugdraaien(&tegen[0], &r);
                            gezet.push(b.naam.clone());
                        }
                        Some("stond") => stond += 1,
                        _ => mislukt.push(b.naam.clone()),
                    }
                }
            }
        }
        if !gezet.is_empty() {
            u.regels.push(t(&format!("{} certificaten gezet: {}", gezet.len(), lijst_namen(&gezet)), &format!("{} certificates restored: {}", gezet.len(), lijst_namen(&gezet))));
            if h.doel.os == Os::Mac {
                u.regels.push(t(
                    "De eerste keer dat een programma een certificaat gebruikt, kan je Mac vragen of dat mag. Typ je wachtwoord en kies Altijd toestaan.",
                    "The first time an app uses a certificate, your Mac may ask if that is OK. Enter your password and choose Always Allow.",
                ));
            }
        }
        if stond > 0 {
            u.regels.push(t(&format!("{stond} stonden er al en zijn niet veranderd"), &format!("{stond} were already there and were left alone")));
        }
        if !mislukt.is_empty() {
            u.status = Status::Deels;
            u.regels.push(t(&format!("{} certificaten lukten niet: {}", mislukt.len(), lijst_namen(&mislukt)), &format!("{} certificates failed: {}", mislukt.len(), lijst_namen(&mislukt))));
        }
        if !niet_gelezen.is_empty() {
            u.status = Status::Deels;
            u.regels.push(t(
                &format!("{} konden op het oude apparaat niet gelezen worden (geweigerd, of de sleutel mag er niet uit): {}", niet_gelezen.len(), lijst_namen(&niet_gelezen)),
                &format!("{} could not be read on the old device (denied, or the key may not leave it): {}", niet_gelezen.len(), lijst_namen(&niet_gelezen)),
            ));
        }
        if !niet_mee.is_empty() {
            u.status = Status::Deels;
            u.handmatig.push(Stap {
                tekst: t(
                    &format!(
                        "Deze certificaten konden niet mee, ook niet met Hop: {}. Hun sleutel mag je oude computer niet uit, bijvoorbeeld omdat hij in de beveiligingschip of op een smartcard zit. Vraag een nieuw certificaat aan bij wie het je gaf, bijvoorbeeld je werk of school.",
                        lijst_namen(&niet_mee)
                    ),
                    &format!(
                        "These certificates could not move, not even with Hop: {}. Their key may not leave your old computer, for example because it is in the security chip or on a smart card. Ask whoever gave it to you, such as your work or school, for a new one.",
                        lijst_namen(&niet_mee)
                    ),
                ),
                open: None,
                knop: None,
            });
        }
        if gezet.is_empty() && stond == 0 && mislukt.is_empty() && niet_gelezen.is_empty() && niet_mee.is_empty() {
            u.status = Status::Overgeslagen;
        } else if gezet.is_empty() && stond == 0 && u.status == Status::Deels && niet_mee.is_empty() {
            u.status = Status::Mislukt;
        }
        Ok(u)
    }
}
