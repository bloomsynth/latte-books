use jiff::civil::{Date, date};
use latte_db::{DocValue, DocValueMap};

use crate::Fyo;
use crate::fyo::format::Formatter;
use crate::models::invoice_tests::invoice;
use crate::models::payment_tests::payments;
use crate::reports::balance_sheet::BalanceSheet;
use crate::reports::general_ledger::GeneralLedger;
use crate::reports::profit_and_loss::ProfitAndLoss;
use crate::reports::trial_balance::TrialBalance;
use crate::reports::{
    FilterValue, Report, ReportRow, WorkingPeriod, apply_working_period, csv, get_report,
};
use crate::tests::{map, row, text};

/// The payment test company with a sales invoice for 3 Widgets (₹354 with GST) on
/// 2025-04-10 and a journal entry paying ₹50 of discounts in cash on 2025-04-01.
fn ledger() -> Fyo {
    let mut fyo = rupees(payments());
    let mut doc = invoice(
        &mut fyo,
        "SalesInvoice",
        "Acme",
        map([("date", april_10())]),
        &[(3.0, DocValueMap::new())],
    );
    doc.sync(&mut fyo).unwrap();
    doc.submit(&mut fyo).unwrap();

    let mut entry = fyo
        .get_new_doc(
            "JournalEntry",
            map([
                ("entryType", text("Journal Entry")),
                ("date", text("2025-04-01")),
                (
                    "accounts",
                    DocValue::Table(vec![row("Discounts", 50.0, 0.0), row("Cash", 0.0, 50.0)]),
                ),
            ]),
        )
        .unwrap();
    entry.sync(&mut fyo).unwrap();
    entry.submit(&mut fyo).unwrap();
    fyo
}

/// Gives the rupee its symbol, as a new company's currencies have.
fn rupees(mut fyo: Fyo) -> Fyo {
    let inr = map([("name", text("INR")), ("symbol", text("₹"))]);
    fyo.db.update("Currency", &inr).unwrap();
    fyo
}

/// Each row's cell values, blank rows as empty lists.
fn values(rows: &[ReportRow]) -> Vec<Vec<String>> {
    rows.iter()
        .map(|row| {
            if row.is_empty {
                Vec::new()
            } else {
                row.cells.iter().map(|cell| cell.value.clone()).collect()
            }
        })
        .collect()
}

fn line(values: &[&str]) -> Vec<String> {
    values.iter().map(|v| (*v).to_owned()).collect()
}

/// 2025-04-10 as a date field holds it.
fn april_10() -> DocValue {
    DocValue::Date("2025-04-10T00:00:00Z".parse().unwrap())
}

const APRIL_10: Date = date(2025, 4, 10);

#[test]
fn the_general_ledger_lists_entries_by_voucher_with_a_closing_row() {
    let fyo = ledger();
    let formatter = Formatter::new(&fyo).unwrap();
    let mut report = GeneralLedger::default();
    report.set("fromDate", FilterValue::Date(date(2025, 4, 1)));
    // The To Date's own entries are included.
    report.set("toDate", FilterValue::Date(APRIL_10));
    report.set("ascending", FilterValue::Bool(true));

    let rows = report.run(&fyo, &formatter).unwrap();
    let rows = values(&rows);
    assert_eq!(rows.len(), 8);
    assert_eq!(
        rows[0],
        line(&[
            "1",
            "Discounts",
            "Apr 1, 2025",
            "₹ 50.00",
            "₹ 0.00",
            "₹ 50.00",
            "",
            "JV-1001",
            "Journal Entry"
        ])
    );
    assert_eq!(
        rows[2],
        line(&[
            "3",
            "Debtors",
            "Apr 10, 2025",
            "₹ 354.00",
            "₹ 0.00",
            "₹ 354.00",
            "Acme",
            "SINV-1001",
            "Sales Invoice"
        ])
    );
    assert_eq!(rows[3][5], "₹ 54.00");
    assert!(rows[6].is_empty());
    assert_eq!(
        rows[7],
        line(&[
            "",
            "Closing",
            "",
            "₹ 404.00",
            "₹ 404.00",
            "₹ 0.00",
            "",
            "",
            ""
        ])
    );
}

