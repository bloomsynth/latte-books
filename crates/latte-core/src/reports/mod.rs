// Port of reports/ @ v0.36.0: Report.ts, types.ts and the CSV export of
// commonExporter.ts, with the accounting reports.
//
// Deviations:
// - Books sums report amounts as floats. Latte sums them as money, so a long ledger
//   can't drift by a fraction of a paisa. What is shown is the same.
// - A report is run with `run`, which returns its rows; it doesn't watch the ledger
//   for changes as Books' reports do (`shouldRefresh`). The app runs it again.
// - The JSON export names the software "Latte Books" and its version.
//
// Books bug Latte fixes: exporting to CSV with a display precision of 0 cuts the last
// digit off every amount ("123" becomes "12").

pub mod account_report;
pub mod balance_sheet;
pub mod general_ledger;
pub mod ledger_report;
pub mod profit_and_loss;
pub mod stock;
pub mod stock_balance;
pub mod stock_ledger;
pub mod trial_balance;

use jiff::Timestamp;
use jiff::civil::Date;
use latte_db::pesa::Money;

use crate::Error;
use crate::fyo::Fyo;
use crate::fyo::format::Formatter;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Align {
    #[default]
    Left,
    Right,
    Center,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CellColor {
    Red,
    Green,
}

/// A cell's `rawValue`: the value before it was formatted.
#[derive(Debug, Clone, PartialEq, Default)]
pub enum RawValue {
    #[default]
    Empty,
    Text(String),
    Money(Money),
    Number(f64),
    Date(Timestamp),
    Bool(bool),
}

/// `ReportCell`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ReportCell {
    pub value: String,
    pub raw_value: RawValue,
    pub bold: bool,
    pub italics: bool,
    pub align: Align,
    pub width: f64,
    pub indent: usize,
    pub color: Option<CellColor>,
}

/// `ReportRow`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ReportRow {
    pub cells: Vec<ReportCell>,
    pub level: Option<usize>,
    pub is_group: bool,
    pub is_empty: bool,
}

/// `ColumnField`.
#[derive(Debug, Clone, PartialEq)]
pub struct Column {
    pub label: String,
    pub fieldname: String,
    pub align: Align,
    pub width: f64,
}

impl Column {
    pub fn new(label: impl Into<String>, fieldname: &str, align: Align, width: f64) -> Self {
        Self {
            label: label.into(),
            fieldname: fieldname.to_owned(),
            align,
            width,
        }
    }
}

/// What a filter is, for the report's filter bar.
#[derive(Debug, Clone, PartialEq)]
pub enum FilterKind {
    /// Options as `(label, value)`.
    Select(Vec<(String, String)>),
    /// A link to a document of this schema.
    Link(String),
    /// A link to a document of the schema named by the filter `references`.
    DynamicLink {
        references: String,
    },
    Date,
    Int {
        min: i64,
    },
    Check,
}

/// A report filter, as Books gives it in `getFilters`.
#[derive(Debug, Clone, PartialEq)]
pub struct Filter {
    pub fieldname: String,
    pub label: String,
    pub kind: FilterKind,
    pub required: bool,
}

impl Filter {
    pub fn new(fieldname: &str, label: &str, kind: FilterKind) -> Self {
        Self {
            fieldname: fieldname.to_owned(),
            label: label.to_owned(),
            kind,
            required: false,
        }
    }

    pub fn required(mut self) -> Self {
        self.required = true;
        self
    }
}

/// A filter's value.
#[derive(Debug, Clone, PartialEq)]
pub enum FilterValue {
    Null,
    Text(String),
    Date(Date),
    Int(i64),
    Bool(bool),
}

impl FilterValue {
    pub fn text(value: Option<&str>) -> Self {
        value.map_or(Self::Null, |value| Self::Text(value.to_owned()))
    }

    pub fn date(value: Option<Date>) -> Self {
        value.map_or(Self::Null, Self::Date)
    }
}

