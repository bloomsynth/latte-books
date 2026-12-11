//! The vouchers dated on or after the start date, as documents of their own.
//!
//! A sale or purchase with one party becomes an invoice, a receipt or payment between a
//! party and a cash or bank account becomes a payment, and a voucher without parties
//! becomes a journal entry. Any other voucher is split: its lines that aren't on a party
//! go into a journal entry, and each party's part goes on an invoice or payment of its own,
//! both against the temporary account, so the books get exactly the voucher's lines.
//!
//! An invoice is first tried with the company's tax templates, which is what its tax
//! reports read; [`super::apply`] keeps that only when the taxes and total come out the
//! same as the voucher's, and otherwise posts each line as it stands.

use indexmap::{IndexMap, IndexSet};
use jiff::civil::Date;

use super::TaxRules;
use super::balances::{Effect, effect, voucher_label};
use super::batches::Batches;
use super::books::{Amount, BillKind, SourceBooks, Voucher};
use super::chart::Nature;

/// The item carrying a party's part of a voucher that was split.
pub const VOUCHER_ITEM: &str = "Imported Voucher";

/// A line of an invoice.
#[derive(Debug, Clone, PartialEq)]
pub struct Row {
    pub item: String,
    pub quantity: f64,
    /// Per unit, positive.
    pub rate: Amount,
    pub account: String,
    /// The tax template it is tried with, if any.
    pub tax: Option<String>,
    pub description: Option<String>,
    /// Its batch, for an item kept by batch.
    pub batch: Option<String>,
}

