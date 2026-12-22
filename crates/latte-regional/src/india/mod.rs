//! India: GST. Port of `regional/in/` and `schemas/regional/in/` @ v0.36.0, with Latte's
//! GSTR-3B, reverse charge and GST settings tab.

pub mod gstr;
mod import;
mod models;
pub mod print;
mod settings;
mod setup;

use std::sync::Arc;

use latte_core::fyo::format::Formatter;
use latte_core::region::{Region, RegionReport, RegionReports, RegionTemplate, SettingsTab};
use latte_core::{Doc, Error, Fyo, Model};
use latte_schema::RegionalSchemas;
use serde_json::{Map, Value};

pub struct India;

impl Region for India {
    fn code(&self) -> &'static str {
        "in"
    }

    /// Ported from Frappe Books, whose GST code its maintainers checked.
    fn verified(&self) -> bool {
        true
    }

    /// Books' `schemas/regional/in/`: AccountingSettings, Address and Party. Then Latte's
    /// AccountingSettings, which puts the GSTIN on a GST tab and adds Return Filing (monthly
    /// or quarterly). Being a setting, Return Filing is a row of `SingleValue`, so the
    /// file's tables don't change; Frappe Books loads only its schema's fields and leaves
    /// the row be.
    fn schemas(&self) -> RegionalSchemas {
        RegionalSchemas {
            books: &[
                (
                    "regional/in/AccountingSettings.json",
                    include_str!(
                        "../../../../vendor/books/schemas/regional/in/AccountingSettings.json"
                    ),
                ),
                (
                    "regional/in/Address.json",
                    include_str!("../../../../vendor/books/schemas/regional/in/Address.json"),
                ),
                (
                    "regional/in/Party.json",
                    include_str!("../../../../vendor/books/schemas/regional/in/Party.json"),
                ),
            ],
            latte: &[(
                "latte/regional/in/AccountingSettings.json",
                include_str!("schemas/AccountingSettings.json"),
            )],
        }
    }

    fn models(&self) -> Vec<(&'static str, Arc<dyn Model>)> {
        vec![
            ("Address", Arc::new(models::IndianAddress)),
            ("Party", Arc::new(models::IndianParty)),
        ]
    }

    /// When a sales or purchase invoice's change to what it posts is saved after its
    /// month's return was due (GSTR-1 for a sale, GSTR-3B for a purchase): the return may
    /// be filed, and the change won't reach it.
    fn alteration_warning(&self, fyo: &Fyo, doc: &Doc) -> Option<String> {
        let sales = match doc.schema_name() {
            "SalesInvoice" => true,
            "PurchaseInvoice" => false,
            _ => return None,
        };
        if !latte_core::models::base_models::invoice::changes_posting(doc, fyo) {
            return None;
        }
        let gstin = gstr::Gstr::company_gstin(fyo).ok()?;
        let day = match doc.get("date") {
            Some(latte_db::DocValue::Date(date)) => latte_core::fyo::format::local_date(*date),
            _ => return None,
        };
        let (year, period) = gstr::period::containing(gstr::Filing::of(fyo), day);
        let (due, form) = if sales {
            (period.gstr1_due_date(year)?, "GSTR-1")
        } else {
            (period.gstr3b_due_date(year, gstin.get(..2)?)?, "GSTR-3B")
        };
        let today = latte_core::fyo::format::local_date(jiff::Timestamp::now());
        if today <= due {
            return None;
        }
        Some(format!(
            "{} is in {form} for {}, which was due on {}. If that return is filed, this \
             change won't reach it: correct it on the GST portal, or with a credit or debit \
             note.",
            doc.name().unwrap_or_default(),
            period.label(year),
            due.strftime("%-d %B %Y"),
        ))
    }

    fn setup(&self, fyo: &mut Fyo) -> Result<(), Error> {
        setup::create_regional_records(fyo)
    }

    /// GSTR-1 and GSTR-3B, for a company registered for GST: one with a GSTIN.
    fn reports(&self) -> Option<RegionReports> {
        Some(RegionReports {
            group: "GST",
            icon: "gst",
            reports: vec![
                RegionReport {
                    name: "gstr-1",
                    title: "GSTR1",
                    make: || Box::new(gstr::Gstr::new()),
                },
                RegionReport {
                    name: "gstr-3b",
                    title: "GSTR3B",
                    make: || Box::new(gstr::Gstr3b::new()),
                },
            ],
            shown: gstr::is_gst_registered,
            hidden_reason: "is for a company registered for GST, and this one has no GSTIN; it can be set in Settings, under GST",
        })
    }

    fn settings_tabs(&self) -> Vec<SettingsTab> {
        vec![settings::gst_tab()]
    }

    fn print_templates(&self) -> Vec<RegionTemplate> {
        vec![print::self_invoice()]
    }

    fn print_values(
        &self,
        fyo: &Fyo,
        formatter: &Formatter,
        doc: &Doc,
    ) -> Result<Map<String, Value>, Error> {
        print::values(fyo, formatter, doc)
    }

    fn import_tax(&self) -> Option<&'static dyn latte_core::migrate::TaxRules> {
        Some(&import::RULES)
    }
}
