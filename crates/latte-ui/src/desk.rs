//! The open company: the sidebar and the page it routes to (`src/pages/Desk.vue` and
//! `src/components/Sidebar.vue` @ v0.36.0).
//!
//! Each page asks to go somewhere with a [`Navigate`] event; the desk makes the new page
//! and keeps a history for Back and Forward.
//!
//! Books' shortcuts work here: Ctrl+K (⌘K) searches, Shift+Backspace goes back, Shift+H
//! shows or hides the sidebar and F1 opens the documentation of the page shown; the
//! sidebar's Keyboard Shortcuts page (`crate::shortcuts`) lists them all.
//!
//! Not in Books: the Show Sidebar button is always shown, not only when hovered, and the
//! sidebar buttons name Shift+H in a tooltip.
//!
//! Not in Books: the sidebar's foot shows Latte Books' version, under Report Issue, and
//! starts with Settings, which Ctrl+, (⌘,) opens too. Books has Settings in the Setup group,
//! which Latte doesn't have (`latte_core::views::sidebar`).
//!
//! Not in Books: a newer version of Latte Books shows under the version, and opens the
//! update dialog (`crate::updater`).
//!
//! Not in Books: after three days of use, the sidebar's foot asks once for a star on
//! GitHub (`crate::star_ask`).
//!
//! Not in Books: the sidebar can be compact, a strip of the groups' icons with their pages
//! in a menu or in a bar over the page (`crate::sidebar_mode`). Alt+H switches to it.
//!
//! Not in Books: every two seconds the desk looks for changes another device, such as an AI
//! assistant, wrote to the file, and shows the page again when it may show them.
//!
//! Differences from Books: Shift+Backspace and Shift+H do nothing while typing in a field;
//! Books' Shift+Backspace goes back even then.

use crate::books::{self, Text as _, gray, white};
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::*;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::i18n::t;
use latte_core::models::helpers::single_is_truthy;
use latte_core::views::search::SearchTarget;
use latte_core::views::shortcuts::{self, NewEntryKey};
use latte_core::views::sidebar::{self, IMPORT_SPREADSHEET, Route, SidebarGroup};
use latte_db::DocValue;

use crate::app_import::AppImport;
use crate::assistants_page::AssistantsPage;
use crate::coa::ChartOfAccounts;
use crate::dashboard::DashboardPage;
use crate::form::FormPage;
use crate::get_started::GetStartedPage;
use crate::import_sources::ImportSources;
use crate::import_wizard::ImportWizard;
use crate::list_page::ListPage;
use crate::placeholder::Placeholder;
use crate::pos_page::PosPage;
use crate::print::PrintPage;
use crate::report_page::ReportPage;
use crate::report_print::ReportPrintPage;
use crate::search_bar::{SearchBar, SearchEvent};
use crate::session::Shared;
use crate::settings::SettingsPage;
use crate::shortcuts::{CloseShortcuts, ShortcutsView};
use crate::sidebar_mode::{self, SideEntry, SidebarMode};
use crate::template_builder::TemplateBuilder;
use crate::widgets::{error_message, modal};
use crate::working_period::{PeriodEvent, WorkingPeriodDialog};
use crate::{Nav, Navigate};

/// Whether a text field has the keyboard, so a plain key is typing.
pub fn typing(window: &Window) -> bool {
    window.context_stack().iter().any(|c| c.contains("Input"))
}

/// The user asked to open another company file.
pub struct ChangeFile;

/// The company is to be opened again, at a route.
pub struct Reopen(pub Route);

pub struct Desk {
    session: Shared,
    groups: Vec<SidebarGroup>,
    route: Route,
    /// The sidebar entry shown as current: the page, or for a form the list it came from.
    highlight: Route,
    history: Vec<Route>,
    forward: Vec<Route>,
    sidebar_hidden: bool,
    /// The sidebar row the keyboard is on (Alt+S), while it is there.
    /// The compact sidebar's menu is the one of the group this is in.
    sidebar_cursor: Option<SideEntry>,
    /// The group whose icon was clicked with the pages in a bar, which shows its pages
    /// until a page is opened.
    bar_group: Option<usize>,
    /// The group whose menu a press outside it closed, and where the press was: when that
    /// was on the group's own icon, its click doesn't open the menu again.
    menu_closed: Option<(usize, Point<Pixels>)>,
    /// The search window, while open (`SearchBar.vue`).
    search: Option<(Entity<SearchBar>, Subscription)>,
    /// The keyboard shortcuts shown over the page (Ctrl+/), while open.
    shortcuts: Option<(Entity<ShortcutsView>, Subscription)>,
    /// The working period's dialog (Alt+F2), while open.
    period: Option<(Entity<WorkingPeriodDialog>, Subscription)>,
    focus: FocusHandle,
    /// Where the keyboard goes for the page's own shortcuts, for the pages with some.
    page_focus: Option<FocusHandle>,
    page: AnyView,
    error: Option<String>,
    /// The last change in the file's change log that the page shows.
    last_change: i64,
    _subscription: Option<Subscription>,
    _focus_lost: Option<Subscription>,
    /// Tab into and out of the sidebar, caught before the window's root takes it.
    _tab_key: Subscription,
}

impl EventEmitter<ChangeFile> for Desk {}
impl EventEmitter<Reopen> for Desk {}

