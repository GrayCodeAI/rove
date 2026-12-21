//! `rove-tray`: the session daemon's menu bar icon as an app of its own,
//! the executable of a macOS bundle's helper app
//! `Rove.app/Contents/Helpers/Rove Tray.app` (`rove bundle --helper`).
//!
//! It is `rove tray` ([`rove::tray`]) and nothing else of Rove: it
//! talks to the daemon over its socket and starts Rove.app for windows and
//! daemons. The tray uses `AppKit`, and macOS takes an `AppKit` process for
//! the app whose bundle holds its executable: run from Rove.app it would
//! check in as Rove, and opening Rove would activate it instead of opening
//! a window. Elsewhere (Windows, Linux, a development build) the daemon
//! runs `rove tray`.
#![cfg_attr(windows, windows_subsystem = "windows")]

use std::process::ExitCode;

#[cfg(any(target_os = "macos", target_os = "linux", windows))]
fn main() -> ExitCode {
	use rove_window::App as _;
	rove_platform::set_app_identity(rove::view::Rove::identity());
	rove_trace::init(rove::trace(rove_trace::Config::new("Rove", rove::tray::LOG)));
	rove::i18n::init_locale(&rove::settings::Settings::saved_language());
	let outcome = rove::tray::main();
	rove_trace::flush();
	outcome
}

/// Phones show no tray icon.
#[cfg(not(any(target_os = "macos", target_os = "linux", windows)))]
fn main() -> ExitCode {
	ExitCode::FAILURE
}
