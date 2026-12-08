//! Country modules: what a country adds to Latte, behind one trait.
//!
//! Not in Books, which reaches into `regional/` from wherever it needs a country. Here core
//! asks the company's [`Region`] and never names a country itself. The countries implement
//! it in `latte-regional`, which depends on this crate, so core can't name them: each
//! program hands core a [`Resolver`] once, at startup, with [`install`].
//!
//! The trait grows a method each time a country feature moves behind it (docs/PLAN.md,
//! "Country modules"). Every method has a default that adds nothing, so a country
//! implements only what it needs.

use std::sync::{Arc, OnceLock};

use crate::reports::Report;
use crate::{Error, Fyo, Model};

/// What one country adds: its fields, rules, setup records and reports.
pub trait Region: Send + Sync {
    /// The country code Books keeps in SystemSettings' `countryCode`, such as `"in"`.
    fn code(&self) -> &'static str;

    /// Whether someone who knows the country's tax has checked the module. A module from
    /// the community is shown as unverified until then.
    fn verified(&self) -> bool {
        false
    }

    /// `getRegionalModels`: the models of the country's own schemas, which win over the
    /// app's models of the same name (`DocHandler.registerModels`).
    fn models(&self) -> Vec<(&'static str, Arc<dyn Model>)> {
        Vec::new()
    }

    /// `createRegionalRecords`: what a new company of the country starts with, such as
    /// India's GST taxes. Runs at the end of setup, after the chart of accounts is made,
    /// in setup's transaction.
    fn setup(&self, _fyo: &mut Fyo) -> Result<(), Error> {
        Ok(())
    }

    /// The country's own reports, such as India's GST returns, and when a company has them.
    fn reports(&self) -> Option<RegionReports> {
        None
    }
}

/// A country's own reports: listed after core's, and in a sidebar group of their own.
pub struct RegionReports {
    /// The sidebar group's label and icon, such as GST.
    pub group: &'static str,
    pub icon: &'static str,
    pub reports: Vec<RegionReport>,
    /// Whether the company has them, such as being registered for GST.
    pub shown: fn(&Fyo) -> bool,
    /// Why a company that hasn't them can't run one, after the report's name.
    pub hidden_reason: &'static str,
}

/// One of a country's reports.
pub struct RegionReport {
    /// Its `reportName`, the route's name, such as `gstr-1`.
    pub name: &'static str,
    /// Its title, such as GSTR1.
    pub title: &'static str,
    /// Makes it with its default filters.
    pub make: fn() -> Box<dyn Report>,
}

/// The region of a country without a module, or of a program that installed no resolver.
pub struct NoRegion;

impl Region for NoRegion {
    fn code(&self) -> &'static str {
        ""
    }
}

/// Finds the region of a country code: `None` for a country without a module.
pub type Resolver = fn(&str) -> Option<Arc<dyn Region>>;

static RESOLVER: OnceLock<Resolver> = OnceLock::new();

/// Sets the program's resolver. Only the first call counts; later ones are ignored.
pub fn install(resolver: Resolver) {
    let _ = RESOLVER.set(resolver);
}

/// The region of `country_code`, or [`NoRegion`] when there is none.
pub fn region(country_code: &str) -> Arc<dyn Region> {
    RESOLVER
        .get()
        .and_then(|resolve| resolve(country_code))
        .unwrap_or_else(|| Arc::new(NoRegion))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_region_adds_nothing() {
        assert_eq!(NoRegion.code(), "");
        assert!(!NoRegion.verified());
    }
}
