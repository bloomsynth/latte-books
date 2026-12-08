//! Switzerland. Port of `schemas/regional/ch/` @ v0.36.0, its settings fields, which are
//! still in `latte-schema` for now.

use latte_core::region::Region;

pub struct Switzerland;

impl Region for Switzerland {
    fn code(&self) -> &'static str {
        "ch"
    }

    /// Ported from Frappe Books, whose regional fields its maintainers checked.
    fn verified(&self) -> bool {
        true
    }
}