#[test]
fn the_general_ledger_totals_each_group() {
    let fyo = ledger();
    let formatter = Formatter::new(&fyo).unwrap();
    let mut report = GeneralLedger::default();
    report.set("fromDate", FilterValue::Date(date(2025, 4, 1)));
    report.set("toDate", FilterValue::Date(APRIL_10));
    report.set("groupBy", FilterValue::Text("account".to_owned()));
    report.set("account", FilterValue::Text("Cash".to_owned()));

    let rows = values(&report.run(&fyo, &formatter).unwrap());
    assert_eq!(rows.len(), 4);
    assert_eq!(rows[1][1], "Total");
    assert_eq!(rows[1][4], "₹ 50.00");
    assert!(rows[2].is_empty());
    assert_eq!(rows[3][5], "₹ -50.00");
}

#[test]
fn profit_and_loss_shows_income_expenses_and_the_profit() {
    let fyo = ledger();
    let formatter = Formatter::new(&fyo).unwrap();
    let mut report = ProfitAndLoss::default();
    report.set("toDate", FilterValue::Date(date(2025, 4, 30)));
    report.set("count", FilterValue::Int(2));

    let rows = values(&report.run_on(&fyo, &formatter, APRIL_10).unwrap());
    let labels: Vec<_> = report
        .columns(&fyo, &formatter)
        .unwrap()
        .iter()
        .map(|c| c.label.clone())
        .collect();
    assert_eq!(labels, ["Account", "Apr 2025", "Mar 2025"]);
    assert_eq!(
        rows,
        vec![
            line(&["Sales", "₹ 300.00", "₹ 0.00"]),
            line(&["Total Income (Credit)", "₹ 300.00", "₹ 0.00"]),
            vec![],
            line(&["Discounts", "₹ 50.00", "₹ 0.00"]),
            line(&["Total Expense (Debit)", "₹ 50.00", "₹ 0.00"]),
            vec![],
            line(&["Total Profit", "₹ 250.00", "₹ 0.00"]),
        ]
    );
}

/// The column labels of a report after it has run.
fn labels(report: &dyn Report, fyo: &Fyo, formatter: &Formatter) -> Vec<String> {
    report
        .columns(fyo, formatter)
        .unwrap()
        .into_iter()
        .map(|c| c.label)
        .collect()
}

#[test]
fn profit_and_loss_months_start_on_the_first() {
    let fyo = ledger();
    let formatter = Formatter::new(&fyo).unwrap();
    let mut report = ProfitAndLoss::default();
    // The month to April 12 starts on April 1, so it has the discounts of April 1.
    report.set("toDate", FilterValue::Date(date(2025, 4, 12)));
    report.set("count", FilterValue::Int(1));

    let rows = values(&report.run_on(&fyo, &formatter, APRIL_10).unwrap());
    assert!(rows.contains(&line(&["Sales", "₹ 300.00"])));
    assert!(rows.contains(&line(&["Discounts", "₹ 50.00"])));
    assert_eq!(
        labels(&report, &fyo, &formatter),
        ["Account", "Apr 2025 (to Apr 12)"]
    );

    // A To Date before the sale leaves it out.
    report.set("toDate", FilterValue::Date(date(2025, 4, 9)));
    let rows = values(&report.run_on(&fyo, &formatter, APRIL_10).unwrap());
    assert!(!rows.iter().any(|r| r.first().is_some_and(|v| v == "Sales")));
}

