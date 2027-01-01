<p align="center">
  <img src="docs/images/banner.png" alt="Latte Books: a latte with leaf foam art beside an open ledger with a rising bar chart, coins and a pencil, next to the app's icon" width="100%">
</p>

<p align="center">
  <a href="https://github.com/bloomsynth/latte-books/releases/latest"><img src="https://img.shields.io/github/v/release/bloomsynth/latte-books?include_prereleases&label=release" alt="Latest release"></a>
  <a href="https://github.com/bloomsynth/latte-books/actions/workflows/ci.yml"><img src="https://github.com/bloomsynth/latte-books/actions/workflows/ci.yml/badge.svg" alt="CI"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-AGPL--3.0-blue" alt="License: AGPL-3.0"></a>
  <img src="https://img.shields.io/badge/platforms-Windows_%7C_macOS_%7C_Linux-555" alt="Windows, macOS and Linux">
</p>

<p align="center">
  <strong>Accounting software for the AI era.</strong><br>
  Fast, free and open source, on your own desktop. Track your invoices, expenses and
  profit yourself, or let your AI assistant help.
</p>

<p align="center">
  <a href="https://github.com/bloomsynth/latte-books/releases/latest/download/Latte-Books-Windows-x64-Setup.exe"><img src="https://img.shields.io/badge/Download_for-Windows-0078D4?style=for-the-badge&logo=data:image%2Fsvg%2Bxml;base64,PHN2ZyB4bWxucz0iaHR0cDovL3d3dy53My5vcmcvMjAwMC9zdmciIHZpZXdCb3g9IjAgMCAyNCAyNCI%2BPHBhdGggZmlsbD0id2hpdGUiIGQ9Ik0xIDFoMTAuNXYxMC41SDF6TTEyLjUgMUgyM3YxMC41SDEyLjV6TTEgMTIuNWgxMC41VjIzSDF6TTEyLjUgMTIuNUgyM1YyM0gxMi41eiIvPjwvc3ZnPg%3D%3D" alt="Download for Windows" height="40"></a>
  <a href="https://github.com/bloomsynth/latte-books/releases/latest/download/Latte-Books-macOS-arm64.dmg"><img src="https://img.shields.io/badge/Download_for-macOS-000000?style=for-the-badge&logo=apple&logoColor=white" alt="Download for macOS" height="40"></a>
  <a href="https://github.com/bloomsynth/latte-books/releases/latest/download/Latte-Books-Linux-x86_64.AppImage"><img src="https://img.shields.io/badge/Download_for-Linux-E95420?style=for-the-badge&logo=linux&logoColor=white" alt="Download for Linux" height="40"></a>
</p>

<p align="center">
  <sub>Windows 10 or 11 (x64) · macOS on Apple silicon · Linux x86_64 as an AppImage or a
  <a href="https://github.com/bloomsynth/latte-books/releases/latest/download/Latte-Books-Linux-amd64.deb">.deb</a> ·
  installers aren't signed yet, so see the <a href="https://github.com/bloomsynth/latte-books/releases/latest">release notes</a> on first launch</sub>
</p>

<p align="center">
  <strong>Starts in under a second</strong> &nbsp;·&nbsp; <strong>Uses less memory than a browser tab</strong> &nbsp;·&nbsp; <strong>A 25 MB download</strong>
</p>

<p align="center">
  <img src="docs/images/dashboard.png" alt="The Latte Books dashboard for a made-up coffee roaster: a year of cash in and out, paid and unpaid invoices, monthly profit and loss, with a loss over a January campaign, and a donut of the top expenses" width="100%">
</p>

<p align="center">
  <img src="docs/images/keyboard-entry.png" alt="A sales invoice in the Retro theme, made from the keyboard: F8, the customer typed and picked with Enter, and two item rows filled with Enter between fields" width="100%">
</p>

<p align="center">
  ⭐ <strong>Like Latte Books?</strong> Give it a star with the <strong>Star</strong> button at the
  top of this page. It helps more people find Latte Books, and keeps new features coming.
</p>

## Why Latte Books

- **Built for speed.** Made to be one of the fastest accounting apps you can install.
  Written from scratch in Rust, Latte Books opens in under a second.
- **Built for the keyboard.** Make a whole invoice without the mouse: F8 starts one,
  Enter moves from field to field and row to row, and Ctrl+S saves. Every page, list and
  report has its keys, and Ctrl+/ shows them all.