impl Row {
    pub fn amount(&self) -> Amount {
        (self.rate as f64 * self.quantity).round() as Amount
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct InvoiceDoc {
    pub sales: bool,
    pub name: String,
    pub party: String,
    pub date: Date,
    /// The rows with their tax templates, when the voucher's taxes might come out the same.
    pub taxed: Option<Vec<Row>>,
    /// Each line as it stands, taxes and rounding included.
    pub rows: Vec<Row>,
    /// The voucher's taxes, by account, positive.
    pub taxes: IndexMap<String, Amount>,
    /// What the party owes or is owed, positive.
    pub total: Amount,
    /// Bills it settles or opens, by the name the source gave them.
    pub bills: Vec<String>,
    pub remark: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PaymentDoc {
    pub receive: bool,
    pub party: String,
    pub date: Date,
    /// Positive.
    pub amount: Amount,
    /// The cash, bank or temporary account the money goes to or comes from.
    pub account: String,
    pub bank: bool,
    /// Bills it settles, by the name the source gave them, and how much of each.
    pub against: Vec<(String, Amount)>,
    /// The voucher's number or reference.
    pub reference: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct JournalDoc {
    pub date: Date,
    pub entry_type: &'static str,
    /// Account and amount, debit positive.
    pub rows: Vec<(String, Amount)>,
    pub remark: String,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Document {
    Invoice(InvoiceDoc),
    Payment(PaymentDoc),
    Journal(JournalDoc),
}

/// One voucher and what it becomes.
#[derive(Debug, Clone, PartialEq)]
pub struct Entry {
    pub voucher: String,
    pub docs: Vec<Document>,
    /// Whether it was split into a journal entry and the parties' documents.
    pub split: bool,
}

/// An item made for the lines on a ledger that isn't a stock item: a service, a tax or
/// the rounding.
#[derive(Debug, Clone, PartialEq)]
pub struct LedgerItem {
    pub name: String,
    pub account: String,
    pub ledger: String,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct History {
    pub entries: Vec<Entry>,
    pub items: Vec<LedgerItem>,
    /// The date of the last voucher brought.
    pub until: Option<Date>,
    /// What the vouchers add to each account, debit positive, parties' accounts aside.
    pub movements: IndexMap<String, Amount>,
    /// What they add to each party's balance, debit positive.
    pub party_movements: IndexMap<String, Amount>,
    /// Vouchers left out, with why.
    pub skipped: Vec<(String, String)>,
}

impl History {
    pub fn invoices(&self) -> usize {
        self.count(|d| matches!(d, Document::Invoice(_)))
    }

    pub fn payments(&self) -> usize {
        self.count(|d| matches!(d, Document::Payment(_)))
    }

    pub fn journals(&self) -> usize {
        self.count(|d| matches!(d, Document::Journal(_)))
    }

    pub fn split(&self) -> usize {
        self.entries.iter().filter(|e| e.split).count()
    }

    fn count(&self, f: impl Fn(&Document) -> bool) -> usize {
        self.entries
            .iter()
            .flat_map(|e| &e.docs)
            .filter(|d| f(d))
            .count()
    }
}

/// What [`plan`] reads from the rest of the plan.
pub struct Context<'a> {
    pub books: &'a SourceBooks,
    pub cutover: Date,
    /// Each ledger that isn't a party, and its account.
    pub ledger_accounts: &'a IndexMap<String, String>,
    /// Each party ledger, and its party.
    pub party_of: &'a IndexMap<String, String>,
    /// Each stock item, and its item.
    pub item_of: &'a IndexMap<String, String>,
    /// The items kept by batch.
    pub batches: &'a Batches,
    /// Account types, by account.
    pub account_types: &'a IndexMap<String, String>,
    pub temporary_account: &'a str,
    pub rules: Option<&'a dyn TaxRules>,
    /// The names items already have.
    pub item_names: IndexSet<String>,
}

/// A document name for a voucher: its number when that says what it is, else its type
/// and number.
pub fn doc_name(voucher: &Voucher) -> String {
    match voucher.number.as_deref().map(str::trim) {
        Some(n) if !n.is_empty() && !n.chars().all(|c| c.is_ascii_digit()) => n.to_owned(),
        Some(n) if !n.is_empty() => format!("{} {n}", voucher.kind),
        _ => voucher.kind.clone(),
    }
}

/// The JournalEntry type for a voucher of this base type.
fn entry_type(base: Option<&str>) -> &'static str {
    match base {
        Some("Contra") => "Contra Entry",
        Some("Credit Note") => "Credit Note",
        Some("Debit Note") => "Debit Note",
        _ => "Journal Entry",
    }
}

/// Plans the vouchers dated on or after the cut-over.
pub fn plan(cx: &mut Context<'_>) -> History {
    let mut history = History::default();
    let mut ledger_items: IndexMap<String, LedgerItem> = IndexMap::new();
    let mut vouchers: Vec<&Voucher> = cx
        .books
        .vouchers
        .iter()
        .filter(|v| v.date.is_some_and(|d| d >= cx.cutover))
        .collect();
    vouchers.sort_by_key(|v| v.date);
    for voucher in vouchers {
        let base = cx.books.base_type(&voucher.kind);
        if voucher.cancelled || voucher.optional || effect(base) != Effect::Books {
            continue;
        }
        let label = voucher_label(voucher);
        let date = voucher.date.unwrap_or(cx.cutover);
        let lines: Vec<_> = voucher.ledgers.iter().filter(|l| l.amount != 0).collect();
        if lines.is_empty() {
            continue;
        }
        let total: Amount = lines.iter().map(|l| l.amount).sum();
        if total != 0 {
            history
                .skipped
                .push((label, "its lines don't balance".to_owned()));
            continue;
        }
        if let Some(line) = lines.iter().find(|l| {
            !cx.party_of.contains_key(&l.ledger) && !cx.ledger_accounts.contains_key(&l.ledger)
        }) {
            history.skipped.push((
                label,
                format!("ledger {} isn't in the masters file", line.ledger),
            ));
            continue;
        }
        let docs = documents(cx, voucher, base, date, &mut ledger_items);
        let split = docs.iter().any(|d| match d {
            Document::Journal(j) => j.rows.iter().any(|(a, _)| a == cx.temporary_account),
            _ => false,
        });
        for line in &lines {
            if let Some(party) = cx.party_of.get(&line.ledger) {
                *history.party_movements.entry(party.clone()).or_default() += line.amount;
            } else if let Some(account) = cx.ledger_accounts.get(&line.ledger) {
                *history.movements.entry(account.clone()).or_default() += line.amount;
            }
        }
        history.until = Some(history.until.map_or(date, |u| u.max(date)));
        history.entries.push(Entry {
            voucher: label,
            docs,
            split,
        });
    }
    history.items = ledger_items.into_values().collect();
    history
}

/// The item a ledger's lines go on in an invoice, made the first time it is needed.
fn ledger_item(
    cx: &mut Context<'_>,
    items: &mut IndexMap<String, LedgerItem>,
    ledger: &str,
) -> String {
    if let Some(item) = items.get(ledger) {
        return item.name.clone();
    }
    let mut name = ledger.to_owned();
    let mut n = 2;
    while cx.item_names.contains(&name) {
        name = format!("{ledger} ({n})");
        n += 1;
    }
    cx.item_names.insert(name.clone());
    let account = cx.ledger_accounts.get(ledger).cloned().unwrap_or_default();
    items.insert(
        ledger.to_owned(),
        LedgerItem {
            name: name.clone(),
            account,
            ledger: ledger.to_owned(),
        },
    );
    name
}

/// A quantity and a rate that give `amount` exactly, with the quantity kept when it can be.
fn quantity_rate(quantity: f64, amount: Amount) -> (f64, Amount, Option<String>) {
    if quantity > 0.0 {
        let rate = (amount as f64 / quantity).round() as Amount;
        if (rate as f64 * quantity).round() as Amount == amount {
            return (quantity, rate, None);
        }
        return (
            1.0,
            amount,
            Some(format!(
                "{quantity} at {}",
                super::plan::money((amount as f64 / quantity).round() as Amount)
            )),
        );
    }
    (1.0, amount, None)
}

fn documents(
    cx: &mut Context<'_>,
    voucher: &Voucher,
    base: Option<&str>,
    date: Date,
    items: &mut IndexMap<String, LedgerItem>,
) -> Vec<Document> {
    let lines: Vec<_> = voucher.ledgers.iter().filter(|l| l.amount != 0).collect();
    let party_lines: Vec<_> = lines
        .iter()
        .filter(|l| cx.party_of.contains_key(&l.ledger))
        .collect();
    let remark = voucher.narration.clone();
    let name = doc_name(voucher);

    // A sale or purchase with one party, every other line the other way.
    let sales = base == Some("Sales");
    if (sales || base == Some("Purchase"))
        && let [party_line] = party_lines.as_slice()
        && (party_line.amount > 0) == sales
        && lines
            .iter()
            .filter(|l| l.ledger != party_line.ledger)
            .all(|l| (l.amount < 0) == sales)
        && let Some(invoice) = invoice(cx, voucher, party_line, sales, date, &name, items)
    {
        return vec![Document::Invoice(invoice)];
    }

    // Money from or to one party.
    if let [party_line] = party_lines.as_slice()
        && lines.len() == 2
        && !matches!(base, Some("Sales" | "Purchase"))
    {
        let other = lines
            .iter()
            .find(|l| l.ledger != party_line.ledger)
            .expect("two lines");
        let account = cx.ledger_accounts.get(&other.ledger).cloned();
        let kind = account
            .as_deref()
            .and_then(|a| cx.account_types.get(a))
            .map(String::as_str);
        if let (Some(account), Some(kind @ ("Cash" | "Bank"))) = (account, kind) {
            let receive = party_line.amount < 0;
            return vec![Document::Payment(PaymentDoc {
                receive,
                party: cx.party_of[&party_line.ledger].clone(),
                date,
                amount: party_line.amount.abs(),
                account,
                bank: kind == "Bank",
                against: against(party_line),
                reference: voucher.reference.clone().unwrap_or_else(|| name.clone()),
            })];
        }
    }

    // Anything else: a journal entry for the lines that aren't on parties, and each
    // party's part against the temporary account.
    let mut rows: Vec<(String, Amount)> = Vec::new();
    let mut docs = Vec::new();
    for line in &lines {
        if let Some(party) = cx.party_of.get(&line.ledger) {
            rows.push((cx.temporary_account.to_owned(), line.amount));
            let customer = cx.books.ledger_nature(&line.ledger) == Nature::Debtors;
            let amount = line.amount.abs();
            // A customer's debit or a supplier's credit is a bill; the others are money.
            if customer == (line.amount > 0) {
                let bills: Vec<String> = line
                    .bills
                    .iter()
                    .filter(|b| b.kind == BillKind::New && !b.name.is_empty())
                    .map(|b| b.name.clone())
                    .collect();
                docs.push(Document::Invoice(InvoiceDoc {
                    sales: customer,
                    name: name.clone(),
                    party: party.clone(),
                    date,
                    taxed: None,
                    rows: vec![Row {
                        item: VOUCHER_ITEM.to_owned(),
                        quantity: 1.0,
                        rate: amount,
                        account: cx.temporary_account.to_owned(),
                        tax: None,
                        description: Some(voucher_label(voucher)),
                        batch: None,
                    }],
                    taxes: IndexMap::new(),
                    total: amount,
                    bills,
                    remark: remark.clone(),
                }));
            } else {
                docs.push(Document::Payment(PaymentDoc {
                    receive: line.amount < 0,
                    party: party.clone(),
                    date,
                    amount,
                    account: cx.temporary_account.to_owned(),
                    bank: false,
                    against: against(line),
                    reference: name.clone(),
                }));
            }
        } else {
            rows.push((cx.ledger_accounts[&line.ledger].clone(), line.amount));
        }
    }
    let mut text = voucher_label(voucher);
    if let Some(narration) = &voucher.narration {
        text.push_str(": ");
        text.push_str(narration);
    }
    docs.insert(
        0,
        Document::Journal(JournalDoc {
            date,
            entry_type: entry_type(base),
            rows,
            remark: text,
        }),
    );
    docs
}

/// The bills a party line settles.
fn against(line: &super::books::LedgerLine) -> Vec<(String, Amount)> {
    line.bills
        .iter()
        .filter(|b| b.kind == BillKind::Against && !b.name.is_empty())
        .map(|b| (b.name.clone(), b.amount.abs()))
        .collect()
}

/// An invoice for a sale or purchase whose lines all go the same way.
fn invoice(
    cx: &mut Context<'_>,
    voucher: &Voucher,
    party_line: &super::books::LedgerLine,
    sales: bool,
    date: Date,
    name: &str,
    items: &mut IndexMap<String, LedgerItem>,
) -> Option<InvoiceDoc> {
    let tax_ledger = |ledger: &str| {
        cx.books
            .ledgers
            .get(ledger)
            .and_then(|l| l.tax_head.as_deref())
    };
    let mut goods: Vec<(Row, Option<f64>)> = Vec::new();
    let mut taxes: IndexMap<String, Amount> = IndexMap::new();
    // Each line as it stands, and whether all of them are goods or taxes.
    let mut plain: Vec<Row> = Vec::new();
    let mut only_goods = true;
    let mut inter_state = false;
    for line in voucher
        .ledgers
        .iter()
        .filter(|l| l.amount != 0 && l.ledger != party_line.ledger)
    {
        let account = cx.ledger_accounts.get(&line.ledger)?.clone();
        let amount = line.amount.abs();
        if let Some(head) = tax_ledger(&line.ledger) {
            inter_state |= cx.rules.is_some_and(|r| r.inter_state(head));
            *taxes.entry(account.clone()).or_default() += amount;
            let item = ledger_item(cx, items, &line.ledger);
            plain.push(Row {
                item,
                quantity: 1.0,
                rate: amount,
                account,
                tax: None,
                description: None,
                batch: None,
            });
            continue;
        }
        // The stock lines posted to this ledger, then what is left of it.
        let mut left = amount;
        let mut described: Vec<String> = Vec::new();
        for stock in voucher
            .stock
            .iter()
            .filter(|s| s.ledger.as_deref() == Some(line.ledger.as_str()) && s.value != 0)
        {
            let item = cx.item_of.get(&stock.item)?.clone();
            let (quantity, rate, description) = quantity_rate(stock.quantity.abs(), stock.value);
            let tax_rate = cx.books.items.get(&stock.item).and_then(|i| i.tax_rate);
            described.push(format!("{} × {item}", stock.quantity.abs()));
            // An invoice moves no stock here, so its row names the line's first batch.
            let batch = cx.batches.of(&stock.item, stock.batch.as_deref());
            goods.push((
                Row {
                    item,
                    quantity,
                    rate,
                    account: account.clone(),
                    tax: None,
                    description,
                    batch,
                },
                tax_rate,
            ));
            left -= stock.value;
        }
        if left < 0 {
            return None;
        }
        let revenue =
            cx.books.ledger_nature(&line.ledger) == Nature::Revenue && !is_round_off(&line.ledger);
        let item = ledger_item(cx, items, &line.ledger);
        if left > 0 {
            let row = Row {
                item: item.clone(),
                quantity: 1.0,
                rate: left,
                account: account.clone(),
                tax: None,
                description: None,
                batch: None,
            };
            if revenue {
                goods.push((row, None));
            } else {
                only_goods = false;
            }
        }
        // Posted as it stands, the whole line goes on the ledger's item: a stock item
        // would bring its own tax back.
        plain.push(Row {
            item,
            quantity: 1.0,
            rate: amount,
            account,
            tax: None,
            description: (!described.is_empty()).then(|| described.join(", ")),
            batch: None,
        });
    }
    let total = party_line.amount.abs();
    let bills: Vec<String> = party_line
        .bills
        .iter()
        .filter(|b| b.kind == BillKind::New && !b.name.is_empty())
        .map(|b| b.name.clone())
        .collect();

    // With tax templates: only when nothing but goods and taxes is on it.
    let taxable: Amount = goods.iter().map(|(r, _)| r.amount()).sum();
    let implied = (taxable > 0).then(|| {
        let tax: Amount = taxes.values().sum();
        (tax as f64 * 10_000.0 / taxable as f64).round() / 100.0
    });
    let taxed = (only_goods && !goods.is_empty() && cx.rules.is_some())
        .then(|| {
            goods
                .iter()
                .map(|(row, rate)| {
                    let mut row = row.clone();
                    // A row left without a template takes its item's when saved, so one
                    // charged no tax is given the nil rate's.
                    let rate = if taxes.is_empty() {
                        0.0
                    } else {
                        rate.or(implied)?
                    };
                    row.tax = Some(cx.rules?.line_tax(rate, inter_state)?);
                    Some(row)
                })
                .collect::<Option<Vec<Row>>>()
        })
        .flatten();
    Some(InvoiceDoc {
        sales,
        name: name.to_owned(),
        party: cx.party_of[&party_line.ledger].clone(),
        date,
        taxed,
        rows: plain,
        taxes,
        total,
        bills,
        remark: voucher.narration.clone(),
    })
}

fn is_round_off(ledger: &str) -> bool {
    ledger
        .to_lowercase()
        .replace([' ', '-'], "")
        .contains("roundoff")
}
