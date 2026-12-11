//! Balances on the day before the cut-over date: each ledger's, each party's open bills,
//! and each item's stock by godown, from the openings in the masters and the vouchers
//! before that day.
//!
//! Income and expense ledgers start each financial year at nil: what they held at the end
//! of an earlier year is moved to the profit and loss ledger, as the other app does when a
//! year ends. Stock is valued at its moving average cost.

use indexmap::IndexMap;
use jiff::civil::Date;

use super::books::{Amount, BillKind, SourceBooks, Voucher};
use super::chart::Nature;

/// What a voucher type does to the books.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Effect {
    /// Posts to ledgers, and moves stock when it has item lines.
    Books,
    /// Only moves stock.
    Stock,
    /// Counts stock, setting what each godown holds.
    StockCount,
    /// Neither: orders, memoranda, reversing journals.
    None,
}

/// What a voucher of this base type does.
pub fn effect(base: Option<&str>) -> Effect {
    match base {
        Some(
            "Delivery Note" | "Receipt Note" | "Rejections In" | "Rejections Out" | "Stock Journal"
            | "Material In" | "Material Out",
        ) => Effect::Stock,
        Some("Physical Stock") => Effect::StockCount,
        Some(
            "Sales Order" | "Purchase Order" | "Memorandum" | "Reversing Journal" | "Attendance"
            | "Job Work In Order" | "Job Work Out Order",
        ) => Effect::None,
        _ => Effect::Books,
    }
}

/// The name the profit and loss ledger has in a new company of the other app.
pub const PROFIT_LEDGER: &str = "Profit & Loss A/c";

/// A bill still open on the day.
#[derive(Debug, Clone, PartialEq)]
pub struct OpenBill {
    pub name: String,
    pub date: Option<Date>,
    /// What is owed on it, debit positive.
    pub amount: Amount,
    pub credit_days: Option<i32>,
}

/// An item's stock in a godown on the day.
#[derive(Debug, Clone, PartialEq)]
pub struct StockHeld {
    pub godown: Option<String>,
    pub batch: Option<String>,
    pub quantity: f64,
    pub value: Amount,
}

#[derive(Debug, Clone, Default)]
pub struct Balances {
    /// The day the new books start; balances are as at the end of the day before.
    pub cutover: Option<Date>,
    pub ledgers: IndexMap<String, Amount>,
    /// The open bills of each party ledger kept bill by bill.
    pub bills: IndexMap<String, Vec<OpenBill>>,
    /// What each party ledger holds outside any bill.
    pub on_account: IndexMap<String, Amount>,
    pub stock: IndexMap<String, Vec<StockHeld>>,
    /// The value of stock when the cut-over's financial year began. Earlier years' change
    /// in stock is part of their profit, as the other app counts it.
    pub year_start_stock: Amount,
    /// Vouchers read, by what was done with them.
    pub counted: usize,
    pub after_cutover: usize,
    pub not_posted: usize,
    /// Vouchers whose debits and credits don't agree: their names and the difference.
    pub unbalanced: Vec<(String, Amount)>,
    /// Items whose stock went below nil, and the first day it did.
    pub negative_stock: IndexMap<String, Option<Date>>,
}

impl Balances {
    /// The total value of stock.
    pub fn stock_value(&self) -> Amount {
        self.stock.values().flatten().map(|s| s.value).sum()
    }
}

/// A short name for a voucher in messages: its type, number and date.
pub fn voucher_label(voucher: &Voucher) -> String {
    let mut label = voucher.kind.clone();
    if let Some(number) = &voucher.number {
        label.push_str(&format!(" {number}"));
    }
    if let Some(date) = voucher.date {
        label.push_str(&format!(" of {date}"));
    }
    label
}

/// A bill being followed: its date, what is owed on it, and its credit days.
type BillState = (Option<Date>, Amount, Option<i32>);

#[derive(Default)]
struct ItemStock {
    quantity: f64,
    value: f64,
    /// By godown and batch.
    godowns: IndexMap<Place, f64>,
}

/// A godown and a batch.
type Place = (Option<String>, Option<String>);

impl ItemStock {
    fn average(&self) -> f64 {
        if self.quantity > 0.0 {
            self.value / self.quantity
        } else {
            0.0
        }
    }

    fn take_in(&mut self, godown: Place, quantity: f64, value: f64) {
        self.quantity += quantity;
        self.value += value;
        *self.godowns.entry(godown).or_default() += quantity;
    }

    fn take_out(&mut self, godown: Place, quantity: f64) {
        let value = self.average() * quantity;
        self.quantity -= quantity;
        self.value = if self.quantity > 0.0 {
            (self.value - value).max(0.0)
        } else {
            0.0
        };
        *self.godowns.entry(godown).or_default() -= quantity;
    }
}

