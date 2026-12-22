//! What Rove remembers on its own rather than what the user chose: pane
//! and column widths, the parked pile's place, last-used folders and view
//! toggles. It lives in `state.json` in the platform's
//! state directory ([`crate::daemon::state_dir`]: `$XDG_STATE_HOME/rove`,
//! `~/Library/Application Support/Rove`, `%LOCALAPPDATA%\Rove`) under the
//! same keys `settings.json` used, so `settings.json` changes only when a
//! preference does and can live in a dotfiles repository.
//!
//! Loading moves these keys out of an older `settings.json` (state first,
//! so an interrupted move loses nothing), and only the keys listed here are
//! read back from `state.json`: it can't override a preference.

use std::{
	borrow::Cow,
	fs, io,
	path::{Path, PathBuf},
};

use serde_json::{Map, Value};

use super::{FILE, Settings};

type Object = Map<String, Value>;

/// The state file's name.
const STATE: &str = "state.json";

/// Top-level settings that are state.
const ROOT: &[&str] =
	&["tabs_width", "widgets_hidden", "prefs_width", "park_pile", "park_pile_size"];

/// Fields of settings sections that are state.
const SECTIONS: &[(&str, &[&str])] = &[
	("file_tree", &["open", "width", "sort", "descending"]),
	("git", &[
		"sidebar_folded",
		"ref_column_width",
		"graph_column_width",
		"message_column_width",
		"inspector_width",
		"diff_wrap",
		"phone_diff_wrap",
		"phone_diff_split",
		"diff_image_split",
		"diff_whitespace",
	]),
	("sqlite", &[
		"last_dir",
		"recent",
		"editor_split",
		"results_split",
		"plot_line_type",
		"plot_point_shape",
		"dialogs",
	]),
];

/// `state.json` for the settings in `dir`: in the state directory for the
/// user's own settings, beside them for any other folder (tests, a
/// `$ROVE_CONFIG_DIR` profile, where [`crate::daemon::state_dir`] is that
/// folder too).
fn path(dir: &Path) -> PathBuf {
	let state = (super::config_dir().as_deref() == Some(dir))
		.then(crate::daemon::state_dir)
		.flatten();
	state.as_deref().unwrap_or(dir).join(STATE)
}

/// Takes the state's entries out of `values`, dropping sections the move
/// empties; key order of what stays is kept.
fn take(values: &mut Object) -> Object {
	fn fields(values: &mut Object, names: &[&str]) -> Object {
		names
			.iter()
			.filter_map(|&k| values.shift_remove_entry(k))
			.collect()
	}
	let mut state = fields(values, ROOT);
	for &(section, names) in SECTIONS {
		let Some(Value::Object(group)) = values.get_mut(section) else {
			continue;
		};
		let local = fields(group, names);
		if local.is_empty() {
			continue;
		}
		if group.is_empty() {
			values.shift_remove(section);
		}
		state.insert(section.to_owned(), Value::Object(local));
	}
	state
}

/// Puts `state`'s entries into `values`, field by field into sections.
fn overlay(values: &mut Object, state: Object) {
	for (key, value) in state {
		let section = SECTIONS.iter().any(|&(s, _)| s == key);
		match (values.get_mut(&key), value) {
			(Some(Value::Object(group)), Value::Object(fields)) if section => group.extend(fields),
			(_, value) => {
				values.insert(key, value);
			},
		}
	}
}

/// The JSON object in `path`: empty when there is none.
///
/// # Errors
/// When the file cannot be read, or doesn't parse
/// ([`io::ErrorKind::InvalidData`], saying where).
fn read(path: &Path) -> io::Result<Object> {
	let bytes = match fs::read(path) {
		Ok(bytes) => bytes,
		Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Object::new()),
		Err(e) => return Err(e),
	};
	if bytes.trim_ascii().is_empty() {
		return Ok(Object::new());
	}
	serde_json::from_slice(&bytes).map_err(|error| {
		io::Error::new(io::ErrorKind::InvalidData, format!("{}: {error}", path.display()))
	})
}

/// [`read`] for `state.json`, which only Rove writes: one that doesn't parse
/// is empty, and the next save writes a good one.
fn read_state(path: &Path) -> io::Result<Object> {
	read(path).or_else(|error| {
		if error.kind() != io::ErrorKind::InvalidData {
			return Err(error);
		}
		tracing::warn!(%error, "cannot parse; rewriting it");
		Ok(Object::new())
	})
}

/// Writes `values` to `path` atomically, through a symlink to the file it
/// names (a dotfiles manager's link stays a link).
fn replace(path: &Path, values: &Object) -> io::Result<()> {
	let bytes = serde_json::to_vec_pretty(values).map_err(io::Error::other)?;
	if let Some(dir) = path.parent() {
		fs::create_dir_all(dir)?;
	}
	crate::files::disk::save(path, [Cow::Owned(bytes)])?;
	Ok(())
}

/// Adds the saved state to `values` (the settings in `dir`), first moving
/// the state an older Rove kept in `settings.json` to `state.json`.
pub(super) fn restore(dir: &Path, values: &mut Object) -> io::Result<()> {
	let state_path = path(dir);
	let mut state = read_state(&state_path)?;
	let legacy = take(values);
	let moved = if legacy.is_empty() {
		Ok(())
	} else {
		// What settings.json holds was written last (an older Rove since).
		overlay(&mut state, legacy);
		replace(&state_path, &state).and_then(|()| replace(&dir.join(FILE), values))
	};
	overlay(values, take(&mut state));
	moved
}

/// Saves `changes` ([`Settings::changes`]) for `dir`: the state to
/// `state.json`, the rest to `settings.json` with what that file held that
/// the settings did not read ([`super::keep_unread`]) and what others changed
/// in it since the settings were `base` ([`super::keep_theirs`]; a file that
/// is gone is written whole). A file whose content would not change is not
/// written, so moving a pane neither rewrites nor reformats a hand-edited
/// `settings.json`.
///
/// # Errors
/// When a file cannot be read or written, or `settings.json` doesn't parse:
/// a slip in a hand edit loaded as the defaults, and writing those would
/// lose everything else it holds.
pub(super) fn save(dir: &Path, base: Option<&Object>, mut changes: Object) -> io::Result<()> {
	let local = take(&mut changes);
	let state_path = path(dir);
	let mut state = read_state(&state_path)?;
	if take(&mut state) != local {
		overlay(&mut state, local);
		replace(&state_path, &state)?;
	}
	let config = dir.join(FILE);
	let mut old = read(&config)?;
	let previous = old.clone();
	take(&mut old);
	if let Some(base) = base
		&& config.exists()
	{
		super::keep_theirs(&mut changes, base, &old, "");
	}
	super::keep_unread(&mut changes, old, &[], &Settings::default());
	if previous != changes {
		replace(&config, &changes)?;
	}
	Ok(())
}
