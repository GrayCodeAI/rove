//! Clawdi: a desktop pet that keeps track of your coding agents.
//!
//! A port of the Swift/AppKit Clawdi to Rove's native runtime, hosted by
//! Rove: the palette turns it on, and Rove opens [`pet::Pet`] in a window of
//! its own ([`pet::options`]) over the data in [`open_data`]. The pet lives
//! in a borderless, click-through window over every Space, reacts to the
//! user's input, and reports on the omp sessions in Rove's panes, whose
//! news Rove sends it ([`agents`], [`pet::Pet::feed`]).
//!
//! [`boot`] (`#[rove_window::app]`) runs the pet headless for its goldens
//! and tests (`cargo run -p rove-clawdi --example goldens -- shot`); it
//! opens no window.

use std::path::Path;

use rove_harness::Companion;
use rove_window::{Json, Mode, Shared, TraceConfig};

pub mod agents;
pub mod assets;
pub mod features;
#[allow(dead_code, reason = "the catalog macro also generates explicit-locale helpers")]
mod i18n;
pub mod motion;
pub mod pattern;
pub mod pet;
pub mod render;
pub mod shared;
pub mod state;
pub mod windows;

use crate::{
	features::store::{AppPaths, StoreError},
	pet::{Pet, World},
	shared::Data,
	windows::editor::PatternEditor,
};

/// The pet's settings, coat and presets kept in `dir` (Rove passes
/// `clawdi/` in its configuration directory), for a pet in a window.
///
/// # Errors
/// `dir` cannot be created.
pub fn open_data(dir: &Path) -> Result<Shared<Data>, StoreError> {
	Ok(Shared::new(Data::load(AppPaths::at(dir.to_path_buf())?)))
}

/// Boots the pet headless (`shot`, `serve`) over in-memory defaults with no
/// real sounds; Rove opens the windowed pet.
///
/// # Errors
/// A window: the pet opens in Rove only.
#[rove_window::app(
	name = "clawdi",
	id = "com.graycodeai.clawdi",
	display_name = "Clawdi",
	world = World,
	window = pet::options,
	goldens = "goldens",
	trace = trace,
	companions = companions,
	extensions = [
		rove_kit::chrome::Chrome,
		#[cfg(feature = "devtools")]
		rove_devtools::Devtools,
		rove_window::system::Integration,
		rove_spelling::Spelling
	],
	state = state
)]
pub fn boot(_args: &[String], mode: Mode) -> Result<Pet, String> {
	if mode == Mode::Window {
		return Err(rove_i18n::tr!("pet.standalone_error").into_owned());
	}
	Ok(Pet::new(Shared::new(Data::ephemeral()), mode))
}

fn trace(config: TraceConfig<'_>) -> TraceConfig<'_> {
	config.with_targets(&["rove_clawdi"])
}

/// The pattern editor (`target editor`) of headless sessions, over the pet's
/// shared state.
fn companions(pet: &Pet) -> Vec<Companion> {
	vec![Companion {
		name:    "editor",
		doc:     Box::new(pet.pattern_editor()),
		options: PatternEditor::options(),
	}]
}

/// The pet's state for `ctl state`.
fn state(pet: &Pet) -> Json {
	pet.state_json()
}
