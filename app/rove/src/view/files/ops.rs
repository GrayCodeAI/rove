//! File operations from the tree.
//!
//! The inline rename field and the phantom new entry, trash, copy / cut /
//! paste, undo, the path and terminal helpers and Quick Look, plus the toasts
//! the engines' outcomes become.
//!
//! The rename field is one `input.ft-rename` floating over the row's label
//! inside `.ft-main` (never in the row pool, so recycling can't destroy
//! it), with `div.ft-rename-msg` under it for validation; a new entry is the
//! same field at the row where the item will sort, with `.phantom`.

use std::path::{Path, PathBuf};

use rove_files::ops::{Op, validate_name};
use rove_kit::{InlineEdit, InlineEditAction, InlineSelection, TREE_ROW, ToastLevel};
use rove_ui::{EventKind, NodeId, Tag, css::Property as P};
use rove_window::{
	ClipboardData,
	system::{DialogResult, MessageBox, MessageKind},
};

use super::{Rove, file, input};
use crate::{
	filetree,
	session::{file::FileRef, hosts},
	view::{
		phone_sheet,
		touch::{self, Haptic},
	},
};

/// The files view's operation state ([`super::TreeView::ops`]).
#[derive(Default)]
pub struct OpsState {
	/// The rename field showing.
	field:             Option<Field>,
	/// The body's scroll listener that keeps the field over its row.
	attached:          bool,
	/// Paths copied from the tree (⌘C), pasted by ⌘V.
	copied:            Option<(hosts::HostId, Vec<PathBuf>)>,
	/// A remote trash in flight: its host and items (a "no trash" failure
	/// offers a permanent delete).
	trashing:          Option<(hosts::HostId, Vec<PathBuf>)>,
	/// ⌘V waits for the pasteboard: the window's next sync reads it and
	/// calls [`paste_clipboard`].
	pub paste_pending: bool,
}

impl OpsState {
	/// Whether the inline rename or new-entry field is currently open.
	pub(super) const fn is_renaming(&self) -> bool {
		self.field.is_some()
	}
}

/// The inline name field.
struct Field {
	/// `input.ft-rename`.
	input: NodeId,
	/// `div.ft-rename-msg`.
	msg:   NodeId,
	/// The row it floats over (a phantom: the row it pushes down).
	row:   usize,
	/// What committing does.
	edit:  Edit,
}

/// What the field edits.
enum Edit {
	/// Renames this entry.
	Rename {
		/// The entry.
		from: PathBuf,
	},
	/// Creates an entry in folder `parent`.
	New {
		/// The folder.
		parent: PathBuf,
		/// A folder rather than a file.
		dir:    bool,
	},
}

/// A question asked by a message box, about items on a host: Files may show
/// another one by the answer.
enum Ask {
	/// Trash these although some are dirty in an editor block.
	TrashDirty(hosts::HostId, Vec<PathBuf>),
	/// Delete these permanently (the host has no trash).
	Delete(hosts::HostId, Vec<PathBuf>),
}

/// Shows an operation's toast: errors in `--bad`, successes offering
/// **Undo ⌘Z** for 6 s when `undo`. On the phone, an outcome's haptic goes
/// with it and Undo is the phone's toast, in thumb reach.
pub fn toast(app: &mut Rove, text: &str, sub: &str, error: bool, undo: bool) {
	if let Some((host, items)) = app.tree.ops.trashing.take()
		&& error
		&& sub.to_lowercase().contains("trash")
	{
		// The host has no trash: offer the permanent delete instead.
		confirm_delete(app, host, items);
		return;
	}
	if super::super::phone::on(app) {
		let feel = if error {
			Haptic::Error
		} else {
			Haptic::Success
		};
		touch::haptic(app, feel);
		if undo && !error {
			phone_sheet::undo_toast(app, text, |app| self::undo(app, false));
			return;
		}
	}
	if error {
		rove_kit::toast_level(&mut app.ui, ToastLevel::Error, text, sub);
	} else if undo {
		rove_kit::toast_action(
			&mut app.ui,
			ToastLevel::Success,
			text,
			sub,
			&rove_i18n::tr!("files_carly.files_ops.undo"),
			"⌘Z",
			|doc| {
				crate::view::defer(doc, |app| {
					self::undo(app, false);
				});
			},
		);
	} else {
		rove_kit::toast_level(&mut app.ui, ToastLevel::Success, text, sub);
	}
}

