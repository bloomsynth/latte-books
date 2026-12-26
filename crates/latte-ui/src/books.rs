//! Frappe Books' look: its colours (`colors.json`), type scale and radii
//! (`tailwind.config.js`), the Inter font and its icons @ v0.36.0.
//!
//! The screens use these instead of gpui-kit's defaults, so they look as Books does. The
//! rem stays at 16px, as in a browser, so GPUI's spacing (`p_4` is 1rem) is Tailwind's.

use std::borrow::Cow;

use gpui_kit::component::{Theme, ThemeMode};
use gpui_kit::*;

use crate::theme::{self, ThemeId};

/// Whether Books' `dark:` colours are in use: Dark Mode (SystemSettings' `darkMode`,
/// `src/utils/theme.ts`) in the Default theme, or a dark theme.
pub fn is_dark() -> bool {
    theme::palette().dark
}

/// `light` normally, `dark` in dark mode: a Books class and its `dark:` variant.
pub fn pick(light: Hsla, dark: Hsla) -> Hsla {
    if is_dark() { dark } else { light }
}

/// A colour from `colors.json`, as `0xRRGGBB`.
pub fn hex(rgb: u32) -> Hsla {
    gpui_kit::rgb(rgb).into()
}

/// `colors.black`: Books' text and primary button colour; `dark:text-white`.
pub fn black() -> Hsla {
    hex(theme::palette().ink)
}

/// Text on a [`black`] button: white, `dark:text-black`.
pub fn on_black() -> Hsla {
    hex(theme::palette().on_ink)
}

/// White: a page's background, `dark:bg-gray-875`.
pub fn white() -> Hsla {
    pick(hex(theme::palette().page), raw_gray(875))
}

/// What floats over a page (`Modal.vue`, `Dialog.vue`, `Popover.vue`, `Toast.vue`,
/// `Dropdown.vue`): white, `dark:bg-gray-850`.
pub fn surface() -> Hsla {
    pick(hex(theme::palette().surface), raw_gray(850))
}

/// The `dark:` shade Books most often pairs with a light gray across its components:
/// `bg-gray-25 dark:bg-gray-875`, `bg-gray-50 dark:bg-gray-850`,
/// `border-gray-200 dark:border-gray-800`, `text-gray-600 dark:text-gray-400`,
/// `text-gray-900 dark:text-gray-100` and so on.
pub fn dark_gray_shade(shade: u16) -> u16 {
    match shade {
        25 => 875,
        50 => 850,
        100 => 890,
        200 => 800,
        300 => 700,
        400 => 600,
        500 => 500,
        600 => 400,
        700 => 300,
        800 => 200,
        850 | 900 => 100,
        875 => 50,
        _ => 25,
    }
}

/// A gray, in its `dark:` shade in dark mode, so every screen follows the theme.
pub fn gray(shade: u16) -> Hsla {
    if is_dark() {
        raw_gray(dark_gray_shade(shade))
    } else {
        raw_gray(shade)
    }
}

/// A gray of the theme (Books' are `colors.json`'s) as it is, whatever the mode.
pub fn raw_gray(shade: u16) -> Hsla {
    hex(raw_gray_rgb(theme::palette(), shade))
}

/// A palette's gray, as `0xRRGGBB`.
fn raw_gray_rgb(palette: &theme::Palette, shade: u16) -> u32 {
    let i = match shade {
        25 => 0,
        50 => 1,
        100 => 2,
        200 => 3,
        300 => 4,
        400 => 5,
        500 => 6,
        600 => 7,
        700 => 8,
        800 => 9,
        850 => 10,
        875 => 11,
        890 => 12,
        _ => 13,
    };
    palette.grays[i]
}

/// A shade of one of Books' named colours (`getValidColor`); unknown names are gray. In
/// dark mode the pale backgrounds and deep text shades swap ends (`getBgColorClass`'s
/// `dark:bg-*-800`, `getTextColorClass`'s `dark:text-*-200`), and 300 and 400 become 600
/// (`getColorClass`'s `darkvalue`).
pub fn color(name: &str, shade: u16) -> Hsla {
    raw_color(
        name,
        if is_dark() {
            dark_color_shade(shade)
        } else {
            shade
        },
    )
}