- **Built for AI.** Ask about your accounts, draft invoices or record a month of bills
  in plain words, from the AI assistant you already use. It saves drafts, and is told to
  ask you before anything is posted to your accounts. Connect one in a click:
  - <img src="docs/images/assistants/claude.svg" alt="" height="14" align="absmiddle"> Claude
  - <picture><source media="(prefers-color-scheme: dark)" srcset="docs/images/assistants/chatgpt-dark.svg"><img src="docs/images/assistants/chatgpt-light.svg" alt="" height="14" align="absmiddle"></picture> ChatGPT Codex
  - <picture><source media="(prefers-color-scheme: dark)" srcset="docs/images/assistants/cursor-dark.svg"><img src="docs/images/assistants/cursor-light.svg" alt="" height="14" align="absmiddle"></picture> Cursor
  - Google Antigravity, VS Code, Hermes, OpenCode, Pi, Zed, or any other that can use apps
    on your computer
- **Complete accounting.** Sales, purchases, payments, inventory, point of sale, GST and
  the reports your accountant asks for, in one app.
- **Your data, on your computer.** Each company is a single file you own. There's no
  account and no cloud, unless you connect an AI assistant.
- **Make it yours.** Four themes, from clean and simple to neon on black, plus Dark Mode.
- **Free and open source.** Nothing to pay for, now or later, under the AGPL.
- **Actively developed.** New features and fixes land every week, and the app updates
  itself in a click: see the [changelog](CHANGELOG.md).

## Built for speed

Latte Books is optimized from the ground up:

- **Opens in under a second,** ready to work.
- **Uses about 18 MB of memory,** less than a single browser tab.
- **A 25 MB download,** under 90 MB once installed.

What makes it this fast:

- **Native code.** Rust compiles straight to machine code, so there's nothing to load or
  warm up.
