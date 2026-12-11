//! The books as another app exported them: groups, ledgers, stock and vouchers, read from
//! its XML records into plain values before anything is mapped onto Latte's documents.
//!
//! Amounts are in paise (hundredths), debit positive: the export writes debits as
//! negative numbers, so every amount read is turned round.

use indexmap::IndexMap;
use jiff::civil::Date;

use super::chart::{Nature, Predefined, predefined};
use super::xml::{self, Node};

/// Hundredths of the currency, debit positive.
pub type Amount = i64;

/// An amount as text: `12.50`, `-1,770.00`, or a foreign amount with its value in the
/// company's currency after `=`.
pub fn parse_amount(text: &str) -> Option<Amount> {
    let text = text.rsplit('=').next().unwrap_or(text);
    let number = parse_number(text)?;
    Some((number * 100.0).round() as Amount)
}

/// The first number in `text`, minding a sign anywhere before it (`-₹ 10`).
fn parse_number(text: &str) -> Option<f64> {
    let negative = text.trim_start().starts_with('-')
        || text
            .find(|c: char| c.is_ascii_digit())
            .is_some_and(|i| text[..i].contains('-'));
    let digits: String = text
        .chars()
        .skip_while(|c| !c.is_ascii_digit() && *c != '.')
        .take_while(|c| c.is_ascii_digit() || *c == '.' || *c == ',')
        .filter(|c| *c != ',')
        .collect();
    let value: f64 = digits.parse().ok()?;
    Some(if negative { -value } else { value })
}

/// A quantity as text, ` 10 Nos` or `2.500 kg`: its number and unit.
pub fn parse_quantity(text: &str) -> Option<(f64, String)> {
    let text = text.trim();
    let number = parse_number(text)?;
    let unit = text
        .trim_start_matches(|c: char| c == '-' || c.is_whitespace())
        .trim_start_matches(|c: char| c.is_ascii_digit() || c == '.' || c == ',')
        .split_whitespace()
        .next()
        .unwrap_or("")
        .to_owned();
    Some((number, unit))
}

/// A rate as text, `150.00/Nos`: per one of the unit.
pub fn parse_rate(text: &str) -> Option<f64> {
    let price = text.split('/').next()?;
    parse_number(price.rsplit('=').next().unwrap_or(price)).map(f64::abs)
}

/// A date as the export writes it, `20250401`.
pub fn parse_date(text: &str) -> Option<Date> {
    let digits: String = text.chars().filter(char::is_ascii_digit).collect();
    if digits.len() != 8 {
        return None;
    }
    let year = digits[..4].parse().ok()?;
    let month = digits[4..6].parse().ok()?;
    let day = digits[6..8].parse().ok()?;
    Date::new(year, month, day).ok()
}

/// A day as the export writes it, `20250401` or `1-Apr-2027`.
fn parse_day(text: &str) -> Option<Date> {
    if let Some(date) = parse_date(text) {
        return Some(date);
    }
    const MONTHS: [&str; 12] = [
        "jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec",
    ];
    let mut parts = text.trim().split(['-', ' ', '/']).filter(|p| !p.is_empty());
    let day: i8 = parts.next()?.parse().ok()?;
    let month = parts.next()?.to_lowercase();
    let month = MONTHS.iter().position(|m| month.starts_with(m))? as i8 + 1;
    let year: i16 = parts.next()?.parse().ok()?;
    let year = if year < 100 { 2000 + year } else { year };
    Date::new(year, month, day).ok()
}

/// A batch's name, with the godown's default batch as none.
fn batch_name(node: &Node) -> Option<String> {
    node.text_of("BATCHNAME")
        .map(str::trim)
        .filter(|n| !n.is_empty() && !n.eq_ignore_ascii_case("primary batch"))
        .map(str::to_owned)
}

/// A batch's dates, where its allocation gives them.
fn batch_dates(node: &Node) -> BatchDates {
    let expiry = node.child("EXPIRYPERIOD").and_then(|e| {
        e.attr("P")
            .and_then(parse_day)
            .or_else(|| parse_day(&e.text))
    });
    BatchDates {
        manufactured: node.text_of("MFDON").and_then(parse_day),
        expiry,
    }
}