/// The balances on the day before `cutover`, for a company whose financial year starts on
/// `year_start` (any year: only its month and day are used).
pub fn balances_at(books: &SourceBooks, cutover: Date, year_start: Date) -> Balances {
    let fy_start = financial_year_start(cutover, year_start);
    let profit_ledger = books.profit_ledger().map(str::to_owned);
    let mut out = Balances {
        cutover: Some(cutover),
        ..Balances::default()
    };
    let mut ledgers: IndexMap<String, Amount> = IndexMap::new();
    // Bills by party ledger, then by name: (date, amount, credit days).
    let mut bills: IndexMap<String, IndexMap<String, BillState>> = IndexMap::new();
    let is_party = |name: &str| {
        matches!(
            books.ledger_nature(name),
            Nature::Debtors | Nature::Creditors
        )
    };

    for ledger in books.ledgers.values() {
        if ledger.opening != 0 {
            *ledgers.entry(ledger.name.clone()).or_default() += ledger.opening;
        }
        if is_party(&ledger.name) {
            let open = bills.entry(ledger.name.clone()).or_default();
            if ledger.bill_wise {
                for bill in &ledger.bills {
                    let entry =
                        open.entry(bill.name.clone())
                            .or_insert((bill.date, 0, bill.credit_days));
                    entry.1 += bill.amount;
                }
            }
        }
    }

    let mut stock: IndexMap<String, ItemStock> = IndexMap::new();
    for item in books.items.values() {
        let held = stock.entry(item.name.clone()).or_default();
        if item.opening.is_empty() {
            if item.opening_quantity != 0.0 || item.opening_value != 0 {
                held.take_in(
                    (None, None),
                    item.opening_quantity,
                    item.opening_value as f64,
                );
            }
        } else {
            for o in &item.opening {
                held.take_in(
                    (o.godown.clone(), o.batch.clone()),
                    o.quantity,
                    o.value as f64,
                );
            }
        }
    }

    let opening_stock: f64 = stock.values().map(|s| s.value).sum();
    let mut year_start_stock: Option<f64> = None;
    let mut sorted: Vec<&Voucher> = books.vouchers.iter().collect();
    sorted.sort_by_key(|v| v.date);
    for voucher in sorted {
        let Some(date) = voucher.date else {
            out.not_posted += 1;
            continue;
        };
        if date >= fy_start && year_start_stock.is_none() {
            year_start_stock = Some(stock.values().map(|s| s.value).sum());
        }
        if date >= cutover {
            out.after_cutover += 1;
            continue;
        }
        let base = books.base_type(&voucher.kind);
        let effect = effect(base);
        if voucher.cancelled || voucher.optional || effect == Effect::None {
            out.not_posted += 1;
            continue;
        }
        out.counted += 1;
        if effect == Effect::Books {
            let total: Amount = voucher.ledgers.iter().map(|l| l.amount).sum();
            if total != 0 {
                out.unbalanced.push((voucher_label(voucher), total));
            }
            for line in &voucher.ledgers {
                // Income and expenses of an earlier year are that year's profit.
                let ledger =
                    if date < fy_start && books.ledger_nature(&line.ledger) == Nature::Revenue {
                        profit_ledger
                            .clone()
                            .unwrap_or_else(|| PROFIT_LEDGER.to_owned())
                    } else {
                        line.ledger.clone()
                    };
                *ledgers.entry(ledger).or_default() += line.amount;
                if is_party(&line.ledger) {
                    let bill_wise = books.ledgers.get(&line.ledger).is_some_and(|l| l.bill_wise);
                    let open = bills.entry(line.ledger.clone()).or_default();
                    if bill_wise {
                        for bill in &line.bills {
                            if bill.kind == BillKind::OnAccount || bill.name.is_empty() {
                                continue;
                            }
                            let entry = open.entry(bill.name.clone()).or_insert((
                                Some(date),
                                0,
                                bill.credit_days,
                            ));
                            entry.1 += bill.amount;
                        }
                    }
                }
            }
        }
        if effect == Effect::Books || effect == Effect::Stock {
            for line in &voucher.stock {
                if line.tracked && effect == Effect::Books {
                    continue;
                }
                let held = stock.entry(line.item.clone()).or_default();
                for part in line.parts() {
                    let place = (part.godown.clone(), part.batch.clone());
                    if part.quantity >= 0.0 {
                        let value = if part.value != 0 {
                            part.value as f64
                        } else {
                            line.rate.map_or(held.average() * part.quantity, |r| {
                                r * part.quantity * 100.0
                            })
                        };
                        held.take_in(place, part.quantity, value);
                    } else {
                        held.take_out(place, -part.quantity);
                    }
                }
                if held.quantity < -0.0005 {
                    out.negative_stock
                        .entry(line.item.clone())
                        .or_insert(Some(date));
                }
            }
        }
        if effect == Effect::StockCount {
            for line in &voucher.stock {
                let held = stock.entry(line.item.clone()).or_default();
                for part in line.parts() {
                    let place = (part.godown.clone(), part.batch.clone());
                    let now = held.godowns.get(&place).copied().unwrap_or(0.0);
                    let counted = part.quantity.abs();
                    if counted > now {
                        let average = held.average();
                        held.take_in(place, counted - now, average * (counted - now));
                    } else if counted < now {
                        held.take_out(place, now - counted);
                    }
                }
            }
        }
    }
    let year_start_stock =
        year_start_stock.unwrap_or_else(|| stock.values().map(|s| s.value).sum());
    out.year_start_stock = year_start_stock.round() as Amount;
    let change = out.year_start_stock - (opening_stock.round() as Amount);
    if change != 0 {
        let profit = profit_ledger
            .clone()
            .unwrap_or_else(|| PROFIT_LEDGER.to_owned());
        *ledgers.entry(profit).or_default() -= change;
    }

    out.ledgers = ledgers.into_iter().filter(|(_, a)| *a != 0).collect();
    for (ledger, open) in bills {
        let balance = out.ledgers.get(&ledger).copied().unwrap_or(0);
        let open: Vec<OpenBill> = open
            .into_iter()
            .filter(|(_, (_, amount, _))| *amount != 0)
            .map(|(name, (date, amount, credit_days))| OpenBill {
                name,
                date,
                amount,
                credit_days,
            })
            .collect();
        // Whatever the bills don't explain is on account, so the two always add up.
        let in_bills: Amount = open.iter().map(|b| b.amount).sum();
        if balance - in_bills != 0 {
            out.on_account.insert(ledger.clone(), balance - in_bills);
        }
        if !open.is_empty() {
            out.bills.insert(ledger, open);
        }
    }
    for (item, held) in stock {
        let quantity: f64 = held.godowns.values().filter(|q| **q > 0.0).sum();
        let rows: Vec<StockHeld> = held
            .godowns
            .iter()
            .filter(|(_, q)| **q > 0.0005)
            .map(|((godown, batch), q)| StockHeld {
                godown: godown.clone(),
                batch: batch.clone(),
                quantity: round3(*q),
                value: if quantity > 0.0 {
                    (held.value.max(0.0) * q / quantity).round() as Amount
                } else {
                    0
                },
            })
            .collect();
        if !rows.is_empty() {
            out.stock.insert(item, rows);
        }
    }
    out
}

