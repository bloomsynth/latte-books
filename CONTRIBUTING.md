# Contributing to Latte Books

Thanks for helping keep the Frappe Books desktop app alive. Issues, checks against Frappe
Books and pull requests are all welcome.

## Reporting a problem

[Open an issue](https://github.com/bloomsynth/latte-books/issues/new/choose) and say:

- what you did, what you expected, and what happened instead;
- your OS, and your company's country and language;
- whether Frappe Books v0.36.0 does the same with the same file, if you can check.

Security problems are the exception: report them privately, as [SECURITY.md](SECURITY.md)
describes. Everyone taking part follows the [code of conduct](CODE_OF_CONDUCT.md).

**Never attach your real company file.** It holds your customers, suppliers and accounts.
If a file helps, make one with **Create Demo** or **New Company** and reproduce the problem
there.

## How Latte is ported

Latte ports Frappe Books **v0.36.0** as closely as it can: the same documents, fields, rules,
reports and messages, and the same file format. Before changing behaviour, read the
porting principle in [docs/PLAN.md](docs/PLAN.md).

- **A deliberate difference** from Frappe Books goes in [docs/DEVIATIONS.md](docs/DEVIATIONS.md),
  with why.
- **A Frappe Books bug** isn't copied. Fix it, add a test that fails without the fix, and
  list it in [docs/BOOKS-BUGS.md](docs/BOOKS-BUGS.md) (and in DEVIATIONS). Keep the count in
  the README current.
- **Code comments** name the Frappe Books function or file a piece ports, so the two can be
  read side by side.
- **Docs change with the code**, in the same pull request: the README, PLAN, DEVIATIONS and
  BOOKS-BUGS as they apply.

## Adding a country

A country's tax fields, rules, reports and prints live in a module of their own in
`crates/latte-regional`. [docs/REGIONS.md](docs/REGIONS.md) says how to add one; start
with a [new country issue](https://github.com/bloomsynth/latte-books/issues/new?template=new_country.yml).

## Building and checking

You need [rustup](https://rustup.rs/); `rust-toolchain.toml` pins the Rust version. On
Windows, build from PowerShell or a Developer Command Prompt so the MSVC linker is used.

Before you open a pull request, run what CI runs. CI checks the formatting and clippy on
Windows, macOS and Linux, and runs the tests on Linux:

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

Tests that write make their own company files in the temp folder. Example programs that
write refuse a file whose name doesn't contain "test", so they can't touch a real company by
mistake; keep that rule in any you add.

### Tools

Read a company file from the command line (it is opened read-only):

```sh
cargo run -p latte-db --example dump -- "path/to/company.books.db"
cargo run -p latte-core --example report_test -- "path/to/company.books.db" trial-balance
```

Set up a new company as the setup wizard does (the name must contain "test"):

```sh
cargo run -p latte-core --example setup_test -- "path/to/new test.books.db" India "Acme" "Acme Bank"
```

Make installers with [cargo-packager](https://github.com/crabnebula-dev/cargo-packager).
They land in `target/packages`:

```sh
cargo install cargo-packager --locked
cargo packager --release -p latte-app
```

To try AI assistants from a build, run `cargo build` first so `latte-mcp` sits next to
`latte-books`.

A debug build doesn't check for updates. To try the updater, point it at a `latest.json`
of your own, such as one served from a folder with `python -m http.server`:

```sh
LATTE_UPDATE_ENDPOINT=http://localhost:8000/latest.json cargo run -p latte-app
```

Startup can be timed against Frappe Books as [docs/BENCHMARKS.md](docs/BENCHMARKS.md)
describes. The Phase 0 prototypes are in `spikes`, each with its results.

### Screenshots

The README's and release notes' screenshots show a made-up coffee roaster. To retake
them, make the company, open it in Latte, and capture the window's contents without the
title bar at 1440×820 (2160×1230 at 150% scale):

```sh
cargo run -p latte-core --example screenshot_test -- "path/to/screenshot test.books.db"
```

Save the captures in `docs/images/raw`:

| File | Theme | Screen |
|---|---|---|
| `dashboard.png` | Default | Dashboard |
| `theme-dark.png` | Default, with Dark Mode | Dashboard |
| `theme-retro.png` | Retro | Sales Invoices, with the pointer on the third row |
| `theme-geek.png` | Geek | Dashboard |
| `theme-ledger.png` | Ledger | Profit and Loss |
| `keyboard-shortcuts.png` | Default | Keyboard Shortcuts, opened from Quick Search, with the pointer off the sidebar |
| `keyboard-entry.png` | Retro | A new sales invoice made from the keyboard: F8, a customer, then two item rows (Ethiopia Yirgacheffe × 12, Cold Brew Concentrate × 6) with Enter between fields |
| `sidebar-menus.png` | Default | Dashboard, with the compact sidebar (Alt+H), its Sales menu open and the pointer on Sales Invoices |
| `sidebar-bar.png` | Default | Sales Invoices, with "Compact, with a top bar" picked in Settings → Appearance |

Make `themes.png` from the dashboard in each of the four themes with
`python docs/images/themes.py default.png retro.png geek.png ledger.png`, then frame them
all with `python docs/images/frame.py` (both need Pillow).

The README's speed comparison, `benchmarks.svg`, is drawn by
`python docs/images/benchmarks.py` (needs `pip install fonttools brotli`). Its numbers
come from [docs/BENCHMARKS.md](docs/BENCHMARKS.md): when they change there, change them
at the top of the script and run it again.

### Project layout

| Path | What it holds |
|---|---|
| `crates/latte-schema` | Loads Frappe Books' JSON schemas |
| `crates/latte-db` | SQLite access to `.books.db` files |
| `crates/latte-core` | Accounting rules and reports (no UI) |
| `crates/latte-i18n` | Translations and formatting |
| `crates/latte-templates` | Print templates and the values they read, without Typst |
| `crates/latte-print` | PDF printing with Typst; `latte-books --print-job` lays out jobs from `latte-mcp` |
| `crates/latte-regional` | Country modules (India GST, Switzerland) |
| `crates/latte-ui` | GPUI screens |
| `crates/latte-app` | The `latte-books` executable, its icon and installer settings |
| `crates/latte-mcp` | Dime, Latte's AI layer: the `latte-mcp` server AI assistants run, and their setup |
| `vendor/books` | Files copied unchanged from Frappe Books v0.36.0 |
| `spikes` | Phase 0 prototypes and their results |
| `docs` | The plan, benchmarks, deviations from Frappe Books and the Frappe Books bugs Latte fixes |

## Pull requests

- Keep one change per pull request, with a message that says what it does for someone using
  the app.
- Write commit messages, and pull request titles, as
  [Conventional Commits](https://www.conventionalcommits.org/): `type(scope): summary`,
  for example `fix(payments): let a payment with a write-off be cancelled`. The types are
  `feat`, `fix`, `docs`, `perf`, `refactor`, `test`, `build`, `ci` and `chore`; the scope
  is optional, and is usually a crate or an area of the app. A change that breaks
  existing company files or behaviour gets a `!` after the type, `feat!: …`, and says
  how in the body.
- Include tests for new rules and fixed bugs.
- Pull requests from this repo's own branches also get an automated review, the
  **Claude review** check: green when it finds nothing that should block the merge, red
  with inline comments when it does. Pull requests from forks don't get it (GitHub gives
  them no secrets); a maintainer reviews those.
- Files use LF line endings.

## Making a release

For maintainers. `.github/workflows/release.yml` does the building.

1. Set the version in the root `Cargo.toml`, for example `0.1.0-beta.2`. The app shows it
   in the sidebar, and the installers and `.exe` files carry it.
2. Give it a section in [CHANGELOG.md](CHANGELOG.md), `## [0.1.0-beta.2] - 2026-11-01`,
   saying what changed for someone using the app, in the format the top of the changelog
   sets out. That section becomes the release notes.
3. To try the build first, run **Actions → Release → Run workflow**. It makes the
   installers for each system and keeps them as the run's artifacts, without releasing.
4. Commit, then tag and push: `git tag v0.1.0-beta.2 && git push origin v0.1.0-beta.2`. The
   tag must match `Cargo.toml`, or the workflow stops.

   Or, with the commit on main, release without a tag of your own, from github.com or the
   GitHub app on a phone: **Actions → Release → Run workflow** on `main`, with **Tag main
   with Cargo.toml's version and make a draft release** ticked. It checks the tag doesn't
   exist yet and the changelog has the version's section, builds the installers, then tags
   the commit it built, `v` and the version, and makes the same draft release.
5. The workflow makes a **draft** release with the installers, `SHA256SUMS.txt` and build
   attestations. It's never marked as a pre-release, even for a beta, since the README's
   download buttons link to the latest release, which skips pre-releases. Download an
   installer, try it, then publish the draft.
6. Publishing it is what offers the update: the app reads `latest.json` from the latest
   release. The workflow signs the update files with the `CARGO_PACKAGER_SIGN_PRIVATE_KEY`
   and `CARGO_PACKAGER_SIGN_PRIVATE_KEY_PASSWORD` secrets, whose public key is in
   `crates/latte-ui/src/updater.rs`. A tag without them stops the workflow; a run by hand
   only warns. Keep the private key backed up: installs can only verify updates signed
   with it.

By contributing you agree that your work is licensed under the
[AGPL-3.0](LICENSE), like the rest of Latte Books.