/// A credit period as text, `30 Days`: in days.
fn parse_days(text: &str) -> Option<i32> {
    parse_number(text).map(|d| d.abs() as i32)
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Group {
    pub name: String,
    /// Its parent group; `None` for a group at the top.
    pub parent: Option<String>,
    /// The predefined group's own name, when the company renamed it.
    pub reserved: Option<String>,
    /// Whether its ledgers are income and expenses, as the export says.
    pub revenue: Option<bool>,
}

/// A bill a party owed or was owed when the books began.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct OpeningBill {
    pub name: String,
    pub date: Option<Date>,
    pub amount: Amount,
    pub credit_days: Option<i32>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Ledger {
    pub name: String,
    pub parent: String,
    /// The balance when the books began.
    pub opening: Amount,
    /// Whether its balance is kept bill by bill.
    pub bill_wise: bool,
    pub bills: Vec<OpeningBill>,
    pub mailing_name: Option<String>,
    pub address: Vec<String>,
    pub state: Option<String>,
    pub country: Option<String>,
    pub pincode: Option<String>,
    pub email: Option<String>,
    pub phone: Option<String>,
    /// The party's tax registration number (in India, its GSTIN).
    pub tax_id: Option<String>,
    /// The kind of tax registration, as the export names it.
    pub tax_registration: Option<String>,
    /// For a tax ledger, the tax it collects, as the export names it.
    pub tax_head: Option<String>,
    pub credit_days: Option<i32>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Unit {
    pub name: String,
    pub decimals: u32,
    /// For a compound unit: how many of `base` make one.
    pub compound: Option<(String, f64)>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct StockGroup {
    pub name: String,
    pub parent: Option<String>,
    pub hsn: Option<String>,
    pub tax_rate: Option<f64>,
}

/// When a batch was made and when it expires, as the export gives them.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct BatchDates {
    pub manufactured: Option<Date>,
    pub expiry: Option<Date>,
}

/// Stock of an item in a godown (and batch) when the books began.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct OpeningStock {
    pub godown: Option<String>,
    pub batch: Option<String>,
    pub dates: BatchDates,
    pub quantity: f64,
    /// Its value, positive.
    pub value: Amount,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct StockItem {
    pub name: String,
    pub parent: Option<String>,
    pub unit: Option<String>,
    /// Its code, if it has one.
    pub part_number: Option<String>,
    pub description: Option<String>,
    pub hsn: Option<String>,
    /// Its tax rate, in percent: the integrated rate, or the sum of the parts.
    pub tax_rate: Option<f64>,
    /// Its selling price, per unit.
    pub price: Option<f64>,
    pub opening_quantity: f64,
    /// Its opening value, positive.
    pub opening_value: Amount,
    pub opening: Vec<OpeningStock>,
}

/// How a voucher line settles a party's bill.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BillKind {
    /// A new bill (`New Ref`).
    New,
    /// Against an earlier bill (`Agst Ref`).
    Against,
    /// An advance, kept as a bill to settle later.
    Advance,
    /// Not against any bill.
    OnAccount,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BillRef {
    pub name: String,
    pub kind: BillKind,
    pub amount: Amount,
    pub credit_days: Option<i32>,
}

/// A voucher's line on a ledger.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct LedgerLine {
    pub ledger: String,
    pub amount: Amount,
    pub bills: Vec<BillRef>,
}

/// A voucher's line on a stock item.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct StockLine {
    pub item: String,
    /// Positive when stock comes in, negative when it goes out.
    pub quantity: f64,
    pub unit: Option<String>,
    pub rate: Option<f64>,
    /// Its value, positive.
    pub value: Amount,
    pub godown: Option<String>,
    pub batch: Option<String>,
    /// The ledger the line's value is posted to, in an invoice.
    pub ledger: Option<String>,
    /// Whether the line only bills stock that an earlier note already moved.
    pub tracked: bool,
    /// Discount, in percent.
    pub discount: Option<f64>,
    pub hsn: Option<String>,
    /// Its parts by godown and batch, when it is split over more than one.
    pub parts: Vec<Part>,
}

/// A stock line's part in one godown and batch.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Part {
    pub godown: Option<String>,
    pub batch: Option<String>,
    pub dates: BatchDates,
    /// Positive when stock comes in, negative when it goes out, as its line.
    pub quantity: f64,
    /// Its value, positive.
    pub value: Amount,
}

