//! Versleuteling van Chromium-gegevens (cookies, wachtwoorden), Mac en Windows.
//!
//! Mac: waarde begint met "v10" of "v11", daarna AES-128-CBC met PKCS7, IV van
//! 16 spaties, sleutel = PBKDF2-HMAC-SHA1(wachtwoord uit de sleutelhanger, zout,
//! 1003 rondes, 16 bytes). Zout "saltysalt" voor v10 (de standaard profielmap).
//! Sinds Chrome 14x gebruikt Chrome met een eigen `--user-data-dir` "v11" met zout
//! "pepper" en weigert dan v10 (bescherming tegen gegevensdieven; gemeten met
//! Chrome 158 en gelezen in chrome/browser/browser_process_impl.cc).
//! Windows: "v10" (of "v11"), daarna 12 bytes nonce, AES-256-GCM met tag van 16.
//! De sleutel staat DPAPI-versleuteld in `Local State` (`os_crypt.encrypted_key`,
//! met voorvoegsel "DPAPI"). "v20" is app-gebonden (Chrome 127+ op Windows) en is
//! buiten die machine niet te ontsleutelen.
//! Cookiedatabases vanaf `meta.version` 24 zetten SHA-256(host_key) (32 bytes)
//! voor de platte waarde.

use aes::cipher::{block_padding::Pkcs7, BlockDecryptMut, BlockEncryptMut, KeyIvInit};
use aes_gcm::aead::{Aead, KeyInit};
use anyhow::{anyhow, bail, Result};
use sha2_b::{Digest, Sha256};

type CbcEnc = cbc::Encryptor<aes::Aes128>;
type CbcDec = cbc::Decryptor<aes::Aes128>;

/// Sleutel waarmee een browser zijn gegevens versleutelt.
#[derive(Clone, PartialEq, Eq)]
pub enum BrowserSleutel {
    /// Mac: afgeleid van het wachtwoord in "<Browser> Safe Storage".
    /// `v10` met zout "saltysalt", `v11` met zout "pepper".
    Cbc { v10: [u8; 16], v11: [u8; 16] },
    /// Windows: de 32 bytes uit `os_crypt.encrypted_key` (na DPAPI).
    Gcm([u8; 32]),
}

impl std::fmt::Debug for BrowserSleutel {
    // Nooit de sleutel zelf tonen.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            BrowserSleutel::Cbc { .. } => write!(f, "BrowserSleutel::Cbc(..)"),
            BrowserSleutel::Gcm(_) => write!(f, "BrowserSleutel::Gcm(..)"),
        }
    }
}

/// Wat ontsleutelen van één waarde opleverde.
#[derive(Debug, PartialEq, Eq)]
pub enum Ontsleuteld {
    /// Gelukt.
    Plat(Vec<u8>),
    /// Leeg veld: niets te doen.
    Leeg,
    /// App-gebonden (v20): kan alleen op de bronmachine.
    AppGebonden,
    /// Onbekend formaat of verkeerde sleutel.
    Fout,
}

impl BrowserSleutel {
    /// Mac: sleutel uit het wachtwoord van "<Browser> Safe Storage".
    pub fn mac(wachtwoord: &[u8]) -> BrowserSleutel {
        let mut v10 = [0u8; 16];
        let mut v11 = [0u8; 16];
        pbkdf2::pbkdf2_hmac::<sha1::Sha1>(wachtwoord, b"saltysalt", 1003, &mut v10);
        pbkdf2::pbkdf2_hmac::<sha1::Sha1>(wachtwoord, b"pepper", 1003, &mut v11);
        BrowserSleutel::Cbc { v10, v11 }
    }

    /// Nieuwe willekeurige Windows-sleutel.
    pub fn nieuw_gcm() -> Result<BrowserSleutel> {
        let mut k = [0u8; 32];
        getrandom_b::fill(&mut k).map_err(|e| anyhow!("willekeur: {e}"))?;
        Ok(BrowserSleutel::Gcm(k))
    }

