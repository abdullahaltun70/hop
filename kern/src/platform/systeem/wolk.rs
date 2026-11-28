//! Herkennen van bestanden die alleen in de cloud staan (iCloud Drive, OneDrive, enz.).
//!
//! Zulke bestanden NOOIT openen of lezen: dat laat het systeem ze downloaden. We kijken
//! alleen naar de vlaggen die `lstat` al geeft:
//! - Mac: `SF_DATALESS` (0x40000000) in `st_flags`;
//! - Windows: `FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS` (0x400000),
//!   `FILE_ATTRIBUTE_RECALL_ON_OPEN` (0x40000) of `FILE_ATTRIBUTE_OFFLINE` (0x1000).
//!
//! De vlag kun je als gewone gebruiker niet zelf zetten, dus tests gebruiken een eigen
//! `Wolk` die op naam herkent.

use std::fs::Metadata;
use std::path::Path;

pub const SF_DATALESS: u32 = 0x4000_0000;
pub const RECALL_ON_DATA_ACCESS: u32 = 0x0040_0000;
pub const RECALL_ON_OPEN: u32 = 0x0004_0000;
pub const OFFLINE: u32 = 0x0000_1000;

pub trait Wolk: Send + Sync {
    /// Staat dit bestand of deze map alleen in de cloud? `meta` komt van `symlink_metadata`.
    fn alleen_in_wolk(&self, pad: &Path, meta: &Metadata) -> bool;
}

/// Kijkt naar de echte vlaggen van het systeem.
pub struct EchteWolk;

impl Wolk for EchteWolk {
    #[allow(unused_variables)]
    fn alleen_in_wolk(&self, _pad: &Path, meta: &Metadata) -> bool {
        #[cfg(target_os = "macos")]
        {
            use std::os::macos::fs::MetadataExt;
            mac_vlag(meta.st_flags())
        }
        #[cfg(windows)]
        {
            use std::os::windows::fs::MetadataExt;
            win_vlag(meta.file_attributes())
        }
        #[cfg(not(any(target_os = "macos", windows)))]
        {
            false
        }
    }
}

pub fn mac_vlag(st_flags: u32) -> bool {
    st_flags & SF_DATALESS != 0
}

pub fn win_vlag(attributen: u32) -> bool {
    attributen & (RECALL_ON_DATA_ACCESS | RECALL_ON_OPEN | OFFLINE) != 0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vlaggen() {
        assert!(mac_vlag(0x4000_0020));
        assert!(!mac_vlag(0x20));
        assert!(win_vlag(0x0040_0020));
        assert!(win_vlag(0x1000));
        assert!(!win_vlag(0x20));
    }

    #[test]
    fn gewoon_bestand_is_niet_in_de_wolk() {
        let t = tempfile::tempdir().unwrap();
        let p = t.path().join("a.txt");
        std::fs::write(&p, "x").unwrap();
        assert!(!EchteWolk.alleen_in_wolk(&p, &p.symlink_metadata().unwrap()));
    }
}
