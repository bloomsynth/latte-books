//! A report: `src/pages/Report.vue` and `src/components/Report/ListReport.vue` @ v0.36.0.
//!
//! The filters run the report again as they change, and Export saves it as CSV.
//!
//! As in Books, the filters are labelled controls (as many to a row as the window fits),
//! the rows are 48px with fixed column widths, a group row folds what is under it, and
//! the ledgers come a page at a time.
//!
//! A date filter opens the calendar of `date_picker.rs` when clicked, as Books' date
//! input opens the browser's; it can be typed as YYYY-MM-DD too.
//!
//! A report wider than the window scrolls sideways under its filters: with the scrollbar
//! under its rows, Shift and the wheel, or a trackpad. The wheel alone scrolls the rows,
//! or the columns when the rows all fit.
//!
//! Differences from Books:
//! - Dates are typed as YYYY-MM-DD or picked from a calendar.
//! - The JSON export names the software "Latte Books".
//! - The filters can change as they are set: GSTR shows From Date and To Date only for a
//!   Custom period. A report can say something under its title, as GSTR-1 says when it is
//!   due, and name its exports, as GSTR names them by the GSTIN and the period.

use std::collections::{HashMap, HashSet};

use crate::books::{self, Text as _, gray};
use crate::widgets::{
    Button, Kind as ToastKind, check_box, control_frame, dropdown_item, popover_panel, toast,
};
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::*;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::i18n::t;
use latte_core::reports::{
    self, Align, CellColor, Column, Filter, FilterKind, FilterValue, Report, ReportRow,
};
use latte_db::{DocValue, GetAllOptions};

use crate::Navigate;
use crate::date_picker::{DatePicked, DatePicker, PickerClosed, anchored_picker, opens_picker};
use crate::link::{LinkInput, LinkOption, LinkPicked};
use crate::session::Shared;
use crate::widgets::{error_message, key_hint, page_header};
use latte_core::views::shortcuts::PMOD;

enum FilterControl {
    Input(Entity<InputState>),
    Link(Entity<LinkInput>),
    Check,
}

pub struct ReportPage {
    session: Shared,
    report: Box<dyn Report>,
    filters: Vec<Filter>,
    controls: HashMap<String, FilterControl>,
    columns: Vec<Column>,
    rows: Vec<ReportRow>,
    error: Option<String>,
    info: Option<String>,
    /// The report's note of its last run, such as when a GSTR-1 is due.
    note: Option<String>,
    /// What the last run's emptiness means, such as which days it covered.
    empty_message: Option<String>,
    /// The Export menu is open.
    menu: bool,
    /// The group rows folded, by index.
    folded: HashSet<usize>,
    /// `Paginator.vue`, for the ledgers: the page, from 1, and the rows on a page.
    page: usize,
    count: usize,
    /// The calendar open under a date filter, by its fieldname.
    picker: Option<(String, Entity<DatePicker>, [Subscription; 2])>,
    /// The date filter being typed into, as in the form (`Form::date_typed`): until
    /// something is typed, a focused date shows its value formatted over an empty input.
    date_typed: Option<String>,
    /// Where the columns are scrolled to, sideways.
    columns_scroll: ScrollHandle,
    /// Where the rows are scrolled to.
    rows_scroll: UniformListScrollHandle,
    /// The row Up and Down have moved to, among the rows shown.
    highlighted: Option<usize>,
    focus: FocusHandle,
    _subscriptions: Vec<Subscription>,
}

/// A filter's width: Books' five to a row at the default window size. A checkbox is
/// at least this wide, and wider when its label needs it.
const FILTER_WIDTH: Pixels = px(176.);

/// `wconst`: a column of width 1 is 8rem.
const WCONST: f32 = 128.;

impl EventEmitter<Navigate> for ReportPage {}

impl Focusable for ReportPage {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

fn filter_text(value: &FilterValue) -> String {
    match value {
        FilterValue::Null => String::new(),
        FilterValue::Text(text) => text.clone(),
        FilterValue::Date(date) => date.to_string(),
        FilterValue::Int(n) => n.to_string(),
        FilterValue::Bool(b) => b.to_string(),
    }
}

impl ReportPage {
    /// The report `name`: core's, or one of the company's country's.
    pub fn build(session: &Shared, name: &str) -> Option<Box<dyn Report>> {
        reports::find_report(&session.borrow().fyo, name)
    }

