//! Latte's own: the Keyboard Shortcuts page. It grew out of Books' Shortcuts window
//! (`src/components/ShortcutsHelper.vue` and `ShortcutKeys.vue` @ v0.36.0) and lists the
//! same groups, with the keys to learn first on top and a search over them all.
//!
//! The sidebar's foot and Quick Search open it as a page. Ctrl+/ (⌘/) shows the same view
//! over the page shown, so an entry in progress stays as it is, and closes it again.
//!
//! Typing searches at once. Up and Down (or PageUp and PageDown) scroll, Esc clears the
//! search and then closes or goes back, and F1 opens the full guide, docs/KEYBOARD.md.

use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::*;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use latte_core::views::shortcuts::{
    ENTRY_BASICS, ESSENTIALS, GROUPS, GUIDE_URL, PMOD, Shortcut, ShortcutGroup, key_label,
    keys_text, matches,
};

use crate::books::{self, Text as _, gray};
use crate::i18n::{t, tr};
use crate::widgets::{key_hint, page_header};
use crate::{Nav, Navigate};

/// The view shown over a page closes.
pub struct CloseShortcuts;

pub struct ShortcutsView {
    /// Shown over a page (Ctrl+/), not as one.
    overlay: bool,
    input: Entity<InputState>,
    scroll: ScrollHandle,
    _subscription: Subscription,
}

impl EventEmitter<Navigate> for ShortcutsView {}
impl EventEmitter<CloseShortcuts> for ShortcutsView {}

impl ShortcutsView {
    pub fn page(window: &mut Window, cx: &mut Context<Self>) -> Self {
        Self::new(false, window, cx)
    }

    pub fn overlay(window: &mut Window, cx: &mut Context<Self>) -> Self {
        Self::new(true, window, cx)
    }

    fn new(overlay: bool, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder(t("Search shortcuts, as \"invoice\" or \"Ctrl+S\""))
        });
        input.update(cx, |input, cx| input.focus(window, cx));
        let subscription = cx.subscribe_in(&input, window, |this, _, event: &InputEvent, _, cx| {
            if matches!(event, InputEvent::Change) {
                this.scroll.set_offset(point(px(0.), px(0.)));
                cx.notify();
            }
        });
        Self {
            overlay,
            input,
            scroll: ScrollHandle::new(),
            _subscription: subscription,
        }
    }

    fn query(&self, cx: &App) -> String {
        self.input.read(cx).value().to_string()
    }

    /// Scrolls the list by `by`, down for more than zero.
    fn scroll_by(&mut self, by: Pixels, cx: &mut Context<Self>) {
        let offset = self.scroll.offset();
        let max = self.scroll.max_offset();
        let y = (offset.y - by).clamp(-max.y, px(0.));
        self.scroll.set_offset(point(offset.x, y));
        cx.notify();
    }

    fn on_key_down(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let k = &event.keystroke;
        if k.modifiers.modified() {
            return;
        }
        let page = self.scroll.bounds().size.height - px(48.);
        match k.key.as_str() {
            "down" => self.scroll_by(px(48.), cx),
            "up" => self.scroll_by(px(-48.), cx),
            "pagedown" => self.scroll_by(page, cx),
            "pageup" => self.scroll_by(-page, cx),
            "escape" if !self.query(cx).is_empty() => {
                self.input
                    .update(cx, |input, cx| input.set_value("", window, cx));
            }
            "escape" if self.overlay => cx.emit(CloseShortcuts),
            "escape" => cx.emit(Navigate(Nav::Back)),
            _ => return,
        }
        cx.stop_propagation();
    }
}

impl Focusable for ShortcutsView {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.input.read(cx).focus_handle(cx)
    }
}

