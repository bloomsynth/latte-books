//! The Import Wizard's first page: where the data comes from. A spreadsheet goes to
//! Books' Import Wizard, one document type at a time; another accounting app goes to
//! [`crate::app_import::AppImport`], which brings over its whole books.

use crate::books::{Text as _, gray};
use crate::widgets::{Button, page_header};
use gpui_kit::component::*;
use gpui_kit::*;

use latte_core::migrate::SOURCES;
use latte_core::views::sidebar::{IMPORT_SPREADSHEET, Route};

use crate::i18n::t;
use crate::{Nav, Navigate};

/// Where people ask for another app to import from.
const ASK_URL: &str = "https://github.com/bloomsynth/latte-books/discussions";

pub struct ImportSources {
    focus: FocusHandle,
}

impl EventEmitter<Navigate> for ImportSources {}

impl ImportSources {
    pub fn new(_: &mut Window, cx: &mut Context<Self>) -> Self {
        Self {
            focus: cx.focus_handle(),
        }
    }

    fn open(&mut self, source: &str, cx: &mut Context<Self>) {
        cx.emit(Navigate(Nav::Route(Route::ImportFrom(source.to_owned()))));
    }

    fn card(
        &self,
        id: &'static str,
        title: String,
        description: String,
        button: String,
        cx: &mut Context<Self>,
    ) -> Div {
        div()
            .v_flex()
            .justify_between()
            .gap_4()
            .flex_1()
            .min_w(px(260.))
            .max_w(px(360.))
            .p_4()
            .border_1()
            .border_color(gray(200))
            .rounded(crate::books::radius_lg())
            .child(
                div()
                    .v_flex()
                    .gap_2()
                    .child(
                        div()
                            .text_14()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(title),
                    )
                    .child(
                        div()
                            .text_13()
                            .text_color(crate::books::pick(gray(700), crate::books::raw_gray(300)))
                            .child(description),
                    ),
            )
            .child(
                div().h_flex().child(
                    Button::new(SharedString::from(format!("import-from-{id}")))
                        .primary()
                        .focusable()
                        .label(button)
                        .on_click(cx.listener(move |this, _, _, cx| this.open(id, cx))),
                ),
            )
    }
}

impl Render for ImportSources {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let mut cards = div().h_flex().flex_wrap().items_start().gap_4().child(self.card(
            IMPORT_SPREADSHEET,
            t("Spreadsheet (CSV)"),
            t("Customers, suppliers, items, invoices, payments or journal entries, one kind at a time, from a CSV file made from a template."),
            t("Import a Spreadsheet"),
            cx,
        ));
        for source in SOURCES {
            cards = cards.child(self.card(
                source.id,
                source.label.to_owned(),
                t(source.description),
                format!("{} {}", t("Import from"), source.label),
                cx,
            ));
        }
        div()
            .v_flex()
            .size_full()
            .track_focus(&self.focus)
            .child(page_header(t("Import Wizard"), cx))
            .child(
                div()
                    .id("import-sources")
                    .v_flex()
                    .flex_1()
                    .overflow_y_scroll()
                    .p_4()
                    .gap_4()
                    .child(
                        div()
                            .text_14()
                            .text_color(crate::books::pick(gray(800), crate::books::raw_gray(200)))
                            .child(t("Where is the data you are bringing in?")),
                    )
                    .child(cards)
                    .child(
                        div()
                            .id("ask-for-source")
                            .text_13()
                            .cursor_pointer()
                            .text_color(crate::books::color("blue", 500))
                            .on_click(|_, _, cx| cx.open_url(ASK_URL))
                            .child(t("Moving from another app? Tell us which one on GitHub.")),
                    ),
            )
    }
}

impl Focusable for ImportSources {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}