    pub fn new(
        session: Shared,
        mut report: Box<dyn Report>,
        preset: &[(String, String)],
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        // `defaultFilters`: the filters the report was opened with.
        for (fieldname, value) in preset {
            report.set(fieldname, FilterValue::Text(value.clone()));
        }
        // The working period's dates (Alt+F2), where the report wasn't opened with its own.
        {
            let s = session.borrow();
            if let Some(period) = s.working_period {
                let keep: Vec<&str> = preset.iter().map(|(f, _)| f.as_str()).collect();
                reports::apply_working_period(report.as_mut(), &s.fyo, period, &keep);
            }
        }
        let mut page = Self {
            session,
            report,
            filters: Vec::new(),
            controls: HashMap::new(),
            columns: Vec::new(),
            rows: Vec::new(),
            error: None,
            info: None,
            note: None,
            empty_message: None,
            menu: false,
            folded: HashSet::new(),
            page: 1,
            count: 50,
            picker: None,
            date_typed: None,
            columns_scroll: ScrollHandle::new(),
            rows_scroll: UniformListScrollHandle::new(),
            highlighted: None,
            focus: cx.focus_handle(),
            _subscriptions: Vec::new(),
        };
        page.focus.focus(window, cx);
        // Ctrl+P (⌘P) opens the Print View while the report is shown, wherever the
        // focus is, as Books' `pmod+P` does.
        let entity = cx.entity().downgrade();
        page._subscriptions
            .push(cx.intercept_keystrokes(move |event, _, cx| {
                let k = &event.keystroke;
                if k.key != "p"
                    || !(k.modifiers.control || k.modifiers.platform)
                    || k.modifiers.shift
                {
                    return;
                }
                if let Some(this) = entity.upgrade() {
                    this.update(cx, |this, cx| this.open_print_view(cx));
                    cx.stop_propagation();
                }
            }));
        // In a date filter: Alt+↓ opens or closes its calendar, and while it is open the
        // calendar takes its keys (`DatePicker::key`) before the input does.
        let entity = cx.entity().downgrade();
        page._subscriptions
            .push(cx.intercept_keystrokes(move |event, window, cx| {
                let Some(this) = entity.upgrade() else {
                    return;
                };
                this.update(cx, |this, cx| {
                    let Some(name) = this.focused_date(window, cx) else {
                        return;
                    };
                    let k = &event.keystroke;
                    let taken = if opens_picker(k) {
                        this.toggle_picker(&name, window, cx);
                        true
                    } else if let Some((_, picker, _)) =
                        this.picker.as_ref().filter(|(n, ..)| *n == name)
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
        // The first run sets the default filters, which the controls then show.
        page.run(window, cx);
        page.sync_filters(window, cx);
        page
    }

    /// The report's filters as they are now, a control for each: a filter can show others
    /// or offer other options, as GSTR's Custom period shows From Date and To Date.
    fn sync_filters(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let filters = self.report.filters(&self.session.borrow().fyo);
        self.controls
            .retain(|name, _| filters.iter().any(|f| &f.fieldname == name));
        for filter in &filters {
            if !self.controls.contains_key(&filter.fieldname) {
                self.make_control(filter, window, cx);
            }
        }
        self.filters = filters;
    }

    /// The names a Link filter offers: the documents of its schema.
    fn names(&self, schema: &str) -> Vec<LinkOption> {
        let s = self.session.borrow();
        let options = GetAllOptions {
            order_by: Some(vec!["name".to_owned()]),
            order: Some(latte_db::Order::Asc),
            ..GetAllOptions::default()
        };
        s.fyo
            .db
            .get_all_docs(schema, &options)
            .unwrap_or_default()
            .into_iter()
            .filter_map(|values| match values.get("name") {
                Some(DocValue::Text(name)) => Some(LinkOption {
                    value: name.clone().into(),
                    label: name.clone().into(),
                }),
                _ => None,
            })
            .collect()
    }

    fn link_options(&self, filter: &Filter) -> Vec<LinkOption> {
        match &filter.kind {
            FilterKind::Select(options) => options
                .iter()
                .map(|(label, value)| LinkOption {
                    value: value.clone().into(),
                    label: label.clone().into(),
                })
                .collect(),
            FilterKind::Link(schema) => self.names(schema),
            FilterKind::DynamicLink { references } => match self.report.get(references) {
                FilterValue::Text(schema) if !schema.is_empty() => self.names(&schema),
                _ => Vec::new(),
            },
            _ => Vec::new(),
        }
    }

    fn make_control(&mut self, filter: &Filter, window: &mut Window, cx: &mut Context<Self>) {
        let fieldname = filter.fieldname.clone();
        let value = self.report.get(&fieldname);
        let control = match &filter.kind {
            FilterKind::Check => FilterControl::Check,
            FilterKind::Date | FilterKind::Int { .. } => {
                let text = self.input_text(&value);
                let label = filter.label.clone();
                let state = cx.new(|cx| {
                    InputState::new(window, cx)
                        .placeholder(label)
                        .default_value(text)
                });
                let kind = filter.kind.clone();
                self._subscriptions.push(cx.subscribe_in(
                    &state,
                    window,
                    move |this, state, event: &InputEvent, window, cx| {
                        if matches!(kind, FilterKind::Date) {
                            this.on_date_input(&fieldname, state, event, window, cx);
                            return;
                        }
                        if !matches!(event, InputEvent::Blur | InputEvent::PressEnter { .. }) {
                            return;
                        }
                        let text = state.read(cx).value().trim().to_owned();
                        let value = if text.is_empty() {
                            Ok(FilterValue::Null)
                        } else {
                            text.parse::<i64>()
                                .map(FilterValue::Int)
                                .map_err(|_| format!("\"{text}\" is not a whole number"))
                        };
                        match value {
                            Ok(value) => this.set_filter(&fieldname, value, window, cx),
                            Err(e) => {
                                this.error = Some(e);
                                cx.notify();
                            }
                        }
                    },
                ));
                FilterControl::Input(state)
            }
            _ => {
                let options = self.link_options(filter);
                let label = filter.label.clone();
                let state = cx.new(|cx| LinkInput::new(options, label, window, cx).small());
                if let FilterValue::Text(text) = &value {
                    let text: SharedString = text.clone().into();
                    state.update(cx, |link, cx| link.set_value(Some(text), window, cx));
                }
                self._subscriptions.push(cx.subscribe_in(
                    &state,
                    window,
                    move |this, _, event: &LinkPicked, window, cx| {
                        let value = if event.0.is_empty() {
                            FilterValue::Null
                        } else {
                            FilterValue::Text(event.0.to_string())
                        };
                        this.set_filter(&fieldname, value, window, cx);
                    },
                ));
                FilterControl::Link(state)
            }
        };
        self.controls.insert(filter.fieldname.clone(), control);
    }

    fn set_filter(
        &mut self,
        fieldname: &str,
        value: FilterValue,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.report.get(fieldname) == value {
            return;
        }
        self.report.set(fieldname, value);
        self.run(window, cx);
        self.sync_filters(window, cx);
        // A filter can change others (a reference type clears its name, a GSTR period its
        // dates), so all are shown again.
        for filter in self.filters.clone() {
            let value = self.report.get(&filter.fieldname);
            match self.controls.get(&filter.fieldname) {
                Some(FilterControl::Input(state)) => {
                    let text = self.input_text(&value);
                    state.update(cx, |input, cx| {
                        if input.value() != text && !input.focus_handle(cx).is_focused(window) {
                            input.set_value(text, window, cx)
                        }
                    });
                }
                Some(FilterControl::Link(state)) => {
                    let options = self.link_options(&filter);
                    let value = match value {
                        FilterValue::Text(text) if !text.is_empty() => Some(text.into()),
                        _ => None,
                    };
                    state.update(cx, |link, cx| {
                        link.set_options(options, cx);
                        link.set_value(value, window, cx);
                    });
                }
                _ => {}
            }
        }
    }

    fn run(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        let s = self.session.borrow();
        // Running sets the default filters, such as To Date, that the columns follow.
        let result = self
            .report
            .run(&s.fyo, &s.formatter)
            .and_then(|rows| Ok((self.report.columns(&s.fyo, &s.formatter)?, rows)));
        match result {
            Ok((columns, rows)) => {
                self.columns = columns;
                self.rows = rows;
                self.folded.clear();
                self.page = 1;
                self.highlighted = None;
                self.error = None;
            }
            Err(e) => self.error = Some(e.to_string()),
        }
        self.note = self.report.note(&s.fyo, &s.formatter);
        self.empty_message = self.report.empty_message(&s.fyo, &s.formatter);
        cx.notify();
    }

    fn export(&mut self, json: bool, window: &mut Window, cx: &mut Context<Self>) {
        let data = {
            let s = self.session.borrow();
            self.report.can_export(&s.fyo).and_then(|()| {
                let precision = s.formatter.display_precision;
                if json {
                    // GSTR's own JSON for the GST portal, else `getJsonData`.
                    self.report.export_json(&s.fyo).unwrap_or_else(|| {
                        Ok(reports::json(
                            self.report.as_ref(),
                            &s.fyo,
                            &self.columns,
                            &self.rows,
                            precision,
                        ))
                    })
                } else {
                    let precision = s.formatter.display_precision;
                    Ok(reports::csv(&self.columns, &self.rows, precision))
                }
            })
        };
        let csv = match data {
            Ok(data) if !data.is_empty() => data,
            Ok(_) => return,
            Err(e) => {
                self.error = Some(e.to_string());
                cx.notify();
                return;
            }
        };
        let extension = if json { "json" } else { "csv" };
        crate::telemetry::record(&format!("export:{}:{extension}", self.report.report_name()));
        let name = self
            .report
            .file_name(&self.session.borrow().fyo)
            .unwrap_or_else(|| self.report.report_name().to_owned());
        let file_name = format!("{name}.{extension}");
        let dir = std::env::var_os("USERPROFILE")
            .or_else(|| std::env::var_os("HOME"))
            .map(|home| std::path::PathBuf::from(home).join("Documents"))
            .unwrap_or_default();
        let path = cx.prompt_for_new_path(&dir, Some(&file_name));
        cx.spawn_in(window, async move |this, cx| {
            let Ok(Ok(Some(path))) = path.await else {
                return;
            };
            let result = std::fs::write(&path, csv);
            this.update_in(cx, |this, window, cx| {
                match result {
                    Ok(()) => crate::widgets::show_toast(
                        crate::widgets::Toast::new(t("Export Successful"), ToastKind::Success)
                            .open_folder(&path),
                        window,
                        cx,
                    ),
                    Err(e) => this.error = Some(e.to_string()),
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// `showPicker()`: the calendar under a date filter.
    fn open_picker(&mut self, fieldname: &str, window: &mut Window, cx: &mut Context<Self>) {
        if self
            .picker
            .as_ref()
            .is_some_and(|(name, ..)| name == fieldname)
        {
            return;
        }
        let value = match self.report.get(fieldname) {
            FilterValue::Date(date) => Some(date.to_datetime(jiff::civil::Time::midnight())),
            _ => None,
        };
        let picker = cx.new(|_| DatePicker::new(value, false));
        let picked_name = fieldname.to_owned();
        let picked = cx.subscribe_in(
            &picker,
            window,
            move |this, _, event: &DatePicked, window, cx| {
                let value = event
                    .0
                    .map_or(FilterValue::Null, |d| FilterValue::Date(d.date()));
                // A pick replaces anything typed.
                if this.date_typed.as_deref() == Some(picked_name.as_str()) {
                    this.date_typed = None;
                }
                this.set_filter(&picked_name, value, window, cx);
                if let Some(FilterControl::Input(state)) = this.controls.get(&picked_name)
                    && state.focus_handle(cx).is_focused(window)
                {
                    this.show_date(&picked_name, window, cx);
                }
            },
        );
        let closed_name = fieldname.to_owned();
        let closed = cx.subscribe_in(
            &picker,
            window,
            move |this, sender, _: &PickerClosed, window, cx| {
                // Only the calendar still open: one closed already can report it late.
                if !this.picker.as_ref().is_some_and(|(_, p, _)| p == sender) {
                    return;
                }
                this.picker = None;
                // Done with the date, unless the click went on to another control, or it
                // was closed from the keyboard, which stays in the field.
                if let Some(FilterControl::Input(state)) = this.controls.get(&closed_name)
                    && !sender.read(cx).closed_by_key()
                    && state.focus_handle(cx).is_focused(window)
                {
                    window.blur(cx);
                }
                cx.notify();
            },
        );
        self.picker = Some((fieldname.to_owned(), picker, [picked, closed]));
        cx.notify();
    }

    /// A click on a date filter: the calendar opens (or closes, if open), and the input
    /// takes the keyboard, so a date can be typed instead.
    fn toggle_picker(&mut self, fieldname: &str, window: &mut Window, cx: &mut Context<Self>) {
        if self
            .picker
            .as_ref()
            .is_some_and(|(name, ..)| name == fieldname)
        {
            self.picker = None;
            cx.notify();
            return;
        }
        if let Some(FilterControl::Input(state)) = self.controls.get(fieldname)
            && !state.focus_handle(cx).is_focused(window)
        {
            state.update(cx, |input, cx| input.focus(window, cx));
            if self.date_typed.as_deref() != Some(fieldname) {
                self.show_date(fieldname, window, cx);
            }
        }
        self.open_picker(fieldname, window, cx);
    }

    /// A date filter's input, as the form's (`Form::on_date_input`): on focus it holds
    /// the date as shown, selected; the first key typed closes the calendar; Enter or leaving
    /// it reads what was typed, as the company's date format shows dates or as
    /// `YYYY-MM-DD`; left untouched, nothing changes.
    fn on_date_input(
        &mut self,
        fieldname: &str,
        state: &Entity<InputState>,
        event: &InputEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let typed = self.date_typed.as_deref() == Some(fieldname);
        match event {
            InputEvent::Focus => {
                if !typed {
                    self.show_date(fieldname, window, cx);
                }
            }
            InputEvent::Change => {
                if !typed {
                    self.date_typed = Some(fieldname.to_owned());
                    if self
                        .picker
                        .as_ref()
                        .is_some_and(|(name, ..)| name == fieldname)
                    {
                        self.picker = None;
                    }
                    cx.notify();
                }
            }
            InputEvent::PressEnter { .. } | InputEvent::Blur => {
                if typed {
                    let text = state.read(cx).value().trim().to_owned();
                    let value = if text.is_empty() {
                        Some(FilterValue::Null)
                    } else {
                        let s = self.session.borrow();
                        let today = latte_core::setup::today();
                        latte_i18n::format::parse_date(
                            &text,
                            &s.formatter.date_format,
                            today.year(),
                        )
                        .map(FilterValue::Date)
                    };
                    let Some(value) = value else {
                        let example = self
                            .session
                            .borrow()
                            .formatter
                            .date(latte_core::setup::today());
                        self.error = Some(format!("\"{text}\" is not a date, such as {example}"));
                        cx.notify();
                        return;
                    };
                    self.date_typed = None;
                    self.set_filter(fieldname, value, window, cx);
                }
                if matches!(event, InputEvent::Blur) {
                    // Formatted over it again; the input is filled anew on focus.
                    cx.notify();
                } else {
                    self.show_date(fieldname, window, cx);
                }
            }
        }
    }

    /// Escape in a date filter being typed into: what was typed is dropped.
    fn drop_typed_date(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(fieldname) = self.date_typed.take() else {
            return;
        };
        self.error = None;
        self.show_date(&fieldname, window, cx);
    }

    /// What a filter's input holds: a date as it is shown, so nothing else flashes up
    /// when it is focused.
    fn input_text(&self, value: &FilterValue) -> String {
        match value {
            FilterValue::Date(date) => self.session.borrow().formatter.date(*date),
            value => filter_text(value),
        }
    }

    /// A focused date filter holds its date as shown, all selected: typing replaces it,
    /// and it can be edited in place.
    fn show_date(&mut self, fieldname: &str, window: &mut Window, cx: &mut Context<Self>) {
        let text = match self.report.get(fieldname) {
            FilterValue::Date(date) => self.session.borrow().formatter.date(date),
            _ => String::new(),
        };
        if let Some(FilterControl::Input(state)) = self.controls.get(fieldname) {
            state.update(cx, |input, cx| {
                input.set_value(text, window, cx);
                input.select_all(window, cx);
            });
        }
        cx.notify();
    }

    /// A filter as `Report.vue` shows it: its label above a small bordered control.
    fn render_filter(
        &self,
        filter: &Filter,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let label = || {
            div()
                .mb_1()
                .text_12()
                .text_color(gray(600))
                .child(filter.label.clone())
        };
        match self.controls.get(&filter.fieldname) {
            Some(FilterControl::Input(state)) => {
                let focused = state.focus_handle(cx).is_focused(window);
                // `Date.vue`: the formatted date and a calendar until clicked.
                // `Date.vue`: the formatted date and a calendar until something is typed.
                let typed = self.date_typed.as_deref() == Some(filter.fieldname.as_str());
                let is_date = matches!(filter.kind, FilterKind::Date);
                let shown = match (
                    is_date && !typed && !focused,
                    self.report.get(&filter.fieldname),
                ) {
                    (true, FilterValue::Date(date)) => {
                        Some(self.session.borrow().formatter.date(date))
                    }
                    (true, _) => Some(String::new()),
                    _ => None,
                };
                let overlay = shown.clone().map(|text| {
                    let fieldname = filter.fieldname.clone();
                    let empty = text.is_empty();
                    div()
                        .id(SharedString::from(format!(
                            "filter-{}-shown",
                            filter.fieldname
                        )))
                        .absolute()
                        .inset_0()
                        .h_flex()
                        .px_2()
                        .cursor_text()
                        .child(
                            div()
                                .flex_1()
                                .truncate()
                                .when(empty, |d| d.text_color(gray(500)))
                                .child(if empty { filter.label.clone() } else { text }),
                        )
                        .child(books::icon("calendar", px(16.), gray(600)))
                        // Over the whole field and taking the press, so the input under it
                        // can't put a caret in text that isn't shown.
                        .occlude()
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, _, window, cx| {
                                this.toggle_picker(&fieldname, window, cx);
                                cx.stop_propagation();
                            }),
                        )
                });
                // In a focused date the calendar icon still opens and closes it.
                let calendar = (is_date && shown.is_none()).then(|| {
                    let fieldname = filter.fieldname.clone();
                    div()
                        .id(SharedString::from(format!(
                            "filter-{}-calendar",
                            filter.fieldname
                        )))
                        .flex_none()
                        .pr_2()
                        .cursor_pointer()
                        .child(books::icon("calendar", px(16.), gray(600)))
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, _, window, cx| {
                                this.toggle_picker(&fieldname, window, cx);
                                cx.stop_propagation();
                            }),
                        )
                });
                let picker = self
                    .picker
                    .as_ref()
                    .filter(|(name, ..)| *name == filter.fieldname)
                    .map(|(_, picker, _)| anchored_picker(picker, cx));
                div()
                    .v_flex()
                    .relative()
                    .w(FILTER_WIDTH)
                    .child(label())
                    .child(
                        control_frame(false, focused)
                            .relative()
                            .min_h(px(30.))
                            .when(typed, |d| {
                                d.on_key_down(cx.listener(
                                    |this, event: &KeyDownEvent, window, cx| {
                                        if event.keystroke.key == "escape" {
                                            this.drop_typed_date(window, cx);
                                        }
                                    },
                                ))
                            })
                            .when(is_date, |d| {
                                // A click in the text, to edit it: the calendar closes,
                                // and the input keeps the keyboard.
                                let fieldname = filter.fieldname.clone();
                                d.on_mouse_down(
                                    MouseButton::Left,
                                    cx.listener(move |this, _, _, cx| {
                                        if this
                                            .picker
                                            .as_ref()
                                            .is_some_and(|(name, ..)| *name == fieldname)
                                        {
                                            this.picker = None;
                                            cx.notify();
                                        }
                                    }),
                                )
                            })
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    // Under the formatted date the input is unseen (its
                                    // placeholder too), until it is clicked.
                                    .when(shown.is_some(), |d| d.opacity(0.))
                                    .child(
                                        Input::new(state)
                                            .appearance(false)
                                            .h(px(28.))
                                            .px_2()
                                            .text_13(),
                                    ),
                            )
                            .children(calendar)
                            .children(overlay),
                    )
                    .children(picker)
                    .into_any_element()
            }
            Some(FilterControl::Link(state)) => div()
                .v_flex()
                .w(FILTER_WIDTH)
                .child(label())
                .child(state.clone())
                .into_any_element(),
            Some(FilterControl::Check) | None => {
                let checked = self.report.get(&filter.fieldname) == FilterValue::Bool(true);
                let fieldname = filter.fieldname.clone();
                // `Check.vue` with a border, level with the other controls' feet, and as
                // wide as its label needs: a long label is never cut off.
                div()
                    .id(SharedString::from(format!("filter-{fieldname}")))
                    .flex_none()
                    .min_w(FILTER_WIDTH)
                    .h_flex()
                    .min_h(px(30.))
                    .px_2()
                    .rounded(books::radius())
                    .border_1()
                    .border_color(gray(200))
                    .bg(gray(25))
                    .cursor_pointer()
                    .child(check_box(checked))
                    .child(
                        div()
                            .ml_3()
                            .text_13()
                            .text_color(gray(600))
                            .whitespace_nowrap()
                            .child(filter.label.clone()),
                    )
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.set_filter(&fieldname, FilterValue::Bool(!checked), window, cx)
                    }))
                    .into_any_element()
            }
        }
    }

    /// `usePagination`: the ledgers and GST returns come a page at a time.
    fn paginated(&self) -> bool {
        self.report.paginated()
    }

    /// The rows shown: those not under a folded group, and on the page.
    fn visible_rows(&self) -> Vec<(usize, ReportRow)> {
        let mut hidden_below: Option<usize> = None;
        let mut rows = Vec::new();
        for (i, row) in self.rows.iter().enumerate() {
            let level = row.level.unwrap_or(0);
            if let Some(fold) = hidden_below {
                if level > fold {
                    continue;
                }
                hidden_below = None;
            }
            if row.is_group && self.folded.contains(&i) {
                hidden_below = Some(level);
            }
            rows.push((i, row.clone()));
        }
        if self.paginated() {
            let start = ((self.page - 1) * self.count).min(rows.len());
            let end = (start + self.count).min(rows.len());
            rows = rows[start..end].to_vec();
        }
        rows
    }

    /// Up and Down: the highlight moves a row, and the row comes into view.
    fn move_highlight(&mut self, down: bool, cx: &mut Context<Self>) {
        let len = self.visible_rows().len();
        if len == 0 {
            return;
        }
        let next = match (self.highlighted, down) {
            (None, _) => 0,
            (Some(i), true) => (i + 1).min(len - 1),
            (Some(i), false) => i.saturating_sub(1),
        };
        self.highlighted = Some(next);
        self.rows_scroll
            .scroll_to_item(next, ScrollStrategy::Nearest);
        cx.notify();
    }

    /// Enter on the highlighted row: a group folds or unfolds, and a row of an entry
    /// (a ledger's Ref. Type and Ref. Name) opens that entry.
    fn open_highlighted(&mut self, cx: &mut Context<Self>) -> bool {
        let rows = self.visible_rows();
        let Some((i, row)) = self.highlighted.and_then(|h| rows.get(h)) else {
            return false;
        };
        if row.is_group {
            if !self.folded.remove(i) {
                self.folded.insert(*i);
            }
            cx.notify();
            return true;
        }
        let raw = |fieldname: &str| {
            let c = self.columns.iter().position(|c| c.fieldname == fieldname)?;
            match &row.cells.get(c)?.raw_value {
                latte_core::reports::RawValue::Text(text) if !text.is_empty() => Some(text.clone()),
                _ => None,
            }
        };
        let (Some(schema), Some(name)) = (raw("referenceType"), raw("referenceName")) else {
            return false;
        };
        cx.emit(Navigate(crate::Nav::Route(
            latte_core::views::sidebar::Route::Form {
                schema,
                name: Some(name),
            },
        )));
        true
    }

    /// PageUp and PageDown: the page before or after, from its first row.
    fn turn_page(&mut self, next: bool, cx: &mut Context<Self>) -> bool {
        if !self.paginated() {
            return false;
        }
        let pages = self.rows.len().div_ceil(self.count.max(1)).max(1);
        let page = if next {
            (self.page + 1).min(pages)
        } else {
            self.page.saturating_sub(1).max(1)
        };
        if page == self.page {
            return true;
        }
        self.page = page;
        self.highlighted = Some(0);
        self.rows_scroll.scroll_to_item(0, ScrollStrategy::Top);
        cx.notify();
        true
    }

    /// The date filter the keyboard is in.
    fn focused_date(&self, window: &Window, cx: &App) -> Option<String> {
        self.filters
            .iter()
            .filter(|f| matches!(f.kind, FilterKind::Date))
            .find(|f| {
                matches!(self.controls.get(&f.fieldname),
                    Some(FilterControl::Input(state)) if state.focus_handle(cx).is_focused(window))
            })
            .map(|f| f.fieldname.clone())
    }

    /// Ctrl+F: the first filter is focused; F2 (`dates`): the first date, the period's start.
    fn focus_filters(&mut self, dates: bool, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let handle = self
            .filters
            .iter()
            .filter(|f| !dates || matches!(f.kind, FilterKind::Date))
            .find_map(|f| match self.controls.get(&f.fieldname) {
                Some(FilterControl::Input(state)) => Some(state.focus_handle(cx)),
                Some(FilterControl::Link(link)) => Some(link.read(cx).focus_handle(cx)),
                _ => None,
            });
        match handle {
            Some(handle) => {
                handle.focus(window, cx);
                true
            }
            None => false,
        }
    }

    /// `/report-print/<name>`: the Print View of the report as shown.
    fn open_print_view(&mut self, cx: &mut Context<Self>) {
        cx.set_global(crate::report_print::LastReport(
            crate::report_print::ReportSnapshot {
                name: self.report.report_name().to_owned(),
                title: self.report.title().to_owned(),
                columns: self.columns.clone(),
                rows: self.rows.clone(),
            },
        ));
        cx.emit(Navigate(crate::Nav::Route(
            latte_core::views::sidebar::Route::ReportPrint(self.report.report_name().to_owned()),
        )));
    }

    /// `Paginator.vue`.
    fn render_paginator(&self, cx: &mut Context<Self>) -> Div {
        let total = self.rows.len();
        let pages = total.div_ceil(self.count.max(1)).max(1);
        let first = ((self.page - 1) * self.count + 1).min(total);
        let last = (self.page * self.count).min(total);
        let page = self.page;
        let arrow = |id: &'static str, icon: &'static str, enabled: bool| {
            div()
                .id(id)
                .when(enabled, |d| d.cursor_pointer())
                .child(books::icon(
                    icon,
                    px(16.),
                    if enabled {
                        gray(600)
                    } else {
                        gray(600).opacity(0.)
                    },
                ))
        };
        let counts: Vec<i64> = [50i64, 100, 500, -1]
            .into_iter()
            .filter(|&c| {
                if c == -1 {
                    total >= 50
                } else {
                    total >= c as usize
                }
            })
            .collect();
        div()
            .h_flex()
            .flex_none()
            .h(px(50.))
            .px_4()
            .text_12()
            .text_color(gray(800))
            .child(div().flex_1().child(format!("{first} - {last}")))
            .child(
                div()
                    .flex_1()
                    .h_flex()
                    .justify_center()
                    .gap_1()
                    .child(
                        arrow("report-page-back", "chevron-left", page > 1).on_click(cx.listener(
                            move |this, _, _, cx| {
                                this.page = page.saturating_sub(1).max(1);
                                this.highlighted = None;
                                cx.notify();
                            },
                        )),
                    )
                    .child(
                        div()
                            .h_flex()
                            .gap_1()
                            .bg(gray(100))
                            .rounded(books::radius())
                            .child(div().w_7().h_flex().justify_end().child(page.to_string()))
                            .child(div().text_color(gray(600)).child("/"))
                            .child(div().w_7().child(pages.to_string())),
                    )
                    .child(
                        arrow("report-page-next", "chevron-right", page < pages).on_click(
                            cx.listener(move |this, _, _, cx| {
                                this.page = (page + 1).min(pages);
                                this.highlighted = None;
                                cx.notify();
                            }),
                        ),
                    ),
            )
            .child(
                div().flex_1().h_flex().justify_end().child(
                    div()
                        .h_flex()
                        .when(!counts.is_empty(), |d| {
                            d.border_1()
                                .border_color(gray(100))
                                .rounded(books::radius())
                        })
                        .children(counts.into_iter().map(|c| {
                            let size = if c == -1 { total.max(1) } else { c as usize };
                            div()
                                .id(SharedString::from(format!("report-count-{c}")))
                                .w_9()
                                .h_flex()
                                .justify_center()
                                .cursor_pointer()
                                .when(self.count == size, |d| {
                                    d.bg(gray(100)).rounded(books::radius())
                                })
                                .child(if c == -1 { t("All") } else { c.to_string() })
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.count = size;
                                    this.page = 1;
                                    this.highlighted = None;
                                    cx.notify();
                                }))
                        })),
                ),
            )
    }
}

/// A cell as `ListReport.vue`'s `getCellStyle` places it: `width × 8rem`, `px-3`, none
/// before the first or after the last.
fn cell_box(column: &Column, first: bool, last: bool) -> Div {
    let d = div()
        .w(px(column_width(column)))
        .flex_none()
        .px_3()
        .when(first, |d| d.pl_0())
        .when(last, |d| d.pr_0())
        .whitespace_nowrap()
        .overflow_hidden();
    match column.align {
        Align::Right => d.h_flex().justify_end(),
        Align::Center => d.h_flex().justify_center(),
        Align::Left => d.h_flex(),
    }
}

/// `cell.width ?? 1`, in pixels.
fn column_width(column: &Column) -> f32 {
    let width = if column.width > 0. { column.width } else { 1. };
    width as f32 * WCONST
}

/// `getCellColorClass`: red or green when asked, gray for nothing or zero.
fn cell_color(cell: &latte_core::reports::ReportCell, precision: usize) -> Hsla {
    use latte_core::reports::RawValue;
    match cell.color {
        Some(CellColor::Red) => return books::color("red", 600),
        Some(CellColor::Green) => return books::color("green", 600),
        None => {}
    }
    let zero = match &cell.raw_value {
        RawValue::Empty => true,
        RawValue::Text(text) => text.is_empty(),
        RawValue::Bool(b) => !b,
        RawValue::Number(n) => format!("{n:.precision$}").parse::<f64>().unwrap_or(0.) == 0.,
        RawValue::Money(m) => m.round(Some(precision as i64)).parse::<f64>().unwrap_or(0.) == 0.,
        RawValue::Date(_) => false,
    };
    if zero { gray(600) } else { gray(900) }
}

impl Render for ReportPage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // `Report.vue`'s header: the Export group (`getCommonExportActions`), then the
        // printer button.
        let menu =
            self.menu.then(|| {
                deferred(
                    anchored().anchor(Anchor::TopRight).snap_to_window().child(
                        popover_panel()
                            .id("export-menu")
                            .occlude()
                            .mt_2()
                            .min_w(px(160.))
                            .p_1()
                            .on_mouse_down_out(cx.listener(|this, _, _, cx| {
                                this.menu = false;
                                cx.notify();
                            }))
                            .child(dropdown_item("export-csv", "CSV").on_click(cx.listener(
                                |this, _, window, cx| {
                                    this.menu = false;
                                    this.export(false, window, cx)
                                },
                            )))
                            .child(dropdown_item("export-json", "JSON").mt_1().on_click(
                                cx.listener(|this, _, window, cx| {
                                    this.menu = false;
                                    this.export(true, window, cx)
                                }),
                            )),
                    ),
                )
                .with_priority(1)
            });
        let header = page_header(t(self.report.title()), cx).child(
            div()
                .h_flex()
                .gap_2()
                .children(
                    self.note
                        .clone()
                        .map(|note| div().mr_2().text_12().text_color(gray(600)).child(note)),
                )
                .child(
                    div()
                        .relative()
                        .child(
                            Button::new("export")
                                .primary()
                                .label(t("Export"))
                                .focusable()
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.menu = !this.menu;
                                    cx.notify();
                                })),
                        )
                        .children(menu),
                )
                .child(
                    Button::new("report-print-view")
                        .icon("printer")
                        .focusable()
                        .tooltip(key_hint(t("Open Report Print View"), &[PMOD, "P"]))
                        .on_click(cx.listener(|this, _, _, cx| this.open_print_view(cx))),
                ),
        );
        let filters: Vec<AnyElement> = self
            .filters
            .clone()
            .iter()
            .map(|f| self.render_filter(f, window, cx))
            .collect();
        let columns = self.columns.clone();
        let n = columns.len();
        let width: f32 = columns.iter().map(column_width).sum::<f32>() + 32.;
        let column_header = div()
            .h_flex()
            .min_w(px(width))
            .w_full()
            .h_12()
            .flex_none()
            .px_4()
            .border_b_1()
            .border_color(gray(200))
            .text_13()
            .children(
                columns
                    .iter()
                    .enumerate()
                    .map(|(i, c)| cell_box(c, i == 0, i + 1 == n).child(c.label.clone())),
            );
        let rows = self.visible_rows();
        let count = rows.len();
        let precision = self.session.borrow().formatter.display_precision;
        let highlighted = self.highlighted;
        let body = uniform_list(
            "report-rows",
            rows.len(),
            cx.processor(move |_, range: std::ops::Range<usize>, _, cx| {
                range
                    .map(|r| {
                        let (i, row) = &rows[r];
                        let i = *i;
                        let is_group = row.is_group;
                        div()
                            .id(r)
                            .h_flex()
                            .min_w(px(width))
                            .w_full()
                            .h_12()
                            .px_4()
                            .text_13()
                            .when(r + 1 < count, |d| d.border_b_1().border_color(gray(200)))
                            .when(highlighted == Some(r), |d| d.bg(gray(100)))
                            .when(is_group, |d| {
                                d.cursor_pointer()
                                    .hover(|d| d.bg(books::row_highlight(gray(50))))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        if !this.folded.remove(&i) {
                                            this.folded.insert(i);
                                        }
                                        cx.notify();
                                    }))
                            })
                            .children(row.cells.iter().zip(columns.iter()).enumerate().map(
                                |(c, (cell, column))| {
                                    let mut d = cell_box(column, c == 0, c + 1 == n)
                                        .text_color(cell_color(cell, precision));
                                    if cell.indent > 0 {
                                        d = d.pl(px(32. * cell.indent as f32));
                                    }
                                    if cell.bold {
                                        d = d.font_weight(FontWeight::BOLD);
                                    }
                                    if cell.italics {
                                        d = d.italic();
                                    }
                                    d.child(cell.value.clone())
                                },
                            ))
                    })
                    .collect()
            }),
        )
        .track_scroll(&self.rows_scroll)
        .flex_1()
        .min_h_0()
        .min_w(px(width))
        .w_full();
        // Whether there are rows to scroll to, as of the last frame.
        let rows_overflow = self.rows_scroll.0.borrow().base_handle.max_offset().y > px(0.);
        let empty = self.rows.is_empty();

        let toast = self.info.clone().map(|message| {
            toast(
                message,
                ToastKind::Success,
                cx.listener(|this, _, _, cx| {
                    this.info = None;
                    cx.notify();
                }),
                window,
            )
        });

        div()
            .v_flex()
            .size_full()
            .text_color(gray(900))
            .track_focus(&self.focus)
            // Up and Down move through the rows, Enter opens a row's entry or folds a
            // group, PageUp and PageDown change the page, Ctrl+F (⌘F) goes to the filters
            // and F2 to the period's dates.
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                let k = &event.keystroke;
                let pmod = k.modifiers.control || k.modifiers.platform;
                if crate::desk::typing(window) || this.picker.is_some() || this.menu {
                    return;
                }
                let handled = match k.key.as_str() {
                    "f" if pmod && !k.modifiers.shift => this.focus_filters(false, window, cx),
                    "f2" if !k.modifiers.modified() => this.focus_filters(true, window, cx),
                    _ if pmod || k.modifiers.alt => false,
                    "down" => {
                        this.move_highlight(true, cx);
                        true
                    }
                    "up" => {
                        this.move_highlight(false, cx);
                        true
                    }
                    "enter" => this.open_highlighted(cx),
                    "pagedown" => this.turn_page(true, cx),
                    "pageup" => this.turn_page(false, cx),
                    _ => false,
                };
                if handled {
                    cx.stop_propagation();
                }
            }))
            .child(header)
            .children(self.error.clone().map(|e| error_message(e, cx)))
            .when(!self.filters.is_empty(), |d| {
                d.child(
                    // As many filters to a row as fit, so none is cut off in a narrow
                    // window or behind a long label.
                    div()
                        .flex()
                        .flex_wrap()
                        .items_end()
                        .gap_4()
                        .p_4()
                        .flex_none()
                        .border_b_1()
                        .border_color(gray(200))
                        .children(filters),
                )
            })
            .map(|d| {
                if empty {
                    d.child(
                        div()
                            .w_full()
                            .mt_20()
                            .h_flex()
                            .justify_center()
                            .text_13()
                            .text_color(gray(800))
                            .child(
                                self.empty_message
                                    .clone()
                                    .unwrap_or_else(|| t("No Values to be Displayed")),
                            ),
                    )
                } else {
                    // The columns, as wide as they need, scroll sideways under the filters;
                    // the rows scroll down within them. The wheel alone scrolls the rows
                    // when there are more than fit, and the columns when there aren't;
                    // Shift and the wheel, a trackpad and the scrollbar always go sideways.
                    d.child(
                        div()
                            .flex_1()
                            .min_h_0()
                            .relative()
                            .v_flex()
                            .child(
                                div()
                                    .id("report-body")
                                    .flex_1()
                                    .min_h_0()
                                    .w_full()
                                    .v_flex()
                                    .overflow_x_scroll()
                                    .when(rows_overflow, |d| d.restrict_scroll_to_axis())
                                    .track_scroll(&self.columns_scroll)
                                    .child(column_header)
                                    .child(body),
                            )
                            .child(
                                div().absolute().inset_0().child(
                                    scroll::Scrollbar::new(&self.columns_scroll)
                                        .id("report-columns-scrollbar")
                                        .axis(scroll::ScrollbarAxis::Horizontal)
                                        .mode(scroll::ScrollbarMode::Always)
                                        .viewport_from_layout(),
                                ),
                            ),
                    )
                }
            })
            .when(self.paginated() && !empty, |d| {
                d.child(self.render_paginator(cx))
            })
            .when(!self.paginated(), |d| d.child(div().h_4().flex_none()))
            .children(toast)
    }
}
