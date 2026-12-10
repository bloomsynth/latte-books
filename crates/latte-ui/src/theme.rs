//! Not in Books: the app's themes. Default is Books' own look, light or dark as
//! SystemSettings' Dark Mode says; the others swap its palette (`crate::books`), font and
//! corners.
//!
//! The theme is the computer's, not the company's: it is kept in Latte's config, so it
//! holds on the file selector and for every company.

use std::sync::atomic::{AtomicU8, Ordering};

use gpui_kit::*;

use crate::books::{self, Text as _};
use crate::i18n::t;
use gpui_kit::component::*;

/// The config key the chosen theme is kept under.
const KEY: &str = "theme";

/// A theme the user can pick in Settings, System.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ThemeId {
    /// Books' own look, which follows Dark Mode.
    Default,
    /// The classic look of desktop accounting: a deep teal sidebar and title bar, a yellow
    /// bar on the current row, cream pages and square corners.
    Retro,
    /// For geeks: neon green and magenta on near-black, in a coding font.
    Geek,
    /// A paper account book: cream pages ruled in pale green, a red margin rule, ink-green
    /// headings and a serif face.
    Ledger,
}

impl ThemeId {
    /// Every theme, in the order Settings shows them.
    pub const ALL: [ThemeId; 4] = [
        ThemeId::Default,
        ThemeId::Retro,
        ThemeId::Geek,
        ThemeId::Ledger,
    ];

    /// The name kept in the config.
    pub fn key(self) -> &'static str {
        match self {
            ThemeId::Default => "default",
            ThemeId::Retro => "retro",
            ThemeId::Geek => "geek",
            ThemeId::Ledger => "ledger",
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|id| id.key() == key)
    }

    pub fn label(self) -> &'static str {
        match self {
            ThemeId::Default => "Default",
            ThemeId::Retro => "Retro",
            ThemeId::Geek => "Geek",
            ThemeId::Ledger => "Ledger",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            ThemeId::Default => "Clean and simple. Follows Dark Mode.",
            ThemeId::Retro => "Classic desktop accounting, in teal and yellow.",
            ThemeId::Geek => "Neon on black, in a coding font.",
            ThemeId::Ledger => "Cream paper and ink, like an account book.",
        }
    }

    /// The theme's palette; `dark` is Dark Mode, which only Default follows.
    pub fn palette(self, dark: bool) -> &'static Palette {
        match self {
            ThemeId::Default if dark => &DEFAULT_DARK,
            ThemeId::Default => &DEFAULT,
            ThemeId::Retro => &RETRO,
            ThemeId::Geek => &GEEK,
            ThemeId::Ledger => &LEDGER,
        }
    }

    fn index(self) -> u8 {
        Self::ALL.iter().position(|id| *id == self).unwrap_or(0) as u8
    }
}

/// A theme's colours, as `0xRRGGBB`, and its type and corners.
pub struct Palette {
    /// Whether the screens use their `dark:` colours, as in Books' dark mode.
    pub dark: bool,
    /// The grays, by shade: 25, 50, 100, 200, 300, 400, 500, 600, 700, 800, 850, 875, 890
    /// and 900. Every screen draws its grays from these.
    pub grays: [u32; 14],
    /// A page's background in a light theme (a dark theme's is gray 875).
    pub page: u32,
    /// What floats over a page in a light theme: dialogs, popovers, toasts.
    pub surface: u32,
    /// Headings, and the primary button.
    pub ink: u32,
    /// Text on the primary button.
    pub on_ink: u32,
    /// Named colours the theme draws its own way, each shade 100 to 900.
    pub colors: &'static [(&'static str, [u32; 9])],
    /// The font of the screens.
    pub font: &'static str,
    /// Corners: Books' radii times this.
    pub roundness: f32,
    /// The sidebar, when it isn't the page's grays.
    pub sidebar: Option<SidebarPalette>,
    /// A hovered row's background, when it isn't a gray.
    pub highlight: Option<u32>,
    /// The page header's background and title, when it isn't the page's.
    pub header: Option<(u32, u32)>,
}

