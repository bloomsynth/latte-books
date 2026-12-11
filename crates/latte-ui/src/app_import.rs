//! Importing another accounting app's books: export the files there, pick them and the
//! day the books start here, look over where everything goes, import, and compare every
//! balance with the source. The work is done by `latte_core::migrate`.

use std::time::Duration;

use jiff::civil::Date;

use crate::books::{Text as _, gray};
use crate::link::{LinkInput, LinkOption, LinkPicked};
use crate::widgets::{Button, error_message, loading, page_header, small_input};
use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::component::*;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::widgets::check_box;

use latte_core::migrate::books::{Amount, SourceBooks};
use latte_core::migrate::plan::{self, Level, Options, Places, Plan};
use latte_core::migrate::reconcile::{self, Report};
use latte_core::migrate::{Source, apply, live};
use latte_core::views::sidebar::Route;

use crate::i18n::t;
use crate::session::Shared;
use crate::{Nav, Navigate};

pub struct AppImport {
    session: Shared,
    source: Source,
    books: Option<SourceBooks>,
    files: Vec<String>,
    cutover_input: Entity<InputState>,
    cutover: Option<Date>,
    /// The address of the app running on this computer, to read the books from it.
    live_input: Entity<InputState>,
    /// The companies open in it, once connected.
    live_companies: Vec<live::Company>,
    /// Waiting for it to answer.
    live_busy: bool,
    /// Whether the vouchers from the start date on come across too.
    history: bool,
    /// Groups the user moved, and where to.
    places: Places,
    plan: Option<Plan>,
    /// A picker for each group the user may move.
    place_inputs: Vec<(String, Entity<LinkInput>)>,
    importing: bool,
    report: Option<Report>,
    error: Option<String>,
    focus: FocusHandle,
    _subscriptions: Vec<Subscription>,
    _place_subscriptions: Vec<Subscription>,
}

impl EventEmitter<Navigate> for AppImport {}

/// The first day of the financial year that today is in: where most people start.
fn year_start_today(session: &Shared) -> Date {
    let s = session.borrow();
    let start = match latte_core::models::helpers::single_value(
        &s.fyo,
        "AccountingSettings",
        "fiscalYearStart",
    ) {
        Some(latte_db::DocValue::Date(d)) => d.to_string().get(..10).and_then(|d| d.parse().ok()),
        _ => None,
    }
    .unwrap_or(Date::constant(2000, 4, 1));
    latte_core::migrate::balances::financial_year_start(latte_core::setup::today(), start)
}

impl AppImport {
    pub fn new(
        session: Shared,
        source: Source,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let cutover = year_start_today(&session);
        let cutover_input = cx.new(|cx| {
            let mut state = InputState::new(window, cx).placeholder("YYYY-MM-DD");
            state.set_value(cutover.to_string(), window, cx);
            state
        });
        let live_input = cx.new(|cx| {
            let mut state = InputState::new(window, cx).placeholder("localhost:9000");
            state.set_value("localhost:9000", window, cx);
            state
        });
        let subscriptions = vec![cx.subscribe_in(
            &cutover_input,
            window,
            |this, state, event: &InputEvent, window, cx| {
                if matches!(event, InputEvent::Blur | InputEvent::PressEnter { .. }) {
                    let text = state.read(cx).value().to_string();
                    this.set_cutover(&text, window, cx);
                }
            },
        )];
        Self {
            session,
            source,
            books: None,
            files: Vec::new(),
            cutover_input,
            cutover: Some(cutover),
            live_input,
            live_companies: Vec::new(),
            live_busy: false,
            history: true,
            places: Places::default(),
            plan: None,
            place_inputs: Vec::new(),
            importing: false,
            report: None,
            error: None,
            focus: cx.focus_handle(),
            _subscriptions: subscriptions,
            _place_subscriptions: Vec::new(),
        }
    }

