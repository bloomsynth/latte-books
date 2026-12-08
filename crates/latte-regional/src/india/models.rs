//! India's own models: `regionalModels/in/` @ v0.36.0.

use latte_core::fyo::model::helpers::is_truthy;
use latte_core::models::base_models::address::{Address, CODE_STATE_MAP, indian_states, options};
use latte_core::models::base_models::party::Party;
use latte_core::models::helpers::{single_is_truthy, text};
use latte_core::{Doc, DocContext, Error, Formula, Fyo, Model};
use latte_db::{DocValue, QueryFilter};
use latte_schema::SelectOption;

/// India's Address, `regionalModels/in/Address.ts`: the place of supply follows the state.
pub struct IndianAddress;

impl Model for IndianAddress {
    fn formulas(&self) -> Vec<Formula> {
        let mut formulas = Address.formulas();
        formulas.push(Formula {
            fieldname: "pos",
            depends_on: Some(&["state"]),
            formula: |ctx, _| {
                let state = text(ctx.doc, "state").unwrap_or_default();
                let pos = if CODE_STATE_MAP.iter().any(|(_, s)| *s == state) {
                    state
                } else {
                    ""
                };
                Ok(Some(DocValue::Text(pos.to_owned()).into()))
            },
        });
        formulas
    }

    fn list(&self, fieldname: &str, ctx: Option<&DocContext<'_>>) -> Option<Vec<SelectOption>> {
        if fieldname == "pos" {
            return Some(options(indian_states()));
        }
        Address.list(fieldname, ctx)
    }
}

/// India's Party, `regionalModels/in/Party.ts`: clears the GSTIN of a party that isn't a
/// regular registered one, and hides the GSTIN and loyalty fields.
pub struct IndianParty;

impl Model for IndianParty {
    fn link_filters(&self, fieldname: &str, ctx: &DocContext<'_>) -> Option<QueryFilter> {
        Party.link_filters(fieldname, ctx)
    }

    fn formulas(&self) -> Vec<Formula> {
        Party.formulas()
    }

    fn validate_field(
        &self,
        fieldname: &str,
        value: &DocValue,
        ctx: &DocContext<'_>,
    ) -> Result<(), Error> {
        Party.validate_field(fieldname, value, ctx)
    }

    fn hidden(&self, fieldname: &str, ctx: &DocContext<'_>) -> Option<bool> {
        let role = text(ctx.doc, "role");
        match fieldname {
            "gstin" => Some(text(ctx.doc, "gstType") != Some("Registered Regular")),
            "loyaltyProgram" => Some(
                !single_is_truthy(ctx.fyo, "AccountingSettings", "enableLoyaltyProgram")
                    || role == Some("Supplier"),
            ),
            "loyaltyPoints" => {
                Some(!is_truthy(ctx.doc.get("loyaltyProgram")) || role == Some("Supplier"))
            }
            _ => None,
        }
    }

    fn before_sync(&self, doc: &mut Doc, _fyo: &mut Fyo) -> Result<(), Error> {
        let has_gstin = text(doc, "gstin").is_some_and(|gstin| !gstin.is_empty());
        if has_gstin && text(doc, "gstType") != Some("Registered Regular") {
            doc.set_value("gstin", DocValue::Text(String::new()));
        }
        Ok(())
    }

    fn after_delete(&self, doc: &mut Doc, fyo: &mut Fyo) -> Result<(), Error> {
        Party.after_delete(doc, fyo)
    }

    fn after_sync(&self, doc: &mut Doc, fyo: &mut Fyo) -> Result<(), Error> {
        Party.after_sync(doc, fyo)
    }
}
