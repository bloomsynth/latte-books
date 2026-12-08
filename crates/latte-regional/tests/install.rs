//! Once installed, a company gets its country's region when its file is opened.

use latte_core::Fyo;
use latte_db::Database;

#[test]
fn a_company_gets_its_countrys_region() {
    latte_regional::install();
    for (country, code) in [("in", "in"), ("ch", "ch"), ("fr", "")] {
        let path = std::env::temp_dir().join(format!(
            "latte region test {country} {} {}.books.db",
            std::process::id(),
            latte_db::get_random_string()
        ));
        let fyo = Fyo::with_models(Database::create(&path, country, "test").unwrap());
        assert_eq!(fyo.region().code(), code, "{country}");
        drop(fyo);
        let _ = std::fs::remove_file(&path);
    }
}