/// Undoes (or redoes) the last tree operation; beeps when there is none.
pub fn undo(app: &mut Rove, redo: bool) {
	if filetree::undo(&mut app.session, redo) {
		super::sync(app);
	} else {
		app.system.beep();
	}
}

/// The selected folder, else the selected file's folder, else the root:
/// the folder's row (none for the root) and path.
fn target_dir(app: &Rove) -> Option<(Option<usize>, PathBuf)> {
	let root = app.session.files.root()?;
	let Some(i) = input::cursor(app) else {
		return Some((None, root.key.path.clone()));
	};
	let (_, path, dir) = super::row_path(app, i)?;
	if dir {
		return Some((Some(i), path));
	}
	let (_, flat, _) = root.shown();
	let depth = flat.get(i)?.depth;
	let parent = (0..i)
		.rev()
		.find(|&k| flat.get(k).is_some_and(|r| r.depth < depth));
	let path = path
		.parent()
		.map_or_else(|| root.key.path.clone(), Path::to_path_buf);
	Some((parent, path))
}

/// ⌘N / ⇧⌘N: a phantom entry named `untitled` / `untitled folder` in
/// rename mode where it will sort.
pub fn new_entry(app: &mut Rove, dir: bool) {
	commit_open(app);
	let Some((folder, parent)) = target_dir(app) else {
		return;
	};
	if let Some(f) = folder {
		let open = app.session.files.root().is_some_and(|r| {
			let (tree, flat, _) = r.shown();
			flat.get(f).is_some_and(|row| tree.is_open(row.tail))
		});
		if !open {
			input::toggle_row(app, f, false);
		}
	}
	let Some(root) = app.session.files.root() else {
		return;
	};
	let view = filetree::view_of(&app.session.settings.file_tree);
	let (tree, flat, _) = root.shown();
	let (dir_node, start, end, depth) = match folder.and_then(|f| flat.get(f).map(|r| (f, r))) {
		Some((f, row)) => (row.tail, f + 1, flat.subtree_end(f), row.depth + 1),
		None => (tree.root(), 0, flat.len(), 0),
	};
	let base = if dir { "untitled folder" } else { "untitled" };
	let name = free_name(base, |n| {
		tree.child(dir_node, n.as_bytes(), true).is_some()
			|| tree.child(dir_node, n.as_bytes(), false).is_some()
	});
	let row = (start..end)
		.find(|&k| {
			flat.get(k).is_some_and(|r| {
				r.depth == depth && view.new_before(tree, dir, name.as_bytes(), r.node)
			})
		})
		.unwrap_or(end);
	let label = if dir {
		rove_i18n::tr!("files_carly.files_ops.new_folder_name")
	} else {
		rove_i18n::tr!("files_carly.files_ops.new_file_name")
	};
	show_field(app, row, depth, &name, &label, dir, Edit::New { parent, dir });
}

/// `base`, else `base 2`, `base 3`… until `taken` says no.
fn free_name(base: &str, taken: impl Fn(&str) -> bool) -> String {
	if !taken(base) {
		return base.to_owned();
	}
	let mut n = 2u32;
	loop {
		let name = format!("{base} {n}");
		if !taken(&name) {
			return name;
		}
		n += 1;
	}
}

/// F2: renames the cursor row.
pub fn rename_cursor(app: &mut Rove) {
	match input::cursor(app) {
		Some(i) => rename_row(app, i),
		None => app.system.beep(),
	}
}

/// Selects the row showing `path` and renames it (a single suffixed paste).
pub fn rename_path(app: &mut Rove, path: &Path) {
	let Some(root) = app.session.files.root() else {
		return;
	};
	let Some(rel) = filetree::under_root(root, root.key.host, path) else {
		return;
	};
	let (tree, flat, _) = root.shown();
	let Some(node) = tree.resolve(&rel) else {
		return;
	};
	let Some(i) = flat.find(tree, node) else {
		return;
	};
	input::select_only(app, i);
	rename_row(app, i);
}

/// Opens the rename field over row `i`.
fn rename_row(app: &mut Rove, i: usize) {
	commit_open(app);
	let Some((_, path, dir)) = super::row_path(app, i) else {
		return;
	};
	let Some(depth) = app
		.session
		.files
		.root()
		.and_then(|r| r.shown().1.get(i))
		.map(|r| r.depth)
	else {
		return;
	};
	let name = path
		.file_name()
		.map_or_default(|n| n.to_string_lossy().into_owned());
	super::scroll_to(app, i, false);
	show_field(
		app,
		i,
		depth,
		&name,
		&rove_i18n::tr!("files_carly.files_ops.rename_name", name = rove_i18n::Arg::display(&name)),
		dir,
		Edit::Rename { from: path },
	);
}

