//! Rove as a [`rove_window::App`] on every target.
//!
//! The `#[app]` of [`boot`]: natively the window, headless runs and the command
//! line ([`super::world`]), in a browser tab the web client (`crate::web`),
//! with the same identity and extensions (but the web views and devtools, which
//! a page has none of).

use super::Rove;

/// Device opening races app boot. Register the shader kinds here too, before
/// the device-opening thread compiles them (`Gpu::warm`), including effects
/// normally registered only when first shown.
#[cfg(windows)]
pub(crate) fn register_shaders() {
	rove_effects::gpu::register();
	super::monochrome::kinds();
	super::retro::kinds();
	super::drain::kind();
	super::power_off::filter();
	super::colors::shader();
	rove_clawdi::render::outline::filter();
	rove_model::register_pipelines();
}

/// Rove's native boot ([`super::world::boot`]); a browser tab boots through
/// `crate::web::boot` instead.
///
/// # Errors
/// As [`super::world::boot`].
#[rove_window::app(
	name = "rove",
	id = "com.graycodeai.rove",
	display_name = "Rove",
	icon = "assets/icon/rove",
	world = super::world::World,
	window = super::window::options,
	help = super::world::HELP,
	argv = super::world::exec_argv,
	value_flags = ["--dir"],
	default_shots = ["single", "split", "palette", "find", "tabs"],
	appearances = [false, true],
	goldens = "goldens",
	state = Rove::state,
	gpu_options = crate::gpu::options,
	extensions = [
		rove_kit::chrome::Chrome,
		#[cfg(any(target_os = "macos", target_os = "linux", windows))]
		super::clawdi::Commands,
		#[cfg(native)]
		rove_webview::WebViews,
		#[cfg(all(feature = "devtools", native))]
		rove_devtools::Devtools::new().shortcut(false),
		rove_window::system::Integration,
		rove_spelling::Spelling,
		rove_secrets::Accounts,
	],
	plugins = [
		rove_effects::Effects,
		super::monochrome::Monochrome,
		super::retro::Retro,
		super::drain::Drain,
		rove_markdown_view::Markdown,
		rove_model::Models,
		rove_ui_loaders::Files,
	],
	trace = crate::trace,
	control_sources = [crate::daemon::ctl::PANE],
	bundle = super::world::BUNDLE,
	web_views = super::world::WEB_VIEWS,
	web_boot = crate::web::boot
)]
pub fn boot(args: &[String], mode: rove_window::Mode) -> Result<Rove, String> {
	super::world::boot(args, mode)
}