impl Desk {
    /// The desk at `route`, or at the first page of the sidebar: Get Started until it's
    /// hidden (`setDeskRoute`).
    pub fn new(
        session: Shared,
        route: Option<Route>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        sidebar_mode::load(cx);
        let groups = sidebar::sidebar(&session.borrow().fyo);
        let last_change = session.borrow().fyo.db.core().last_change_id().unwrap_or(0);
        let route =
            route.unwrap_or_else(|| groups.first().map_or(Route::Dashboard, |g| g.route.clone()));
        let mut desk = Self {
            session,
            groups,
            route: route.clone(),
            highlight: route.clone(),
            history: Vec::new(),
            forward: Vec::new(),
            sidebar_hidden: false,
            sidebar_cursor: None,
            bar_group: None,
            menu_closed: None,
            search: None,
            shortcuts: None,
            period: None,
            focus: cx.focus_handle(),
            page_focus: None,
            page: cx.new(|_| Placeholder::new("", "")).into(),
            error: None,
            last_change,
            _subscription: None,
            _focus_lost: None,
            _tab_key: Self::tab_key(cx),
        };
        desk.open(Nav::Route(route), false, window, cx);
        desk.restore_focus(window, cx);
        // When what had the keyboard goes, such as a closed dialog, the page takes it back,
        // so the shortcuts keep working.
        desk._focus_lost =
            Some(cx.on_focus_lost(window, |this, window, cx| this.restore_focus(window, cx)));
        cx.spawn_in(window, async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(std::time::Duration::from_secs(2))
                    .await;
                if this
                    .update_in(cx, |this, window, cx| this.show_changes(window, cx))
                    .is_err()
                {
                    break;
                }
            }
        })
        .detach();
        desk
    }

    /// Shows the page again when another device changed the file. A form shows the changes
    /// only when they are to its document and it has none of its own; the pages where
    /// something is being entered (the till, Settings, the import wizard) aren't shown
    /// again.
    fn show_changes(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let changed = {
            let session = self.session.borrow();
            match session.fyo.db.core().changes_from_others(self.last_change) {
                Ok((last, changed)) => {
                    self.last_change = last;
                    changed
                }
                Err(_) => return,
            }
        };
        if changed.is_empty() {
            return;
        }
        {
            let mut session = self.session.borrow_mut();
            session.refresh_formatter();
            self.groups = sidebar::sidebar(&session.fyo);
        }
        let show = match &self.route {
            Route::Form { .. } => {
                self.page
                    .clone()
                    .downcast::<FormPage>()
                    .ok()
                    .is_some_and(|form| {
                        let doc = form.read(cx).doc();
                        !doc.not_inserted()
                            && !doc.dirty()
                            && doc.name().is_some_and(|name| {
                                changed
                                    .iter()
                                    .any(|(s, n)| s == doc.schema_name() && n == name)
                            })
                    })
            }
            Route::Print { schema, name } => changed.iter().any(|(s, n)| s == schema && n == name),
            Route::Pos
            | Route::Settings { .. }
            | Route::ImportWizard
            | Route::ImportFrom(_)
            | Route::TemplateBuilder { .. }
            | Route::ReportPrint(_) => false,
            _ => true,
        };
        if !show {
            cx.notify();
            return;
        }
        let route = match &self.route {
            // A new document that's since been saved is opened by its name.
            Route::Form { schema, .. } => {
                let form = self.page.clone().downcast::<FormPage>().ok();
                Route::Form {
                    schema: schema.clone(),
                    name: form.and_then(|f| f.read(cx).doc().name().map(str::to_owned)),
                }
            }
            route => route.clone(),
        };
        // The sidebar stays as it is, so the menu someone is choosing from doesn't close.
        let cursor = self
            .sidebar_cursor
            .filter(|_| self.focus.is_focused(window));
        let bar_group = self.bar_group;
        self.open(Nav::Route(route), false, window, cx);
        self.bar_group = bar_group;
        if cursor.is_some() {
            self.sidebar_cursor = cursor;
            self.focus.focus(window, cx);
        }
    }

    /// The company file.
    pub fn path(&self) -> std::path::PathBuf {
        self.session.borrow().path.clone()
    }

    fn watch<V: Render + EventEmitter<Navigate>>(
        &mut self,
        page: Entity<V>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self._subscription = Some(cx.subscribe_in(
            &page,
            window,
            |this, _, event: &Navigate, window, cx| match &event.0 {
                Nav::Back => this.back(window, cx),
                Nav::Replace(route) => this.open(Nav::Route(route.clone()), false, window, cx),
                nav => this.open(nav.clone(), true, window, cx),
            },
        ));
        self.page = page.into();
        self.page_focus = None;
    }

    /// Gives the keyboard to the page, for its shortcuts, or to the desk.
    fn restore_focus(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match &self.page_focus {
            Some(focus) => focus.focus(window, cx),
            None => self.focus.focus(window, cx),
        }
    }

    /// Ctrl+/: the keyboard shortcuts over the page shown.
    fn open_shortcuts(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let view = cx.new(|cx| ShortcutsView::overlay(window, cx));
        let subscription =
            cx.subscribe_in(&view, window, |this, _, _: &CloseShortcuts, window, cx| {
                this.shortcuts = None;
                this.restore_focus(window, cx);
                cx.notify();
            });
        self.shortcuts = Some((view, subscription));
    }

    /// `openDocumentation`: the documentation of the page shown (`docsPathRef`).
    fn open_docs(&self, cx: &mut App) {
        if self.shortcuts.is_some() {
            return cx.open_url(shortcuts::GUIDE_URL);
        }
        cx.open_url(&latte_core::views::docs::docs_url(&self.route));
    }

    /// Shows a route or a new document. With `remember`, Back returns to this page.
    pub fn open(&mut self, nav: Nav, remember: bool, window: &mut Window, cx: &mut Context<Self>) {
        let session = self.session.clone();
        self.error = None;
        // A page opened takes the keyboard from the sidebar, and closes a compact one's menu.
        self.sidebar_cursor = None;
        self.bar_group = None;
        // A PrintTemplate opens in the Template Builder (`formRoute`).
        let nav = match nav {
            Nav::Route(Route::Form { schema, name }) if schema == "PrintTemplate" => {
                Nav::Route(Route::TemplateBuilder { name })
            }
            nav => nav,
        };
        let route = match &nav {
            Nav::Route(route) | Nav::Replace(route) => route.clone(),
            Nav::Doc(doc) if doc.schema_name() == "PrintTemplate" => {
                Route::TemplateBuilder { name: None }
            }
            Nav::Doc(doc) => Route::Form {
                schema: doc.schema_name().to_owned(),
                name: None,
            },
            Nav::Reopen(route) => {
                cx.emit(Reopen(route.clone()));
                return;
            }
            Nav::Back => {
                self.back(window, cx);
                return;
            }
        };
        crate::telemetry::record(&crate::telemetry::route_feature(&route));
        crate::star_ask::note_use(cx);
        let result: Result<(), String> = match nav {
            Nav::Reopen(_) | Nav::Back => Ok(()),
            Nav::Doc(doc) if doc.schema_name() == "PrintTemplate" => {
                let page = cx.new(|cx| TemplateBuilder::new(session, doc, window, cx));
                self.watch(page, window, cx);
                Ok(())
            }
            Nav::Doc(doc) => {
                let page = cx.new(|cx| FormPage::new(session, doc, window, cx));
                self.watch(page, window, cx);
                Ok(())
            }
            Nav::Route(route) | Nav::Replace(route) => match route {
                Route::List {
                    schema,
                    title,
                    filters,
                    conditions,
                } => {
                    let page = cx.new(|cx| {
                        ListPage::new(
                            session,
                            &schema,
                            &t(&title),
                            filters.as_deref(),
                            conditions,
                            window,
                            cx,
                        )
                    });
                    self.watch(page.clone(), window, cx);
                    self.page_focus = Some(page.focus_handle(cx));
                    Ok(())
                }
                Route::Form { schema, name } => {
                    let values = latte_db::DocValueMap::new();
                    match FormPage::build(&session, &schema, name.as_deref(), values) {
                        Ok(doc) => {
                            let page = cx.new(|cx| FormPage::new(session, doc, window, cx));
                            self.watch(page, window, cx);
                            Ok(())
                        }
                        Err(e) => Err(e),
                    }
                }
                Route::Report(name) => match ReportPage::build(&session, &name) {
                    Some(report) => {
                        let page = cx.new(|cx| ReportPage::new(session, report, &[], window, cx));
                        self.watch(page.clone(), window, cx);
                        self.page_focus = Some(page.focus_handle(cx));
                        Ok(())
                    }
                    None => {
                        let page = cx.new(|_| {
                            Placeholder::new(&name, "This report isn't in Latte Books yet.")
                        });
                        self.watch(page, window, cx);
                        Ok(())
                    }
                },
                Route::FilteredReport { name, filters } => match ReportPage::build(&session, &name)
                {
                    Some(report) => {
                        let page =
                            cx.new(|cx| ReportPage::new(session, report, &filters, window, cx));
                        self.watch(page.clone(), window, cx);
                        self.page_focus = Some(page.focus_handle(cx));
                        Ok(())
                    }
                    None => {
                        let page = cx.new(|_| {
                            Placeholder::new(&name, "This report isn't in Latte Books yet.")
                        });
                        self.watch(page, window, cx);
                        Ok(())
                    }
                },
                Route::ChartOfAccounts => {
                    let page = cx.new(|cx| ChartOfAccounts::new(session, window, cx));
                    self.watch(page, window, cx);
                    Ok(())
                }
                Route::GetStarted => {
                    let page = cx.new(|cx| GetStartedPage::new(session, window, cx));
                    self.watch(page, window, cx);
                    Ok(())
                }
                Route::Dashboard => {
                    let page = cx.new(|cx| DashboardPage::new(session, window, cx));
                    self.watch(page, window, cx);
                    Ok(())
                }
                Route::ImportWizard => {
                    let page = cx.new(|cx| ImportSources::new(window, cx));
                    self.watch(page.clone(), window, cx);
                    self.page_focus = Some(page.focus_handle(cx));
                    Ok(())
                }
                Route::ImportFrom(source) if source == IMPORT_SPREADSHEET => {
                    let page = cx.new(|cx| ImportWizard::new(session, window, cx));
                    self.watch(page.clone(), window, cx);
                    self.page_focus = Some(page.focus_handle(cx));
                    Ok(())
                }
                Route::ImportFrom(source) => {
                    match latte_core::migrate::SOURCES.iter().find(|s| s.id == source) {
                        Some(source) => {
                            let page = cx.new(|cx| AppImport::new(session, *source, window, cx));
                            self.watch(page.clone(), window, cx);
                            self.page_focus = Some(page.focus_handle(cx));
                        }
                        None => {
                            let page = cx.new(|cx| ImportSources::new(window, cx));
                            self.watch(page.clone(), window, cx);
                            self.page_focus = Some(page.focus_handle(cx));
                        }
                    }
                    Ok(())
                }
                Route::Shortcuts => {
                    let page = cx.new(|cx| ShortcutsView::page(window, cx));
                    self.watch(page.clone(), window, cx);
                    self.page_focus = Some(page.focus_handle(cx));
                    Ok(())
                }
                Route::AiAssistants => {
                    let page = cx.new(|cx| AssistantsPage::new(session, window, cx));
                    self.watch(page, window, cx);
                    Ok(())
                }
                Route::Pos => {
                    let page = cx.new(|cx| PosPage::new(session, window, cx));
                    self.watch(page, window, cx);
                    Ok(())
                }
                Route::Settings { tab } => {
                    let page = cx.new(|cx| SettingsPage::new(session, tab.as_deref(), window, cx));
                    self.watch(page.clone(), window, cx);
                    self.page_focus = Some(page.focus_handle(cx));
                    Ok(())
                }
                Route::Print { schema, name } => {
                    let page = cx.new(|cx| PrintPage::new(session, &schema, &name, window, cx));
                    self.watch(page, window, cx);
                    Ok(())
                }
                Route::TemplateBuilder { name } => {
                    match TemplateBuilder::build(&session, name.as_deref()) {
                        Ok(doc) => {
                            let page = cx.new(|cx| TemplateBuilder::new(session, doc, window, cx));
                            self.watch(page, window, cx);
                            Ok(())
                        }
                        Err(e) => Err(e),
                    }
                }
                Route::ReportPrint(name) => match ReportPrintPage::snapshot(&session, &name, cx) {
                    Ok(report) => {
                        let page = cx.new(|cx| ReportPrintPage::new(session, report, window, cx));
                        self.watch(page, window, cx);
                        Ok(())
                    }
                    Err(e) => Err(e),
                },
            },
        };
        match result {
            Ok(()) => {
                if remember && self.route != route {
                    self.history.push(self.route.clone());
                    self.forward.clear();
                }
                match &route {
                    // `isItemActive`'s `schemaNameMatch`: an entry lights its type's list,
                    // whichever page it was opened from (a function key, Quick Search).
                    Route::Form { schema, .. } => {
                        if let Some(list) = self.list_item_of(schema) {
                            self.highlight = list;
                        }
                    }
                    Route::Print { .. } | Route::TemplateBuilder { .. } | Route::ReportPrint(_) => {
                    }
                    Route::Settings { .. } => self.highlight = Route::Settings { tab: None },
                    Route::FilteredReport { name, .. } => {
                        self.highlight = Route::Report(name.clone())
                    }
                    route => self.highlight = route.clone(),
                }
                // POS.vue hides the sidebar while the till is open, and shows it on leaving.
                if route == Route::Pos {
                    self.sidebar_hidden = true;
                } else if self.route == Route::Pos {
                    self.sidebar_hidden = false;
                }
                self.route = route;
                self.restore_focus(window, cx);
            }
            Err(e) => self.error = Some(e),
        }
        cx.notify();
    }

    fn back(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(route) = self.history.pop() {
            self.forward.push(self.route.clone());
            self.open(Nav::Route(route), false, window, cx);
        }
    }

    /// The sidebar entry listing `schema`: the one lit already if it does, else the first.
    fn list_item_of(&self, schema: &str) -> Option<Route> {
        let lists = |route: &Route| matches!(route, Route::List { schema: s, .. } if s == schema);
        if lists(&self.highlight) {
            return Some(self.highlight.clone());
        }
        self.groups
            .iter()
            .flat_map(|g| std::iter::once(&g.route).chain(g.items.iter().map(|i| &i.route)))
            .find(|route| lists(route))
            .cloned()
    }

    /// Whether a sidebar entry is the page shown, as `isItemActive` decides.
    fn is_active(&self, route: &Route) -> bool {
        &self.highlight == route
    }

    fn group_is_open(&self, g: usize, group: &SidebarGroup) -> bool {
        self.is_active(&group.route)
            || group.items.iter().any(|item| self.is_active(&item.route))
            || self.sidebar_cursor.is_some_and(|c| c.group() == g)
    }

    /// The sidebar's rows as shown, top to bottom.
    fn side_entries(&self) -> Vec<SideEntry> {
        let mut entries = Vec::new();
        for (g, group) in self.groups.iter().enumerate() {
            entries.push(SideEntry::Group(g));
            if self.group_is_open(g, group) {
                entries.extend((0..group.items.len()).map(|i| SideEntry::Item(g, i)));
            }
        }
        entries
    }

    fn side_route(&self, entry: SideEntry) -> Option<Route> {
        match entry {
            SideEntry::Group(g) => self.groups.get(g).map(|g| g.route.clone()),
            SideEntry::Item(g, i) => self
                .groups
                .get(g)
                .and_then(|g| g.items.get(i))
                .map(|i| i.route.clone()),
        }
    }

    /// Tab on a page with no tab stops of its own, such as the dashboard, goes to the
    /// sidebar, and Tab in the sidebar goes back to the page. The window's root takes
    /// Tab as an action before any key handler, so it is caught first.
    fn tab_key(cx: &mut Context<Self>) -> Subscription {
        let this = cx.entity().downgrade();
        cx.intercept_keystrokes(move |event, window, cx| {
            let k = &event.keystroke;
            let m = &k.modifiers;
            if k.key != "tab" || m.control || m.alt || m.platform {
                return;
            }
            let Some(this) = this.upgrade() else {
                return;
            };
            this.update(cx, |this, cx| {
                let open_modal =
                    this.search.is_some() || this.shortcuts.is_some() || this.period.is_some();
                if open_modal || !this.focus.is_focused(window) {
                    return;
                }
                if this.sidebar_cursor.is_some() {
                    this.sidebar_key("tab", window, cx);
                } else {
                    this.toggle_sidebar_keys(window, cx);
                }
                cx.stop_propagation();
            });
        })
    }

    /// Alt+S: the keyboard goes to the sidebar, on the page shown's row, or leaves it.
    fn toggle_sidebar_keys(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.sidebar_cursor.take().is_some() {
            self.restore_focus(window, cx);
        } else {
            self.sidebar_hidden = false;
            let mut at = SideEntry::Group(0);
            for (g, group) in self.groups.iter().enumerate() {
                if self.is_active(&group.route) {
                    at = SideEntry::Group(g);
                }
                if let Some(i) = group.items.iter().position(|i| self.is_active(&i.route)) {
                    at = SideEntry::Item(g, i);
                }
            }
            self.sidebar_cursor = Some(at);
            self.focus.focus(window, cx);
        }
        cx.notify();
    }

    /// The sidebar's keys while it has the keyboard: Up and Down move a row, Right goes
    /// into a group's items and Left back to the group, Enter opens the row, Esc leaves.
    /// A compact sidebar's arrows are [`sidebar_mode::step_compact`]'s.
    fn sidebar_key(&mut self, key: &str, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(cursor) = self.sidebar_cursor else {
            return false;
        };
        let entries = self.side_entries();
        let at = entries.iter().position(|e| *e == cursor).unwrap_or(0);
        let mode = sidebar_mode::current(cx);
        let next = match key {
            "down" | "up" | "right" | "left" if mode != SidebarMode::Full => {
                let items: Vec<usize> = self.groups.iter().map(|g| g.items.len()).collect();
                sidebar_mode::step_compact(mode, &items, cursor, key)
            }
            "down" => entries.get(at + 1).copied(),
            "up" => at.checked_sub(1).and_then(|i| entries.get(i)).copied(),
            "right" => match cursor {
                SideEntry::Group(g) if self.groups.get(g).is_some_and(|g| !g.items.is_empty()) => {
                    Some(SideEntry::Item(g, 0))
                }
                _ => None,
            },
            "left" => match cursor {
                SideEntry::Item(g, _) => Some(SideEntry::Group(g)),
                _ => None,
            },
            "enter" | "space" => {
                self.sidebar_cursor = None;
                match self.side_route(cursor) {
                    Some(route) => self.open(Nav::Route(route), true, window, cx),
                    None => self.restore_focus(window, cx),
                }
                cx.notify();
                return true;
            }
            "escape" => {
                self.sidebar_cursor = None;
                self.restore_focus(window, cx);
                cx.notify();
                return true;
            }
            // Tab goes on, out of the sidebar, to the page.
            "tab" => {
                self.sidebar_cursor = None;
                self.restore_focus(window, cx);
                cx.notify();
                return true;
            }
            _ => return false,
        };
        if let Some(next) = next {
            self.sidebar_cursor = Some(next);
            cx.notify();
        }
        true
    }

    fn render_sidebar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let company = self.session.borrow().company_name();
        let colors = books::sidebar_colors();
        let (hover, active_bg, mark) = (colors.hover, colors.active, colors.mark);
        let mut children: Vec<AnyElement> = Vec::new();
        let cursor = self.sidebar_cursor;
        let mark_cursor = move |d: Stateful<Div>, here: bool| {
            d.when(here, |d| d.bg(hover).border_1().border_color(mark))
        };
        for (g, group) in self.groups.iter().enumerate() {
            let open = self.group_is_open(g, group);
            let active = self.is_active(&group.route)
                || group.items.iter().any(|item| self.is_active(&item.route));
            // `isGroupActive(group) && !group.items`: the row itself is the page.
            let marked = active && group.items.is_empty();
            let route = group.route.clone();
            children.push(
                div()
                    .id(("group", g))
                    .h_flex()
                    .h_10()
                    .px_4()
                    .cursor_pointer()
                    .hover(|d| d.bg(hover))
                    .when(marked, |d| {
                        d.bg(active_bg).border_l_4().border_color(mark).pl(px(12.))
                    })
                    .child(
                        img(books::sidebar_icon(group.icon, active))
                            .size_5()
                            .flex_none(),
                    )
                    .child(
                        div()
                            .ml_2()
                            .text_14()
                            .text_color(if marked {
                                colors.active_group
                            } else {
                                colors.group
                            })
                            .child(t(&group.label)),
                    )
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.open(Nav::Route(route.clone()), true, window, cx)
                    }))
                    .map(|d| mark_cursor(d, cursor == Some(SideEntry::Group(g))))
                    .into_any_element(),
            );
            if !open {
                continue;
            }
            for (i, item) in group.items.iter().enumerate() {
                let active = self.is_active(&item.route);
                let route = item.route.clone();
                children.push(
                    div()
                        .id(("item", g * 100 + i))
                        .h_flex()
                        .h_10()
                        .pl_10()
                        .text_13()
                        .cursor_pointer()
                        .hover(|d| d.bg(hover))
                        .when(active, |d| {
                            d.bg(active_bg)
                                .text_color(colors.active_item)
                                .border_l_4()
                                .border_color(mark)
                                .pl(px(36.))
                        })
                        .when(!active, |d| d.text_color(colors.item))
                        .child(t(&item.label))
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.open(Nav::Route(route.clone()), true, window, cx)
                        }))
                        .map(|d| mark_cursor(d, cursor == Some(SideEntry::Item(g, i))))
                        .into_any_element(),
                );
            }
        }
        let link_color = colors.link;
        div()
            .v_flex()
            .w(books::W_SIDEBAR)
            .h_full()
            .flex_none()
            .py_2()
            .justify_between()
            .bg(colors.background)
            .border_r_1()
            .border_color(colors.border)
            .child(
                div()
                    .v_flex()
                    .flex_1()
                    .min_h_0()
                    .child(
                        div()
                            .px_4()
                            .mt_2()
                            .mb_4()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(colors.company)
                            .whitespace_nowrap()
                            .overflow_hidden()
                            .child(company),
                    )
                    .child(
                        div()
                            .id("sidebar-items")
                            .v_flex()
                            .flex_1()
                            .overflow_y_scroll()
                            .children(children),
                    ),
            )
            .child(
                div()
                    .v_flex()
                    .gap_2()
                    .py_2()
                    .px_4()
                    // Not in Books: the one-time ask for a star (`crate::star_ask`).
                    .children(crate::star_ask::card(cx))
                    .children(self.foot_links(false, cx))
                    // Where Books shows "dev mode": `text-xs text-gray-500`. The buttons are
                    // beside it, so an update under it has the sidebar's whole width.
                    .child(
                        div()
                            .h_flex()
                            .justify_between()
                            .text_12()
                            .text_color(colors.version)
                            .child(format!("v{}", latte_core::VERSION))
                            .child(
                                div()
                                    .h_flex()
                                    .child(self.compact_button(link_color, hover, cx))
                                    .child(self.hide_button(link_color, hover, cx)),
                            ),
                    )
                    // Not in Books: a newer version to update to (`crate::updater`).
                    .children(crate::updater::sidebar_notice(cx).map(|notice| {
                        use crate::updater::Notice;
                        let notice_div = div()
                            .id("update-notice")
                            .text_12()
                            .font_weight(FontWeight::MEDIUM);
                        match notice {
                            Notice::Available { text, failed } => notice_div
                                .text_color(if failed {
                                    books::color("red", 500)
                                } else {
                                    books::color("blue", 500)
                                })
                                .cursor_pointer()
                                .hover(|d| d.underline())
                                .on_click(|_, _, cx| crate::updater::open_dialog(cx))
                                .child(text),
                            Notice::Updating { text, fraction } => notice_div
                                .v_flex()
                                .gap_1()
                                .text_color(books::color("blue", 500))
                                .child(text)
                                .child(crate::widgets::progress_bar(fraction)),
                        }
                    })),
            )
    }

    /// The sidebar's button that hides it.
    fn hide_button(&self, color: Hsla, hover: Hsla, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .id("hide-sidebar")
            .p_1()
            .rounded(books::radius())
            .cursor_pointer()
            .hover(move |d| d.bg(hover))
            .tooltip(sidebar_tooltip)
            .child(books::icon("chevrons-left", px(16.), color))
            .on_click(cx.listener(|this, _, window, cx| this.hide_sidebar(true, window, cx)))
    }

    /// Hides the sidebar or shows it. Hidden, it can't keep the keyboard, nor a menu open.
    fn hide_sidebar(&mut self, hidden: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.sidebar_hidden = hidden;
        if self.sidebar_cursor.take().is_some() {
            self.restore_focus(window, cx);
        }
        cx.notify();
    }

    /// The sidebar's button that makes it compact, or full again.
    fn compact_button(&self, color: Hsla, hover: Hsla, cx: &mut Context<Self>) -> impl IntoElement {
        let text = if sidebar_mode::current(cx) == SidebarMode::Full {
            "Compact sidebar"
        } else {
            "Full sidebar"
        };
        div()
            .id("compact-sidebar")
            .p_1()
            .rounded(books::radius())
            .cursor_pointer()
            .hover(move |d| d.bg(hover))
            .tooltip(move |window, cx| {
                Tooltip::new(crate::widgets::key_hint(t(text), &[shortcuts::ALT, "H"]))
                    .build(window, cx)
            })
            .child(books::icon("sidebar", px(16.), color))
            .on_click(cx.listener(|this, _, window, cx| this.switch_sidebar(window, cx)))
    }

    /// Alt+H: from the full sidebar to the compact one, and back; a hidden one is shown.
    fn switch_sidebar(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.bar_group = None;
        self.hide_sidebar(false, window, cx);
        sidebar_mode::switch(cx);
    }

    /// The links at the sidebar's foot: Settings, Help, Keyboard Shortcuts, Change DB and
    /// Report Issue. Compact, they are icons named by a tooltip.
    fn foot_links(&self, compact: bool, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let colors = books::sidebar_colors();
        let (color, hover) = (colors.link, colors.link_hover);
        let link = |id: &'static str, icon: &'static str, label: &'static str, active: bool| {
            // Ctrl+/ shows the shortcuts, so its tooltip says so in the full sidebar too.
            let keys: &'static [&'static str] = match id {
                "shortcuts" => &[shortcuts::PMOD, "/"],
                "settings" => &[shortcuts::PMOD, ","],
                "help" => &["F1"],
                "change-db" => &["F3"],
                _ => &[],
            };
            div()
                .id(id)
                .h_flex()
                .gap_1()
                .text_12()
                .text_color(if active { hover } else { color })
                .cursor_pointer()
                .hover(|d| d.text_color(hover))
                .group(id)
                .child(
                    books::icon(icon, px(16.), if compact && active { hover } else { color })
                        .group_hover(id, |s| s.text_color(hover)),
                )
                .when(!compact, |d| d.child(t(label)))
                .when(compact, |d| d.p_1())
                .when(compact || id == "shortcuts", |d| {
                    d.tooltip(move |window, cx| {
                        let text = if keys.is_empty() {
                            t(label).into()
                        } else {
                            crate::widgets::key_hint(t(label), keys)
                        };
                        Tooltip::new(text).build(window, cx)
                    })
                })
        };
        let on_settings = matches!(self.highlight, Route::Settings { .. });
        vec![
            // Latte's own: Settings, a click away. Books has it in the Setup group.
            link("settings", "settings", "Settings", on_settings)
                .on_click(cx.listener(|this, _, window, cx| {
                    this.open(Nav::Route(Route::Settings { tab: None }), true, window, cx)
                }))
                .into_any_element(),
            link("help", "help-circle", "Help", false)
                .on_click(cx.listener(|this, _, _, cx| this.open_docs(cx)))
                .into_any_element(),
            // Latte's own: a page of its own, named so it can't be missed.
            link(
                "shortcuts",
                "command",
                "Keyboard Shortcuts",
                self.highlight == Route::Shortcuts,
            )
            .on_click(cx.listener(|this, _, window, cx| {
                this.open(Nav::Route(Route::Shortcuts), true, window, cx)
            }))
            .into_any_element(),
            link("change-db", "database", "Change DB", false)
                .on_click(cx.listener(|_, _, _, cx| cx.emit(ChangeFile)))
                .into_any_element(),
            link("report-issue", "flag", "Report Issue", false)
                .on_click(|_, _, cx| {
                    let info = crate::widgets::report_info();
                    cx.open_url(&latte_core::views::report::issue_url(None, &info))
                })
                .into_any_element(),
        ]
    }

    /// The group of the page shown, if it is in one.
    fn active_group(&self) -> Option<usize> {
        self.groups.iter().position(|group| {
            self.is_active(&group.route) || group.items.iter().any(|i| self.is_active(&i.route))
        })
    }

    /// The row the keyboard is on, while the sidebar has the keyboard, and the group whose
    /// pages a compact sidebar shows.
    fn compact_state(&self, window: &Window, cx: &App) -> (Option<SideEntry>, Option<usize>) {
        let cursor = self
            .sidebar_cursor
            .filter(|_| self.focus.is_focused(window));
        let mode = sidebar_mode::current(cx);
        let shown = sidebar_mode::shown_group(mode, cursor, self.bar_group, self.active_group());
        (cursor, shown)
    }

    /// A click on a compact sidebar's icon: shows the group's pages, or opens the group's
    /// own page when it has no others. A click on the icon of the open menu closes it.
    fn click_icon(
        &mut self,
        g: usize,
        event: &ClickEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let closed = self.menu_closed.take();
        let Some(group) = self.groups.get(g) else {
            return;
        };
        if group.items.is_empty() {
            let route = group.route.clone();
            return self.open(Nav::Route(route), true, window, cx);
        }
        if sidebar_mode::current(cx) == SidebarMode::Bar {
            self.sidebar_cursor = None;
            self.bar_group = Some(g);
            self.restore_focus(window, cx);
        } else if !matches!(event, ClickEvent::Mouse(e) if closed == Some((g, e.down.position))) {
            // The menu takes the keyboard, so the arrows and Esc work in it.
            self.sidebar_cursor = Some(SideEntry::Group(g));
            self.focus.focus(window, cx);
        }
        cx.notify();
    }

    /// The compact sidebar: the groups' icons over the foot's, each named by a tooltip.
    fn render_compact(&self, window: &Window, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = books::sidebar_colors();
        let (hover, mark) = (colors.hover, colors.mark);
        let menus = sidebar_mode::current(cx) == SidebarMode::Menus;
        let active = self.active_group();
        let (cursor, shown) = self.compact_state(window, cx);
        let mut icons: Vec<AnyElement> = Vec::new();
        for (g, group) in self.groups.iter().enumerate() {
            let menu = (menus && shown == Some(g)).then(|| self.render_menu(g, group, cursor, cx));
            let label = t(&group.label);
            icons.push(
                div()
                    .relative()
                    .flex_none()
                    .child(
                        div()
                            .id(("icon", g))
                            .relative()
                            .h_10()
                            .w_full()
                            .flex()
                            .items_center()
                            .justify_center()
                            .cursor_pointer()
                            .hover(|d| d.bg(hover))
                            .when(shown == Some(g), |d| d.bg(hover))
                            .when(active == Some(g), |d| {
                                d.bg(colors.active).child(
                                    div()
                                        .absolute()
                                        .left_0()
                                        .top_0()
                                        .h_full()
                                        .w(px(4.))
                                        .bg(mark),
                                )
                            })
                            .when(cursor == Some(SideEntry::Group(g)), |d| {
                                d.border_1().border_color(mark)
                            })
                            .child(
                                img(books::sidebar_icon(group.icon, active == Some(g)))
                                    .size_5()
                                    .flex_none(),
                            )
                            // The menu has the group's name.
                            .when(menu.is_none(), |d| {
                                d.tooltip(move |window, cx| {
                                    Tooltip::new(label.clone()).build(window, cx)
                                })
                            })
                            .on_click(cx.listener(move |this, event, window, cx| {
                                this.click_icon(g, event, window, cx)
                            })),
                    )
                    .children(menu)
                    .into_any_element(),
            );
        }
        div()
            .v_flex()
            .w(books::W_SIDEBAR_COMPACT)
            .h_full()
            .flex_none()
            .py_2()
            .bg(colors.background)
            .border_r_1()
            .border_color(colors.border)
            .child(
                div()
                    .id("sidebar-icons")
                    .v_flex()
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .children(icons),
            )
            .child(
                div()
                    .v_flex()
                    .flex_none()
                    .items_center()
                    .pt_2()
                    .gap_1()
                    .children(crate::updater::sidebar_notice(cx).map(|notice| {
                        use crate::updater::Notice;
                        let available = matches!(notice, Notice::Available { .. });
                        let failed = matches!(notice, Notice::Available { failed: true, .. });
                        let color = if failed { "red" } else { "blue" };
                        div()
                            .id("update-notice")
                            .p_1()
                            .child(books::icon("download", px(16.), books::color(color, 500)))
                            // Read as it's drawn, so a download's percent moves on.
                            .tooltip(|window, cx| {
                                Tooltip::element(|_, cx| {
                                    let notice = crate::updater::sidebar_notice(cx);
                                    div().children(notice.map(Notice::text))
                                })
                                .build(window, cx)
                            })
                            .when(available, |d| {
                                d.cursor_pointer()
                                    .on_click(|_, _, cx| crate::updater::open_dialog(cx))
                            })
                    }))
                    .children(self.foot_links(true, cx))
                    .child(self.compact_button(colors.link, hover, cx))
                    .child(self.hide_button(colors.link, hover, cx)),
            )
    }

    /// The compact sidebar's menu of a group's pages, beside its icon.
    fn render_menu(
        &self,
        g: usize,
        group: &SidebarGroup,
        cursor: Option<SideEntry>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let colors = books::sidebar_colors();
        let (hover, mark) = (colors.hover, colors.mark);
        let items = group.items.iter().enumerate().map(|(i, item)| {
            let active = self.is_active(&item.route);
            let route = item.route.clone();
            div()
                .id(("menu-item", i))
                .h_flex()
                .h_8()
                .px_3()
                .text_13()
                .whitespace_nowrap()
                .cursor_pointer()
                .rounded(books::radius())
                .border_1()
                .border_color(if cursor == Some(SideEntry::Item(g, i)) {
                    mark
                } else {
                    transparent_black()
                })
                .hover(|d| d.bg(hover))
                .text_color(colors.item)
                .when(active, |d| {
                    d.bg(colors.active).text_color(colors.active_item)
                })
                .child(t(&item.label))
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.open(Nav::Route(route.clone()), true, window, cx)
                }))
        });
        let panel = div()
            .id("sidebar-menu")
            .occlude()
            .v_flex()
            .min_w(px(180.))
            .ml_1()
            .p_1()
            .bg(colors.background)
            .border_1()
            .border_color(colors.border)
            .rounded(books::radius_lg())
            .shadow(books::shadow_lg())
            .child(
                div()
                    .h_flex()
                    .h_8()
                    .px_3()
                    .text_13()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(colors.company)
                    .child(t(&group.label)),
            )
            .children(items)
            .on_mouse_down_out(
                cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                    this.menu_closed = Some((g, event.position));
                    this.sidebar_cursor = None;
                    this.restore_focus(window, cx);
                    cx.notify();
                }),
            );
        div()
            .absolute()
            .top_0()
            .left(books::W_SIDEBAR_COMPACT)
            .child(deferred(anchored().snap_to_window().child(panel)).with_priority(1))
            .into_any_element()
    }

    /// The compact sidebar's bar over the page: the pages of the group picked, else of the
    /// page shown. It stays when there are none, so the page doesn't move.
    fn render_bar(&self, window: &Window, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = books::sidebar_colors();
        let (hover, mark) = (colors.hover, colors.mark);
        let (cursor, shown) = self.compact_state(window, cx);
        let shown = shown.and_then(|g| self.groups.get(g).map(|group| (g, group)));
        let title = match shown {
            Some((_, group)) => t(&group.label),
            None => self.session.borrow().company_name(),
        };
        let mut items: Vec<AnyElement> = Vec::new();
        if let Some((g, group)) = shown {
            for (i, item) in group.items.iter().enumerate() {
                let active = self.is_active(&item.route);
                let route = item.route.clone();
                items.push(
                    div()
                        .id(("bar-item", g * 100 + i))
                        .h_flex()
                        .flex_none()
                        .h_8()
                        .px_3()
                        .text_13()
                        .whitespace_nowrap()
                        .cursor_pointer()
                        .rounded(books::radius())
                        .border_1()
                        .border_color(if cursor == Some(SideEntry::Item(g, i)) {
                            mark
                        } else {
                            transparent_black()
                        })
                        .hover(|d| d.bg(hover))
                        .text_color(colors.item)
                        .when(active, |d| {
                            d.bg(colors.active)
                                .text_color(colors.active_item)
                                .font_weight(FontWeight::MEDIUM)
                        })
                        .child(t(&item.label))
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.open(Nav::Route(route.clone()), true, window, cx)
                        }))
                        .into_any_element(),
                );
            }
        }
        div()
            .id("sidebar-bar")
            .h_flex()
            .flex_none()
            .w_full()
            .h_10()
            .px_4()
            .gap_1()
            .overflow_x_scroll()
            .bg(colors.background)
            .border_b_1()
            .border_color(colors.border)
            .child(
                div()
                    .flex_none()
                    .mr_2()
                    .text_13()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(colors.company)
                    .whitespace_nowrap()
                    .child(title),
            )
            .children(items)
    }
}