/// Mounts the field over row `row` at indent `depth`.
fn show_field(
	app: &mut Rove,
	row: usize,
	depth: u16,
	name: &str,
	aria: &str,
	dir: bool,
	edit: Edit,
) {
	let body = super::body(app);
	let Some(main) = app.ui.parent(body) else {
		return;
	};
	let phantom = matches!(edit, Edit::New { .. });
	let doc = &mut app.ui;
	let input = doc.mount_component::<InlineEdit>(
		main,
		InlineEdit::default()
			.value(name)
			.label(aria)
			.class("ft-rename")
			.selection(if dir {
				InlineSelection::All
			} else {
				InlineSelection::Stem
			}),
	);
	doc.on_action::<InlineEditAction>(input, |doc, act| {
		match act {
			InlineEditAction::Input(_) => crate::view::defer(doc, |app| {
				check(app);
			}),
			InlineEditAction::Commit(_) | InlineEditAction::Blur(_) => {
				crate::view::defer(doc, commit);
			},
			InlineEditAction::Cancel => crate::view::defer(doc, |app| {
				close(app);
				super::focus_rows(app);
			}),
			InlineEditAction::Move(..) => {},
		}
		true
	});
	doc.toggle_class(input, "phantom", phantom);
	doc.toggle_class(input, "dir", dir);
	doc.style(input).var("--d", u32::from(depth));
	let msg = doc.create(Tag::Div);
	doc.append(main, msg);
	rove_ui::ui!(patch doc, msg =>
		<div class="ft-rename-msg" role="alert" hidden="true"/>
	);
	doc.style(msg).var("--d", u32::from(depth));
	if !app.tree.ops.attached {
		app.tree.ops.attached = true;
		app.ui
			.on(body, EventKind::Scroll, |doc, _| crate::view::defer(doc, place));
	}
	app.tree.ops.field = Some(Field { input, msg, row, edit });
	place(app);
}

/// Keeps the field over its row as the body scrolls (the field's px are the
/// sheet's: the scroll offset goes over the zoom).
fn place(app: &mut Rove) {
	let Some(f) = app.tree.ops.field.as_ref() else {
		return;
	};
	let (input, msg) = (f.input, f.msg);
	let scroll = app.ui.node(super::body(app)).scroll[1] / super::zoom::factor(app);
	let top = f.row as f32 * TREE_ROW - scroll;
	app.ui.style(input).set(P::Top, top);
	app.ui.style(msg).set(P::Top, top + TREE_ROW);
}

/// Why the typed name can't be used; `None` when it can.
fn problem(app: &Rove) -> Option<String> {
	let f = app.tree.ops.field.as_ref()?;
	let name = app.ui.input_value(f.input);
	let root = app.session.files.root()?;
	let (tree, ..) = root.shown();
	let taken = |path: &Path| {
		filetree::under_root(root, root.key.host, path)
			.is_some_and(|rel| tree.resolve(&rel).is_some())
	};
	match &f.edit {
		Edit::Rename { from, .. } => {
			if let Err(e) = validate_name(name) {
				return Some(e.to_string());
			}
			let old = from.file_name().map_or_default(|n| n.to_string_lossy());
			let to = from.with_file_name(name);
			(!old.eq_ignore_ascii_case(name) && taken(&to)).then(|| {
				rove_i18n::tr!(
					"files_carly.files_ops.name_already_exists",
					name = rove_i18n::Arg::display(&name)
				)
			})
		},
		Edit::New { parent, .. } => {
			for part in name.split('/') {
				if let Err(e) = validate_name(part) {
					return Some(e.to_string());
				}
			}
			taken(&parent.join(name)).then(|| {
				rove_i18n::tr!(
					"files_carly.files_ops.name_already_exists",
					name = rove_i18n::Arg::display(&name)
				)
			})
		},
	}
}

/// Shows or hides the validation message; whether the name is usable.
fn check(app: &mut Rove) -> bool {
	let Some(msg) = app.tree.ops.field.as_ref().map(|f| f.msg) else {
		return false;
	};
	let problem = problem(app);
	rove_ui::ui!(patch &mut app.ui, msg =>
		<div class="ft-rename-msg" role="alert" hidden={problem.is_none()}>
			{problem.as_deref()}
		</div>
	);
	problem.is_none()
}

