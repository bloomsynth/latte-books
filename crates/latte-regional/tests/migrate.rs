//! Bringing a company over from another app's XML export into an Indian company: the
//! sample company in `latte-core/src/migrate/fixtures`, worked out by hand.

mod common;

use common::{TempFile, indian_company, setting, text};
use jiff::civil::date;
use latte_core::migrate::apply::apply;
use latte_core::migrate::books::SourceBooks;
use latte_core::migrate::plan::{Level, OpeningKind, Options, plan};
use latte_core::migrate::reconcile::reconcile;
use latte_db::DocValue;

fn sample() -> SourceBooks {
    let mut books = SourceBooks::default();
    books.read(include_bytes!(
        "../../latte-core/src/migrate/fixtures/masters.xml"
    ));
    books.read(include_bytes!(
        "../../latte-core/src/migrate/fixtures/daybook.xml"
    ));
    books
}

fn options(cutover: jiff::civil::Date) -> Options {
    Options {
        cutover,
        places: Default::default(),
    }
}

#[test]
fn plans_accounts_parties_items_and_openings() {
    let file = TempFile::new("migrate-plan");
    let fyo = indian_company(&file);
    let books = sample();
    let plan = plan(&fyo, &books, &options(date(2026, 4, 1)));

    let place = |group: &str| {
        plan.groups
            .iter()
            .find(|g| g.group == group)
            .map(|g| g.account.as_str())
    };
    assert_eq!(place("Sundry Debtors"), Some("Accounts Receivable"));
    assert_eq!(place("Bank Accounts"), Some("Bank Accounts"));
    assert_eq!(place("Office Expenses"), Some("Office Expenses"));
    assert!(plan.accounts.iter().any(|a| a.name == "Office Expenses"
        && a.is_group
        && a.parent.as_deref() == Some("Indirect Expenses")));

    // A place chosen for a group of the company's own is where its new group goes.
    let mut moved = options(date(2026, 4, 1));
    moved
        .places
        .insert("Office Expenses".into(), "Direct Expenses".into());
    let moved = latte_core::migrate::plan::plan(&fyo, &books, &moved);
    assert!(
        moved
            .accounts
            .iter()
            .any(|a| a.name == "Office Expenses" && a.parent.as_deref() == Some("Direct Expenses"))
    );

    let ledger = |name: &str| plan.ledger_accounts.get(name).map(String::as_str);
    assert_eq!(ledger("Cash"), Some("Cash"));
    assert_eq!(ledger("Output CGST"), Some("CGST"));
    assert_eq!(ledger("Input SGST"), Some("SGST"));
    assert_eq!(ledger("Output IGST"), Some("IGST"));
    assert_eq!(ledger("Round Off"), Some("Rounded Off"));
    assert_eq!(ledger("Profit & Loss A/c"), Some("Reserves and Surplus"));
    assert_eq!(ledger("HDFC Bank"), Some("HDFC Bank"));
    let hdfc = plan
        .accounts
        .iter()
        .find(|a| a.name == "HDFC Bank")
        .unwrap();
    assert_eq!(hdfc.account_type, "Bank");
    assert_eq!(hdfc.parent.as_deref(), Some("Bank Accounts"));
    assert_eq!(ledger("Sharma Stores"), None);

    let sharma = plan
        .parties
        .iter()
        .find(|p| p.name == "Sharma Stores")
        .unwrap();
    assert_eq!(sharma.role, "Customer");
    assert_eq!(sharma.values["gstType"], text("Registered Regular"));
    assert_eq!(sharma.values["gstin"], text("27AAACS1234A1Z5"));
    let address = sharma.address.as_ref().unwrap();
    assert_eq!(address["city"], text("Mumbai"));
    assert_eq!(address["state"], text("Maharashtra"));
    let gupta = plan
        .parties
        .iter()
        .find(|p| p.name == "Gupta Suppliers")
        .unwrap();
    assert_eq!(gupta.role, "Supplier");

    let bottle = plan
        .items
        .iter()
        .find(|i| i.name == "Steel Bottle 1L")
        .unwrap();
    assert_eq!(bottle.values["tax"], text("GST-18"));
    assert_eq!(bottle.values["hsnCode"], text("7323"));
    assert_eq!(bottle.values["itemCode"], text("SB-1L"));
    assert_eq!(plan.units, [("Nos".to_owned(), true)]);
    assert_eq!(plan.locations["Main Location"], "Stores");
    assert_eq!(plan.locations["Warehouse 2"], "Warehouse 2");

    // Open bills become invoices; Patel's advance a receipt.
    let kinds: Vec<(OpeningKind, &str, Option<&str>, i64)> = plan
        .opening_docs
        .iter()
        .map(|d| (d.kind, d.party.as_str(), d.name.as_deref(), d.amount))
        .collect();
    assert!(kinds.contains(&(
        OpeningKind::SalesInvoice,
        "Sharma Stores",
        Some("1"),
        826_000
    )));
    assert!(kinds.contains(&(
        OpeningKind::PurchaseInvoice,
        "Gupta Suppliers",
        Some("GS-120"),
        4_956_000
    )));
    assert!(kinds.contains(&(
        OpeningKind::SalesInvoice,
        "Patel Distributors",
        Some("2"),
        290_000
    )));
    assert!(kinds.contains(&(OpeningKind::Receipt, "Patel Distributors", None, 100_000)));

    // The journal balances, with nothing left over at a cut-over on the year's first day.
    let total: i64 = plan.journal.iter().map(|(_, a)| a).sum();
    assert_eq!(total, 0);
    let line = |account: &str| {
        plan.journal
            .iter()
            .find(|(a, _)| a == account)
            .map(|(_, v)| *v)
    };
    assert_eq!(line("Stock In Hand"), Some(7_000_000));
    assert_eq!(line("Reserves and Surplus"), Some(2_000_000));
    assert_eq!(line("Cost of Goods Sold"), None);
    assert!(
        plan.warnings().all(|n| !n.text.contains("differ by")),
        "{:?}",
        plan.notes
    );
    assert!(
        plan.settings
            .iter()
            .any(|(s, f, v)| s == "AccountingSettings"
                && f == "gstin"
                && *v == text("27AAKCK4321M1Z9"))
    );
    assert!(
        plan.notes
            .iter()
            .any(|n| n.level == Level::Info && n.text.contains("opening balances: 1."))
    );
}

