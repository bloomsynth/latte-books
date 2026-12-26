//! GPUI screens and components for Latte Books.
//!
//! The only crate (with `latte-app`) allowed to depend on GPUI and gpui-kit. What a screen
//! shows is worked out in `latte_core::views`, so it can be tested without a window.

mod app;
mod app_import;
mod assistants_page;
mod attach_image;
mod books;
mod coa;
mod dashboard;
mod date_picker;
mod desk;
mod export_wizard;
mod filter_dropdown;
mod form;
mod get_started;
mod i18n;
mod import_sources;
mod import_wizard;
mod link;
mod list_page;
mod placeholder;
mod pos_link;
mod pos_page;
mod pos_parts;
mod print;
mod print_parts;
mod report_page;
mod report_print;
mod search_bar;
mod selector;
mod session;
mod settings;
mod setup_wizard;
mod shortcuts;
mod sidebar_mode;
mod star_ask;
mod telemetry;
mod template_builder;
mod theme;
mod updater;
mod widgets;
mod working_period;

use gpui_kit::*;
use latte_core::Doc;
use latte_core::views::sidebar::Route;

pub use session::{config_dir, recent_files};

/// Where a screen asks the desk to go: a route, or a document not yet saved (a payment
/// made from an invoice, a copy).
#[derive(Clone)]
pub enum Nav {
    Route(Route),
    /// A route in place of the page shown, which Back skips, as PageUp and PageDown
    /// open the entry beside one: Back still returns to where the first was opened from.
    Replace(Route),
    Doc(Doc),
    /// The company opened again, then the route: a saved Customize Form changes the
    /// schemas, which are built when a file is opened.
    Reopen(Route),
    /// Back to the page before, as the header's Back.
    Back,
}

/// A screen's request to go somewhere.
pub struct Navigate(pub Nav);

/// Opens the main window and runs the app until it is closed.
pub fn run() {
    // Connected assistants follow the app when it is updated or moved.
    if let Some(server) = latte_mcp::assistants::server_path() {
        latte_mcp::assistants::update_entries(&server);
    }
    gpui_kit::application()
        .with_assets(books::Assets)
        .run(|cx: &mut App| {
            i18n::load();
            gpui_kit::init(cx);
            books::init(cx);
            updater::init(cx);
            telemetry::init(cx);
            let bounds = Bounds::centered(None, size(px(1200.), px(800.)), cx);
            let options = WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                titlebar: Some(TitlebarOptions {
                    title: Some("Latte Books".into()),
                    ..Default::default()
                }),
                window_min_size: Some(size(px(900.), px(600.))),
                // Matches the installed `latte-books.desktop`, so Linux shows the app's icon.
                app_id: Some("latte-books".into()),
                ..Default::default()
            };
            gpui_kit::open_window(options, cx, |window, cx| {
                cx.new(|cx| app::LatteApp::new(window, cx))
            })
            // gpui-kit 0.13 opens windows asynchronously; dropping the task would cancel it.
            .detach_and_log_err(cx);
            cx.activate(true);
        });
}
