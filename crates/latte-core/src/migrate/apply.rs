//! Writes a [`Plan`] to the company, in one transaction: either all of it is written, or,
//! on any error, none of it.

use indexmap::IndexSet;
use latte_db::{DocValue, DocValueMap, GetAllOptions};

use super::books::Amount;
use super::plan::{OPENING_ITEM, OpeningKind, Plan};
use crate::{Error, Fyo};

/// What the import wrote.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Applied {
    pub accounts: usize,
    pub parties: usize,
    pub items: usize,
    pub opening_docs: usize,
    /// The opening journal entry's name.
    pub journal: Option<String>,
    /// The opening stock's name.
    pub stock: Option<String>,
}

fn text(value: &str) -> DocValue {
    DocValue::Text(value.to_owned())
}

fn values<const N: usize>(pairs: [(&str, DocValue); N]) -> DocValueMap {
    pairs.into_iter().map(|(k, v)| (k.to_owned(), v)).collect()
}

fn amount(value: Amount) -> DocValue {
    DocValue::Number(value as f64 / 100.0)
}

fn existing(fyo: &Fyo, schema: &str) -> IndexSet<String> {
    fyo.db
        .get_all_docs(schema, &GetAllOptions::default())
        .unwrap_or_default()
        .into_iter()
        .filter_map(|row| match row.get("name") {
            Some(DocValue::Text(t)) => Some(t.clone()),
            _ => None,
        })
        .collect()
}

/// Names a new document after `name`, or `name (party)` and then a number when that is
/// taken.
fn free_name(name: &str, party: &str, taken: &mut IndexSet<String>) -> String {
    let candidates = std::iter::once(name.to_owned())
        .chain(std::iter::once(format!("{name} ({party})")))
        .chain((2..).map(|n| format!("{name} ({party}) {n}")));
    let chosen = candidates
        .into_iter()
        .find(|c| !taken.contains(c))
        .unwrap_or_default();
    taken.insert(chosen.clone());
    chosen
}

/// Writes the plan. `progress` is told how many of the steps are done, of how many.
pub fn apply(
    fyo: &mut Fyo,
    plan: &Plan,
    progress: &mut dyn FnMut(usize, usize),
) -> Result<Applied, Error> {
    fyo.atomic(|fyo| write(fyo, plan, progress))
}

