//! Not in Books: how the sidebar is laid out. Full is Books' own; the two compact ones
//! keep a strip of the groups' icons, and show a group's pages in a menu beside its icon
//! or in a bar over the page.
//!
//! Like the theme (`crate::theme`), the layout is the computer's, not the company's: it is
//! kept in Latte's config. Hiding the sidebar (Shift+H) is apart from it: the sidebar comes
//! back as it was laid out.

use gpui_kit::component::*;
use gpui_kit::*;

use crate::books::{self, Text as _, gray};
use crate::i18n::t;
use crate::session::{config_value, set_config_value};

/// The config key the layout is kept under.
const KEY: &str = "sidebarLayout";
/// The config key of the compact layout Alt+H goes to from the full sidebar.
const COMPACT_KEY: &str = "sidebarCompactLayout";

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SidebarMode {
    /// Icons and names, with the current group's pages under it.
    Full,
    /// Icons only; clicking one opens a menu of its pages.
    Menus,
    /// Icons only; the picked one's pages are in a bar over the page.
    Bar,
}

struct Current(SidebarMode);

impl Global for Current {}

impl SidebarMode {
    /// Every layout, in the order Settings shows them.
    pub const ALL: [SidebarMode; 3] = [SidebarMode::Full, SidebarMode::Menus, SidebarMode::Bar];

    /// The name kept in the config.
    fn key(self) -> &'static str {
        match self {
            SidebarMode::Full => "full",
            SidebarMode::Menus => "menus",
            SidebarMode::Bar => "bar",
        }
    }

    fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|mode| mode.key() == key)
    }

    fn label(self) -> &'static str {
        match self {
            SidebarMode::Full => "Full",
            SidebarMode::Menus => "Compact, with menus",
            SidebarMode::Bar => "Compact, with a top bar",
        }
    }

    fn description(self) -> &'static str {
        match self {
            SidebarMode::Full => "Icons and names.",
            SidebarMode::Menus => "Icons only. Click one for a menu of its pages.",
            SidebarMode::Bar => "Icons only. The pages stay in a bar at the top.",
        }
    }

    /// The layout Alt+H goes to: a compact one goes to the full sidebar, which goes to
    /// `compact`, the compact one used last.
    fn switched(self, compact: Option<SidebarMode>) -> Self {
        match self {
            SidebarMode::Full => compact
                .filter(|mode| *mode != SidebarMode::Full)
                .unwrap_or(SidebarMode::Menus),
            _ => SidebarMode::Full,
        }
    }
}

/// The layout in use.
pub fn current(cx: &App) -> SidebarMode {
    cx.try_global::<Current>()
        .map_or(SidebarMode::Full, |current| current.0)
}

/// Uses the layout kept in the config, or Full.
pub fn load(cx: &mut App) {
    let mode = config_value(KEY)
        .and_then(|key| SidebarMode::from_key(&key))
        .unwrap_or(SidebarMode::Full);
    cx.set_global(Current(mode));
}

/// Picks `mode` and keeps it in the config, redrawing every window.
pub fn choose(mode: SidebarMode, cx: &mut App) {
    set_config_value(KEY, mode.key());
    if mode != SidebarMode::Full {
        set_config_value(COMPACT_KEY, mode.key());
    }
    cx.set_global(Current(mode));
    cx.refresh_windows();
}

/// Alt+H: from the full sidebar to the compact one used last, and back.
pub fn switch(cx: &mut App) {
    let compact = config_value(COMPACT_KEY).and_then(|key| SidebarMode::from_key(&key));
    choose(current(cx).switched(compact), cx);
}

/// A sidebar row: a group, or an item of one.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum SideEntry {
    Group(usize),
    Item(usize, usize),
}

impl SideEntry {
    pub fn group(self) -> usize {
        match self {
            SideEntry::Group(g) | SideEntry::Item(g, _) => g,
        }
    }
}

/// The group whose pages a compact sidebar shows: the one the keyboard is in, and with the
/// pages in a bar, which is always there, else the one `picked`, else the page's own.
pub fn shown_group(
    mode: SidebarMode,
    cursor: Option<SideEntry>,
    picked: Option<usize>,
    active: Option<usize>,
) -> Option<usize> {
    let bar = mode == SidebarMode::Bar;
    cursor
        .map(SideEntry::group)
        .or(picked.filter(|_| bar))
        .or(active.filter(|_| bar))
}