fn round3(q: f64) -> f64 {
    (q * 1000.0).round() / 1000.0
}

/// The first day of the financial year that `date` is in.
pub fn financial_year_start(date: Date, year_start: Date) -> Date {
    let this_year = Date::new(date.year(), year_start.month(), year_start.day())
        .unwrap_or(Date::constant(2000, 1, 1));
    if this_year <= date {
        this_year
    } else {
        Date::new(date.year() - 1, year_start.month(), year_start.day()).unwrap_or(this_year)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    pub(crate) fn sample() -> SourceBooks {
        let mut books = SourceBooks::default();
        // The masters as the export writes them by default: UTF-16 with a mark.
        let masters = include_str!("fixtures/masters.xml");
        let mut utf16 = vec![0xFF, 0xFE];
        utf16.extend(masters.encode_utf16().flat_map(|u| u.to_le_bytes()));
        books.read(&utf16);
        books.read(include_bytes!("fixtures/daybook.xml"));
        books
    }

    #[test]
    fn reads_the_sample_company() {
        let books = sample();
        assert_eq!(books.company.as_deref(), Some("Kaveri Traders"));
        assert_eq!(books.company_tax_id.as_deref(), Some("27AAKCK4321M1Z9"));
        assert_eq!(books.groups.len(), 30);
        assert_eq!(books.ledgers.len(), 17);
        assert_eq!(books.items.len(), 2);
        assert_eq!(books.vouchers.len(), 18);
        assert!(!books.damaged);
        assert_eq!(books.base_type("GST Sales"), Some("Sales"));
        assert_eq!(books.nature("Mumbai Customers"), Nature::Debtors);
        assert_eq!(books.nature("Office Expenses"), Nature::Revenue);
        assert_eq!(books.profit_ledger(), Some("Profit & Loss A/c"));

        let sharma = &books.ledgers["Sharma Stores"];
        assert_eq!(sharma.opening, 11_800_000);
        assert_eq!(sharma.tax_id.as_deref(), Some("27AAACS1234A1Z5"));
        assert_eq!(sharma.state.as_deref(), Some("Maharashtra"));
        assert_eq!(sharma.bills[0].name, "KT/24-25/101");
        assert_eq!(sharma.credit_days, Some(30));
        // The newer layout, by the date each detail applies from.
        let patel = &books.ledgers["Patel Distributors"];
        assert_eq!(patel.tax_registration.as_deref(), Some("Regular"));
        assert_eq!(patel.state.as_deref(), Some("Gujarat"));
        assert_eq!(patel.address, ["Plot 7, GIDC", "Ahmedabad"]);
        assert_eq!(
            books.ledgers["Output IGST"].tax_head.as_deref(),
            Some("Integrated Tax")
        );

        let bottle = &books.items["Steel Bottle 1L"];
        assert_eq!(bottle.tax_rate, Some(18.0));
        assert_eq!(bottle.hsn.as_deref(), Some("7323"));
        assert_eq!(bottle.part_number.as_deref(), Some("SB-1L"));
        assert_eq!(bottle.price, Some(350.0));
        assert_eq!(bottle.opening_value, 2_000_000);

        let sale = &books.vouchers[0];
        assert!(sale.invoice);
        assert_eq!(sale.stock[0].quantity, -20.0);
        let total: Amount = sale.ledgers.iter().map(|l| l.amount).sum();
        assert_eq!(total, 0);
        assert_eq!(sale.ledgers.len(), 4);
    }

    #[test]
    fn balances_on_the_day_before_the_cutover_add_up_to_the_stock() {
        let books = sample();
        let cutover = Date::constant(2026, 4, 1);
        let b = balances_at(&books, cutover, Date::constant(2026, 4, 1));
        let ledger = |name: &str| b.ledgers.get(name).copied().unwrap_or(0);
        assert_eq!(ledger("Capital - Ravi Kumar"), -44_400_000);
        assert_eq!(ledger("Cash"), 3_900_000);
        assert_eq!(ledger("HDFC Bank"), 34_900_000);
        assert_eq!(ledger("Sharma Stores"), 826_000);
        assert_eq!(ledger("Gupta Suppliers"), -4_956_000);
        assert_eq!(ledger("Patel Distributors"), 190_000);
        assert_eq!(ledger("Input CGST"), 378_000);
        // Last year's income and expenses, less the stock it added, are its loss.
        assert_eq!(ledger("Sales @ 18%"), 0);
        assert_eq!(ledger("Rent"), 0);
        assert_eq!(ledger("Profit & Loss A/c"), 2_000_000);
        assert_eq!(b.year_start_stock, 7_000_000);
        assert_eq!(b.stock_value(), 7_000_000);
        let total: Amount = b.ledgers.values().sum();
        assert_eq!(total, -b.stock_value());

        assert_eq!(b.counted, 8);
        assert_eq!(b.not_posted, 2);
        assert_eq!(b.after_cutover, 8);
        assert!(b.unbalanced.is_empty());

        assert_eq!(b.bills["Sharma Stores"].len(), 1);
        assert_eq!(b.bills["Sharma Stores"][0].name, "1");
        assert_eq!(b.bills["Sharma Stores"][0].amount, 826_000);
        assert_eq!(b.bills["Gupta Suppliers"][0].name, "GS-120");
        assert_eq!(b.bills["Patel Distributors"][0].amount, 290_000);
        assert_eq!(b.on_account["Patel Distributors"], -100_000);
        assert!(!b.on_account.contains_key("Sharma Stores"));

        let bottle = &b.stock["Steel Bottle 1L"];
        assert_eq!(bottle.len(), 1);
        assert_eq!(bottle[0].godown.as_deref(), Some("Main Location"));
        assert_eq!(bottle[0].quantity, 280.0);
        assert_eq!(bottle[0].value, 5_800_000);
        assert_eq!(b.stock["Lunch Box"][0].quantity, 40.0);
    }

    #[test]
    fn a_cutover_within_the_year_keeps_its_income_and_expenses() {
        let books = sample();
        let b = balances_at(
            &books,
            Date::constant(2025, 9, 1),
            Date::constant(2025, 4, 1),
        );
        assert_eq!(b.ledgers["Sales @ 18%"], -1_200_000);
        assert_eq!(b.ledgers["Purchase @ 18%"], 4_200_000);
        assert!(!b.ledgers.contains_key("Profit & Loss A/c"));
        // The year started with the openings' stock.
        assert_eq!(b.year_start_stock, 3_500_000);
        assert_eq!(
            financial_year_start(Date::constant(2026, 2, 1), Date::constant(2020, 4, 1)),
            Date::constant(2025, 4, 1)
        );
    }
}