/// The `dark:` shade of a named colour's shade, as [`color`] picks it.
pub fn dark_color_shade(shade: u16) -> u16 {
    match shade {
        300 | 400 => 600,
        s if s <= 200 || s >= 700 => 1000 - s.min(900),
        s => s,
    }
}

/// A named colour's shade as it is, whatever the mode.
pub fn raw_color(name: &str, shade: u16) -> Hsla {
    let i = (shade / 100).clamp(1, 9) as usize - 1;
    if let Some((_, shades)) = theme::palette().colors.iter().find(|(n, _)| *n == name) {
        return hex(shades[i]);
    }
    let shades: [u32; 9] = match name {
        "red" => [
            0xFFF0F0, 0xFCD7D7, 0xF9C6C6, 0xEB9091, 0xE03636, 0xCC2929, 0xB52A2A, 0x941F1F,
            0x6B1515,
        ],
        "orange" => [
            0xFFF1E7, 0xFCE6D5, 0xF7D6BD, 0xF0B58B, 0xE86C13, 0xD45A08, 0xBD3E0C, 0x9E3513,
            0x6B2711,
        ],
        "yellow" => [
            0xFFF7D3, 0xF7E9A8, 0xF5E171, 0xF2D14B, 0xEDBA13, 0xD1930D, 0xAB6E05, 0x8C5600,
            0x733F12,
        ],
        "green" => [
            0xE4F5E9, 0xDAF0E1, 0xCAE5D4, 0xB6DEC5, 0x59BA8B, 0x30A66D, 0x278F5E, 0x16794C,
            0x173B2C,
        ],
        "teal" => [
            0xE6F7F4, 0xBAE8E1, 0x97DED4, 0x73D1C4, 0x36BAAD, 0x0B9E92, 0x0F736B, 0x115C57,
            0x114541,
        ],
        "blue" => [
            0xEDF6FD, 0xE3F1FD, 0xC9E7FC, 0x70B6F0, 0x33A1FF, 0x007BE0, 0x0070CC, 0x005CA3,
            0x004880,
        ],
        "indigo" => [
            0xEBF4FF, 0xC3DAFE, 0xA3BFFA, 0x7F9CF5, 0x667EEA, 0x5A67D8, 0x4C51BF, 0x434190,
            0x3C366B,
        ],
        "purple" => [
            0xF9F0FF, 0xF1E5FA, 0xE9D6F5, 0xD6C1E6, 0x9C45E3, 0x8642C2, 0x6E399D, 0x5C2F83,
            0x401863,
        ],
        "pink" => [
            0xFEEEF8, 0xF8E2F0, 0xF2D4E6, 0xE9C4DA, 0xDF9EB8, 0xCF3A96, 0x9C2671, 0x801458,
            0x570F3E,
        ],
        _ => return raw_gray(shade),
    };
    hex(shades[i])
}

/// `getBgTextColorClass`: a badge or pill's background and text, by colour name.
pub fn bg_text(name: &str) -> (Hsla, Hsla) {
    let name = match name {
        "orange" | "green" | "red" | "yellow" | "blue" | "indigo" | "pink" | "purple" | "teal" => {
            name
        }
        _ => "gray",
    };
    (color(name, 200), color(name, 700))
}

/// Books' type scale (`tailwind.config.js` `fontSize`), in place of GPUI's rem sizes.
pub trait Text: Styled + Sized {
    /// `text-xs`: 11px.
    fn text_11(self) -> Self {
        self.text_size(px(11.))
    }
    /// `text-sm`: 12px.
    fn text_12(self) -> Self {
        self.text_size(px(12.))
    }
    /// `text-base`: 13px.
    fn text_13(self) -> Self {
        self.text_size(px(13.))
    }
    /// `text-lg`: 14px.
    fn text_14(self) -> Self {
        self.text_size(px(14.))
    }
    /// `text-xl`: 18px.
    fn text_18(self) -> Self {
        self.text_size(px(18.))
    }
    /// `text-2xl`: 20px.
    fn text_20(self) -> Self {
        self.text_size(px(20.))
    }
}

impl<T: Styled> Text for T {}

/// `rounded`: 5px, or the theme's.
pub fn radius() -> Pixels {
    px(5. * theme::palette().roundness)
}
/// `rounded-md`: 6px, or the theme's.
pub fn radius_md() -> Pixels {
    px(6. * theme::palette().roundness)
}
/// `rounded-lg`: 8px, or the theme's.
pub fn radius_lg() -> Pixels {
    px(8. * theme::palette().roundness)
}