#[test]
fn until_date_periods_are_whole_months_quarters_and_years() {
    let mut fyo = ledger();
    let local = |d: Date| {
        DocValue::Date(
            d.to_zoned_datetime(jiff::tz::TimeZone::system())
                .unwrap()
                .timestamp(),
        )
    };
    let fiscal_year = map([
        ("fiscalYearStart", local(date(2026, 4, 1))),
        ("fiscalYearEnd", local(date(2027, 3, 31))),
    ]);
    fyo.db.update("AccountingSettings", &fiscal_year).unwrap();
    let formatter = Formatter::new(&fyo).unwrap();
    let dec_12 = date(2026, 12, 12);
    let mut report = ProfitAndLoss::default();
    report.run_on(&fyo, &formatter, dec_12).unwrap();
    // The To Date is today, not tomorrow.
    assert_eq!(report.get("toDate"), FilterValue::Date(dec_12));
    assert_eq!(
        labels(&report, &fyo, &formatter),
        ["Account", "Dec 2026 (to Dec 12)", "Nov 2026", "Oct 2026"]
    );
    assert_eq!(report.base.period(), Some((date(2026, 10, 1), dec_12)));

    // Quarters, half years and years follow the fiscal year, which starts in April.
    report.set("periodicity", FilterValue::Text("Quarterly".into()));
    report.set("count", FilterValue::Int(2));
    report.run_on(&fyo, &formatter, dec_12).unwrap();
    assert_eq!(
        labels(&report, &fyo, &formatter),
        ["Account", "Oct–Dec 2026 (to Dec 12)", "Jul–Sep 2026"]
    );
    report.set("periodicity", FilterValue::Text("Half Yearly".into()));
    report.run_on(&fyo, &formatter, dec_12).unwrap();
    assert_eq!(
        labels(&report, &fyo, &formatter),
        ["Account", "Oct 2026–Mar 2027 (to Dec 12)", "Apr–Sep 2026"]
    );
    report.set("periodicity", FilterValue::Text("Yearly".into()));
    report.run_on(&fyo, &formatter, dec_12).unwrap();
    assert_eq!(
        labels(&report, &fyo, &formatter),
        [
            "Account",
            "Apr 2026–Mar 2027 (to Dec 12)",
            "Apr 2025–Mar 2026"
        ]
    );
    assert_eq!(report.base.period(), Some((date(2025, 4, 1), dec_12)));

    // One column for the whole span.
    report.set("periodicity", FilterValue::Text("Monthly".into()));
    report.set("count", FilterValue::Int(3));
    report.set("consolidateColumns", FilterValue::Bool(true));
    report.run_on(&fyo, &formatter, dec_12).unwrap();
    assert_eq!(
        labels(&report, &fyo, &formatter),
        ["Account", "Oct–Dec 2026 (to Dec 12)"]
    );

    // The Balance Sheet shows balances as at each month's end.
    let mut balance = BalanceSheet::default();
    balance.run_on(&fyo, &formatter, dec_12).unwrap();
    assert_eq!(
        labels(&balance, &fyo, &formatter),
        ["Account", "Dec 12, 2026", "Nov 30, 2026", "Oct 31, 2026"]
    );
}

#[test]
fn an_empty_profit_and_loss_or_balance_sheet_says_which_days_it_covered() {
    let fyo = ledger();
    let formatter = Formatter::new(&fyo).unwrap();
    let mut report = ProfitAndLoss::default();
    report.set("toDate", FilterValue::Date(date(2025, 12, 13)));
    report.set("count", FilterValue::Int(1));

    assert!(
        report
            .run_on(&fyo, &formatter, APRIL_10)
            .unwrap()
            .is_empty()
    );
    assert_eq!(
        report.empty_message(&fyo, &formatter).as_deref(),
        Some("No income or expenses from Dec 1, 2025 to Dec 13, 2025.")
    );

    let mut report = BalanceSheet::default();
    report.set("toDate", FilterValue::Date(date(2025, 3, 31)));
    assert!(
        report
            .run_on(&fyo, &formatter, APRIL_10)
            .unwrap()
            .is_empty()
    );
    assert_eq!(
        report.empty_message(&fyo, &formatter).as_deref(),
        Some("No entries up to Mar 31, 2025.")
    );
}

