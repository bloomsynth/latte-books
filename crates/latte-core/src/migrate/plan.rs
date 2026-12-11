//! What an import will write: the accounts, parties, items and opening entries, mapped
//! onto the company's chart, and the notes the user should read before importing.
//!
//! Nothing is written here; [`super::apply`] writes the plan.

use indexmap::{IndexMap, IndexSet};
use jiff::ToSpan;
use jiff::civil::Date;
use latte_db::{DocValue, DocValueMap, GetAllOptions};

use super::balances::{Balances, balances_at};
use super::batches::{self, Batches};
use super::books::{Amount, SourceBooks};
use super::chart::{self, Nature};
use super::history::{self, History};
use super::inventory::{self, Inventory};
use crate::Fyo;
use crate::models::helpers::single_text;

/// Groups the user moved: source group to the Latte group account it goes under.
pub type Places = IndexMap<String, String>;

/// What the user chose for the import.
#[derive(Debug, Clone, PartialEq)]
pub struct Options {
    /// The day the books start in Latte; balances are brought as at the day before.
    pub cutover: Date,
    pub places: Places,
    /// Whether the vouchers dated on or after the cut-over come across as documents.
    pub history: bool,
}

/// An account of the company, as the plan sees it.
#[derive(Debug, Clone, PartialEq)]
pub struct Account {
    pub name: String,
    pub parent: Option<String>,
    pub root_type: String,
    pub account_type: String,
    pub is_group: bool,
}

