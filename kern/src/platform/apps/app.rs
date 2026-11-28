//! Hersteller `app`: één programma op het doel zetten.
//! Volgorde op een Mac: stond er al, App Store (als de bron uit de App Store kwam),
//! cask, App Store, meegenomen bundel, anders een stap met de website.
//! Op Windows: winget of msstore, anders een stap.

use super::{installeer_mac as im, installeer_win, AppMeta, Diensten};
use crate::bundel::onderdeel_map;
use crate::herstel::Herstel;
use crate::model::{OnderdeelInhoud, Os, Status, Uitkomst};
use crate::platform::Hersteller;
use anyhow::Result;
use std::path::Path;

pub struct AppHersteller {
    pub d: Diensten,
}

impl AppHersteller {
    pub fn new(d: Diensten) -> AppHersteller {
        AppHersteller { d }
    }
}

impl Hersteller for AppHersteller {
    fn codes(&self) -> &'static [&'static str] {
        &["app"]
    }

    fn neerzetten(&self, inhoud: &OnderdeelInhoud, map: &Path, h: &mut Herstel) -> Result<Uitkomst> {
        let mut meta = AppMeta::van(&inhoud.meta);
        if meta.naam.is_empty() {
            meta.naam = inhoud.naam.nl.clone();
        }
        // De catalogus op het doel kan nieuwer zijn: aanvullen.
        if let Some(c) = meta.sleutel.as_deref().and_then(|s| self.d.catalogus.op_sleutel(s)) {
            meta.met_catalogus(&c);
        }
        let id = inhoud.id.as_str();
        match h.doel.os {
            Os::Windows => installeer_win::installeer(id, &meta, h),
            Os::Mac => {
                let r = self.op_mac(id, &meta, map, h);
                // Een download die halverwege misgaat stopt de rest niet.
                r.or_else(|e| {
                    let mut u = Uitkomst::gelukt(id);
                    u.status = Status::Mislukt;
                    u.regels.push(super::t(&format!("Installeren lukte niet: {e:#}"), &format!("Install failed: {e:#}")));
                    u.handmatig.push(im::zoek_stap(&meta));
                    Ok(u)
                })
            }
        }
    }
}

impl AppHersteller {
    fn op_mac(&self, id: &str, meta: &AppMeta, map: &Path, h: &mut Herstel) -> Result<Uitkomst> {
        let mut namen = meta.mac_apps.clone();
        if let Some(b) = &meta.app_bestand {
            namen.push(b.clone());
        }
        if let Some(n) = im::staat_er_al(h, &namen) {
            return Ok(im::stond_er_al(id, n.trim_end_matches(".app")));
        }
        let uit_store = meta.app_store && meta.os == Some(Os::Mac);
        if uit_store {
            if let Some(m) = meta.mas {
                return im::installeer_mas(id, meta, m, &self.d, h);
            }
        }
        if let Some(cask) = &meta.cask {
            let werk = map.join("installeren");
            return im::installeer_cask(id, meta, cask, &self.d, h, &werk);
        }
        if let Some(m) = meta.mas {
            return im::installeer_mas(id, meta, m, &self.d, h);
        }
        if let Some(u) = im::zet_bundel(id, meta, map, h)? {
            return Ok(u);
        }
        let mut u = Uitkomst::gelukt(id);
        u.status = Status::Deels;
        if uit_store {
            u.handmatig.push(crate::model::Stap {
                tekst: super::t(
                    &format!("Installeer {} uit de App Store", meta.naam),
                    &format!("Install {} from the App Store", meta.naam),
                ),
                open: Some(format!("macappstore://search.itunes.apple.com/WebObjects/MZSearch.woa/wa/search?q={}", im::procent(&meta.naam))),
                knop: Some(super::t("Open App Store", "Open App Store")),
            });
        } else {
            u.handmatig.push(im::zoek_stap(meta));
        }
        Ok(u)
    }
}

/// Map van een app-onderdeel in de bundel (handig in tests).
pub fn map_van(id: &str) -> String {
    onderdeel_map(id)
}