/// The page header's background and title, when the theme draws it its own way.
pub fn header_colors() -> Option<(Hsla, Hsla)> {
    theme::palette().header.map(|(bg, fg)| (hex(bg), hex(fg)))
}

/// Muted text in the page header: `text`, or the theme's header text, softened.
pub fn header_muted(text: Hsla) -> Hsla {
    header_colors().map_or(text, |(_, fg)| fg.opacity(0.75))
}

/// A hovered or selected row's background: `hover`, or the theme's highlight.
pub fn row_highlight(hover: Hsla) -> Hsla {
    theme::palette().highlight.map_or(hover, hex)
}

/// `--h-row-largest`, a page header's height.
pub const H_PAGE_HEADER: Pixels = px(64.);
/// `--w-sidebar`.
pub const W_SIDEBAR: Pixels = px(224.);
/// Latte's own: the compact sidebar's strip of icons (`crate::sidebar_mode`).
pub const W_SIDEBAR_COMPACT: Pixels = px(56.);
/// `--w-form`.
pub const W_FORM: Pixels = px(600.);

/// `shadow-lg`.
pub fn shadow_lg() -> Vec<BoxShadow> {
    vec![
        BoxShadow {
            color: hsla(0., 0., 0., 0.1),
            offset: point(px(0.), px(10.)),
            blur_radius: px(15.),
            spread_radius: px(-3.),
            inset: false,
        },
        BoxShadow {
            color: hsla(0., 0., 0., 0.05),
            offset: point(px(0.), px(4.)),
            blur_radius: px(6.),
            spread_radius: px(-2.),
            inset: false,
        },
    ]
}

/// Inter, which Books bundles; Latte bundles the same font. Then the Geek theme's
/// JetBrains Mono.
const FONTS: [&[u8]; 8] = [
    include_bytes!("../fonts/Inter-Regular.otf"),
    include_bytes!("../fonts/Inter-Medium.otf"),
    include_bytes!("../fonts/Inter-SemiBold.otf"),
    include_bytes!("../fonts/Inter-Bold.otf"),
    include_bytes!("../fonts/JetBrainsMono-Regular.ttf"),
    include_bytes!("../fonts/JetBrainsMono-Medium.ttf"),
    include_bytes!("../fonts/JetBrainsMono-SemiBold.ttf"),
    include_bytes!("../fonts/JetBrainsMono-Bold.ttf"),
];

/// Loads the fonts and sets gpui-kit's theme to the chosen theme's colours, so its
/// inputs, popovers and scrollbars match the screens drawn here.
pub fn init(cx: &mut App) {
    // The Ledger theme's Liberation Serif, which the print templates bundle already.
    let serif = [latte_print::SERIF_REGULAR, latte_print::SERIF_BOLD];
    cx.text_system()
        .add_fonts(
            FONTS
                .iter()
                .chain(serif.iter())
                .map(|f| Cow::Borrowed(*f))
                .collect(),
        )
        .ok();
    theme::set(theme::saved(), false);
    apply_theme(cx);
}

/// `setDarkMode`: draws the app light or dark from now on, in the Default theme.
pub fn set_dark(dark: bool, cx: &mut App) {
    apply(theme::current(), dark, cx);
}

/// Draws the app in `id`, with Dark Mode `dark`, from now on.
pub fn apply(id: ThemeId, dark: bool, cx: &mut App) {
    if theme::set(id, dark) {
        apply_theme(cx);
        cx.refresh_windows();
    }
}

