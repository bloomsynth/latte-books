//! Setting up a new company: `src/pages/SetupWizard/SetupWizard.vue` and the `SetupWizard`
//! schema @ v0.36.0.
//!
//! The company is saved as `<Company Name>.books.db` in `Documents\Latte Books`, as Books
//! saves it in `Documents\Frappe Books`.
//!
//! Differences from Books:
//! - Dates are typed as YYYY-MM-DD, or picked in the calendar of `date_picker.rs`,
//!   which a click on the field or Alt+↓ opens. A line under them says what they are.
//! - The fiscal year is filled in before a country is picked: the calendar year, until the
//!   country gives its own.
//! - When a file of that name exists, a new file with the time in its name is made. Books
//!   asks whether to overwrite the existing file.
//! - A Theme section picks the app's theme, as Settings' Appearance tab does.
//! - Esc cancels, as the Cancel button does, asking first once anything has been filled.
//! - Full Name and Email are optional: nothing in the books reads them. An email given is
//!   still checked.

use std::collections::HashMap;
use std::path::PathBuf;

use crate::books::{self, Text as _, black, gray, white};
use crate::widgets::{
    Button, DialogButton, Kind as DialogKind, control_frame, dialog, mandatory_mark,
};
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::*;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::i18n::t;
use jiff::civil::Date;
use latte_core::setup::{self, COA_LIST, SetupWizardOptions};

use crate::attach_image;
use crate::date_picker::{DatePicked, DatePicker, PickerClosed, anchored_picker, opens_picker};
use crate::link::{LinkInput, LinkOption, LinkPicked};
use crate::session;
use crate::widgets::{error_message, field_label};

pub enum SetUp {
    Done(PathBuf),
    Back,
}

const TEXT_FIELDS: [(&str, &str, &str); 4] = [
    ("companyName", "Company Name", "Company Name"),
    ("fullname", "Full Name", "John Doe"),
    ("email", "Email", "john@doe.com"),
    ("bankName", "Bank Name", "Prime Bank"),
];

/// The text fields that may be left empty.
const OPTIONAL_FIELDS: [&str; 2] = ["fullname", "email"];

pub struct SetupWizard {
    options: SetupWizardOptions,
    texts: HashMap<&'static str, Entity<InputState>>,
    country: Entity<LinkInput>,
    currency: Entity<LinkInput>,
    chart: Entity<LinkInput>,
    start: Entity<InputState>,
    end: Entity<InputState>,
    /// The calendar open under a fiscal year date: the start (`true`) or the end.
    picker: Option<(bool, Entity<DatePicker>, [Subscription; 2])>,
    error: Option<String>,
    /// The company logo picked, and its picture.
    logo: Option<(String, std::sync::Arc<Image>)>,
    /// The wizard's own focus, so Esc reaches it before a field is clicked.
    focus: FocusHandle,
    /// Esc asked whether to drop what was filled; the focus to give back on No.
    confirm_cancel: Option<Option<FocusHandle>>,
    _subscriptions: Vec<Subscription>,
}

impl EventEmitter<SetUp> for SetupWizard {}

fn options(values: impl IntoIterator<Item = String>) -> Vec<LinkOption> {
    values
        .into_iter()
        .map(|value| LinkOption {
            value: value.clone().into(),
            label: value.into(),
        })
        .collect()
}

fn date_text(date: Date) -> String {
    if date.year() <= 1 {
        String::new()
    } else {
        date.to_string()
    }
}

impl SetupWizard {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let mut subscriptions = Vec::new();
        let mut texts = HashMap::new();
        for (fieldname, _, placeholder) in TEXT_FIELDS {
            let state = cx.new(|cx| InputState::new(window, cx).placeholder(placeholder));
            // Submit is offered once every value is filled (`areAllValuesFilled`).
            subscriptions.push(cx.subscribe_in(
                &state,
                window,
                |_, _, event: &InputEvent, _, cx| {
                    if matches!(event, InputEvent::Change) {
                        cx.notify();
                    }
                },
            ));
            texts.insert(fieldname, state);
        }