/// `ShortcutKeys.vue`: each key in a gray monospace cap with a deeper bottom edge.
pub fn shortcut_keys(keys: &[&'static str]) -> Div {
    let mac = cfg!(target_os = "macos");
    div()
        .h_flex()
        .flex_none()
        .flex_wrap()
        .gap_1()
        .children(keys.iter().map(|key| {
            div()
                .px(px(6.))
                .py(px(1.))
                .rounded(books::radius_md())
                .bg(books::raw_gray(200))
                .text_color(books::raw_gray(700))
                .font_family("monospace")
                .font_weight(FontWeight::SEMIBOLD)
                .border_b_4()
                .border_color(books::raw_gray(400))
                .child(key_label(key, mac))
        }))
}

/// One group's card: its name, where it applies and its shortcuts.
fn group_card(group: &ShortcutGroup, shortcuts: Vec<&Shortcut>) -> Div {
    div()
        .v_flex()
        .w_full()
        .p_4()
        .gap_3()
        .rounded(books::radius_md())
        .border_1()
        .border_color(gray(200))
        .child(
            div()
                .v_flex()
                .child(
                    div()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(t(group.label)),
                )
                .child(
                    div()
                        .text_12()
                        .text_color(gray(600))
                        .child(t(group.description)),
                ),
        )
        .children(shortcuts.into_iter().map(|s| {
            div()
                .h_flex()
                .items_start()
                .gap_3()
                .child(
                    div()
                        .w(px(132.))
                        .flex_none()
                        .text_12()
                        .child(shortcut_keys(s.keys)),
                )
                .child(div().flex_1().min_w_0().text_13().child(t(s.description)))
        }))
}

/// The keys to learn first: two rows of four tiles, then the entry keys most people
/// already know in one line.
fn essentials() -> Div {
    let tile = |i: usize| {
        let e = &ESSENTIALS[i];
        div()
            .v_flex()
            .flex_1()
            .min_w_0()
            .gap_1()
            .p_3()
            .rounded(books::radius_md())
            .bg(gray(100))
            .child(div().text_13().child(shortcut_keys(e.keys)))
            .child(
                div()
                    .text_13()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(t(e.title)),
            )
            .child(div().text_12().text_color(gray(600)).child(t(e.text)))
    };
    let row = |from: usize| {
        div()
            .h_flex()
            .items_stretch()
            .gap_3()
            .children((from..from + 4).map(tile))
    };
    div()
        .v_flex()
        .gap_3()
        .child(
            div()
                .text_12()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(gray(600))
                .child(t("START WITH THESE")),
        )
        .child(row(0))
        .child(row(4))
        .child(
            div()
                .h_flex()
                .flex_wrap()
                .items_center()
                .gap_x_5()
                .gap_y_2()
                .pt_1()
                .text_12()
                .child(
                    div()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(gray(600))
                        .child(t("IN AN ENTRY")),
                )
                .children(ENTRY_BASICS.iter().map(|(keys, what)| {
                    div()
                        .h_flex()
                        .items_center()
                        .gap_2()
                        .child(shortcut_keys(keys))
                        .child(div().text_color(gray(700)).child(t(what)))
                })),
        )
}

impl Render for ShortcutsView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let mac = cfg!(target_os = "macos");
        let query = self.query(cx);
        let searching = !query.trim().is_empty();
        // The groups with a shortcut the search finds, and those shortcuts.
        let found: Vec<(&ShortcutGroup, Vec<&Shortcut>)> = GROUPS
            .iter()
            .map(|g| {
                let shown = g
                    .shortcuts
                    .iter()
                    .filter(|s| matches(g, s, &query, mac))
                    .collect::<Vec<_>>();
                (g, shown)
            })
            .filter(|(_, shown)| !shown.is_empty())
            .collect();
        // Two columns, each group going to the shorter one.
        let mut columns: [(usize, Vec<Div>); 2] = [(0, Vec::new()), (0, Vec::new())];
        for (group, shown) in found.iter() {
            let c = if columns[0].0 <= columns[1].0 { 0 } else { 1 };
            columns[c].0 += shown.len() + 2;
            columns[c].1.push(group_card(group, shown.clone()));
        }
        let nothing = found.is_empty();
        let [(_, left), (_, right)] = columns;

        let search = div()
            .h_flex()
            .gap_2()
            .px_3()
            .h(px(40.))
            .rounded(books::radius_md())
            .border_1()
            .border_color(gray(300))
            .child(books::icon("search", px(16.), gray(500)))
            .child(
                div()
                    .flex_1()
                    .child(Input::new(&self.input).appearance(false).text_14()),
            );

        let guide = div()
            .id("keyboard-guide")
            .text_13()
            .text_color(books::color("blue", 500))
            .cursor_pointer()
            .hover(|d| d.underline())
            .child(key_hint(t("Read the full keyboard guide"), &["F1"]))
            .on_click(|_, _, cx| cx.open_url(GUIDE_URL));

        let body = div()
            .id("shortcuts-scroll")
            .flex_shrink(1.)
            .min_h_0()
            .overflow_y_scroll()
            .track_scroll(&self.scroll)
            .child(
                div()
                    .v_flex()
                    .gap_6()
                    .p_6()
                    .when(!searching, |d| d.child(essentials()))
                    .when(nothing, |d| {
                        d.child(div().text_13().text_color(gray(600)).child(t(
                            "No shortcut matches. Try another word, or a key such as F8.",
                        )))
                    })
                    .child(
                        div()
                            .h_flex()
                            .items_start()
                            .gap_4()
                            .child(div().v_flex().flex_1().min_w_0().gap_4().children(left))
                            .child(div().v_flex().flex_1().min_w_0().gap_4().children(right)),
                    )
                    .child(guide),
            );

        let intro = div()
            .v_flex()
            .gap_3()
            .px_6()
            .pt_4()
            .child(div().text_13().text_color(gray(700)).child(tr(
                "Latte Books is made to be worked from the keyboard, from the first field of an entry to the last row of a report. Press ${0} anywhere to see these keys.",
                &[&keys_text(&[PMOD, "/"], mac)],
            )))
            .child(search);

        let viewport = window.viewport_size();
        div()
            .v_flex()
            .text_color(gray(900))
            .capture_key_down(cx.listener(Self::on_key_down))
            .map(|d| {
                if self.overlay {
                    d.w(px(960.).min(viewport.width - px(64.)))
                        .max_h(viewport.height - px(96.))
                        .child(
                            div()
                                .h_flex()
                                .h(px(56.))
                                .px_6()
                                .flex_none()
                                .justify_between()
                                .border_b_1()
                                .border_color(gray(200))
                                .child(
                                    div()
                                        .text_18()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .child(t("Keyboard Shortcuts")),
                                )
                                .child(div().text_12().text_color(gray(600)).child(key_hint(
                                    t("Close"),
                                    &[latte_core::views::shortcuts::ESC],
                                ))),
                        )
                } else {
                    d.size_full()
                        .child(page_header(t("Keyboard Shortcuts"), cx))
                }
            })
            .child(intro)
            .child(body)
    }
}
