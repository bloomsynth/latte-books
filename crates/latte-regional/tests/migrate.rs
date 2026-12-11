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
        history: true,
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
        plan.notes.iter().any(|n| n.level == Level::Info
            && n.text.contains("6 vouchers from 2026-04-01 to 2026-05-25"))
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
    // The openings, then the sales from April on, less the credit note and the receipt.
    assert_eq!(
        debtors.actual,
        826_000 + 190_000 + 123_900 + 35_300 + 23_600 - 59_000 - 35_300
    );
    let temporary = report
        .accounts
        .iter()
        .find(|l| l.name == "Temporary Opening")
        .unwrap();
    assert_eq!(temporary.actual, 0);

    // The vouchers from the start date on.
    assert_eq!(applied.taxed_invoices, 1);
    let value = |schema: &str, name: &str, field: &str| fyo.get_value(schema, Some(name), field);
    // A sale whose taxes come out the same is written with its GST template.
    assert_eq!(
        value("SalesInvoice", "Sales 4", "party"),
        Some(text("Walk-in Customer"))
    );
    // One rounded up is written line by line, rounding included.
    assert!(value("SalesInvoice", "Sales 6", "party").is_some());
    // One rounded down is a journal entry, and the customer's part an invoice the
    // receipt then settles.
    let outstanding = |name: &str| match value("SalesInvoice", name, "outstandingAmount") {
        Some(DocValue::Money(m)) => m.round(None),
        other => format!("{other:?}"),
    };
    assert_eq!(outstanding("Sales 5"), "0.00");
    // The goods sold, a transfer between godowns and a stock count move stock.
    assert_eq!(applied.stock_moves, 4);
    let stock = |item: &str| {
        report
            .stock
            .iter()
            .find(|l| l.item == item)
            .map(|l| l.actual_quantity)
    };
    assert_eq!(stock("Steel Bottle 1L"), Some(276.0));
    assert!(plan.inventory.moves.iter().any(|m| m.kind
        == latte_core::migrate::inventory::MoveKind::Transfer
        && m.rows[0].from.as_deref() == Some("Stores")
        && m.rows[0].to.as_deref() == Some("Warehouse 2")));
    // Lunch boxes are all in Warehouse 2, but Sales 5 sends one from the main location:
    // that can't go below nil, so it is noted and left out, and the count puts the main
    // location at 37.
    assert_eq!(
        plan.inventory.short,
        vec![(
            "Sales 5 of 2026-05-10".to_owned(),
            "Lunch Box".to_owned(),
            1.0
        )]
    );
    assert_eq!(stock("Lunch Box"), Some(77.0));
    // The credit note settles part of the opening bill it names, 2,900.
    assert_eq!(outstanding("2"), "2310.00");
}

