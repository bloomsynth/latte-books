# Changelog

What changes in each release of Latte Books. A release's notes on GitHub are its section
here, so write each section for someone using the app:

- Open with one sentence on the release's headline changes.
- Group the rest under `### What's new`, `### Improvements` and `### Fixes`, leaving out
  any group that has nothing in it.
- One short line per change: bold the feature's name and say what it does for the user,
  plus where to find it if it's new in Settings or a menu.
- Leave out how it works inside (formats, account postings, template names), the
  comparisons with Frappe Books (those go in [docs/DEVIATIONS.md](docs/DEVIATIONS.md)
  and [docs/BOOKS-BUGS.md](docs/BOOKS-BUGS.md)), and small changes nobody would notice.
  Merge related fixes into one line.
- A picture can go under its line, with its full link. The release's page shows it; the
  app's update dialog, which shows the notes as text, leaves it out.

The 0.1.0-beta.4 section is the example to follow.

## [Unreleased]

## [0.1.0-beta.18] - 2027-01-02

Latte Books now works with many more AI assistants, including ones that run a model on your
own computer.

### What's new

- **More AI assistants:** connect Google Antigravity, VS Code (GitHub Copilot), Hermes Agent,
  OpenCode, Pi or Zed in a click from Tools → AI Assistants. Hermes, OpenCode and Pi can
  use a model you host yourself, so your accounts stay on your computer. These three don't
  ask before they change something unless you set them to, and the page says so.
- **Any other assistant:** press Copy Setup beside Another assistant and paste it into your
  assistant's MCP server settings.

## [0.1.0-beta.17] - 2026-12-27

The sidebar can now shrink to a strip of icons, for more room without hiding it.

### What's new

