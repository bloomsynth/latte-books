//! Bringing a company's books over from another accounting app.
//!
//! The app's export files are read into [`books::SourceBooks`], balanced on the day
//! before the cut-over date ([`balances`]), mapped onto this company's accounts, parties
//! and items ([`plan`]), written in one transaction ([`apply`]), and checked against the
//! source ([`reconcile`]). A country's tax details go through its [`TaxRules`].

pub mod apply;
pub mod balances;
pub mod batches;
pub mod books;
pub mod chart;
pub mod history;
pub mod inventory;
pub mod live;
pub mod plan;
pub mod reconcile;
pub mod xml;

use latte_db::DocValueMap;

/// An app whose books can be imported, as the Import Wizard lists them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Source {
    pub id: &'static str,
    /// Its name, as people know it.
    pub label: &'static str,
    pub description: &'static str,
    /// The files to export from it, and how.
    pub files: &'static [ExportFile],
    /// Whether its books can be read from it while it runs ([`live`]).
    pub live: bool,
}

/// A file the user exports from the other app.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ExportFile {
    pub title: &'static str,
    /// The keys to press there, step by step.
    pub steps: &'static [&'static str],
    /// The name the app gives the file.
    pub default_name: &'static str,
}

/// The desktop app most Indian businesses keep their books in.
pub const DESKTOP_XML: Source = Source {
    id: "desktop_xml",
    label: "Tally",
    description: "TallyPrime or Tally.ERP 9: ledgers, parties, items, opening balances, open bills, stock and vouchers, from its XML export.",
    files: &[
        ExportFile {
            title: "Masters",
            steps: &[
                "Open the company, then press Alt+G and choose Ledgers (Chart of Accounts)",
                "Press Alt+E (Export), choose Current, then C to configure",
                "Set File Format to XML (Data Interchange) and Type of Master to All Masters",
                "Press Esc, then E to export",
            ],
            default_name: "Master.xml",
        },
        ExportFile {
            title: "Day Book",
            steps: &[
                "Press Alt+G and choose Day Book",
                "Press Alt+F2 and set the period from the day the books begin to today",
                "Press Alt+E (Export), choose Current, then C to configure",
                "Set File Format to XML (Data Interchange) and Type of Vouchers to All Vouchers",
                "Press Esc, then E to export",
            ],
            default_name: "DayBook.xml",
        },
    ],
    live: true,
};

/// The apps the Import Wizard can import from, besides spreadsheets.
pub const SOURCES: &[Source] = &[DESKTOP_XML];

/// How a country reads the tax details of records brought over from another app. A
/// country module gives one through [`crate::region::Region::import_tax`].
pub trait TaxRules: Send + Sync {
    /// The account a tax ledger joins, by the tax it collects as the export names it
    /// (`Central Tax`).
    fn tax_account(&self, head: &str) -> Option<&'static str>;

    /// A party's tax fields, from its registration kind and number. The note says what
    /// couldn't be carried over.
    fn party_values(
        &self,
        registration: Option<&str>,
        tax_id: Option<&str>,
    ) -> (DocValueMap, Option<String>);

    /// The tax template for an item taxed at `rate` percent, if the company has one.
    fn item_tax(&self, rate: f64) -> Option<String>;

    /// The tax template for an invoice line taxed at `rate` percent, sold or bought
    /// within the company's state or from another.
    fn line_tax(&self, rate: f64, inter_state: bool) -> Option<String>;

    /// Whether a tax, as the export names it, is charged on sales to another state.
    fn inter_state(&self, _head: &str) -> bool {
        false
    }

    /// Settings to set from the company's tax number: (schema, field, value).
    fn company_values(&self, tax_id: &str) -> Vec<(&'static str, &'static str, String)>;
}
