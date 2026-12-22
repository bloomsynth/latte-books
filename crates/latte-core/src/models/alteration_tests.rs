//! Altering a submitted sales or purchase invoice, as Tally alters a voucher. Not in Books.

use latte_db::{DocValue, DocValueMap};

use crate::models::base_models::invoice::{get_payment, get_return_doc};
use crate::models::invoice_tests::{invoice, outstanding, posting, postings};
use crate::models::payment_tests::{payments, submitted_invoice, validation_message};
use crate::tests::{money, text};
use crate::{Doc, Fyo};

/// A submitted purchase invoice for `quantity` Widgets at 100 with 18% GST, from Parts Co.
fn submitted_purchase(fyo: &mut Fyo, quantity: f64) -> Doc {
    let mut doc = invoice(
        fyo,
        "PurchaseInvoice",
        "Parts Co",
        DocValueMap::new(),
        &[(quantity, DocValueMap::new())],
    );
    doc.sync(fyo).unwrap();
    doc.submit(fyo).unwrap();
    doc
}

/// Pays all that is owed on the invoice.
fn pay(fyo: &mut Fyo, invoice: &Doc) {
    let invoice = fyo.get_doc(invoice.schema_name(), invoice.name()).unwrap();
    let mut payment = get_payment(&invoice, fyo).unwrap().unwrap();
    payment.sync(fyo).unwrap();
    payment.submit(fyo).unwrap();
}

/// Opens the invoice again, as the form does, and sets its first row's quantity.
fn altered(fyo: &mut Fyo, schema_name: &str, name: &str, quantity: f64) -> Doc {
    let mut doc = fyo.get_doc(schema_name, Some(name)).unwrap();
    assert!(doc.can_edit(), "{name} can be altered");
    doc.set_child(fyo, "items", 0, "quantity", DocValue::Number(quantity))
        .unwrap();
    doc
}

#[test]
fn a_paid_purchase_invoice_raised_is_reposted_and_owes_the_difference() {
    let mut fyo = payments();
    let doc = submitted_purchase(&mut fyo, 2.0);
    pay(&mut fyo, &doc);
    assert_eq!(outstanding(&fyo, "PurchaseInvoice", "PINV-1001"), "0.00");

    let mut doc = altered(&mut fyo, "PurchaseInvoice", "PINV-1001", 3.0);
    assert!(doc.can_save());
    doc.sync(&mut fyo).unwrap();
    assert!(doc.is_submitted() && !doc.dirty());

    assert_eq!(
        postings(&fyo, "PINV-1001"),
        vec![
            posting("Creditors", "0.00", "354.00"),
            posting("Cost of Goods Sold", "300.00", "0.00"),
            posting("CGST", "27.00", "0.00"),
            posting("SGST", "27.00", "0.00"),
        ]
    );
    assert_eq!(outstanding(&fyo, "PurchaseInvoice", "PINV-1001"), "118.00");
    assert_eq!(outstanding(&fyo, "Party", "Parts Co"), "118.00");
    // The payment is as it was.
    let payment = fyo.get_doc("Payment", Some("PAY-1001")).unwrap();
    assert_eq!(money(&payment.table("for")[0], "amount"), "236.00");
}

#[test]
fn a_paid_invoice_lowered_leaves_the_rest_of_the_payment_as_an_advance() {
    let mut fyo = payments();
    let doc = submitted_invoice(&mut fyo, 3.0);
    pay(&mut fyo, &doc);
    let payment_posting = postings(&fyo, "PAY-1001");

    let mut doc = altered(&mut fyo, "SalesInvoice", "SINV-1001", 2.0);
    doc.sync(&mut fyo).unwrap();

    assert_eq!(
        postings(&fyo, "SINV-1001")[0],
        posting("Debtors", "236.00", "0.00")
    );
    assert_eq!(outstanding(&fyo, "SalesInvoice", "SINV-1001"), "0.00");
    assert_eq!(outstanding(&fyo, "Party", "Acme"), "0.00");
    // The payment keeps its amount and posting; only 236 of it is against the invoice now.
    let payment = fyo.get_doc("Payment", Some("PAY-1001")).unwrap();
    assert_eq!(money(&payment, "amount"), "354.00");
    assert_eq!(money(&payment.table("for")[0], "amount"), "236.00");
    assert_eq!(postings(&fyo, "PAY-1001"), payment_posting);

    // Raised again, it owes what the payment no longer covers.
    let mut doc = altered(&mut fyo, "SalesInvoice", "SINV-1001", 3.0);
    doc.sync(&mut fyo).unwrap();
    assert_eq!(outstanding(&fyo, "SalesInvoice", "SINV-1001"), "118.00");
}

