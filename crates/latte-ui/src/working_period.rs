//! Latte's own: the working period (Alt+F2), the dates every report opened afterwards
//! starts with. Kept while the company is open.

use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::*;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use jiff::civil::Date;
use latte_core::reports::WorkingPeriod;
use latte_core::reports::account_report::current_fiscal_year;

use crate::books::{self, Text as _, gray};
use crate::i18n::t;
use crate::session::Shared;
use crate::widgets::Button;

/// What the dialog ends with: the period set (`None` clears it), or closed as it was.
pub enum PeriodEvent {
    Set(Option<WorkingPeriod>),
    Close,
}

pub struct WorkingPeriodDialog {
    session: Shared,
    from: Entity<InputState>,
    to: Entity<InputState>,
    error: Option<String>,
    _subscriptions: [Subscription; 2],
}

impl EventEmitter<PeriodEvent> for WorkingPeriodDialog {}

impl WorkingPeriodDialog {
    /// Starts with the period set, or else the fiscal year today is in; From is focused.
    pub fn new(session: Shared, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let (from_text, to_text) = {
            let s = session.borrow();
            let period = s.working_period.unwrap_or_else(|| {
                let (from, to) = current_fiscal_year(&s.fyo, latte_core::setup::today());
                WorkingPeriod { from, to }
            });
            (s.formatter.date(period.from), s.formatter.date(period.to))
        };
        let input = |text: String, label: &'static str, window: &mut Window, cx: &mut App| {
            cx.new(|cx| {
                InputState::new(window, cx)
                    .placeholder(t(label))
                    .default_value(text)
            })
        };
        let from = input(from_text, "From Date", window, cx);
        let to = input(to_text, "To Date", window, cx);
        let on_from = cx.subscribe_in(&from, window, |this, _, event: &InputEvent, window, cx| {
            if matches!(event, InputEvent::PressEnter { .. }) {
                this.to.update(cx, |input, cx| {
                    input.focus(window, cx);
                    input.select_all(window, cx);
                });
            }
        });
        let on_to = cx.subscribe_in(&to, window, |this, _, event: &InputEvent, window, cx| {
            if matches!(event, InputEvent::PressEnter { .. }) {
                this.apply(window, cx);
            }
        });
        from.update(cx, |input, cx| {
            input.focus(window, cx);
            input.select_all(window, cx);
        });
        Self {
            session,
            from,
            to,
            error: None,
            _subscriptions: [on_from, on_to],
        }
    }

    /// A date as typed: as the company's date format shows dates, or `YYYY-MM-DD`.
    fn date(&self, input: &Entity<InputState>, cx: &App) -> Result<Date, String> {
        let text = input.read(cx).value().trim().to_owned();
        let s = self.session.borrow();
        let today = latte_core::setup::today();
        latte_i18n::format::parse_date(&text, &s.formatter.date_format, today.year()).ok_or_else(
            || {
                format!(
                    "\"{text}\" is not a date, such as {}",
                    s.formatter.date(today)
                )
            },
        )
    }

    fn apply(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        let period = self.date(&self.from, cx).and_then(|from| {
            let to = self.date(&self.to, cx)?;
            if to < from {
                return Err(t("To Date can't be before From Date").to_string());
            }
            Ok(WorkingPeriod { from, to })
        });
        match period {
            Ok(period) => cx.emit(PeriodEvent::Set(Some(period))),
            Err(e) => {
                self.error = Some(e);
                cx.notify();
            }
        }
    }
}

impl Render for WorkingPeriodDialog {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let field = |label: &'static str, input: &Entity<InputState>| {
            div()
                .v_flex()
                .flex_1()
                .gap_1()
                .child(div().text_13().text_color(gray(600)).child(t(label)))
                .child(
                    div()
                        .rounded(books::radius())
                        .bg(gray(100))
                        .child(Input::new(input).appearance(false).h(px(32.)).px_2()),
                )
        };
        div()
            .v_flex()
            .w(px(440.))
            .p_4()
            .gap_4()
            .text_color(gray(900))
            .child(
                div()
                    .v_flex()
                    .gap_1()
                    .child(
                        div()
                            .text_18()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(t("Working Period")),
                    )
                    .child(div().text_13().text_color(gray(600)).child(t(
                        "Reports opened from now on start with these dates, until the company is closed.",
                    ))),
            )
            .child(
                div()
                    .h_flex()
                    .gap_4()
                    .child(field("From Date", &self.from))
                    .child(field("To Date", &self.to)),
            )
            .children(self.error.clone().map(|e| {
                div()
                    .text_13()
                    .text_color(books::color("red", 500))
                    .child(e)
            }))
            .child(
                div()
                    .h_flex()
                    .justify_end()
                    .gap_2()
                    .when(self.session.borrow().working_period.is_some(), |d| {
                        d.child(
                            Button::new("working-period-clear")
                                .label(t("Clear"))
                                .on_click(cx.listener(|_, _, _, cx| {
                                    cx.emit(PeriodEvent::Set(None))
                                })),
                        )
                    })
                    .child(
                        Button::new("working-period-cancel")
                            .label(t("Cancel"))
                            .on_click(cx.listener(|_, _, _, cx| cx.emit(PeriodEvent::Close))),
                    )
                    .child(
                        Button::new("working-period-apply")
                            .primary()
                            .label(t("Apply"))
                            .on_click(cx.listener(|this, _, window, cx| this.apply(window, cx))),
                    ),
            )
    }
}
