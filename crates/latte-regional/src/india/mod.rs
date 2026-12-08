//! India: GST. Port of `regional/in/` and `schemas/regional/in/` @ v0.36.0, with Latte's
//! GSTR-3B and reverse charge. Still in `latte-core` and `latte-schema` for now.

mod models;

use std::sync::Arc;

use latte_core::Model;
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

    fn models(&self) -> Vec<(&'static str, Arc<dyn Model>)> {
        vec![
            ("Address", Arc::new(models::IndianAddress)),
            ("Party", Arc::new(models::IndianParty)),
        ]
    }
}
