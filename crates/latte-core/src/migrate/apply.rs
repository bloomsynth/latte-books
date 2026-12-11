//! Writes a [`Plan`] to the company, in one transaction: either all of it is written, or,
//! on any error, none of it.

use indexmap::IndexSet;
use latte_db::{DocValue, DocValueMap, GetAllOptions};

use indexmap::IndexMap;

use super::books::Amount;
use super::history::{Document, InvoiceDoc, JournalDoc, PaymentDoc, Row, VOUCHER_ITEM};
use super::plan::{OPENING_ITEM, OpeningKind, Plan};
use crate::{Error, Fyo};

/// What the import wrote.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Applied {
    pub accounts: usize,
    pub parties: usize,
    pub items: usize,
    pub batches: usize,
    pub opening_docs: usize,
    /// The opening journal entry's name.
    pub journal: Option<String>,
    /// The opening stock's name.
    pub stock: Option<String>,
    /// The vouchers' documents written.
    pub history_docs: usize,
    /// Of the vouchers' invoices, those written with the company's tax templates.
    pub taxed_invoices: usize,
    /// The stock movements written for the vouchers.
    pub stock_moves: usize,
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
    let total = plan.accounts.len()
        + plan.parties.len()
        + plan.items.len()
        + plan.opening_docs.len()
        + plan.history.entries.len()
        + plan.inventory.moves.len()
        + 4;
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
    for batch in &plan.batches.new {
        let mut values = values([("name", text(&batch.name)), ("item", text(&batch.item))]);
        if let Some(date) = batch.dates.manufactured {
            values.insert("manufactureDate".into(), text(&date.to_string()));
        }
        if let Some(date) = batch.dates.expiry {
            values.insert("expiryDate".into(), text(&date.to_string()));
        }
        fyo.get_new_doc("Batch", values)?.sync(fyo)?;
        applied.batches += 1;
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
    // Each party's bills, by the name the source gave them: the invoice that carries it.
    let mut bills: Bills = IndexMap::new();
    for opening in &plan.opening_docs {
        let date = text(&opening.date.to_string());
        let mut wanted: Option<String> = None;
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
                    let chosen = free_name(name, &opening.party, taken);
                    bills.insert(
                        (opening.party.clone(), name.clone()),
                        (schema, chosen.clone()),
                    );
                    values.insert("name".into(), text(&chosen));
                    wanted = Some(chosen);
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
        save_as(fyo, &mut doc, wanted.as_deref())?;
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
            let mut values = values([
                ("item", text(&row.item)),
                ("toLocation", text(&row.location)),
                ("quantity", DocValue::Number(row.quantity)),
                ("rate", DocValue::Number((row.rate * 100.0).round() / 100.0)),
            ]);
            if let Some(batch) = &row.batch {
                values.insert("batch".into(), text(batch));
            }
            doc.push_row(fyo, "items", values)?;
        }
        doc.sync(fyo)?;
        doc.submit(fyo)?;
        applied.stock = doc.name().map(str::to_owned);
    }
    step(progress);

    // The vouchers from the cut-over on.
    if !plan.history.entries.is_empty() {
        write_items(fyo, plan)?;
    }
    for entry in &plan.history.entries {
        for document in &entry.docs {
            match document {
                Document::Invoice(invoice) => {
                    let taken = if invoice.sales {
                        &mut sales_names
                    } else {
                        &mut purchase_names
                    };
                    let taxed = write_invoice(fyo, invoice, taken, &mut bills)?;
                    applied.taxed_invoices += usize::from(taxed);
                }
                Document::Payment(payment) => write_payment(fyo, payment, &bills)?,
                Document::Journal(journal) => write_journal(fyo, journal)?,
            }
            applied.history_docs += 1;
        }
        step(progress);
    }
    for movement in &plan.inventory.moves {
        let mut doc = fyo.get_new_doc(
            "StockMovement",
            values([
                ("movementType", text(movement.kind.movement_type())),
                ("date", text(&movement.date.to_string())),
            ]),
        )?;
        for row in &movement.rows {
            let mut values = values([
                ("item", text(&row.item)),
                ("quantity", DocValue::Number(row.quantity)),
                ("rate", DocValue::Number(row.rate)),
            ]);
            if let Some(from) = &row.from {
                values.insert("fromLocation".into(), text(from));
            }
            if let Some(to) = &row.to {
                values.insert("toLocation".into(), text(to));
            }
            if let Some(batch) = &row.batch {
                values.insert("batch".into(), text(batch));
            }
            doc.push_row(fyo, "items", values)?;
        }
        doc.sync(fyo)?;
        doc.submit(fyo)?;
        applied.stock_moves += 1;
        step(progress);
    }
    step(progress);
    Ok(applied)
}