/// `Report`: a report with its filters, columns and rows.
pub trait Report {
    /// `title`, as shown.
    fn title(&self) -> &'static str;
    /// `reportName`, used in its route and the export's file name.
    fn report_name(&self) -> &'static str;
    /// `usePagination`: whether its rows come a page at a time, as the ledgers' do.
    fn paginated(&self) -> bool {
        false
    }
    /// `getFilters`.
    fn filters(&self, fyo: &Fyo) -> Vec<Filter>;
    /// A filter's value (`report[fieldname]`).
    fn get(&self, fieldname: &str) -> FilterValue;
    /// `set`: sets a filter. A value of the wrong kind is ignored.
    fn set(&mut self, fieldname: &str, value: FilterValue);
    /// `getColumns`.
    fn columns(&self, fyo: &Fyo, formatter: &Formatter) -> Result<Vec<Column>, Error>;
    /// `setReportData`: the report's rows for its filters.
    fn run(&mut self, fyo: &Fyo, formatter: &Formatter) -> Result<Vec<ReportRow>, Error>;
    /// Whether the report can be exported now, with the reason it can't.
    fn can_export(&self, _fyo: &Fyo) -> Result<(), Error> {
        Ok(())
    }
    /// Whether the report has a JSON export.
    fn has_json_export(&self) -> bool {
        false
    }
    /// The report's JSON export of its last run, for a report that has one.
    fn export_json(&self, _fyo: &Fyo) -> Option<Result<String, Error>> {
        None
    }
    /// Latte's own: a line shown under the filters, such as when a GSTR-1 is due.
    fn note(&self, _fyo: &Fyo, _formatter: &Formatter) -> Option<String> {
        None
    }
    /// Latte's own: what an empty run means, such as which days it covered, shown in
    /// place of "No Values to be Displayed".
    fn empty_message(&self, _fyo: &Fyo, _formatter: &Formatter) -> Option<String> {
        None
    }
    /// Latte's own: the name the exports are saved as, without its extension, for a
    /// report that names them; else they are named by `reportName`.
    fn file_name(&self, _fyo: &Fyo) -> Option<String> {
        None
    }
}

/// The default dates of the General Ledger, Stock Ledger and Stock Balance: the twelve
/// calendar months to today, from the first of the month eleven months back. Books goes
/// from a year ago to tomorrow, which takes in a day too many at each end.
pub fn last_twelve_months(today: Date) -> (Date, Date) {
    use jiff::ToSpan;
    let from = today
        .first_of_month()
        .checked_sub(11.months())
        .unwrap_or(today);
    (from, today)
}

/// `getCsvData`: the columns' labels, then a line per row, as RFC 4180 CSV with CRLF line
/// ends. Amounts are written to the display precision, dropping zero decimals.
pub fn csv(columns: &[Column], rows: &[ReportRow], display_precision: usize) -> String {
    let mut matrix: Vec<Vec<String>> = vec![columns.iter().map(|c| c.label.clone()).collect()];
    for row in rows {
        if row.is_empty {
            matrix.push(vec![String::new(); row.cells.len()]);
            continue;
        }
        matrix.push(
            row.cells
                .iter()
                .map(|cell| csv_value(cell, display_precision))
                .collect(),
        );
    }

    matrix
        .iter()
        .map(|row| {
            row.iter()
                .map(|item| csv_item(item))
                .collect::<Vec<_>>()
                .join(",")
        })
        .collect::<Vec<_>>()
        .join("\r\n")
}

/// `getJsonData`: the report's columns, rows, filters and when it was exported, as JSON.
/// Each row maps a column's label to its value, as the CSV export writes it.
pub fn json(
    report: &dyn Report,
    fyo: &Fyo,
    columns: &[Column],
    rows: &[ReportRow],
    display_precision: usize,
) -> String {
    use serde_json::{Map, Value, json};
    let json_columns: Vec<Value> = columns
        .iter()
        .map(|c| json!({ "fieldname": c.fieldname, "label": c.label }))
        .collect();
    let mut json_rows = Vec::new();
    for row in rows.iter().filter(|r| !r.is_empty) {
        let mut object = Map::new();
        for (cell, column) in row.cells.iter().zip(columns) {
            let value = match &cell.raw_value {
                // `undefined`, which `JSON.stringify` leaves out.
                RawValue::Empty => continue,
                RawValue::Bool(b) => Value::Bool(*b),
                _ => Value::String(csv_value(cell, display_precision)),
            };
            object.insert(column.label.clone(), value);
        }
        json_rows.push(Value::Object(object));
    }
    let mut filters = Map::new();
    for filter in report.filters(fyo) {
        let value = match report.get(&filter.fieldname) {
            FilterValue::Null => continue,
            FilterValue::Text(text) => text,
            FilterValue::Date(date) => date.to_string(),
            FilterValue::Int(n) => n.to_string(),
            FilterValue::Bool(b) => b.to_string(),
        };
        filters.insert(filter.fieldname, Value::String(value));
    }
    json!({
        "columns": json_columns,
        "rows": json_rows,
        "filters": filters,
        "timestamp": latte_db::to_iso_string(Timestamp::now()),
        "reportName": report.report_name(),
        "softwareName": "Latte Books",
        "softwareVersion": env!("CARGO_PKG_VERSION"),
    })
    .to_string()
}

