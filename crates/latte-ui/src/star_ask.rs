//! Not in Books: once Latte Books has been used on three different days, the foot of the
//! sidebar asks for a star on GitHub. It asks once: Star on GitHub, which opens the
//! repository, or its close button puts it away for good.
//!
//! The days are counted in the app's config on this computer, and sent nowhere.

use gpui_kit::component::*;
use gpui_kit::*;
use latte_core::config::{config_value, set_config_value};

use crate::books::{self, Text as _, black, gray, pick, raw_gray, white};
use crate::i18n::t;
use crate::widgets::Button;

const REPO: &str = "https://github.com/bloomsynth/latte-books";

/// The days of use before asking.
const DAYS_BEFORE_ASKING: u32 = 3;

/// How many different days Latte Books has been used on.
const DAYS_KEY: &str = "starAskDays";
/// The last day counted, YYYY-MM-DD in local time.
const LAST_DAY_KEY: &str = "starAskLastDay";
/// "true" once the ask was answered, by starring or closing it.
const ANSWERED_KEY: &str = "starAskAnswered";

#[derive(Default)]
struct StarAsk {
    /// The day last counted, so a day touches the config once.
    counted: Option<String>,
    shown: bool,
}

impl Global for StarAsk {}

/// The days of use after counting `today`, given the days counted so far and the last day
/// counted, and whether that's enough to ask.
fn count(days: u32, last_day: Option<&str>, today: &str) -> (u32, bool) {
    let days = if last_day == Some(today) {
        days
    } else {
        days.saturating_add(1)
    };
    (days, days >= DAYS_BEFORE_ASKING)
}

/// Counts today as a day of use, once a day, and decides whether to ask. The desk calls it
/// on every page it opens.
pub fn note_use(cx: &mut App) {
    let today = jiff::ZonedDateTime::now().date().to_string();
    if cx
        .try_global::<StarAsk>()
        .and_then(|s| s.counted.as_deref())
        == Some(today.as_str())
    {
        return;
    }
    let shown = config_value(ANSWERED_KEY).as_deref() != Some("true") && {
        let days = config_value(DAYS_KEY)
            .and_then(|d| d.parse().ok())
            .unwrap_or(0);
        let last_day = config_value(LAST_DAY_KEY);
        let (days, ask) = count(days, last_day.as_deref(), &today);
        if last_day.as_deref() != Some(today.as_str()) {
            set_config_value(DAYS_KEY, &days.to_string());
            set_config_value(LAST_DAY_KEY, &today);
        }
        ask
    };
    cx.set_global(StarAsk {
        counted: Some(today),
        shown,
    });
}

/// Puts the ask away for good.
fn answer(cx: &mut App) {
    set_config_value(ANSWERED_KEY, "true");
    cx.default_global::<StarAsk>().shown = false;
    cx.refresh_windows();
}

/// The ask, for the foot of the sidebar, while it's shown.
pub fn card(cx: &App) -> Option<AnyElement> {
    if !cx.try_global::<StarAsk>().is_some_and(|s| s.shown) {
        return None;
    }
    let muted = pick(raw_gray(600), raw_gray(400));
    Some(
        div()
            .v_flex()
            .gap_2()
            .p_3()
            .rounded(books::radius_lg())
            .border_1()
            .border_color(gray(200))
            .bg(pick(white(), raw_gray(800)))
            .child(
                div()
                    .h_flex()
                    .justify_between()
                    .items_start()
                    .gap_2()
                    .child(
                        div()
                            .text_13()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(pick(black(), raw_gray(200)))
                            .child(t("Enjoying Latte Books?")),
                    )
                    .child(
                        div()
                            .id("star-ask-close")
                            .flex_none()
                            .rounded(books::radius())
                            .cursor_pointer()
                            .hover(|d| d.bg(gray(200)))
                            .child(books::icon("x", px(14.), muted))
                            .on_click(|_, _, cx| answer(cx)),
                    ),
            )
            .child(div().text_12().text_color(muted).child(t(
                "A star on GitHub helps more people find it, and keeps new features coming.",
            )))
            .child(
                Button::new("star-on-github")
                    .icon("star")
                    .label(t("Star on GitHub"))
                    .primary()
                    .w_full()
                    .on_click(|_, _, cx| {
                        cx.open_url(REPO);
                        answer(cx);
                    }),
            )
            .into_any_element(),
    )
}

#[cfg(test)]
mod tests {
    use super::count;

    #[test]
    fn asks_on_the_third_day_of_use() {
        assert_eq!(count(0, None, "2026-12-01"), (1, false));
        assert_eq!(count(1, Some("2026-12-01"), "2026-12-01"), (1, false));
        assert_eq!(count(1, Some("2026-12-01"), "2026-12-05"), (2, false));
        assert_eq!(count(2, Some("2026-12-05"), "2026-12-06"), (3, true));
        assert_eq!(count(3, Some("2026-12-06"), "2026-12-06"), (3, true));
    }
}
