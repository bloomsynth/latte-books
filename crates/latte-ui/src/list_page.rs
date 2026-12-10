//! A list of documents: `src/pages/ListView/ListView.vue` and `List.vue` @ v0.36.0.
//!
//! The header holds Books' Export Wizard, Filter menu (`FilterDropdown.vue`) and New. A list opened for
//! some documents only, such as a party's invoices, starts with those filters. Ctrl+N
//! (⌘N) makes a new entry and Ctrl+E (⌘E) opens the Export Wizard. The Item list's
//! Select picks items with checkboxes, and its Create makes a Sales Quote, Sales Invoice
//! or Purchase Invoice with them.

use crate::export_wizard::{ExportClosed, ExportWizard};
use crate::filter_dropdown::{FilterDropdown, FiltersChanged};
use crate::widgets::{
    Button, Kind as ToastKind, Toast, check_box, dropdown_item, modal, popover_panel, show_toast,
};
use gpui_kit::component::*;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use latte_core::views::list::{self, ListCell, ListColumn, ListRow};
use latte_core::views::sidebar::Route;
use latte_db::{Filter, FilterValue, QueryFilter};
use latte_schema::FieldType;

use crate::books::{self, Text as _, gray, white};
use crate::i18n::t;
use crate::session::Shared;
use crate::widgets::{badge, error_message, key_hint, page_header};
use crate::{Nav, Navigate};
use latte_core::views::shortcuts::PMOD;

pub struct ListPage {
    session: Shared,
    schema: String,
    title: String,
    filters_name: Option<String>,
    filters: QueryFilter,
    /// The Filter menu's filters, on top of `filters`.
    conditions: Vec<(String, String, String)>,
    filter: Entity<FilterDropdown>,
    /// The Export Wizard, while open.
    export: Option<(Entity<ExportWizard>, Subscription)>,
    /// The Item list's Select: whether on, the items picked, and whether Create's menu is
    /// open (`isSelectionMode`, `selectedItems`, `showDropdown`).
    selecting: bool,
    selected: Vec<String>,
    show_create: bool,
    focus: FocusHandle,
    columns: Vec<ListColumn>,
    rows: Vec<ListRow>,
    /// `Paginator.vue`: the page shown, from 1, and the rows on a page.
    page: usize,
    count: usize,
    error: Option<String>,
    /// The row Enter opens, on the page shown; Up and Down move it.
    highlighted: Option<usize>,
    list_scroll: UniformListScrollHandle,
    _subscription: Subscription,
}

impl EventEmitter<Navigate> for ListPage {}

impl ListPage {
    pub fn new(
        session: Shared,
        schema: &str,
        title: &str,
        filters_name: Option<&str>,
        conditions: Vec<(String, String, String)>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let fields = session
            .borrow()
            .fyo
            .schema(schema)
            .map(|schema| schema.fields.clone())
            .unwrap_or_default();
        let filter = cx.new(|cx| FilterDropdown::new(&fields, &conditions, window, cx));
        let subscription = cx.subscribe(&filter, |this, _, event: &FiltersChanged, cx| {
            this.conditions = event.0.clone();
            this.page = 1;
            this.load(cx);
        });
        let columns = list::columns(&session.borrow().fyo, schema);
        let filters = filters_name.map(list::route_filters).unwrap_or_default();
        let mut page = Self {
            session,
            schema: schema.to_owned(),
            title: title.to_owned(),
            filters_name: filters_name.map(str::to_owned),
            filters,
            conditions,
            filter,
            export: None,
            selecting: false,
            selected: Vec::new(),
            show_create: false,
            focus: cx.focus_handle(),
            columns,
            rows: Vec::new(),
            page: 1,
            count: COUNTS[0] as usize,
            error: None,
            highlighted: None,
            list_scroll: UniformListScrollHandle::new(),
            _subscription: subscription,
        };
        page.load(cx);
        page
    }