/// gpui-kit's theme in the chosen theme's colours.
fn apply_theme(cx: &mut App) {
    let mode = if is_dark() {
        ThemeMode::Dark
    } else {
        ThemeMode::Light
    };
    Theme::change(mode, None, cx);
    let theme = Theme::global_mut(cx);
    theme.font_family = crate::theme::palette().font.into();
    theme.font_size = px(16.);
    theme.radius = radius();
    theme.radius_lg = radius_lg();
    theme.shadow = false;
    theme.focus_ring = false;
    let c = &mut theme.colors;
    c.background = white();
    c.foreground = gray(900);
    c.border = gray(200);
    c.input = gray(200);
    c.ring = gray(300);
    c.caret = gray(900);
    c.selection = color("blue", 300).opacity(0.6);
    c.muted = gray(50);
    c.muted_foreground = gray(600);
    c.accent = gray(100);
    c.accent_foreground = gray(900);
    c.primary = pick(black(), raw_gray(300));
    c.primary_hover = c.primary;
    c.primary_active = c.primary;
    c.primary_foreground = on_black();
    c.secondary = gray(200);
    c.secondary_hover = gray(200);
    c.secondary_active = gray(300);
    c.secondary_foreground = gray(700);
    c.popover = surface();
    c.popover_foreground = gray(900);
    c.list = white();
    c.list_hover = row_highlight(gray(100));
    c.list_active = gray(100);
    c.list_active_border = gray(100);
    c.list_even = white();
    c.list_head = white();
    c.table = white();
    c.table_head = white();
    c.table_head_foreground = gray(600);
    c.table_hover = row_highlight(gray(50));
    c.table_active = gray(100);
    c.table_active_border = gray(100);
    c.table_even = white();
    c.table_row_border = gray(200);
    c.tab_bar = white();
    c.tab_active = white();
    c.tab_active_foreground = gray(900);
    c.tab_foreground = gray(700);
    c.scrollbar = white().opacity(0.);
    c.scrollbar_thumb = pick(raw_gray(100), raw_gray(850));
    c.scrollbar_thumb_hover = pick(raw_gray(200), raw_gray(800));
    c.sidebar = pick(raw_gray(25), raw_gray(900));
    c.sidebar_border = gray(200);
    c.sidebar_foreground = gray(700);
    c.danger = color("red", 500);
    c.danger_foreground = hex(0xFFFFFF);
    c.success = color("green", 600);
    c.success_foreground = hex(0xFFFFFF);
    c.warning = color("orange", 500);
    c.info = color("blue", 500);
    c.red = color("red", 500);
    c.green = color("green", 600);
    c.yellow = color("yellow", 500);
    c.blue = color("blue", 500);
    c.cyan = color("teal", 500);
    c.switch = gray(300);
    c.progress_bar = gray(800);
    c.skeleton = gray(100);
}

/// The app's assets: Books' icons, then gpui-kit's.
pub struct Assets;

macro_rules! sidebar {
    ($name:literal, $state:literal) => {
        (
            concat!("books/sidebar/", $name, "-", $state, ".svg"),
            include_bytes!(concat!("../icons/sidebar/", $name, "-", $state, ".svg")),
        )
    };
}

macro_rules! feather {
    ($name:literal) => {
        (
            concat!("feather/", $name, ".svg"),
            include_bytes!(concat!("../icons/feather/", $name, ".svg")),
        )
    };
}

