//! omp, the oh-my-pi coding agent's command line, as Rove's own programs
//! run it: the command (Rove's when it manages omp, [`crate::managed`],
//! else the user's), its version and the worktrees it opens tabs in.

pub(crate) mod worktree;

use crate::managed::{OMP, Root};

/// What omp that Rove starts for an agent hears of Rove, its
/// `--append-system-prompt`: it runs inside Rove, which the `rove` command
/// line drives and documents. Carly has a system prompt of her own.
pub const SYSTEM_NOTE: &str =
	"You are running inside Rove, a terminal multiplexer. The `rove` command controls it from your \
	 shell: `rove --help` lists its commands, `rove COMMAND --help` explains one (`rove ls` lists \
	 sessions, tabs and blocks; `rove split BLOCK right -- COMMAND` opens a block beside one; \
	 `rove open FILE` shows a file in a block; `rove run`, `rove send` and `rove capture` type \
	 into and read other blocks). `rove docs search QUERY` searches Rove's documentation and `rove \
	 docs PAGE` prints a page of it.";

/// The version in `omp --version`'s output (`omp/18.8.6`, maybe more
/// after it).
pub fn version_in(out: &[u8]) -> Option<String> {
	String::from_utf8_lossy(out)
		.split_whitespace()
		.find_map(|word| word.strip_prefix("omp/"))
		.filter(|version| crate::managed::plain(version))
		.map(str::to_owned)
}

/// The command that runs omp for Rove's own programs.
///
/// The command starting the omp Rove's own programs run (Carly, git's AI
/// help, cloud hand-offs, the agent list's omp): Rove's once it is installed
/// ([`Root::current`]), as panes run it first ([`crate::managed::pane_path`]),
/// else the user's ([`rove_login::omp::command`]); `None` when there is
/// neither. Rove's needs no `PATH` entry, which a running Rove on Windows
/// only sees after a restart, nor a link in the user's shells.
pub fn command() -> Option<std::process::Command> {
	match Root::locate(&OMP)
		.map(|root| root.current().to_path_buf())
		.filter(|omp| omp.is_file())
	{
		Some(own) => Some(rove_login::omp::command_at(&own)),
		None => rove_login::omp::command(),
	}
}

/// The omp command Carly runs on (desktop windows and the daemon's hosted
/// Carlys alike): `$ROVE_CARLY_OMP` (a development build, a test's stand-in),
/// else Rove's or the user's omp ([`command`]).
pub fn carly_command() -> Result<std::process::Command, String> {
	match std::env::var_os("ROVE_CARLY_OMP").filter(|p| !p.is_empty()) {
		Some(program) => Ok(rove_login::omp::command_at(program.as_ref())),
		None => command()
			.ok_or_else(|| rove_i18n::tr!("cli.omp.omp_not_found_carly_runs_on_omp").into_owned()),
	}
}

/// [`carly_command`] for the Carlys the daemon hosts for other devices'
/// windows (a phone, a browser tab).
///
/// A missing omp is named as this machine's, which the window asking runs
/// nothing of, as git's AI help on a host says it.
#[cfg(hosts)]
pub fn hosted_carly_command() -> Result<std::process::Command, String> {
	carly_command().map_err(|_| {
		rove_i18n::tr!(
			"cli.omp.omp_not_found_on_carly_runs_on",
			value_1 = rove_i18n::Arg::display(&(crate::daemon::identity::hostname())),
		)
	})
}
