//! Not in Books: the app's themes. Default is Books' own look, light or dark as
//! SystemSettings' Dark Mode says; the others swap its palette (`crate::books`), font and
//! corners.
//!
//! The theme is the computer's, not the company's: it is kept in Latte's config, so it
//! holds on the file selector and for every company.

use std::sync::atomic::{AtomicU8, Ordering};

use gpui_kit::*;

/// The config key the chosen theme is kept under.
const KEY: &str = "theme";

/// A theme the user can pick in Settings, System.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ThemeId {
    /// Books' own look, which follows Dark Mode.
    Default,
}

impl ThemeId {
    /// Every theme, in the order Settings shows them.
    pub const ALL: [ThemeId; 1] = [ThemeId::Default];

    /// The name kept in the config.
    pub fn key(self) -> &'static str {
        match self {
            ThemeId::Default => "default",
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|id| id.key() == key)
    }

    pub fn label(self) -> &'static str {
        match self {
            ThemeId::Default => "Default",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            ThemeId::Default => "Clean and simple. Follows Dark Mode.",
        }
    }

    /// The theme's palette; `dark` is Dark Mode, which only Default follows.
    pub fn palette(self, dark: bool) -> &'static Palette {
        match self {
            ThemeId::Default if dark => &DEFAULT_DARK,
            ThemeId::Default => &DEFAULT,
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