/// `getValueFromCell`.
fn csv_value(cell: &ReportCell, display_precision: usize) -> String {
    match &cell.raw_value {
        RawValue::Date(timestamp) => latte_db::to_iso_string(*timestamp),
        RawValue::Money(money) => {
            let value = money.round(Some(display_precision as i64));
            let zeros = "0".repeat(display_precision);
            match value.split_once('.') {
                Some((whole, fraction)) if display_precision > 0 && fraction == zeros => {
                    whole.to_owned()
                }
                _ => value,
            }
        }
        RawValue::Number(number) => crate::fyo::model::helpers::js_number_string(*number),
        RawValue::Text(text) => text.clone(),
        RawValue::Bool(value) => value.to_string(),
        RawValue::Empty => String::new(),
    }
}

/// `formatStringToCSV`.
pub(crate) fn csv_item(item: &str) -> String {
    let mut item = item;
    let mut should_quote = false;
    if item.len() >= 2 && item.starts_with('"') && item.ends_with('"') {
        should_quote = true;
        item = &item[1..item.len() - 1];
    }
    let mut item = item.to_owned();
    if item.contains('"') {
        should_quote = true;
        item = item.replace('"', "\"\"");
    }
    if item.contains(',') || item.chars().any(char::is_whitespace) {
        should_quote = true;
    }
    if should_quote {
        format!("\"{item}\"")
    } else {
        item
    }
}

/// The working period (Alt+F2): the first and last day that every report opened
/// afterwards starts with, where it has From Date and To Date filters.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WorkingPeriod {
    pub from: Date,
    pub to: Date,
}

/// Sets the working period's dates on a report's date filters, except those in `keep`,
/// which the report was opened with. A report based on the fiscal year, and one with no
/// date filters, is left as it is.
pub fn apply_working_period(
    report: &mut dyn Report,
    fyo: &Fyo,
    period: WorkingPeriod,
    keep: &[&str],
) {
    for filter in report.filters(fyo) {
        if !matches!(filter.kind, FilterKind::Date) || keep.contains(&filter.fieldname.as_str()) {
            continue;
        }
        let date = match filter.fieldname.as_str() {
            "fromDate" => period.from,
            "toDate" => period.to,
            _ => continue,
        };
        report.set(&filter.fieldname, FilterValue::Date(date));
    }
}

/// A report by its `reportName`, with its default filters.
pub fn get_report(report_name: &str) -> Option<Box<dyn Report>> {
    Some(match report_name {
        "general-ledger" => Box::new(general_ledger::GeneralLedger::default()),
        "profit-and-loss" => Box::new(profit_and_loss::ProfitAndLoss::default()),
        "balance-sheet" => Box::new(balance_sheet::BalanceSheet::default()),
        "trial-balance" => Box::new(trial_balance::TrialBalance::default()),
        "stock-ledger" => Box::new(stock_ledger::StockLedger::default()),
        "stock-balance" => Box::new(stock_balance::StockBalance::default()),
        _ => return None,
    })
}

/// A report by its `reportName`: core's, or one of the company's country's, whether or not
/// the company has it ([`unavailable`] says).
pub fn find_report(fyo: &Fyo, report_name: &str) -> Option<Box<dyn Report>> {
    get_report(report_name).or_else(|| {
        let reports = fyo.region().reports()?;
        let report = reports.reports.iter().find(|r| r.name == report_name)?;
        Some((report.make)())
    })
}

/// The reports the company has, as `(reportName, title)`: core's in Books' order, then its
/// country's when it has them.
pub fn report_list(fyo: &Fyo) -> Vec<(&'static str, &'static str)> {
    let mut list = REPORTS.to_vec();
    if let Some(reports) = fyo.region().reports()
        && (reports.shown)(fyo)
    {
        list.extend(reports.reports.iter().map(|r| (r.name, r.title)));
    }
    list
}

/// Why the company can't run a report of its country's, such as a GST return without a
/// GSTIN; `None` when it can, or the report isn't its country's.
pub fn unavailable(fyo: &Fyo, report_name: &str) -> Option<String> {
    let reports = fyo.region().reports()?;
    let is_regional = reports.reports.iter().any(|r| r.name == report_name);
    (is_regional && !(reports.shown)(fyo))
        .then(|| format!("{report_name} {}", reports.hidden_reason))
}

/// The reports Latte has, as `(reportName, title)`, in Books' order.
pub const REPORTS: [(&str, &str); 6] = [
    ("general-ledger", "General Ledger"),
    ("profit-and-loss", "Profit And Loss"),
    ("balance-sheet", "Balance Sheet"),
    ("trial-balance", "Trial Balance"),
    ("stock-ledger", "Stock Ledger"),
    ("stock-balance", "Stock Balance"),
];