fn write(
    fyo: &mut Fyo,
    plan: &Plan,
    progress: &mut dyn FnMut(usize, usize),
) -> Result<Applied, Error> {
    let total =
        plan.accounts.len() + plan.parties.len() + plan.items.len() + plan.opening_docs.len() + 4;
    let mut done = 0;
    let mut step = |progress: &mut dyn FnMut(usize, usize)| {
        done += 1;
        progress(done, total);
    };
    let mut applied = Applied::default();
    let opening_date = plan.opening_date.map(|d| d.to_string()).unwrap_or_default();

    for (schema, field, value) in &plan.settings {
        let mut doc = fyo.get_doc(schema, None)?;
        doc.set(fyo, field, value.clone())?;
        doc.sync(fyo)?;
    }
    step(progress);

    for account in &plan.accounts {
        let mut doc = fyo.get_new_doc(
            "Account",
            values([
                ("name", text(&account.name)),
                (
                    "parentAccount",
                    text(account.parent.as_deref().unwrap_or_default()),
                ),
                ("rootType", text(&account.root_type)),
                ("accountType", text(&account.account_type)),
                ("isGroup", DocValue::Bool(account.is_group)),
            ]),
        )?;
        doc.sync(fyo)?;
        applied.accounts += 1;
        step(progress);
    }

    for (unit, whole) in &plan.units {
        fyo.get_new_doc(
            "UOM",
            values([("name", text(unit)), ("isWhole", DocValue::Bool(*whole))]),
        )?
        .sync(fyo)?;
    }
    let locations = existing(fyo, "Location");
    let mut made: IndexSet<&str> = IndexSet::new();
    for location in plan.locations.values() {
        if !locations.contains(location) && made.insert(location) {
            fyo.get_new_doc("Location", values([("name", text(location))]))?
                .sync(fyo)?;
        }
    }
    for group in &plan.item_groups {
        fyo.get_new_doc("ItemGroup", group.values.clone())?
            .sync(fyo)?;
    }
    for item in &plan.items {
        fyo.get_new_doc("Item", item.values.clone())?.sync(fyo)?;
        applied.items += 1;
        step(progress);
    }
    let has_opening_bills = plan.opening_docs.iter().any(|d| {
        matches!(
            d.kind,
            OpeningKind::SalesInvoice | OpeningKind::PurchaseInvoice
        )
    });
    if has_opening_bills && !fyo.db.exists("Item", Some(OPENING_ITEM))? {
        fyo.get_new_doc(
            "Item",
            values([
                ("name", text(OPENING_ITEM)),
                ("itemType", text("Service")),
                ("for", text("Both")),
                ("incomeAccount", text(&plan.temporary_account)),
                ("expenseAccount", text(&plan.temporary_account)),
                (
                    "description",
                    text("What a party owed, or was owed, when the books were brought over."),
                ),
            ]),
        )?
        .sync(fyo)?;
    }

    for party in &plan.parties {
        let mut values = party.values.clone();
        if let Some(address) = &party.address {
            let mut doc = fyo.get_new_doc("Address", address.clone())?;
            doc.sync(fyo)?;
            if let Some(name) = doc.name() {
                values.insert("address".into(), text(name));
            }
        }
        if !fyo.db.exists(
            "Party",
            party.values.get("name").and_then(|n| match n {
                DocValue::Text(t) => Some(t.as_str()),
                _ => None,
            }),
        )? {
            fyo.get_new_doc("Party", values)?.sync(fyo)?;
            applied.parties += 1;
        }
        step(progress);
    }

    // The opening journal.
    if !plan.journal.is_empty() {
        let rows: Vec<DocValueMap> = plan
            .journal
            .iter()
            .map(|(account, value)| {
                let (debit, credit) = if *value > 0 { (*value, 0) } else { (0, -value) };
                values([
                    ("account", text(account)),
                    ("debit", amount(debit)),
                    ("credit", amount(credit)),
                ])
            })
            .collect();
        let mut doc = fyo.get_new_doc(
            "JournalEntry",
            values([
                ("entryType", text("Opening Entry")),
                ("date", text(&opening_date)),
                (
                    "userRemark",
                    text(&format!(
                        "Opening balances brought over from {}",
                        plan.company.as_deref().unwrap_or("another app")
                    )),
                ),
            ]),
        )?;
        for row in rows {
            doc.push_row(fyo, "accounts", row)?;
        }
        doc.sync(fyo)?;
        doc.submit(fyo)?;
        applied.journal = doc.name().map(str::to_owned);
    }
    step(progress);

    // Open bills and advances.
    let mut sales_names = existing(fyo, "SalesInvoice");
    let mut purchase_names = existing(fyo, "PurchaseInvoice");
    for opening in &plan.opening_docs {
        let date = text(&opening.date.to_string());
        let mut doc = match opening.kind {
            OpeningKind::SalesInvoice | OpeningKind::PurchaseInvoice => {
                let sales = opening.kind == OpeningKind::SalesInvoice;
                let schema = if sales {
                    "SalesInvoice"
                } else {
                    "PurchaseInvoice"
                };
                let mut values = values([("party", text(&opening.party)), ("date", date)]);
                if let Some(name) = &opening.name {
                    let taken = if sales {
                        &mut sales_names
                    } else {
                        &mut purchase_names
                    };
                    values.insert("name".into(), text(&free_name(name, &opening.party, taken)));
                }
                let mut doc = fyo.get_new_doc(schema, values)?;
                doc.push_row(
                    fyo,
                    "items",
                    self::values([
                        ("item", text(OPENING_ITEM)),
                        ("quantity", DocValue::Number(1.0)),
                        ("rate", amount(opening.amount)),
                    ]),
                )?;
                doc
            }
            OpeningKind::Receipt | OpeningKind::Payment => {
                let receive = opening.kind == OpeningKind::Receipt;
                let mut values = values([
                    ("party", text(&opening.party)),
                    ("date", date),
                    ("paymentType", text(if receive { "Receive" } else { "Pay" })),
                    ("amount", amount(opening.amount)),
                ]);
                // The other side is Temporary Opening, which the journal clears.
                let side = if receive { "paymentAccount" } else { "account" };
                values.insert(side.into(), text(&plan.temporary_account));
                let mut doc = fyo.get_new_doc("Payment", values)?;
                doc.set(fyo, side, text(&plan.temporary_account))?;
                doc
            }
        };
        doc.sync(fyo)?;
        doc.submit(fyo)?;
        applied.opening_docs += 1;
        step(progress);
    }

    // Opening stock.
    if !plan.stock.is_empty() {
        let mut doc = fyo.get_new_doc(
            "StockMovement",
            values([
                ("movementType", text("MaterialReceipt")),
                ("date", text(&opening_date)),
            ]),
        )?;
        for row in &plan.stock {
            doc.push_row(
                fyo,
                "items",
                values([
                    ("item", text(&row.item)),
                    ("toLocation", text(&row.location)),
                    ("quantity", DocValue::Number(row.quantity)),
                    ("rate", DocValue::Number((row.rate * 100.0).round() / 100.0)),
                ]),
            )?;
        }
        doc.sync(fyo)?;
        doc.submit(fyo)?;
        applied.stock = doc.name().map(str::to_owned);
    }
    step(progress);
    step(progress);
    Ok(applied)
}
