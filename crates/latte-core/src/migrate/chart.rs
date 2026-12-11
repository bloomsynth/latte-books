//! Where the export's predefined groups go in Latte's chart of accounts.
//!
//! The other app starts every company with the same 28 groups. Each maps onto a group
//! account of the chart Latte set the company up with; groups the company made itself are
//! made as new group accounts under their parent's place. The names are those of the
//! standard charts (`fixtures/verified`), which every country's chart shares at the top.

/// What a predefined group holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Nature {
    /// Balance sheet ledgers.
    Balance,
    /// Income and expense ledgers, whose balances start again each financial year.
    Revenue,
    /// Customers.
    Debtors,
    /// Suppliers.
    Creditors,
    /// The value of stock, which comes from the items rather than a ledger.
    Stock,
    /// Bank and cash.
    Cash,
}

/// A predefined group: its name in the export, where its ledgers go, and what it holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Predefined {
    pub name: &'static str,
    /// The Latte group account its ledgers and groups go under, with the next ones to try
    /// when the company's chart doesn't have it.
    pub places: &'static [&'static str],
    pub nature: Nature,
    /// The account type its new ledgers get.
    pub account_type: &'static str,
    /// Whether it should be looked at before importing.
    pub review: bool,
}

const fn group(
    name: &'static str,
    places: &'static [&'static str],
    nature: Nature,
    account_type: &'static str,
    review: bool,
) -> Predefined {
    Predefined {
        name,
        places,
        nature,
        account_type,
        review,
    }
}

const ASSETS: &str = "Application of Funds (Assets)";
const LIABILITIES: &str = "Source of Funds (Liabilities)";

pub const PREDEFINED: &[Predefined] = &[
    group(
        "Capital Account",
        &["Capital Account", "Equity", LIABILITIES],
        Nature::Balance,
        "",
        false,
    ),
    group(
        "Reserves & Surplus",
        &["Capital Account", "Equity", LIABILITIES],
        Nature::Balance,
        "",
        false,
    ),
    group(
        "Current Assets",
        &["Current Assets", ASSETS],
        Nature::Balance,
        "",
        false,
    ),
    group(
        "Bank Accounts",
        &["Bank Accounts", "Current Assets", ASSETS],
        Nature::Cash,
        "Bank",
        false,
    ),
    group(
        "Cash-in-Hand",
        &["Cash In Hand", "Current Assets", ASSETS],
        Nature::Cash,
        "Cash",
        false,
    ),
    group(
        "Deposits (Asset)",
        &["Securities and Deposits", "Current Assets", ASSETS],
        Nature::Balance,
        "",
        false,
    ),
    group(
        "Loans & Advances (Asset)",
        &["Loans and Advances (Assets)", "Current Assets", ASSETS],
        Nature::Balance,
        "",
        false,
    ),
    group(
        "Stock-in-Hand",
        &["Stock Assets", "Current Assets", ASSETS],
        Nature::Stock,
        "Stock",
        false,
    ),
    group(
        "Sundry Debtors",
        &["Accounts Receivable", "Current Assets", ASSETS],
        Nature::Debtors,
        "Receivable",
        false,
    ),
    group(
        "Sundry Creditors",
        &["Accounts Payable", "Current Liabilities", LIABILITIES],
        Nature::Creditors,
        "Payable",
        false,
    ),
    group(
        "Current Liabilities",
        &["Current Liabilities", LIABILITIES],
        Nature::Balance,
        "",
        false,
    ),
    group(
        "Duties & Taxes",
        &["Duties and Taxes", "Current Liabilities", LIABILITIES],
        Nature::Balance,
        "Tax",
        false,
    ),
    group(
        "Provisions",
        &["Current Liabilities", LIABILITIES],
        Nature::Balance,
        "",
        false,
    ),
    group(
        "Loans (Liability)",
        &["Loans (Liabilities)", "Current Liabilities", LIABILITIES],
        Nature::Balance,
        "",
        false,
    ),
    group(
        "Secured Loans",
        &["Loans (Liabilities)", "Current Liabilities", LIABILITIES],
        Nature::Balance,
        "",
        false,
    ),
    group(
        "Unsecured Loans",
        &["Loans (Liabilities)", "Current Liabilities", LIABILITIES],
        Nature::Balance,
        "",
        false,
    ),
    group(
        "Bank OD A/c",
        &["Loans (Liabilities)", "Current Liabilities", LIABILITIES],
        Nature::Cash,
        "Bank",
        false,
    ),
    group(
        "Fixed Assets",
        &["Fixed Assets", ASSETS],
        Nature::Balance,
        "Fixed Asset",
        false,
    ),
    group(
        "Investments",
        &["Investments", ASSETS],
        Nature::Balance,
        "",
        false,
    ),
    group(
        "Sales Accounts",
        &["Direct Income", "Income"],
        Nature::Revenue,
        "Income Account",
        false,
    ),
    group(
        "Direct Incomes",
        &["Direct Income", "Income"],
        Nature::Revenue,
        "Income Account",
        false,
    ),
    group(
        "Indirect Incomes",
        &["Indirect Income", "Income"],
        Nature::Revenue,
        "Income Account",
        false,
    ),
    group(
        "Purchase Accounts",
        &["Direct Expenses", "Expenses"],
        Nature::Revenue,
        "",
        false,
    ),
    group(
        "Direct Expenses",
        &["Direct Expenses", "Expenses"],
        Nature::Revenue,
        "",
        false,
    ),
    group(
        "Indirect Expenses",
        &["Indirect Expenses", "Expenses"],
        Nature::Revenue,
        "",
        false,
    ),
    group(
        "Misc. Expenses (ASSET)",
        &["Current Assets", ASSETS],
        Nature::Balance,
        "",
        true,
    ),
    group(
        "Suspense A/c",
        &["Temporary Accounts", ASSETS],
        Nature::Balance,
        "",
        true,
    ),
    group(
        "Branch / Divisions",
        &["Current Liabilities", LIABILITIES],
        Nature::Balance,
        "",
        true,
    ),
];

/// The predefined group of this name.
pub fn predefined(name: &str) -> Option<&'static Predefined> {
    PREDEFINED
        .iter()
        .find(|p| p.name.eq_ignore_ascii_case(name))
}

/// Predefined ledgers that join an account every chart already has.
pub const PREDEFINED_LEDGERS: &[(&str, &str)] = &[("Cash", "Cash"), ("Profit & Loss A/c", "")];

/// The account that sums up past years' profit, when the export's own profit and loss
/// ledger has nowhere else to go.
pub const RETAINED_PROFIT: &[&str] = &["Reserves and Surplus", "Retained Earnings"];
