//! What every country module must pass before it is merged. They run over every module in
//! `latte_regional::all()`, so a new country is checked as soon as it is listed there.
//! They check the module fits Latte; whether its tax is right is for someone who knows the
//! country (`Region::verified`).

mod common;

use std::collections::HashSet;

use latte_core::fyo::format::Formatter;
use latte_core::region::{SettingsButton, region};
use latte_core::reports::{find_report, report_list};
use latte_core::setup::country_info;
use latte_db::DocValueMap;

use common::{TempFile, company};

/// The country's name in `countryInfo.json`, which the setup wizard offers.
fn country_name(code: &str) -> String {
    country_info()
        .iter()
        .find(|(_, info)| info.get("code").and_then(|c| c.as_str()) == Some(code))
        .map(|(name, _)| name.clone())
        .unwrap_or_else(|| panic!("no country has the code {code}"))
}

#[test]
fn each_module_is_found_by_its_own_code_once() {
    latte_regional::install();
    let mut codes = HashSet::new();
    for module in latte_regional::all() {
        let code = module.code();
        assert!(!code.is_empty());
        assert!(codes.insert(code), "{code} twice");
        assert_eq!(region(code).code(), code);
        country_name(code);
    }
}

#[test]
fn each_country_sets_up_and_its_parts_fit_its_schemas() {
    for module in latte_regional::all() {
        let code = module.code();
        let file = TempFile::new(&format!("conformance {code}"));
        // Setup runs the module's own setup in the wizard's transaction.
        let fyo = company(&file, &country_name(code));
        assert_eq!(fyo.region().code(), code);

        for (schema, _) in module.models() {
            assert!(fyo.schema(schema).is_some(), "{code}: model of {schema}");
        }
        for tab in module.settings_tabs() {
            let schema = fyo.schema(tab.schema);
            assert!(
                schema.is_some_and(|s| s.field(tab.field).is_some()),
                "{code}: Settings tab {} shows {}.{}",
                tab.id,
                tab.schema,
                tab.field
            );
            for section in &tab.sections {
                if let Some(SettingsButton::OpenList { schema, .. }) = &section.button {
                    assert!(fyo.schema(schema).is_some(), "{code}: {schema}");
                }
            }
        }
        for template in module.print_templates() {
            assert!(
                fyo.schema(template.schema).is_some(),
                "{code}: {}",
                template.name
            );
            assert!(
                !template.source.trim().is_empty(),
                "{code}: {}",
                template.name
            );
        }

        let Some(reports) = module.reports() else {
            continue;
        };
        let formatter = Formatter::new(&fyo).unwrap();
        let mut names = HashSet::new();
        for report in &reports.reports {
            assert!(names.insert(report.name), "{code}: {} twice", report.name);
            assert!(
                latte_core::reports::get_report(report.name).is_none(),
                "{code}: {} is also core's",
                report.name
            );
            // Each report runs on a new company with its default filters.
            let mut made = find_report(&fyo, report.name).unwrap();
            assert_eq!(made.report_name(), report.name);
            made.run(&fyo, &formatter)
                .unwrap_or_else(|e| panic!("{code}: {}: {e}", report.name));
        }
        // A company either has all of its country's reports listed or none of them.
        let listed = report_list(&fyo);
        let shown = reports
            .reports
            .iter()
            .filter(|r| listed.iter().any(|(n, _)| n == &r.name))
            .count();
        assert!(shown == 0 || shown == reports.reports.len(), "{code}");
        // Nothing the module adds breaks a new document of the schemas it touches.
        let _ = fyo.get_new_doc("Party", DocValueMap::new()).unwrap();
    }
}
