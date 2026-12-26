//! Settings: `src/pages/Settings/Settings.vue` @ v0.36.0. A tab for each settings
//! document, and one Save for all of them.
//!
//! As in Books, the tab's settings are a 600px card titled by the tab, with the tabs at
//! its foot.
//!
//! Differences from Books:
//! - Saved settings take effect at once, said in a toast; Books asks to reload the window.
//!   Ctrl+S (⌘S) saves, as in Books.
//! - There is no ERPNext Sync tab.
//! - The company's name can be changed in General; the window title and the recent files
//!   follow it.
//! - System has Updates: whether Latte Books checks GitHub for a newer version, and Check
//!   Now (`crate::updater`).
//! - System's Version is Latte Books' own; the Frappe Books version the file is kept at is
//!   under Compatibility, at the end (`latte_core::views::field::form_layout`).
//! - A country can add tabs after General (`latte_core::region::SettingsTab`), as India adds
//!   GST: a tab of a settings form, such as AccountingSettings' GST tab, so General and GST
//!   are one document, saved together, with sections under it that link to a list or run
//!   a set-up.

use std::collections::HashMap;

use crate::books::{self, Text as _, black, gray, white};
use crate::sidebar_mode::{self, SidebarMode};
use crate::theme;
use crate::widgets::{Button, DialogButton, Kind as DialogKind, Toast, dialog, show_toast};
use gpui_kit::component::*;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::i18n::t;
use latte_core::Fyo;
use latte_core::fyo::model::helpers::is_truthy;
use latte_core::region::{SettingsButton, SettingsTab};

use crate::form::FormPage;
use crate::session::Shared;
use crate::widgets::page_header;
use crate::{Nav, Navigate};
use latte_core::views::sidebar::Route;

/// A tab of Settings: its id, which a route names, the settings schema it shows, and its
/// label.
#[derive(Clone, Copy)]
struct Tab {
    id: &'static str,
    schema: &'static str,
    label: &'static str,
}

/// Not in Books: Appearance, which shows no settings document but the theme, Dark Mode
/// and the sidebar's layout.
const APPEARANCE: &str = "Appearance";

const TABS: [Tab; 7] = [
    Tab {
        id: "AccountingSettings",
        schema: "AccountingSettings",
        label: "General",
    },
    Tab {
        id: "InventorySettings",
        schema: "InventorySettings",
        label: "Inventory",
    },
    Tab {
        id: "Defaults",
        schema: "Defaults",
        label: "Defaults",
    },
    Tab {
        id: "POSSettings",
        schema: "POSSettings",
        label: "POS Settings",
    },
    Tab {
        id: "PrintSettings",
        schema: "PrintSettings",
        label: "Print",
    },
    Tab {
        id: APPEARANCE,
        schema: "",
        label: "Appearance",
    },
    Tab {
        id: "SystemSettings",
        schema: "SystemSettings",
        label: "System",
    },
];

/// What Appearance's keys act on; Tab moves between them.
#[derive(Clone, Copy, PartialEq)]
enum Stop {
    /// The theme cards: Left and Right pick one.
    Theme,
    /// Dark Mode: Space or Enter turns it on or off.
    DarkMode,
    /// The sidebar's layouts: Left and Right pick one.
    Sidebar,
}

impl Stop {
    const ALL: [Stop; 3] = [Stop::Theme, Stop::DarkMode, Stop::Sidebar];
}

/// The one after `current` in `all`, or before it, going round.
fn beside<T: Copy + PartialEq>(all: &[T], current: T, forward: bool) -> T {
    let n = all.len();
    let at = all.iter().position(|x| *x == current).unwrap_or(0);
    all[(at + if forward { 1 } else { n - 1 }) % n]
}

pub struct SettingsPage {
    session: Shared,
    tab: &'static str,
    forms: HashMap<&'static str, Entity<FormPage>>,
    error: Option<String>,
    /// Whether System's Advanced section is unfolded; it starts folded.
    advanced_open: bool,
    /// On Appearance, what the keys act on.
    stop: Stop,
    focus: FocusHandle,
    /// Appearance's Tab, caught before the window's root takes it.
    _tab_key: Subscription,
    _subscriptions: Vec<Subscription>,
}