impl StockLine {
    /// The line by godown and batch: the line itself, when it isn't split.
    pub fn parts(&self) -> Vec<Part> {
        if self.parts.len() > 1 {
            return self.parts.clone();
        }
        vec![Part {
            godown: self.godown.clone(),
            batch: self.batch.clone(),
            dates: self.parts.first().map(|p| p.dates).unwrap_or_default(),
            quantity: self.quantity,
            value: self.value,
        }]
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Voucher {
    /// Its voucher type, as the company named it.
    pub kind: String,
    pub date: Option<Date>,
    pub number: Option<String>,
    pub reference: Option<String>,
    pub party: Option<String>,
    pub narration: Option<String>,
    pub cancelled: bool,
    /// An optional or memorandum voucher, which doesn't touch the books.
    pub optional: bool,
    /// Entered as an invoice, with item rows.
    pub invoice: bool,
    pub place_of_supply: Option<String>,
    pub ledgers: Vec<LedgerLine>,
    pub stock: Vec<StockLine>,
    /// A key the export gives every voucher.
    pub guid: Option<String>,
}

/// The base voucher types, which every type the company made descends from.
pub const BASE_TYPES: &[&str] = &[
    "Sales",
    "Purchase",
    "Receipt",
    "Payment",
    "Journal",
    "Contra",
    "Credit Note",
    "Debit Note",
    "Delivery Note",
    "Receipt Note",
    "Rejections In",
    "Rejections Out",
    "Stock Journal",
    "Physical Stock",
    "Sales Order",
    "Purchase Order",
    "Memorandum",
    "Reversing Journal",
    "Payroll",
    "Attendance",
    "Job Work In Order",
    "Job Work Out Order",
    "Material In",
    "Material Out",
];

/// Everything read from the export files.
#[derive(Debug, Clone, Default)]
pub struct SourceBooks {
    pub company: Option<String>,
    pub company_tax_id: Option<String>,
    pub company_state: Option<String>,
    /// When the books began, if the export says.
    pub books_from: Option<Date>,
    pub groups: IndexMap<String, Group>,
    pub ledgers: IndexMap<String, Ledger>,
    pub units: IndexMap<String, Unit>,
    pub stock_groups: IndexMap<String, StockGroup>,
    pub items: IndexMap<String, StockItem>,
    pub godowns: IndexMap<String, Option<String>>,
    /// Each voucher type the company made, with its parent type.
    pub voucher_types: IndexMap<String, String>,
    pub vouchers: Vec<Voucher>,
    /// Records of a kind not read, by tag, with how many.
    pub skipped_records: IndexMap<String, usize>,
    /// Whether a file was cut short or had tags out of order.
    pub damaged: bool,
}

impl SourceBooks {
    /// Reads one export file's records into the books (a masters file, a Day Book, or a
    /// file with both).
    pub fn read(&mut self, bytes: &[u8]) {
        let text = xml::decode(bytes);
        if self.company.is_none() {
            self.company = static_company(&text);
        }
        let problems = xml::read_records(&text, |node| self.add(node));
        self.damaged |= problems.unclosed > 0;
    }

    fn add(&mut self, node: Node) {
        match node.tag.as_str() {
            "GROUP" => {
                if let Some(name) = node.name() {
                    let parent = node
                        .text_of("PARENT")
                        .map(str::to_owned)
                        .filter(|p| !is_top(p));
                    let reserved = node
                        .attr("RESERVEDNAME")
                        .map(str::trim)
                        .filter(|r| !r.is_empty() && *r != name)
                        .map(str::to_owned);
                    let revenue = node
                        .text_of("ISREVENUE")
                        .map(|r| r.eq_ignore_ascii_case("yes"));
                    self.groups.insert(
                        name.clone(),
                        Group {
                            name,
                            parent,
                            reserved,
                            revenue,
                        },
                    );
                }
            }
            "LEDGER" => {
                if let Some(ledger) = ledger(&node) {
                    self.ledgers.insert(ledger.name.clone(), ledger);
                }
            }
            "UNIT" => {
                if let Some(name) = node.name() {
                    let decimals = node
                        .text_of("DECIMALPLACES")
                        .and_then(|d| d.parse().ok())
                        .unwrap_or(0);
                    let compound = (!node.yes("ISSIMPLEUNIT")
                        && node.text_of("BASEUNITS").is_some())
                    .then(|| {
                        let base = node.text_of("ADDITIONALUNITS").unwrap_or("").to_owned();
                        let factor = node
                            .text_of("CONVERSION")
                            .and_then(parse_number)
                            .unwrap_or(1.0);
                        (base, factor)
                    })
                    .filter(|(base, _)| !base.is_empty());
                    self.units.insert(
                        name.clone(),
                        Unit {
                            name,
                            decimals,
                            compound,
                        },
                    );
                }
            }
            "GODOWN" => {
                if let Some(name) = node.name() {
                    let parent = node
                        .text_of("PARENT")
                        .map(str::to_owned)
                        .filter(|p| !is_top(p));
                    self.godowns.insert(name, parent);
                }
            }
            "STOCKGROUP" => {
                if let Some(name) = node.name() {
                    let (hsn, tax_rate) = tax_details(&node);
                    let parent = node
                        .text_of("PARENT")
                        .map(str::to_owned)
                        .filter(|p| !is_top(p));
                    self.stock_groups.insert(
                        name.clone(),
                        StockGroup {
                            name,
                            parent,
                            hsn,
                            tax_rate,
                        },
                    );
                }
            }
            "STOCKITEM" => {
                if let Some(item) = stock_item(&node) {
                    self.items.insert(item.name.clone(), item);
                }
            }
            "VOUCHERTYPE" => {
                if let Some(name) = node.name() {
                    let parent = node
                        .text_of("PARENT")
                        .filter(|p| !is_top(p))
                        .unwrap_or(&name)
                        .to_owned();
                    self.voucher_types.insert(name, parent);
                }
            }
            "VOUCHER" => {
                if let Some(voucher) = voucher(&node) {
                    if self.company_tax_id.is_none() {
                        self.company_tax_id = node.text_of("CMPGSTIN").map(str::to_owned);
                    }
                    if self.company_state.is_none() {
                        self.company_state = node.text_of("CMPGSTSTATE").map(str::to_owned);
                    }
                    self.vouchers.push(voucher);
                }
            }
            "COMPANY" => {
                if self.company.is_none() {
                    self.company = node.name();
                }
                if self.books_from.is_none() {
                    self.books_from = node.text_of("BOOKSFROM").and_then(parse_date);
                }
                if self.company_tax_id.is_none() {
                    self.company_tax_id = node.text_of("GSTIN").map(str::to_owned);
                }
                if self.company_state.is_none() {
                    self.company_state = node.text_of("STATENAME").map(str::to_owned);
                }
            }
            tag => *self.skipped_records.entry(tag.to_owned()).or_default() += 1,
        }
    }

    /// The base type a voucher type descends from, if it is one of [`BASE_TYPES`].
    pub fn base_type(&self, kind: &str) -> Option<&'static str> {
        let mut name = kind;
        for _ in 0..16 {
            if let Some(base) = BASE_TYPES.iter().find(|b| b.eq_ignore_ascii_case(name)) {
                return Some(base);
            }
            match self.voucher_types.get(name) {
                Some(parent) if parent != name => name = parent,
                _ => break,
            }
        }
        None
    }

    /// The top group a group or ledger's group descends from.
    pub fn top_group<'a>(&'a self, group: &'a str) -> &'a str {
        let mut name = group;
        for _ in 0..64 {
            match self.groups.get(name).and_then(|g| g.parent.as_deref()) {
                Some(parent) => name = parent,
                None => break,
            }
        }
        name
    }

    /// The groups from a group up to the top, the group first.
    pub fn group_path<'a>(&'a self, group: &'a str) -> Vec<&'a str> {
        let mut path = vec![group];
        let mut name = group;
        for _ in 0..64 {
            match self.groups.get(name).and_then(|g| g.parent.as_deref()) {
                Some(parent) => {
                    path.push(parent);
                    name = parent;
                }
                None => break,
            }
        }
        path
    }

    /// The predefined group a group is, or is under, nearest first.
    pub fn predefined_of(&self, group: &str) -> Option<&'static Predefined> {
        self.group_path(group).into_iter().find_map(|g| {
            let reserved = self.groups.get(g).and_then(|g| g.reserved.as_deref());
            reserved.and_then(predefined).or_else(|| predefined(g))
        })
    }