/// Where a source group goes.
#[derive(Debug, Clone, PartialEq)]
pub struct GroupPlace {
    pub group: String,
    /// The Latte group account its ledgers go under.
    pub account: String,
    /// Whether that account is made by the import.
    pub new: bool,
    /// The group account it sits under: `account` itself unless the import makes it.
    pub under: String,
    /// Whether it is one of the other app's predefined groups.
    pub predefined: bool,
    /// Whether the user should look at it.
    pub review: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Party {
    pub name: String,
    pub role: &'static str,
    /// The source ledger it comes from.
    pub ledger: String,
    pub values: DocValueMap,
    pub address: Option<DocValueMap>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Item {
    pub name: String,
    pub values: DocValueMap,
}

/// What an opening document is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OpeningKind {
    SalesInvoice,
    PurchaseInvoice,
    /// Money received ahead of a bill.
    Receipt,
    /// Money paid ahead of a bill.
    Payment,
}

/// A document carrying a party's opening balance: an open bill or an advance.
#[derive(Debug, Clone, PartialEq)]
pub struct OpeningDoc {
    pub kind: OpeningKind,
    pub party: String,
    /// The bill's name, kept as the document's; `None` for an amount on account.
    pub name: Option<String>,
    pub date: Date,
    /// Positive.
    pub amount: Amount,
}

/// Stock of an item at a location on the day before the cut-over.
#[derive(Debug, Clone, PartialEq)]
pub struct OpeningStock {
    pub item: String,
    pub location: String,
    pub batch: Option<String>,
    pub quantity: f64,
    /// Per unit, in the currency.
    pub rate: f64,
    /// Its value in the source.
    pub value: Amount,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Level {
    /// Something the import changed or couldn't carry over.
    Warning,
    /// Worth knowing.
    Info,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Note {
    pub level: Level,
    pub text: String,
}

#[derive(Debug, Clone, Default)]
pub struct Plan {
    pub company: Option<String>,
    pub cutover: Option<Date>,
    /// The day the opening entries are dated: the day before the cut-over.
    pub opening_date: Option<Date>,
    pub groups: Vec<GroupPlace>,
    /// Group and ledger accounts to make, parents first.
    pub accounts: Vec<Account>,
    /// Each source ledger that isn't a party, and the account it becomes or joins.
    pub ledger_accounts: IndexMap<String, String>,
    pub parties: Vec<Party>,
    pub units: Vec<(String, bool)>,
    pub item_groups: Vec<Item>,
    pub items: Vec<Item>,
    /// Each godown, and the location it becomes.
    pub locations: IndexMap<String, String>,
    pub default_location: String,
    /// The opening journal's lines: account and amount, debit positive.
    pub journal: Vec<(String, Amount)>,
    pub opening_docs: Vec<OpeningDoc>,
    pub stock: Vec<OpeningStock>,
    /// The items kept by batch, and the batches to make.
    pub batches: Batches,
    /// Settings to set: (schema, field, value).
    pub settings: Vec<(String, String, DocValue)>,
    /// What each Latte account should hold on the opening date, from the source: the
    /// match report compares the two.
    pub expected: IndexMap<String, Amount>,
    /// The parties' balances from the source, by party.
    pub expected_parties: IndexMap<String, Amount>,
    /// The source ledgers each Latte account holds, for the match report.
    pub sources: IndexMap<String, Vec<String>>,
    pub temporary_account: String,
    /// The account the year's change in stock is posted to, at a cut-over within a year.
    pub stock_change_account: String,
    pub stock_account: String,
    pub notes: Vec<Note>,
    pub balances: Balances,
    /// The vouchers from the cut-over on, when they are brought.
    pub history: History,
    /// The stock those vouchers move.
    pub inventory: Inventory,
}

/// The name of the item that carries opening bills.
pub const OPENING_ITEM: &str = "Opening Balance";

impl Plan {
    pub fn warnings(&self) -> impl Iterator<Item = &Note> {
        self.notes.iter().filter(|n| n.level == Level::Warning)
    }

    fn note(&mut self, level: Level, text: impl Into<String>) {
        self.notes.push(Note {
            level,
            text: text.into(),
        });
    }

    /// How many records of each kind the import writes.
    pub fn counts(&self) -> Vec<(&'static str, usize)> {
        let new_accounts = self.accounts.len();
        vec![
            ("accounts", new_accounts),
            ("parties", self.parties.len()),
            ("items", self.items.len()),
            ("opening bills and advances", self.opening_docs.len()),
            ("journal lines", self.journal.len()),
            ("stock rows", self.stock.len()),
            ("batches", self.batches.new.len()),
            ("invoices", self.history.invoices()),
            ("payments", self.history.payments()),
            ("journal entries", self.history.journals()),
            ("stock movements", self.inventory.moves.len()),
        ]
    }
}

/// The company's accounts, by name.
pub fn accounts(fyo: &Fyo) -> IndexMap<String, Account> {
    let options = GetAllOptions {
        fields: Some(
            [
                "name",
                "parentAccount",
                "rootType",
                "accountType",
                "isGroup",
            ]
            .map(str::to_owned)
            .to_vec(),
        ),
        ..GetAllOptions::default()
    };
    let text = |row: &DocValueMap, field: &str| match row.get(field) {
        Some(DocValue::Text(t)) => t.clone(),
        _ => String::new(),
    };
    fyo.db
        .get_all_docs("Account", &options)
        .unwrap_or_default()
        .into_iter()
        .map(|row| {
            let account = Account {
                name: text(&row, "name"),
                parent: Some(text(&row, "parentAccount")).filter(|p| !p.is_empty()),
                root_type: text(&row, "rootType"),
                account_type: text(&row, "accountType"),
                is_group: matches!(row.get("isGroup"), Some(DocValue::Bool(true)))
                    || matches!(row.get("isGroup"), Some(DocValue::Number(n)) if *n != 0.0),
            };
            (account.name.clone(), account)
        })
        .collect()
}

fn names(fyo: &Fyo, schema: &str) -> IndexSet<String> {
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

fn text(value: &str) -> DocValue {
    DocValue::Text(value.to_owned())
}

/// A name that isn't in `taken`: `name`, else `name (2)`, `name (3)`...
fn unique(name: &str, taken: &IndexSet<String>) -> String {
    if !taken.contains(name) {
        return name.to_owned();
    }
    (2..)
        .map(|n| format!("{name} ({n})"))
        .find(|n| !taken.contains(n))
        .unwrap_or_default()
}

/// The first of `places` that is a group account of the company.
fn first_group(places: &[&str], accounts: &IndexMap<String, Account>) -> Option<String> {
    places
        .iter()
        .find(|p| accounts.get(**p).is_some_and(|a| a.is_group))
        .map(|p| (*p).to_owned())
}

/// The account of a type, preferring one named `name`.
fn account_of_type(
    accounts: &IndexMap<String, Account>,
    account_type: &str,
    name: &str,
) -> Option<String> {
    accounts
        .get(name)
        .filter(|a| !a.is_group)
        .or_else(|| {
            accounts
                .values()
                .find(|a| !a.is_group && a.account_type == account_type)
        })
        .map(|a| a.name.clone())
}

/// Plans the import of `books` into the company.
pub fn plan(fyo: &Fyo, books: &SourceBooks, options: &Options) -> Plan {
    let mut accounts = accounts(fyo);
    let year_start =
        match crate::models::helpers::single_value(fyo, "AccountingSettings", "fiscalYearStart") {
            // Saved as midnight where the company was set up, so read it back there.
            Some(DocValue::Date(d)) => Some(crate::fyo::format::local_date(d)),
            Some(DocValue::Text(t)) => t.get(..10).and_then(|d| d.parse().ok()),
            _ => None,
        }
        .unwrap_or(Date::constant(2000, 4, 1));
    let balances = balances_at(books, options.cutover, year_start);
    let mut plan = Plan {
        company: books.company.clone(),
        cutover: Some(options.cutover),
        opening_date: options.cutover.checked_sub(1.day()).ok(),
        ..Plan::default()
    };
    let rules = fyo.region().import_tax();
    let country = single_text(fyo, "AccountingSettings", "country").unwrap_or_default();
    let opening_date = plan.opening_date.unwrap_or(options.cutover);

    // Where each group's ledgers go.
    let mut taken: IndexSet<String> = accounts.keys().cloned().collect();
    let mut place_of: IndexMap<String, String> = IndexMap::new();
    let fallback = |nature: Nature, accounts: &IndexMap<String, Account>| {
        let places: &[&str] = match nature {
            Nature::Revenue => &["Indirect Expenses", "Expenses"],
            _ => &["Current Liabilities", "Source of Funds (Liabilities)"],
        };
        first_group(places, accounts).unwrap_or_default()
    };
    // Parents before children.
    let mut order: Vec<&str> = books.groups.keys().map(String::as_str).collect();
    order.sort_by_key(|g| books.group_path(g).len());
    for group in order {
        let source = &books.groups[group];
        let predefined = source
            .reserved
            .as_deref()
            .and_then(chart::predefined)
            .or_else(|| chart::predefined(group));
        let chosen = options
            .places
            .get(group)
            .filter(|p| accounts.get(*p).is_some_and(|a| a.is_group))
            .cloned();
        let (account, new, under) = if let Some(p) = predefined {
            let account = chosen.unwrap_or_else(|| {
                first_group(p.places, &accounts).unwrap_or_else(|| fallback(p.nature, &accounts))
            });
            (account.clone(), false, account)
        } else {
            // A group of the company's own: a new group account under the chosen place, or
            // under its parent's place.
            let parent = chosen
                .or_else(|| {
                    source
                        .parent
                        .as_ref()
                        .and_then(|p| place_of.get(p))
                        .cloned()
                })
                .unwrap_or_else(|| fallback(books.nature(group), &accounts));
            if matches!(books.nature(group), Nature::Debtors | Nature::Creditors) {
                // Parties aren't accounts, so their groups need none.
                (parent.clone(), false, parent)
            } else if accounts.get(group).is_some_and(|a| a.is_group) {
                (group.to_owned(), false, group.to_owned())
            } else {
                let name = unique(group, &taken);
                taken.insert(name.clone());
                let root_type = accounts
                    .get(&parent)
                    .map(|a| a.root_type.clone())
                    .unwrap_or_default();
                let account = Account {
                    name: name.clone(),
                    parent: Some(parent.clone()),
                    root_type,
                    account_type: String::new(),
                    is_group: true,
                };
                accounts.insert(name.clone(), account.clone());
                plan.accounts.push(account);
                (name, true, parent)
            }
        };
        place_of.insert(group.to_owned(), account.clone());
        let review = predefined.is_some_and(|p| p.review);
        plan.groups.push(GroupPlace {
            group: group.to_owned(),
            account,
            new,
            under,
            predefined: predefined.is_some(),
            review,
        });
    }
    // A ledger whose group isn't in the files goes by the predefined group of its name.
    let place_for = |group: &str, accounts: &IndexMap<String, Account>| {
        place_of
            .get(group)
            .cloned()
            .or_else(|| chart::predefined(group).and_then(|p| first_group(p.places, accounts)))
    };

    plan.temporary_account = account_of_type(&accounts, "Temporary", "Temporary Opening")
        .unwrap_or_else(|| "Temporary Opening".into());
    plan.stock_account = single_text(fyo, "InventorySettings", "stockInHand")
        .or_else(|| account_of_type(&accounts, "Stock", "Stock In Hand"))
        .unwrap_or_else(|| "Stock In Hand".into());
    plan.stock_change_account = single_text(fyo, "InventorySettings", "costOfGoodsSold")
        .or_else(|| account_of_type(&accounts, "Cost of Goods Sold", "Cost of Goods Sold"))
        .unwrap_or_else(|| "Cost of Goods Sold".into());
    let round_off = single_text(fyo, "AccountingSettings", "roundOffAccount");
    let retained = chart::RETAINED_PROFIT
        .iter()
        .find(|n| accounts.get(**n).is_some_and(|a| !a.is_group))
        .map(|n| (*n).to_owned());

    // Ledgers: parties, or accounts made or joined.
    let party_names = names(fyo, "Party");
    let mut party_taken = party_names.clone();
    let mut party_of: IndexMap<String, String> = IndexMap::new();
    for ledger in books.ledgers.values() {
        let nature = books.nature(&ledger.parent);
        if matches!(nature, Nature::Debtors | Nature::Creditors) {
            let role = if nature == Nature::Debtors {
                "Customer"
            } else {
                "Supplier"
            };
            let name = if party_names.contains(&ledger.name) {
                ledger.name.clone()
            } else {
                let name = unique(&ledger.name, &party_taken);
                party_taken.insert(name.clone());
                name
            };
            let mut values = DocValueMap::new();
            values.insert("name".into(), text(&name));
            values.insert("role".into(), text(role));
            if let Some(email) = &ledger.email {
                values.insert("email".into(), text(email));
            }
            if let Some(phone) = &ledger.phone {
                values.insert("phone".into(), text(phone));
            }
            if let Some(rules) = rules {
                let (tax, note) = rules
                    .party_values(ledger.tax_registration.as_deref(), ledger.tax_id.as_deref());
                values.extend(tax);
                if let Some(note) = note {
                    plan.note(Level::Warning, format!("{name}: {note}"));
                }
            }
            let address = address(ledger, &country);
            party_of.insert(ledger.name.clone(), name.clone());
            plan.parties.push(Party {
                name,
                role,
                ledger: ledger.name.clone(),
                values,
                address,
            });
            continue;
        }
        if ledger.parent.is_empty() {
            // The profit and loss ledger joins the company's retained profit.
            if let Some(account) = &retained {
                plan.ledger_accounts
                    .insert(ledger.name.clone(), account.clone());
            }
            continue;
        }
        let predefined_ledger = chart::PREDEFINED_LEDGERS
            .iter()
            .find(|(n, _)| *n == ledger.name)
            .map(|(_, a)| *a)
            .filter(|a| accounts.get(*a).is_some_and(|a| !a.is_group));
        let tax_account = ledger
            .tax_head
            .as_deref()
            .and_then(|h| rules.and_then(|r| r.tax_account(h)))
            .filter(|a| accounts.get(*a).is_some_and(|a| !a.is_group));
        let is_round_off = nature == Nature::Revenue
            && ledger
                .name
                .to_lowercase()
                .replace(' ', "")
                .contains("roundoff");
        let place =
            place_for(&ledger.parent, &accounts).unwrap_or_else(|| fallback(nature, &accounts));
        let root_type = accounts
            .get(&place)
            .map(|a| a.root_type.clone())
            .unwrap_or_default();
        let joined = predefined_ledger
            .map(str::to_owned)
            .or(tax_account.map(str::to_owned))
            .or_else(|| round_off.clone().filter(|_| is_round_off))
            .or_else(|| {
                // An account the chart already has, of the same kind.
                accounts
                    .get(&ledger.name)
                    .filter(|a| !a.is_group && a.root_type == root_type)
                    .map(|a| a.name.clone())
            });
        let account = match joined {
            Some(account) => account,
            None => {
                let name = unique(&ledger.name, &taken);
                taken.insert(name.clone());
                let predefined = books.predefined_of(&ledger.parent);
                let mut account_type = predefined
                    .map(|p| p.account_type.to_owned())
                    .unwrap_or_default();
                if ledger.tax_head.is_some() {
                    account_type = "Tax".into();
                }
                if nature == Nature::Revenue && root_type == "Expense" {
                    account_type.clear();
                }
                let account = Account {
                    name: name.clone(),
                    parent: Some(place.clone()),
                    root_type,
                    account_type,
                    is_group: false,
                };
                accounts.insert(name.clone(), account.clone());
                plan.accounts.push(account);
                if name != ledger.name {
                    plan.note(
                        Level::Info,
                        format!(
                            "Ledger {} is named {name}, as the name was taken.",
                            ledger.name
                        ),
                    );
                }
                name
            }
        };
        plan.ledger_accounts.insert(ledger.name.clone(), account);
    }
    if books.profit_ledger().is_some() && retained.is_none() {
        plan.note(
            Level::Warning,
            "The chart has no Reserves and Surplus or Retained Earnings account, so past profit is left in Temporary Opening.",
        );
    }

    // Units, item groups, items and godowns.
    let uoms = names(fyo, "UOM");
    let mut units: IndexSet<String> = IndexSet::new();
    for item in books.items.values() {
        if let Some(unit) = &item.unit
            && !uoms.contains(unit)
        {
            units.insert(unit.clone());
        }
    }
    plan.units = units
        .into_iter()
        .map(|u| {
            let whole = books.units.get(&u).is_none_or(|s| s.decimals == 0);
            (u, whole)
        })
        .collect();
    let item_group_names = names(fyo, "ItemGroup");
    for group in books.stock_groups.values() {
        if item_group_names.contains(&group.name) {
            continue;
        }
        let mut values = DocValueMap::new();
        values.insert("name".into(), text(&group.name));
        if let Some(hsn) = &group.hsn {
            values.insert("hsnCode".into(), text(hsn));
        }
        if let Some(tax) = group
            .tax_rate
            .and_then(|r| rules.and_then(|ru| ru.item_tax(r)))
        {
            values.insert("tax".into(), text(&tax));
        }
        plan.item_groups.push(Item {
            name: group.name.clone(),
            values,
        });
    }
    let item_names = names(fyo, "Item");
    let mut item_taken = item_names.clone();
    item_taken.insert(OPENING_ITEM.into());
    let mut item_of: IndexMap<String, String> = IndexMap::new();
    for item in books.items.values() {
        if item_names.contains(&item.name) {
            item_of.insert(item.name.clone(), item.name.clone());
            continue;
        }
        let name = unique(&item.name, &item_taken);
        item_taken.insert(name.clone());
        item_of.insert(item.name.clone(), name.clone());
        let mut values = DocValueMap::new();
        values.insert("name".into(), text(&name));
        values.insert("itemType".into(), text("Product"));
        values.insert("for".into(), text("Both"));
        values.insert("trackItem".into(), DocValue::Bool(true));
        if let Some(unit) = &item.unit {
            values.insert("unit".into(), text(unit));
        }
        if let Some(code) = &item.part_number {
            values.insert("itemCode".into(), text(code));
        }
        if let Some(description) = &item.description {
            values.insert("description".into(), text(description));
        }
        if let Some(price) = item.price {
            values.insert("rate".into(), DocValue::Number(price));
        }
        let group = item.parent.as_ref().and_then(|p| books.stock_groups.get(p));
        if let Some(group) = group {
            values.insert("itemGroup".into(), text(&group.name));
        }
        let hsn = item
            .hsn
            .clone()
            .or_else(|| group.and_then(|g| g.hsn.clone()));
        if let Some(hsn) = hsn {
            values.insert("hsnCode".into(), text(&hsn));
        }
        let rate = item.tax_rate.or_else(|| group.and_then(|g| g.tax_rate));
        if let Some(rate) = rate {
            match rules.and_then(|r| r.item_tax(rate)) {
                Some(tax) => {
                    values.insert("tax".into(), text(&tax));
                }
                None => plan.note(
                    Level::Warning,
                    format!("{name}: no tax template for {rate}%, so the item has no tax."),
                ),
            }
        }
        plan.items.push(Item { name, values });
    }

    // Batches.
    let existing: IndexSet<String> = item_of
        .iter()
        .filter(|(source, name)| source == name && item_names.contains(*name))
        .map(|(source, _)| source.clone())
        .collect();
    let existing_batched: IndexSet<String> = existing
        .iter()
        .filter(|source| {
            crate::fyo::model::helpers::is_truthy(
                fyo.get_value("Item", Some(&item_of[*source]), "hasBatch")
                    .as_ref(),
            )
        })
        .cloned()
        .collect();
    plan.batches = batches::plan(&batches::Context {
        books,
        item_of: &item_of,
        existing: &existing,
        existing_batched: &existing_batched,
        taken: &names(fyo, "Batch"),
    });
    for item in &mut plan.items {
        let batched = item_of
            .iter()
            .any(|(source, name)| name == &item.name && plan.batches.items.contains(source));
        if batched {
            item.values.insert("hasBatch".into(), DocValue::Bool(true));
        }
    }

    plan.default_location =
        single_text(fyo, "InventorySettings", "defaultLocation").unwrap_or_else(|| "Stores".into());
    for godown in books.godowns.keys() {
        let location = if godown.eq_ignore_ascii_case("Main Location") {
            plan.default_location.clone()
        } else {
            godown.clone()
        };
        plan.locations.insert(godown.clone(), location);
    }

    // Settings.
    if let (Some(rules), Some(tax_id)) = (rules, &books.company_tax_id) {
        for (schema, field, value) in rules.company_values(tax_id) {
            plan.settings
                .push((schema.into(), field.into(), DocValue::Text(value)));
        }
    }
    if !plan.items.is_empty() || !books.items.is_empty() {
        plan.settings.push((
            "AccountingSettings".into(),
            "enableInventory".into(),
            DocValue::Bool(true),
        ));
    }
    if !plan.batches.items.is_empty() {
        plan.settings.push((
            "InventorySettings".into(),
            "enableBatches".into(),
            DocValue::Bool(true),
        ));
        plan.note(
            Level::Info,
            format!(
                "{} items keep their stock by batch; {} batches come across.",
                plan.batches.items.len(),
                plan.batches.new.len()
            ),
        );
    }

    // Opening balances.
    let mut journal: IndexMap<String, Amount> = IndexMap::new();
    let mut stock_ledgers: Vec<String> = Vec::new();
    for (ledger, amount) in &balances.ledgers {
        if party_of.contains_key(ledger) {
            continue;
        }
        let account = match plan.ledger_accounts.get(ledger) {
            Some(account) => account.clone(),
            None => {
                plan.note(
                    Level::Warning,
                    format!(
                        "Ledger {ledger} isn't in the masters file; its balance is left in {}.",
                        plan.temporary_account
                    ),
                );
                plan.temporary_account.clone()
            }
        };
        *journal.entry(account.clone()).or_default() += amount;
        *plan.expected.entry(account.clone()).or_default() += amount;
        plan.sources
            .entry(account)
            .or_default()
            .push(ledger.clone());
        if books.ledger_nature(ledger) == Nature::Stock && *amount != 0 {
            stock_ledgers.push(ledger.clone());
        }
    }
    // A stock ledger with a balance of its own is how the other app keeps stock when its
    // accounts aren't tied to the items: the ledger is then the stock's value in the
    // books, and the items' value isn't counted again.
    let stock_value = if stock_ledgers.is_empty() {
        balances.stock_value()
    } else {
        plan.note(
            Level::Info,
            format!(
                "Stock's value in the accounts is what {} holds, as the items' value isn't tied to the accounts there; the items' stock comes across without posting to the ledger.",
                stock_ledgers.join(", ")
            ),
        );
        0
    };
    if stock_value != 0 {
        *journal.entry(plan.stock_account.clone()).or_default() += stock_value;
        *plan.expected.entry(plan.stock_account.clone()).or_default() += stock_value;
    }
    let mut parties_total = 0;
    for party in &plan.parties {
        let balance = balances.ledgers.get(&party.ledger).copied().unwrap_or(0);
        if balance == 0 {
            continue;
        }
        parties_total += balance;
        plan.expected_parties.insert(party.name.clone(), balance);
        let debtor = party.role == "Customer";
        let mut docs: Vec<(Option<String>, Option<Date>, Amount)> = balances
            .bills
            .get(&party.ledger)
            .into_iter()
            .flatten()
            .map(|b| (Some(b.name.clone()), b.date, b.amount))
            .collect();
        if let Some(on_account) = balances.on_account.get(&party.ledger) {
            docs.push((None, None, *on_account));
        }
        for (name, date, amount) in docs {
            let kind = match (debtor, amount > 0) {
                (true, true) => OpeningKind::SalesInvoice,
                (true, false) => OpeningKind::Receipt,
                (false, false) => OpeningKind::PurchaseInvoice,
                (false, true) => OpeningKind::Payment,
            };
            plan.opening_docs.push(OpeningDoc {
                kind,
                party: party.name.clone(),
                name: name.filter(|_| {
                    matches!(
                        kind,
                        OpeningKind::SalesInvoice | OpeningKind::PurchaseInvoice
                    )
                }),
                date: date.unwrap_or(opening_date).min(opening_date),
                amount: amount.abs(),
            });
        }
    }
    // Receivables and payables come in through the opening documents, which post against
    // Temporary Opening; the journal takes it back so it ends at nil.
    if parties_total != 0 {
        *journal.entry(plan.temporary_account.clone()).or_default() += parties_total;
    }
    // At a cut-over within a year, the stock bought and sold since the year began is part
    // of this year's cost of goods.
    let total: Amount = journal.values().sum();
    if total != 0 {
        let change = if stock_ledgers.is_empty() {
            stock_value - balances.year_start_stock
        } else {
            0
        };
        let account = if change != 0 && change == total {
            plan.note(
                Level::Info,
                format!(
                    "This year's change in stock, {}, is posted to {}.",
                    money(change),
                    plan.stock_change_account
                ),
            );
            plan.stock_change_account.clone()
        } else {
            plan.note(
                Level::Warning,
                format!(
                    "The balances differ by {} (the other app's \"Difference in opening balances\", or stock valued differently); it is left in {}.",
                    money(total),
                    plan.temporary_account
                ),
            );
            plan.temporary_account.clone()
        };
        *journal.entry(account.clone()).or_default() -= total;
        if account == plan.stock_change_account {
            *plan.expected.entry(account).or_default() -= total;
        }
    }
    plan.journal = journal.into_iter().filter(|(_, a)| *a != 0).collect();

    // Stock.
    for (item, held) in &balances.stock {
        let Some(name) = item_of.get(item) else {
            plan.note(
                Level::Warning,
                format!("Stock item {item} isn't in the masters file, so its stock isn't brought."),
            );
            continue;
        };
        for row in held {
            let location = row
                .godown
                .as_ref()
                .and_then(|g| plan.locations.get(g))
                .cloned()
                .unwrap_or_else(|| plan.default_location.clone());
            plan.stock.push(OpeningStock {
                item: name.clone(),
                location,
                batch: plan.batches.of(item, row.batch.as_deref()),
                quantity: row.quantity,
                rate: if row.quantity > 0.0 {
                    row.value as f64 / 100.0 / row.quantity
                } else {
                    0.0
                },
                value: row.value,
            });
        }
    }

    // What the user should know.
    for group in &plan.groups {
        if group.review {
            plan.notes.push(Note {
                level: Level::Warning,
                text: format!(
                    "Group {} goes under {}; check it is where you want it.",
                    group.group, group.account
                ),
            });
        }
    }
    for (item, date) in &balances.negative_stock {
        plan.note(
            Level::Warning,
            format!(
                "Stock of {item} went below nil{}; its value may differ from the other app's.",
                date.map(|d| format!(" on {d}")).unwrap_or_default()
            ),
        );
    }
    for (voucher, difference) in &balances.unbalanced {
        plan.note(
            Level::Warning,
            format!(
                "Voucher {voucher} doesn't balance, by {}.",
                money(*difference)
            ),
        );
    }
    if !books.skipped_records.is_empty() {
        let kinds: Vec<String> = books
            .skipped_records
            .iter()
            .map(|(tag, n)| format!("{n} {}", tag.to_lowercase()))
            .collect();
        plan.note(Level::Info, format!("Not imported: {}.", kinds.join(", ")));
    }
    if options.history {
        let account_types: IndexMap<String, String> = accounts
            .iter()
            .map(|(name, a)| (name.clone(), a.account_type.clone()))
            .collect();
        let mut item_names = names(fyo, "Item");
        item_names.extend(plan.items.iter().map(|i| i.name.clone()));
        item_names.insert(OPENING_ITEM.to_owned());
        item_names.insert(history::VOUCHER_ITEM.to_owned());
        let temporary = plan.temporary_account.clone();
        let mut cx = history::Context {
            books,
            cutover: options.cutover,
            ledger_accounts: &plan.ledger_accounts,
            party_of: &party_of,
            item_of: &item_of,
            batches: &plan.batches,
            account_types: &account_types,
            temporary_account: &temporary,
            rules,
            item_names,
        };
        plan.history = history::plan(&mut cx);
        let h = std::mem::take(&mut plan.history);
        let settles_bills = h
            .entries
            .iter()
            .flat_map(|e| &e.docs)
            .any(|d| matches!(d, history::Document::Payment(p) if !p.against.is_empty()));
        if settles_bills {
            // Bills are often paid in parts.
            plan.settings.push((
                "AccountingSettings".into(),
                "enablePartialPayment".into(),
                DocValue::Bool(true),
            ));
            plan.note(
                Level::Info,
                "Partial payments are turned on, as bills are paid in parts.",
            );
        }
        if let Some(until) = h.until {
            let text = format!(
                "{} vouchers from {} to {until} come across as documents of their own.",
                h.entries.len(),
                options.cutover
            );
            plan.note(Level::Info, text);
        }
        if h.split() > 0 {
            let text = format!(
                "{} of them (credit and debit notes, journals with parties, and the like) become a journal entry, with each party's part on an invoice or payment of its own.",
                h.split()
            );
            plan.note(Level::Info, text);
        }
        let skipped: Vec<String> = h
            .skipped
            .iter()
            .map(|(voucher, why)| format!("Voucher {voucher} is left out: {why}."))
            .collect();
        for text in skipped {
            plan.note(Level::Warning, text);
        }
        plan.history = h;

        let cx = inventory::Context {
            books,
            cutover: options.cutover,
            item_of: &item_of,
            batches: &plan.batches,
            locations: &plan.locations,
            default_location: &plan.default_location,
            opening: &plan.stock,
        };
        let stock = inventory::plan(&cx);
        if !stock.moves.is_empty() {
            plan.note(
                Level::Info,
                format!(
                    "The vouchers move stock {} times; that comes across as stock movements, which don't post to the ledger.",
                    stock.moves.len()
                ),
            );
        }
        for (voucher, item, quantity) in &stock.short {
            plan.note(
                Level::Warning,
                format!(
                    "Voucher {voucher} takes {quantity} more of {item} than its location holds; Latte Books can't go below nil, so that much is left out."
                ),
            );
        }
        for item in &stock.unknown {
            plan.note(
                Level::Warning,
                format!(
                    "Stock item {item} isn't in the masters file, so its movements aren't brought."
                ),
            );
        }
        // Balances are checked once the last of the vouchers, stock ones included, is in.
        if let Some(last) = stock.moves.iter().map(|m| m.date).max() {
            plan.history.until = Some(plan.history.until.map_or(last, |u| u.max(last)));
        }
        plan.inventory = stock;
    } else if balances.after_cutover > 0 {
        plan.note(
            Level::Info,
            format!(
                "Vouchers dated on or after {} aren't brought as opening balances: {}.",
                options.cutover, balances.after_cutover
            ),
        );
    }
    if books.damaged {
        plan.note(
            Level::Warning,
            "A file was cut short or had tags out of order; export it again if numbers look wrong.",
        );
    }
    plan.balances = balances;
    plan
}

/// An amount for a message, as `-1,234.50`.
pub fn money(amount: Amount) -> String {
    let sign = if amount < 0 { "-" } else { "" };
    let amount = amount.abs();
    format!("{sign}{}.{:02}", amount / 100, amount % 100)
}

/// A party's address from its ledger: the first line, the middle lines, then the last
/// line as its city.
fn address(ledger: &super::books::Ledger, country: &str) -> Option<DocValueMap> {
    let lines = &ledger.address;
    if lines.is_empty() && ledger.state.is_none() {
        return None;
    }
    let mut values = DocValueMap::new();
    let (first, city, middle) = match lines.as_slice() {
        [] => (
            ledger.state.clone().unwrap_or_default(),
            ledger.state.clone().unwrap_or_default(),
            Vec::new(),
        ),
        [one] => (one.clone(), one.clone(), Vec::new()),
        [first, middle @ .., last] => (first.clone(), last.clone(), middle.to_vec()),
    };
    values.insert("addressLine1".into(), text(&first));
    if !middle.is_empty() {
        values.insert("addressLine2".into(), text(&middle.join(", ")));
    }
    values.insert("city".into(), text(&city));
    values.insert(
        "country".into(),
        text(ledger.country.as_deref().unwrap_or(country)),
    );
    if let Some(state) = &ledger.state {
        values.insert("state".into(), text(state));
    }
    if let Some(pincode) = &ledger.pincode {
        values.insert("postalCode".into(), text(pincode));
    }
    if let Some(email) = &ledger.email {
        values.insert("emailAddress".into(), text(email));
    }
    Some(values)
}
