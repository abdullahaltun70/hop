//! Windows-referentiebeheer (Credential Manager): generieke referenties van de
//! gebruiker via CredEnumerateW, CredReadW en CredWriteW. Achter een trait zodat
//! tests een nagemaakte versie gebruiken.

use anyhow::Result;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Referentie {
    /// TargetName, bijvoorbeeld "git:https://github.com".
    pub doel: String,
    pub gebruiker: String,
    /// CredentialBlob als base64 (kan binair zijn).
    pub geheim: String,
    /// CRED_PERSIST_*: 2 = dit apparaat, 3 = zwervend profiel.
    pub bewaren: u32,
    pub opmerking: Option<String>,
}

pub trait Referenties: Send + Sync {
    /// Alle generieke referenties van de gebruiker, met geheim.
    fn lijst(&self) -> Result<Vec<Referentie>>;
    /// Bestaat er al een generieke referentie met dit doel?
    fn bestaat(&self, doel: &str) -> Result<bool>;
    fn schrijf(&self, r: &Referentie) -> Result<()>;
}

/// Referenties die aan dit apparaat of aan een Microsoft-account vastzitten en
/// elders niets doen (of alleen verwarren). Ze komen niet mee.
pub fn hoort_bij_apparaat(doel: &str) -> bool {
    const WEG: &[&str] = &[
        "MicrosoftAccount:", "WindowsLive:", "virtualapp/didlogical", "XboxLive", "Xbl", "MicrosoftOffice", "Microsoft_OC1",
        "OneDrive Cached Credential", "SSO_POP_Device", "SSO_POP_User", "msteams", "MicrosoftEdge", "Microsoft:", "LegacyGeneric:target=MicrosoftAccount",
        "AzureAD", "WinRT", "TERMSRV/", "Windows Hello",
    ];
    WEG.iter().any(|w| doel.starts_with(w))
}

pub struct EchtReferenties;

#[cfg(windows)]
mod win {
    use super::Referentie;
    use anyhow::{bail, Result};
    use base64_b::Engine;
    use windows_sys_b::Win32::Security::Credentials::{CredEnumerateW, CredFree, CredReadW, CredWriteW, CREDENTIALW, CRED_TYPE_GENERIC};

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    unsafe fn lees_wide(p: *const u16) -> String {
        if p.is_null() {
            return String::new();
        }
        let mut n = 0;
        while *p.add(n) != 0 {
            n += 1;
        }
        String::from_utf16_lossy(std::slice::from_raw_parts(p, n))
    }

    pub fn lijst() -> Result<Vec<Referentie>> {
        let mut aantal: u32 = 0;
        let mut lijst: *mut *mut CREDENTIALW = std::ptr::null_mut();
        // SAFETY: Windows vult aantal en lijst; daarna CredFree.
        let ok = unsafe { CredEnumerateW(std::ptr::null(), 0, &mut aantal, &mut lijst) };
        if ok == 0 {
            let e = std::io::Error::last_os_error();
            // ERROR_NOT_FOUND (1168): geen referenties.
            if e.raw_os_error() == Some(1168) {
                return Ok(vec![]);
            }
            bail!("CredEnumerateW mislukt ({e})");
        }
        let mut uit = vec![];
        for i in 0..aantal as usize {
            // SAFETY: i < aantal; elke pointer is een geldige CREDENTIALW.
            let c = unsafe { &**lijst.add(i) };
            if c.Type != CRED_TYPE_GENERIC {
                continue;
            }
            let geheim = if c.CredentialBlob.is_null() {
                vec![]
            } else {
                unsafe { std::slice::from_raw_parts(c.CredentialBlob, c.CredentialBlobSize as usize).to_vec() }
            };
            let opmerking = unsafe { lees_wide(c.Comment) };
            uit.push(Referentie {
                doel: unsafe { lees_wide(c.TargetName) },
                gebruiker: unsafe { lees_wide(c.UserName) },
                geheim: base64_b::engine::general_purpose::STANDARD.encode(geheim),
                bewaren: c.Persist,
                opmerking: if opmerking.is_empty() { None } else { Some(opmerking) },
            });
        }
        unsafe { CredFree(lijst as _) };
        Ok(uit)
    }

    pub fn bestaat(doel: &str) -> Result<bool> {
        let w = wide(doel);
        let mut p: *mut CREDENTIALW = std::ptr::null_mut();
        // SAFETY: w eindigt op 0; p wordt door Windows gevuld.
        let ok = unsafe { CredReadW(w.as_ptr(), CRED_TYPE_GENERIC, 0, &mut p) };
        if ok != 0 {
            unsafe { CredFree(p as _) };
        }
        Ok(ok != 0)
    }

    pub fn schrijf(r: &Referentie) -> Result<()> {
        let mut doel = wide(&r.doel);
        let mut gebruiker = wide(&r.gebruiker);
        let mut opm = r.opmerking.as_deref().map(wide);
        let mut geheim = base64_b::engine::general_purpose::STANDARD.decode(&r.geheim)?;
        // SAFETY: nul-geïnitialiseerd is een geldige CREDENTIALW.
        let mut c: CREDENTIALW = unsafe { std::mem::zeroed() };
        c.Type = CRED_TYPE_GENERIC;
        c.TargetName = doel.as_mut_ptr();
        c.UserName = gebruiker.as_mut_ptr();
        c.Comment = opm.as_mut().map(|o| o.as_mut_ptr()).unwrap_or(std::ptr::null_mut());
        c.CredentialBlobSize = geheim.len() as u32;
        c.CredentialBlob = geheim.as_mut_ptr();
        c.Persist = if r.bewaren == 0 { 2 } else { r.bewaren };
        // SAFETY: alle velden wijzen naar buffers die tot na de aanroep leven.
        let ok = unsafe { CredWriteW(&c, 0) };
        if ok == 0 {
            bail!("CredWriteW mislukt ({})", std::io::Error::last_os_error());
        }
        Ok(())
    }
}

impl Referenties for EchtReferenties {
    #[cfg(windows)]
    fn lijst(&self) -> Result<Vec<Referentie>> {
        win::lijst()
    }
    #[cfg(windows)]
    fn bestaat(&self, doel: &str) -> Result<bool> {
        win::bestaat(doel)
    }
    #[cfg(windows)]
    fn schrijf(&self, r: &Referentie) -> Result<()> {
        win::schrijf(r)
    }
    #[cfg(not(windows))]
    fn lijst(&self) -> Result<Vec<Referentie>> {
        Ok(vec![])
    }
    #[cfg(not(windows))]
    fn bestaat(&self, _doel: &str) -> Result<bool> {
        Ok(false)
    }
    #[cfg(not(windows))]
    fn schrijf(&self, _r: &Referentie) -> Result<()> {
        anyhow::bail!("referentiebeheer bestaat alleen op Windows")
    }
}

/// Nagemaakt referentiebeheer voor tests.
#[derive(Default)]
pub struct NepReferenties {
    pub inhoud: std::sync::Mutex<Vec<Referentie>>,
}

impl Referenties for NepReferenties {
    fn lijst(&self) -> Result<Vec<Referentie>> {
        Ok(self.inhoud.lock().unwrap().clone())
    }
    fn bestaat(&self, doel: &str) -> Result<bool> {
        Ok(self.inhoud.lock().unwrap().iter().any(|r| r.doel == doel))
    }
    fn schrijf(&self, r: &Referentie) -> Result<()> {
        self.inhoud.lock().unwrap().push(r.clone());
        Ok(())
    }
}
