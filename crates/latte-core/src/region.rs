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

use latte_schema::RegionalSchemas;
use serde_json::{Map, Value};

use crate::fyo::format::Formatter;
use crate::reports::Report;
use crate::{Doc, Error, Fyo, Model};

/// What one country adds: its fields, rules, setup records and reports.
pub trait Region: Send + Sync {
    /// The country code Books keeps in SystemSettings' `countryCode`, such as `"in"`.
    fn code(&self) -> &'static str;

    /// Whether someone who knows the country's tax has checked the module. A module from
    /// the community is shown as unverified until then.
    fn verified(&self) -> bool {
        false
    }

    /// The country's own schemas, laid over the app's when a file of the country is made or
    /// opened. `latte-db` reads them below core, through the resolver [`install`] can't
    /// reach, so `latte_regional::install` installs them in `latte-schema` too.
    fn schemas(&self) -> RegionalSchemas {
        RegionalSchemas::default()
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

    /// A warning to show before a change to a submitted document is saved, such as India's
    /// that the GST return of the invoice's month may already be filed. Latte's own.
    fn alteration_warning(&self, _fyo: &Fyo, _doc: &Doc) -> Option<String> {
        None
    }

    /// The country's own reports, such as India's GST returns, and when a company has them.
    fn reports(&self) -> Option<RegionReports> {
        None
    }

    /// The country's own tabs of Settings, such as India's GST, shown after General.
    fn settings_tabs(&self) -> Vec<SettingsTab> {
        Vec::new()
    }

    /// Print templates of the country's own, offered beside the file's for the documents
    /// they suit, such as India's self-invoice for a purchase under the reverse charge.
    fn print_templates(&self) -> Vec<RegionTemplate> {
        Vec::new()
    }

    /// Values of the country's own that a document's print template reads under `doc`,
    /// such as a purchase's `reverseCharge` in India.
    fn print_values(
        &self,
        _fyo: &Fyo,
        _formatter: &Formatter,
        _doc: &Doc,
    ) -> Result<Map<String, Value>, Error> {
        Ok(Map::new())
    }
    /// How records brought over from another app carry this country's tax details: its
    /// tax accounts, a party's registration, the tax template for a rate.
    fn import_tax(&self) -> Option<&'static dyn crate::migrate::TaxRules> {
        None
    }
}

/// A print template of a country's own. It isn't a PrintTemplate row, so Frappe Books,
/// which can't print it, never sees it.
pub struct RegionTemplate {
    pub name: &'static str,
    /// The schema it prints, such as PurchaseInvoice.
    pub schema: &'static str,
    /// Its Typst source.
    pub source: &'static str,
    /// Whether a document is offered it.
    pub offered: fn(&Fyo, &Doc) -> bool,
}

/// A tab of Settings of a country's own: the tab of a settings form that holds `field`,
/// and sections under the form.
pub struct SettingsTab {
    /// The tab's id, which a route names, such as GST.
    pub id: &'static str,
    pub label: &'static str,
    /// The settings schema the form shows, such as AccountingSettings.
    pub schema: &'static str,
    /// The field whose tab of the form is shown. The Settings tab is shown only when the
    /// company's schema has it.
    pub field: &'static str,
    pub sections: Vec<SettingsSection>,
}

/// A section under a country's Settings tab: a title, a line or two, and maybe a button.
pub struct SettingsSection {
    pub title: &'static str,
    /// What it says, which can follow the company's state.
    pub text: fn(&Fyo) -> &'static str,
    pub button: Option<SettingsButton>,
}

/// What a section's button does.
pub enum SettingsButton {
    /// Opens the list of `schema`, titled `title`.
    OpenList {
        label: &'static str,
        schema: &'static str,
        title: &'static str,
    },
    /// Runs `run`, which says what it added, when `shown`; `nothing_added` is said when it
    /// added nothing.
    Run {
        label: &'static str,
        shown: fn(&Fyo) -> bool,
        run: fn(&mut Fyo) -> Result<Vec<String>, Error>,
        nothing_added: &'static str,
    },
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

/// What the app says of a country whose module no one who knows its tax has checked yet,
/// in the setup wizard and on the country's Settings tabs.
pub const UNVERIFIED: &str =
    "Community, unverified: no one who knows this country's tax has checked its module yet.";

/// Whether `country_code` has a module that isn't [verified](Region::verified).
pub fn is_unverified(country_code: &str) -> bool {
    RESOLVER
        .get()
        .and_then(|resolve| resolve(country_code))
        .is_some_and(|region| !region.verified())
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