/// Commits the field (⏎, blur); an unusable name keeps it open on ⏎ and
/// cancels on blur.
fn commit(app: &mut Rove) {
	let Some(input) = app.tree.ops.field.as_ref().map(|f| f.input) else {
		return;
	};
	let blurred = app.ui.focused() != Some(input);
	if !check(app) {
		if blurred {
			close(app);
		} else {
			app.system.beep();
		}
		return;
	}
	let name = app.ui.input_value(input).to_owned();
	let Some(field) = close(app) else { return };
	match field.edit {
		Edit::Rename { from, .. } => {
			let old = from
				.file_name()
				.map_or_default(|n| n.to_string_lossy().into_owned());
			if old != name {
				let to = from.with_file_name(&name);
				filetree::run_op(
					&mut app.session,
					Op::Rename { from, to },
					rove_i18n::tr!(
						"files_carly.files_ops.rename_old",
						old = rove_i18n::Arg::display(&old)
					),
					false,
					false,
				);
			}
		},
		Edit::New { parent, dir } => {
			let path = parent.join(&name);
			let what = if dir { "folder" } else { "file" };
			filetree::run_op(
				&mut app.session,
				Op::Create { path, dir },
				rove_i18n::tr!(
					"files_carly.files_ops.new_what_name",
					what = rove_i18n::Arg::display(&what),
					name = rove_i18n::Arg::display(&name)
				),
				!dir,
				false,
			);
		},
	}
	if !blurred {
		super::focus_rows(app);
	}
	super::sync(app);
}

/// Removes the field; what it was.
fn close(app: &mut Rove) -> Option<Field> {
	let field = app.tree.ops.field.take()?;
	app.ui.remove(field.input);
	app.ui.remove(field.msg);
	Some(field)
}

/// Commits a field left open before another one opens.
fn commit_open(app: &mut Rove) {
	if app.tree.ops.field.is_some() {
		commit(app);
	}
}

/// The normalized selection's paths and host.
pub(super) fn selection(app: &Rove) -> Option<(hosts::HostId, Vec<PathBuf>)> {
	let root = app.session.files.root()?;
	let rows = filetree::top_most(root);
	let paths = if rows.is_empty() {
		input::cursor(app)
			.and_then(|i| super::row_path(app, i))
			.map_or_default(|(_, p, _)| vec![p])
	} else {
		filetree::paths_of(root, rows)
	};
	(!paths.is_empty()).then_some((root.key.host, paths))
}

/// "files.rs" for one path, "3 items" for several.
fn count_label(paths: &[PathBuf]) -> String {
	match paths {
		[one] => one
			.file_name()
			.map_or_default(|n| n.to_string_lossy().into_owned()),
		many => rove_i18n::tr!(
			"files_carly.files_ops.count_plural_one_item_other_items",
			count = many.len()
		),
	}
}

/// ⌘⌫: moves the selection to the trash, asking first when some of it is
/// dirty in an editor block.
pub fn trash_selection(app: &mut Rove) {
	let Some((host, paths)) = selection(app) else {
		app.system.beep();
		return;
	};
	let dirty: Vec<String> = app
		.session
		.file_block_ids()
		.into_iter()
		.filter_map(|id| app.session.pane(id).and_then(|p| p.file()))
		.filter(|b| {
			b.dirty && b.file.host == host && paths.iter().any(|p| b.file.path.starts_with(p))
		})
		.map(|b| {
			b.file
				.path
				.file_name()
				.map_or_default(|n| n.to_string_lossy().into_owned())
		})
		.collect();
	if dirty.is_empty() {
		trash(app, host, paths);
		return;
	}
	let message = MessageBox {
		kind:     MessageKind::Warning,
		title:    Some(rove_i18n::tr!("files_carly.files_ops.move_to_trash").into_owned()),
		message:  rove_i18n::tr!("files_carly.files_ops.trash_files_with_unsaved_changes")
			.into_owned(),
		detail:   Some(format!("{}\n\nTheir unsaved changes are lost.", dirty.join("\n"))),
		buttons:  vec![
			rove_i18n::tr!("files_carly.files_ops.move_to_trash").into_owned(),
			rove_i18n::tr!("files_carly.files_ops.cancel").into_owned(),
		],
		default:  0,
		cancel:   Some(1),
		checkbox: None,
	};
	crate::view::ask::message_box_then(app, message, move |app: &mut Rove, result| {
		answer(app, Ask::TrashDirty(host, paths), &result);
	});
}

/// Moves `items` on `host` to the Trash, asking nothing (the phone's
/// Delete: its toast offers Undo; a host without a Trash asks first).
pub fn trash_paths(app: &mut Rove, host: hosts::HostId, items: Vec<PathBuf>) {
	trash(app, host, items);
}