        let mut countries: Vec<String> = setup::country_info().keys().cloned().collect();
        countries.sort();
        let country = cx.new(|cx| LinkInput::new(options(countries), "Select Country", window, cx));
        subscriptions.push(cx.subscribe_in(
            &country,
            window,
            |this, _, event: &LinkPicked, window, cx| this.set_country(&event.0, window, cx),
        ));

        let mut currencies: Vec<String> = setup::currency_list()
            .into_iter()
            .map(|(name, _)| name)
            .collect();
        currencies.sort();
        currencies.dedup();
        let currency = cx.new(|cx| LinkInput::new(options(currencies), "Currency", window, cx));
        subscriptions.push(cx.subscribe_in(
            &currency,
            window,
            |this, _, event: &LinkPicked, _, cx| {
                this.options.currency = event.0.to_string();
                cx.notify();
            },
        ));

        let charts = COA_LIST.iter().map(|(name, _)| (*name).to_owned());
        let chart = cx.new(|cx| LinkInput::new(options(charts), "Select CoA", window, cx));
        subscriptions.push(cx.subscribe_in(
            &chart,
            window,
            |this, _, event: &LinkPicked, _, cx| {
                this.options.chart_of_accounts = event.0.to_string();
                cx.notify();
            },
        ));

        // The calendar year until a country gives its own fiscal year.
        let options = SetupWizardOptions::for_country("", setup::today());
        let date_input = |date: Date, window: &mut Window, cx: &mut Context<Self>| {
            cx.new(|cx| {
                let mut state = InputState::new(window, cx).placeholder("YYYY-MM-DD");
                state.set_value(date_text(date), window, cx);
                state
            })
        };
        let start = date_input(options.fiscal_year_start, window, cx);
        let end = date_input(options.fiscal_year_end, window, cx);
        for (is_start, state) in [(true, &start), (false, &end)] {
            subscriptions.push(cx.subscribe_in(
                state,
                window,
                move |this, _, event: &InputEvent, _, cx| match event {
                    InputEvent::Blur => {
                        let _ = this.read_dates(cx);
                        if this.picker_for(is_start) {
                            this.picker = None;
                        }
                        cx.notify();
                    }
                    // A date typed rather than picked: the calendar gets out of the way.
                    InputEvent::Change => {
                        if this.picker_for(is_start) {
                            this.picker = None;
                        }
                        cx.notify();
                    }
                    _ => {}
                },
            ));
        }
        // The calendar's keys, before the date input takes them: Alt+↓ opens it, and while
        // it is open the arrows, PageUp, PageDown, Home, End, Enter and Esc work it.
        let this = cx.entity().downgrade();
        subscriptions.push(cx.intercept_keystrokes(move |event, window, cx| {
            let Some(this) = this.upgrade() else {
                return;
            };
            this.update(cx, |this, cx| {
                let Some(is_start) = this.focused_date(window, cx) else {
                    return;
                };
                let k = &event.keystroke;
                let taken = if opens_picker(k) {
                    this.toggle_picker(is_start, window, cx);
                    true
                } else if let Some((_, picker, _)) =
                    this.picker.as_ref().filter(|(s, ..)| *s == is_start)
                {
                    picker.clone().update(cx, |picker, cx| picker.key(k, cx))
                } else {
                    false
                };
                if taken {
                    cx.stop_propagation();
                }
            });
        }));
        let focus = cx.focus_handle();
        focus.focus(window, cx);

