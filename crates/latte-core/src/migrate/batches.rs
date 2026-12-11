//! Batches: which items keep their stock by batch, and the batch each of the source's
//! batches becomes.
//!
//! The source names batches per item, so two items can each have a batch `B1`; here a
//! batch's name is the company's alone, so a name more than one item uses is given its
//! item's name too.

use indexmap::{IndexMap, IndexSet};

use super::books::{BatchDates, SourceBooks};

/// What the source's default batch, or a line with no batch, becomes for a batched item.
pub const DEFAULT_BATCH: &str = "Primary Batch";

/// A batch to make.
#[derive(Debug, Clone, PartialEq)]
pub struct Batch {
    pub name: String,
    /// The item it belongs to.
    pub item: String,
    pub dates: BatchDates,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Batches {
    /// The batches to make.
    pub new: Vec<Batch>,
    /// The source's stock items kept by batch.
    pub items: IndexSet<String>,
    /// Each batched stock item's batches (`None` for its default) and what each becomes.
    names: IndexMap<(String, Option<String>), String>,
}

impl Batches {
    /// The batch a stock item's batch becomes; `None` for an item not kept by batch.
    pub fn of(&self, item: &str, batch: Option<&str>) -> Option<String> {
        if !self.items.contains(item) {
            return None;
        }
        self.names
            .get(&(item.to_owned(), batch.map(str::to_owned)))
            .cloned()
            .or_else(|| {
                self.names
                    .get(&(item.to_owned(), Some(DEFAULT_BATCH.to_owned())))
                    .cloned()
            })
    }
}

/// What [`plan`] reads from the rest of the plan.
pub struct Context<'a> {
    pub books: &'a SourceBooks,
    /// Each stock item, and its item.
    pub item_of: &'a IndexMap<String, String>,
    /// Stock items whose item is already in the company.
    pub existing: &'a IndexSet<String>,
    /// Of those, the ones kept by batch.
    pub existing_batched: &'a IndexSet<String>,
    /// Batch names the company already has.
    pub taken: &'a IndexSet<String>,
}

/// Which items are kept by batch, and the batches to make for them: an item new to the
/// company is when the source names a batch of it, and one already here when it is set so.
pub fn plan(cx: &Context<'_>) -> Batches {
    let mut seen: IndexMap<(String, Option<String>), BatchDates> = IndexMap::new();
    let mut see = |item: &str, batch: Option<&String>, dates: BatchDates| {
        let entry = seen.entry((item.to_owned(), batch.cloned())).or_default();
        entry.manufactured = entry.manufactured.or(dates.manufactured);
        entry.expiry = entry.expiry.or(dates.expiry);
    };
    for item in cx.books.items.values() {
        if item.opening.is_empty() && item.opening_quantity != 0.0 {
            see(&item.name, None, BatchDates::default());
        }
        for o in &item.opening {
            see(&item.name, o.batch.as_ref(), o.dates);
        }
    }
    for voucher in &cx.books.vouchers {
        for line in &voucher.stock {
            for part in line.parts() {
                see(&line.item, part.batch.as_ref(), part.dates);
            }
        }
    }

    let mut out = Batches::default();
    for (item, batch) in seen.keys() {
        if !cx.item_of.contains_key(item) || out.items.contains(item) {
            continue;
        }
        let batched = if cx.existing.contains(item) {
            cx.existing_batched.contains(item)
        } else {
            batch.is_some()
        };
        if batched {
            out.items.insert(item.clone());
        }
    }

    // How many items use each name.
    let mut users: IndexMap<&str, IndexSet<&str>> = IndexMap::new();
    for (item, batch) in seen.keys() {
        if out.items.contains(item) {
            let name = batch.as_deref().unwrap_or(DEFAULT_BATCH);
            users.entry(name).or_default().insert(item);
        }
    }
    let mut taken = cx.taken.clone();
    for ((item, batch), dates) in &seen {
        if !out.items.contains(item) {
            continue;
        }
        let latte_item = &cx.item_of[item];
        let base = batch.as_deref().unwrap_or(DEFAULT_BATCH);
        let shared = users.get(base).is_some_and(|u| u.len() > 1);
        let wanted = if shared || taken.contains(base) {
            format!("{base} ({latte_item})")
        } else {
            base.to_owned()
        };
        let name = unique(&wanted, &taken);
        taken.insert(name.clone());
        out.names
            .insert((item.clone(), batch.clone()), name.clone());
        out.new.push(Batch {
            name,
            item: latte_item.clone(),
            dates: *dates,
        });
    }
    out
}

fn unique(name: &str, taken: &IndexSet<String>) -> String {
    if !taken.contains(name) {
        return name.to_owned();
    }
    (2..)
        .map(|n| format!("{name} {n}"))
        .find(|n| !taken.contains(n))
        .unwrap_or_default()
}
