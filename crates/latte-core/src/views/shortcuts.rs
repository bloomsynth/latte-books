//! The keyboard shortcuts the Keyboard Shortcuts page lists: `src/components/ShortcutsHelper.vue`
//! and `getShortcutKeyMap` of `src/utils/ui.ts` @ v0.36.0.
//!
//! docs/KEYBOARD.md is the guide to them for people: change it with these.

/// `ShortcutKey`: a key named the same on every platform, shown as the platform names it.
pub const PMOD: &str = "pmod";
pub const CTRL: &str = "ctrl";
pub const SHIFT: &str = "shift";
pub const ALT: &str = "alt";
pub const DELETE: &str = "delete";
pub const ESC: &str = "esc";
pub const ENTER: &str = "enter";
pub const UP: &str = "up";
pub const DOWN: &str = "down";
pub const LEFT: &str = "left";
pub const RIGHT: &str = "right";
pub const PAGE_UP: &str = "pageup";
pub const PAGE_DOWN: &str = "pagedown";

/// One shortcut: its keys and what it does.
pub struct Shortcut {
    pub keys: &'static [&'static str],
    pub description: &'static str,
}

/// A group of shortcuts: where they apply.
pub struct ShortcutGroup {
    pub label: &'static str,
    pub description: &'static str,
    pub shortcuts: &'static [Shortcut],
}

const fn s(keys: &'static [&'static str], description: &'static str) -> Shortcut {
    Shortcut { keys, description }
}

