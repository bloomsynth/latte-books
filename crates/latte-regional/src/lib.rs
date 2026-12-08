//! Country-specific fields, rules and reports.
//!
//! Port of `regional/` and `schemas/regional/` @ v0.36.0: `in` (GST, GSTR-1, and Latte's
//! GSTR-3B) and `ch`. Each country is a folder here with a [`Region`] of its own. Core
//! reaches them only through that trait, once a program has called [`install`]; nothing
//! outside this crate names a country (docs/PLAN.md, "Country modules").

pub mod india;
mod switzerland;

use std::sync::Arc;

use latte_core::region::Region;

/// The region of a country code, or `None` for a country without a module.
pub fn region(country_code: &str) -> Option<Arc<dyn Region>> {
    match country_code {
        "in" => Some(Arc::new(india::India)),
        "ch" => Some(Arc::new(switzerland::Switzerland)),
        _ => None,
    }
}

/// Every country with a module.
pub fn all() -> Vec<Arc<dyn Region>> {
    vec![Arc::new(india::India), Arc::new(switzerland::Switzerland)]
}

/// Lets core find the countries here, and `latte-schema` their schemas. Each program calls
/// it once, before opening a file: a file opened before has no country's fields.
pub fn install() {
    latte_core::region::install(region);
    latte_schema::install_regional(|code| region(code).map(|r| r.schemas()).unwrap_or_default());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_each_country_by_its_code() {
        for code in ["in", "ch"] {
            assert_eq!(region(code).map(|r| r.code()), Some(code));
        }
        assert!(region("").is_none());
        assert!(region("fr").is_none());
    }

    #[test]
    fn the_ported_countries_are_verified() {
        assert!(region("in").is_some_and(|r| r.verified()));
        assert!(region("ch").is_some_and(|r| r.verified()));
    }
}