#[test]
fn the_one_column_option_says_what_it_shows_and_needs_two_periods() {
    let label = |filters: Vec<crate::reports::Filter>| {
        filters
            .into_iter()
            .find(|f| f.fieldname == "consolidateColumns")
            .map(|f| f.label)
    };
    let fyo = ledger();
    let formatter = Formatter::new(&fyo).unwrap();
    let mut profit = ProfitAndLoss::default();
    profit.run_on(&fyo, &formatter, APRIL_10).unwrap();
    assert_eq!(
        label(profit.filters(&fyo)).as_deref(),
        Some("Total for the Whole Period")
    );
    let mut balance = BalanceSheet::default();
    balance.run_on(&fyo, &formatter, APRIL_10).unwrap();
    assert_eq!(
        label(balance.filters(&fyo)).as_deref(),
        Some("Only the End Date")
    );

    // One period has nothing to put together, so the option isn't offered.
    profit.set("count", FilterValue::Int(1));
    assert_eq!(label(profit.filters(&fyo)), None);
    let mut yearly = ProfitAndLoss::default();
    yearly.set("basedOn", FilterValue::Text("Fiscal Year".into()));
    yearly.set("periodicity", FilterValue::Text("Yearly".into()));
    yearly.run_on(&fyo, &formatter, APRIL_10).unwrap();
    assert_eq!(label(yearly.filters(&fyo)), None);
    yearly.set("periodicity", FilterValue::Text("Quarterly".into()));
    assert!(label(yearly.filters(&fyo)).is_some());
}

#[test]
fn profit_and_loss_with_only_income_shows_it() {
    let mut fyo = rupees(payments());
    let mut doc = invoice(
        &mut fyo,
        "SalesInvoice",
        "Acme",
        map([("date", april_10())]),
        &[(1.0, DocValueMap::new())],
    );
    doc.sync(&mut fyo).unwrap();
    doc.submit(&mut fyo).unwrap();
    let formatter = Formatter::new(&fyo).unwrap();
    let mut report = ProfitAndLoss::default();
    report.set("toDate", FilterValue::Date(date(2025, 4, 30)));
    report.set("consolidateColumns", FilterValue::Bool(true));

    let rows = values(&report.run_on(&fyo, &formatter, APRIL_10).unwrap());
    assert_eq!(
        rows,
        vec![
            line(&["Sales", "₹ 100.00"]),
            line(&["Total Income (Credit)", "₹ 100.00"]),
        ]
    );
}

#[test]
fn the_balance_sheet_totals_assets_and_liabilities() {
    let fyo = ledger();
    let formatter = Formatter::new(&fyo).unwrap();
    let mut report = BalanceSheet::default();
    report.set("toDate", FilterValue::Date(date(2025, 4, 30)));
    report.set("consolidateColumns", FilterValue::Bool(true));

    let rows = values(&report.run_on(&fyo, &formatter, APRIL_10).unwrap());
    assert!(rows.contains(&line(&["Debtors", "₹ 354.00"])));
    assert!(rows.contains(&line(&["Cash", "₹ -50.00"])));
    assert!(rows.contains(&line(&["Total Asset (Debit)", "₹ 304.00"])));
    assert!(rows.contains(&line(&["CGST", "₹ 27.00"])));
    assert!(rows.contains(&line(&["Total Liability (Credit)", "₹ 54.00"])));
    assert!(!rows.last().unwrap().is_empty());
}

#[test]
fn the_balance_sheet_shows_balances_at_each_periods_end() {
    let fyo = ledger();
    let formatter = Formatter::new(&fyo).unwrap();
    let mut report = BalanceSheet::default();
    // May has no entries of its own; its column still shows what April left.
    report.set("toDate", FilterValue::Date(date(2025, 5, 31)));
    report.set("count", FilterValue::Int(2));

    let rows = values(&report.run_on(&fyo, &formatter, APRIL_10).unwrap());
    assert!(rows.contains(&line(&["Debtors", "₹ 354.00", "₹ 354.00"])));
    assert!(rows.contains(&line(&["Cash", "₹ -50.00", "₹ -50.00"])));
    assert!(rows.contains(&line(&["Total Asset (Debit)", "₹ 304.00", "₹ 304.00"])));
    // ₹300 of sales less ₹50 of discounts, not yet closed, balance the two sides.
    assert!(rows.contains(&line(&[
        "Profit and Loss (not yet closed)",
        "₹ 250.00",
        "₹ 250.00"
    ])));
    assert_eq!(
        rows.last().unwrap(),
        &line(&[
            "Total Liability, Equity and Profit (Credit)",
            "₹ 304.00",
            "₹ 304.00"
        ])
    );

    // A month after every entry still shows the balances.
    let mut report = BalanceSheet::default();
    report.set("toDate", FilterValue::Date(date(2025, 12, 31)));
    report.set("count", FilterValue::Int(1));
    let rows = values(&report.run_on(&fyo, &formatter, APRIL_10).unwrap());
    assert!(rows.contains(&line(&["Debtors", "₹ 354.00"])));
}