    /// The route's filters and the Filter menu's, as a query filter.
    fn query_filter(&self) -> QueryFilter {
        let s = self.session.borrow();
        let schema = s.fyo.schema(&self.schema);
        let mut filters = self.filters.clone();
        for (field, operator, value) in &self.conditions {
            let fieldtype = schema
                .and_then(|schema| schema.field(field))
                .and_then(|f| f.fieldtype);
            // Money is stored as text with every digit of its precision, which a
            // filter on it is given in too (`fyo.pesa(0).store`).
            let value = match (fieldtype, value.parse::<f64>()) {
                (Some(FieldType::Currency), Ok(n)) => match s.fyo.pesa().from_f64(n) {
                    Ok(money) => FilterValue::Text(money.store()),
                    Err(_) => FilterValue::Text(value.clone()),
                },
                (Some(FieldType::Int | FieldType::Float), Ok(n)) => FilterValue::Number(n),
                _ => FilterValue::Text(value.clone()),
            };
            let filter = match operator.as_str() {
                "is null" => Filter::Equals(FilterValue::Null),
                "is not null" => Filter::op("!=", FilterValue::Null),
                operator => Filter::op(operator, value),
            };
            // A number series filters the names (`emitFilterChange`).
            let field = if field == "numberSeries" {
                "name"
            } else {
                field
            };
            filters.insert(field.to_owned(), filter);
        }
        filters
    }

    fn load(&mut self, cx: &mut Context<Self>) {
        let filters = self.query_filter();
        let s = self.session.borrow();
        match list::rows(&s.fyo, &s.formatter, &self.schema, &filters, "") {
            Ok(rows) => {
                self.rows = rows;
                self.page = self.page.clamp(1, self.page_count().max(1));
                self.error = None;
            }
            Err(e) => self.error = Some(e.to_string()),
        }
        cx.notify();
    }

    fn open_export(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let session = self.session.clone();
        let filters = self.query_filter();
        let (schema, title) = (self.schema.clone(), self.title.clone());
        let wizard = cx.new(|cx| ExportWizard::new(session, &schema, &title, filters, window, cx));
        let subscription = cx.subscribe_in(
            &wizard,
            window,
            |this, _, event: &ExportClosed, window, cx| {
                this.export = None;
                // `showExportInFolder`.
                if let Some(path) = &event.0 {
                    let toast =
                        Toast::new(t("Export Successful"), ToastKind::Success).open_folder(path);
                    show_toast(toast, window, cx);
                }
                this.focus.focus(window, cx);
                cx.notify();
            },
        );
        self.export = Some((wizard, subscription));
        cx.notify();
    }

    fn new_doc(&mut self, cx: &mut Context<Self>) {
        let values = self
            .filters_name
            .as_deref()
            .map(list::create_values)
            .unwrap_or_default();
        let doc = self.session.borrow().fyo.get_new_doc(&self.schema, values);
        match doc {
            Ok(doc) => cx.emit(Navigate(Nav::Doc(doc))),
            Err(e) => {
                self.error = Some(e.to_string());
                cx.notify();
            }
        }
    }

    /// `toggleSelectionMode`.
    fn toggle_selecting(&mut self, cx: &mut Context<Self>) {
        self.selecting = !self.selecting;
        if !self.selecting {
            self.show_create = false;
            self.selected.clear();
        }
        cx.notify();
    }

    /// `toggleItemSelection`.
    fn toggle_selected(&mut self, name: &str, cx: &mut Context<Self>) {
        match self.selected.iter().position(|n| n == name) {
            Some(i) => {
                self.selected.remove(i);
            }
            None => self.selected.push(name.to_owned()),
        }
        cx.notify();
    }

    /// `toggleSelectAll`: every row of the list, not only the page's.
    fn toggle_select_all(&mut self, cx: &mut Context<Self>) {
        let all = !self.rows.is_empty() && self.selected.len() == self.rows.len();
        self.selected = if all {
            Vec::new()
        } else {
            self.rows.iter().map(|r| r.name.clone()).collect()
        };
        cx.notify();
    }

    /// `createInvoice`: a new document with a row for each selected item.
    fn create_with_items(&mut self, schema: &str, cx: &mut Context<Self>) {
        let doc = {
            let mut s = self.session.borrow_mut();
            list::new_doc_with_items(&mut s.fyo, schema, &self.selected)
        };
        match doc {
            Ok(doc) => {
                self.selected.clear();
                self.selecting = false;
                self.show_create = false;
                cx.emit(Navigate(Nav::Doc(doc)));
            }
            Err(e) => self.error = Some(e.to_string()),
        }
        cx.notify();
    }