/// Runs the trash (a remote failure for want of a trash offers a delete).
fn trash(app: &mut Rove, host: hosts::HostId, items: Vec<PathBuf>) {
	let label =
		rove_i18n::tr!("files_carly.files_ops.moved_items_to_trash", items = count_label(&items));
	app.tree.ops.trashing = (host != hosts::LOCAL).then(|| (host, items.clone()));
	filetree::run_op_on(&mut app.session, host, Op::Trash { items }, label, false, false);
	super::sync(app);
}

/// Asks before deleting `items` on `host` permanently (on the phone, in a
/// sheet that names them, a warning tick as it asks).
fn confirm_delete(app: &mut Rove, host: hosts::HostId, items: Vec<PathBuf>) {
	if super::super::phone::on(app) {
		let what = count_label(&items);
		let spec = phone_sheet::Spec::new(rove_i18n::tr!(
			"files_carly.files_ops.delete_what_permanently",
			what = rove_i18n::Arg::display(&what)
		))
		.dismiss(phone_sheet::Dismiss::Cancel)
		.at(phone_sheet::Detent::Medium)
		.class("fb-confirm");
		phone_sheet::open(app, spec, move |app: &mut Rove, parts| {
			let ui = &mut app.ui;
			rove_ui::ui!(retain ui, parts.page =>
				<p class="fb-cf-body">{rove_i18n::tr!("files_carly.files_ops.this_host_has_no_trash_so_this_can_t_be_undone")}</p>
			);
			let group =
				phone_sheet::group(ui, parts.page, &rove_i18n::tr!("files_carly.files_ops.delete"));
			phone_sheet::Row::new(rove_i18n::tr!(
				"files_carly.files_ops.delete_what",
				what = rove_i18n::Arg::display(&what)
			))
			.icon(rove_app_icons::Icon::Trash)
			.destructive()
			.on_click(move |doc| {
				let items = items.clone();
				crate::view::defer(doc, move |app| {
					phone_sheet::close(app);
					answer(app, Ask::Delete(host, items), &DialogResult::Message {
						button:  0,
						checked: false,
					});
				});
			})
			.mount(ui, group);
		});
		touch::haptic(app, Haptic::Warning);
		return;
	}
	let message = MessageBox {
		kind:     MessageKind::Warning,
		title:    Some(rove_i18n::tr!("files_carly.files_ops.delete").into_owned()),
		message:  rove_i18n::tr!("files_carly.files_ops.delete_permanently_this_can_t_be_undone")
			.into_owned(),
		detail:   Some(rove_i18n::tr!(
			"files_carly.files_ops.this_host_has_no_trash_items",
			items = count_label(&items)
		)),
		buttons:  vec![
			rove_i18n::tr!("files_carly.files_ops.delete").into_owned(),
			rove_i18n::tr!("files_carly.files_ops.cancel").into_owned(),
		],
		default:  1,
		cancel:   Some(1),
		checkbox: None,
	};
	crate::view::ask::message_box_then(app, message, move |app: &mut Rove, result| {
		answer(app, Ask::Delete(host, items), &result);
	});
}

/// Message box `ask` answered `result`.
fn answer(app: &mut Rove, ask: Ask, result: &DialogResult) {
	let yes = matches!(result, DialogResult::Message { button: 0, .. });
	match ask {
		Ask::TrashDirty(host, items) if yes => trash(app, host, items),
		Ask::Delete(host, items) if yes => {
			let label =
				rove_i18n::tr!("files_carly.files_ops.deleted_items", items = count_label(&items));
			filetree::run_op_on(&mut app.session, host, Op::Delete { items }, label, false, false);
			super::sync(app);
		},
		_ => {},
	}
}

/// ⌘C / ⌘X: the selection onto the pasteboard (local files and the paths
/// as text); a cut dims the rows until pasted or Esc.
pub fn copy(app: &mut Rove, cut: bool) {
	let Some((host, paths)) = selection(app) else {
		app.system.beep();
		return;
	};
	app.system.set_clipboard(ClipboardData {
		text: Some(join_paths(&paths)),
		files: if host == hosts::LOCAL {
			paths.clone()
		} else {
			Vec::new()
		},
		..ClipboardData::default()
	});
	if cut {
		app.session.files.cut = Some((host, paths));
		app.tree.ops.copied = None;
	} else {
		app.session.files.cut = None;
		app.tree.ops.copied = Some((host, paths));
	}
	app.session.files.generation += 1;
	super::sync(app);
}