#[test]
fn the_trial_balance_closes_with_the_opening_plus_the_period() {
    let fyo = ledger();
    let formatter = Formatter::new(&fyo).unwrap();
    let mut report = TrialBalance::default();
    report.set("fromDate", FilterValue::Date(date(2025, 4, 5)));
    report.set("toDate", FilterValue::Date(APRIL_10));

    let rows = values(&report.run_on(&fyo, &formatter, APRIL_10).unwrap());
    assert!(rows.contains(&line(&[
        "Cash",
        "₹ 0.00",
        "₹ 50.00",
        "₹ 0.00",
        "₹ 0.00",
        "₹ 0.00",
        "₹ 50.00"
    ])));
    assert!(rows.contains(&line(&[
        "Debtors",
        "₹ 0.00",
        "₹ 0.00",
        "₹ 354.00",
        "₹ 0.00",
        "₹ 354.00",
        "₹ 0.00"
    ])));
    assert!(rows.contains(&line(&[
        "Discounts",
        "₹ 50.00",
        "₹ 0.00",
        "₹ 0.00",
        "₹ 0.00",
        "₹ 50.00",
        "₹ 0.00"
    ])));
}

#[test]
fn csv_exports_drop_zero_decimals_and_quote_spaces() {
    let fyo = ledger();
    let formatter = Formatter::new(&fyo).unwrap();
    let mut report = TrialBalance::default();
    report.set("fromDate", FilterValue::Date(date(2025, 4, 5)));
    report.set("toDate", FilterValue::Date(APRIL_10));
    let rows = report.run_on(&fyo, &formatter, APRIL_10).unwrap();
    let columns = report.columns(&fyo, &formatter).unwrap();

    let exported = csv(&columns, &rows, 2);
    let lines: Vec<_> = exported.split("\r\n").collect();
    assert_eq!(
        lines[0],
        "Account,\"Opening (Dr)\",\"Opening (Cr)\",Debit,Credit,\"Closing (Dr)\",\"Closing (Cr)\""
    );
    assert!(lines.contains(&"Debtors,0,0,354,0,354,0"));
    assert!(csv(&columns, &rows, 0).contains("Debtors,0,0,354,0,354,0"));
}

#[test]
fn json_exports_map_each_row_by_column_label() {
    let fyo = ledger();
    let formatter = Formatter::new(&fyo).unwrap();
    let mut report = TrialBalance::default();
    report.set("fromDate", FilterValue::Date(date(2025, 4, 5)));
    report.set("toDate", FilterValue::Date(APRIL_10));
    let rows = report.run_on(&fyo, &formatter, APRIL_10).unwrap();
    let columns = report.columns(&fyo, &formatter).unwrap();

    let exported: serde_json::Value =
        serde_json::from_str(&crate::reports::json(&report, &fyo, &columns, &rows, 2)).unwrap();
    assert_eq!(exported["reportName"], "trial-balance");
    assert_eq!(exported["softwareName"], "Latte Books");
    assert_eq!(exported["columns"][0]["label"], "Account");
    assert_eq!(exported["filters"]["fromDate"], "2025-04-05");
    assert_eq!(exported["filters"]["toDate"], "2025-04-10");
    let debtors = exported["rows"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["Account"] == "Debtors")
        .unwrap();
    assert_eq!(debtors["Debit"], "354");
    assert!(exported["timestamp"].as_str().unwrap().ends_with('Z'));
}

