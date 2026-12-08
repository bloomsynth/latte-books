//! What India adds to printing: the self-invoice of a purchase under the reverse charge
//! (`self_invoice.typ`), and the values it reads, `doc.reverseCharge`: the charge's rows
//! and taxes in rupees and the place of supply. Not in Books.

use latte_core::fyo::format::Formatter;
use latte_core::fyo::model::helpers::js_number_string;
use latte_core::region::RegionTemplate;
use latte_core::{Doc, Error, Fyo};
use serde_json::{Map, Value, json};

use super::gstr::reverse_charge::{self, ReverseCharge};

/// The self-invoice of a purchase under the reverse charge, offered for such a Purchase
/// Invoice only.
pub const SELF_INVOICE: &str = "Self Invoice (Reverse Charge)";

pub fn self_invoice() -> RegionTemplate {
    RegionTemplate {
        name: SELF_INVOICE,
        schema: "PurchaseInvoice",
        source: include_str!("self_invoice.typ"),
        offered: |fyo, doc| matches!(reverse_charge::of_invoice(fyo, doc), Ok(Some(_))),
    }
}

/// `doc.reverseCharge` of a Purchase Invoice under the reverse charge.
pub fn values(fyo: &Fyo, formatter: &Formatter, doc: &Doc) -> Result<Map<String, Value>, Error> {
    let mut values = Map::new();
    if doc.schema_name() == "PurchaseInvoice"
        && let Some(charge) = reverse_charge::of_invoice(fyo, doc)?
    {
        values.insert(
            "reverseCharge".to_owned(),
            reverse_charge_values(fyo, formatter, &charge)?,
        );
    }
    Ok(values)
}

/// The reverse charge's rows and totals, formatted in rupees.
fn reverse_charge_values(
    fyo: &Fyo,
    formatter: &Formatter,
    charge: &ReverseCharge,
) -> Result<Value, Error> {
    let rows: Vec<Value> = charge
        .rows
        .iter()
        .map(|row| {
            json!({
                "item": row.item,
                "hsnCode": row.hsn.clone().unwrap_or_default(),
                "value": formatter.currency(&row.value),
                "rate": format!("{}%", js_number_string(row.rate)),
                "igst": formatter.currency(&row.igst),
                "cgst": formatter.currency(&row.cgst),
                "sgst": formatter.currency(&row.sgst),
            })
        })
        .collect();
    let place = reverse_charge::place_of_supply(fyo);
    Ok(json!({
        "rows": rows,
        "value": formatter.currency(&charge.taxable),
        "igst": formatter.currency(&charge.igst),
        "cgst": formatter.currency(&charge.cgst),
        "sgst": formatter.currency(&charge.sgst),
        "tax": formatter.currency(&charge.tax()?),
        "integrated": charge.cgst.is_zero() && charge.sgst.is_zero(),
        "import": charge.import,
        "placeOfSupply": place.unwrap_or_default(),
    }))
}