    /// The Item list's Select, or once items are picked, Create and its menu.
    fn render_select(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        if self.schema != "Item" {
            return None;
        }
        if !self.selecting || self.selected.is_empty() {
            return Some(
                Button::new("select")
                    .label(t("Select"))
                    .on_click(cx.listener(|this, _, _, cx| this.toggle_selecting(cx)))
                    .into_any_element(),
            );
        }
        let menu = self.show_create.then(|| {
            popover_panel()
                .absolute()
                .top_full()
                .mt_1()
                .w(px(160.))
                .rounded(books::radius())
                .border_color(gray(300))
                .children(
                    list::ITEM_CREATE_OPTIONS
                        .into_iter()
                        .map(|(schema, label)| {
                            dropdown_item(SharedString::from(format!("create-{schema}")), label)
                                .px_4()
                                .py_2()
                                .rounded_none()
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.create_with_items(schema, cx)
                                }))
                        }),
                )
        });
        Some(
            div()
                .relative()
                .child(
                    Button::new("create")
                        .label("Create")
                        .w(px(160.))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.show_create = !this.show_create;
                            cx.notify();
                        })),
                )
                .children(menu.map(deferred))
                .into_any_element(),
        )
    }
}

impl Focusable for ListPage {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

/// A column of `Row.vue`'s grid: equal widths, 16px apart; numbers to the right.
fn column_cell(column: &ListColumn, last: bool) -> Div {
    div()
        .flex_1()
        .flex_basis(px(0.))
        .min_w_0()
        .h_flex()
        .overflow_hidden()
        .whitespace_nowrap()
        .when(column.is_numeric(), |d| d.justify_end())
        .when(last, |d| d.pr_4())
}

/// `List.vue`'s `#` column: 32px, right-aligned, 8px before the columns.
fn number_cell() -> Div {
    div()
        .w_8()
        .mr_2()
        .flex_none()
        .h_flex()
        .justify_end()
        .text_color(gray(700))
}

/// `Paginator.vue`'s page sizes; -1 is All.
const COUNTS: [i64; 4] = [50, 100, 500, -1];

impl ListPage {
    fn page_count(&self) -> usize {
        self.rows.len().div_ceil(self.count.max(1))
    }

    fn set_page(&mut self, page: usize, cx: &mut Context<Self>) {
        self.page = page.clamp(1, self.page_count().max(1));
        self.highlighted = None;
        cx.notify();
    }

    /// The rows on the page shown, as indexes into `rows`.
    fn page_rows(&self) -> std::ops::Range<usize> {
        let start = ((self.page - 1) * self.count).min(self.rows.len());
        start..(start + self.count).min(self.rows.len())
    }

    /// Up and Down: the highlight moves a row, within the page.
    fn move_highlight(&mut self, down: bool, cx: &mut Context<Self>) {
        let len = self.page_rows().len();
        if len == 0 {
            return;
        }
        let next = match (self.highlighted, down) {
            (None, _) => 0,
            (Some(i), true) => (i + 1).min(len - 1),
            (Some(i), false) => i.saturating_sub(1),
        };
        self.highlighted = Some(next);
        self.list_scroll
            .scroll_to_item(next, ScrollStrategy::Nearest);
        cx.notify();
    }

    /// Enter: the highlighted row's entry opens.
    fn open_highlighted(&mut self, cx: &mut Context<Self>) -> bool {
        let Some(row) = self
            .highlighted
            .and_then(|i| self.rows.get(self.page_rows().start + i))
        else {
            return false;
        };
        let route = Route::Form {
            schema: self.schema.clone(),
            name: Some(row.name.clone()),
        };
        cx.emit(Navigate(Nav::Route(route)));
        true
    }

