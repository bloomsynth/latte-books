//! Not in Books: updates from GitHub Releases, with nothing else to host.
//!
//! Each release carries `latest.json`, which names the version and, for each system, the
//! file to update with and its signature (`.github/workflows/release.yml`). The app reads
//! it from `releases/latest/download/latest.json`, which always points at the newest
//! release, when it starts and then once a day, unless Settings → System turns that off.
//!
//! A newer version shows at the foot of the sidebar. Updating downloads the file from the
//! same release, checks its signature against the key built in here, and installs it:
//! Windows runs the new installer, which reopens the app; macOS swaps the app bundle and
//! Linux the AppImage, then the app opens again. A .deb can't update itself, so it gets a
//! link to the release instead.
//!
//! While it updates, the sidebar's foot and Settings → System show the step it is on
//! (connecting, downloading with how much is done, checking the signature, installing,
//! restarting).
//! If a step fails, they say which one and why, and the sidebar offers to try again.
//!
//! A debug build doesn't check, unless `LATTE_UPDATE_ENDPOINT` names a `latest.json` to
//! try it with.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU64, Ordering};
use std::time::Duration;

use cargo_packager_updater::semver::Version;
use cargo_packager_updater::{Config, Update, UpdaterBuilder};
use gpui_kit::*;

use crate::i18n::t;
use crate::widgets::{DialogButton, Kind as DialogKind, Toast, dialog, show_toast};

/// The newest release's `latest.json`.
const ENDPOINT: &str =
    "https://github.com/bloomsynth/latte-books/releases/latest/download/latest.json";

/// The newest release's page, for a .deb to download from.
const RELEASES: &str = "https://github.com/bloomsynth/latte-books/releases/latest";

/// The public half of the key releases are signed with (minisign, base64). The secret half
/// is the release workflow's `CARGO_PACKAGER_SIGN_PRIVATE_KEY`.
const PUBKEY: &str = "dW50cnVzdGVkIGNvbW1lbnQ6IG1pbmlzaWduIHB1YmxpYyBrZXk6IDA5NzRFNDRFNkQxNEQxNDIKUldSQzBSUnRUdVIwQ2V5eHZSdTFNTCthd1lSaXFOdmlkMnRKNTM3WStuUS9UWlNWRDNXaFIrU3oK";

/// The config key for Settings → System's "Check for updates", on unless set to "false".
const ENABLED_KEY: &str = "checkForUpdates";

const DAY: Duration = Duration::from_secs(24 * 60 * 60);

/// Where updating stands.
#[derive(Clone, Default)]
pub enum State {
    #[default]
    Idle,
    Checking,
    UpToDate,
    Available(Arc<Update>),
    Updating(Progress),
    Failed(String),
}

/// A step of updating, in the order they happen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    Downloading,
    /// Checking the download's signature.
    Verifying,
    Installing,
    Restarting,
}

impl Stage {
    fn from_u8(n: u8) -> Self {
        match n {
            0 => Self::Downloading,
            1 => Self::Verifying,
            2 => Self::Installing,
            _ => Self::Restarting,
        }
    }
}

/// How far an update has got.
#[derive(Clone, Debug, PartialEq)]
pub struct Progress {
    pub version: String,
    pub stage: Stage,
    /// Bytes downloaded so far.
    pub received: u64,
    /// The download's size, when the server says it.
    pub total: Option<u64>,
}

impl Progress {
    /// How much of the download is done, from 0 to 1, when its size is known.
    pub fn fraction(&self) -> Option<f32> {
        match self.stage {
            Stage::Downloading => self
                .total
                .filter(|&total| total > 0)
                .map(|total| (self.received as f64 / total as f64).clamp(0.0, 1.0) as f32),
            _ => Some(1.0),
        }
    }

    /// Whether the download has asked for the file but no byte of it has come yet: the
    /// time it takes to reach GitHub, follow its link to the file's server and hear back.
    fn connecting(&self) -> bool {
        self.stage == Stage::Downloading && self.received == 0
    }