/// Books' two-tone sidebar icons (`src/components/Icons/18`, `24/general.vue`), drawn in
/// the colours `Icons/base.vue` gives them, Get Started's cards', the chart of accounts'
/// (`getIconComponent`),
/// and the controls' own icons.
static OWN: &[(&str, &[u8])] = &[
    (
        "books/check-on.svg",
        include_bytes!("../icons/check-on.svg"),
    ),
    (
        "books/check-off.svg",
        include_bytes!("../icons/check-off.svg"),
    ),
    (
        "books/selector.svg",
        include_bytes!("../icons/selector.svg"),
    ),
    (
        "books/coa/assets.svg",
        include_bytes!("../icons/coa/assets.svg"),
    ),
    (
        "books/coa/expenses.svg",
        include_bytes!("../icons/coa/expenses.svg"),
    ),
    (
        "books/coa/income.svg",
        include_bytes!("../icons/coa/income.svg"),
    ),
    (
        "books/coa/liabilities.svg",
        include_bytes!("../icons/coa/liabilities.svg"),
    ),
    (
        "books/coa/leaf.svg",
        include_bytes!("../icons/coa/leaf.svg"),
    ),
    (
        "books/coa/folder.svg",
        include_bytes!("../icons/coa/folder.svg"),
    ),
    (
        "books/get-started/customer.svg",
        include_bytes!("../icons/get-started/customer.svg"),
    ),
    (
        "books/get-started/general.svg",
        include_bytes!("../icons/get-started/general.svg"),
    ),
    (
        "books/get-started/green-check.svg",
        include_bytes!("../icons/get-started/green-check.svg"),
    ),
    (
        "books/get-started/invoice.svg",
        include_bytes!("../icons/get-started/invoice.svg"),
    ),
    (
        "books/get-started/item.svg",
        include_bytes!("../icons/get-started/item.svg"),
    ),
    (
        "books/get-started/opening-ac.svg",
        include_bytes!("../icons/get-started/opening-ac.svg"),
    ),
    (
        "books/get-started/percentage.svg",
        include_bytes!("../icons/get-started/percentage.svg"),
    ),
    (
        "books/get-started/purchase-invoice.svg",
        include_bytes!("../icons/get-started/purchase-invoice.svg"),
    ),
    (
        "books/get-started/review-ac.svg",
        include_bytes!("../icons/get-started/review-ac.svg"),
    ),
    (
        "books/get-started/sales-invoice.svg",
        include_bytes!("../icons/get-started/sales-invoice.svg"),
    ),
    (
        "books/get-started/supplier.svg",
        include_bytes!("../icons/get-started/supplier.svg"),
    ),
    (
        "books/get-started/system.svg",
        include_bytes!("../icons/get-started/system.svg"),
    ),
    ("books/camera.svg", include_bytes!("../icons/camera.svg")),
    sidebar!("common-entries", "active"),
    sidebar!("common-entries", "inactive"),
    sidebar!("dashboard", "active"),
    sidebar!("dashboard", "inactive"),
    sidebar!("general", "active"),
    sidebar!("general", "inactive"),
    sidebar!("gst", "active"),
    sidebar!("gst", "inactive"),
    sidebar!("inventory", "active"),
    sidebar!("inventory", "inactive"),
    sidebar!("pos", "active"),
    sidebar!("pos", "inactive"),
    sidebar!("purchase", "active"),
    sidebar!("purchase", "inactive"),
    sidebar!("reports", "active"),
    sidebar!("reports", "inactive"),
    sidebar!("sales", "active"),
    sidebar!("sales", "inactive"),
    sidebar!("settings", "active"),
    sidebar!("settings", "inactive"),
    feather!("alert-circle"),
    feather!("alert-triangle"),
    feather!("arrow-down"),
    feather!("arrow-left"),
    feather!("arrow-up"),
    feather!("calendar"),
    feather!("check"),
    feather!("check-circle"),
    feather!("chevron-down"),
    feather!("chevron-left"),
    feather!("chevron-right"),
    feather!("chevron-up"),
    feather!("chevrons-left"),
    feather!("chevrons-right"),
    feather!("command"),
    feather!("database"),
    feather!("download"),
    feather!("edit"),
    feather!("external-link"),
    feather!("eye"),
    feather!("file"),
    feather!("filter"),
    feather!("flag"),
    feather!("grid"),
    feather!("help-circle"),
    feather!("info"),
    feather!("link"),
    feather!("list"),
    feather!("maximize"),
    feather!("minimize"),
    feather!("minus"),
    feather!("monitor"),
    feather!("more-horizontal"),
    feather!("paperclip"),
    feather!("plus"),
    feather!("printer"),
    feather!("refresh-cw"),
    feather!("search"),
    feather!("settings"),
    feather!("sidebar"),
    feather!("square"),
    feather!("star"),
    feather!("trash"),
    feather!("trash-2"),
    feather!("upload"),
    feather!("x"),
    feather!("x-circle"),
];

/// The sidebar's colours: Books' grays, or the theme's own.
pub struct SidebarColors {
    pub background: Hsla,
    pub border: Hsla,
    pub company: Hsla,
    /// A group's and an item's label.
    pub group: Hsla,
    pub item: Hsla,
    pub hover: Hsla,
    /// The current page's row, its label and the mark at its left.
    pub active: Hsla,
    pub active_group: Hsla,
    pub active_item: Hsla,
    pub mark: Hsla,
    pub link: Hsla,
    pub link_hover: Hsla,
    pub version: Hsla,
}