/// A sidebar drawn in its own colours.
#[derive(Clone, Copy)]
pub struct SidebarPalette {
    pub background: u32,
    pub border: u32,
    pub company: u32,
    pub text: u32,
    pub hover: u32,
    /// The current page's row, its text and the mark at its left.
    pub active: u32,
    pub active_text: u32,
    pub mark: u32,
    /// The links at its foot, and on hover.
    pub link: u32,
    pub link_hover: u32,
    /// The two-tone icons: an open group's two colours, then a closed one's.
    pub icon_active: (u32, u32),
    pub icon_inactive: (u32, u32),
}

/// `colors.json`'s grays, as Books draws them.
const BOOKS_GRAYS: [u32; 14] = [
    0xFBFBFB, 0xF8F8F8, 0xF3F3F3, 0xEDEDED, 0xE2E2E2, 0xC7C7C7, 0x999999, 0x7C7C7C, 0x525252,
    0x383838, 0x282828, 0x212121, 0x1C1C1C, 0x171717,
];

pub static DEFAULT: Palette = Palette {
    dark: false,
    grays: BOOKS_GRAYS,
    page: 0xFFFFFF,
    surface: 0xFFFFFF,
    ink: 0x1E293B,
    on_ink: 0xFFFFFF,
    colors: &[],
    font: "Inter",
    roundness: 1.,
    sidebar: None,
    highlight: None,
    header: None,
};

pub static DEFAULT_DARK: Palette = Palette {
    dark: true,
    ink: 0xFFFFFF,
    on_ink: 0x1E293B,
    ..DEFAULT
};

/// Retro: classic desktop accounting software, as accountants have known it for decades.
/// Teal grays, a teal sidebar and title bar, the current row in yellow, cream pages and
/// square corners; charts in teal and amber.
pub static RETRO: Palette = Palette {
    dark: false,
    grays: [
        0xEEF4F3, 0xE6EFEE, 0xD8E6E4, 0xBFD3D0, 0xA6C2BE, 0x7FA39F, 0x5A817D, 0x3F6663, 0x2B4F4C,
        0x1C3B39, 0x15302E, 0x102624, 0x0C201E, 0x081816,
    ],
    page: 0xFFFDF2,
    surface: 0xFFFFF8,
    ink: 0x0E3A5C,
    on_ink: 0xFFFFFF,
    colors: &[
        (
            "blue",
            [
                0xE3F2F4, 0xC8E6EA, 0xA3D5DB, 0x6FBAC4, 0x2E97A6, 0x1F7F8C, 0x176A76, 0x115560,
                0x0C414A,
            ],
        ),
        (
            "pink",
            [
                0xFFF6DD, 0xFDEBB5, 0xFBDD86, 0xF7C94E, 0xF0B323, 0xD9961A, 0xB07514, 0x8A5A10,
                0x63400B,
            ],
        ),
    ],
    font: "Inter",
    roundness: 0.,
    sidebar: Some(SidebarPalette {
        background: 0x1D5C63,
        border: 0x154A50,
        company: 0xFFFFFF,
        text: 0xD9EEEC,
        hover: 0x26707A,
        active: 0xF5C842,
        active_text: 0x10222A,
        mark: 0xE8A317,
        link: 0xB7D6D3,
        link_hover: 0xFFFFFF,
        icon_active: (0xFFFFFF, 0xF5C842),
        icon_inactive: (0xA9CFCB, 0x6FA39E),
    }),
    highlight: Some(0xFCEBB0),
    header: Some((0x2B7A83, 0xFFFFFF)),
};