    fn select_files(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let paths = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: true,
            prompt: Some(t("Select Files").into()),
        });
        cx.spawn_in(window, async move |this, cx| {
            let Ok(Ok(Some(paths))) = paths.await else {
                return;
            };
            let files: Vec<(String, std::io::Result<Vec<u8>>)> = paths
                .iter()
                .map(|p| {
                    let name = p.file_name().map_or_else(
                        || p.display().to_string(),
                        |n| n.to_string_lossy().into_owned(),
                    );
                    (name, std::fs::read(p))
                })
                .collect();
            this.update_in(cx, |this, window, cx| this.load_files(files, window, cx))
                .ok();
        })
        .detach();
    }

    /// Reads the files into the books, with any read before.
    fn load_files(
        &mut self,
        files: Vec<(String, std::io::Result<Vec<u8>>)>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let mut books = self.books.take().unwrap_or_default();
        for (name, bytes) in files {
            match bytes {
                Ok(bytes) => {
                    books.read(&bytes);
                    if !self.files.contains(&name) {
                        self.files.push(name);
                    }
                }
                Err(e) => self.error = Some(format!("{name}: {e}")),
            }
        }
        if books.ledgers.is_empty() && books.vouchers.is_empty() {
            self.error = Some(t(
                "No ledgers or vouchers were found. Export the files as XML (Data Interchange), as the steps say.",
            ));
            self.files.clear();
            self.books = None;
        } else {
            self.error = None;
            self.books = Some(books);
        }
        self.report = None;
        self.replan(window, cx);
    }

    /// Asks the app running here which companies are open in it.
    fn connect(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.live_busy {
            return;
        }
        let address = live::address(&self.live_input.read(cx).value());
        self.live_busy = true;
        self.error = None;
        cx.notify();
        cx.spawn_in(window, async move |this, cx| {
            let request = address.clone();
            let answer = cx
                .background_executor()
                .spawn(async move { post(&request, live::companies_request()) })
                .await;
            this.update(cx, |this, cx| {
                this.live_busy = false;
                match answer {
                    Ok(answer) => {
                        this.live_companies = live::companies(&answer);
                        if this.live_companies.is_empty() {
                            this.error = Some(t(
                                "Tally answered, but no company is open in it. Open the company there, then connect again.",
                            ));
                        }
                    }
                    Err(e) => {
                        this.error = Some(format!(
                            "{} {address} ({e}). {}",
                            t("Couldn't reach Tally at"),
                            t("Is TallyPrime open? In TallyPrime, press F1 (Help) > Settings > Connectivity > Client/Server configuration, set it to act as Both with ODBC on, check the port, then connect again.")
                        ))
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// Reads a company's masters and vouchers from the app running here, in place of
    /// the files.
    fn read_company(
        &mut self,
        company: live::Company,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.live_busy {
            return;
        }
        let address = live::address(&self.live_input.read(cx).value());
        let to = latte_core::setup::today();
        let from = company
            .books_from
            .unwrap_or_else(|| Date::constant(1990, 4, 1))
            .min(to);
        self.live_busy = true;
        self.error = None;
        cx.notify();
        cx.spawn_in(window, async move |this, cx| {
            let name = company.name.clone();
            let answers = cx
                .background_executor()
                .spawn(async move {
                    let masters = post(&address, live::masters_request(&name))?;
                    let day_book = post(&address, live::day_book_request(&name, from, to))?;
                    Ok::<_, String>((masters, day_book))
                })
                .await;
            this.update_in(cx, |this, window, cx| {
                this.live_busy = false;
                let (masters, day_book) = match answers {
                    Ok(answers) => answers,
                    Err(e) => {
                        this.error = Some(format!("{} {e}", t("Tally stopped answering:")));
                        cx.notify();
                        return;
                    }
                };
                if let Some(e) = live::error(&masters).or_else(|| live::error(&day_book)) {
                    this.error = Some(format!("{} {e}", t("Tally said:")));
                    cx.notify();
                    return;
                }
                this.books = None;
                this.files.clear();
                this.load_files(
                    vec![
                        (format!("{} ({})", company.name, t("masters")), Ok(masters)),
                        (
                            format!("{} ({})", company.name, t("vouchers")),
                            Ok(day_book),
                        ),
                    ],
                    window,
                    cx,
                );
                if let Some(books) = &mut this.books {
                    books.company = Some(company.name.clone());
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn clear_files(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.books = None;
        self.files.clear();
        self.report = None;
        self.replan(window, cx);
    }

    fn set_cutover(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        let date = text.trim().parse::<Date>().ok();
        if date == self.cutover {
            return;
        }
        self.cutover = date;
        if date.is_none() {
            self.error = Some(t("Enter the start date as YYYY-MM-DD, such as 2027-04-01."));
        } else if self.error.as_deref().is_some_and(|e| e.contains("YYYY")) {
            self.error = None;
        }
        self.replan(window, cx);
    }

    /// Plans the import again, after the files, the date or a group's place changed.
    fn replan(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.plan = match (&self.books, self.cutover) {
            (Some(books), Some(cutover)) => {
                let options = Options {
                    cutover,
                    places: self.places.clone(),
                    history: self.history,
                };
                Some(plan::plan(&self.session.borrow().fyo, books, &options))
            }
            _ => None,
        };
        self.make_place_inputs(window, cx);
        cx.notify();
    }

    /// A picker for each group that is the company's own or should be looked at.
    fn make_place_inputs(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(plan) = &self.plan else {
            self.place_inputs.clear();
            self._place_subscriptions.clear();
            return;
        };
        let options: Vec<LinkOption> = plan::accounts(&self.session.borrow().fyo)
            .into_values()
            .filter(|a| a.is_group)
            .map(|a| LinkOption {
                value: a.name.clone().into(),
                label: a.name.into(),
            })
            .collect();
        // The picker sets the place of a predefined group, and the parent of the company's own.
        let groups: Vec<(String, String)> = plan
            .groups
            .iter()
            .filter(|g| g.review || !g.predefined)
            .map(|g| (g.group.clone(), g.under.clone()))
            .collect();
        let same = groups.len() == self.place_inputs.len()
            && groups
                .iter()
                .zip(&self.place_inputs)
                .all(|((g, _), (h, _))| g == h);
        if !same {
            self.place_inputs.clear();
            self._place_subscriptions.clear();
            for (group, _) in &groups {
                let input =
                    cx.new(|cx| LinkInput::new(options.clone(), t("Account"), window, cx).small());
                let name = group.clone();
                self._place_subscriptions.push(cx.subscribe_in(
                    &input,
                    window,
                    move |this, _, event: &LinkPicked, window, cx| {
                        this.places.insert(name.clone(), event.0.to_string());
                        this.replan(window, cx);
                    },
                ));
                self.place_inputs.push((group.clone(), input));
            }
        }
        for ((_, account), (_, input)) in groups.iter().zip(&self.place_inputs) {
            input.update(cx, |input, cx| {
                input.set_value(Some(account.clone().into()), window, cx)
            });
        }
    }

    fn import(&mut self, cx: &mut Context<Self>) {
        if self.importing || self.report.is_some() || self.plan.is_none() {
            return;
        }
        self.importing = true;
        cx.notify();
        cx.spawn(async move |this, cx| {
            // A frame for the loader before the work, which is one transaction.
            cx.background_executor()
                .timer(Duration::from_millis(50))
                .await;
            this.update(cx, |this, cx| {
                let Some(plan) = &this.plan else {
                    return;
                };
                let result = {
                    let mut s = this.session.borrow_mut();
                    apply::apply(&mut s.fyo, plan, &mut |_, _| {})
                };
                match result {
                    Ok(_) => {
                        let s = this.session.borrow();
                        this.report = Some(reconcile::reconcile(&s.fyo, plan));
                    }
                    Err(e) => this.error = Some(format!("{} {e}", t("Nothing was imported:"))),
                }
                this.importing = false;
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// The day the report checks balances on: the last voucher's, when they were brought,
    /// else the opening date.
    fn checked_on(&self) -> Option<Date> {
        let plan = self.plan.as_ref()?;
        plan.history.until.or(plan.opening_date)
    }

    /// The Trial Balance up to the day checked, with the company opened again so the
    /// sidebar shows what the import turned on (inventory).
    fn open_trial_balance(&mut self, cx: &mut Context<Self>) {
        let (Some(opening), Some(date)) = (
            self.plan.as_ref().and_then(|p| p.opening_date),
            self.checked_on(),
        ) else {
            return;
        };
        let from = year_start_today(&self.session).min(opening);
        let from = latte_core::migrate::balances::financial_year_start(opening, from);
        cx.emit(Navigate(Nav::Reopen(Route::FilteredReport {
            name: "trial-balance".into(),
            filters: vec![
                ("fromDate".into(), from.to_string()),
                ("toDate".into(), date.to_string()),
            ],
        })));
    }

    fn use_retro_theme(&mut self, cx: &mut Context<Self>) {
        crate::theme::choose(crate::theme::ThemeId::Retro, cx);
        cx.notify();
    }

    fn money(&self, amount: Amount) -> String {
        let s = self.session.borrow();
        s.fyo
            .pesa()
            .from_f64(amount as f64 / 100.0)
            .map(|m| s.formatter.currency(&m))
            .unwrap_or_else(|_| plan::money(amount))
    }
}

fn heading(text: String) -> Div {
    div()
        .text_14()
        .font_weight(FontWeight::SEMIBOLD)
        .child(text)
}

fn quiet(text: impl Into<SharedString>) -> Div {
    div()
        .text_13()
        .text_color(crate::books::pick(gray(700), crate::books::raw_gray(300)))
        .child(text.into())
}

fn section() -> Div {
    div()
        .v_flex()
        .gap_3()
        .p_4()
        .border_1()
        .border_color(gray(200))
        .rounded(crate::books::radius_lg())
}

/// A table row of cells with set widths; the first takes the rest.
fn row(cells: Vec<(SharedString, f32)>, header: bool, flag: Option<bool>) -> Div {
    let mut row = div()
        .h_flex()
        .w_full()
        .min_h(px(28.))
        .px_2()
        .gap_2()
        .text_13()
        .border_b_1()
        .border_color(gray(100));
    if header {
        row = row
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(crate::books::pick(gray(700), crate::books::raw_gray(300)));
    }
    if flag == Some(false) {
        row = row.text_color(crate::books::color("red", 500));
    }
    for (i, (text, width)) in cells.into_iter().enumerate() {
        let cell = div().truncate().child(text);
        row = row.child(if i == 0 {
            cell.flex_1().min_w_0()
        } else {
            cell.w(px(width)).flex_none().text_right()
        });
    }
    row
}

impl AppImport {
    fn render_export(&self) -> Div {
        let mut out = section().child(heading(format!(
            "1. {} {}",
            t("Export from"),
            self.source.label
        )));
        for file in self.source.files {
            let mut steps = div().v_flex().gap_1();
            for (i, step) in file.steps.iter().enumerate() {
                steps = steps.child(quiet(format!("{}. {}", i + 1, t(step))));
            }
            out = out.child(
                div()
                    .v_flex()
                    .gap_1()
                    .child(
                        div()
                            .text_13()
                            .font_weight(FontWeight::MEDIUM)
                            .child(format!("{} ({})", t(file.title), file.default_name)),
                    )
                    .child(steps),
            );
        }
        out
    }

    fn render_files(&self, cx: &mut Context<Self>) -> Div {
        let mut out = section().child(heading(format!("2. {}", t("Select the files"))));
        let buttons = div()
            .h_flex()
            .gap_2()
            .child(
                Button::new("select-files")
                    .primary()
                    .focusable()
                    .label(if self.files.is_empty() {
                        t("Select Files")
                    } else {
                        t("Add Files")
                    })
                    .disabled(self.importing || self.report.is_some())
                    .on_click(cx.listener(|this, _, window, cx| this.select_files(window, cx))),
            )
            .when(!self.files.is_empty() && self.report.is_none(), |d| {
                d.child(
                    Button::new("clear-files")
                        .focusable()
                        .label(t("Clear"))
                        .on_click(cx.listener(|this, _, window, cx| this.clear_files(window, cx))),
                )
            });
        out = out.child(buttons);
        if self.source.live && self.report.is_none() {
            out = out.child(self.render_live(cx));
        }
        if let Some(books) = &self.books {
            out = out.child(quiet(self.files.join(", ")));
            let last = books.vouchers.iter().filter_map(|v| v.date).max();
            let first = books.vouchers.iter().filter_map(|v| v.date).min();
            let mut found = format!(
                "{}: {} {}, {} {}, {} {}, {} {}",
                books.company.clone().unwrap_or_else(|| t("Company")),
                books.groups.len(),
                t("groups"),
                books.ledgers.len(),
                t("ledgers"),
                books.items.len(),
                t("stock items"),
                books.vouchers.len(),
                t("vouchers"),
            );
            if let (Some(first), Some(last)) = (first, last) {
                found.push_str(&format!(" ({first} {} {last})", t("to")));
            }
            out = out.child(div().text_13().child(found));
            if books.vouchers.is_empty() {
                out = out.child(quiet(t(
                    "No Day Book yet: without it, balances are those the books began with.",
                )));
            }
        }
        out
    }

    /// Reading the books from the app while it runs, in place of the files.
    fn render_live(&self, cx: &mut Context<Self>) -> Div {
        let mut out = div()
            .v_flex()
            .gap_2()
            .pt_2()
            .child(div().text_13().child(t(
                "Or read them from Tally running on this computer or your network, with no export:",
            )))
            .child(
                div()
                    .h_flex()
                    .gap_2()
                    .child(div().w(px(200.)).child(small_input(&self.live_input)))
                    .child(
                        Button::new("connect")
                            .focusable()
                            .label(if self.live_busy {
                                t("Waiting for Tally…")
                            } else {
                                t("Connect")
                            })
                            .disabled(self.live_busy || self.importing)
                            .on_click(cx.listener(|this, _, window, cx| this.connect(window, cx))),
                    ),
            );
        if !self.live_companies.is_empty() {
            let mut companies = div().h_flex().flex_wrap().gap_2();
            for (i, company) in self.live_companies.iter().enumerate() {
                let chosen = company.clone();
                companies = companies.child(
                    Button::new(("live-company", i))
                        .focusable()
                        .label(format!("{} {}", t("Read"), company.name))
                        .disabled(self.live_busy || self.importing)
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.read_company(chosen.clone(), window, cx)
                        })),
                );
            }
            out = out.child(companies);
        }
        out
    }

    fn render_cutover(&self, cx: &mut Context<Self>) -> Div {
        let mut out = section()
            .child(heading(format!("3. {}", t("The day your books start in Latte Books"))))
            .child(div().w(px(160.)).child(small_input(&self.cutover_input)))
            .child(quiet(t(
                "Balances, open bills and stock are brought as they stood at the end of the day before. The start of a financial year is the easiest day to switch on.",
            )));
        if let Some(last) = self
            .books
            .as_ref()
            .and_then(|b| b.vouchers.iter().filter_map(|v| v.date).max())
            && let Some(cutover) = self.cutover
            && last < cutover.yesterday().unwrap_or(cutover)
        {
            out = out.child(quiet(format!(
                "{} {last}. {}",
                t("The last voucher in the files is dated"),
                t("Export the Day Book again if vouchers after it are missing.")
            )));
        }
        let later = self.books.as_ref().map_or(0, |b| {
            b.vouchers
                .iter()
                .filter(|v| self.cutover.is_some_and(|c| v.date.is_some_and(|d| d >= c)))
                .count()
        });
        if later > 0 {
            let history = self.history;
            out = out.child(
                div()
                    .id("bring-vouchers")
                    .h_flex()
                    .gap_2()
                    .cursor_pointer()
                    .text_13()
                    .child(check_box(history))
                    .child(format!(
                        "{} ({later})",
                        t("Also bring each voucher from this day on, as an invoice, payment or journal entry")
                    ))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.history = !history;
                        this.replan(window, cx);
                    })),
            );
        }
        out
    }

    fn render_review(&self, plan: &Plan) -> Div {
        let mut out = section().child(heading(format!("4. {}", t("Review"))));
        let counts: Vec<String> = plan
            .counts()
            .into_iter()
            .filter(|(_, n)| *n > 0)
            .map(|(what, n)| format!("{n} {}", t(what)))
            .collect();
        out = out.child(div().text_13().child(format!(
            "{} {}",
            t("Will make:"),
            counts.join(", ")
        )));
        if !self.place_inputs.is_empty() {
            let mut groups = div().v_flex().gap_1().child(row(
                vec![(t("Group").into(), 0.), (t("Goes under").into(), 240.)],
                true,
                None,
            ));
            for (group, input) in &self.place_inputs {
                let new = plan.groups.iter().any(|g| &g.group == group && g.new);
                let label = if new {
                    format!("{group} ({})", t("new group"))
                } else {
                    group.clone()
                };
                groups = groups.child(
                    div()
                        .h_flex()
                        .px_2()
                        .gap_2()
                        .text_13()
                        .child(div().flex_1().min_w_0().truncate().child(label))
                        .child(div().w(px(240.)).flex_none().child(input.clone())),
                );
            }
            out = out.child(groups);
        }
        let mut notes: Vec<_> = plan.notes.iter().collect();
        notes.sort_by_key(|n| n.level != Level::Warning);
        for note in notes {
            let text = note.text.clone();
            out = out.child(match note.level {
                Level::Warning => div()
                    .text_13()
                    .text_color(crate::books::color("orange", 600))
                    .child(text),
                Level::Info => quiet(text),
            });
        }
        out
    }

    fn render_report(&self, report: &Report, cx: &mut Context<Self>) -> Div {
        let matches = report.matches();
        let differing = report.accounts.iter().filter(|l| !l.matches()).count()
            + report.parties.iter().filter(|l| !l.matches()).count()
            + report.stock.iter().filter(|l| !l.matches()).count();
        let date = self.checked_on().map(|d| d.to_string()).unwrap_or_default();
        let summary = if matches {
            format!("{} {date}.", t("Every balance matches the source on"))
        } else {
            format!(
                "{differing} {}",
                t("lines differ from the source; they are marked in red.")
            )
        };
        let mut out = section()
            .child(heading(t("Imported")))
            .child(
                div()
                    .text_14()
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(if matches {
                        crate::books::color("green", 600)
                    } else {
                        crate::books::color("red", 500)
                    })
                    .child(summary),
            )
            .child(
                div()
                    .h_flex()
                    .gap_2()
                    .child(
                        Button::new("open-trial-balance")
                            .primary()
                            .focusable()
                            .label(t("Open Trial Balance"))
                            .on_click(cx.listener(|this, _, _, cx| this.open_trial_balance(cx))),
                    )
                    .when(crate::theme::current() != crate::theme::ThemeId::Retro, |d| {
                        d.child(
                            Button::new("use-retro")
                                .focusable()
                                .label(t("Use the Retro theme"))
                                .on_click(cx.listener(|this, _, _, cx| this.use_retro_theme(cx))),
                        )
                    }),
            )
            .child(quiet(t(
                "F4 to F9 start the same vouchers you know: Contra, Payment, Receipt, Journal, Sales and Purchase. Ctrl+/ shows every key.",
            )));

        let widths = [140., 140., 24.];
        let header = |first: &str| {
            row(
                vec![
                    (t(first).into(), 0.),
                    (t("Source").into(), widths[0]),
                    (t("Latte Books").into(), widths[1]),
                    ("".into(), widths[2]),
                ],
                true,
                None,
            )
        };
        let tick = |ok: bool| SharedString::from(if ok { "✓" } else { "✗" });
        let mut accounts = div().v_flex().child(header("Account"));
        for line in &report.accounts {
            let name = if line.sources.is_empty() {
                line.name.clone()
            } else {
                format!("{} ({})", line.name, line.sources.join(", "))
            };
            accounts = accounts.child(row(
                vec![
                    (name.into(), 0.),
                    (self.money(line.expected).into(), widths[0]),
                    (self.money(line.actual).into(), widths[1]),
                    (tick(line.matches()), widths[2]),
                ],
                false,
                Some(line.matches()),
            ));
        }
        let (ed, ec, ad, ac) = report.totals();
        for (label, expected, actual) in [(t("Total debit"), ed, ad), (t("Total credit"), ec, ac)] {
            accounts = accounts.child(row(
                vec![
                    (label.into(), 0.),
                    (self.money(expected).into(), widths[0]),
                    (self.money(actual).into(), widths[1]),
                    (tick(expected == actual), widths[2]),
                ],
                true,
                None,
            ));
        }
        out = out.child(accounts);
        if !report.parties.is_empty() {
            let mut parties = div().v_flex().child(header("Party"));
            for line in &report.parties {
                parties = parties.child(row(
                    vec![
                        (line.name.clone().into(), 0.),
                        (self.money(line.expected).into(), widths[0]),
                        (self.money(line.actual).into(), widths[1]),
                        (tick(line.matches()), widths[2]),
                    ],
                    false,
                    Some(line.matches()),
                ));
            }
            out = out.child(parties);
        }
        if !report.stock.is_empty() {
            let mut stock = div().v_flex();
            if let Some(plan) = &self.plan
                && plan.history.until.is_some()
                && let Some(opening) = plan.opening_date
            {
                stock = stock.child(quiet(format!(
                    "{} {opening}. {}",
                    t("Stock as it stood on"),
                    t("The vouchers' goods don't move stock in Latte Books yet.")
                )));
            }
            stock = stock.child(header("Item"));
            for line in &report.stock {
                stock = stock.child(row(
                    vec![
                        (line.item.clone().into(), 0.),
                        (
                            format!(
                                "{} · {}",
                                line.expected_quantity,
                                self.money(line.expected_value)
                            )
                            .into(),
                            widths[0],
                        ),
                        (
                            format!(
                                "{} · {}",
                                line.actual_quantity,
                                self.money(line.actual_value)
                            )
                            .into(),
                            widths[1],
                        ),
                        (tick(line.matches()), widths[2]),
                    ],
                    false,
                    Some(line.matches()),
                ));
            }
            out = out.child(stock);
        }
        out
    }
}

impl Render for AppImport {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let can_import = self.plan.is_some() && self.report.is_none() && !self.importing;
        let header = page_header(format!("{} {}", t("Import from"), self.source.label), cx).child(
            div().h_flex().gap_2().when(can_import, |d| {
                d.child(
                    Button::new("import")
                        .primary()
                        .focusable()
                        .label(t("Import"))
                        .on_click(cx.listener(|this, _, _, cx| this.import(cx))),
                )
            }),
        );
        let mut body = div()
            .id("app-import")
            .v_flex()
            .flex_1()
            .overflow_y_scroll()
            .p_4()
            .gap_4()
            .max_w(px(960.));
        if let Some(error) = &self.error {
            body = body.child(error_message(error.clone(), cx));
        }
        if let Some(report) = &self.report {
            body = body.child(self.render_report(report, cx));
        }
        if self.report.is_none() {
            body = body
                .child(self.render_export())
                .child(self.render_files(cx))
                .child(self.render_cutover(cx));
        }
        if let Some(plan) = &self.plan
            && self.report.is_none()
        {
            body = body.child(self.render_review(plan)).child(
                div().h_flex().child(
                    Button::new("import-bottom")
                        .primary()
                        .focusable()
                        .label(t("Import"))
                        .disabled(!can_import)
                        .on_click(cx.listener(|this, _, _, cx| this.import(cx))),
                ),
            );
        }
        div()
            .v_flex()
            .size_full()
            .track_focus(&self.focus)
            .child(header)
            .child(body)
            .when(self.importing, |d| {
                d.child(loading(t("Importing…"), 0.5, window))
            })
    }
}

impl Focusable for AppImport {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

/// Sends a request to the app running here and returns its answer.
fn post(address: &str, body: String) -> Result<Vec<u8>, String> {
    let response = reqwest::blocking::Client::builder()
        .no_proxy()
        .connect_timeout(Duration::from_secs(5))
        .timeout(Duration::from_secs(600))
        .build()
        .map_err(|e| e.to_string())?
        .post(address)
        .header("content-type", "text/xml; charset=utf-8")
        .body(body)
        .send()
        .map_err(|e| e.to_string())?;
    if !response.status().is_success() {
        return Err(response.status().to_string());
    }
    response
        .bytes()
        .map(|b| b.to_vec())
        .map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::post;
    use std::io::{Read as _, Write as _};

    #[test]
    fn posts_a_request_and_reads_the_answer() {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let address = format!("http://{}", listener.local_addr().unwrap());
        let server = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut request = Vec::new();
            let mut buffer = [0u8; 4096];
            // Read until the whole body has come.
            loop {
                let n = stream.read(&mut buffer).unwrap();
                request.extend_from_slice(&buffer[..n]);
                let text = String::from_utf8_lossy(&request);
                if let Some(end) = text.find("\r\n\r\n") {
                    let length: usize = text
                        .lines()
                        .find_map(|l| {
                            l.to_lowercase()
                                .strip_prefix("content-length:")
                                .map(|v| v.trim().parse().unwrap())
                        })
                        .unwrap_or(0);
                    if request.len() >= end + 4 + length {
                        break;
                    }
                }
                if n == 0 {
                    break;
                }
            }
            let body = "<ENVELOPE><COMPANY NAME=\"Kaveri\"/></ENVELOPE>";
            write!(
                stream,
                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            )
            .unwrap();
            String::from_utf8_lossy(&request).into_owned()
        });
        let answer = post(&address, "<ENVELOPE/>".into()).unwrap();
        let request = server.join().unwrap();
        assert!(request.starts_with("POST "));
        assert!(request.ends_with("<ENVELOPE/>"));
        let companies = latte_core::migrate::live::companies(&answer);
        assert_eq!(companies.len(), 1);
        assert_eq!(companies[0].name, "Kaveri");
    }

    #[test]
    fn says_when_nothing_answers() {
        // A port nothing listens on.
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let address = format!("http://{}", listener.local_addr().unwrap());
        drop(listener);
        assert!(post(&address, String::new()).is_err());
    }
}