    /// `Paginator.vue`: the rows shown, the page, and the page sizes.
    fn render_paginator(&self, cx: &mut Context<Self>) -> Div {
        let total = self.rows.len();
        let first = (self.page - 1) * self.count + 1;
        let last = (self.page * self.count).min(total);
        let pages = self.page_count();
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
                        white().opacity(0.)
                    },
                ))
        };
        let counts: Vec<i64> = COUNTS
            .into_iter()
            .filter(|&c| {
                if c == -1 {
                    total >= COUNTS[0] as usize
                } else {
                    total >= c as usize
                }
            })
            .collect();
        let page = self.page;
        div()
            .h_flex()
            .h(px(50.))
            .px_4()
            .border_t_1()
            .border_color(gray(200))
            .text_12()
            .text_color(gray(800))
            .child(div().flex_1().child(format!("{first} - {last}")))
            .child(
                div()
                    .flex_1()
                    .h_flex()
                    .justify_center()
                    .gap_1()
                    .child(arrow("page-back", "chevron-left", page > 1).on_click(
                        cx.listener(move |this, _, _, cx| {
                            this.set_page(page.saturating_sub(1), cx)
                        }),
                    ))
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
                        arrow("page-next", "chevron-right", page < pages).on_click(
                            cx.listener(move |this, _, _, cx| this.set_page(page + 1, cx)),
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
                            let selected = self.count == size;
                            div()
                                .id(SharedString::from(format!("count-{c}")))
                                .w_9()
                                .h_flex()
                                .justify_center()
                                .cursor_pointer()
                                .when(selected, |d| d.bg(gray(100)).rounded(books::radius()))
                                .child(if c == -1 { t("All") } else { c.to_string() })
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.count = size;
                                    this.page = 1;
                                    cx.notify();
                                }))
                        })),
                ),
            )
    }
}

