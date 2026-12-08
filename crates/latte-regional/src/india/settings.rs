//! India's tab of Settings. Not in Books, which has the GSTIN in General: the GSTIN and
//! Return Filing, monthly or quarterly, which the GSTR reports follow, on AccountingSettings'
//! GST tab. Under them, a link to the Tax Templates, and setting up the reverse charge's
//! accounts and templates for a company made before Latte had them.

use latte_core::region::{SettingsButton, SettingsSection, SettingsTab};

use super::gstr::reverse_charge;

pub fn gst_tab() -> SettingsTab {
    SettingsTab {
        id: "GST",
        label: "GST",
        schema: "AccountingSettings",
        field: "gstin",
        sections: vec![
            SettingsSection {
                title: "Tax Templates",
                text: |_| "The rates an item's tax is worked out at: GST-18, IGST-18 and the others.",
                button: Some(SettingsButton::OpenList {
                    label: "Open Tax Templates",
                    schema: "Tax",
                    title: "Tax Templates",
                }),
            },
            SettingsSection {
                title: "Reverse Charge",
                text: |fyo| {
                    if reverse_charge::is_set_up(fyo).unwrap_or(true) {
                        "For a purchase on which you pay the GST, such as a service from abroad,                    use IGST-18-RCM (or GST-18-RCM within your state). The GST is owed on                    IGST (RCM) and claimed on IGST; GSTR3B sums it up."
                    } else {
                        "For a purchase on which you pay the GST, such as a service from abroad.                    Adds the IGST (RCM), CGST (RCM) and SGST (RCM) accounts and the                    IGST-18-RCM, GST-18-RCM, IGST-5-RCM and GST-5-RCM templates."
                    }
                },
                button: Some(SettingsButton::Run {
                    label: "Set Up Reverse Charge",
                    shown: |fyo| !reverse_charge::is_set_up(fyo).unwrap_or(true),
                    run: reverse_charge::set_up,
                    nothing_added: "The reverse charge is already set up",
                }),
            },
        ],
    }
}