#[test]
fn imports_the_sample_company_and_its_balances_match() {
    let file = TempFile::new("migrate-apply");
    let mut fyo = indian_company(&file);
    let books = sample();
    let plan = plan(&fyo, &books, &options(date(2026, 4, 1)));
    let mut steps = 0;
    let applied = apply(&mut fyo, &plan, &mut |done, total| {
        assert!(done <= total);
        steps = done;
    })
    .unwrap();
    assert!(steps > 0);
    assert_eq!(applied.parties, 4);
    assert_eq!(applied.items, 2);
    assert_eq!(applied.opening_docs, 4);
    assert!(applied.journal.is_some());
    assert!(applied.stock.is_some());
    assert_eq!(
        setting(&fyo, "AccountingSettings", "gstin"),
        Some(text("27AAKCK4321M1Z9"))
    );
    assert_eq!(
        setting(&fyo, "AccountingSettings", "enableInventory"),
        Some(DocValue::Bool(true))
    );

    let report = reconcile(&fyo, &plan);
    for line in report.accounts.iter().chain(&report.parties) {
        assert!(line.matches(), "{line:?}");
    }
    for line in &report.stock {
        assert!(line.matches(), "{line:?}");
    }
    assert!(report.matches());
    let (ed, ec, ad, ac) = report.totals();
    assert_eq!((ed, ec), (ad, ac));
    let debtors = report
        .accounts
        .iter()
        .find(|l| l.name == "Debtors")
        .unwrap();
    assert_eq!(debtors.actual, 826_000 + 190_000);
    let temporary = report
        .accounts
        .iter()
        .find(|l| l.name == "Temporary Opening")
        .unwrap();
    assert_eq!(temporary.actual, 0);
}

#[test]
fn a_cutover_within_the_year_posts_the_change_in_stock_and_still_matches() {
    let file = TempFile::new("migrate-midyear");
    let mut fyo = indian_company(&file);
    let books = sample();
    // The company's year starts in April, so September is within it.
    let plan = plan(&fyo, &books, &options(date(2026, 9, 1)));
    let mut no_progress = |_, _| {};
    apply(&mut fyo, &plan, &mut no_progress).unwrap();
    let report = reconcile(&fyo, &plan);
    assert!(report.matches(), "{report:#?}");
}

#[test]
fn a_failed_import_writes_nothing() {
    let file = TempFile::new("migrate-rollback");
    let mut fyo = indian_company(&file);
    let books = sample();
    let mut plan = plan(&fyo, &books, &options(date(2026, 4, 1)));
    plan.journal.push(("No Such Account".into(), 100));
    plan.journal.push(("Cash".into(), -100));
    let mut no_progress = |_, _| {};
    assert!(apply(&mut fyo, &plan, &mut no_progress).is_err());
    assert!(!fyo.db.exists("Party", Some("Sharma Stores")).unwrap());
    assert!(!fyo.db.exists("Account", Some("HDFC Bank")).unwrap());
}