/// Geek: a terminal after dark. Green-tinted blacks, mint text, neon green headings and
/// a magenta accent, in JetBrains Mono; charts in cyan and magenta.
pub static GEEK: Palette = Palette {
    dark: true,
    grays: [
        0xF0FFF6, 0xDDFBE9, 0xC2F5D6, 0x9FEABD, 0x6FD99A, 0x49B878, 0x3A8F60, 0x2E6E4B, 0x24533A,
        0x1C3A2B, 0x141F1A, 0x0E1512, 0x0B110E, 0x080C0A,
    ],
    page: 0x0E1512,
    surface: 0x141F1A,
    ink: 0x39FF88,
    on_ink: 0x08110C,
    colors: &[
        (
            "blue",
            [
                0xE0FBFF, 0xB8F4FF, 0x8AEBFF, 0x4FDDFF, 0x1FCFFF, 0x00B4E6, 0x0090BA, 0x006C8C,
                0x00485E,
            ],
        ),
        (
            "pink",
            [
                0xFFE6FA, 0xFFC2F2, 0xFF99E8, 0xFF6BDD, 0xFF3DD2, 0xE61EB8, 0xB81493, 0x8A0C6E,
                0x5C0649,
            ],
        ),
    ],
    font: "JetBrains Mono",
    roundness: 0.4,
    sidebar: Some(SidebarPalette {
        background: 0x0A0E0C,
        border: 0x1C3A2B,
        company: 0xFF4FD8,
        text: 0x9FEABD,
        hover: 0x14241B,
        active: 0x1B2E24,
        active_text: 0x39FF88,
        mark: 0xFF4FD8,
        link: 0x49B878,
        link_hover: 0x39FF88,
        icon_active: (0x39FF88, 0xFF4FD8),
        icon_inactive: (0x49B878, 0x2E6E4B),
    }),
    highlight: None,
    header: None,
};

/// Ledger: a bound paper account book. Cream pages ruled in pale green, warm sepia
/// grays, ink-green headings and buttons, a red margin rule beside the sidebar, and
/// Liberation Serif; charts in green and red ink.
pub static LEDGER: Palette = Palette {
    dark: false,
    grays: [
        0xF7F0DE, 0xF2E9D2, 0xECE1C4, 0xCEDCCB, 0xC2C9A8, 0xAE9A71, 0x8C7955, 0x6E5D40, 0x54462F,
        0x3B3122, 0x2E261A, 0x272015, 0x211B12, 0x1B160E,
    ],
    page: 0xFBF6E8,
    surface: 0xFFFCF2,
    ink: 0x1F4D3A,
    on_ink: 0xFBF6E8,
    colors: &[
        (
            "blue",
            [
                0xE6F0EA, 0xCBE0D3, 0xA7C9B4, 0x7BAE8F, 0x4E9069, 0x2F7350, 0x245E41, 0x1C4A33,
                0x143526,
            ],
        ),
        (
            "pink",
            [
                0xFBEAE7, 0xF4CFC9, 0xEAAEA5, 0xDC8478, 0xC95A4C, 0xB23E30, 0x962F24, 0x78251C,
                0x561A14,
            ],
        ),
    ],
    font: "Liberation Serif",
    roundness: 0.4,
    sidebar: Some(SidebarPalette {
        background: 0xF1E7CC,
        border: 0xB23E30,
        company: 0x1F4D3A,
        text: 0x54462F,
        hover: 0xE8DBB8,
        active: 0xFBF6E8,
        active_text: 0x1F4D3A,
        mark: 0xB23E30,
        link: 0x6E5D40,
        link_hover: 0x1F4D3A,
        icon_active: (0x1F4D3A, 0xB23E30),
        icon_inactive: (0x8C7955, 0xCBB98F),
    }),
    highlight: Some(0xF3E8C8),
    header: None,
};

static CURRENT: AtomicU8 = AtomicU8::new(0);
static DARK: AtomicU8 = AtomicU8::new(0);

/// The theme in use.
pub fn current() -> ThemeId {
    ThemeId::ALL
        .get(CURRENT.load(Ordering::Relaxed) as usize)
        .copied()
        .unwrap_or(ThemeId::Default)
}

/// Whether Dark Mode is on (which only Default follows).
pub fn dark_mode() -> bool {
    DARK.load(Ordering::Relaxed) != 0
}

/// The palette in use.
pub fn palette() -> &'static Palette {
    current().palette(dark_mode())
}

