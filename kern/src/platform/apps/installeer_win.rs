//! Installeren op Windows met winget (per app, met voortgang). Geen winget: een stap
//! met de downloadpagina. Draait via de Uitvoerder, dus ook op de Mac te testen.

use super::installeer_mac::zoek_stap;
use super::windows::{heeft_winget, winget};
use super::{t, AppMeta};
use crate::herstel::Herstel;
use crate::model::{Status, Tekst, Uitkomst, Voortgang};
use anyhow::Result;

/// winget: "geen nieuwere versie" en "al geïnstalleerd".
const AL_ER: &[i32] = &[-1978335189, -1978335135];

pub fn installeer(id: &str, meta: &AppMeta, h: &mut Herstel) -> Result<Uitkomst> {
    let (pakket, bron) = match (&meta.winget, &meta.msstore) {
        (Some(w), _) => (w.clone(), "winget"),
        (None, Some(m)) => (m.clone(), "msstore"),
        (None, None) => {
            let mut u = Uitkomst::gelukt(id);
            u.status = Status::Deels;
            u.regels.push(t("Geen Windows-installatie bekend", "No Windows installer known"));
            u.handmatig.push(zoek_stap(meta));
            return Ok(u);
        }
    };
    let u = h.uitvoerder.clone();
    if !heeft_winget(u.as_ref()) {
        let mut uit = Uitkomst::gelukt(id);
        uit.status = Status::Deels;
        uit.regels.push(t("winget ontbreekt op deze pc", "winget is missing on this PC"));
        uit.handmatig.push(zoek_stap(meta));
        return Ok(uit);
    }
    let naam = meta.naam.clone();
    let lijst = winget(
        u.as_ref(),
        &["list", "--id", &pakket, "-e", "--source", bron, "--accept-source-agreements", "--disable-interactivity"],
    )?;
    if lijst.ok() && lijst.tekst().to_lowercase().contains(&pakket.to_lowercase()) {
        return Ok(super::installeer_mac::stond_er_al(id, &naam));
    }
    h.meld(Voortgang {
        fase: "installeren".into(),
        onderdeel: Some(id.into()),
        tekst: Some(Tekst::new(format!("{naam} installeren"), format!("Installing {naam}"))),
        gedaan: 0,
        totaal: 1,
    });
    let o = winget(
        u.as_ref(),
        &[
            "install", "--id", &pakket, "-e", "--source", bron, "--silent",
            "--accept-package-agreements", "--accept-source-agreements", "--disable-interactivity",
        ],
    )?;
    h.meld(Voortgang {
        fase: "installeren".into(),
        onderdeel: Some(id.into()),
        tekst: Some(Tekst::new(format!("{naam} installeren"), format!("Installing {naam}"))),
        gedaan: 1,
        totaal: 1,
    });
    if AL_ER.contains(&o.code) {
        return Ok(super::installeer_mac::stond_er_al(id, &naam));
    }
    let mut uit = Uitkomst::gelukt(id);
    if o.ok() {
        // Zonder bron en akkoord weigert winget zonder vraagmogelijkheid (0x8A150042,
        // gemeten op een verse runner): dezelfde bron als bij het installeren.
        h.bij_terugdraaien(
            "winget",
            &["uninstall", "--id", &pakket, "-e", "--silent", "--source", bron, "--accept-source-agreements", "--disable-interactivity"],
        );
        uit.regels.push(t(&format!("{naam} geïnstalleerd"), &format!("{naam} installed")));
    } else {
        uit.status = Status::Mislukt;
        let fout = o.tekst();
        let kort: String = fout.lines().rev().find(|r| !r.trim().is_empty()).unwrap_or("").chars().take(200).collect();
        uit.regels.push(t(
            &format!("Installeren lukte niet (winget {}): {kort}", o.code),
            &format!("Install failed (winget {}): {kort}", o.code),
        ));
        uit.handmatig.push(zoek_stap(meta));
    }
    Ok(uit)
}