/// Where an arrow key goes from `at` in a compact sidebar, whose groups have `items` items
/// each; `None` to stay. Up and Down move through the icons and a menu's pages; the pages
/// of the bar are side by side, so there Left and Right do. Right goes into a group's
/// pages, and Left (or Up, from a menu's first) back to its icon.
pub fn step_compact(
    mode: SidebarMode,
    items: &[usize],
    at: SideEntry,
    key: &str,
) -> Option<SideEntry> {
    let g = at.group();
    let count = items.get(g).copied().unwrap_or(0);
    let group = |g: usize| (g < items.len()).then_some(SideEntry::Group(g));
    let item = |i: usize| (i < count).then_some(SideEntry::Item(g, i));
    match (at, key) {
        (SideEntry::Group(_), "right") => item(0),
        (SideEntry::Item(_, i), "right") if mode == SidebarMode::Bar => item(i + 1),
        (SideEntry::Item(_, i), "left") if mode == SidebarMode::Bar && i > 0 => item(i - 1),
        (SideEntry::Item(..), "left") => group(g),
        (SideEntry::Item(_, i), "down") if mode == SidebarMode::Menus => item(i + 1),
        (SideEntry::Item(_, i), "up") if mode == SidebarMode::Menus => {
            if i > 0 {
                item(i - 1)
            } else {
                group(g)
            }
        }
        (_, "down") => group(g + 1),
        (_, "up") => g.checked_sub(1).and_then(group),
        _ => None,
    }
}

/// A card for each layout, each with a small picture of it; clicking one picks it.
/// Settings' Appearance tab shows them.
pub fn cards(cx: &App) -> Div {
    let chosen = current(cx);
    let colors = books::sidebar_colors();
    let line = |w: f32| div().h(px(4.)).w(px(w)).flex_none().bg(gray(300));
    let cards = SidebarMode::ALL.into_iter().map(|mode| {
        let full = mode == SidebarMode::Full;
        let rows = (0..4).map(|_| {
            div()
                .h_flex()
                .gap_1()
                .child(div().size(px(5.)).flex_none().bg(colors.link))
                .children(full.then(|| line(18.)))
        });
        let strip = div()
            .v_flex()
            .flex_none()
            .h_full()
            .w(px(if full { 38. } else { 13. }))
            .gap(px(5.))
            .p_1()
            .bg(colors.background)
            .border_r_1()
            .border_color(colors.border)
            .children(rows);
        let page = div()
            .v_flex()
            .gap_1()
            .p_2()
            .child(line(48.))
            .child(line(36.));
        let mut body = div()
            .relative()
            .v_flex()
            .flex_1()
            .h_full()
            .bg(books::white());
        if mode == SidebarMode::Bar {
            body = body.child(
                div()
                    .h_flex()
                    .h(px(13.))
                    .gap_1()
                    .px_1()
                    .bg(colors.background)
                    .border_b_1()
                    .border_color(colors.border)
                    .children((0..3).map(|_| line(16.))),
            );
        }
        body = body.child(page);
        if mode == SidebarMode::Menus {
            body = body.child(
                div()
                    .absolute()
                    .top(px(10.))
                    .left(px(3.))
                    .v_flex()
                    .gap_1()
                    .p_1()
                    .bg(books::surface())
                    .border_1()
                    .border_color(gray(400))
                    .rounded(books::radius())
                    .children((0..3).map(|_| line(28.))),
            );
        }
        let preview = div()
            .h_flex()
            .h(px(56.))
            .w_full()
            .rounded(books::radius())
            .overflow_hidden()
            .border_1()
            .border_color(gray(200))
            .child(strip)
            .child(body);
        div()
            .id(mode.key())
            .v_flex()
            .w(px(170.))
            .gap_1()
            .p_2()
            .cursor_pointer()
            .rounded(books::radius_lg())
            .border_2()
            .border_color(if mode == chosen {
                books::black()
            } else {
                gray(200)
            })
            .hover(|d| d.bg(gray(50)))
            .child(preview)
            .child(
                div()
                    .text_13()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(gray(900))
                    .child(t(mode.label())),
            )
            .child(
                div()
                    .text_11()
                    .text_color(gray(600))
                    .child(t(mode.description())),
            )
            .on_click(move |_, _, cx| choose(mode, cx))
    });
    div().flex().flex_row().flex_wrap().gap_2().children(cards)
}