/// The sidebar buttons' tooltip, which names the shortcut.
fn sidebar_tooltip(window: &mut Window, cx: &mut App) -> AnyView {
    Tooltip::new(format!("{} (Shift+H)", t("Toggle sidebar"))).build(window, cx)
}

/// Hides or shows the sidebar: the Template Builder's edit mode hides it.
pub fn set_sidebar_hidden(hidden: bool, cx: &mut App) {
    if let Some(desk) = cx.try_global::<NavState>().and_then(|n| n.desk.upgrade()) {
        desk.update(cx, |desk, cx| {
            desk.sidebar_hidden = hidden;
            cx.notify();
        });
    }
}

/// What the page headers' back and forward buttons need from the desk
/// (`PageHeaderNavGroup.vue`).
pub struct NavState {
    pub desk: WeakEntity<Desk>,
    pub can_back: bool,
    pub can_forward: bool,
}

impl Global for NavState {}

/// Opens a route from outside a page, such as a toast's action: Books' "View Accounting
/// Entries" after a submit (`getSubmitSuccessToastAction`) opens the General Ledger so.
#[allow(dead_code)]
pub fn navigate(route: Route, window: &mut Window, cx: &mut App) {
    if let Some(desk) = cx.try_global::<NavState>().and_then(|n| n.desk.upgrade()) {
        desk.update(cx, |desk, cx| {
            desk.open(Nav::Route(route), true, window, cx)
        });
    }
}