impl EventEmitter<Navigate> for SettingsPage {}

impl SettingsPage {
    /// Settings at the tab `tab` names (a settings schema, or a country's tab such as GST),
    /// or at the first tab.
    pub fn new(
        session: Shared,
        tab: Option<&str>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let mut page = Self {
            session,
            tab: TABS[0].id,
            forms: HashMap::new(),
            error: None,
            advanced_open: false,
            stop: Stop::Theme,
            focus: cx.focus_handle(),
            _tab_key: Self::tab_key(cx),
            _subscriptions: Vec::new(),
        };
        let tab = page
            .tabs()
            .into_iter()
            .find(|t| Some(t.id) == tab)
            .map_or(TABS[0].id, |t| t.id);
        page.show(tab, window, cx);
        page
    }

    /// The company's country's tabs whose field its schemas have.
    fn region_tabs(&self) -> Vec<SettingsTab> {
        let s = self.session.borrow();
        s.fyo
            .region()
            .settings_tabs()
            .into_iter()
            .filter(|t| {
                s.fyo
                    .schema(t.schema)
                    .is_some_and(|schema| schema.field(t.field).is_some())
            })
            .collect()
    }

    /// The tabs shown: the country's after General, Inventory only with inventory on, POS
    /// only with POS on.
    fn tabs(&self) -> Vec<Tab> {
        let region_tabs = self.region_tabs().into_iter().map(|t| Tab {
            id: t.id,
            schema: t.schema,
            label: t.label,
        });
        let s = self.session.borrow();
        let setting =
            |schema: &str, field: &str| is_truthy(s.fyo.get_value(schema, None, field).as_ref());
        let inventory = setting("AccountingSettings", "enableInventory");
        let pos = setting("InventorySettings", "enablePointOfSale");
        let mut tabs: Vec<Tab> = TABS
            .iter()
            .filter(|t| match t.id {
                "InventorySettings" => inventory,
                "POSSettings" => pos,
                _ => true,
            })
            .filter(|t| t.id == APPEARANCE || s.fyo.schema(t.schema).is_some())
            .copied()
            .collect();
        tabs.splice(1.min(tabs.len())..1.min(tabs.len()), region_tabs);
        tabs
    }