#[cfg(test)]
mod tests {
    use super::SideEntry::{Group, Item};
    use super::{SidebarMode, shown_group, step_compact};

    /// Get Started, with no pages of its own, then a group of three and one of two.
    const ITEMS: [usize; 3] = [0, 3, 2];

    #[test]
    fn every_layout_is_kept_by_its_own_key() {
        for mode in SidebarMode::ALL {
            assert_eq!(SidebarMode::from_key(mode.key()), Some(mode));
        }
        assert_eq!(SidebarMode::from_key("missing"), None);
    }

    #[test]
    fn switching_returns_to_the_compact_layout_used_last() {
        use SidebarMode::{Bar, Full, Menus};
        assert_eq!(Full.switched(None), Menus);
        assert_eq!(Full.switched(Some(Bar)), Bar);
        assert_eq!(Full.switched(Some(Full)), Menus);
        assert_eq!(Menus.switched(Some(Menus)), Full);
        assert_eq!(Bar.switched(Some(Bar)), Full);
    }

    #[test]
    fn a_menu_opens_only_for_the_keyboards_group() {
        let menus = |cursor, picked| shown_group(SidebarMode::Menus, cursor, picked, Some(0));
        assert_eq!(menus(Some(Item(1, 2)), None), Some(1));
        assert_eq!(menus(None, None), None);
        // Picked in the bar before the layout was changed to menus: no menu opens by itself.
        assert_eq!(menus(None, Some(2)), None);
    }

    #[test]
    fn the_bar_shows_the_picked_group_until_the_pages_own() {
        let bar = |cursor, picked, active| shown_group(SidebarMode::Bar, cursor, picked, active);
        assert_eq!(bar(Some(Group(1)), Some(2), Some(0)), Some(1));
        assert_eq!(bar(None, Some(2), Some(0)), Some(2));
        assert_eq!(bar(None, None, Some(0)), Some(0));
        // Settings, in no group.
        assert_eq!(bar(None, None, None), None);
    }

    #[test]
    fn arrows_move_through_the_icons_and_a_menu() {
        let step = |at, key| step_compact(SidebarMode::Menus, &ITEMS, at, key);
        // Up and Down pass from icon to icon, not through the pages.
        assert_eq!(step(Group(0), "down"), Some(Group(1)));
        assert_eq!(step(Group(1), "down"), Some(Group(2)));
        assert_eq!(step(Group(2), "down"), None);
        assert_eq!(step(Group(0), "up"), None);
        // Right goes into the pages, when there are some.
        assert_eq!(step(Group(0), "right"), None);
        assert_eq!(step(Group(1), "right"), Some(Item(1, 0)));
        assert_eq!(step(Item(1, 0), "down"), Some(Item(1, 1)));
        assert_eq!(step(Item(1, 2), "down"), None);
        assert_eq!(step(Item(1, 1), "up"), Some(Item(1, 0)));
        assert_eq!(step(Item(1, 0), "up"), Some(Group(1)));
        assert_eq!(step(Item(1, 2), "left"), Some(Group(1)));
        assert_eq!(step(Item(1, 0), "right"), None);
    }

    #[test]
    fn arrows_move_along_the_bar() {
        let step = |at, key| step_compact(SidebarMode::Bar, &ITEMS, at, key);
        assert_eq!(step(Group(1), "right"), Some(Item(1, 0)));
        assert_eq!(step(Item(1, 0), "right"), Some(Item(1, 1)));
        assert_eq!(step(Item(1, 2), "right"), None);
        assert_eq!(step(Item(1, 1), "left"), Some(Item(1, 0)));
        assert_eq!(step(Item(1, 0), "left"), Some(Group(1)));
        assert_eq!(step(Item(1, 1), "down"), Some(Group(2)));
        assert_eq!(step(Item(1, 1), "up"), Some(Group(0)));
        assert_eq!(step(Item(2, 0), "down"), None);
    }
}