#[test]
fn the_working_period_sets_the_reports_dates() {
    let fyo = ledger();
    let period = WorkingPeriod {
        from: date(2025, 4, 1),
        to: date(2025, 4, 5),
    };
    let mut ledger_report = get_report("general-ledger").unwrap();
    apply_working_period(ledger_report.as_mut(), &fyo, period, &[]);
    let rows = ledger_report
        .run(&fyo, &Formatter::new(&fyo).unwrap())
        .unwrap();
    assert_eq!(
        ledger_report.get("fromDate"),
        FilterValue::Date(period.from)
    );
    assert_eq!(ledger_report.get("toDate"), FilterValue::Date(period.to));
    // Only the journal entry of 1 April is in it, not the invoice of the 10th.
    assert!(
        rows.iter()
            .any(|r| r.cells.iter().any(|c| c.value == "Discounts"))
    );
    assert!(
        !rows
            .iter()
            .any(|r| r.cells.iter().any(|c| c.value == "Debtors"))
    );

    // A filter the report was opened with is kept.
    let mut trial = get_report("trial-balance").unwrap();
    trial.set("toDate", FilterValue::Date(date(2025, 4, 30)));
    apply_working_period(trial.as_mut(), &fyo, period, &["toDate"]);
    assert_eq!(trial.get("fromDate"), FilterValue::Date(period.from));
    assert_eq!(trial.get("toDate"), FilterValue::Date(date(2025, 4, 30)));

    // The Profit and Loss, until a date, ends on the period's last day.
    let mut profit = get_report("profit-and-loss").unwrap();
    apply_working_period(profit.as_mut(), &fyo, period, &[]);
    assert_eq!(profit.get("toDate"), FilterValue::Date(period.to));
}

/// A date given alone is kept: the other is left open, or for the Trial Balance, which
/// needs both, is that of the date's fiscal year.
#[test]
fn a_report_given_one_date_keeps_it() {
    let fyo = ledger();
    let formatter = Formatter::new(&fyo).unwrap();
    for name in ["general-ledger", "stock-ledger", "stock-balance"] {
        for (given, other) in [("fromDate", "toDate"), ("toDate", "fromDate")] {
            let mut report = get_report(name).unwrap();
            report.set(given, FilterValue::Date(date(2025, 4, 5)));
            report.run(&fyo, &formatter).unwrap();
            assert_eq!(
                report.get(given),
                FilterValue::Date(date(2025, 4, 5)),
                "{name} {given}"
            );
            assert_eq!(report.get(other), FilterValue::Null, "{name} {other}");
        }
    }

    // From 5 April there is the invoice of the 10th, not the journal entry of the 1st.
    let mut report = GeneralLedger::default();
    report.set("fromDate", FilterValue::Date(date(2025, 4, 5)));
    let rows = values(&report.run(&fyo, &formatter).unwrap());
    let lists = |account: &str| rows.iter().flatten().any(|value| value == account);
    assert!(lists("Debtors"));
    assert!(!lists("Discounts"));

    // The company's fiscal year is January to December.
    for (given, day, from, to) in [
        (
            "fromDate",
            date(2025, 4, 5),
            date(2025, 4, 5),
            date(2025, 12, 31),
        ),
        (
            "toDate",
            date(2025, 6, 30),
            date(2025, 1, 1),
            date(2025, 6, 30),
        ),
    ] {
        let mut trial = TrialBalance::default();
        trial.set(given, FilterValue::Date(day));
        trial.set_default_filters(&fyo, date(2026, 12, 12));
        assert_eq!(trial.get("fromDate"), FilterValue::Date(from));
        assert_eq!(trial.get("toDate"), FilterValue::Date(to));
    }
}

#[test]
fn ledgers_default_to_the_twelve_months_to_today() {
    let mut report = GeneralLedger::default();
    report.set_default_filters(date(2026, 12, 12));
    assert_eq!(report.get("fromDate"), FilterValue::Date(date(2026, 1, 1)));
    assert_eq!(report.get("toDate"), FilterValue::Date(date(2026, 12, 12)));
}
