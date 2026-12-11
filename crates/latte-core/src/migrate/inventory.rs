//! The stock the vouchers from the start date on move: goods sold and bought, delivery
//! and receipt notes, stock journals, transfers between godowns and stock counts.
//!
//! They become stock movements, which move stock without posting to the ledger, as the
//! other app's stock doesn't post to its ledgers either. Stock is followed by location
//! and batch from the opening stock on, valued at its moving average cost, and an issue is never
//! more than the location holds, since the company's stock can't go below nil.

use indexmap::IndexMap;
use jiff::civil::Date;

use super::balances::{Effect, effect, voucher_label};
use super::batches::Batches;
use super::books::{Amount, SourceBooks, Voucher};
use super::plan::OpeningStock;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MoveKind {
    Receipt,
    Issue,
    Transfer,
}

impl MoveKind {
    /// The StockMovement's `movementType`.
    pub fn movement_type(self) -> &'static str {
        match self {
            Self::Receipt => "MaterialReceipt",
            Self::Issue => "MaterialIssue",
            Self::Transfer => "MaterialTransfer",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MoveRow {
    pub item: String,
    pub from: Option<String>,
    pub to: Option<String>,
    pub batch: Option<String>,
    pub quantity: f64,
    /// Per unit, to the paisa.
    pub rate: f64,
}

/// One stock movement.
#[derive(Debug, Clone, PartialEq)]
pub struct StockMove {
    pub voucher: String,
    pub date: Date,
    pub kind: MoveKind,
    pub rows: Vec<MoveRow>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Inventory {
    pub moves: Vec<StockMove>,
    /// Each item's quantity and value after the last movement.
    pub stock: IndexMap<String, (f64, Amount)>,
    /// Issues cut to what a location held, as (voucher, item, quantity left out).
    pub short: Vec<(String, String, f64)>,
    /// Stock items the vouchers name that aren't in the masters.
    pub unknown: Vec<String>,
}

/// What [`plan`] reads from the rest of the plan.
pub struct Context<'a> {
    pub books: &'a SourceBooks,
    pub cutover: Date,
    /// Each stock item, and its item.
    pub item_of: &'a IndexMap<String, String>,
    /// The items kept by batch.
    pub batches: &'a Batches,
    /// Each godown, and its location.
    pub locations: &'a IndexMap<String, String>,
    pub default_location: &'a str,
    pub opening: &'a [OpeningStock],
}

#[derive(Debug, Default)]
struct Held {
    /// By location and batch.
    by_location: IndexMap<Place, f64>,
    quantity: f64,
    value: f64,
}

impl Held {
    fn average(&self) -> f64 {
        if self.quantity > 0.0005 {
            self.value / self.quantity
        } else {
            0.0
        }
    }
}

fn paise(rate: f64) -> f64 {
    (rate * 100.0).round() / 100.0
}

const EPSILON: f64 = 0.0005;

/// A location and a batch.
type Place = (String, Option<String>);

/// A stock line's part in one location and batch.
struct Line {
    item: String,
    at: Place,
    /// Negative going out.
    quantity: f64,
    rate: Option<f64>,
}

/// Plans the stock movements of the vouchers dated on or after the cut-over.
pub fn plan(cx: &Context<'_>) -> Inventory {
    let mut out = Inventory::default();
    let mut held: IndexMap<String, Held> = IndexMap::new();
    for row in cx.opening {
        let h = held.entry(row.item.clone()).or_default();
        let at = (row.location.clone(), row.batch.clone());
        *h.by_location.entry(at).or_default() += row.quantity;
        h.quantity += row.quantity;
        h.value += row.quantity * paise(row.rate);
    }
    let location = |godown: &Option<String>| {
        godown
            .as_ref()
            .and_then(|g| cx.locations.get(g))
            .cloned()
            .unwrap_or_else(|| cx.default_location.to_owned())
    };

    let mut vouchers: Vec<&Voucher> = cx
        .books
        .vouchers
        .iter()
        .filter(|v| v.date.is_some_and(|d| d >= cx.cutover))
        .collect();
    vouchers.sort_by_key(|v| v.date);
    for voucher in vouchers {
        let base = cx.books.base_type(&voucher.kind);
        let effect = effect(base);
        if voucher.cancelled || voucher.optional || effect == Effect::None {
            continue;
        }
        let label = voucher_label(voucher);
        let date = voucher.date.unwrap_or(cx.cutover);
        let mut lines: Vec<Line> = Vec::new();
        for line in &voucher.stock {
            // An invoice line for goods a note already moved.
            if line.tracked && effect == Effect::Books {
                continue;
            }
            if line.quantity.abs() < EPSILON {
                continue;
            }
            let Some(item) = cx.item_of.get(&line.item) else {
                if !out.unknown.contains(&line.item) {
                    out.unknown.push(line.item.clone());
                }
                continue;
            };
            for part in line.parts() {
                if part.quantity.abs() < EPSILON {
                    continue;
                }
                let rate = if part.value != 0 {
                    Some(part.value as f64 / 100.0 / part.quantity.abs())
                } else if line.value != 0 {
                    Some(line.value as f64 / 100.0 / line.quantity.abs())
                } else {
                    line.rate
                };
                let batch = cx.batches.of(&line.item, part.batch.as_deref());
                lines.push(Line {
                    item: item.clone(),
                    at: (location(&part.godown), batch),
                    quantity: part.quantity,
                    rate,
                });
            }
        }
        if lines.is_empty() {
            continue;
        }

        if effect == Effect::StockCount {
            // The count is what each location holds now.
            let mut receipt = Vec::new();
            let mut issue = Vec::new();
            for Line {
                item, at, quantity, ..
            } in lines
            {
                let h = held.entry(item.clone()).or_default();
                let now = h.by_location.get(&at).copied().unwrap_or(0.0);
                let counted = quantity.abs();
                let rate = paise(h.average());
                let difference = counted - now;
                if difference > EPSILON {
                    receipt.push(MoveRow {
                        item,
                        from: None,
                        to: Some(at.0.clone()),
                        batch: at.1.clone(),
                        quantity: difference,
                        rate,
                    });
                    take_in(h, &at, difference, rate);
                } else if difference < -EPSILON {
                    issue.push(MoveRow {
                        item,
                        from: Some(at.0.clone()),
                        to: None,
                        batch: at.1.clone(),
                        quantity: -difference,
                        rate,
                    });
                    take_out(h, &at, -difference, rate);
                }
            }
            push(&mut out, &label, date, MoveKind::Receipt, receipt);
            push(&mut out, &label, date, MoveKind::Issue, issue);
            continue;
        }

        // A transfer between godowns: each item goes out of one and into another.
        if let Some(rows) = transfer(&lines) {
            let mut moved = Vec::new();
            for (item, batch, from, to, quantity) in rows {
                let h = held.entry(item.clone()).or_default();
                let source = (from.clone(), batch.clone());
                let available = h.by_location.get(&source).copied().unwrap_or(0.0);
                let quantity = cut(&mut out, &label, &item, quantity, available);
                if quantity < EPSILON {
                    continue;
                }
                let rate = paise(h.average());
                *h.by_location.entry(source).or_default() -= quantity;
                *h.by_location
                    .entry((to.clone(), batch.clone()))
                    .or_default() += quantity;
                moved.push(MoveRow {
                    item,
                    from: Some(from),
                    to: Some(to),
                    batch,
                    quantity,
                    rate,
                });
            }
            push(&mut out, &label, date, MoveKind::Transfer, moved);
            continue;
        }

        // Receipts first, so a voucher that makes goods from others has them.
        let mut receipt = Vec::new();
        let mut issue = Vec::new();
        for line in lines.iter().filter(|l| l.quantity > 0.0) {
            let h = held.entry(line.item.clone()).or_default();
            let rate = paise(line.rate.unwrap_or_else(|| h.average()));
            take_in(h, &line.at, line.quantity, rate);
            receipt.push(MoveRow {
                item: line.item.clone(),
                from: None,
                to: Some(line.at.0.clone()),
                batch: line.at.1.clone(),
                quantity: line.quantity,
                rate,
            });
        }
        for line in lines.iter().filter(|l| l.quantity < 0.0) {
            let h = held.entry(line.item.clone()).or_default();
            let available = h.by_location.get(&line.at).copied().unwrap_or(0.0);
            let quantity = cut(&mut out, &label, &line.item, -line.quantity, available);
            if quantity < EPSILON {
                continue;
            }
            let rate = paise(h.average());
            take_out(h, &line.at, quantity, rate);
            issue.push(MoveRow {
                item: line.item.clone(),
                from: Some(line.at.0.clone()),
                to: None,
                batch: line.at.1.clone(),
                quantity,
                rate,
            });
        }
        push(&mut out, &label, date, MoveKind::Receipt, receipt);
        push(&mut out, &label, date, MoveKind::Issue, issue);
    }
    out.stock = held
        .into_iter()
        .map(|(item, h)| (item, (h.quantity, (h.value * 100.0).round() as Amount)))
        .collect();
    out
}

fn take_in(h: &mut Held, at: &Place, quantity: f64, rate: f64) {
    *h.by_location.entry(at.clone()).or_default() += quantity;
    h.quantity += quantity;
    h.value += quantity * rate;
}

fn take_out(h: &mut Held, at: &Place, quantity: f64, rate: f64) {
    *h.by_location.entry(at.clone()).or_default() -= quantity;
    h.quantity -= quantity;
    h.value -= quantity * rate;
    if h.quantity < EPSILON {
        h.quantity = h.quantity.max(0.0);
        h.value = 0.0;
    }
}

/// What can be issued of `quantity` from a location holding `available`; the rest is
/// noted.
fn cut(out: &mut Inventory, voucher: &str, item: &str, quantity: f64, available: f64) -> f64 {
    let available = available.max(0.0);
    if quantity > available + EPSILON {
        out.short
            .push((voucher.to_owned(), item.to_owned(), quantity - available));
        return available;
    }
    quantity
}

fn push(out: &mut Inventory, voucher: &str, date: Date, kind: MoveKind, rows: Vec<MoveRow>) {
    if !rows.is_empty() {
        out.moves.push(StockMove {
            voucher: voucher.to_owned(),
            date,
            kind,
            rows,
        });
    }
}

/// The lines as transfers, when each item's batch leaves one location and arrives at
/// another in the same quantity: (item, batch, from, to, quantity).
fn transfer(lines: &[Line]) -> Option<Vec<Transfer>> {
    let mut by_item: IndexMap<(&str, &Option<String>), Vec<&Line>> = IndexMap::new();
    for line in lines {
        by_item
            .entry((line.item.as_str(), &line.at.1))
            .or_default()
            .push(line);
    }
    let mut rows = Vec::new();
    for ((item, batch), lines) in by_item {
        let [a, b] = lines.as_slice() else {
            return None;
        };
        let (out, into) = if a.quantity < 0.0 { (a, b) } else { (b, a) };
        if out.quantity >= 0.0
            || into.quantity <= 0.0
            || (out.quantity + into.quantity).abs() > EPSILON
            || out.at.0 == into.at.0
        {
            return None;
        }
        rows.push((
            item.to_owned(),
            batch.clone(),
            out.at.0.clone(),
            into.at.0.clone(),
            into.quantity,
        ));
    }
    Some(rows)
}

/// An item's batch moved from one location to another: (item, batch, from, to, quantity).
type Transfer = (String, Option<String>, String, String, f64);