    /// One short line for the sidebar: "Downloading update… 42%".
    pub fn short_text(&self) -> String {
        if self.connecting() {
            return t("Connecting to GitHub…");
        }
        match self.stage {
            Stage::Downloading => match self.fraction() {
                Some(f) => format!("{} {}%", t("Downloading update…"), (f * 100.0).floor()),
                None => format!("{} {}", t("Downloading update…"), megabytes(self.received)),
            },
            Stage::Verifying => t("Checking the download…"),
            Stage::Installing => t("Installing the update…"),
            Stage::Restarting => t("Restarting…"),
        }
    }

    /// The full line for Settings: "Downloading Latte Books 0.2.0: 12.3 MB of 40.1 MB (30%)".
    pub fn long_text(&self) -> String {
        let name = format!("{} {}", t("Latte Books"), self.version);
        if self.connecting() {
            return format!("{} {name}…", t("Connecting to GitHub to download"));
        }
        match self.stage {
            Stage::Downloading => {
                let done = match self.total.filter(|&total| total > 0) {
                    Some(total) => format!(
                        "{} {} {} ({}%)",
                        megabytes(self.received),
                        t("of"),
                        megabytes(total),
                        (self.fraction().unwrap_or(0.0) * 100.0).floor()
                    ),
                    None => megabytes(self.received),
                };
                format!("{} {name}: {done}", t("Downloading"))
            }
            Stage::Verifying => {
                format!("{} {name}.", t("Checking the signature of the downloaded"))
            }
            Stage::Installing => format!("{} {name}…", t("Installing")),
            Stage::Restarting => t("Restarting Latte Books…"),
        }
    }
}

/// A size in megabytes with one decimal: "12.3 MB".
fn megabytes(bytes: u64) -> String {
    format!("{:.1} MB", bytes as f64 / 1_000_000.0)
}

/// Updating's progress, written by the download as it goes and read by the window.
#[derive(Default)]
struct Shared {
    stage: AtomicU8,
    received: AtomicU64,
    /// 0 while the size isn't known.
    total: AtomicU64,
    done: AtomicBool,
}

impl Shared {
    fn set_stage(&self, stage: Stage) {
        self.stage.store(stage as u8, Ordering::Relaxed);
    }

    fn progress(&self, version: &str) -> Progress {
        let total = self.total.load(Ordering::Relaxed);
        Progress {
            version: version.to_owned(),
            stage: Stage::from_u8(self.stage.load(Ordering::Relaxed)),
            received: self.received.load(Ordering::Relaxed),
            total: (total > 0).then_some(total),
        }
    }
}

#[derive(Default)]
struct Updates {
    state: State,
    /// The update dialog is open.
    dialog: bool,
    /// Why the last try at updating failed, until the next try.
    error: Option<String>,
}

impl Global for Updates {}

/// The `latest.json` to check: GitHub's in a release build, or `LATTE_UPDATE_ENDPOINT`.
fn endpoint() -> Option<String> {
    match std::env::var("LATTE_UPDATE_ENDPOINT") {
        Ok(endpoint) if !endpoint.is_empty() => Some(endpoint),
        _ => (!cfg!(debug_assertions)).then(|| ENDPOINT.to_owned()),
    }
}

/// Whether an update can install itself: on Windows and macOS, and on Linux from the
/// AppImage. A .deb is its package manager's to update.
pub fn can_install() -> bool {
    cfg!(any(windows, target_os = "macos")) || std::env::var_os("APPIMAGE").is_some()
}

/// Settings → System's "Check for updates".
pub fn enabled() -> bool {
    latte_core::config::config_value(ENABLED_KEY).as_deref() != Some("false")
}

pub fn set_enabled(on: bool, cx: &mut App) {
    latte_core::config::set_config_value(ENABLED_KEY, if on { "true" } else { "false" });
    if on && matches!(state(cx), State::Idle) {
        check_now(cx);
    }
    cx.refresh_windows();
}

pub fn state(cx: &App) -> State {
    cx.try_global::<Updates>()
        .map(|u| u.state.clone())
        .unwrap_or_default()
}

fn set_state(state: State, cx: &mut App) {
    cx.default_global::<Updates>().state = state;
    cx.refresh_windows();
}

/// Checks when the app starts and then once a day, while "Check for updates" is on.
pub fn init(cx: &mut App) {
    cx.set_global(Updates::default());
    if endpoint().is_none() {
        return;
    }
    cx.spawn(async move |cx| {
        loop {
            if enabled() {
                check(cx).await;
            }
            cx.background_executor().timer(DAY).await;
        }
    })
    .detach();
}

