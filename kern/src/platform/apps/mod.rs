//! Domein apps, van stroom A. Zie SPEC.md.

use super::{Hersteller, Verzamelaar};

pub fn verzamelaars() -> Vec<Box<dyn Verzamelaar>> {
    vec![]
}

pub fn herstellers() -> Vec<Box<dyn Hersteller>> {
    vec![]
}