/// Whether ⌘C copied rows on `host` that ⌘V can paste.
pub fn has_copied(app: &Rove, host: Option<hosts::HostId>) -> bool {
	app.tree
		.ops
		.copied
		.as_ref()
		.is_some_and(|(h, _)| Some(*h) == host)
}

/// Paths one per line.
fn join_paths(paths: &[PathBuf]) -> String {
	paths
		.iter()
		.map(|p| p.to_string_lossy())
		.collect::<Vec<_>>()
		.join("\n")
}

/// ⌘V: asks for the pasteboard; [`paste_clipboard`] pastes it.
pub const fn paste(app: &mut Rove) {
	app.tree.ops.paste_pending = true;
}

/// Pastes into the selected folder (or the selected file's folder).
///
/// The tree's cut rows move, its copied rows copy (when the pasteboard still
/// holds them), else the pasteboard's files (Finder) copy in on a local root.
pub fn paste_clipboard(app: &mut Rove, data: ClipboardData) {
	let Some((_, into)) = target_dir(app) else {
		return;
	};
	let Some(host) = app.session.files.root().map(|r| r.key.host) else {
		return;
	};
	let ours = |paths: &[PathBuf]| data.files.is_empty() || data.files == paths;
	if let Some((h, items)) = app.session.files.cut.clone()
		&& h == host
		&& ours(&items)
	{
		let items: Vec<PathBuf> = items
			.into_iter()
			.filter(|p| p.parent() != Some(into.as_path()))
			.collect();
		if items.is_empty() || items.iter().any(|p| into.starts_with(p)) {
			app.system.beep();
			return;
		}
		let label = rove_i18n::tr!("files_carly.files_ops.moved_items", items = count_label(&items));
		filetree::run_op(&mut app.session, Op::Move { items, into }, label, false, false);
		super::sync(app);
		return;
	}
	match app.tree.ops.copied.clone() {
		Some((h, items)) if h == host && ours(&items) => copy_into(app, items, into),
		_ if data.files.is_empty() => app.system.beep(),
		_ if host != hosts::LOCAL => rove_kit::toast_level(
			&mut app.ui,
			ToastLevel::Error,
			&format!("Files on {} can't be pasted on a remote host", hosts::THIS_MACHINE),
			&into.to_string_lossy(),
		),
		_ => copy_into(app, data.files, into),
	}
}

/// Pastes what Files copied (⌘C on the desktop) into folder `into` (the
/// phone's + › Paste).
pub fn paste_copied(app: &mut Rove, into: PathBuf) {
	match app.tree.ops.copied.clone() {
		Some((_, items)) => copy_into(app, items, into),
		None => app.system.beep(),
	}
}

/// Copies `items` into `into`; a single copy whose name was taken (the
/// engine suffixes it) opens rename.
fn copy_into(app: &mut Rove, items: Vec<PathBuf>, into: PathBuf) {
	let rename = matches!(items.as_slice(), [one] if one.parent() == Some(into.as_path()) || exists(app, &into.join(one.file_name().unwrap_or_default())));
	let label = rove_i18n::tr!("files_carly.files_ops.copied_items", items = count_label(&items));
	filetree::run_op(&mut app.session, Op::Copy { items, into }, label, false, rename);
	super::sync(app);
}

/// Whether the loaded tree has `path`.
fn exists(app: &Rove, path: &Path) -> bool {
	app.session.files.root().is_some_and(|root| {
		filetree::under_root(root, root.key.host, path)
			.is_some_and(|rel| root.shown().0.resolve(&rel).is_some())
	})
}

/// Duplicate (menu): copies each selected entry beside itself.
pub fn duplicate(app: &mut Rove) {
	let Some((_, paths)) = selection(app) else {
		app.system.beep();
		return;
	};
	duplicate_paths(app, paths);
}

/// Copies each of `paths` beside itself.
pub fn duplicate_paths(app: &mut Rove, paths: Vec<PathBuf>) {
	let mut groups: Vec<(PathBuf, Vec<PathBuf>)> = Vec::new();
	for p in paths {
		let parent = p.parent().map_or_default(Path::to_path_buf);
		match groups.iter_mut().find(|(g, _)| *g == parent) {
			Some((_, items)) => items.push(p),
			None => groups.push((parent, vec![p])),
		}
	}
	for (into, items) in groups {
		copy_into(app, items, into);
	}
}