/// Settings → System's Check Now.
pub fn check_now(cx: &mut App) {
    if endpoint().is_none() {
        set_state(
            State::Failed(t(
                "This copy of Latte Books was built from source, so it doesn't update itself.",
            )),
            cx,
        );
        return;
    }
    cx.spawn(async move |cx| check(cx).await).detach();
}

async fn check(cx: &mut AsyncApp) {
    let Some(endpoint) = endpoint() else {
        return;
    };
    if matches!(
        cx.update(|cx| state(cx)),
        State::Checking | State::Updating(_)
    ) {
        return;
    }
    cx.update(|cx| set_state(State::Checking, cx));
    let result = cx
        .background_executor()
        .spawn(async move { find_update(&endpoint) })
        .await;
    cx.update(|cx| {
        set_state(
            match result {
                Ok(Some(update)) => State::Available(Arc::new(update)),
                Ok(None) => State::UpToDate,
                Err(e) => State::Failed(format!("{}: {e}", t("Couldn't check for updates"))),
            },
            cx,
        )
    });
}

/// A newer version than this one, if `latest.json` names one. A release without
/// `latest.json`, such as one made before the updater, has none.
fn find_update(endpoint: &str) -> Result<Option<Update>, String> {
    let current: Version = latte_core::VERSION.parse().map_err(|e| format!("{e}"))?;
    let config = Config {
        endpoints: vec![endpoint.parse().map_err(|e| format!("{e}"))?],
        pubkey: PUBKEY.to_owned(),
        windows: None,
    };
    let updater = UpdaterBuilder::new(current, config)
        .timeout(Duration::from_secs(60))
        .build()
        .map_err(|e| e.to_string())?;
    match updater.check() {
        Ok(update) => Ok(update),
        Err(cargo_packager_updater::Error::ReleaseNotFound) => Ok(None),
        Err(e) => Err(e.to_string()),
    }
}

/// Opens the dialog that offers the update.
pub fn open_dialog(cx: &mut App) {
    cx.default_global::<Updates>().dialog = true;
    cx.refresh_windows();
}

fn close_dialog(cx: &mut App) {
    cx.default_global::<Updates>().dialog = false;
    cx.refresh_windows();
}

/// Downloads the update, checks its signature and installs it, then opens the app again.
/// The sidebar and Settings show each step and how much is downloaded as it goes.
fn install(update: Arc<Update>, window: &mut Window, cx: &mut App) {
    close_dialog(cx);
    cx.default_global::<Updates>().error = None;
    let version = update.version.clone();
    let shared = Arc::new(Shared::default());
    set_state(State::Updating(shared.progress(&version)), cx);
    window
        .spawn(cx, async move |cx| {
            let task = cx.background_executor().spawn({
                let update = update.clone();
                let shared = shared.clone();
                async move {
                    let result = download_and_install(&update, &shared);
                    shared.done.store(true, Ordering::Release);
                    result
                }
            });
            // Shows how far along it is until it's done.
            while !shared.done.load(Ordering::Acquire) {
                cx.background_executor()
                    .timer(Duration::from_millis(150))
                    .await;
                let progress = shared.progress(&version);
                cx.update(|_, cx| {
                    if matches!(state(cx), State::Updating(ref p) if *p != progress) {
                        set_state(State::Updating(progress), cx);
                    }
                })
                .ok();
            }
            let result = task.await;
            cx.update(|window, cx| match result {
                Ok(()) => {
                    set_state(
                        State::Updating(Progress {
                            stage: Stage::Restarting,
                            ..shared.progress(&version)
                        }),
                        cx,
                    );
                    if let Some(appimage) = std::env::var_os("APPIMAGE") {
                        cx.set_restart_path(appimage.into());
                    }
                    cx.restart();
                }
                Err(e) => {
                    cx.default_global::<Updates>().error = Some(e.clone());
                    set_state(State::Available(update), cx);
                    show_toast(Toast::new(e, DialogKind::Error), window, cx);
                }
            })
            .ok();
        })
        .detach();
}

