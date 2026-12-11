# Country modules

What a country adds to Latte Books (its tax fields, rules, setup records, reports and
prints) lives in one folder of `crates/latte-regional`. Nothing outside that crate names a
country: core asks the company's `Region` (`latte_core::region`), found by the
`countryCode` in its SystemSettings.

India (GST, GSTR-1, GSTR-3B, the reverse charge) and Switzerland (its settings fields) are
there today, ported from Frappe Books v0.36.0.

## How a module plugs in

```
crates/latte-regional/src/
├─ lib.rs            region(code), all(), install()
├─ india/
│  ├─ mod.rs         impl Region for India
│  ├─ models.rs      India's Party and Address
│  ├─ setup.rs       GST taxes made with a new company
│  ├─ gstr.rs, gstr/ the GST returns and the reverse charge
│  ├─ settings.rs    the GST tab of Settings
│  ├─ print.rs       the self-invoice and its values
│  └─ schemas/       Latte's additions to Books' regional schemas
└─ switzerland/
   └─ mod.rs
```

`latte-app` and `latte-mcp` call `latte_regional::install()` when they start. Every
method of `Region` has a default that adds nothing, so a country implements only what it
needs:

| Method | What it adds | India's |
| --- | --- | --- |
| `code` | The country code in SystemSettings, such as `in` | `in` |
| `verified` | Whether someone who knows the country's tax has checked it | yes |
| `schemas` | Books' `schemas/regional/<code>/` and Latte's additions | GSTIN, place of supply |
| `models` | Models of those schemas, over the app's | Party, Address |
| `setup` | Records a new company starts with | GST tax templates |
| `reports` | Reports, their sidebar group and when a company has them | GSTR-1, GSTR-3B |
| `settings_tabs` | Tabs of Settings and the sections under them | GST |
| `print_templates` | Templates offered beside the file's | Self Invoice |
| `print_values` | Values a template reads under `doc` | `reverseCharge` |
| `import_tax` | How tax ledgers, registrations and rates from another app map to the country's, and which tax is charged between states | GST heads, GSTIN, GST templates, IGST |

## Add a country

1. Open a [new country issue](https://github.com/bloomsynth/latte-books/issues/new?template=new_country.yml)
   first, so the work isn't done twice.
2. Make `crates/latte-regional/src/<country>/mod.rs` with a `Region` for it, named after
   the country in English (`india`, not `in`, which is a Rust keyword). Leave `verified`
   false.
3. Add it to `region()` and `all()` in `lib.rs`.
4. Implement the methods it needs. Keep to the file format: a new setting is a field of a
   settings schema, saved as a `SingleValue` row; a new document is a new schema with its
   own table; a table Frappe Books owns is never changed.
5. Write tests in `crates/latte-regional/tests/`, with the taxes worked out by hand.
   `tests/conformance.rs` checks every module already: that it sets up a company, its
   parts fit its schemas, and its reports run.
6. Run what CI runs (see CONTRIBUTING.md).

A module that passes the checks is merged, and the app shows it as **community,
unverified** in the setup wizard and on its Settings tabs. Once someone who knows the
country's tax has checked it, on its issue, `verified` turns true.

## Not in a module

The charts of accounts and `countryInfo.json` (each country's currency, locale and fiscal
year) stay in core: they are Frappe Books' shared data, which setup reads for every
country.