/// The groups, as Books lists them, with Latte's keyboard-first keys added: the New
/// Entries and Report groups are Latte's own. The descriptions of Entry's Save and Delete
/// are Books' sentences joined with a space.
pub const GROUPS: [ShortcutGroup; 9] = [
    ShortcutGroup {
        label: "Global",
        description: "Applicable anywhere in Latte Books",
        shortcuts: &[
            s(&[PMOD, "K"], "Open Quick Search"),
            s(&[SHIFT, DELETE], "Go back to the previous page"),
            s(&[SHIFT, "H"], "Toggle sidebar"),
            // Latte's own.
            s(
                &[ALT, "H"],
                "Switch between the full sidebar and the compact one, with icons only",
            ),
            s(&[PMOD, ","], "Open Settings"),
            s(&["F1"], "Open Documentation"),
            s(&[PMOD, "/"], "Show or hide the keyboard shortcuts"),
            s(&[ALT, "G"], "Go to any page, list or report"),
            s(
                &[ALT, "S"],
                "Move to the sidebar: Up and Down move, Right and Left go into a group and \
                 out, Enter opens, Esc goes back to the page",
            ),
            s(
                &[ALT, "F2"],
                "Set the working period: the dates reports open with",
            ),
            s(&["F3"], "Change the company file"),
            s(&["F11"], "Open Settings"),
            s(&[ESC], "Go back to the previous page"),
            s(
                &[LEFT, RIGHT],
                "In a dialog, move between the buttons; Enter presses the outlined one, and \
                 a button's first letter presses it, as Y for Yes and N for No",
            ),
        ],
    },
    ShortcutGroup {
        label: "New Entries",
        description: "Applicable anywhere in Latte Books, except while an unsaved entry is open",
        shortcuts: &[
            s(&["F4"], "New Contra Entry"),
            s(&["F5"], "New Payment (Pay)"),
            s(&["F6"], "New Payment (Receive)"),
            s(&["F7"], "New Journal Entry"),
            s(&["F8"], "New Sales Invoice"),
            s(&["F9"], "New Purchase Invoice"),
            s(&[ALT, "F5"], "New Debit Note (Journal Entry)"),
            s(&[ALT, "F6"], "New Credit Note (Journal Entry)"),
            s(&[ALT, "F8"], "New Shipment, when inventory is on"),
            s(&[ALT, "F9"], "New Purchase Receipt, when inventory is on"),
        ],
    },
    ShortcutGroup {
        label: "Entry",
        description: "Applicable when a entry is open in the Form view or Quick Edit view",
        shortcuts: &[
            s(
                &[PMOD, "S"],
                "Save or Submit an entry. An entry is submitted only if it is submittable and \
                 is in the saved state.",
            ),
            s(
                &[PMOD, DELETE],
                "Cancel or Delete an entry. An entry is cancelled only if it is in the \
                 submitted state. A submittable entry is deleted only if it is in the \
                 cancelled state.",
            ),
            s(&[PMOD, "P"], "Open Print View if Print is available."),
            s(
                &[PMOD, "L"],
                "Toggle Linked Entries widget, not available in Quick Edit view.",
            ),
            // Latte's own.
            s(
                &[ENTER],
                "Go to the next field. Past the last field, save the entry.",
            ),
            s(&[SHIFT, ENTER], "Go to the previous field"),
            s(
                &[PMOD, ENTER],
                "Leave a long text field for the next field, or open the row's form in a table",
            ),
            s(&[PMOD, "D"], "Remove the table row being edited"),
            s(
                &[ALT, "C"],
                "Create a new entry from the text typed in a link field",
            ),
            s(&["F2"], "Go to the date"),
            s(&[ALT, DOWN], "Open or close a date field's calendar"),
            s(
                &[PMOD, "R"],
                "In a text field, repeat what the last entry of this type has there",
            ),
            s(
                &[PAGE_UP, PAGE_DOWN],
                "Open the newer or older entry, as the list shows them, newest at the top",
            ),
            s(
                &[CTRL, PAGE_UP, PAGE_DOWN],
                "Go to the form's tab before or after, or Settings' tab",
            ),
            s(&[ALT, "2"], "Duplicate the entry"),
            s(&[ALT, "X"], "Cancel the entry"),
            s(
                &[ALT, "D"],
                "Delete the entry, or discard a new one not yet saved",
            ),
            s(
                &[ESC],
                "Leave the entry, asking first if it has unsaved changes",
            ),
        ],
    },
    // Latte's own: Books uses the browser's date picker.
    ShortcutGroup {
        label: "Calendar",
        description: "Applicable when a date field's calendar is open, in an entry, a report or the setup wizard",
        shortcuts: &[
            s(&[LEFT, RIGHT], "Go to the day before or after"),
            s(&[UP, DOWN], "Go to the same day a week before or after"),
            s(&[PAGE_UP, PAGE_DOWN], "Go to the month before or after"),
            s(
                &[SHIFT, PAGE_UP, PAGE_DOWN],
                "Go to the year before or after",
            ),
            s(&["Home", "End"], "Go to the first or last day of the month"),
            s(&[ENTER], "Pick the day"),
            s(&[ESC], "Close the calendar"),
        ],
    },
    ShortcutGroup {
        label: "List View",
        description: "Applicable when the List View of an entry type is open",
        shortcuts: &[
            s(
                &[PMOD, "N"],
                "Create a new entry of the same type as the List View",
            ),
            s(&[PMOD, "E"], "Open the Export Wizard modal"),
            // Latte's own.
            s(&[UP, DOWN], "Move through the rows"),
            s(&[ENTER], "Open the highlighted entry"),
            s(&[PAGE_UP, PAGE_DOWN], "Go to the previous or next page"),
            s(&[PMOD, "F"], "Open the filters"),
        ],
    },
    ShortcutGroup {
        label: "Report",
        description: "Applicable when a report is open",
        shortcuts: &[
            s(&[UP, DOWN], "Move through the rows"),
            s(
                &[ENTER],
                "Open the entry of a ledger row, or fold and unfold a group",
            ),
            s(&[PAGE_UP, PAGE_DOWN], "Go to the previous or next page"),
            s(&[PMOD, "F"], "Go to the filters"),
            s(&["F2"], "Go to the report's dates"),
            s(&[PMOD, "P"], "Open Print View"),
        ],
    },
    ShortcutGroup {
        label: "Quick Search",
        description: "Applicable when Quick Search is open",
        shortcuts: &[
            s(&[ESC], "Close Quick Search"),
            s(&[PMOD, "1"], "Toggle the Docs filter"),
            s(&[PMOD, "2"], "Toggle the List filter"),
            s(&[PMOD, "3"], "Toggle the Create filter"),
            s(&[PMOD, "4"], "Toggle the Report filter"),
            s(&[PMOD, "5"], "Toggle the Page filter"),
        ],
    },
    ShortcutGroup {
        label: "Template Builder",
        description: "Applicable when Template Builder is open",
        shortcuts: &[
            s(
                &[CTRL, ENTER],
                "Apply and view changes made to the print template",
            ),
            s(&[CTRL, "E"], "Toggle Edit Mode"),
            s(&[CTRL, "H"], "Toggle Key Hints"),
            s(&[CTRL, "+"], "Increase print template display scale"),
            s(&[CTRL, "-"], "Decrease print template display scale"),
        ],
    },
    ShortcutGroup {
        label: "Point of Sale",
        description: "Applicable when POS is open",
        shortcuts: &[
            s(&[SHIFT, "V"], "Toggle between Grid and List view"),
            s(&[SHIFT, "S"], "Open Sales Invoice List"),
            s(&[SHIFT, "L"], "Set Loyalty Program"),
            s(&[SHIFT, "C"], "Set Coupon Code"),
            s(&[SHIFT, "P"], "Set Price List"),
            s(
                &["Q", "0-9"],
                "Hold Q and type digits to set selected item quantity",
            ),
            s(&[PMOD, SHIFT, "H"], "Open Saved or Submitted Invoice List."),
            s(
                &[PMOD, SHIFT, "S"],
                "If any entry form is open, save the details. Otherwise, save the invoice.",
            ),
            s(&[PMOD, SHIFT, "P"], "Create Payment."),
            s(
                &[PMOD, SHIFT, DELETE],
                "If any entry form is open, your entry will be canceled. Otherwise the \
                 selected items will be removed.",
            ),
        ],
    },
];