    /// The field whose tab of the form a Settings tab shows: a country tab's, or the
    /// form's first.
    fn tab_field(&self, id: &str) -> Option<&'static str> {
        self.region_tabs()
            .into_iter()
            .find(|t| t.id == id)
            .map(|t| t.field)
    }

    fn show(&mut self, id: &'static str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(schema) = self.tabs().iter().find(|t| t.id == id).map(|t| t.schema) else {
            return;
        };
        self.tab = id;
        if id == APPEARANCE {
            // Appearance has no form to hold the focus: Settings keeps it, for its keys.
            self.stop = Stop::Theme;
            self.focus.focus(window, cx);
            cx.notify();
            return;
        }
        if !self.forms.contains_key(schema) {
            match FormPage::build(&self.session, schema, None, latte_db::DocValueMap::new()) {
                Ok(doc) => {
                    let session = self.session.clone();
                    let form = cx.new(|cx| FormPage::new(session, doc, window, cx).embedded());
                    self._subscriptions.push(cx.subscribe_in(
                        &form,
                        window,
                        |_, _, event: &Navigate, _, cx| cx.emit(Navigate(event.0.clone())),
                    ));
                    self.forms.insert(schema, form);
                }
                Err(e) => self.error = Some(e),
            }
        }
        if let Some(form) = self.forms.get(schema) {
            let field = self.tab_field(id);
            form.update(cx, |form, cx| form.show_tab_of(field, window, cx));
        }
        cx.notify();
    }

    /// The schema the shown tab shows.
    fn schema(&self) -> &'static str {
        self.tabs()
            .iter()
            .find(|t| t.id == self.tab)
            .map_or(TABS[0].schema, |t| t.schema)
    }

    /// Runs a country section's set-up, and says what it added.
    fn run_set_up(
        &mut self,
        run: fn(&mut Fyo) -> Result<Vec<String>, latte_core::Error>,
        nothing_added: &'static str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let added = {
            let mut s = self.session.borrow_mut();
            run(&mut s.fyo)
        };
        match added {
            Ok(added) => {
                self.error = None;
                let message = if added.is_empty() {
                    t(nothing_added)
                } else {
                    format!("{} {}", t("Added"), added.join(", "))
                };
                show_toast(Toast::new(message, DialogKind::Success).short(), window, cx);
            }
            Err(e) => self.error = Some(e.to_string()),
        }
        cx.notify();
    }

    /// The sections under a country's tab, such as GST's Tax Templates and Reverse Charge.
    fn region_sections(&self, cx: &mut Context<Self>) -> Option<Div> {
        let tab = self.region_tabs().into_iter().find(|t| t.id == self.tab)?;
        let s = self.session.borrow();
        let mut panel = div()
            .v_flex()
            .p_4()
            .gap_2()
            .border_t_1()
            .border_color(gray(200))
            .when(!s.fyo.region().verified(), |d| {
                d.child(
                    div()
                        .text_12()
                        .text_color(gray(600))
                        .child(t(latte_core::region::UNVERIFIED)),
                )
            });
        for (i, section) in tab.sections.into_iter().enumerate() {
            panel = panel
                .child(
                    div()
                        .when(i > 0, |d| d.mt_2())
                        .text_13()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(gray(900))
                        .child(t(section.title)),
                )
                .child(
                    div()
                        .text_12()
                        .text_color(gray(600))
                        .child(t((section.text)(&s.fyo))),
                );
            let button = match section.button {
                Some(SettingsButton::OpenList {
                    label,
                    schema,
                    title,
                }) => Some(
                    Button::new(ElementId::Name(format!("settings-open-{schema}").into()))
                        .label(t(label))
                        .on_click(cx.listener(move |_, _, _, cx| {
                            cx.emit(Navigate(Nav::Route(Route::list(schema, title, None))))
                        })),
                ),
                Some(SettingsButton::Run {
                    label,
                    shown,
                    run,
                    nothing_added,
                }) if shown(&s.fyo) => Some(
                    Button::new(ElementId::Name(format!("settings-run-{i}").into()))
                        .label(t(label))
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.run_set_up(run, nothing_added, window, cx)
                        })),
                ),
                _ => None,
            };
            if let Some(button) = button {
                panel = panel.child(div().h_flex().child(button));
            }
        }
        Some(panel)
    }

    /// Not in Books: Appearance's Theme, a card for each theme (`crate::theme`). A theme
    /// is used as soon as it is picked, and kept in Latte's config, not in the file.
    fn themes(&self, _cx: &mut Context<Self>) -> Div {
        div()
            .v_flex()
            .p_4()
            .gap_2()
            .border_1()
            .rounded(books::radius_lg())
            .border_color(if self.stop == Stop::Theme {
                gray(500)
            } else {
                transparent_black()
            })
            .child(
                div()
                    .text_13()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(gray(900))
                    .child(t("Theme")),
            )
            .child(theme::cards())
    }

    /// Appearance's Dark Mode: SystemSettings' `darkMode`, saved and used at once. The
    /// Default theme follows it; the others have their own light or dark.
    fn dark_mode(&self, cx: &mut Context<Self>) -> Div {
        let on = self.session.borrow().dark_mode();
        let follows = theme::current() == theme::ThemeId::Default;
        div()
            .v_flex()
            .p_4()
            .gap_2()
            .border_t_1()
            .border_color(gray(200))
            .child(
                div()
                    .id("dark-mode")
                    .h_flex()
                    .gap_2()
                    .p_1()
                    .rounded(books::radius())
                    .border_1()
                    .border_color(if self.stop == Stop::DarkMode {
                        gray(500)
                    } else {
                        transparent_black()
                    })
                    .cursor_pointer()
                    .child(crate::widgets::check_box(on))
                    .child(div().text_13().text_color(gray(800)).child(t("Dark Mode")))
                    .on_click(
                        cx.listener(move |this, _, window, cx| this.set_dark_mode(!on, window, cx)),
                    ),
            )
            .child(div().text_12().text_color(gray(600)).child(t(if follows {
                "Draws the Default theme dark."
            } else {
                "Used by the Default theme. The other themes keep their own colours."
            })))
    }

    /// Not in Books: Appearance's Sidebar, a card for each layout (`crate::sidebar_mode`),
    /// used and kept as the theme is.
    fn sidebar(&self, cx: &mut Context<Self>) -> Div {
        let hint = crate::widgets::key_hint(
            t("Switch between the full and the compact sidebar"),
            &[latte_core::views::shortcuts::ALT, "H"],
        );
        div().border_t_1().border_color(gray(200)).child(
            div()
                .v_flex()
                .p_4()
                .gap_2()
                .border_1()
                .rounded(books::radius_lg())
                .border_color(if self.stop == Stop::Sidebar {
                    gray(500)
                } else {
                    transparent_black()
                })
                .child(
                    div()
                        .text_13()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(gray(900))
                        .child(t("Sidebar")),
                )
                .child(sidebar_mode::cards(cx))
                .child(div().text_12().text_color(gray(600)).child(hint)),
        )
    }

    /// On Appearance, Tab (or Shift+Tab) moves between the themes, Dark Mode and the
    /// sidebar's layouts.
    fn tab_key(cx: &mut Context<Self>) -> Subscription {
        let this = cx.entity().downgrade();
        cx.intercept_keystrokes(move |event, window, cx| {
            let k = &event.keystroke;
            let m = &k.modifiers;
            if k.key != "tab" || m.control || m.alt || m.platform {
                return;
            }
            this.update(cx, |this, cx| {
                if this.tab == APPEARANCE && this.focus.is_focused(window) {
                    this.stop = beside(&Stop::ALL, this.stop, !m.shift);
                    cx.notify();
                    cx.stop_propagation();
                }
            })
            .ok();
        })
    }

    /// Appearance's keys: Left and Right pick the theme or the sidebar's layout before or
    /// after, Space and Enter turn Dark Mode on or off.
    fn appearance_key(&mut self, key: &str, window: &mut Window, cx: &mut Context<Self>) -> bool {
        match key {
            "left" | "right" | "up" | "down" if self.stop != Stop::DarkMode => {
                let forward = matches!(key, "right" | "down");
                if self.stop == Stop::Theme {
                    let next = beside(&theme::ThemeId::ALL, theme::current(), forward);
                    theme::choose(next, cx);
                } else {
                    let current = sidebar_mode::current(cx);
                    sidebar_mode::choose(beside(&SidebarMode::ALL, current, forward), cx);
                }
                cx.notify();
            }
            "space" | "enter" if self.stop == Stop::DarkMode => {
                let on = self.session.borrow().dark_mode();
                self.set_dark_mode(!on, window, cx);
            }
            _ => return false,
        }
        true
    }

    fn set_dark_mode(&mut self, on: bool, window: &mut Window, cx: &mut Context<Self>) {
        let saved = {
            let mut s = self.session.borrow_mut();
            let fyo = &mut s.fyo;
            fyo.get_doc("SystemSettings", None)
                .and_then(|mut doc| doc.set_and_sync(fyo, "darkMode", latte_db::DocValue::Bool(on)))
        };
        match saved {
            Ok(()) => {
                // System's form holds the document as it was; it is loaded again when shown.
                self.forms.remove("SystemSettings");
                books::set_dark(on, cx);
            }
            Err(e) => self.error = Some(e.to_string()),
        }
        let _ = window;
        cx.notify();
    }

    /// Not in Books: System's Updates, which Latte keeps in its config, not in the file
    /// (`crate::updater`).
    fn updates(&self, cx: &mut Context<Self>) -> Div {
        let on = crate::updater::enabled();
        let status = crate::updater::status_text(cx);
        let available = matches!(
            crate::updater::state(cx),
            crate::updater::State::Available(_)
        );
        let updating = matches!(
            crate::updater::state(cx),
            crate::updater::State::Updating(_)
        );
        div()
            .v_flex()
            .p_4()
            .gap_2()
            .border_t_1()
            .border_color(gray(200))
            .child(
                div()
                    .text_13()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(gray(900))
                    .child(t("Updates")),
            )
            .child(
                div()
                    .id("check-for-updates")
                    .h_flex()
                    .gap_2()
                    .cursor_pointer()
                    .child(crate::widgets::check_box(on))
                    .child(
                        div()
                            .text_13()
                            .text_color(gray(800))
                            .child(t("Check for updates")),
                    )
                    .on_click(cx.listener(move |_, _, _, cx| {
                        crate::updater::set_enabled(!on, cx);
                        cx.notify();
                    })),
            )
            .child(div().text_12().text_color(gray(600)).child(t(
                "When Latte Books starts and once a day, it asks GitHub, where its releases are, for a newer version. Nothing else is sent with it.",
            )))
            .child(
                div()
                    .h_flex()
                    .gap_2()
                    .child(
                        Button::new("check-now")
                            .label(t("Check Now"))
                            .on_click(cx.listener(|_, _, _, cx| {
                                crate::updater::check_now(cx);
                                cx.notify();
                            })),
                    )
                    .when(available, |d| {
                        d.child(
                            Button::new("update-now")
                                .label(t("Update"))
                                .on_click(|_, _, cx| crate::updater::open_dialog(cx)),
                        )
                    }),
            )
            .children(status.map(|status| div().text_12().text_color(gray(700)).child(status)))
            .when(updating, |d| {
                d.child(crate::widgets::progress_bar(crate::updater::fraction(cx)))
            })
    }

    /// Not in Books: System's Advanced, folded until its heading is clicked. It holds the
    /// usage counts checkbox, which Latte keeps in its config (`crate::telemetry`).
    fn advanced(&self, cx: &mut Context<Self>) -> Div {
        let open = self.advanced_open;
        div()
            .v_flex()
            .p_4()
            .gap_2()
            .border_t_1()
            .border_color(gray(200))
            .child(
                div()
                    .id("advanced-settings")
                    .h_flex()
                    .justify_between()
                    .cursor_pointer()
                    .child(
                        div()
                            .text_13()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(gray(900))
                            .child(t("Advanced")),
                    )
                    .child(div().text_12().text_color(gray(600)).child(if open {
                        t("Hide")
                    } else {
                        t("Show")
                    }))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.advanced_open = !this.advanced_open;
                        cx.notify();
                    })),
            )
            .when(open, |d| d.child(self.usage_counts(cx)))
    }

    fn usage_counts(&self, cx: &mut Context<Self>) -> Div {
        let on = crate::telemetry::enabled();
        div()
            .v_flex()
            .gap_1()
            .child(
                div()
                    .id("send-usage-counts")
                    .h_flex()
                    .gap_2()
                    .cursor_pointer()
                    .child(crate::widgets::check_box(on))
                    .child(
                        div()
                            .text_13()
                            .text_color(gray(800))
                            .child(t("Send anonymous usage counts")),
                    )
                    .on_click(cx.listener(move |_, _, _, cx| {
                        crate::telemetry::set_enabled(!on, cx);
                        cx.notify();
                    })),
            )
            .child(div().text_12().text_color(gray(600)).child(t(
                "The app's version, your system and the features you open. Never your company's data.",
            )))
    }

    fn save(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let company = self.session.borrow().company_name();
        let mut errors = Vec::new();
        for form in self.forms.values() {
            form.update(cx, |form, cx| {
                if let Err(e) = form.save_if_dirty(window, cx) {
                    errors.push(e);
                }
            });
        }
        self.session.borrow_mut().refresh_formatter();
        // Dark mode, as Books shows it once the window is reloaded.
        let dark = self.session.borrow().dark_mode();
        books::set_dark(dark, cx);
        let renamed = self.session.borrow().company_name();
        if renamed != company {
            let path = self.session.borrow().path.clone();
            crate::session::remember_file(&path, &renamed);
            window.set_window_title(&format!("{renamed} - Latte Books"));
        }
        if errors.is_empty() {
            self.error = None;
            show_toast(
                Toast::new(t("Settings saved"), DialogKind::Success).short(),
                window,
                cx,
            );
        } else {
            self.error = Some(errors.join("\n"));
        }
        cx.notify();
    }

    fn can_save(&self, cx: &App) -> bool {
        self.forms.values().any(|form| form.read(cx).doc().dirty())
    }
}