    /// What a group's ledgers hold.
    pub fn nature(&self, group: &str) -> Nature {
        if let Some(p) = self.predefined_of(group) {
            return p.nature;
        }
        let top = self.top_group(group);
        match self.groups.get(top).and_then(|g| g.revenue) {
            Some(true) => Nature::Revenue,
            _ => Nature::Balance,
        }
    }

    /// What a ledger holds.
    pub fn ledger_nature(&self, ledger: &str) -> Nature {
        self.ledgers
            .get(ledger)
            .map_or(Nature::Balance, |l| self.nature(&l.parent))
    }

    /// The ledger that keeps past years' profit: the one ledger at the top of the tree.
    pub fn profit_ledger(&self) -> Option<&str> {
        self.ledgers
            .values()
            .find(|l| l.parent.is_empty())
            .map(|l| l.name.as_str())
    }
}

/// The top of the tree, which the export names `Primary`.
fn is_top(name: &str) -> bool {
    name.trim().eq_ignore_ascii_case("primary")
}

/// The company named in an export's static variables.
fn static_company(text: &str) -> Option<String> {
    let start = text.find("<SVCURRENTCOMPANY>")? + "<SVCURRENTCOMPANY>".len();
    let end = text[start..].find('<')? + start;
    let name = text[start..end].trim();
    (!name.is_empty()).then(|| name.replace("&amp;", "&"))
}

