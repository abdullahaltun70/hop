//! Domein systeem, van stroom S. Zie SPEC.md, sectie 4.3.
//!
//! - `instellingen` (met `extra` en `kruis`): systeeminstellingen van Mac en Windows,
//!   codes `systeem.*`.
//! - `bestanden`: persoonlijke mappen, codes `bestanden.*`. Cloudbestanden worden nooit gelezen.
//! - `dev`: ontwikkelaarsspullen, codes `dev.*`.
//!
//! Alles wat het systeem leest of verandert gaat via de `Uitvoerder` (`defaults`, `reg`,
//! PowerShell, `osascript`), zodat het testbaar is en op beide OS'en compileert.

pub mod bestanden;
pub mod defaults;
pub mod dev;
pub mod extra;
pub mod gemeen;
pub mod instellingen;
pub mod kruis;
pub mod register;
pub mod wolk;

use super::{Hersteller, Verzamelaar};

pub fn verzamelaars() -> Vec<Box<dyn Verzamelaar>> {
    vec![Box::new(instellingen::SysteemVerzamelaar), Box::new(bestanden::BestandenVerzamelaar::default()), Box::new(dev::DevVerzamelaar)]
}

pub fn herstellers() -> Vec<Box<dyn Hersteller>> {
    vec![Box::new(instellingen::SysteemHersteller), Box::new(bestanden::BestandenHersteller), Box::new(dev::DevHersteller)]
}