impl Render for SettingsPage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let header = page_header("", cx)
            .border_b_0()
            .children(self.can_save(cx).then(|| {
                Button::new("save-settings")
                    .primary()
                    .label(t("Save"))
                    .on_click(cx.listener(|this, _, window, cx| this.save(window, cx)))
            }));
        let tabs = self.tabs();
        let title = tabs
            .iter()
            .find(|tab| tab.id == self.tab)
            .map(|tab| t(tab.label))
            .unwrap_or_default();
        // `FormHeader.vue`: the tab's name, and "Settings" on the right.
        let form_header = div()
            .h_flex()
            .flex_none()
            .h(px(56.))
            .px_4()
            .justify_between()
            .border_b_1()
            .border_color(gray(200))
            .text_18()
            .font_weight(FontWeight::SEMIBOLD)
            .child(div().text_color(black()).child(title))
            .child(div().text_color(gray(600)).child(t("Settings")));
        // `Settings.vue`'s tab bar, at the foot of the card.
        let tab_bar = (tabs.len() > 1).then(|| {
            div()
                .h_flex()
                .flex_none()
                .px_4()
                .pb_4()
                .gap_6()
                .border_t_1()
                .border_color(gray(200))
                .bg(white())
                .children(tabs.into_iter().map(|tab| {
                    let (id, active) = (tab.id, tab.id == self.tab);
                    div()
                        .id(id)
                        .text_12()
                        .cursor_pointer()
                        .when(active, |d| {
                            d.pt(px(14.))
                                .border_t_2()
                                .border_color(gray(800))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(gray(900))
                        })
                        .when(!active, |d| d.pt_4().text_color(gray(700)))
                        .child(t(tab.label))
                        .on_click(cx.listener(move |this, _, window, cx| this.show(id, window, cx)))
                }))
        });
        let card = div()
            .v_flex()
            .h_full()
            .w(books::W_FORM)
            .mx_4()
            .mb_4()
            .bg(white())
            .border_1()
            .border_color(gray(200))
            .rounded(books::radius_lg())
            .shadow(books::shadow_lg())
            .overflow_hidden()
            .child(form_header)
            .child(
                div()
                    .id("settings-scroll")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .children(self.forms.get(self.schema()).cloned())
                    .when(self.tab == APPEARANCE, |d| {
                        d.child(self.themes(cx))
                            .child(self.dark_mode(cx))
                            .child(self.sidebar(cx))
                    })
                    .children(self.region_sections(cx))
                    .when(self.tab == "SystemSettings", |d| {
                        d.child(self.updates(cx)).child(self.advanced(cx))
                    }),
            )
            .children(tab_bar);

        let dialog = self.error.clone().map(|error| {
            let close = cx.listener(|this, _, _, cx| {
                this.error = None;
                cx.notify();
            });
            dialog(
                t("Error"),
                Some(error.into()),
                DialogKind::Error,
                vec![DialogButton::new(t("Okay"), false, close)],
                window,
            )
        });
        div()
            .v_flex()
            .size_full()
            .bg(gray(25))
            .text_13()
            .child(header)
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .h_flex()
                    .justify_center()
                    .child(card),
            )
            .children(dialog)
            .track_focus(&self.focus)
            // `Settings.vue`: Ctrl+S (⌘S) saves, when there is something to save.
            // Latte's own: Ctrl+PageUp and Ctrl+PageDown go to the tab before or after.
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                let k = &event.keystroke;
                let m = &k.modifiers;
                if k.key == "s" && (m.control || m.platform) {
                    if this.can_save(cx) {
                        this.save(window, cx);
                    }
                    cx.stop_propagation();
                } else if matches!(k.key.as_str(), "pageup" | "pagedown")
                    && m.control
                    && !m.shift
                    && !m.alt
                {
                    let tabs = this.tabs();
                    let n = tabs.len();
                    if let Some(at) = tabs.iter().position(|t| t.id == this.tab) {
                        let next = if k.key == "pagedown" {
                            (at + 1) % n
                        } else {
                            (at + n - 1) % n
                        };
                        this.show(tabs[next].id, window, cx);
                    }
                    cx.stop_propagation();
                } else if this.tab == APPEARANCE
                    && !m.control
                    && !m.alt
                    && !m.platform
                    && this.appearance_key(&k.key, window, cx)
                {
                    cx.stop_propagation();
                }
            }))
    }
}

impl Focusable for SettingsPage {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}