/// Saves a new document under `name`: a document with a number series is named from it
/// when saved, so it is renamed before it is submitted.
fn save_as(fyo: &mut Fyo, doc: &mut crate::Doc, name: Option<&str>) -> Result<(), Error> {
    doc.sync(fyo)?;
    if let Some(name) = name
        && doc.name() != Some(name)
    {
        doc.rename(fyo, name)?;
    }
    Ok(())
}

/// Bills by (party, name the source gave it): the invoice's schema and name.
type Bills = IndexMap<(String, String), (&'static str, String)>;

/// An amount as a money value, for fields set one by one.
fn money(fyo: &Fyo, value: Amount) -> Result<DocValue, Error> {
    let sign = if value < 0 { "-" } else { "" };
    let text = format!("{sign}{}.{:02}", value.abs() / 100, value.abs() % 100);
    fyo.db
        .pesa()
        .parse(&text)
        .map(DocValue::Money)
        .map_err(|e| Error::Value(e.to_string()))
}

fn money_of(value: Option<&DocValue>) -> Amount {
    let n = match value {
        Some(DocValue::Money(m)) => m.round(None).parse().unwrap_or(0.0),
        Some(DocValue::Number(n)) => *n,
        _ => 0.0,
    };
    (n * 100.0).round() as Amount
}

/// The items the vouchers' lines need: one for each ledger that isn't a stock item, and
/// one for a party's part of a split voucher.
fn write_items(fyo: &mut Fyo, plan: &Plan) -> Result<(), Error> {
    for item in &plan.history.items {
        fyo.get_new_doc(
            "Item",
            values([
                ("name", text(&item.name)),
                ("itemType", text("Service")),
                ("for", text("Both")),
                ("incomeAccount", text(&item.account)),
                ("expenseAccount", text(&item.account)),
                ("description", text(&format!("Lines on {}.", item.ledger))),
            ]),
        )?
        .sync(fyo)?;
    }
    let split = plan.history.entries.iter().any(|e| e.split);
    if split && !fyo.db.exists("Item", Some(VOUCHER_ITEM))? {
        fyo.get_new_doc(
            "Item",
            values([
                ("name", text(VOUCHER_ITEM)),
                ("itemType", text("Service")),
                ("for", text("Both")),
                ("incomeAccount", text(&plan.temporary_account)),
                ("expenseAccount", text(&plan.temporary_account)),
                (
                    "description",
                    text("A party's part of a voucher brought over; the voucher's other lines are in the journal entry of the same day."),
                ),
            ]),
        )?
        .sync(fyo)?;
    }
    Ok(())
}

fn invoice_doc(
    fyo: &mut Fyo,
    invoice: &InvoiceDoc,
    name: &str,
    rows: &[Row],
) -> Result<crate::Doc, Error> {
    let schema = if invoice.sales {
        "SalesInvoice"
    } else {
        "PurchaseInvoice"
    };
    let mut doc = fyo.get_new_doc(
        schema,
        values([
            ("name", text(name)),
            ("party", text(&invoice.party)),
            ("date", text(&invoice.date.to_string())),
        ]),
    )?;
    doc.set(fyo, "makeAutoPayment", DocValue::Bool(false))?;
    doc.set(fyo, "makeAutoStockTransfer", DocValue::Bool(false))?;
    if let Some(remark) = &invoice.remark {
        doc.set(fyo, "terms", text(remark))?;
    }
    for (idx, row) in rows.iter().enumerate() {
        doc.append(
            fyo,
            "items",
            values([
                ("item", text(&row.item)),
                ("quantity", DocValue::Number(row.quantity)),
            ]),
        )?;
        let rate = money(fyo, row.rate)?;
        doc.set_child(fyo, "items", idx, "rate", rate)?;
        doc.set_child(fyo, "items", idx, "account", text(&row.account))?;
        doc.set_child(
            fyo,
            "items",
            idx,
            "tax",
            text(row.tax.as_deref().unwrap_or_default()),
        )?;
        if let Some(description) = &row.description {
            doc.set_child(fyo, "items", idx, "description", text(description))?;
        }
        if let Some(batch) = &row.batch {
            doc.set_child(fyo, "items", idx, "batch", text(batch))?;
        }
    }
    Ok(doc)
}

/// Whether the invoice's taxes and total came out as the voucher's.
fn same_as_voucher(doc: &crate::Doc, invoice: &InvoiceDoc) -> bool {
    let mut taxes: IndexMap<String, Amount> = IndexMap::new();
    for row in doc.table("taxes") {
        let account = match row.get("account") {
            Some(DocValue::Text(a)) => a.clone(),
            _ => String::new(),
        };
        *taxes.entry(account).or_default() += money_of(row.get("amount"));
    }
    taxes.retain(|_, a| *a != 0);
    let mut wanted = invoice.taxes.clone();
    wanted.retain(|_, a| *a != 0);
    taxes.len() == wanted.len()
        && wanted.iter().all(|(a, v)| taxes.get(a) == Some(v))
        && money_of(doc.get("grandTotal")) == invoice.total
}

/// Writes an invoice, with tax templates when they give the voucher's taxes; says whether
/// they did.
fn write_invoice(
    fyo: &mut Fyo,
    invoice: &InvoiceDoc,
    taken: &mut IndexSet<String>,
    bills: &mut Bills,
) -> Result<bool, Error> {
    let name = free_name(&invoice.name, &invoice.party, taken);
    let mut taxed = false;
    let mut doc = None;
    if let Some(rows) = &invoice.taxed {
        let candidate = invoice_doc(fyo, invoice, &name, rows)?;
        if same_as_voucher(&candidate, invoice) {
            doc = Some(candidate);
            taxed = true;
        }
    }
    let mut doc = match doc {
        Some(doc) => doc,
        None => invoice_doc(fyo, invoice, &name, &invoice.rows)?,
    };
    if !taxed && money_of(doc.get("grandTotal")) != invoice.total {
        return Err(Error::Validation(format!(
            "Invoice {name} for {} came to {} instead of {}.",
            invoice.party,
            super::plan::money(money_of(doc.get("grandTotal"))),
            super::plan::money(invoice.total)
        )));
    }
    save_as(fyo, &mut doc, Some(&name))?;
    // Saving fills what was left empty, so the total is checked again.
    if money_of(doc.get("grandTotal")) != invoice.total {
        return Err(Error::Validation(format!(
            "Invoice {name} for {} came to {} instead of {} when saved.",
            invoice.party,
            super::plan::money(money_of(doc.get("grandTotal"))),
            super::plan::money(invoice.total)
        )));
    }
    doc.submit(fyo)?;
    let schema = if invoice.sales {
        "SalesInvoice"
    } else {
        "PurchaseInvoice"
    };
    for bill in invoice.bills.iter().chain(std::iter::once(&invoice.name)) {
        bills
            .entry((invoice.party.clone(), bill.clone()))
            .or_insert((schema, name.clone()));
    }
    Ok(taxed)
}

fn write_payment(fyo: &mut Fyo, payment: &PaymentDoc, bills: &Bills) -> Result<(), Error> {
    let date = text(&payment.date.to_string());
    let mut doc = fyo.get_new_doc(
        "Payment",
        values([
            ("party", text(&payment.party)),
            ("date", date.clone()),
            (
                "paymentType",
                text(if payment.receive { "Receive" } else { "Pay" }),
            ),
        ]),
    )?;
    if payment.bank && fyo.db.exists("PaymentMethod", Some("Bank"))? {
        doc.set(fyo, "paymentMethod", text("Bank"))?;
        doc.set(fyo, "clearanceDate", date)?;
    }
    doc.set(fyo, "referenceId", text(&payment.reference))?;
    let side = if payment.receive {
        "paymentAccount"
    } else {
        "account"
    };
    doc.set(fyo, side, text(&payment.account))?;
    let value = money(fyo, payment.amount)?;
    doc.set(fyo, "amount", value)?;
    // Settle the bills it names, as far as they are still open.
    let mut left = payment.amount;
    let mut idx = 0;
    for (bill, value) in &payment.against {
        let Some((schema, name)) = bills.get(&(payment.party.clone(), bill.clone())) else {
            continue;
        };
        let outstanding = money_of(
            fyo.get_value(schema, Some(name), "outstandingAmount")
                .as_ref(),
        );
        let settle = (*value).min(outstanding).min(left);
        if settle <= 0 {
            continue;
        }
        doc.append(
            fyo,
            "for",
            values([
                ("referenceType", text(schema)),
                ("referenceName", text(name)),
            ]),
        )?;
        let value = money(fyo, settle)?;
        doc.set_child(fyo, "for", idx, "amount", value)?;
        idx += 1;
        left -= settle;
    }
    // Settling bills can change the amount; it is the voucher's.
    let value = money(fyo, payment.amount)?;
    doc.set(fyo, "amount", value)?;
    doc.set(fyo, side, text(&payment.account))?;
    doc.sync(fyo)?;
    doc.submit(fyo)?;
    Ok(())
}

fn write_journal(fyo: &mut Fyo, journal: &JournalDoc) -> Result<(), Error> {
    let mut doc = fyo.get_new_doc(
        "JournalEntry",
        values([
            ("entryType", text(journal.entry_type)),
            ("date", text(&journal.date.to_string())),
            ("userRemark", text(&journal.remark)),
        ]),
    )?;
    for (account, value) in &journal.rows {
        let (debit, credit) = if *value > 0 { (*value, 0) } else { (0, -value) };
        doc.push_row(
            fyo,
            "accounts",
            values([
                ("account", text(account)),
                ("debit", amount(debit)),
                ("credit", amount(credit)),
            ]),
        )?;
    }
    doc.sync(fyo)?;
    doc.submit(fyo)?;
    Ok(())
}