    pub fn ontsleutel(&self, waarde: &[u8]) -> Ontsleuteld {
        if waarde.is_empty() {
            return Ontsleuteld::Leeg;
        }
        if waarde.len() < 3 {
            return Ontsleuteld::Fout;
        }
        let (kop, rest) = waarde.split_at(3);
        match (kop, self) {
            (b"v20", _) => Ontsleuteld::AppGebonden,
            (b"v10" | b"v11", BrowserSleutel::Cbc { v10, v11 }) => {
                let k = if kop == b"v10" { v10 } else { v11 };
                let mut buf = rest.to_vec();
                match CbcDec::new(k.into(), &[b' '; 16].into()).decrypt_padded_mut::<Pkcs7>(&mut buf) {
                    Ok(p) => Ontsleuteld::Plat(p.to_vec()),
                    Err(_) => Ontsleuteld::Fout,
                }
            }
            (b"v10" | b"v11", BrowserSleutel::Gcm(k)) => {
                if rest.len() < 12 + 16 {
                    return Ontsleuteld::Fout;
                }
                let (nonce, ct) = rest.split_at(12);
                let c = aes_gcm::Aes256Gcm::new(k.into());
                match c.decrypt(nonce.into(), ct) {
                    Ok(p) => Ontsleuteld::Plat(p),
                    Err(_) => Ontsleuteld::Fout,
                }
            }
            _ => Ontsleuteld::Fout,
        }
    }

    /// Versleutel in het formaat dat de browser van dit soort sleutel schrijft.
    /// `kop` is "v10" of "v11" (zelfde als de bron schreef, zie `kop_van`).
    pub fn versleutel(&self, plat: &[u8], kop: &[u8; 3]) -> Result<Vec<u8>> {
        if kop == b"v20" {
            bail!("app-gebonden versleuteling schrijven kan niet");
        }
        let mut uit = kop.to_vec();
        match self {
            BrowserSleutel::Cbc { v10, v11 } => {
                let k = if kop == b"v10" { v10 } else { v11 };
                let ct = CbcEnc::new(k.into(), &[b' '; 16].into()).encrypt_padded_vec_mut::<Pkcs7>(plat);
                uit.extend_from_slice(&ct);
            }
            BrowserSleutel::Gcm(k) => {
                let mut nonce = [0u8; 12];
                getrandom_b::fill(&mut nonce).map_err(|e| anyhow!("willekeur: {e}"))?;
                let c = aes_gcm::Aes256Gcm::new(k.into());
                let ct = c.encrypt((&nonce).into(), plat).map_err(|_| anyhow!("versleutelen mislukt"))?;
                uit.extend_from_slice(&nonce);
                uit.extend_from_slice(&ct);
            }
        }
        Ok(uit)
    }
}

/// SHA-256 van de host, het voorvoegsel in cookiedatabases vanaf versie 24.
pub fn host_hash(host_key: &str) -> [u8; 32] {
    let mut h = Sha256::new();
    h.update(host_key.as_bytes());
    h.finalize().into()
}

/// Het voorvoegsel ("v10"/"v11") van een waarde, als het er een van ons is.
pub fn kop_van(waarde: &[u8]) -> Option<[u8; 3]> {
    if waarde.len() >= 3 && (&waarde[..3] == b"v10" || &waarde[..3] == b"v11" || &waarde[..3] == b"v20") {
        Some([waarde[0], waarde[1], waarde[2]])
    } else {
        None
    }
}

/// Willekeurig wachtwoord voor "<Browser> Safe Storage" (zoals Chrome het zelf maakt:
/// 16 willekeurige bytes als base64).
pub fn nieuw_mac_wachtwoord() -> Result<String> {
    use base64_b::Engine;
    let mut b = [0u8; 16];
    getrandom_b::fill(&mut b).map_err(|e| anyhow!("willekeur: {e}"))?;
    Ok(base64_b::engine::general_purpose::STANDARD.encode(b))
}