/// The latest entry of a dated list, such as a ledger's registrations over time.
fn latest<'a>(node: &'a Node, list: &'a str) -> Option<&'a Node> {
    node.all(list)
        .max_by_key(|n| n.text_of("APPLICABLEFROM").and_then(parse_date))
}

fn ledger(node: &Node) -> Option<Ledger> {
    let name = node.name()?;
    let parent = node
        .text_of("PARENT")
        .filter(|p| !is_top(p))
        .unwrap_or("")
        .to_owned();
    let opening = node
        .text_of("OPENINGBALANCE")
        .and_then(parse_amount)
        .map_or(0, |a| -a);
    let bills = node
        .all("BILLALLOCATIONS.LIST")
        .filter_map(|b| {
            let name = b.text_of("NAME")?.to_owned();
            let amount = b
                .text_of("OPENINGBALANCE")
                .or(b.text_of("AMOUNT"))
                .and_then(parse_amount)
                .map_or(0, |a| -a);
            Some(OpeningBill {
                name,
                date: b.text_of("BILLDATE").and_then(parse_date),
                amount,
                credit_days: b.text_of("BILLCREDITPERIOD").and_then(parse_days),
            })
        })
        .collect();
    // Newer exports keep the address and registration by the date they apply from.
    let mailing = latest(node, "LEDMAILINGDETAILS.LIST");
    let registration = latest(node, "LEDGSTREGDETAILS.LIST");
    let from_mailing = |tag: &str| mailing.and_then(|m| m.text_of(tag)).map(str::to_owned);
    let from_registration =
        |tag: &str| registration.and_then(|r| r.text_of(tag)).map(str::to_owned);
    let mut address = mailing
        .map(|m| m.list("ADDRESS.LIST", "ADDRESS"))
        .unwrap_or_default();
    if address.is_empty() {
        address = node.list("ADDRESS.LIST", "ADDRESS");
    }
    let tax_head = node
        .text_of("GSTDUTYHEAD")
        .or(node.text_of("TAXCLASSIFICATIONNAME"))
        .filter(|_| {
            node.text_of("TAXTYPE")
                .is_none_or(|t| t.eq_ignore_ascii_case("GST"))
        })
        .map(str::to_owned);
    Some(Ledger {
        name,
        parent,
        opening,
        bill_wise: node.yes("ISBILLWISEON"),
        bills,
        mailing_name: from_mailing("MAILINGNAME").or_else(|| {
            node.list("MAILINGNAME.LIST", "MAILINGNAME")
                .into_iter()
                .next()
        }),
        address,
        state: from_mailing("STATE")
            .or_else(|| node.text_of("LEDSTATENAME").map(str::to_owned))
            .or_else(|| node.text_of("STATENAME").map(str::to_owned)),
        country: from_mailing("COUNTRY")
            .or_else(|| node.text_of("COUNTRYNAME").map(str::to_owned))
            .or_else(|| node.text_of("COUNTRYOFRESIDENCE").map(str::to_owned)),
        pincode: from_mailing("PINCODE").or_else(|| node.text_of("PINCODE").map(str::to_owned)),
        email: node.text_of("EMAIL").map(str::to_owned),
        phone: node
            .text_of("LEDGERMOBILE")
            .or(node.text_of("LEDGERPHONE"))
            .map(str::to_owned),
        tax_id: from_registration("GSTIN")
            .or_else(|| node.text_of("PARTYGSTIN").map(str::to_owned)),
        tax_registration: from_registration("GSTREGISTRATIONTYPE")
            .or_else(|| node.text_of("GSTREGISTRATIONTYPE").map(str::to_owned)),
        tax_head,
        credit_days: node.text_of("BILLCREDITPERIOD").and_then(parse_days),
    })
}