- **Compact sidebar:** press Alt+H, or the button at the foot of the sidebar, to keep only
  its icons. Click an icon for a menu of its pages, or choose in Settings → Appearance to
  have them in a bar at the top. Shift+H still hides the sidebar.

  ![The compact sidebar, with a menu of the Sales pages open over the dashboard](https://raw.githubusercontent.com/bloomsynth/latte-books/main/docs/images/sidebar-menus.png)

  ![The compact sidebar, with the Sales pages in a bar over the invoices](https://raw.githubusercontent.com/bloomsynth/latte-books/main/docs/images/sidebar-bar.png)

### Fixes

- **Reports with one date:** the General Ledger, Stock Ledger, Stock Balance and Trial
  Balance keep a From Date set without a To Date, instead of going back to their default
  dates.

## [0.1.0-beta.16] - 2026-12-22

Submitted sales and purchase invoices can now be corrected, even after they're paid.

### What's new

- **Edit submitted invoices:** open a submitted sales or purchase invoice, change it and
  save. Its accounts update and what's still owed is worked out again. Raising a paid
  invoice leaves the difference to pay; lowering it below what was paid keeps the extra
  as an advance. Notes such as terms and HSN codes can always be changed. For returns,
  shipped or received stock, or a new party on a paid invoice, cancel it and make it again.
- **GST check before saving:** if the change falls in a month whose GSTR-1 or GSTR-3B was
  already due, Latte asks first and suggests correcting a filed return on the GST portal
  or with a credit or debit note.

### Fixes

- **Number series in Settings → Defaults:** each document's number series field now
  offers only that document's series, and a series you create there is set up for it.

## [0.1.0-beta.15] - 2026-12-16

Receipts can now have their own number series, and every payment can be found in one
list.

### What's new

- **Receipt Number Series:** payments you receive can be numbered on their own, such as
  RCPT-1001, RCPT-1002, while payments you make stay on PAY-. New companies start this
  way. For an existing company, set it in Settings → Defaults → Receipt Number Series.
- **Payments list:** Common → Payments lists every payment, received and made, including
  ones not linked to an invoice such as advances. Filter it like any other list.

### Improvements

- **Keyboard Shortcuts** now leads with the keys worth learning: Quick Search, F4 to F9 for
  new entries, the sidebar, repeat last text, the working period, filters and print. Enter,
  Tab, Ctrl+S, PageUp/PageDown and Esc sit in one line underneath.
- **Updates:** while an update is starting to download, it says "Connecting to GitHub…"
  instead of looking stuck at 0.0 MB.

### Fixes

- **Payments missing from Sales and Purchase Payments:** a payment made from those lists
  or by an AI assistant, rather than with Make Payment on an invoice, now shows in its
  list.

## [0.1.0-beta.14] - 2026-12-12

Reports now work in whole calendar months up to today, Esc cancels a new company, and
setting one up no longer needs your name and email.

### Improvements

- **Reports in calendar months:** Profit And Loss and the Balance Sheet show whole months
  (and quarters, half years and years of your fiscal year), with only the latest ending
  on the To Date, which now defaults to today. Profit And Loss columns are named by their
  months, such as "Dec 2026 (to Dec 12)". The General Ledger, Stock Ledger and Stock
  Balance open on the twelve months to today, and the dashboard's This Year and This
  Quarter start on the first of a month.
- **Esc on the New Company screen:** it cancels, as Cancel does, asking "Discard
  changes?" first once you've filled anything in.
- **Name and email optional:** Set up your organization no longer asks for your name and
  email before it creates the company. You can add them later in Settings → General, and
  the email your invoices show in Settings → Print.
- **Report filters fit the window:** they wrap onto more rows instead of cutting off long
  options like "Total for the Whole Period".
- **Full item names:** a long item name cut off in an invoice's Items table shows in full
  when you hover it, under the field while you're in it, and in the list when it opens.

### Fixes

- **Change DB:** Esc returns to the company you left again after you cancel New Company.

## [0.1.0-beta.13] - 2026-12-11

The Balance Sheet now shows your balances in every period, date fields get a calendar
you can work from the keyboard, and updates show how far they've got.

### What's new

- **A calendar in every date field:** click the field or its calendar icon, or press
  Alt+↓, then pick with the arrows, PageUp and PageDown (a month), Shift with them (a
  year) and Enter. Entry forms, report filters and Set up your organization all have it.

### Improvements

- **Fiscal year filled in:** Set up your organization fills in the fiscal year today is
  in, the country's own once you pick it (1 April to 31 March in India), explains the
  two dates, and refuses an end on or before the start.
- **Clearer one-column option:** "Consolidate Columns" is now "Total for the Whole Period"
  in Profit And Loss and "Only the End Date" in the Balance Sheet.
- **Empty reports say why:** an empty Profit And Loss names the days it covered, and an
  empty Balance Sheet the day it runs up to, instead of "No Values to be Displayed".
- **Updating shows its progress:** the sidebar and Settings → System show each step of an
  update, how much of it has downloaded, and, if it fails, which step failed and why, with
  a link to try again.

### Fixes

- **Balance Sheet:** each column shows your balances at the end of its period, instead
  of only that period's entries, so a quiet month no longer shows an empty report. It
  also shows the profit or loss not yet closed into equity, so both sides add up.
- **Import from Tally:** the day your books start now defaults to the first day of your
  financial year (it showed the day before in India), and balances count the year from
  that day.
- **Import from Tally:** a sale or purchase that charged no GST stays untaxed, instead of
  getting its items' GST added.
- **Import from Tally:** a company that keeps its stock's value in a Stock-in-Hand ledger by
  hand no longer has that stock counted twice.

## [0.1.0-beta.12] - 2026-12-11

Coming from Tally? Import from Tally brings your whole company across, with its
vouchers, stock and batches, and checks every balance against Tally's.

### What's new

- **Import from Tally:** bring a company from TallyPrime or Tally.ERP 9 with its XML
  export: groups, ledgers, customers and suppliers with GSTIN, items with HSN and GST,
  units and godowns, and the opening balances, open bills and stock on the day your
  books start. The vouchers entered since come across too, as invoices (with GST
  templates when the taxes come out the same), payments that settle the bills they name,
  and journal entries. A table then checks every balance against Tally's. See
  docs/MIGRATING.md.
- **Stock moves too:** the goods on those vouchers, delivery and receipt notes, stock
  journals, godown transfers and stock counts come across as stock movements, so each
  item's stock follows Tally's.
- **Batches too:** items with batches in Tally are kept by batch, with each batch's
  manufacturing and expiry dates and its own stock.
- **No export needed:** with TallyPrime open on this computer or the network, Import
  from Tally can read the company straight from it (Connect, then Read).
- **Import Wizard** first asks where the data is: a spreadsheet (CSV) or Tally.

### Improvements

- **Anonymous usage counts** now note when the app was updated and from which version,
  so updates aren't mistaken for new installs. Still no data from the books.

## [0.1.0-beta.11] - 2026-12-10

Latte Books now works from the keyboard from start to finish: function keys for new
entries, Enter from field to field, keys for every list, report and dialog, and a
Keyboard Shortcuts page to learn them from.

### What's new

- **Work without the mouse.** Enter moves to the next field and Shift+Enter goes back;
  past the last field, Enter asks to save. In tables, Enter fills a row and starts the
  next, and Ctrl+D removes one. Ctrl+S saves, Esc leaves (asking first if there are
  unsaved changes), and PageUp and PageDown open the newer or older entry, as the list
  shows them.
- **Function keys for new entries.** F4 Contra, F5 Payment (pay), F6 Payment (receive),
  F7 Journal Entry, F8 Sales Invoice and F9 Purchase Invoice, from any page. Alt+F5 and
  Alt+F6 make debit and credit notes.
- **Keyboard lists and reports.** Up and Down move through the rows, Enter opens one,
  PageUp and PageDown change the page and Ctrl+F opens the filters.
- **Keyboard dialogs.** In a dialog such as "Discard changes?", Left and Right (or Tab)
  move between the buttons and Enter presses the outlined one; Y and N press Yes and No.
- **Working period.** Alt+F2 sets the dates every report opens with, until the
  company is closed.
- **Repeat the last narration.** Ctrl+R in a text field, such as a journal entry's
  remark, types in what the last entry of that type has there.
- **More shortcuts.** Alt+S (or Tab on the dashboard) moves to the sidebar, where the
  arrows move and Enter opens a page. Alt+G goes to any page, F3 changes the company
  file (pick one with the arrows and Enter, or Esc to stay), F11 opens Settings, F2 goes to an entry's
  or a report's dates and Ctrl+PageUp/PageDown change a form's or Settings' tab. In
  Appearance, the arrows pick a theme and Space turns Dark Mode on or off. Tab
  reaches the header buttons and form tabs, button tooltips show their
  keys, and Ctrl+/ shows every shortcut over the page you're on.
- **Keyboard Shortcuts page.** Every shortcut on one page, with the keys to learn first
  on top and a search: type "invoice" or "Ctrl+S". Find it at the foot of the sidebar or
  in Quick Search, and press F1 there for the full keyboard guide.

### Improvements

- **A tidier Quick Search.** Ctrl+K and Alt+G offer the lists in the sidebar, not every
  kind of record the app keeps, such as those of features that are turned off. Lists,
  new entries and reports come first, and entries are found by their own name or party,
  so "sales" no longer lists every sales invoice.
- **Pick a theme when you start.** Setting up a new company now lets you choose the
  theme, and shows it at once.

## [0.1.0-beta.10] - 2026-12-09

Latte Books now comes in four looks: pick one in Settings, Appearance.

### What's new

- **Themes.** Pick how Latte Books looks in Settings, Appearance: Default, Retro
  (the classic teal-and-yellow look of desktop accounting), Geek (neon on black, in a
  coding font) or Ledger (cream paper and ink, like an account book).

## [0.1.0-beta.9] - 2026-12-08

Create Demo and setting up a new company now take seconds, big books stay quick, and
date fields are easier to use.

### Improvements

- **Faster Create Demo and new companies.** The demo company is ready in a few seconds
  instead of many minutes, and a new company is set up almost at once. If either fails
  part way, no half-made company file is left behind.
- **Faster with large books.** Opening, saving, submitting and cancelling entries no
  longer slows down as your books grow.

### Fixes

- **Date fields.** Click anywhere in a date field to open the calendar, and the date you
  pick sticks. You can also type a date the way it's shown, such as "Dec 25, 2026" or just
  "Dec 25", then press Enter or Tab; Escape puts the old date back. Report date filters
  work the same way.

## [0.1.0-beta.8] - 2026-11-27

Your AI assistant can now save invoices, other entries and reports as PDFs, and help with
your print templates.

### What's new

- **PDFs from your AI assistant.** Ask it to save an invoice, quote, payment or other
  entry as a PDF, with any of your print templates, or to print a report to PDF. It can
  show you the pages first, write you a new print template, convert a Frappe Books
  template, and set which one prints by default.

## [0.1.0-beta.7] - 2026-11-23

Submitted journal entries can now be edited, and every change to your books is kept in an
edit history.

### What's new

- **Edit a submitted journal entry.** Open it, change the accounts, amounts or date, and
  Save: the accounts are updated to match, with no need to cancel it and enter it again.
- **Edit History.** Every change to an entry, invoice, party or other record is kept, with who
  made it, when, and what each value was before. Open a record and choose View > Edit
  History. The history can't be changed or deleted, for India's audit trail rule.

### Fixes

- **Updating while an AI assistant is connected.** The installer no longer stops with "Error
  opening file for writing: latte-mcp.exe" when Claude, ChatGPT or another assistant has
  Latte Books running. It closes the assistant's connection, which restarts on its next use.

## [0.1.0-beta.6] - 2026-11-16

Assistants connected to Latte Books can now create a payment against a purchase invoice in
one step.

### Fixes

- **Payments for purchase invoices through AI assistants.** Creating a payment that names
  the invoice it pays no longer fails with "Sales Invoice … does not exist" when the
  invoice is a purchase invoice.

## [0.1.0-beta.5] - 2026-11-12

Latte Books now sends an anonymous usage count once a day.

### What's new

- **Anonymous usage counts.** Basic telemetry is sent. No data from the books. Turn it off
  in Settings → System → Advanced.

## [0.1.0-beta.4] - 2026-11-10

Latte Books now updates itself, prepares GSTR-1 and GSTR-3B for the GST portal, handles
the reverse charge, and works with ChatGPT Codex.

### What's new

- **Automatic updates.** Latte Books checks for a new version when it starts and once a
  day. A new version shows at the foot of the sidebar, and **Update and Restart** installs
  it. You can turn this off in Settings → System. If you're on 0.1.0-beta.3 or earlier,
  install this version by hand.
- **One-click GSTR-1 export.** Export your GSTR-1 as a JSON file and upload it on the GST
  portal. Your full return is filled in, so there's nothing to type by hand. Pick a
  month, or a quarter if you file quarterly.
- **GSTR-3B**: the figures you enter on the GST portal, worked out from your invoices,
  with the due date.
- **Reverse charge** for Indian companies, for purchases where you pay the GST yourself,
  like software bought from abroad. For existing companies, go to Settings → GST →
  **Set Up Reverse Charge**. These invoices print as a Self Invoice.
- **ChatGPT Codex** is now in AI Assistants. Connect it once and you can use it in both
  Codex and the ChatGPT desktop app.
- **GST settings tab**: your GSTIN, filing frequency and tax templates in one place.

### Improvements

- Settings is at the foot of the sidebar (Ctrl+,). The sidebar groups are reorganised,
  and a new Tools group holds the setup tools.
- You can change the company name in Settings → General.
- Wide reports scroll sideways instead of cutting off columns.
- Printed reports no longer break GSTINs or amounts across lines.
- GSTR-2 is removed. Input tax credit now comes from the portal's GSTR-2B.

### Fixes

- GSTR-1 now includes invoices from the last day of the period.
- Fixed several GSTR-1 errors: the B2C-Large limit, place of supply, credit notes, and
  the Reverse Charge column.
## [0.1.0-beta.3] - 2026-10-26

Latte now looks and works like Frappe Books on every screen.

### Looks like Frappe Books

- Frappe Books' colours, font, icons and layout on every screen, and **dark mode**
  (System Settings).
- **Search** (Ctrl+K, ⌘K on macOS) with recent items and filters, and a **Shortcuts** window
  listing every keyboard shortcut.
- Messages that close by themselves and offer a next step, such as **Open Folder** after
  an export.

### Forms

- Edit a table row's other fields in a panel beside the form, and see **Linked Entries**
  (Ctrl+L).
- Link fields search as you type, with **Create** to add a new record without leaving
  the form.
- **Make Payment** opens over the invoice and marks it paid when you save.
- Frappe Books' checks before saving, submitting and deleting, such as a warning when an
  item is short of stock.
- Set the **exchange rate** on an invoice in another currency.
- A calendar for dates, a colour picker, attachments, and a barcode box for scanners.

### Printing

- Templates are written in Typst and edited in the **Template Builder**, with a live
  preview. Printouts use fonts that come with Latte, so they look the same on every
  computer.
- New templates for shipments and POS receipts.
- **Convert to Typst** turns a template you made in Frappe Books into one you can edit in
  Latte. The original is kept for Frappe Books.
- **Print** opens your computer's print dialog.
- Print reports, and export any report as JSON.

### Point of sale

- The Modern layout as well as the Classic one, item pictures and groups.
- Coupons, loyalty points, price lists, returns and item enquiries at the till.
- Change a row's rate, discount or quantity at the till, with an on-screen keypad.

### Also

- Lists: pick items and create a quote or invoice from them; filter any list.
- The Import Wizard edits cells in place and lets you fix the rows that failed.
- On Windows, the installer updates an older Latte Books in place, without asking whether
  to uninstall it first.
- Fixed: a new payment could default to the Cash In Hand or Bank Accounts group on a fast
  computer, leaving it out of the cash account and the Cashflow chart.
- Fixed: removing a coupon from an invoice could leave its discounted rate on the row.
- 70 Frappe Books bugs fixed in all, each listed in
  [docs/BOOKS-BUGS.md](https://github.com/bloomsynth/latte-books/blob/main/docs/BOOKS-BUGS.md).

### Installing

The installers aren't signed yet, so your system warns you the first time:

- **Windows** (`.exe`): SmartScreen says "Windows protected your PC". Choose **More info**,
  then **Run anyway**. Latte installs for your user only, without admin rights.
- **macOS** (`.dmg`, Apple Silicon): drag Latte Books to Applications, then right-click it
  and choose **Open**. If macOS says the app is damaged, run
  `xattr -cr "/Applications/Latte Books.app"` in Terminal.
- **Linux**: install the `.deb`, or make the `.AppImage` executable and run it.

Check a download against `SHA256SUMS.txt`, or that it was built from this repository with
`gh attestation verify <file> --repo bloomsynth/latte-books`.

### Known issues

- Frappe Books' own HTML templates don't print directly: convert them to Typst first.
- Exchange rates aren't fetched: set the rate on an invoice in another currency yourself.
- Arabic and Persian are shown left to right.

## [0.1.0-beta.2] - 2026-10-25

- The dashboard draws Frappe Books' charts: cash in and out as shaded areas, profit and
  loss as bars above and below zero, and the top expenses as a donut with the total in
  the middle.

### Installing

The installers aren't signed yet, so your system warns you the first time:

- **Windows** (`.exe`): SmartScreen says "Windows protected your PC". Choose **More info**,
  then **Run anyway**. Latte installs for your user only, without admin rights.
- **macOS** (`.dmg`, Apple Silicon): drag Latte Books to Applications, then right-click it
  and choose **Open**. If macOS says the app is damaged, run
  `xattr -cr "/Applications/Latte Books.app"` in Terminal.
- **Linux**: install the `.deb`, or make the `.AppImage` executable and run it.

Check a download against `SHA256SUMS.txt`, or that it was built from this repository with
`gh attestation verify <file> --repo bloomsynth/latte-books`.

## [0.1.0-beta.1] - 2026-10-24

The first beta: Frappe Books v0.36.0, ported to Rust as a native desktop app.

**Try it on a copy of your company file**, and keep a backup. Latte reads and writes the
same `.books.db` file as Frappe Books, which can still open it afterwards.

### What's in it

- Everything in Frappe Books v0.36.0: sales and purchases, quotes, payments, journal
  entries, returns, inventory with shipments and receipts, point of sale, pricing rules,
  coupons and loyalty points, data import, custom fields, the dashboard, and reports from
  the General Ledger to the Balance Sheet.
- India GST and Switzerland country modules, with GSTR-1 and GSTR-2.
- Printing to PDF with Frappe Books' templates.
- 18 languages, from Frappe Books' community translations.
- 64 Frappe Books bugs fixed, each listed in
  [docs/BOOKS-BUGS.md](https://github.com/bloomsynth/latte-books/blob/main/docs/BOOKS-BUGS.md).
- **Create Demo**, a company with a year of made-up sales, purchases and payments.
- **Dime**: Claude, Codex or Cursor can look things up and draft documents in your books,
  set up in one click from **Set up AI assistants**.

### Installing

The installers aren't signed yet, so your system warns you the first time:

- **Windows** (`.exe`): SmartScreen says "Windows protected your PC". Choose **More info**,
  then **Run anyway**. Latte installs for your user only, without admin rights.
- **macOS** (`.dmg`, Apple Silicon): drag Latte Books to Applications, then right-click it
  and choose **Open**. If macOS says the app is damaged, run
  `xattr -cr "/Applications/Latte Books.app"` in Terminal.
- **Linux**: install the `.deb`, or make the `.AppImage` executable and run it.

Check a download against `SHA256SUMS.txt`, or that it was built from this repository with
`gh attestation verify <file> --repo bloomsynth/latte-books`.

### Known issues

- Arabic and Persian are shown left to right.
- In Hindi and Gujarati, wrapped text can break inside a word.
- Exchange rates aren't fetched: set the rate on an invoice in another currency yourself.
- A GPU is required. Virtual machines and Remote Desktop are untested.
- Not ported: ERPNext sync.