#[test]
fn notes_change_without_posting_again() {
    let mut fyo = payments();
    let doc = submitted_invoice(&mut fyo, 3.0);
    pay(&mut fyo, &doc);
    let before = postings(&fyo, "SINV-1001");
    let mut ret = get_return_doc(
        &fyo.get_doc("SalesInvoice", Some("SINV-1001")).unwrap(),
        &fyo,
    )
    .unwrap()
    .unwrap();
    ret.sync(&mut fyo).unwrap();
    ret.submit(&mut fyo).unwrap();

    // Even with a return, its notes can change.
    let mut doc = fyo.get_doc("SalesInvoice", Some("SINV-1001")).unwrap();
    doc.set(&mut fyo, "terms", text("Invoice number: 42"))
        .unwrap();
    doc.sync(&mut fyo).unwrap();
    assert_eq!(
        fyo.get_value("SalesInvoice", Some("SINV-1001"), "terms"),
        Some(text("Invoice number: 42"))
    );
    assert_eq!(postings(&fyo, "SINV-1001"), before);
}

#[test]
fn an_invoice_with_a_return_cant_change_its_amounts() {
    let mut fyo = payments();
    submitted_invoice(&mut fyo, 3.0);
    let invoice = fyo.get_doc("SalesInvoice", Some("SINV-1001")).unwrap();
    let mut ret = get_return_doc(&invoice, &fyo).unwrap().unwrap();
    ret.set_child(&mut fyo, "items", 0, "quantity", DocValue::Number(-1.0))
        .unwrap();
    ret.sync(&mut fyo).unwrap();
    ret.submit(&mut fyo).unwrap();
    let before = postings(&fyo, "SINV-1001");

    let mut doc = altered(&mut fyo, "SalesInvoice", "SINV-1001", 5.0);
    let message = validation_message(doc.sync(&mut fyo));
    assert_eq!(
        message,
        "SINV-1001 has returns: SINV-1002. Only its notes can be changed; to change more, \
         cancel it and make it again."
    );
    assert_eq!(postings(&fyo, "SINV-1001"), before);

    // The return itself can't change either.
    let mut ret = fyo.get_doc("SalesInvoice", Some("SINV-1002")).unwrap();
    ret.set_child(&mut fyo, "items", 0, "quantity", DocValue::Number(-2.0))
        .unwrap();
    assert!(validation_message(ret.sync(&mut fyo)).starts_with("SINV-1002 is a return."));
}

#[test]
fn a_paid_invoice_cant_change_its_party() {
    let mut fyo = payments();
    let doc = submitted_purchase(&mut fyo, 2.0);
    pay(&mut fyo, &doc);
    let supplier = crate::tests::map([
        ("name", text("Other Co")),
        ("role", text("Supplier")),
        ("defaultAccount", text("Creditors")),
    ]);
    crate::models::invoice_tests::insert(&mut fyo, "Party", supplier);

    let mut doc = fyo.get_doc("PurchaseInvoice", Some("PINV-1001")).unwrap();
    doc.set(&mut fyo, "party", text("Other Co")).unwrap();
    let message = validation_message(doc.sync(&mut fyo));
    assert!(
        message.starts_with(
            "PINV-1001 has payments (PAY-1001), which would no longer match its party."
        ),
        "{message}"
    );
}

#[test]
fn an_unpaid_invoice_can_change_its_party() {
    let mut fyo = payments();
    submitted_purchase(&mut fyo, 2.0);
    let supplier = crate::tests::map([
        ("name", text("Other Co")),
        ("role", text("Supplier")),
        ("defaultAccount", text("Creditors")),
    ]);
    crate::models::invoice_tests::insert(&mut fyo, "Party", supplier);

    let mut doc = fyo.get_doc("PurchaseInvoice", Some("PINV-1001")).unwrap();
    doc.set(&mut fyo, "party", text("Other Co")).unwrap();
    doc.sync(&mut fyo).unwrap();
    assert_eq!(outstanding(&fyo, "Party", "Parts Co"), "0.00");
    assert_eq!(outstanding(&fyo, "Party", "Other Co"), "236.00");
}

#[test]
fn an_alteration_is_kept_in_the_edit_log() {
    let mut fyo = payments();
    submitted_purchase(&mut fyo, 2.0);
    let mut doc = altered(&mut fyo, "PurchaseInvoice", "PINV-1001", 3.0);
    doc.sync(&mut fyo).unwrap();

    let entries = fyo.db.edit_log("PurchaseInvoice", "PINV-1001").unwrap();
    assert!(!entries.is_empty(), "the alteration is logged");
}

#[test]
fn a_quote_stays_read_only_once_submitted() {
    let mut fyo = payments();
    let mut quote = invoice(
        &mut fyo,
        "SalesQuote",
        "Acme",
        DocValueMap::new(),
        &[(1.0, DocValueMap::new())],
    );
    quote.sync(&mut fyo).unwrap();
    quote.submit(&mut fyo).unwrap();
    assert!(!quote.can_edit());
}
