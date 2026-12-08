//! What a new Indian company starts with: `createRegionalRecords` in setup/setupInstance.ts
//! @ v0.36.0, India's GST taxes.
//!
//! Not in Books: GST-40 and IGST-40, for the 40% rate of GST 2.0 (from 22 September 2025,
//! when 5% and 18% became the main rates). The older rates stay, for the invoices made at
//! them and for the goods still taxed at 28%. Also not in Books: the reverse charge's
//! accounts and templates (reports/gstr/reverse_charge.rs).

use latte_core::reports::gstr::reverse_charge;
use latte_core::{Error, Fyo};
use latte_db::{DocValue, DocValueMap};

pub fn create_regional_records(fyo: &mut Fyo) -> Result<(), Error> {
    let rates = [40.0, 28.0, 18.0, 12.0, 6.0, 5.0, 3.0, 0.25, 0.0];
    let types: [(&str, &[f64]); 4] = [
        ("GST", &rates),
        ("IGST", &rates),
        ("Exempt-GST", &[0.0]),
        ("Exempt-IGST", &[0.0]),
    ];
    for (tax_type, percents) in types {
        for &percent in percents {
            // `getTaxDetails`.
            let details = if tax_type == "GST" {
                vec![("CGST", percent / 2.0), ("SGST", percent / 2.0)]
            } else {
                vec![(tax_type.split('-').next().unwrap_or(tax_type), percent)]
            };
            let details = details
                .into_iter()
                .map(|(account, rate)| {
                    values([("account", text(account)), ("rate", DocValue::Number(rate))])
                })
                .collect();
            let mut tax = fyo.get_new_doc(
                "Tax",
                values([
                    ("name", text(&format!("{tax_type}-{percent}"))),
                    ("details", DocValue::Table(details)),
                ]),
            )?;
            tax.sync(fyo)?;
        }
    }
    // A chart of accounts other than India's has no IGST account to put them beside.
    if fyo.db.exists("Account", Some("IGST"))? {
        reverse_charge::set_up(fyo)?;
    }
    Ok(())
}

fn text(value: &str) -> DocValue {
    DocValue::Text(value.to_owned())
}

fn values<const N: usize>(values: [(&str, DocValue); N]) -> DocValueMap {
    values.into_iter().map(|(k, v)| (k.to_owned(), v)).collect()
}