/// Downloads the update, checks its signature and installs it, noting each step in
/// `shared`. A failure says which step it was in plain words, then what went wrong.
fn download_and_install(update: &Update, shared: &Shared) -> Result<(), String> {
    let bytes = update
        .download_extended(
            |chunk, total| {
                shared.received.fetch_add(chunk as u64, Ordering::Relaxed);
                if let Some(total) = total {
                    shared.total.store(total, Ordering::Relaxed);
                }
            },
            || shared.set_stage(Stage::Verifying),
        )
        .map_err(|e| {
            let stage = Stage::from_u8(shared.stage.load(Ordering::Relaxed));
            failure(stage, &e)
        })?;
    shared.set_stage(Stage::Installing);
    // On Windows this starts the new installer and ends the app; the installer opens it
    // again.
    update
        .install(bytes)
        .map_err(|e| failure(Stage::Installing, &e))
}

/// What to tell someone when updating fails at `stage`.
fn failure(stage: Stage, e: &cargo_packager_updater::Error) -> String {
    use cargo_packager_updater::Error;
    let what = match (stage, e) {
        (_, Error::Minisign(_) | Error::Base64(_) | Error::SignatureUtf8(_)) => t(
            "The downloaded update didn't match its signature, so it wasn't installed. Nothing has changed. Try again later",
        ),
        (Stage::Downloading, _) => {
            t("Couldn't download the update. Check your internet connection and try again")
        }
        (Stage::Verifying, _) => t("Couldn't check the downloaded update"),
        (Stage::Installing | Stage::Restarting, _) => t("Couldn't install the update"),
    };
    format!("{what} ({e})")
}

/// Why the last try at updating failed, if it did.
pub fn last_error(cx: &App) -> Option<String> {
    cx.try_global::<Updates>().and_then(|u| u.error.clone())
}

/// The update dialog, drawn by the window's root while it is open.
pub fn dialog_element(window: &Window, cx: &App) -> Option<AnyElement> {
    if !cx.try_global::<Updates>().is_some_and(|u| u.dialog) {
        return None;
    }
    let State::Available(update) = state(cx) else {
        return None;
    };
    let title = format!("{} {}", t("Latte Books"), update.version);
    let mut detail = format!("{} {}.", t("Version"), update.version);
    if let Some(error) = last_error(cx) {
        detail = format!("{}: {error}\n\n{detail}", t("The last try failed"));
    }
    detail = match update
        .body
        .as_deref()
        .map(str::trim)
        .filter(|b| !b.is_empty())
    {
        Some(notes) => {
            // The notes are the changelog's markdown; the dialog shows plain text.
            let notes: String = notes
                .replace("**", "")
                .replace('`', "")
                .chars()
                .take(600)
                .collect();
            format!("{detail}\n\n{notes}")
        }
        None => detail,
    };
    let later = DialogButton::new(t("Later"), false, |_, _, cx| close_dialog(cx)).escape();
    let buttons = if can_install() {
        detail.push_str("\n\n");
        detail.push_str(&t(
            "Latte Books will close, update and open again. Save what you're working on first.",
        ));
        let update = update.clone();
        vec![
            later,
            DialogButton::new(t("Update and Restart"), true, move |_, window, cx| {
                install(update.clone(), window, cx)
            }),
        ]
    } else {
        detail.push_str("\n\n");
        detail.push_str(&t("Download it from the release page and install it."));
        vec![
            later,
            DialogButton::new(t("Download"), true, |_, _, cx| {
                close_dialog(cx);
                cx.open_url(RELEASES);
            }),
        ]
    };
    Some(
        dialog(
            format!("{title} {}", t("is available")),
            Some(detail.into()),
            DialogKind::Info,
            buttons,
            window,
        )
        .into_any_element(),
    )
}

/// What the sidebar's foot shows under the version.
pub enum Notice {
    /// An update to install, or to try again after a failure; clicking opens the dialog.
    Available { text: String, failed: bool },
    /// An update under way, with how much of it is done when that's known.
    Updating { text: String, fraction: Option<f32> },
}

impl Notice {
    /// What it says, as "Update to v1.2.3" or "Downloading update… 42%".
    pub fn text(self) -> String {
        match self {
            Notice::Available { text, .. } | Notice::Updating { text, .. } => text,
        }
    }
}