/// An item's or a group's HSN code and tax rate, from the latest of its tax details.
fn tax_details(node: &Node) -> (Option<String>, Option<f64>) {
    let details = latest(node, "GSTDETAILS.LIST");
    let hsn = latest(node, "HSNDETAILS.LIST")
        .and_then(|h| h.text_of("HSNCODE"))
        .or_else(|| details.and_then(|d| d.text_of("HSNCODE")))
        .map(str::to_owned);
    let rates: Vec<(String, f64)> = details
        .into_iter()
        .flat_map(|d| d.all("STATEWISEDETAILS.LIST"))
        .flat_map(|s| s.all("RATEDETAILS.LIST"))
        .filter_map(|r| {
            let head = r.text_of("GSTRATEDUTYHEAD")?.to_owned();
            let rate = r.text_of("GSTRATE").and_then(parse_number)?;
            Some((head, rate))
        })
        .collect();
    let integrated = rates
        .iter()
        .find(|(head, _)| head.contains("Integrated"))
        .map(|(_, rate)| *rate);
    let parts: f64 = rates
        .iter()
        .filter(|(head, _)| head.contains("Central") || head.contains("State"))
        .map(|(_, rate)| rate)
        .sum();
    let rate = integrated.or((parts > 0.0).then_some(parts)).or_else(|| {
        // An item marked taxable at nil, or exempt, has no rate rows.
        details
            .and_then(|d| d.text_of("TAXABILITY"))
            .filter(|t| !t.eq_ignore_ascii_case("taxable"))
            .map(|_| 0.0)
    });
    (hsn, rate)
}

fn stock_item(node: &Node) -> Option<StockItem> {
    let name = node.name()?;
    let (hsn, tax_rate) = tax_details(node);
    let (opening_quantity, opening_unit) = node
        .text_of("OPENINGBALANCE")
        .and_then(parse_quantity)
        .unwrap_or((0.0, String::new()));
    let opening_value = node
        .text_of("OPENINGVALUE")
        .and_then(parse_amount)
        .map_or(0, |a| (-a).abs());
    let opening = node
        .all("BATCHALLOCATIONS.LIST")
        .filter_map(|b| {
            let (quantity, _) = b.text_of("OPENINGBALANCE").and_then(parse_quantity)?;
            Some(OpeningStock {
                godown: b.text_of("GODOWNNAME").map(str::to_owned),
                batch: batch_name(b),
                dates: batch_dates(b),
                quantity,
                value: b
                    .text_of("OPENINGVALUE")
                    .and_then(parse_amount)
                    .map_or(0, |a| a.abs()),
            })
        })
        .filter(|o| o.quantity != 0.0 || o.value != 0)
        .collect();
    let price = node
        .all("FULLPRICELIST.LIST")
        .chain(node.all("STANDARDPRICELIST.LIST"))
        .flat_map(|p| std::iter::once(p).chain(p.all("PRICELEVELLIST.LIST")))
        .find_map(|p| p.text_of("RATE").and_then(parse_rate));
    let unit = node
        .text_of("BASEUNITS")
        .map(str::to_owned)
        .or_else(|| (!opening_unit.is_empty()).then_some(opening_unit));
    Some(StockItem {
        name,
        parent: node
            .text_of("PARENT")
            .filter(|p| !is_top(p))
            .map(str::to_owned),
        unit,
        // The item's alias, which is where item codes are usually kept.
        part_number: node.list("NAME.LIST", "NAME").into_iter().nth(1),
        description: node.text_of("DESCRIPTION").map(str::to_owned),
        hsn,
        tax_rate,
        price,
        opening_quantity,
        opening_value,
        opening,
    })
}