impl Desk {
    pub fn go_back(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.back(window, cx);
    }

    /// Opens the search window, with the index made afresh.
    /// A new entry of a new-entry key's type, with the values it starts with.
    fn new_entry(&mut self, entry: &NewEntryKey, window: &mut Window, cx: &mut Context<Self>) {
        let values: latte_db::DocValueMap = entry
            .values
            .iter()
            .map(|(field, value)| ((*field).to_owned(), DocValue::Text((*value).to_owned())))
            .collect();
        let doc = self.session.borrow().fyo.get_new_doc(entry.schema, values);
        // From an entry, the new one takes its place, so Esc and Back return to where the
        // first was opened from rather than through each entry the keys opened.
        let remember = !matches!(self.route, Route::Form { .. });
        match doc {
            Ok(doc) => self.open(Nav::Doc(doc), remember, window, cx),
            Err(e) => {
                self.error = Some(e.to_string());
                cx.notify();
            }
        }
    }

    pub fn open_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let bar = cx.new(|cx| SearchBar::new(&self.session, window, cx));
        let subscription =
            cx.subscribe_in(&bar, window, |this, _, event: &SearchEvent, window, cx| {
                this.search = None;
                if let SearchEvent::Open(target) = event {
                    match target {
                        SearchTarget::Route(route) => {
                            this.open(Nav::Route(route.clone()), true, window, cx)
                        }
                        SearchTarget::NewDoc { schema, values } => {
                            let doc = this
                                .session
                                .borrow()
                                .fyo
                                .get_new_doc(schema, values.clone());
                            match doc {
                                Ok(doc) => this.open(Nav::Doc(doc), true, window, cx),
                                Err(e) => this.error = Some(e.to_string()),
                            }
                        }
                    }
                }
                this.restore_focus(window, cx);
                cx.notify();
            });
        self.search = Some((bar, subscription));
        cx.notify();
    }

    /// Alt+F2: the working period's dialog. Set, a report open now starts again with it.
    fn open_period(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let dialog = cx.new(|cx| WorkingPeriodDialog::new(self.session.clone(), window, cx));
        let subscription = cx.subscribe_in(
            &dialog,
            window,
            |this, _, event: &PeriodEvent, window, cx| {
                if let PeriodEvent::Set(period) = event {
                    this.session.borrow_mut().working_period = *period;
                    if matches!(this.route, Route::Report(_) | Route::FilteredReport { .. }) {
                        this.open(Nav::Route(this.route.clone()), false, window, cx);
                    }
                }
                this.period = None;
                this.restore_focus(window, cx);
                cx.notify();
            },
        );
        self.period = Some((dialog, subscription));
        cx.notify();
    }

    pub fn go_forward(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(route) = self.forward.pop() {
            self.history.push(self.route.clone());
            self.open(Nav::Route(route), false, window, cx);
        }
    }
}

