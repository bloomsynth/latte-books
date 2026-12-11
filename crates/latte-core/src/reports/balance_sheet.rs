// Port of reports/BalanceSheet/BalanceSheet.ts @ v0.36.0.
//
// Books bugs Latte fixes:
// - Income less expenses not yet closed into an equity account shows as its own row,
//   with a total of liabilities, equity and that profit, so the report balances. Books
//   leaves it out, so the two sides differ by the profit.

use jiff::ZonedDateTime;

use crate::Error;
use crate::fyo::Fyo;
use crate::fyo::format::Formatter;
use crate::reports::account_report::{
    AccountListNode, AccountReport, AccountTreeNode, RangeValue, ValueMap, account_list,
    account_map, account_tree, root_nodes,
};
use crate::reports::{Column, Filter, FilterValue, Report, ReportRow};

#[derive(Debug, Clone)]
pub struct BalanceSheet {
    pub base: AccountReport,
}

impl Default for BalanceSheet {
    /// Each column is the balance at the end of its period.
    fn default() -> Self {
        Self {
            base: AccountReport {
                cumulative: true,
                ..AccountReport::default()
            },
        }
    }
}

impl BalanceSheet {
    /// `setReportData` for a given day: assets, liabilities and equity, each with its
    /// total, with a blank row between them.
    pub fn run_on(
        &mut self,
        fyo: &Fyo,
        formatter: &Formatter,
        today: jiff::civil::Date,
    ) -> Result<Vec<ReportRow>, Error> {
        self.base.set_default_filters(fyo, today);
        let base = &self.base;
        let accounts = account_map(fyo)?;
        let map = base.grouped_entries(fyo, base.query_filters(fyo))?;
        let values = base.balances_by_range(fyo, &accounts, &map)?;
        let tree = account_tree(fyo, &accounts, &values)?;

        let mut rows = Vec::new();
        let mut credit_totals = Vec::new();
        for (root_type, total_name) in [
            ("Asset", "Total Asset (Debit)"),
            ("Liability", "Total Liability (Credit)"),
            ("Equity", "Total Equity (Credit)"),
        ] {
            let roots = root_nodes(&tree, root_type);
            if roots.is_empty() {
                continue;
            }
            rows.extend(base.rows(fyo, formatter, &account_list(&roots)));
            let total = base.total_node(fyo, &roots, total_name)?;
            rows.push(base.row(fyo, formatter, &total));
            rows.push(base.empty_row(formatter));
            if root_type != "Asset" {
                credit_totals.push((1, total));
            }
        }

        // Income less expenses up to each period's end, which no entry has moved into
        // an equity account yet.
        let income = root_nodes(&tree, "Income");
        let expense = root_nodes(&tree, "Expense");
        if !income.is_empty() || !expense.is_empty() {
            let total = |roots: &[AccountTreeNode]| base.total_node(fyo, roots, "");
            let parts = [(1, total(&income)?), (-1, total(&expense)?)];
            let profit = node("Profit and Loss (not yet closed)", sum(fyo, &parts)?);
            rows.push(base.row(fyo, formatter, &profit));
            credit_totals.push((1, profit));
            let all = sum(fyo, &credit_totals)?;
            let all = node("Total Liability, Equity and Profit (Credit)", all);
            rows.push(base.row(fyo, formatter, &all));
        }
        if rows.last().is_some_and(|row| row.is_empty) {
            rows.pop();
        }
        Ok(rows)
    }
}

fn node(name: &str, value_map: ValueMap) -> AccountListNode {
    AccountListNode {
        name: name.to_owned(),
        is_group: false,
        value_map: Some(value_map),
        level: 0,
    }
}

/// Each period's balance of `nodes`, each added (1) or taken away (-1).
fn sum(fyo: &Fyo, nodes: &[(i8, AccountListNode)]) -> Result<ValueMap, Error> {
    let periods = nodes
        .iter()
        .filter_map(|(_, n)| n.value_map.as_ref().map(Vec::len))
        .max()
        .unwrap_or(0);
    let mut out = Vec::with_capacity(periods);
    for key in 0..periods {
        let mut balance = fyo.pesa().zero();
        for (sign, node) in nodes {
            let value = node
                .value_map
                .as_ref()
                .and_then(|v| v.get(key).cloned().flatten());
            if let Some(value) = value {
                balance = if *sign < 0 {
                    balance.sub(&value.balance)?
                } else {
                    balance.add(&value.balance)?
                };
            }
        }
        out.push(Some(RangeValue {
            balance,
            debit: fyo.pesa().zero(),
            credit: fyo.pesa().zero(),
        }));
    }
    Ok(out)
}

impl Report for BalanceSheet {
    fn title(&self) -> &'static str {
        "Balance Sheet"
    }

    fn report_name(&self) -> &'static str {
        "balance-sheet"
    }

    fn filters(&self, fyo: &Fyo) -> Vec<Filter> {
        self.base.filters(fyo)
    }

    fn get(&self, fieldname: &str) -> FilterValue {
        self.base.get(fieldname)
    }

    fn set(&mut self, fieldname: &str, value: FilterValue) {
        self.base.set(fieldname, value);
    }

    fn columns(&self, _fyo: &Fyo, formatter: &Formatter) -> Result<Vec<Column>, Error> {
        Ok(self.base.columns(formatter))
    }

    fn run(&mut self, fyo: &Fyo, formatter: &Formatter) -> Result<Vec<ReportRow>, Error> {
        self.run_on(fyo, formatter, ZonedDateTime::now().date())
    }
    fn empty_message(&self, _fyo: &Fyo, formatter: &Formatter) -> Option<String> {
        let (_, to) = self.base.period()?;
        Some(format!("No entries up to {}.", formatter.date(to)))
    }
}
