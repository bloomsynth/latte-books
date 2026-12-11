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