/// The full guide to working from the keyboard, which F1 opens on the Keyboard Shortcuts page.
pub const GUIDE_URL: &str = "https://github.com/bloomsynth/latte-books/blob/main/docs/KEYBOARD.md";

/// Latte's own: the keys to learn first, shown at the top of the Keyboard Shortcuts page.
pub struct Essential {
    pub keys: &'static [&'static str],
    pub title: &'static str,
    pub text: &'static str,
}

const fn e(keys: &'static [&'static str], title: &'static str, text: &'static str) -> Essential {
    Essential { keys, title, text }
}

pub const ESSENTIALS: [Essential; 8] = [
    e(
        &[PMOD, "K"],
        "Quick Search",
        "Go to any entry, list, report or page, or create one, by typing its name. Alt+G too.",
    ),
    e(
        &["F4–F9"],
        "New entries",
        "F8 a sales invoice, F9 a purchase invoice, F5 and F6 payments, from any page.",
    ),
    e(
        &[SHIFT, "H"],
        "Toggle sidebar",
        "Hides the sidebar for more room. Alt+H keeps its icons, and Alt+S moves into it.",
    ),
    e(
        &[PMOD, "R"],
        "Repeat last text",
        "Fills a text field, such as the narration, with what your last entry had there.",
    ),
    e(
        &[ALT, "F2"],
        "Working period",
        "Sets the dates every report opens with.",
    ),
    e(
        &[PMOD, "F"],
        "Filters",
        "Goes to the filters of the list or report on screen.",
    ),
    e(
        &[PMOD, "P"],
        "Print",
        "Opens the print view of the entry or report on screen.",
    ),
    e(&[PMOD, "/"], "Shortcuts", "Shows this list, from anywhere."),
];

/// Latte's own: the keys for moving through an entry, shown in one line below the
/// essentials. Most people know them already, so they come second.
pub const ENTRY_BASICS: [(&[&str], &str); 6] = [
    (&[ENTER], "Next field"),
    (&[SHIFT, ENTER], "Previous field"),
    (&["Tab"], "Next control"),
    (&[PMOD, "S"], "Save"),
    (&[PAGE_UP, PAGE_DOWN], "Newer or older entry"),
    (&[ESC], "Back"),
];