- **Drawn on the GPU** by [GPUI](https://www.gpui.rs/), the framework behind the Zed
  editor. Long lists and reports draw only the rows on screen, so they scroll smoothly.
- **Lightweight.** The whole app is one small program that uses very little memory.
- **Stays fast as your books grow.** Latte indexes the company file, so opening or saving
  an invoice takes about as long with thousands of invoices as with a few.
- **Offline and private.** Everything runs on your computer, with no server and no
  internet needed, and your data never leaves it.

## Built for the keyboard

Latte Books is made for people who enter a lot of entries. Your hands stay on the
keyboard, from the first field of an invoice to the last row of a report:

| Key | What it does |
| --- | --- |
| **Ctrl+K** | Quick Search: go to any entry, list, report or page by typing its name |
| **F4 to F9** | Start a new entry: F8 a sales invoice, F9 a purchase invoice, F5 and F6 payments, F7 a journal entry, F4 a contra entry |
| **Shift+H** | Hide or show the sidebar; Alt+H shrinks it to its icons, and Alt+S moves through it with the arrows |
| **Ctrl+R** | Repeat the narration of your last entry |
| **Alt+F2** | Set the dates every report opens with |
| **Enter** | Go to the next field, and in a table, fill a row and start the next. Past the last field, Enter saves |
| **Ctrl+S** | Save, or submit a saved entry |
| **PageUp / PageDown** | Step to the newer or older entry, without going back to the list |
| **Esc** | Back, asking first about unsaved changes |

Lists and reports move with the arrows, dialogs answer to Y and N, and every button's
tooltip names its key. You don't have to learn it all at once: press **Ctrl+/** anywhere
to see every shortcut over the page you're on, or open **Keyboard Shortcuts** at the foot
of the sidebar and search it, by what a key does or by the key.

<p align="center">
  <img src="docs/images/keyboard-shortcuts.png" alt="The Keyboard Shortcuts page: a search box, the eight keys to learn first in tiles, the everyday entry keys in one line, and every shortcut grouped by where it works" width="100%">
</p>

Every key, and how they fit together, is in the [keyboard guide](docs/KEYBOARD.md).

## Your accounts, with your AI assistant

Latte Books is made to be worked from an AI assistant as well as by hand. Open
**Tools → AI Assistants** and press **Connect** beside yours:

- <img src="docs/images/assistants/claude.svg" alt="" height="14" align="absmiddle"> Claude Desktop
- <img src="docs/images/assistants/claude.svg" alt="" height="14" align="absmiddle"> Claude Code
- <picture><source media="(prefers-color-scheme: dark)" srcset="docs/images/assistants/chatgpt-dark.svg"><img src="docs/images/assistants/chatgpt-light.svg" alt="" height="14" align="absmiddle"></picture> ChatGPT Codex
- <picture><source media="(prefers-color-scheme: dark)" srcset="docs/images/assistants/cursor-dark.svg"><img src="docs/images/assistants/cursor-light.svg" alt="" height="14" align="absmiddle"></picture> Cursor
- Google Antigravity and VS Code (GitHub Copilot)
- Hermes Agent, OpenCode, Pi and Zed

In the ChatGPT app, use a Codex or Work chat:
ordinary ChatGPT chats can't reach apps on your computer yet.

Using something else? Press **Copy Setup** beside **Another assistant** and paste it into
your assistant's settings for MCP servers.

**To keep everything on your own computer,** use an assistant that runs a model you host,
such as Hermes, OpenCode or Pi with Ollama, LM Studio or any OpenAI-compatible address.
Choose the model in the assistant; Latte Books works the same with any.

Then just ask:

- *"What does Acme owe us, and since when?"*
- *"Invoice Acme for 10 chairs at ₹2,500, with 18% GST."*
- *"Here's a folder of this month's supplier bills. Record them as purchases."*
- *"Run the Profit and Loss for this quarter and tell me what changed."*
- *"What do I need to file in GSTR-3B for October?"*

The assistant works through the app, so it can't do anything you couldn't do yourself.
An invoice with missing details or a journal entry that doesn't balance won't save. New
documents start as drafts, and it's told to ask you before posting anything to your
accounts. Most assistants also ask before they change anything. Hermes, OpenCode and Pi
don't unless you set them to, so check what they've done, above all with a small model.

Latte Books doesn't come with an AI or charge for one. You use the assistant you already
have, and nothing is connected until you press Connect.

## Make it yours

Latte Books comes with four themes. Each one restyles the whole app, its colours, fonts
and corners, not just an accent. Pick one in **Settings → Appearance**: it changes at
once and stays for every company.

<p align="center">
  <img src="docs/images/themes.png" alt="The same dashboard in four themes, side by side in slanted bands: Default in white and gray, Retro in teal and cream, Geek in neon on black and Ledger on cream paper with green and red ink" width="100%">
</p>

<table>
  <tr>
    <td width="50%" valign="top">
      <img src="docs/images/theme-retro.png" alt="Sales Invoices in the Retro theme: a deep teal sidebar and title bar, cream pages and a yellow bar on the current row" width="100%"><br>
      <strong>Retro.</strong> Classic desktop accounting: a deep teal sidebar and title bar,
      cream pages, square corners and a yellow bar on the current row.
    </td>
    <td width="50%" valign="top">
      <img src="docs/images/theme-geek.png" alt="The dashboard in the Geek theme: neon cyan and magenta charts on near-black, in a coding font" width="100%"><br>
      <strong>Geek.</strong> Neon green, cyan and magenta on near-black, all in JetBrains
      Mono, a coding font.
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <img src="docs/images/theme-ledger.png" alt="The Profit and Loss report in the Ledger theme: cream paper, a serif face, ink-green headings and a red margin rule" width="100%"><br>
      <strong>Ledger.</strong> A paper account book: cream pages ruled in pale green, a red
      margin rule, a serif face, and green and red ink.
    </td>
    <td width="50%" valign="top">
      <img src="docs/images/theme-dark.png" alt="The dashboard in the Default theme with Dark Mode on" width="100%"><br>
      <strong>Default, light or dark.</strong> Clean and simple, in Inter. Turn on Dark
      Mode beside the themes to draw it dark.
    </td>
  </tr>
</table>

## Features

- **Sales and purchases:** quotes, invoices, payments, returns and journal entries,
  in any currency
- **Inventory:** items, stock, locations, shipments and purchase receipts
- **Point of sale,** with pricing rules, coupons and loyalty points
- **Reports:** General Ledger, Profit and Loss, Balance Sheet, Trial Balance, Stock
  Ledger and Stock Balance, to print or save as CSV
- **India GST:** GSTR-1 and GSTR-3B by month, or by quarter for QRMP, as the GST portal
  files them, with their due dates. GSTR-1 exports the whole return for the GST portal,
  HSN summary and documents issued included. Purchases under the **reverse charge**, such
  as services bought from abroad, post the GST you owe and the credit you claim, and
  print a self-invoice
- **Edit history:** every change to a record is kept, with who made it, when and what it
  was before, for India's audit trail rule. Submitted journal entries and sales and
  purchase invoices can be altered, as in Tally, and are posted again when saved
- **Charts of accounts** for 12 countries, and a standard one for the rest
- **Print to PDF** with templates you can edit, rendered by [Typst](https://typst.app/)
- **Import from Tally:** ledgers, parties, items, opening balances, open bills, stock
  and the vouchers since, checked against Tally's balances ([how](docs/MIGRATING.md)); or parties, items and
  documents from CSV files
- **17 languages,** with community translations
- **Four themes:** Default (light or dark), Retro, Geek and Ledger
- **Keyboard-first:** function keys for new entries, Enter from field to field, keys for
  every list, report and dialog, and a [keyboard guide](docs/KEYBOARD.md)

## Status

Latte Books is in **beta**: keep a copy of your company file while you try it.

- **Not built yet:** right-to-left layout for Arabic and Persian.
- **Known issues:** exchange rates aren't fetched; in Hindi and Gujarati, wrapped text can
  break inside a word; and a GPU is required (virtual machines and Remote Desktop are
  untested).

What's next is in [docs/PLAN.md](docs/PLAN.md).

## Coming from Frappe Books

Latte Books began as a rebuild of the [Frappe Books](https://github.com/frappe/books)
desktop app, which Frappe has
[retired](https://github.com/frappe/books/issues/1566) for a version that runs in the
browser. It is written from scratch in Rust and keeps Frappe Books' file format, so you
can switch without losing anything:

- **Your files open as they are.** Open your `.books.db` from Frappe Books v0.36.0 and
  carry on, with no export or import, and Frappe Books can still open it afterwards. A
  file last opened by an older version needs opening once in v0.36.0 first.
- **The same accounting, with fixes.** The ledger is checked against Frappe Books, and
  [90 of its bugs are fixed](docs/BOOKS-BUGS.md). Every difference is in
  [docs/DEVIATIONS.md](docs/DEVIATIONS.md).
- **Not carried over:** ERPNext sync.

**And it opens nine times faster, in an eighth of the memory.** Both apps on the same
Windows PC, opening the same company file, with Frappe Books at v0.36.0:

<p align="center">
  <img src="docs/images/benchmarks.svg" alt="Opening a company until the window is ready, played back in real time: Latte Books is ready in 0.8 seconds, Frappe Books in 7.1 seconds, 9 times faster. Memory with a company open: Latte Books 18 MB, Frappe Books 150 MB, 8 times less. Windows installer: Latte Books 25 MB, Frappe Books 76 MB, 3 times smaller." width="100%">
</p>

<details>
<summary><strong>Every measurement</strong></summary>
<br>

| | Latte Books | Frappe Books | |
|---|---|---|---|
| Open a company, until ready | **0.8 s** | 7.1 s | 9× faster |
| Window on screen | **0.5 s** | 4.1 s | 8× faster |
| Memory, as Task Manager shows it | **18 MB** | 150 MB | 8× less |
| Memory committed | **112 MB** | 292 MB | 2.6× less |
| Processes | **1** | 5 | |
| Windows installer | **25 MB** | 76 MB | 3× smaller |
| Installed on disk | **87 MB** | 249 MB | 2.9× smaller |

</details>

How each number was measured, and how to run the tests yourself, is in
[docs/BENCHMARKS.md](docs/BENCHMARKS.md).

## Build from source

You need [rustup](https://rustup.rs/) and a GPU.

```sh
git clone https://github.com/bloomsynth/latte-books
cd latte-books
cargo run -p latte-app
```

Choose **Create Demo** to look around a made-up company. Tests, tools and the project
layout are in [CONTRIBUTING.md](CONTRIBUTING.md).

## Contributing

[Open an issue](https://github.com/bloomsynth/latte-books/issues/new/choose) to say what you
use Latte Books for and what you'd like it to do next: that decides what gets built first.
If you like where it's going, **star the repository** so others can find it.

## License

[AGPL-3.0](LICENSE). Latte Books grew out of Frappe Books by Frappe Technologies and its
contributors, including the volunteers who translated it. It is **not affiliated with
Frappe Technologies**. See [NOTICE](NOTICE).