#[test]
fn without_the_vouchers_only_the_openings_come_across() {
    let file = TempFile::new("migrate-openings");
    let mut fyo = indian_company(&file);
    let books = sample();
    let mut options = options(date(2026, 4, 1));
    options.history = false;
    let plan = plan(&fyo, &books, &options);
    assert!(plan.history.entries.is_empty());
    let mut no_progress = |_, _| {};
    let applied = apply(&mut fyo, &plan, &mut no_progress).unwrap();
    assert_eq!(applied.history_docs, 0);
    let report = reconcile(&fyo, &plan);
    assert!(report.matches(), "{report:#?}");
    let debtors = report
        .accounts
        .iter()
        .find(|l| l.name == "Debtors")
        .unwrap();
    assert_eq!(debtors.actual, 826_000 + 190_000);
    // Opening bills keep the names they had.
    for doc in &plan.opening_docs {
        if let Some(name) = &doc.name {
            let schema = match doc.kind {
                OpeningKind::SalesInvoice => "SalesInvoice",
                _ => "PurchaseInvoice",
            };
            assert_eq!(
                fyo.get_value(schema, Some(name), "party"),
                Some(text(&doc.party)),
                "{name}"
            );
        }
    }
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

#[test]
fn batches_come_across_with_their_stock() {
    use latte_core::models::inventory::helpers::get_stock_quantity;

    let file = TempFile::new("migrate-batches");
    let mut fyo = indian_company(&file);
    let mut books = sample();
    books.read(include_bytes!(
        "../../latte-core/src/migrate/fixtures/batches.xml"
    ));
    let plan = plan(&fyo, &books, &options(date(2026, 4, 1)));

    // Both items name a batch B-101, so each keeps its item's name too.
    let names: Vec<&str> = plan.batches.new.iter().map(|b| b.name.as_str()).collect();
    assert_eq!(
        names,
        [
            "B-101 (Honey Jar 500g)",
            "B-102",
            "B-101 (Ghee 1L)",
            "B-103"
        ]
    );
    assert_eq!(plan.batches.items.len(), 2);
    let first = &plan.batches.new[0];
    assert_eq!(first.dates.manufactured, Some(date(2026, 1, 1)));
    assert_eq!(first.dates.expiry, Some(date(2027, 1, 1)));
    assert!(
        plan.notes
            .iter()
            .any(|n| n.text.contains("2 items keep their stock by batch"))
    );

    let applied = apply(&mut fyo, &plan, &mut |_, _| {}).unwrap();
    assert_eq!(applied.batches, 4);
    assert_eq!(
        setting(&fyo, "InventorySettings", "enableBatches"),
        Some(DocValue::Bool(true))
    );
    let value = |schema: &str, name: &str, field: &str| fyo.get_value(schema, Some(name), field);
    assert_eq!(
        value("Item", "Honey Jar 500g", "hasBatch"),
        Some(DocValue::Bool(true))
    );
    assert_eq!(
        value("Item", "Steel Bottle 1L", "hasBatch"),
        Some(DocValue::Bool(false))
    );
    assert!(matches!(
        value("Batch", "B-103", "expiryDate"),
        Some(DocValue::Date(d)) if latte_core::fyo::format::local_date(d) == date(2027, 4, 5)
    ));

    // Each batch holds what the vouchers left in it.
    let held = |batch: &str, location: &str| {
        get_stock_quantity(
            &fyo,
            "Honey Jar 500g",
            Some(location),
            None,
            None,
            Some(batch),
            &[],
        )
        .unwrap()
        .unwrap_or(0.0)
    };
    assert_eq!(held("B-101 (Honey Jar 500g)", "Stores"), 0.0);
    assert_eq!(held("B-102", "Warehouse 2"), 0.0);
    assert_eq!(held("B-102", "Stores"), 6.0);
    assert_eq!(held("B-103", "Stores"), 10.0);
    let ghee = get_stock_quantity(
        &fyo,
        "Ghee 1L",
        None,
        None,
        None,
        Some("B-101 (Ghee 1L)"),
        &[],
    )
    .unwrap();
    assert_eq!(ghee, Some(5.0));

    // The sale's row names its batch.
    let sale = fyo.get_doc("SalesInvoice", Some("Sales 7")).unwrap();
    let row = &sale.table("items")[0];
    assert_eq!(row.get("batch"), Some(&text("B-102")));

    let report = reconcile(&fyo, &plan);
    for line in &report.stock {
        assert!(line.matches(), "{line:?}");
    }
}

/// One more file, as the other app writes it, around `messages`.
fn wrapped(report: &str, messages: &str) -> Vec<u8> {
    format!(
        "<ENVELOPE><HEADER><TALLYREQUEST>Import Data</TALLYREQUEST></HEADER><BODY><IMPORTDATA>\
         <REQUESTDESC><REPORTNAME>{report}</REPORTNAME></REQUESTDESC><REQUESTDATA>\
         {messages}</REQUESTDATA></IMPORTDATA></BODY></ENVELOPE>"
    )
    .into_bytes()
}

#[test]
fn a_sale_charged_no_tax_stays_untaxed() {
    let file = TempFile::new("migrate-untaxed");
    let mut fyo = indian_company(&file);
    let mut books = sample();
    // Steel bottles are taxed at 18%, but this sale charges no GST.
    books.read(&wrapped(
        "Day Book",
        r#"<TALLYMESSAGE><VOUCHER VCHTYPE="Sales" ACTION="Create">
         <DATE>20260415</DATE><VOUCHERTYPENAME>Sales</VOUCHERTYPENAME>
         <VOUCHERNUMBER>90</VOUCHERNUMBER><PARTYLEDGERNAME>Sharma Stores</PARTYLEDGERNAME>
         <ISINVOICE>Yes</ISINVOICE>
         <ALLINVENTORYENTRIES.LIST>
          <STOCKITEMNAME>Steel Bottle 1L</STOCKITEMNAME><ISDEEMEDPOSITIVE>No</ISDEEMEDPOSITIVE>
          <RATE>350.00/Nos</RATE><AMOUNT>700.00</AMOUNT>
          <ACTUALQTY> 2 Nos</ACTUALQTY><BILLEDQTY> 2 Nos</BILLEDQTY>
          <BATCHALLOCATIONS.LIST><GODOWNNAME>Main Location</GODOWNNAME>
           <BATCHNAME>Primary Batch</BATCHNAME><AMOUNT>700.00</AMOUNT>
           <ACTUALQTY> 2 Nos</ACTUALQTY><BILLEDQTY> 2 Nos</BILLEDQTY></BATCHALLOCATIONS.LIST>
          <ACCOUNTINGALLOCATIONS.LIST><LEDGERNAME>Sales @ 18%</LEDGERNAME>
           <ISDEEMEDPOSITIVE>No</ISDEEMEDPOSITIVE><AMOUNT>700.00</AMOUNT></ACCOUNTINGALLOCATIONS.LIST>
         </ALLINVENTORYENTRIES.LIST>
         <LEDGERENTRIES.LIST><LEDGERNAME>Sharma Stores</LEDGERNAME>
          <ISDEEMEDPOSITIVE>Yes</ISDEEMEDPOSITIVE><AMOUNT>-700.00</AMOUNT>
          <BILLALLOCATIONS.LIST><NAME>90</NAME><BILLTYPE>New Ref</BILLTYPE>
           <AMOUNT>-700.00</AMOUNT></BILLALLOCATIONS.LIST></LEDGERENTRIES.LIST>
        </VOUCHER></TALLYMESSAGE>"#,
    ));
    let plan = plan(&fyo, &books, &options(date(2026, 4, 1)));
    apply(&mut fyo, &plan, &mut |_, _| {}).unwrap();

    let sale = fyo.get_doc("SalesInvoice", Some("Sales 90")).unwrap();
    assert_eq!(common::money(&sale, "grandTotal"), "700.00");
    assert_eq!(sale.table("items")[0].get("tax"), Some(&text("GST-0")));
    let report = reconcile(&fyo, &plan);
    assert!(report.matches(), "{report:#?}");
}

#[test]
fn a_stock_ledger_with_a_balance_is_the_stock_in_the_accounts() {
    let file = TempFile::new("migrate-stock-ledger");
    let mut fyo = indian_company(&file);
    let mut books = sample();
    // Kept by hand, as when the accounts aren't tied to the items: here it holds what
    // the items do.
    books.read(&wrapped(
        "All Masters",
        r#"<TALLYMESSAGE><LEDGER NAME="Closing Stock" ACTION="Create">
         <PARENT>Stock-in-Hand</PARENT><OPENINGBALANCE>-70000.00</OPENINGBALANCE>
        </LEDGER></TALLYMESSAGE>"#,
    ));
    let plan = plan(&fyo, &books, &options(date(2026, 4, 1)));
    assert!(
        plan.warnings().all(|n| !n.text.contains("differ by")),
        "{:?}",
        plan.notes
    );
    let line = |account: &str| {
        plan.journal
            .iter()
            .find(|(a, _)| a == account)
            .map(|(_, v)| *v)
    };
    assert_eq!(line("Closing Stock"), Some(7_000_000));
    assert_eq!(line("Stock In Hand"), None);
    // The items still bring their stock.
    assert!(!plan.stock.is_empty());

    apply(&mut fyo, &plan, &mut |_, _| {}).unwrap();
    let report = reconcile(&fyo, &plan);
    assert!(report.matches(), "{report:#?}");
}
