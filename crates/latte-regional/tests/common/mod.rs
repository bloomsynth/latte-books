//! What the tests share: a company file in the temp folder, and short ways to write values.

#![allow(dead_code)]

use jiff::civil::date;
use latte_core::setup::{SetupWizardOptions, setup_instance};
use latte_core::{Doc, Fyo};
use latte_db::{DocValue, DocValueMap, Filter, GetAllOptions, Order, QueryFilter};

/// A company file in the temp folder, deleted when dropped.
pub struct TempFile(pub std::path::PathBuf);

impl TempFile {
    pub fn new(name: &str) -> Self {
        let path = std::env::temp_dir().join(format!(
            "latte {name} {} {}.books.db",
            std::process::id(),
            latte_db::get_random_string()
        ));
        Self(path)
    }
}

impl Drop for TempFile {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

/// A company set up in India, as the setup wizard makes one, with the countries installed.
pub fn indian_company(file: &TempFile) -> Fyo {
    company(file, "India")
}

/// A company set up in `country`, with the countries installed.
pub fn company(file: &TempFile, country: &str) -> Fyo {
    latte_regional::install();
    let mut options = SetupWizardOptions::for_country(country, date(2026, 10, 23));
    options.company_name = "Acme".into();
    options.bank_name = "Acme Bank".into();
    options.fullname = "Ada".into();
    options.email = "ada@example.com".into();
    setup_instance(&file.0, &options, "test").unwrap()
}

pub fn text(value: &str) -> DocValue {
    DocValue::Text(value.to_owned())
}

pub fn map<const N: usize>(values: [(&str, DocValue); N]) -> DocValueMap {
    values.into_iter().map(|(k, v)| (k.to_owned(), v)).collect()
}

pub fn money(doc: &Doc, fieldname: &str) -> String {
    match doc.get(fieldname) {
        Some(DocValue::Money(money)) => money.round(None),
        value => panic!("{fieldname} is {value:?}"),
    }
}

/// The ledger entries of a document, as (account, debit, credit).
pub fn postings(fyo: &Fyo, name: &str) -> Vec<(String, String, String)> {
    let options = GetAllOptions {
        fields: Some(vec!["*".to_owned()]),
        filters: QueryFilter::from([
            ("referenceName".to_owned(), Filter::from(name)),
            ("reverted".to_owned(), Filter::from(false)),
        ]),
        order_by: Some(vec!["name".to_owned()]),
        order: Some(Order::Asc),
        ..GetAllOptions::default()
    };
    let amount = |entry: &DocValueMap, fieldname| match entry.get(fieldname) {
        Some(DocValue::Money(money)) => money.round(None),
        value => panic!("{fieldname} is {value:?}"),
    };
    fyo.db
        .get_all_docs("AccountingLedgerEntry", &options)
        .unwrap()
        .iter()
        .map(|entry| {
            let Some(DocValue::Text(account)) = entry.get("account") else {
                panic!("{entry:?} has no account");
            };
            (
                account.clone(),
                amount(entry, "debit"),
                amount(entry, "credit"),
            )
        })
        .collect()
}

pub fn posting(account: &str, debit: &str, credit: &str) -> (String, String, String) {
    (account.to_owned(), debit.to_owned(), credit.to_owned())
}

/// The number of rows in a table.
pub fn count(fyo: &Fyo, table: &str) -> i64 {
    fyo.db
        .core()
        .connection()
        .query_row(&format!("select count(*) from `{table}`"), [], |r| r.get(0))
        .unwrap()
}

/// A setting's value.
pub fn setting(fyo: &Fyo, schema_name: &str, fieldname: &str) -> Option<DocValue> {
    fyo.get_value(schema_name, None, fieldname)
}