/// ⌥⌘C / ⌥⇧⌘C: the selection's paths (relative to the root) as text.
pub fn copy_paths(app: &mut Rove, relative: bool) {
	let Some((_, paths)) = selection(app) else {
		app.system.beep();
		return;
	};
	let base = app
		.session
		.files
		.root()
		.map_or_default(|r| r.key.path.clone());
	let paths: Vec<PathBuf> = if relative {
		paths
			.iter()
			.map(|p| {
				p.strip_prefix(&base)
					.map_or_else(|_| p.clone(), Path::to_path_buf)
			})
			.collect()
	} else {
		paths
	};
	app.system
		.set_clipboard(ClipboardData { text: Some(join_paths(&paths)), ..ClipboardData::default() });
	let what = if paths.len() == 1 { "path" } else { "paths" };
	let text = if relative {
		rove_i18n::tr!(
			"files_carly.files_ops.copied_relative_what",
			what = rove_i18n::Arg::display(&what)
		)
	} else {
		rove_i18n::tr!("files_carly.files_ops.copied_what", what = rove_i18n::Arg::display(&what))
	};
	rove_kit::toast(&mut app.ui, &text, &paths[0].to_string_lossy());
}

/// The focused pane when it is a terminal block.
fn terminal(app: &Rove) -> Option<u64> {
	app.session
		.focused()
		.filter(|p| p.term.is_some() && p.file().is_none())
		.map(|p| p.id)
}

/// ⌥⏎: types the selection's paths into the focused terminal block
/// (relative to its directory); focus stays in the tree.
pub fn insert_paths(app: &mut Rove) {
	let (Some((_, paths)), Some(id)) = (selection(app), terminal(app)) else {
		app.system.beep();
		return;
	};
	let Some(cwd) = app.session.pane(id).map(|p| p.dir.path.clone()) else {
		return;
	};
	let mut text = crate::browse::insert_text(&cwd, &paths);
	text.push(' ');
	app.paste_into(id, &text, Vec::new());
	app.render();
}

/// ⇧⏎: `cd` into the folder (or the file's folder) in the focused terminal
/// block when it waits at its prompt.
pub fn cd_here(app: &mut Rove) {
	let Some((_, dir)) = target_dir(app) else {
		return;
	};
	let Some(id) = terminal(app) else {
		app.system.beep();
		return;
	};
	let Some(pane) = app.session.pane(id) else {
		return;
	};
	if pane.commands.running.is_some() || !pane.at_prompt() {
		rove_kit::toast_level(
			&mut app.ui,
			ToastLevel::Info,
			&rove_i18n::tr!("files_carly.files_ops.busy_inserts_the_path_instead"),
			"",
		);
		return;
	}
	let line = format!("cd {}\r", crate::browse::insert_text(&pane.dir.path, &[dir]));
	if let Some(term) = app.session.pane_mut(id).and_then(|p| p.term.as_mut()) {
		term.write(line.as_bytes());
	}
	app.render();
}

/// ⌘T: a new tab in the folder (or the file's folder).
pub fn new_tab_here(app: &mut Rove) {
	let Some((_, dir)) = target_dir(app) else {
		return;
	};
	app.session.new_tab_in(dir);
	app.render();
}

/// Split here: a shell block beside the focused one in the folder.
pub fn split_here(app: &mut Rove) {
	let Some((_, dir)) = target_dir(app) else {
		return;
	};
	app.session.split_in(crate::layout::Axis::Row, dir);
	app.render();
}

/// ⌥⌘R: the selection in Finder (local roots only).
pub fn reveal_in_finder(app: &mut Rove) {
	match selection(app) {
		Some((hosts::LOCAL, paths)) => app.system.reveal_path(paths[0].clone()),
		_ => app.system.beep(),
	}
}

/// The remote folder Upload Files… uploads into: with `at_cursor` the
/// cursor folder or a cursor file's folder, else the root; `None` on this
/// machine's tree.
#[cfg(desktop)]
pub fn upload_dir(app: &Rove, at_cursor: bool) -> Option<(hosts::HostId, String)> {
	let root = app.session.files.root()?;
	if hosts::on_this_machine(root.key.host) {
		return None;
	}
	let cursor = at_cursor
		.then(|| input::cursor(app).and_then(|i| super::row_path(app, i)))
		.flatten();
	let dir = match cursor {
		Some((_, path, true)) => path,
		Some((_, path, false)) => path
			.parent()
			.map_or_else(|| root.key.path.clone(), Path::to_path_buf),
		None => root.key.path.clone(),
	};
	Some((root.key.host, dir.to_string_lossy().into_owned()))
}

