//! India: GST. Port of `regional/in/` and `schemas/regional/in/` @ v0.36.0, with Latte's
//! GSTR-3B and reverse charge. Still in `latte-core` and `latte-schema` for now.

use latte_core::region::Region;

pub struct India;

impl Region for India {
    fn code(&self) -> &'static str {
        "in"
    }

    /// Ported from Frappe Books, whose GST code its maintainers checked.
    fn verified(&self) -> bool {
        true
    }
}