/// A shortcut's keys as the platform names them, joined as they are pressed: `Ctrl+S`.
pub fn keys_text(keys: &[&'static str], mac: bool) -> String {
    let labels: Vec<&str> = keys.iter().map(|k| key_label(k, mac)).collect();
    if mac {
        labels.concat()
    } else {
        labels.join("+")
    }
}

/// Whether a shortcut is one a search finds: every word of it is in the shortcut's
/// description, its group's name or its keys (`ctrl+s`, `f8`).
pub fn matches(group: &ShortcutGroup, shortcut: &Shortcut, query: &str, mac: bool) -> bool {
    let haystack = format!(
        "{} {} {} {}",
        shortcut.description,
        group.label,
        keys_text(shortcut.keys, mac),
        shortcut
            .keys
            .iter()
            .map(|k| if *k == PMOD { CTRL } else { k })
            .collect::<Vec<_>>()
            .join("+"),
    )
    .to_lowercase();
    query
        .to_lowercase()
        .split_whitespace()
        .all(|word| haystack.contains(word))
}

/// `getShortcutKeyMap`: how a platform names a key; other keys are shown as they are.
pub fn key_label(key: &'static str, mac: bool) -> &'static str {
    match (key, mac) {
        (ALT, true) => "⌥",
        (CTRL, true) => "⌃",
        (PMOD, true) => "⌘",
        (SHIFT, true) => "shift",
        (DELETE, true) => "delete",
        (ESC, true) => "esc",
        (ENTER, true) => "return",
        (UP, _) => "↑",
        (DOWN, _) => "↓",
        (LEFT, _) => "←",
        (RIGHT, _) => "→",
        (PAGE_UP, true) => "page up",
        (PAGE_DOWN, true) => "page down",
        (PAGE_UP, false) => "PgUp",
        (PAGE_DOWN, false) => "PgDn",
        (ALT, false) => "Alt",
        (CTRL | PMOD, false) => "Ctrl",
        (SHIFT, false) => "⇧",
        (DELETE, false) => "Backspace",
        (ESC, false) => "Esc",
        (ENTER, false) => "Enter",
        (key, _) => key,
    }
}

/// A function key that starts a new entry from anywhere in the app.
pub struct NewEntryKey {
    /// GPUI's name of the key, as `f8`.
    pub key: &'static str,
    /// With Alt held.
    pub alt: bool,
    pub schema: &'static str,
    /// What the new entry starts with, such as a journal entry's type.
    pub values: &'static [(&'static str, &'static str)],
    /// Only with inventory on.
    pub inventory: bool,
    /// What the Keyboard Shortcuts page says it does.
    pub description: &'static str,
}

const fn new_entry(
    key: &'static str,
    alt: bool,
    schema: &'static str,
    values: &'static [(&'static str, &'static str)],
    inventory: bool,
    description: &'static str,
) -> NewEntryKey {
    NewEntryKey {
        key,
        alt,
        schema,
        values,
        inventory,
        description,
    }
}

/// The new-entry keys: F4 to F9 for the everyday entries, as accountants know them, and
/// Alt with some of them for the less common ones.
pub const NEW_ENTRY_KEYS: [NewEntryKey; 10] = [
    new_entry(
        "f4",
        false,
        "JournalEntry",
        &[("entryType", "Contra Entry")],
        false,
        "New Contra Entry",
    ),
    new_entry(
        "f5",
        false,
        "Payment",
        &[("paymentType", "Pay")],
        false,
        "New Payment (Pay)",
    ),
    new_entry(
        "f6",
        false,
        "Payment",
        &[("paymentType", "Receive")],
        false,
        "New Payment (Receive)",
    ),
    new_entry(
        "f7",
        false,
        "JournalEntry",
        &[("entryType", "Journal Entry")],
        false,
        "New Journal Entry",
    ),
    new_entry("f8", false, "SalesInvoice", &[], false, "New Sales Invoice"),
    new_entry(
        "f9",
        false,
        "PurchaseInvoice",
        &[],
        false,
        "New Purchase Invoice",
    ),
    new_entry(
        "f5",
        true,
        "JournalEntry",
        &[("entryType", "Debit Note")],
        false,
        "New Debit Note (Journal Entry)",
    ),
    new_entry(
        "f6",
        true,
        "JournalEntry",
        &[("entryType", "Credit Note")],
        false,
        "New Credit Note (Journal Entry)",
    ),
    new_entry("f8", true, "Shipment", &[], true, "New Shipment"),
    new_entry(
        "f9",
        true,
        "PurchaseReceipt",
        &[],
        true,
        "New Purchase Receipt",
    ),
];

/// The new entry a key starts, if any: `inventory` says whether inventory is on.
pub fn new_entry_key(key: &str, alt: bool, inventory: bool) -> Option<&'static NewEntryKey> {
    NEW_ENTRY_KEYS
        .iter()
        .find(|k| k.key == key && k.alt == alt && (inventory || !k.inventory))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_search_finds_shortcuts_by_words_and_keys() {
        let find = |query: &str| -> Vec<&str> {
            GROUPS
                .iter()
                .flat_map(|g| g.shortcuts.iter().map(move |s| (g, s)))
                .filter(|(g, s)| matches(g, s, query, false))
                .map(|(_, s)| s.description)
                .collect()
        };
        assert_eq!(find("new sales invoice"), ["New Sales Invoice"]);
        assert_eq!(find("sales invoice").len(), 2);
        assert!(
            find("CTRL+S")
                .iter()
                .any(|d| d.starts_with("Save or Submit"))
        );
        assert_eq!(
            find("f8"),
            ["New Sales Invoice", "New Shipment, when inventory is on"]
        );
        assert!(find("nothing like this").is_empty());
        assert!(find("shift+h").contains(&"Toggle sidebar"));
        assert_eq!(find("alt+h").len(), 1);
        // Every shortcut with no words.
        let all: usize = GROUPS.iter().map(|g| g.shortcuts.len()).sum();
        assert_eq!(find("  ").len(), all);
        assert_eq!(keys_text(&[PMOD, SHIFT, "S"], false), "Ctrl+⇧+S");
        assert_eq!(keys_text(&[PMOD, "S"], true), "⌘S");
    }

    #[test]
    fn function_keys_start_the_everyday_entries() {
        let f8 = new_entry_key("f8", false, false).unwrap();
        assert_eq!(f8.schema, "SalesInvoice");
        let f6 = new_entry_key("f6", false, false).unwrap();
        assert_eq!(
            (f6.schema, f6.values),
            ("Payment", &[("paymentType", "Receive")][..])
        );
        let f4 = new_entry_key("f4", false, false).unwrap();
        assert_eq!(f4.values, &[("entryType", "Contra Entry")]);
        // Shipments only with inventory on.
        assert!(new_entry_key("f8", true, false).is_none());
        assert_eq!(new_entry_key("f8", true, true).unwrap().schema, "Shipment");
        assert!(new_entry_key("f1", false, true).is_none());
    }

    #[test]
    fn keys_are_named_for_the_platform() {
        assert_eq!(key_label(PMOD, false), "Ctrl");
        assert_eq!(key_label(PMOD, true), "⌘");
        assert_eq!(key_label(SHIFT, false), "⇧");
        assert_eq!(key_label(DELETE, true), "delete");
        assert_eq!(key_label("K", true), "K");
    }

    #[test]
    fn the_groups_are_books() {
        let labels: Vec<&str> = GROUPS.iter().map(|g| g.label).collect();
        assert_eq!(
            labels,
            [
                "Global",
                "New Entries",
                "Entry",
                "Calendar",
                "List View",
                "Report",
                "Quick Search",
                "Template Builder",
                "Point of Sale"
            ]
        );
        assert_eq!(GROUPS[6].shortcuts.len(), 6);
        assert_eq!(GROUPS[8].shortcuts.len(), 10);
    }

    #[test]
    fn the_window_lists_every_new_entry_key() {
        let listed = &GROUPS[1].shortcuts;
        assert_eq!(listed.len(), NEW_ENTRY_KEYS.len());
        for (shown, key) in listed.iter().zip(NEW_ENTRY_KEYS.iter()) {
            let name = key.key.to_uppercase();
            let keys: &[&str] = if key.alt { &[ALT, &name] } else { &[&name] };
            assert_eq!(shown.keys, keys);
            assert!(shown.description.starts_with(key.description));
        }
    }
}