impl Render for ListPage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let header = page_header(self.title.clone(), cx).child(
            div()
                .h_flex()
                .gap_2()
                .children(self.render_select(cx))
                .child(
                    Button::new("export")
                        .label(t("Export"))
                        .focusable()
                        .tooltip(key_hint(t("Export"), &[PMOD, "E"]))
                        .on_click(cx.listener(|this, _, window, cx| this.open_export(window, cx))),
                )
                .child(self.filter.clone())
                .child(
                    Button::new("new")
                        .primary()
                        .icon("plus")
                        .focusable()
                        .tooltip(key_hint(t("New Entry"), &[PMOD, "N"]))
                        .on_click(cx.listener(|this, _, _, cx| this.new_doc(cx))),
                ),
        );
        let columns = self.columns.clone();
        let n = columns.len();
        let selecting = self.selecting;
        let all_selected = !self.rows.is_empty() && self.selected.len() == self.rows.len();
        let column_header = div()
            .h_flex()
            .w_full()
            .h_12()
            .flex_none()
            .border_b_1()
            .border_color(gray(200))
            .text_color(gray(700))
            .map(|d| {
                if selecting {
                    d.child(
                        number_cell().child(
                            div()
                                .id("select-all")
                                .cursor_pointer()
                                .child(check_box(all_selected))
                                .on_click(cx.listener(|this, _, _, cx| this.toggle_select_all(cx))),
                        ),
                    )
                } else {
                    d.child(number_cell().child("#"))
                }
            })
            .child(
                div().flex_1().h_flex().gap_4().children(
                    columns
                        .iter()
                        .enumerate()
                        .map(|(i, c)| column_cell(c, i + 1 == n).child(c.label())),
                ),
            );

        let body = if self.rows.is_empty() {
            div()
                .flex_1()
                .v_flex()
                .items_center()
                .justify_center()
                .gap_3()
                .child(div().text_color(gray(800)).child(t("No entries found")))
                .child(
                    Button::new("make-entry")
                        .primary()
                        .label(t("Make Entry"))
                        .on_click(cx.listener(|this, _, _, cx| this.new_doc(cx))),
                )
                .into_any_element()
        } else {
            let start = (self.page - 1) * self.count;
            let end = (start + self.count).min(self.rows.len());
            let rows: Vec<ListRow> = self.rows[start..end].to_vec();
            let selected = self.selected.clone();
            let schema = self.schema.clone();
            let highlighted = self.highlighted;
            // `hover:bg-gray-50 dark:hover:bg-gray-850`.
            let hover = books::row_highlight(books::pick(gray(50), books::raw_gray(850)));
            uniform_list(
                "rows",
                rows.len(),
                cx.processor(move |_, range: std::ops::Range<usize>, _, cx| {
                    range
                        .map(|i| {
                            let row = &rows[i];
                            let route = Route::Form {
                                schema: schema.clone(),
                                name: Some(row.name.clone()),
                            };
                            let name = row.name.clone();
                            let checked = selected.contains(&row.name);
                            div()
                                .id(i)
                                .h_flex()
                                .w_full()
                                .h_12()
                                .border_b_1()
                                .border_color(gray(200))
                                .when(highlighted == Some(i), |d| d.bg(gray(100)))
                                .hover(|d| d.bg(hover))
                                .map(|d| {
                                    if selecting {
                                        d.child(
                                            number_cell().child(
                                                div()
                                                    .id(("select", i))
                                                    .cursor_pointer()
                                                    .child(check_box(checked))
                                                    .on_click(cx.listener(
                                                        move |this, _, _, cx| {
                                                            this.toggle_selected(&name, cx)
                                                        },
                                                    )),
                                            ),
                                        )
                                    } else {
                                        d.child(number_cell().child(format!("{}", start + i + 1)))
                                    }
                                })
                                .child(
                                    div()
                                        .id(("cells", i))
                                        .flex_1()
                                        .h_full()
                                        .h_flex()
                                        .gap_4()
                                        .cursor_pointer()
                                        .text_color(books::pick(gray(900), books::raw_gray(300)))
                                        .when(!selecting, |d| {
                                            d.on_click(cx.listener(move |_, _, _, cx| {
                                                cx.emit(Navigate(Nav::Route(route.clone())))
                                            }))
                                        })
                                        .children(
                                            row.cells.iter().zip(columns.iter()).enumerate().map(
                                                |(c, (cell, column))| {
                                                    let content = match cell {
                                                        ListCell::Text(text) => div()
                                                            .truncate()
                                                            .child(text.clone())
                                                            .into_any_element(),
                                                        ListCell::Status(status)
                                                            if status.label.is_empty() =>
                                                        {
                                                            div().into_any_element()
                                                        }
                                                        ListCell::Status(status) => badge(
                                                            status.label.clone(),
                                                            status.color,
                                                            cx,
                                                        )
                                                        .into_any_element(),
                                                    };
                                                    column_cell(column, c + 1 == n).child(content)
                                                },
                                            ),
                                        ),
                                )
                        })
                        .collect()
                }),
            )
            .track_scroll(&self.list_scroll)
            .flex_1()
            .into_any_element()
        };

        div()
            .v_flex()
            .size_full()
            .text_13()
            .track_focus(&self.focus)
            // `ListView.vue`'s shortcuts: Ctrl+N (⌘N) a new entry, Ctrl+E (⌘E) Export.
            // Latte's own: Up and Down move through the rows and Enter opens one,
            // PageUp and PageDown change the page, Ctrl+F (⌘F) opens the filters.
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                let k = &event.keystroke;
                let pmod = k.modifiers.control || k.modifiers.platform;
                if crate::desk::typing(window) || this.export.is_some() {
                    return;
                }
                match k.key.as_str() {
                    "n" if pmod && !k.modifiers.shift => this.new_doc(cx),
                    "e" if pmod && !k.modifiers.shift => this.open_export(window, cx),
                    "f" if pmod && !k.modifiers.shift => {
                        this.filter
                            .update(cx, |filter, cx| filter.open_from_keyboard(window, cx));
                    }
                    "down" | "up" if !k.modifiers.modified() => {
                        this.move_highlight(k.key == "down", cx)
                    }
                    "enter" if !k.modifiers.modified() => {
                        if !this.open_highlighted(cx) {
                            return;
                        }
                    }
                    "pagedown" | "pageup" if !k.modifiers.modified() => {
                        let page = if k.key == "pagedown" {
                            this.page + 1
                        } else {
                            this.page.saturating_sub(1)
                        };
                        this.set_page(page, cx);
                        this.highlighted = Some(0);
                        this.list_scroll.scroll_to_item(0, ScrollStrategy::Top);
                    }
                    _ => return,
                }
                cx.stop_propagation();
            }))
            .child(header)
            .children(self.error.clone().map(|e| error_message(e, cx)))
            .child(column_header)
            .child(body)
            .when(!self.rows.is_empty(), |d| {
                d.child(self.render_paginator(cx))
            })
            .children(self.export.as_ref().map(|(wizard, _)| {
                modal(
                    wizard.clone(),
                    cx.listener(|this, _, window, cx| {
                        this.export = None;
                        this.focus.focus(window, cx);
                        cx.notify();
                    }),
                    window,
                )
            }))
    }
}