/// The sidebar's colours (`Sidebar.vue`), as the theme draws them.
pub fn sidebar_colors() -> SidebarColors {
    match &theme::palette().sidebar {
        Some(s) => SidebarColors {
            background: hex(s.background),
            border: hex(s.border),
            company: hex(s.company),
            group: hex(s.text),
            item: hex(s.text).opacity(0.85),
            hover: hex(s.hover),
            active: hex(s.active),
            active_group: hex(s.active_text),
            active_item: hex(s.active_text),
            mark: hex(s.mark),
            link: hex(s.link),
            link_hover: hex(s.link_hover),
            version: hex(s.link),
        },
        // `hover:bg-gray-100 dark:hover:bg-gray-875`, and the current entry's
        // `border-gray-800 dark:border-gray-100`.
        None => SidebarColors {
            background: pick(raw_gray(25), raw_gray(900)),
            border: gray(200),
            company: pick(black(), raw_gray(200)),
            group: pick(raw_gray(700), raw_gray(300)),
            item: pick(raw_gray(700), raw_gray(400)),
            hover: pick(raw_gray(100), raw_gray(875)),
            active: pick(raw_gray(100), raw_gray(875)),
            active_group: pick(raw_gray(900), raw_gray(25)),
            active_item: pick(raw_gray(900), raw_gray(100)),
            mark: pick(raw_gray(800), raw_gray(100)),
            // `text-gray-600 dark:text-gray-500 hover:text-gray-800 dark:hover:text-gray-400`.
            link: pick(raw_gray(600), raw_gray(500)),
            link_hover: pick(raw_gray(800), raw_gray(400)),
            version: pick(raw_gray(500), raw_gray(600)),
        },
    }
}

/// A sidebar group's icon (`Icon.vue`), in the grays `Icons/base.vue` gives it for the
/// mode.
pub fn sidebar_icon(name: &str, active: bool) -> SharedString {
    let state = if active { "active" } else { "inactive" };
    let id = theme::current();
    let dir = if theme::palette().sidebar.is_some() {
        format!("theme/{}/sidebar", id.key())
    } else if id != ThemeId::Default {
        format!(
            "theme/{}/{}",
            id.key(),
            if is_dark() { "sidebar-dark" } else { "sidebar" }
        )
    } else if is_dark() {
        "sidebar-dark".into()
    } else {
        "sidebar".into()
    };
    SharedString::from(format!("books/{dir}/{name}-{state}.svg"))
}

/// `Icons/base.vue`'s dark grays in place of its light ones: `lightColor` 600 or 400
/// becomes 500 or 700, `darkColor` 800 or 600 becomes 200 or 500, and `bgColor` 100
/// becomes 900.
fn dark_sidebar_svg(svg: &[u8], active: bool) -> Vec<u8> {
    let svg = String::from_utf8_lossy(svg);
    let swaps: &[(&str, &str)] = if active {
        &[
            ("#383838", "#EDEDED"),
            ("#7C7C7C", "#999999"),
            ("#F3F3F3", "#171717"),
        ]
    } else {
        &[
            ("#7C7C7C", "#999999"),
            ("#C7C7C7", "#525252"),
            ("#F3F3F3", "#171717"),
        ]
    };
    let mut out = svg.into_owned();
    // Through a placeholder, so one swap's result isn't swapped again.
    for (i, (from, _)) in swaps.iter().enumerate() {
        out = out.replace(from, &format!("@{i}@"));
    }
    for (i, (_, to)) in swaps.iter().enumerate() {
        out = out.replace(&format!("@{i}@"), to);
    }
    out.into_bytes()
}

/// One of Books' two-gray icons in the grays it has in the mode: the chart of accounts'
/// (`ChartOfAccounts.vue`'s `lightColor` and `darkColor`, 400 and 700, or 600 and 400 in
/// dark mode). `path` is the light icon's.
pub fn themed_icon(path: &str) -> SharedString {
    let id = theme::current();
    match path.strip_prefix("books/") {
        Some(rest) if id != ThemeId::Default => {
            let mode = if is_dark() { "dark/" } else { "" };
            SharedString::from(format!("books/theme/{}/{mode}{rest}", id.key()))
        }
        Some(rest) if is_dark() => SharedString::from(format!("books/dark/{rest}")),
        _ => SharedString::from(path.to_owned()),
    }
}

/// Books' grays in an icon swapped for a theme's, through placeholders so one swap's
/// result isn't swapped again.
fn recolor_svg(svg: &[u8], swaps: &[(u32, u32)]) -> Vec<u8> {
    let mut out = String::from_utf8_lossy(svg).into_owned();
    for (i, (from, _)) in swaps.iter().enumerate() {
        out = out.replace(&format!("#{from:06X}"), &format!("@{i}@"));
    }
    for (i, (_, to)) in swaps.iter().enumerate() {
        out = out.replace(&format!("@{i}@"), &format!("#{to:06X}"));
    }
    out.into_bytes()
}

