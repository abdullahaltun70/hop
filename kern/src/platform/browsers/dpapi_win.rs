//! DPAPI (Windows): de sleutel waarmee Chromium en Electron-apps hun gegevens
//! versleutelen staat in `Local State` als `"DPAPI" + CryptProtectData(sleutel)`.
//! Die blob is aan de Windows-gebruiker van dit apparaat gebonden; op een ander
//! apparaat moet hij opnieuw beschermd worden.
//!
//! Achter een trait, zodat tests (ook op de Mac) een nagemaakte versie gebruiken.

use anyhow::Result;

pub trait Dpapi: Send + Sync {
    /// CryptProtectData voor de huidige gebruiker.
    fn beschermen(&self, data: &[u8]) -> Result<Vec<u8>>;
    /// CryptUnprotectData voor de huidige gebruiker.
    fn ontgrendelen(&self, data: &[u8]) -> Result<Vec<u8>>;
}

/// De echte DPAPI van Windows. Op andere systemen geeft elke aanroep een fout.
pub struct EchtDpapi;

#[cfg(windows)]
mod win {
    use anyhow::{bail, Result};
    use windows_sys_b::Win32::Foundation::LocalFree;
    use windows_sys_b::Win32::Security::Cryptography::{
        CryptProtectData, CryptUnprotectData, CRYPTPROTECT_UI_FORBIDDEN, CRYPT_INTEGER_BLOB,
    };

    fn blob_uit(b: &CRYPT_INTEGER_BLOB) -> Vec<u8> {
        if b.pbData.is_null() {
            return vec![];
        }
        // SAFETY: Windows gaf cbData bytes op pbData terug; daarna geven we het vrij.
        let v = unsafe { std::slice::from_raw_parts(b.pbData, b.cbData as usize).to_vec() };
        unsafe { LocalFree(b.pbData as _) };
        v
    }

    pub fn beschermen(data: &[u8]) -> Result<Vec<u8>> {
        let invoer = CRYPT_INTEGER_BLOB { cbData: data.len() as u32, pbData: data.as_ptr() as *mut u8 };
        let mut uit = CRYPT_INTEGER_BLOB { cbData: 0, pbData: std::ptr::null_mut() };
        // SAFETY: alle pointers wijzen naar geldige blobs of zijn null waar dat mag.
        let ok = unsafe {
            CryptProtectData(&invoer, std::ptr::null(), std::ptr::null(), std::ptr::null(), std::ptr::null(), CRYPTPROTECT_UI_FORBIDDEN, &mut uit)
        };
        if ok == 0 {
            bail!("CryptProtectData mislukt ({})", std::io::Error::last_os_error());
        }
        Ok(blob_uit(&uit))
    }

    pub fn ontgrendelen(data: &[u8]) -> Result<Vec<u8>> {
        let invoer = CRYPT_INTEGER_BLOB { cbData: data.len() as u32, pbData: data.as_ptr() as *mut u8 };
        let mut uit = CRYPT_INTEGER_BLOB { cbData: 0, pbData: std::ptr::null_mut() };
        // SAFETY: zie boven.
        let ok = unsafe {
            CryptUnprotectData(&invoer, std::ptr::null_mut(), std::ptr::null(), std::ptr::null(), std::ptr::null(), CRYPTPROTECT_UI_FORBIDDEN, &mut uit)
        };
        if ok == 0 {
            bail!("CryptUnprotectData mislukt ({})", std::io::Error::last_os_error());
        }
        Ok(blob_uit(&uit))
    }
}

impl Dpapi for EchtDpapi {
    #[cfg(windows)]
    fn beschermen(&self, data: &[u8]) -> Result<Vec<u8>> {
        win::beschermen(data)
    }
    #[cfg(windows)]
    fn ontgrendelen(&self, data: &[u8]) -> Result<Vec<u8>> {
        win::ontgrendelen(data)
    }
    #[cfg(not(windows))]
    fn beschermen(&self, _data: &[u8]) -> Result<Vec<u8>> {
        anyhow::bail!("DPAPI bestaat alleen op Windows")
    }
    #[cfg(not(windows))]
    fn ontgrendelen(&self, _data: &[u8]) -> Result<Vec<u8>> {
        anyhow::bail!("DPAPI bestaat alleen op Windows")
    }
}

/// Nagemaakte DPAPI voor tests: zet een vaste kop ervoor en draait de bytes om.
/// Een blob van een "andere machine" (andere kop) geeft een fout, net als echt.
pub struct NepDpapi {
    pub machine: Vec<u8>,
}

impl Dpapi for NepDpapi {
    fn beschermen(&self, data: &[u8]) -> Result<Vec<u8>> {
        let mut v = self.machine.clone();
        v.extend(data.iter().rev());
        Ok(v)
    }
    fn ontgrendelen(&self, data: &[u8]) -> Result<Vec<u8>> {
        match data.strip_prefix(self.machine.as_slice()) {
            Some(rest) => Ok(rest.iter().rev().copied().collect()),
            None => anyhow::bail!("blob van een ander apparaat"),
        }
    }
}

/// Lees de os_crypt-sleutel uit de JSON van `Local State` (base64 van "DPAPI" + blob).
pub fn sleutel_uit_local_state(local_state: &serde_json::Value, dpapi: &dyn Dpapi) -> Result<Option<[u8; 32]>> {
    use base64_b::Engine;
    let Some(b64) = local_state.pointer("/os_crypt/encrypted_key").and_then(|v| v.as_str()) else {
        return Ok(None);
    };
    let ruw = base64_b::engine::general_purpose::STANDARD.decode(b64)?;
    let Some(blob) = ruw.strip_prefix(b"DPAPI") else {
        anyhow::bail!("onbekend formaat van os_crypt.encrypted_key");
    };
    let sleutel = dpapi.ontgrendelen(blob)?;
    let arr: [u8; 32] = sleutel.as_slice().try_into().map_err(|_| anyhow::anyhow!("sleutel heeft niet 32 bytes"))?;
    Ok(Some(arr))
}

/// Zet de os_crypt-sleutel in `Local State`, beschermd voor de gebruiker van dit apparaat.
/// Haalt de app-gebonden sleutel (v20) van het oude apparaat weg; die werkt hier toch niet.
pub fn sleutel_in_local_state(local_state: &mut serde_json::Value, sleutel: &[u8; 32], dpapi: &dyn Dpapi) -> Result<()> {
    use base64_b::Engine;
    let mut ruw = b"DPAPI".to_vec();
    ruw.extend(dpapi.beschermen(sleutel)?);
    let b64 = base64_b::engine::general_purpose::STANDARD.encode(ruw);
    if !local_state.is_object() {
        *local_state = serde_json::json!({});
    }
    let obj = local_state.as_object_mut().expect("object");
    let os = obj.entry("os_crypt").or_insert_with(|| serde_json::json!({}));
    if !os.is_object() {
        *os = serde_json::json!({});
    }
    let os = os.as_object_mut().expect("object");
    os.insert("encrypted_key".into(), serde_json::Value::String(b64));
    os.remove("app_bound_encrypted_key");
    Ok(())
}
