//! Switzerland. Port of `schemas/regional/ch/` @ v0.36.0: its settings fields.

use latte_core::region::Region;
use latte_schema::RegionalSchemas;

pub struct Switzerland;

impl Region for Switzerland {
    fn code(&self) -> &'static str {
        "ch"
    }

    /// Ported from Frappe Books, whose regional fields its maintainers checked.
    fn verified(&self) -> bool {
        true
    }

    /// Books' `schemas/regional/ch/`: AccountingSettings.
    fn schemas(&self) -> RegionalSchemas {
        RegionalSchemas {
            books: &[(
                "regional/ch/AccountingSettings.json",
                include_str!(
                    "../../../../vendor/books/schemas/regional/ch/AccountingSettings.json"
                ),
            )],
            latte: &[],
        }
    }
}
