//! How India's tax details come over from another app's export: GST ledgers join the
//! CGST, SGST and IGST accounts, a party's registration becomes its GST Registration, and
//! a GST rate picks the template a new company starts with (`setup.rs`).

use latte_core::migrate::TaxRules;
use latte_db::{DocValue, DocValueMap};

/// The rates `setup.rs` makes templates for.
const RATES: [f64; 9] = [40.0, 28.0, 18.0, 12.0, 6.0, 5.0, 3.0, 0.25, 0.0];

pub struct IndianImport;

pub static RULES: IndianImport = IndianImport;

fn template(prefix: &str, rate: f64) -> Option<String> {
    RATES
        .iter()
        .find(|r| (**r - rate).abs() < 0.001)
        .map(|r| format!("{prefix}-{r}"))
}

impl TaxRules for IndianImport {
    fn inter_state(&self, head: &str) -> bool {
        self.tax_account(head) == Some("IGST")
    }

    fn tax_account(&self, head: &str) -> Option<&'static str> {
        let head = head.to_lowercase();
        if head.contains("integrated") {
            Some("IGST")
        } else if head.contains("central") {
            Some("CGST")
        } else if head.contains("state") || head.contains("ut tax") || head.contains("union") {
            Some("SGST")
        } else {
            None
        }
    }

    fn party_values(
        &self,
        registration: Option<&str>,
        tax_id: Option<&str>,
    ) -> (DocValueMap, Option<String>) {
        let gstin = tax_id.map(str::trim).filter(|g| !g.is_empty());
        let kind = registration.map(str::trim).unwrap_or("").to_lowercase();
        let (gst_type, note) = match (kind.as_str(), gstin) {
            ("consumer", _) => ("Consumer", None),
            ("regular", Some(_)) => ("Registered Regular", None),
            (k, Some(_)) if k.contains("composition") => (
                "Registered Regular",
                Some("registered under the composition scheme, kept as Registered Regular"),
            ),
            (k, Some(_)) if k.contains("sez") || k.contains("deemed") => (
                "Registered Regular",
                Some("an SEZ or deemed export party, kept as Registered Regular"),
            ),
            (k, _) if k.contains("overseas") => (
                "Unregistered",
                Some("an overseas party, kept as Unregistered"),
            ),
            (_, Some(_)) => ("Registered Regular", None),
            _ => ("Unregistered", None),
        };
        let mut values = DocValueMap::new();
        values.insert("gstType".into(), DocValue::Text(gst_type.into()));
        if gst_type == "Registered Regular"
            && let Some(gstin) = gstin
        {
            values.insert("gstin".into(), DocValue::Text(gstin.to_uppercase()));
        }
        (values, note.map(str::to_owned))
    }

    fn item_tax(&self, rate: f64) -> Option<String> {
        template("GST", rate)
    }

    fn line_tax(&self, rate: f64, inter_state: bool) -> Option<String> {
        template(if inter_state { "IGST" } else { "GST" }, rate)
    }

    fn company_values(&self, tax_id: &str) -> Vec<(&'static str, &'static str, String)> {
        vec![("AccountingSettings", "gstin", tax_id.trim().to_uppercase())]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_registrations_heads_and_rates() {
        let rules = IndianImport;
        assert_eq!(rules.tax_account("Central Tax"), Some("CGST"));
        assert_eq!(rules.tax_account("UT Tax"), Some("SGST"));
        assert_eq!(rules.tax_account("Cess"), None);
        let (values, note) = rules.party_values(Some("Composition"), Some("27aaacs1234a1z5"));
        assert_eq!(values["gstin"], DocValue::Text("27AAACS1234A1Z5".into()));
        assert!(note.is_some());
        let (values, _) = rules.party_values(Some("Unregistered"), None);
        assert_eq!(values["gstType"], DocValue::Text("Unregistered".into()));
        assert_eq!(rules.item_tax(18.0).as_deref(), Some("GST-18"));
        assert_eq!(rules.line_tax(0.25, true).as_deref(), Some("IGST-0.25"));
        assert_eq!(rules.item_tax(7.0), None);
    }
}
