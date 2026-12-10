//! The keyboard shortcuts the Shortcuts window lists: `src/components/ShortcutsHelper.vue`
//! and `getShortcutKeyMap` of `src/utils/ui.ts` @ v0.36.0.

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
pub const GROUPS: [ShortcutGroup; 8] = [
    ShortcutGroup {
        label: "Global",
        description: "Applicable anywhere in Latte Books",
        shortcuts: &[
            s(&[PMOD, "K"], "Open Quick Search"),
            s(&[SHIFT, DELETE], "Go back to the previous page"),
            s(&[SHIFT, "H"], "Toggle sidebar"),
            // Latte's own.
            s(&[PMOD, ","], "Open Settings"),
            s(&["F1"], "Open Documentation"),
            s(&[PMOD, "/"], "Open or close this Shortcuts window"),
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
    /// What the Shortcuts window says it does.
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
                "List View",
                "Report",
                "Quick Search",
                "Template Builder",
                "Point of Sale"
            ]
        );
        assert_eq!(GROUPS[5].shortcuts.len(), 6);
        assert_eq!(GROUPS[7].shortcuts.len(), 10);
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
