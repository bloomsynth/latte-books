# Moving your books to Latte Books

**Tools > Import Wizard** asks where your data is:

- **Spreadsheet (CSV):** parties, items or documents, one kind at a time, from a template.
- **Tally:** a whole company from TallyPrime or Tally.ERP 9, from its XML export.

More apps can be added as sources. If yours isn't there, say which one in
[GitHub Discussions](https://github.com/bloomsynth/latte-books/discussions).

## From Tally

The import brings the company as it stood on the day before your books start in Latte
Books, then each voucher from that day on, and checks every balance against the files.

### What comes across

| From Tally | In Latte Books |
| --- | --- |
| Groups | Placed in Latte's chart of accounts (Sundry Debtors under Accounts Receivable, Duties & Taxes under Duties and Taxes, and so on). Your own groups become new group accounts |
| Ledgers | Accounts, with their opening balance in one Opening Entry journal |
| Party ledgers (debtors and creditors) | Customers and suppliers, with address, GSTIN and state |
| Bills still open | Opening sales and purchase invoices, one per bill, so you can receive or pay against them |
| Advances and on-account amounts | Opening payments |
| GST ledgers | The CGST, SGST and IGST accounts |
| Units, stock groups, godowns | Units, item groups, locations |
| Stock items | Items with HSN, GST rate and price, and their stock on hand at the average cost |
| Profit & Loss A/c | Reserves and Surplus, with the profit of the years before |
| Sales and purchase vouchers from the start date on | Sales and purchase invoices, named after the voucher (Sales 12) or its own number (KT/26-27/7) |
| Receipts and payments with a party and a cash or bank ledger | Payments, settling the bills the voucher names |
| Contra and journal vouchers without parties | Journal entries |
| Any other voucher (credit and debit notes, journals with parties) | A journal entry, with each party's part on an invoice or payment of its own, both through Temporary Opening |
| Goods in and out on those vouchers, delivery and receipt notes, stock journals | Stock movements (material receipts and issues) at each godown's location |
| Stock journals moving goods between godowns | Material transfers |
| Physical stock vouchers | A receipt or issue that brings the location to the count |
| Batches, with their manufacturing and expiry dates | Batches, and each item that has them is kept by batch |

Income and expense ledgers start the year at zero, as a new financial year does. If you
start in the middle of a year, this year's income and expenses so far come across too.

An invoice gets your GST templates when the taxes they work out are the same as the
voucher's, so it shows in the GST reports. When they aren't, such as when the voucher
was rounded off, each of the voucher's lines goes on the invoice as it stands, taxes and
rounding included, so the books still match. A sale rounded down can't be written as an
invoice line (an invoice line can't be negative), so it is written the split way. The
review says how many vouchers went which way. Partial payments are turned on when
vouchers settle bills, as bills are often paid in parts.

### What doesn't come across yet

The vouchers before the start date (keep them in Tally for the years before), cost
centres, order vouchers and payroll.

### Steps

1. In Tally, open the company and export two files as **XML (Data Interchange)**:
   - **Masters:** Alt+G > Ledgers (Chart of Accounts), Alt+E > Current, set Type of
     Master to All Masters, then export.
   - **Day Book:** Alt+G > Day Book, Alt+F2 to show every day from the start of the
     books, Alt+E > Current, set Type of Vouchers to All Vouchers, then export.
2. In Latte Books, make a new company for the same country, then open
   **Tools > Import Wizard > Import from Tally** and add both files.
3. Pick the day your books start in Latte Books. The start of a financial year is the
   easiest: balances are brought as they stood on the day before. Leave **Also bring
   each voucher from this day on** ticked to bring the vouchers you entered since.
4. Look at **Review**: where each of your own groups goes, and the notes. Change a
   group's place if it should sit elsewhere.
5. Press **Import**. Everything is written at once, or nothing is if anything fails.

Stock movements don't post to the ledger, as stock doesn't in Tally: Stock In Hand keeps
its opening value, and the items' stock is what changes. If you keep the stock's value in
a ledger under Stock-in-Hand yourself (with accounts not integrated with inventory), that
ledger is the stock's value in the accounts, and the items bring only their quantities
and cost. Goods move at their average cost. Latte Books doesn't let a location's stock go
below nil, so when Tally sent out more than a godown held, the extra is left out and the
review says so.

Batches are turned on when any item has them. Each batch keeps its name, unless two
items have a batch of the same name: then both get the item's name after it, as
`B-101 (Honey Jar 500g)`, since a batch name belongs to one item here. Stock is followed
batch by batch, so each batch holds what it holds in Tally. Stock that Tally kept in an
item's Primary Batch comes across in a batch called Primary Batch. An invoice row of a
batched item names the batch the voucher took it from (the first one, when it took from
several).

### Without exporting

Tally can answer other programs while it runs, so Latte Books can read the company
straight from it:

1. In TallyPrime, press **F1 (Help) > Settings > Connectivity > Client/Server
   configuration**, set **TallyPrime acts as** to **Both**, Enable ODBC to **Yes**, and
   note the port (9000 unless changed). Restart TallyPrime if it asks, then open the
   company.
2. In Latte Books, under **Select the files**, leave the address as `localhost:9000` (or
   type that port, or the address of the computer Tally runs on, such as
   `192.168.1.5:9000`) and press
   **Connect**.
3. Press **Read** beside the company. Latte Books asks Tally for the masters and every
   voucher from the day its books begin to today, the same as the two export files.

Then carry on from step 3 above.

### Checking it

After the import, a table shows every account, party and item with its balance in the
files and in Latte Books, and a tick where they match, on the day of the last voucher
(or the day before your start date, without the vouchers). **Open Trial Balance** shows
the trial balance up to that day, which should match the one in Tally.

Stock is valued at the average cost of what came in, so it can differ a little from
Tally's value if Tally uses another method. The table shows both.

### Feeling at home

F4 to F9 start the same vouchers as in Tally (Contra, Payment, Receipt, Journal, Sales
and Purchase), and the Retro theme looks like the screens you know. See
[KEYBOARD.md](KEYBOARD.md) for every key.