impl Render for Desk {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.groups = sidebar::sidebar(&self.session.borrow().fyo);
        cx.set_global(NavState {
            desk: cx.entity().downgrade(),
            can_back: !self.history.is_empty(),
            can_forward: !self.forward.is_empty(),
        });
        let mode = sidebar_mode::current(cx);
        div()
            .size_full()
            .h_flex()
            .relative()
            .track_focus(&self.focus)
            // The global shortcuts (`ShortcutsHelper.vue`'s Global group).
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                let k = &event.keystroke;
                let pmod = k.modifiers.control || k.modifiers.platform;
                let plain_shift = k.modifiers.shift && !pmod && !k.modifiers.alt;
                let open_modal =
                    this.search.is_some() || this.shortcuts.is_some() || this.period.is_some();
                // The sidebar has the keyboard only while the desk has the focus.
                if this.sidebar_cursor.is_some() && !this.focus.is_focused(window) {
                    this.sidebar_cursor = None;
                    cx.notify();
                }
                if this.sidebar_cursor.is_some()
                    && !k.modifiers.modified()
                    && !open_modal
                    && this.sidebar_key(&k.key, window, cx)
                {
                    // Taken by the sidebar.
                } else if k.key == "s"
                    && k.modifiers.alt
                    && !pmod
                    && !k.modifiers.shift
                    && !open_modal
                {
                    // Alt+S: the keyboard goes to the sidebar, or back to the page.
                    this.toggle_sidebar_keys(window, cx);
                } else if k.key == "k" && pmod && !open_modal {
                    // `SearchBar.vue`: Ctrl+K, ⌘K on a Mac.
                    this.open_search(window, cx);
                } else if k.key == "backspace" && plain_shift && !typing(window) && !open_modal {
                    // `PageHeaderNavGroup.vue`: Shift+Backspace goes back.
                    this.back(window, cx);
                } else if k.key == "h" && plain_shift && !typing(window) && !open_modal {
                    // `Sidebar.vue`: Shift+H, unless typing.
                    this.hide_sidebar(!this.sidebar_hidden, window, cx);
                } else if k.key == "h"
                    && k.modifiers.alt
                    && !pmod
                    && !k.modifiers.shift
                    && !open_modal
                {
                    // Latte's own: Alt+H makes the sidebar compact, or full again.
                    this.switch_sidebar(window, cx);
                } else if k.key == "," && pmod && !open_modal {
                    // Latte's own: Ctrl+, (⌘,) opens Settings, as in most desktop apps.
                    this.open(Nav::Route(Route::Settings { tab: None }), true, window, cx);
                } else if k.key == "/" && pmod && this.search.is_none() {
                    // Ctrl+/ (⌘/) shows the keyboard shortcuts over the page, so an entry
                    // in progress stays as it is, and hides them again. On the Keyboard
                    // Shortcuts page itself it goes back.
                    if this.shortcuts.take().is_some() {
                        this.restore_focus(window, cx);
                    } else if this.route == Route::Shortcuts {
                        this.back(window, cx);
                    } else {
                        this.open_shortcuts(window, cx);
                    }
                    cx.notify();
                } else if k.key == "f1" {
                    this.open_docs(cx);
                } else if k.key == "g" && k.modifiers.alt && !pmod && !open_modal {
                    // Alt+G (Go To) opens Quick Search too.
                    this.open_search(window, cx);
                } else if k.key == "f2" && k.modifiers.alt && !pmod && !open_modal {
                    // Alt+F2: the working period reports open with.
                    this.open_period(window, cx);
                } else if k.key == "f3" && !k.modifiers.modified() && !open_modal {
                    // F3: another company.
                    cx.emit(ChangeFile);
                } else if k.key == "f11" && !k.modifiers.modified() && !open_modal {
                    // F11: the company's settings, as Ctrl+, opens them.
                    this.open(Nav::Route(Route::Settings { tab: None }), true, window, cx);
                } else if k.key == "escape"
                    && !k.modifiers.modified()
                    && !typing(window)
                    && !open_modal
                {
                    // Esc goes back a page, where the page has nothing of its own to close.
                    this.back(window, cx);
                } else if let Some(entry) = (!pmod && !k.modifiers.shift && !open_modal)
                    .then(|| {
                        let inventory = single_is_truthy(
                            &this.session.borrow().fyo,
                            "AccountingSettings",
                            "enableInventory",
                        );
                        shortcuts::new_entry_key(&k.key, k.modifiers.alt, inventory)
                    })
                    .flatten()
                {
                    // F4 to F9: a new entry, from anywhere.
                    this.new_entry(entry, window, cx);
                } else {
                    return;
                }
                cx.stop_propagation();
            }))
            .children(self.search.as_ref().map(|(bar, _)| {
                modal(
                    bar.clone(),
                    cx.listener(|this, _, window, cx| {
                        this.search = None;
                        this.restore_focus(window, cx);
                        cx.notify();
                    }),
                    window,
                )
            }))
            .children(self.shortcuts.as_ref().map(|(view, _)| {
                modal(
                    view.clone(),
                    cx.listener(|this, _, window, cx| {
                        this.shortcuts = None;
                        this.restore_focus(window, cx);
                        cx.notify();
                    }),
                    window,
                )
            }))
            .children(self.period.as_ref().map(|(dialog, _)| {
                modal(
                    dialog.clone(),
                    cx.listener(|this, _, window, cx| {
                        this.period = None;
                        this.restore_focus(window, cx);
                        cx.notify();
                    }),
                    window,
                )
            }))
            .when(!self.sidebar_hidden, |d| {
                if mode == SidebarMode::Full {
                    d.child(self.render_sidebar(cx))
                } else {
                    d.child(self.render_compact(window, cx))
                }
            })
            .child(
                div()
                    .v_flex()
                    .flex_1()
                    .h_full()
                    .overflow_hidden()
                    .bg(white())
                    .when(!self.sidebar_hidden && mode == SidebarMode::Bar, |d| {
                        d.child(self.render_bar(window, cx))
                    })
                    .children(self.error.clone().map(|e| error_message(e, cx)))
                    // Only the height that's left: a page takes all of what it's given, so
                    // under the bar its end would be out of the window.
                    .child(div().v_flex().flex_1().min_h_0().child(self.page.clone())),
            )
            .when(self.sidebar_hidden, |d| {
                // Desk.vue's Show Sidebar button, which Books leaves unseen until hovered;
                // here it is always shown, so a hidden sidebar can be found again.
                d.child(
                    div()
                        .id("show-sidebar")
                        .absolute()
                        .bottom_0()
                        .left_0()
                        .m_4()
                        .p_1()
                        .rounded(books::radius())
                        .border_1()
                        .border_color(gray(200))
                        .bg(white())
                        .text_color(gray(600))
                        .cursor_pointer()
                        .hover(|d| d.bg(gray(100)).shadow_md())
                        .tooltip(sidebar_tooltip)
                        .child(books::icon("chevrons-right", px(16.), gray(600)))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.sidebar_hidden = false;
                            cx.notify();
                        })),
                )
            })
    }
}