fn bill_refs(node: &Node) -> Vec<BillRef> {
    node.all("BILLALLOCATIONS.LIST")
        .filter_map(|b| {
            let kind = match b.text_of("BILLTYPE")? {
                "New Ref" => BillKind::New,
                "Agst Ref" => BillKind::Against,
                "Advance" => BillKind::Advance,
                "On Account" => BillKind::OnAccount,
                _ => return None,
            };
            Some(BillRef {
                name: b.text_of("NAME").unwrap_or("").to_owned(),
                kind,
                amount: b.text_of("AMOUNT").and_then(parse_amount).map_or(0, |a| -a),
                credit_days: b.text_of("BILLCREDITPERIOD").and_then(parse_days),
            })
        })
        .collect()
}

fn ledger_line(node: &Node) -> Option<LedgerLine> {
    Some(LedgerLine {
        ledger: node.text_of("LEDGERNAME")?.to_owned(),
        amount: node
            .text_of("AMOUNT")
            .and_then(parse_amount)
            .map_or(0, |a| -a),
        bills: bill_refs(node),
    })
}

/// A stock line, with the line its value is posted on if it has one.
fn stock_line(node: &Node) -> Option<(StockLine, Option<LedgerLine>)> {
    let item = node.text_of("STOCKITEMNAME")?.to_owned();
    let amount = node.text_of("AMOUNT").and_then(parse_amount).unwrap_or(0);
    let (quantity, unit) = node
        .text_of("ACTUALQTY")
        .or(node.text_of("BILLEDQTY"))
        .and_then(parse_quantity)
        .unwrap_or((0.0, String::new()));
    // Stock comes in on a debit, which the export writes as a negative amount; with no
    // amount, the line says which way it goes.
    let inward = if amount != 0 {
        amount < 0
    } else {
        node.yes("ISDEEMEDPOSITIVE")
    };
    let batches: Vec<&Node> = node.all("BATCHALLOCATIONS.LIST").collect();
    let first = batches.first();
    let tracked = batches.iter().any(|b| {
        b.text_of("TRACKINGNUMBER")
            .is_some_and(|t| !t.eq_ignore_ascii_case("not applicable"))
    });
    let posted = node.all("ACCOUNTINGALLOCATIONS.LIST").find_map(ledger_line);
    let mut line = StockLine {
        item,
        quantity: if inward {
            quantity.abs()
        } else {
            -quantity.abs()
        },
        unit: (!unit.is_empty()).then_some(unit),
        rate: node.text_of("RATE").and_then(parse_rate),
        value: amount.abs(),
        godown: first
            .and_then(|b| b.text_of("GODOWNNAME"))
            .map(str::to_owned),
        batch: first.and_then(|b| batch_name(b)),
        ledger: posted.as_ref().map(|p| p.ledger.clone()),
        tracked,
        discount: node.text_of("DISCOUNT").and_then(parse_number),
        hsn: node.text_of("GSTHSNNAME").map(str::to_owned),
        parts: Vec::new(),
    };
    let sign = if inward { 1.0 } else { -1.0 };
    let parts: Vec<Part> = batches
        .iter()
        .map(|b| Part {
            godown: b.text_of("GODOWNNAME").map(str::to_owned),
            batch: batch_name(b),
            dates: batch_dates(b),
            quantity: sign
                * b.text_of("ACTUALQTY")
                    .or(b.text_of("BILLEDQTY"))
                    .and_then(parse_quantity)
                    .map_or(0.0, |(q, _)| q.abs()),
            value: b
                .text_of("AMOUNT")
                .and_then(parse_amount)
                .map_or(0, |a| a.abs()),
        })
        .collect();
    // The parts are kept only when they add up to the line.
    let total: f64 = parts.iter().map(|p| p.quantity).sum();
    if (total - line.quantity).abs() < 0.0005 {
        line.parts = parts;
    }
    Some((line, posted))
}

