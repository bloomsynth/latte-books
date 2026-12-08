//! The countries' schemas, laid over the app's once the countries are installed.

use latte_schema::{RawValue, get_schemas};

fn install() {
    latte_regional::install();
}

#[test]
fn regional_schemas_override_app_schemas() {
    install();
    let plain = get_schemas("-", &[]).unwrap();
    let india = get_schemas("in", &[]).unwrap();
    let swiss = get_schemas("ch", &[]).unwrap();

    assert!(plain["Party"].field("taxId").is_some());
    assert!(plain["Party"].field("gstin").is_none());
    assert!(india["Party"].field("taxId").is_none());
    assert!(india["Party"].field("gstin").is_some());
    assert!(
        india["Party"]
            .quick_edit_fields
            .as_ref()
            .unwrap()
            .contains(&"gstin".to_owned())
    );

    assert!(india["Address"].field("pos").is_some());
    assert!(india["AccountingSettings"].field("gstin").is_some());
    assert!(swiss["AccountingSettings"].field("taxId").is_some());
    assert!(swiss["Party"].field("gstin").is_none());
}

#[test]
fn indias_gst_settings_are_on_a_gst_tab() {
    install();
    let india = get_schemas("in", &[]).unwrap();
    let settings = &india["AccountingSettings"];
    let gstin = settings.field("gstin").unwrap();
    assert_eq!(gstin.label.as_deref(), Some("GSTIN"));
    assert_eq!(gstin.tab.as_deref(), Some("GST"));
    let filing = settings.field("gstReturnFiling").unwrap();
    assert_eq!(filing.tab.as_deref(), Some("GST"));
    assert_eq!(filing.default, Some(RawValue::Text("Monthly".into())));
    let options: Vec<(&str, &str)> = filing
        .options
        .as_ref()
        .unwrap()
        .iter()
        .map(|o| (o.value.as_str(), o.label.as_str()))
        .collect();
    assert_eq!(
        options,
        [("Monthly", "Monthly"), ("Quarterly", "Quarterly (QRMP)")]
    );
    // Books' own keys of the schema stay.
    assert!(
        settings
            .quick_edit_fields
            .as_ref()
            .unwrap()
            .contains(&"gstin".to_owned())
    );
    // The other fields keep their tab.
    assert_eq!(settings.field("companyName").unwrap().tab, None);

    for country in ["-", "ch"] {
        let schemas = get_schemas(country, &[]).unwrap();
        assert!(
            schemas["AccountingSettings"]
                .field("gstReturnFiling")
                .is_none()
        );
    }
}

/// Every file of Books' `schemas/regional/` is a country module's.
#[test]
fn every_vendored_regional_schema_is_a_countrys() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../vendor/books/schemas/regional");
    let mut on_disk = Vec::new();
    for country in std::fs::read_dir(&dir).unwrap() {
        let country = country.unwrap();
        for file in std::fs::read_dir(country.path()).unwrap() {
            let name = file.unwrap().file_name().to_string_lossy().into_owned();
            on_disk.push(format!(
                "regional/{}/{name}",
                country.file_name().to_string_lossy()
            ));
        }
    }
    on_disk.sort();
    let mut listed: Vec<String> = latte_regional::all()
        .iter()
        .flat_map(|r| r.schemas().books.iter().map(|(path, _)| (*path).to_owned()))
        .collect();
    listed.sort();
    assert_eq!(listed, on_disk);
}

/// An Indian company file opened once the countries are installed has India's fields.
#[test]
fn an_indian_file_opens_with_indias_fields() {
    install();
    let path = std::env::temp_dir().join(format!(
        "latte schemas test {} {}.books.db",
        std::process::id(),
        latte_db::get_random_string()
    ));
    drop(latte_db::Database::create(&path, "in", "test").unwrap());
    let db = latte_db::Database::open(&path, "test").unwrap();
    assert!(db.schema_map()["Party"].field("gstin").is_some());
    drop(db);
    let _ = std::fs::remove_file(&path);
}