        Self {
            options,
            texts,
            country,
            currency,
            chart,
            start,
            end,
            picker: None,
            error: None,
            logo: None,
            focus,
            confirm_cancel: None,
            _subscriptions: subscriptions,
        }
    }

    /// Something the user filled or picked, which cancelling would drop. The dates and
    /// the currency and chart a country fills in don't count on their own.
    fn has_input(&self, cx: &App) -> bool {
        self.logo.is_some()
            || self.country.read(cx).value().is_some()
            || TEXT_FIELDS
                .iter()
                .any(|(f, ..)| !self.texts[f].read(cx).value().trim().is_empty())
    }

    /// Esc with nothing open: cancels, asking first when something has been filled.
    fn on_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let k = &event.keystroke;
        let m = &k.modifiers;
        if k.key != "escape" || m.control || m.alt || m.platform || m.shift {
            return;
        }
        cx.stop_propagation();
        if self.confirm_cancel.is_some() {
            return;
        }
        if self.has_input(cx) {
            self.confirm_cancel = Some(window.focused(cx));
            cx.notify();
        } else {
            cx.emit(SetUp::Back);
        }
    }

    /// "Discard changes?", as a form asks when Esc would leave its changes behind.
    fn render_confirm_cancel(&self, window: &Window, cx: &mut Context<Self>) -> Option<AnyElement> {
        self.confirm_cancel.as_ref()?;
        let yes = cx.listener(|this, _, _, cx| {
            this.confirm_cancel = None;
            cx.emit(SetUp::Back);
        });
        let no = cx.listener(|this, _, window, cx| {
            let back = this.confirm_cancel.take().flatten();
            back.unwrap_or_else(|| this.focus.clone()).focus(window, cx);
            cx.notify();
        });
        Some(
            dialog(
                t("Discard changes?"),
                Some(t("The company details filled in will be lost.").into()),
                DialogKind::Warning,
                vec![
                    DialogButton::new(t("Yes"), true, yes),
                    DialogButton::new(t("No"), false, no).escape(),
                ],
                window,
            )
            .into_any_element(),
        )
    }

    /// The wizard's formulas: a country sets the currency, the chart and the fiscal year.
    fn set_country(&mut self, country: &str, window: &mut Window, cx: &mut Context<Self>) {
        let mut options = SetupWizardOptions::for_country(country, setup::today());
        for (fieldname, ..) in TEXT_FIELDS {
            let value = self.texts[fieldname].read(cx).value().to_string();
            match fieldname {
                "companyName" => options.company_name = value,
                "fullname" => options.fullname = value,
                "email" => options.email = value,
                _ => options.bank_name = value,
            }
        }
        let currency = (!options.currency.is_empty()).then(|| options.currency.clone().into());
        self.currency
            .update(cx, |link, cx| link.set_value(currency, window, cx));
        let chart = (!options.chart_of_accounts.is_empty())
            .then(|| options.chart_of_accounts.clone().into());
        self.chart
            .update(cx, |link, cx| link.set_value(chart, window, cx));
        let (start, end) = (
            date_text(options.fiscal_year_start),
            date_text(options.fiscal_year_end),
        );
        self.start
            .update(cx, |input, cx| input.set_value(start, window, cx));
        self.end
            .update(cx, |input, cx| input.set_value(end, window, cx));
        self.picker = None;
        self.options = options;
        cx.notify();
    }

    fn read_dates(&mut self, cx: &mut Context<Self>) -> Result<(), String> {
        let parse = |state: &Entity<InputState>, label: &str| {
            let text = state.read(cx).value().trim().to_owned();
            text.parse::<Date>()
                .map_err(|_| format!("{label}: \"{text}\" is not a date like 2026-04-01"))
        };
        let start = parse(&self.start, "Fiscal Year Start Date");
        let end = parse(&self.end, "Fiscal Year End Date");
        if let Ok(start) = start {
            self.options.fiscal_year_start = start;
        }
        if let Ok(end) = end {
            self.options.fiscal_year_end = end;
        }
        let (start, end) = (start?, end?);
        if end <= start {
            return Err(format!(
                "Fiscal Year End Date ({end}) must be after the Start Date ({start})"
            ));
        }
        Ok(())
    }

    fn date_state(&self, is_start: bool) -> &Entity<InputState> {
        if is_start { &self.start } else { &self.end }
    }

    /// The calendar is open under this date.
    fn picker_for(&self, is_start: bool) -> bool {
        self.picker.as_ref().is_some_and(|(s, ..)| *s == is_start)
    }

    /// The fiscal year date the keyboard is in: the start (`true`) or the end.
    fn focused_date(&self, window: &Window, cx: &App) -> Option<bool> {
        [true, false].into_iter().find(|is_start| {
            self.date_state(*is_start)
                .focus_handle(cx)
                .is_focused(window)
        })
    }

    /// `showPicker()`: the calendar under a fiscal year date, on the date typed there.
    fn open_picker(&mut self, is_start: bool, window: &mut Window, cx: &mut Context<Self>) {
        if self.picker_for(is_start) {
            return;
        }
        let text = self.date_state(is_start).read(cx).value().trim().to_owned();
        let value = text
            .parse::<Date>()
            .ok()
            .map(|d| d.to_datetime(jiff::civil::Time::midnight()));
        let picker = cx.new(|_| DatePicker::new(value, false));
        let picked = cx.subscribe_in(
            &picker,
            window,
            move |this, _, event: &DatePicked, window, cx| {
                let date = event.0.map(|d| d.date());
                let text = date.map(|d| d.to_string()).unwrap_or_default();
                this.date_state(is_start)
                    .clone()
                    .update(cx, |input, cx| input.set_value(text, window, cx));
                if let Some(date) = date {
                    if is_start {
                        this.options.fiscal_year_start = date;
                    } else {
                        this.options.fiscal_year_end = date;
                    }
                }
                this.error = None;
                cx.notify();
            },
        );
        let closed = cx.subscribe_in(
            &picker,
            window,
            move |this, sender, _: &PickerClosed, _, cx| {
                // Only the calendar still open: one closed already can report it late.
                if this.picker.as_ref().is_some_and(|(_, p, _)| p == sender) {
                    this.picker = None;
                    cx.notify();
                }
            },
        );
        self.picker = Some((is_start, picker, [picked, closed]));
        cx.notify();
    }

    /// A click on the calendar icon, or Alt+↓: the calendar opens (or closes, if open), and
    /// the date's input takes the keyboard, so a date can be typed instead.
    fn toggle_picker(&mut self, is_start: bool, window: &mut Window, cx: &mut Context<Self>) {
        if self.picker_for(is_start) {
            self.picker = None;
            cx.notify();
            return;
        }
        let state = self.date_state(is_start).clone();
        if !state.focus_handle(cx).is_focused(window) {
            state.update(cx, |input, cx| input.focus(window, cx));
        }
        self.open_picker(is_start, window, cx);
    }

    /// The logo's upload, or its clear when there is one (`AttachImage.vue`).
    fn pick_logo(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.logo.take().is_some() {
            cx.notify();
            return;
        }
        let paths = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some(t("Select Image").into()),
        });
        cx.spawn_in(window, async move |this, cx| {
            let Ok(Ok(Some(paths))) = paths.await else {
                return;
            };
            let Some(path) = paths.into_iter().next() else {
                return;
            };
            let url = attach_image::data_url(&path);
            this.update(cx, |this, cx| {
                match url.and_then(|url| {
                    let image = attach_image::image_from_data_url(&url)
                        .ok_or_else(|| format!("{} can't be read", path.display()))?;
                    Ok((url, std::sync::Arc::new(image)))
                }) {
                    Ok(logo) => this.logo = Some(logo),
                    Err(e) => this.error = Some(e),
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn submit(&mut self, cx: &mut Context<Self>) {
        self.options.logo = self.logo.as_ref().map(|(url, _)| url.clone());
        let text = |fieldname: &str| self.texts[fieldname].read(cx).value().trim().to_owned();
        self.options.company_name = text("companyName");
        self.options.fullname = text("fullname");
        self.options.email = text("email");
        self.options.bank_name = text("bankName");
        self.options.country = self
            .country
            .read(cx)
            .value()
            .map(|v| v.to_string())
            .unwrap_or_default();

        let missing: Vec<&str> = [
            ("Company Name", self.options.company_name.is_empty()),
            ("Country", self.options.country.is_empty()),
            ("Currency", self.options.currency.is_empty()),
            ("Bank Name", self.options.bank_name.is_empty()),
            (
                "Chart of Accounts",
                self.options.chart_of_accounts.is_empty(),
            ),
        ]
        .into_iter()
        .filter_map(|(label, missing)| missing.then_some(label))
        .collect();
        let result = if !missing.is_empty() {
            Err(format!("Please fill in {}", missing.join(", ")))
        } else if !self.options.email.is_empty() && !is_email(&self.options.email) {
            Err(format!("Invalid email: {}", self.options.email))
        } else {
            self.read_dates(cx)
        };
        if let Err(e) = result {
            self.error = Some(e);
            cx.notify();
            return;
        }

        let path = match new_file_path(&self.options.company_name) {
            Ok(path) => path,
            Err(e) => {
                self.error = Some(e);
                cx.notify();
                return;
            }
        };
        match setup::setup_instance(&path, &self.options, &session::device_id()) {
            Ok(_) => cx.emit(SetUp::Done(path)),
            // A failed setup leaves no file (`setup_instance` removes what it made).
            Err(e) => {
                self.error = Some(e.to_string());
                cx.notify();
            }
        }
    }
}

/// Books' `email` validation (`fyo/model/validationFunction.ts`).
fn is_email(email: &str) -> bool {
    let Some((user, domain)) = email.split_once('@') else {
        return false;
    };
    !user.is_empty()
        && !domain.contains('@')
        && domain.contains('.')
        && !domain.starts_with('.')
        && !domain.ends_with('.')
        && !email.contains(char::is_whitespace)
}

/// Where Books' `getDbDefaultPath` would put the company, in a `Latte Books` folder.
fn new_file_path(company_name: &str) -> Result<PathBuf, String> {
    let home = std::env::var_os("USERPROFILE")
        .or_else(|| std::env::var_os("HOME"))
        .map(PathBuf::from)
        .ok_or("Can't find the Documents folder")?;
    let dir = home.join("Documents").join("Latte Books");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let file_name: String = company_name
        .chars()
        .map(|c| if r#"\/:*?"<>|"#.contains(c) { '-' } else { c })
        .collect();
    let path = dir.join(format!("{file_name}.books.db"));
    if !path.exists() {
        return Ok(path);
    }
    let stamp = jiff::ZonedDateTime::now()
        .strftime("%Y%m%d%H%M%S")
        .to_string();
    Ok(dir.join(format!("{file_name}_{stamp}.books.db")))
}

impl Render for SetupWizard {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // A field: its label, then its control with Books' red mark while a required one is
        // empty.
        let labelled = |label: &str, control: AnyElement, empty: bool, cx: &App| {
            div()
                .v_flex()
                .mb_auto()
                .child(field_label(label.to_owned(), true, cx))
                .child(
                    div()
                        .relative()
                        .child(control)
                        .when(empty, |d| d.child(mandatory_mark())),
                )
                .into_any_element()
        };
        let text = |state: &Entity<InputState>, window: &Window, cx: &App| {
            let focused = state.focus_handle(cx).is_focused(window);
            control_frame(false, focused)
                .child(
                    Input::new(state)
                        .appearance(false)
                        .h(px(32.))
                        .px_3()
                        .text_13(),
                )
                .into_any_element()
        };
        let empty = |state: &Entity<InputState>, cx: &App| state.read(cx).value().trim().is_empty();
        // A fiscal year date: its input, the calendar icon, and the calendar when open.
        let date = |is_start: bool, window: &Window, cx: &mut Context<Self>| {
            let state = self.date_state(is_start).clone();
            let focused = state.focus_handle(cx).is_focused(window);
            let empty = empty(&state, cx);
            let picker = self
                .picker
                .as_ref()
                .filter(|(s, ..)| *s == is_start)
                .map(|(_, picker, _)| anchored_picker(picker, cx));
            let id = if is_start { "fy-start" } else { "fy-end" };
            div()
                .v_flex()
                .relative()
                .w_full()
                .child(
                    control_frame(false, focused)
                        .id(id)
                        // A click in the field opens the calendar, as in a form; the
                        // input still takes the click, to type a date instead.
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, _, window, cx| {
                                this.open_picker(is_start, window, cx)
                            }),
                        )
                        .child(
                            div().flex_1().min_w_0().child(
                                Input::new(&state)
                                    .appearance(false)
                                    .h(px(32.))
                                    .px_3()
                                    .text_13(),
                            ),
                        )
                        .child(
                            div()
                                .id((id, 1u32))
                                .flex_none()
                                // Clear of the red mark of an empty field.
                                .mr(px(if empty { 20. } else { 12. }))
                                .cursor_pointer()
                                .child(books::icon("calendar", px(16.), gray(600)))
                                .on_mouse_down(
                                    MouseButton::Left,
                                    cx.listener(move |this, _, window, cx| {
                                        this.toggle_picker(is_start, window, cx);
                                        cx.stop_propagation();
                                    }),
                                ),
                        ),
                )
                .children(picker)
                .into_any_element()
        };
        let picked = |link: &Entity<LinkInput>, cx: &App| link.read(cx).value().is_some();
        for link in [&self.country, &self.currency, &self.chart] {
            let mandatory = !picked(link, cx);
            link.update(cx, |link, _| link.set_mandatory(mandatory));
        }
        let filled = TEXT_FIELDS
            .iter()
            .filter(|(f, ..)| !OPTIONAL_FIELDS.contains(f))
            .all(|(f, ..)| !empty(&self.texts[f], cx))
            && [&self.country, &self.currency, &self.chart]
                .into_iter()
                .all(|l| picked(l, cx))
            && !empty(&self.start, cx)
            && !empty(&self.end, cx);

        let field = |name: &str, window: &Window, cx: &App| {
            let state = &self.texts[name];
            let label = TEXT_FIELDS
                .iter()
                .find(|(f, ..)| *f == name)
                .map_or("", |(_, l, _)| l);
            let missing = !OPTIONAL_FIELDS.contains(&name) && empty(state, cx);
            labelled(label, text(state, window, cx), missing, cx)
        };
        // `CommonFormSection.vue` for the schema's sections: Default, Locale, Accounting.
        let section = |title: Option<&str>, fields: Vec<AnyElement>, first: bool| {
            div()
                .v_flex()
                .p_4()
                .when(!first, |d| d.border_t_1().border_color(gray(200)))
                .children(title.map(|title| {
                    div()
                        .mb_4()
                        .text_13()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(t(title))
                }))
                .child(div().grid().grid_cols(2).gap_4().gap_x_8().children(fields))
        };
        // `logo` first, as `CommonFormSection.vue` gives an AttachImage two rows.
        let logo = attach_image::attach_image(
            "logo",
            self.logo.as_ref().map(|(_, image)| image.clone()),
            cx.listener(|this, _, window, cx| this.pick_logo(window, cx)),
        );
        let default = vec![
            div().row_span(2).mb_auto().child(logo).into_any_element(),
            field("companyName", window, cx),
            field("fullname", window, cx),
            field("email", window, cx),
        ];
        // A country whose module the community made and no tax expert has checked yet.
        let unverified = latte_core::region::is_unverified(&setup::country_code(
            &self.options.country,
        ))
        .then(|| {
            div()
                .text_12()
                .text_color(gray(600))
                .child(t(latte_core::region::UNVERIFIED))
        });
        let country = div()
            .v_flex()
            .gap_1()
            .child(self.country.clone())
            .children(unverified)
            .into_any_element();
        let locale = vec![
            labelled("Country", country, false, cx),
            labelled(
                "Currency",
                self.currency.clone().into_any_element(),
                false,
                cx,
            ),
        ];
        let accounting = vec![
            field("bankName", window, cx),
            labelled(
                "Chart of Accounts",
                self.chart.clone().into_any_element(),
                false,
                cx,
            ),
            labelled(
                "Fiscal Year Start Date",
                date(true, window, cx),
                empty(&self.start, cx),
                cx,
            ),
            labelled(
                "Fiscal Year End Date",
                date(false, window, cx),
                empty(&self.end, cx),
                cx,
            ),
            // What the two dates are, and how to give them.
            div()
                .col_span(2)
                .mt(px(-8.))
                .text_12()
                .text_color(gray(600))
                .child(t(
                    "Your accounting year: the day it starts and the day it ends, such as 1 April to 31 March in India. Pick them in the calendar (click the field, or Alt+↓), or type them as YYYY-MM-DD.",
                ))
                .into_any_element(),
        ];

        let confirm_cancel = self.render_confirm_cancel(window, cx);
        div()
            .size_full()
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::on_key))
            .h_flex()
            .justify_center()
            .py_4()
            .bg(gray(25))
            .children(confirm_cancel)
            .child(
                div()
                    .v_flex()
                    .w(books::W_FORM)
                    .max_h_full()
                    .mx_4()
                    .bg(white())
                    .border_1()
                    .border_color(gray(200))
                    .rounded(books::radius_lg())
                    .shadow(books::shadow_lg())
                    .text_13()
                    .text_color(gray(900))
                    .child(
                        div()
                            .h_flex()
                            .h(px(56.))
                            .px_4()
                            .border_b_1()
                            .border_color(gray(200))
                            .text_18()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(black())
                            .child(t("Set up your organization")),
                    )
                    .children(self.error.clone().map(|e| error_message(e, cx)))
                    // The sections scroll when the window is too short for them, between
                    // the title and the buttons.
                    .child(
                        div()
                            .id("setup-scroll")
                            .flex_1()
                            .min_h_0()
                            .overflow_y_scroll()
                            .child(section(None, default, true))
                            .child(section(Some("Locale"), locale, false))
                            .child(section(Some("Accounting"), accounting, false))
                    // Not in Books: the app's theme (`crate::theme`), used as soon as it is
                    // picked, so a new user sees it before they finish.
                    .child(
                        div()
                            .v_flex()
                            .p_4()
                            .border_t_1()
                            .border_color(gray(200))
                            .child(
                                div()
                                    .mb_1()
                                    .text_13()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(t("Theme")),
                            )
                            .child(div().mb_4().text_12().text_color(gray(600)).child(t(
                                "How Latte Books looks. You can change it later in Settings, Appearance.",
                            )))
                            .child(crate::theme::cards()),
                            ),
                    )
                    .child(
                        div()
                            .h_flex()
                            .justify_between()
                            .p_4()
                            .border_t_1()
                            .border_color(gray(200))
                            .child(
                                Button::new("back")
                                    .label(t("Cancel"))
                                    .w_24()
                                    .border_1()
                                    .border_color(gray(200))
                                    .on_click(cx.listener(|_, _, _, cx| cx.emit(SetUp::Back))),
                            )
                            .child(
                                Button::new("submit")
                                    .primary()
                                    .label(t("Submit"))
                                    .w_24()
                                    .disabled(!filled)
                                    .on_click(cx.listener(|this, _, _, cx| this.submit(cx))),
                            ),
                    ),
            )
    }
}