fn voucher(node: &Node) -> Option<Voucher> {
    let kind = node
        .attr("VCHTYPE")
        .map(str::to_owned)
        .or_else(|| node.text_of("VOUCHERTYPENAME").map(str::to_owned))?;
    // Ledger lines are written as ALLLEDGERENTRIES.LIST, or as LEDGERENTRIES.LIST in an
    // invoice; some exports write both, so one set is read.
    let ledger_tag = if node.child("ALLLEDGERENTRIES.LIST").is_some() {
        "ALLLEDGERENTRIES.LIST"
    } else {
        "LEDGERENTRIES.LIST"
    };
    let stock_tag = if node.child("ALLINVENTORYENTRIES.LIST").is_some() {
        "ALLINVENTORYENTRIES.LIST"
    } else {
        "INVENTORYENTRIES.LIST"
    };
    let mut ledgers = Vec::new();
    let mut stock = Vec::new();
    for entry in node.all(ledger_tag) {
        if let Some(line) = ledger_line(entry) {
            ledgers.push(line);
        }
        // A voucher entered as a voucher keeps its stock inside the ledger line.
        for allocation in entry.all("INVENTORYALLOCATIONS.LIST") {
            if let Some((mut line, _)) = stock_line(allocation) {
                line.ledger = entry.text_of("LEDGERNAME").map(str::to_owned);
                stock.push(line);
            }
        }
    }
    for entry in node.all(stock_tag) {
        if let Some((line, posted)) = stock_line(entry) {
            stock.push(line);
            ledgers.extend(posted);
        }
    }
    // Stock journals keep what comes in and goes out in their own lists.
    for tag in ["INVENTORYENTRIESIN.LIST", "INVENTORYENTRIESOUT.LIST"] {
        for entry in node.all(tag) {
            if let Some((mut line, _)) = stock_line(entry) {
                let inward = tag.contains("IN.LIST");
                line.quantity = if inward {
                    line.quantity.abs()
                } else {
                    -line.quantity.abs()
                };
                stock.push(line);
            }
        }
    }
    let flag = |tag: &str| node.yes(tag);
    Some(Voucher {
        kind,
        date: node.text_of("DATE").and_then(parse_date),
        number: node.text_of("VOUCHERNUMBER").map(str::to_owned),
        reference: node.text_of("REFERENCE").map(str::to_owned),
        party: node
            .text_of("PARTYLEDGERNAME")
            .or(node.text_of("PARTYNAME"))
            .map(str::to_owned),
        narration: node.text_of("NARRATION").map(str::to_owned),
        cancelled: flag("ISCANCELLED") || flag("ISDELETED"),
        optional: flag("ISOPTIONAL") || flag("ISVOID"),
        invoice: flag("ISINVOICE"),
        place_of_supply: node
            .text_of("PLACEOFSUPPLY")
            .or(node.text_of("STATENAME"))
            .map(str::to_owned),
        ledgers,
        stock,
        guid: node.text_of("GUID").map(str::to_owned),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn days_read_in_either_form() {
        let day = Date::new(2027, 4, 5).ok();
        assert_eq!(parse_day("20270405"), day);
        assert_eq!(parse_day("5-Apr-2027"), day);
        assert_eq!(parse_day("5-Apr-27"), day);
        assert_eq!(parse_day("6 Months"), None);
    }

    #[test]
    fn amounts_turn_debits_positive_and_read_foreign_values() {
        assert_eq!(parse_amount("-1770.00"), Some(-177000));
        assert_eq!(parse_amount("1,23,456.5"), Some(12345650));
        assert_eq!(
            parse_amount("-$100.00 @ ₹ 83.00/$ = -₹ 8300.00"),
            Some(-830000)
        );
        assert_eq!(parse_quantity(" 10 Nos"), Some((10.0, "Nos".into())));
        assert_eq!(parse_quantity("2.500 kg"), Some((2.5, "kg".into())));
        assert_eq!(parse_rate("150.00/Nos"), Some(150.0));
        assert_eq!(parse_date("20250401"), Date::new(2025, 4, 1).ok());
        assert_eq!(parse_date("2025"), None);
    }
}