/// What the sidebar's foot shows under the version: an update to install, or one under way.
pub fn sidebar_notice(cx: &App) -> Option<Notice> {
    match state(cx) {
        State::Available(update) => Some(match last_error(cx) {
            Some(_) => Notice::Available {
                text: t("Update failed. Try again"),
                failed: true,
            },
            None => Notice::Available {
                text: format!("{} v{}", t("Update to"), update.version),
                failed: false,
            },
        }),
        State::Updating(progress) => Some(Notice::Updating {
            text: progress.short_text(),
            fraction: progress.fraction(),
        }),
        _ => None,
    }
}

/// How much of the update is done, from 0 to 1, for Settings' bar; `None` when no update
/// is under way or its size isn't known yet.
pub fn fraction(cx: &App) -> Option<f32> {
    match state(cx) {
        State::Updating(progress) => progress.fraction(),
        _ => None,
    }
}

/// Where updating stands, for Settings → System.
pub fn status_text(cx: &App) -> Option<String> {
    match state(cx) {
        State::Idle => None,
        State::Checking => Some(t("Checking for updates…")),
        State::UpToDate => Some(format!(
            "{} {} {}",
            t("Latte Books"),
            latte_core::VERSION,
            t("is the latest version.")
        )),
        State::Available(update) => Some(match last_error(cx) {
            Some(error) => format!("{}: {error}", t("Updating failed")),
            None => format!(
                "{} {} {}",
                t("Latte Books"),
                update.version,
                t("is available.")
            ),
        }),
        State::Updating(progress) => Some(progress.long_text()),
        State::Failed(e) => Some(e),
    }
}

#[cfg(test)]
mod tests {
    use super::{Progress, Stage, failure};

    fn progress(stage: Stage, received: u64, total: Option<u64>) -> Progress {
        Progress {
            version: "0.2.0".to_owned(),
            stage,
            received,
            total,
        }
    }

    #[test]
    fn download_shows_percent_and_megabytes() {
        let p = progress(Stage::Downloading, 12_345_678, Some(40_100_000));
        assert_eq!(p.short_text(), "Downloading update… 30%");
        assert_eq!(
            p.long_text(),
            "Downloading Latte Books 0.2.0: 12.3 MB of 40.1 MB (30%)"
        );
    }

    #[test]
    fn before_the_first_byte_it_says_it_is_connecting() {
        let p = progress(Stage::Downloading, 0, None);
        assert_eq!(p.short_text(), "Connecting to GitHub…");
        assert_eq!(
            p.long_text(),
            "Connecting to GitHub to download Latte Books 0.2.0…"
        );
    }

    #[test]
    fn download_of_unknown_size_shows_megabytes_only() {
        let p = progress(Stage::Downloading, 2_500_000, None);
        assert_eq!(p.fraction(), None);
        assert_eq!(p.short_text(), "Downloading update… 2.5 MB");
        assert_eq!(p.long_text(), "Downloading Latte Books 0.2.0: 2.5 MB");
    }

    #[test]
    fn fraction_stays_between_zero_and_one() {
        assert_eq!(progress(Stage::Downloading, 0, Some(0)).fraction(), None);
        assert_eq!(
            progress(Stage::Downloading, 50, Some(40)).fraction(),
            Some(1.0)
        );
        assert_eq!(progress(Stage::Installing, 0, None).fraction(), Some(1.0));
    }

    #[test]
    fn each_stage_says_what_it_is_doing() {
        assert_eq!(
            progress(Stage::Verifying, 0, None).short_text(),
            "Checking the download…"
        );
        assert_eq!(
            progress(Stage::Installing, 0, None).long_text(),
            "Installing Latte Books 0.2.0…"
        );
        assert_eq!(
            progress(Stage::Restarting, 0, None).short_text(),
            "Restarting…"
        );
    }

    #[test]
    fn a_bad_signature_is_told_apart_from_a_network_failure() {
        let bad = cargo_packager_updater::Error::SignatureUtf8("x".into());
        assert!(failure(Stage::Verifying, &bad).starts_with("The downloaded update didn't match"));
        let net = cargo_packager_updater::Error::Network("timed out".into());
        assert!(failure(Stage::Downloading, &net).starts_with("Couldn't download the update."));
        assert!(failure(Stage::Installing, &net).starts_with("Couldn't install the update ("));
    }
}
