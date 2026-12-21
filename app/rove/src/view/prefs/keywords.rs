//! Words people type for a setting that its label and hint don't say, added to
//! what Settings search matches.

use rove_kit::prefs;
use rove_ui::{AttrValue, Document};

/// Words people type for a setting that its label and hint don't say ("dark
/// mode" for Appearance), added to what Settings search matches on the rows
/// the page just built (search results build every page in turn). English:
/// a translated label keeps these.
pub(super) fn tag(doc: &mut Document, prefs: prefs::Prefs) {
	let table = [
		(
			rove_i18n::tr!("prefs.appearance.appearance"),
			"dark mode light mode night color scheme theme",
		),
		(rove_i18n::tr!("prefs.appearance.markdown_colors"), "colorful heading code colors"),
		(rove_i18n::tr!("prefs.files.wrap_code"), "word wrap soft wrap long lines"),
		(rove_i18n::tr!("prefs.files.wrap_prose"), "word wrap soft wrap long lines"),
		(rove_i18n::tr!("prefs.files.line_numbers"), "gutter"),
		(rove_i18n::tr!("prefs.files.markdown_opens_as"), "preview rendered source"),
		(
			rove_i18n::tr!("prefs.files.structured"),
			"outline form json yaml toml plain text source gitignore lockfile",
		),
		(
			rove_i18n::tr!("prefs.files.online"),
			"network internet registry npm crates json schema schemastore offline",
		),
		(
			rove_i18n::tr!("prefs.git.editor"),
			"external editor vscode visual studio code cursor sublime zed vim ide open in",
		),
		(rove_i18n::tr!("prefs.agents.fold_work"), "tool calls work worked expand collapse steps"),
		(rove_i18n::tr!("prefs.agents.fold_thinking"), "thoughts expand reasoning collapse"),
		(rove_i18n::tr!("prefs.agents.thought_lines"), "thought lines thinking lines max lines"),
		(
			rove_i18n::tr!("prefs.agents.hibernate_enabled"),
			"hibernation sleep suspend idle memory ram experimental enable",
		),
		(
			rove_i18n::tr!("prefs.agents.hibernate_hidden"),
			"hibernate hibernation sleep suspend idle memory ram background hidden",
		),
		(
			rove_i18n::tr!("prefs.agents.hibernate_visible"),
			"hibernate hibernation sleep suspend idle memory ram visible",
		),
		(
			rove_i18n::tr!("prefs.agents.hibernate_min_memory"),
			"hibernate hibernation memory ram threshold minimum size",
		),
		(
			rove_i18n::tr!("prefs.agents.wake_on_type"),
			"wake resume hibernate hibernation sleep typing keystroke",
		),
		(
			rove_i18n::tr!("prefs.agents.lazy_restore"),
			"lazy restore startup launch hibernate hibernation sleep memory ram wake",
		),
		(rove_i18n::tr!("prefs.pages.show_hidden_files"), "dotfiles"),
		(rove_i18n::tr!("prefs.pages.auto_save"), "autosave"),
		(
			rove_i18n::tr!("prefs.appearance.balance_splits"),
			"equalize even out auto resize panes blocks",
		),
		(rove_i18n::tr!("core.update_view.update_automatically"), "auto update upgrade"),
	];
	let table = table.map(|(label, words)| (label.to_lowercase(), words));
	// The page just built: a search builds every page in turn, and the
	// window's document holds every pane's elements besides.
	let page = prefs.target(doc);
	for row in doc.query_all_in(page, ".pf-row").unwrap_or_default() {
		let tagged = {
			let Some(q) = doc.attr(row, "data-q").and_then(AttrValue::text) else {
				continue;
			};
			let Some((_, words)) = table.iter().find(|(label, words)| {
				q.strip_prefix(label.as_str())
					.is_some_and(|rest| rest.is_empty() || rest.starts_with(' '))
					&& !q.contains(words)
			}) else {
				continue;
			};
			format!("{q} {words}")
		};
		doc.set_attr(row, "data-q", tagged);
	}
}
