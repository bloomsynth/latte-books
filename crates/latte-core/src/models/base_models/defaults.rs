// Settings → Defaults.

use latte_db::{Filter, QueryFilter};

use crate::fyo::model::types::{DocContext, Model};
use crate::models::helpers::{number_series_defaults_key, query};

pub struct Defaults;

/// The documents with a default number series in Defaults.
const NUMBERED: [&str; 8] = [
    "SalesInvoice",
    "PurchaseInvoice",
    "JournalEntry",
    "Payment",
    "StockMovement",
    "Shipment",
    "PurchaseReceipt",
    "SalesQuote",
];

/// The document a Defaults number series field numbers. Receipts are payments.
fn numbered_by(fieldname: &str) -> Option<&'static str> {
    if fieldname == "receiptNumberSeries" {
        return Some("Payment");
    }
    NUMBERED
        .into_iter()
        .find(|schema| number_series_defaults_key(schema) == Some(fieldname))
}

impl Model for Defaults {
    /// A number series field offers only its document's series, and one made from it is
    /// for that document.
    fn link_filters(&self, fieldname: &str, _ctx: &DocContext<'_>) -> Option<QueryFilter> {
        let schema = numbered_by(fieldname)?;
        Some(query([("referenceType", Filter::from(schema))]))
    }
}