/// Upload Files…: asks for files and folders of this machine and uploads
/// them into [`upload_dir`] (the root's unless `at_cursor`; a local tree
/// beeps).
#[cfg(desktop)]
pub fn upload_files(app: &mut Rove, at_cursor: bool) {
	match upload_dir(app, at_cursor) {
		Some((host, dir)) => crate::view::transfer::pick_upload(app, host, dir, None),
		None => app.system.beep(),
	}
}

/// The selected rows of a remote tree (else the cursor row), as Download
/// takes them; `None` on this machine's tree or with nothing selected.
#[cfg(desktop)]
pub fn download_selection(app: &Rove) -> Option<(hosts::HostId, Vec<crate::daemon::open::Remote>)> {
	let root = app.session.files.root()?;
	if hosts::on_this_machine(root.key.host) {
		return None;
	}
	let rows = filetree::top_most(root);
	let rows = if rows.is_empty() {
		input::cursor(app).into_iter().collect()
	} else {
		rows
	};
	let files: Vec<_> = rows
		.into_iter()
		.filter_map(|i| super::row_path(app, i))
		.map(|(_, path, dir)| crate::daemon::open::Remote {
			path: path.to_string_lossy().into_owned(),
			dir,
		})
		.collect();
	(!files.is_empty()).then_some((root.key.host, files))
}

/// Download: copies the selection of a remote tree into this machine's
/// Downloads folder (a local tree beeps).
#[cfg(desktop)]
pub fn download(app: &mut Rove) {
	match download_selection(app) {
		Some((host, files)) => crate::view::transfer::download(app, host, files, None),
		None => app.system.beep(),
	}
}

/// Space: a file glimpses (focus stays) and Space again on it closes the
/// glimpse (Quick Look); a folder toggles.
pub fn toggle_glimpse(app: &mut Rove, row: usize) {
	let Some((host, path, dir)) = super::row_path(app, row) else {
		return;
	};
	if dir {
		input::toggle_row(app, row, false);
		return;
	}
	let file = FileRef { host, path };
	let shown = app
		.session
		.glimpse()
		.and_then(|g| app.session.pane(g.pane))
		.and_then(|p| p.file())
		.is_some_and(|b| b.file == file);
	if shown {
		crate::view::glimpse::escape(app);
	} else {
		crate::view::glimpse::set_invoker(app, app.tree.root);
		file::open(app, file::Open::new(file, file::Where::Glimpse));
	}
	super::focus_rows(app);
}

#[cfg(test)]
mod tests {
	use std::time::{Duration, Instant};

	use super::*;
	use crate::{filetree::RootKey, session::Session, settings::Settings};

	/// Files follows the focused block: once a host answers that it has no
	/// trash, the tree may show another host, with a file at the same path.
	#[test]
	fn a_permanent_delete_stays_on_the_host_it_was_asked_about() {
		let dir = tempfile::tempdir().expect("temp dir");
		let (kept, next) = (dir.path().join("kept.txt"), dir.path().join("next"));
		std::fs::write(&kept, "mine").expect("file");
		let mut app = Rove::new(Session::new(Settings::default(), std::env::temp_dir(), true));
		app.session.set_wake(rove_thread::Wake::Noop);
		filetree::show_root(&mut app.session, RootKey {
			host: hosts::LOCAL,
			path: dir.path().to_path_buf(),
		});

		app.tree.ops.trashing = Some((hosts::LOCAL + 1, vec![kept.clone()]));
		toast(&mut app, "Couldn't move", "kept.txt has no trash", true, false);
		let [id] = app.system.dialogs().collect::<Vec<_>>()[..] else {
			panic!("one question");
		};
		let delete = DialogResult::Message { button: 0, checked: false };
		rove_window::system::answer_dialog(&mut app, id, delete);

		// A host runs its operations in order: once this one is done, so
		// would be a delete sent here.
		let op = Op::Create { path: next.clone(), dir: true };
		filetree::run_op(&mut app.session, op, String::new(), false, false);
		let start = Instant::now();
		while !next.is_dir() {
			assert!(start.elapsed() < Duration::from_secs(10), "the folder was never made");
			std::thread::sleep(Duration::from_millis(5));
		}
		assert!(kept.exists(), "the other host's file was meant");
	}

	#[test]
	fn free_names_count_up_from_two() {
		assert_eq!(free_name("untitled", |_| false), "untitled");
		let taken = ["untitled", "untitled 2"];
		assert_eq!(free_name("untitled", |n| taken.contains(&n)), "untitled 3");
	}
}