/// An icon in a theme other than Default (`books/theme/<theme>/...`): Books' icon, in its
/// dark grays if the theme is dark, then in the theme's grays, or in the sidebar's own
/// colours.
fn theme_svg(rest: &str) -> Option<Vec<u8>> {
    let (key, rest) = rest.split_once('/')?;
    let palette = ThemeId::from_key(key)?.palette(false);
    let find = |path: &str| OWN.iter().find(|(p, _)| *p == path).map(|(_, b)| *b);
    if let Some(icon) = rest.strip_prefix("sidebar/")
        && let Some(sidebar) = &palette.sidebar
    {
        let bytes = find(&format!("books/sidebar/{icon}"))?;
        let ((a, b), from) = if icon.ends_with("-active.svg") {
            (sidebar.icon_active, (0x383838, 0x7C7C7C))
        } else {
            (sidebar.icon_inactive, (0x7C7C7C, 0xC7C7C7))
        };
        return Some(recolor_svg(bytes, &[(from.0, a), (from.1, b)]));
    }
    let (dark, rest) = match rest.strip_prefix("dark/") {
        Some(rest) => (true, rest),
        None => (false, rest),
    };
    let (dark, rest) = match rest.strip_prefix("sidebar-dark/") {
        Some(icon) => (true, format!("sidebar/{icon}")),
        None => (dark, rest.to_owned()),
    };
    let light = find(&format!("books/{rest}"))?;
    let books = if !dark {
        light.to_vec()
    } else if let Some(icon) = rest.strip_prefix("sidebar/") {
        dark_sidebar_svg(light, icon.ends_with("-active.svg"))
    } else {
        dark_coa_svg(light)
    };
    let swaps: Vec<(u32, u32)> = BOOKS_GRAY_SHADES
        .iter()
        .map(|&shade| {
            (
                raw_gray_rgb(&theme::DEFAULT, shade),
                raw_gray_rgb(palette, shade),
            )
        })
        .collect();
    Some(recolor_svg(&books, &swaps))
}

/// The shades of Books' grays.
const BOOKS_GRAY_SHADES: [u16; 14] = [
    25, 50, 100, 200, 300, 400, 500, 600, 700, 800, 850, 875, 890, 900,
];

/// The chart of accounts' icons with `ChartOfAccounts.vue`'s dark grays.
fn dark_coa_svg(svg: &[u8]) -> Vec<u8> {
    String::from_utf8_lossy(svg)
        .replace("#C7C7C7", "@light@")
        .replace("#525252", "#C7C7C7")
        .replace("@light@", "#7C7C7C")
        .into_bytes()
}

impl AssetSource for Assets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        if let Some(rest) = path.strip_prefix("books/theme/") {
            return Ok(theme_svg(rest).map(Cow::Owned));
        }
        if let Some(rest) = path.strip_prefix("books/dark/coa/") {
            let light = format!("books/coa/{rest}");
            if let Some((_, bytes)) = OWN.iter().find(|(p, _)| *p == light) {
                return Ok(Some(Cow::Owned(dark_coa_svg(bytes))));
            }
        }
        if let Some(rest) = path.strip_prefix("books/sidebar-dark/") {
            let light = format!("books/sidebar/{rest}");
            if let Some((_, bytes)) = OWN.iter().find(|(p, _)| *p == light) {
                let active = rest.ends_with("-active.svg");
                return Ok(Some(Cow::Owned(dark_sidebar_svg(bytes, active))));
            }
        }
        if let Some((_, bytes)) = OWN.iter().find(|(p, _)| *p == path) {
            return Ok(Some(Cow::Borrowed(*bytes)));
        }
        gpui_kit::assets::Assets.load(path)
    }

    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        let mut list = gpui_kit::assets::Assets.list(path)?;
        list.extend(
            OWN.iter()
                .filter(|(p, _)| p.starts_with(path))
                .map(|(p, _)| SharedString::from(*p)),
        );
        Ok(list)
    }
}

/// A feather icon (`feather-icon`). GPUI draws an SVG in its own colour, not its
/// parent's text colour.
pub fn icon(name: &str, size: Pixels, color: Hsla) -> Svg {
    svg()
        .path(SharedString::from(format!("feather/{name}.svg")))
        .size(size)
        .flex_none()
        .text_color(color)
}
