//! The match report: what each account, party and item holds in Latte on the opening
//! date, beside what the source said it should.

use indexmap::IndexMap;
use latte_db::{DocValue, Filter, GetAllOptions, QueryFilter};

use super::books::Amount;
use super::plan::Plan;
use crate::Fyo;

/// One line of the report.
#[derive(Debug, Clone, PartialEq)]
pub struct Line {
    pub name: String,
    /// The source ledgers it holds, when they are named otherwise.
    pub sources: Vec<String>,
    pub expected: Amount,
    pub actual: Amount,
}

impl Line {
    pub fn matches(&self) -> bool {
        self.expected == self.actual
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct StockLine {
    pub item: String,
    pub expected_quantity: f64,
    pub actual_quantity: f64,
    pub expected_value: Amount,
    pub actual_value: Amount,
}

impl StockLine {
    /// Quantities match; values within a rupee, as rates are kept to the paisa.
    pub fn matches(&self) -> bool {
        (self.expected_quantity - self.actual_quantity).abs() < 0.0005
            && (self.expected_value - self.actual_value).abs() <= 100
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Report {
    pub accounts: Vec<Line>,
    pub parties: Vec<Line>,
    pub stock: Vec<StockLine>,
}

impl Report {
    pub fn matches(&self) -> bool {
        self.accounts.iter().all(Line::matches)
            && self.parties.iter().all(Line::matches)
            && self.stock.iter().all(StockLine::matches)
    }

    /// The totals of the accounts' expected and actual balances, debit and credit:
    /// `(expected debit, expected credit, actual debit, actual credit)`.
    pub fn totals(&self) -> (Amount, Amount, Amount, Amount) {
        let mut t = (0, 0, 0, 0);
        for line in &self.accounts {
            if line.expected > 0 {
                t.0 += line.expected;
            } else {
                t.1 -= line.expected;
            }
            if line.actual > 0 {
                t.2 += line.actual;
            } else {
                t.3 -= line.actual;
            }
        }
        t
    }
}

fn number(value: Option<&DocValue>) -> f64 {
    match value {
        Some(DocValue::Money(m)) => m.round(None).parse().unwrap_or(0.0),
        Some(DocValue::Number(n)) => *n,
        Some(DocValue::Text(t)) => t.parse().unwrap_or(0.0),
        _ => 0.0,
    }
}

fn to_amount(value: f64) -> Amount {
    (value * 100.0).round() as Amount
}

/// Balances by `key` (account or party) from the ledger, up to the opening date.
fn ledger_balances(fyo: &Fyo, key: &str, until: &str) -> IndexMap<String, Amount> {
    let options = GetAllOptions {
        fields: Some(vec![key.to_owned(), "debit".into(), "credit".into()]),
        filters: QueryFilter::from([
            ("reverted".to_owned(), Filter::from(false)),
            (
                "date".to_owned(),
                Filter::op("<=", format!("{until}T23:59:59.999Z")),
            ),
        ]),
        ..GetAllOptions::default()
    };
    let mut out: IndexMap<String, Amount> = IndexMap::new();
    for row in fyo
        .db
        .get_all_docs("AccountingLedgerEntry", &options)
        .unwrap_or_default()
    {
        let Some(DocValue::Text(name)) = row.get(key) else {
            continue;
        };
        if name.is_empty() {
            continue;
        }
        let value = to_amount(number(row.get("debit")) - number(row.get("credit")));
        *out.entry(name.clone()).or_default() += value;
    }
    out
}

/// What each party owes (positive) or is owed, up to the opening date: its invoices'
/// outstanding amounts, less what its payments hold beyond the invoices they pay.
fn party_balances(fyo: &Fyo, until: &str) -> IndexMap<String, Amount> {
    let mut out: IndexMap<String, Amount> = IndexMap::new();
    let filters = || {
        QueryFilter::from([
            ("submitted".to_owned(), Filter::from(true)),
            ("cancelled".to_owned(), Filter::from(false)),
            (
                "date".to_owned(),
                Filter::op("<=", format!("{until}T23:59:59.999Z")),
            ),
        ])
    };
    for (schema, sign) in [("SalesInvoice", 1.0), ("PurchaseInvoice", -1.0)] {
        let options = GetAllOptions {
            fields: Some(vec!["party".into(), "outstandingAmount".into()]),
            filters: filters(),
            ..GetAllOptions::default()
        };
        for row in fyo.db.get_all_docs(schema, &options).unwrap_or_default() {
            if let Some(DocValue::Text(party)) = row.get("party") {
                *out.entry(party.clone()).or_default() +=
                    to_amount(sign * number(row.get("outstandingAmount")));
            }
        }
    }
    let options = GetAllOptions {
        fields: Some(vec![
            "name".into(),
            "party".into(),
            "paymentType".into(),
            "amount".into(),
        ]),
        filters: filters(),
        ..GetAllOptions::default()
    };
    for row in fyo.db.get_all_docs("Payment", &options).unwrap_or_default() {
        let (Some(DocValue::Text(name)), Some(DocValue::Text(party))) =
            (row.get("name"), row.get("party"))
        else {
            continue;
        };
        let allocated: f64 = fyo
            .db
            .get_all_docs(
                "PaymentFor",
                &GetAllOptions {
                    fields: Some(vec!["amount".into()]),
                    filters: QueryFilter::from([(
                        "parent".to_owned(),
                        Filter::from(name.as_str()),
                    )]),
                    ..GetAllOptions::default()
                },
            )
            .unwrap_or_default()
            .iter()
            .map(|r| number(r.get("amount")))
            .sum();
        let unallocated = number(row.get("amount")) - allocated;
        let sign = match row.get("paymentType") {
            Some(DocValue::Text(t)) if t == "Receive" => -1.0,
            _ => 1.0,
        };
        *out.entry(party.clone()).or_default() += to_amount(sign * unallocated);
    }
    out
}

/// Compares the company, as it is now, with what the plan expected.
pub fn reconcile(fyo: &Fyo, plan: &Plan) -> Report {
    let opening = plan
        .opening_date
        .map(|d| d.to_string())
        .unwrap_or_else(|| "9999-12-31".into());
    // With the vouchers brought, balances are compared on the last one's day.
    let until = plan
        .history
        .until
        .map(|d| d.to_string())
        .unwrap_or_else(|| opening.clone());
    let accounts = ledger_balances(fyo, "account", &until);
    let parties = party_balances(fyo, &until);

    let mut expected = plan.expected.clone();
    for (account, movement) in &plan.history.movements {
        *expected.entry(account.clone()).or_default() += movement;
    }
    let mut expected_parties = plan.expected_parties.clone();
    for (party, movement) in &plan.history.party_movements {
        *expected_parties.entry(party.clone()).or_default() += movement;
    }
    // Receivables and payables, which the parties' documents carry.
    let account_of_party = |name: &str| -> Option<String> {
        match fyo.get_value("Party", Some(name), "defaultAccount") {
            Some(DocValue::Text(a)) if !a.is_empty() => Some(a),
            _ => None,
        }
    };
    for (party, balance) in &expected_parties {
        if let Some(account) = account_of_party(party) {
            *expected.entry(account).or_default() += balance;
        }
    }
    expected.entry(plan.temporary_account.clone()).or_default();

    let mut report = Report::default();
    for (account, value) in &expected {
        let sources = plan
            .sources
            .get(account)
            .filter(|s| s.len() > 1 || s.first().is_some_and(|n| n != account))
            .cloned()
            .unwrap_or_default();
        report.accounts.push(Line {
            name: account.clone(),
            sources,
            expected: *value,
            actual: accounts.get(account).copied().unwrap_or(0),
        });
    }
    // Anything else on the books on that day, which the source didn't have.
    for (account, value) in &accounts {
        if !expected.contains_key(account) && *value != 0 {
            report.accounts.push(Line {
                name: account.clone(),
                sources: Vec::new(),
                expected: 0,
                actual: *value,
            });
        }
    }
    for (party, value) in &expected_parties {
        report.parties.push(Line {
            name: party.clone(),
            sources: Vec::new(),
            expected: *value,
            actual: parties.get(party).copied().unwrap_or(0),
        });
    }

    // Stock, from the stock ledger: after the vouchers' movements when there are any.
    let moved = !plan.inventory.moves.is_empty();
    let stock_until = if moved {
        until.clone()
    } else {
        opening.clone()
    };
    let options = GetAllOptions {
        fields: Some(vec!["item".into(), "quantity".into(), "rate".into()]),
        filters: QueryFilter::from([(
            "date".to_owned(),
            Filter::op("<=", format!("{stock_until}T23:59:59.999Z")),
        )]),
        ..GetAllOptions::default()
    };
    let mut held: IndexMap<String, (f64, f64)> = IndexMap::new();
    for row in fyo
        .db
        .get_all_docs("StockLedgerEntry", &options)
        .unwrap_or_default()
    {
        let Some(DocValue::Text(item)) = row.get("item") else {
            continue;
        };
        let quantity = number(row.get("quantity"));
        let entry = held.entry(item.clone()).or_default();
        entry.0 += quantity;
        entry.1 += quantity * number(row.get("rate"));
    }
    let mut wanted: IndexMap<String, (f64, Amount)> = IndexMap::new();
    if moved {
        wanted = plan.inventory.stock.clone();
    } else {
        for row in &plan.stock {
            let entry = wanted.entry(row.item.clone()).or_default();
            entry.0 += row.quantity;
            entry.1 += row.value;
        }
    }
    for (item, (quantity, value)) in wanted {
        let (actual_quantity, actual_value) = held.get(&item).copied().unwrap_or_default();
        report.stock.push(StockLine {
            item,
            expected_quantity: quantity,
            actual_quantity,
            expected_value: value,
            actual_value: to_amount(actual_value),
        });
    }
    report
}