/// The theme kept in the config, or Default.
pub fn saved() -> ThemeId {
    crate::session::config_value(KEY)
        .and_then(|key| ThemeId::from_key(&key))
        .unwrap_or(ThemeId::Default)
}

/// Uses `id` and Dark Mode from now on; true if either changed.
pub(crate) fn set(id: ThemeId, dark: bool) -> bool {
    let changed = id != current() || dark != dark_mode();
    CURRENT.store(id.index(), Ordering::Relaxed);
    DARK.store(dark as u8, Ordering::Relaxed);
    changed
}

/// Picks `id` and keeps it in the config, redrawing every window.
pub fn choose(id: ThemeId, cx: &mut App) {
    crate::session::set_config_value(KEY, id.key());
    crate::books::apply(id, dark_mode(), cx);
}

/// A card for each theme, each with a small picture of it; clicking one picks it. Settings'
/// Appearance tab and the setup wizard show them.
pub fn cards() -> Div {
    let chosen = current();
    let cards = ThemeId::ALL.into_iter().map(|id| {
        let palette = id.palette(false);
        let picked = id == chosen;
        let sidebar = palette
            .sidebar
            .as_ref()
            .map_or(palette.grays[0], |s| s.background);
        let accent = palette
            .sidebar
            .as_ref()
            .map_or(palette.grays[9], |s| s.mark);
        let page = if palette.dark {
            palette.grays[11]
        } else {
            palette.page
        };
        let ink = if palette.dark {
            palette.grays[2]
        } else {
            palette.ink
        };
        // A small picture of the theme: its sidebar, a page with a heading and a
        // row, and its accent.
        let preview = div()
            .h_flex()
            .h(px(56.))
            .w_full()
            .rounded(books::radius())
            .overflow_hidden()
            .border_1()
            .border_color(books::gray(200))
            .child(
                div()
                    .w(px(28.))
                    .h_full()
                    .bg(books::hex(sidebar))
                    .border_l_4()
                    .border_color(books::hex(accent)),
            )
            .child(
                div()
                    .flex_1()
                    .h_full()
                    .v_flex()
                    .gap_1()
                    .p_2()
                    .bg(books::hex(page))
                    .child(div().h(px(6.)).w(px(48.)).bg(books::hex(ink)))
                    .child(div().h(px(4.)).w(px(72.)).bg(books::hex(palette.grays[4])))
                    .child(div().h(px(4.)).w(px(56.)).bg(books::hex(palette.grays[4]))),
            );
        div()
            .id(id.key())
            .v_flex()
            .w(px(130.))
            .gap_1()
            .p_2()
            .cursor_pointer()
            .rounded(books::radius_lg())
            .border_2()
            .border_color(if picked {
                books::black()
            } else {
                books::gray(200)
            })
            .hover(|d| d.bg(books::gray(50)))
            .child(preview)
            .child(
                div()
                    .text_13()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(books::gray(900))
                    .child(t(id.label())),
            )
            .child(
                div()
                    .text_11()
                    .text_color(books::gray(600))
                    .child(t(id.description())),
            )
            .on_click(move |_, _, cx| {
                choose(id, cx);
            })
    });
    div().flex().flex_row().flex_wrap().gap_2().children(cards)
}

#[cfg(test)]
mod tests {
    use super::ThemeId;

    #[test]
    fn every_theme_is_kept_by_its_own_key() {
        for id in ThemeId::ALL {
            assert_eq!(ThemeId::from_key(id.key()), Some(id));
            assert_eq!(ThemeId::ALL[id.index() as usize], id);
        }
        assert_eq!(ThemeId::from_key("missing"), None);
    }

    #[test]
    fn only_default_follows_dark_mode() {
        assert!(!ThemeId::Default.palette(false).dark);
        assert!(ThemeId::Default.palette(true).dark);
        for id in [ThemeId::Retro, ThemeId::Ledger] {
            assert!(!id.palette(true).dark);
        }
        assert!(ThemeId::Geek.palette(false).dark);
    }
}
