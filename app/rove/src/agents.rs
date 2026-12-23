//! The window's snapshot of the ACP agents this machine can open chats with
//! (the palette's "New … block" rows, Settings › Agents), and the adapter
//! installs Settings starts.
//!
//! Detection waits for the login shell's `PATH` and may fetch the ACP
//! registry (the built-in adapters' versions), so it runs on a background
//! thread; its answers arrive over a channel, wake the window, and
//! [`Agents::poll`] takes them.

use std::{
	ffi::OsString,
	time::{Duration, SystemTime},
};
#[cfg(unix)]
use std::{thread, time::Instant};

use flume::{Receiver, Sender};
use rove_acp::{
	Dirs,
	catalog::{self, Agent, Custom, Inputs},
	install::{self, Progress},
	registry::{self, STALE},
};
use rove_thread::Wake;

use crate::settings::agents::AgentSettings;

/// How long detection waits for the login shell's `PATH` before it uses
/// the process's and the fallback's ([`with_fallback`]).
const PATH_WAIT: Duration = Duration::from_secs(3);

/// How much longer detection waits for the `PATH` of a login shell slow to
/// start, to look under that too.
const PATH_RETRY: Duration = Duration::from_secs(30);

/// How often detection looks for the login shell's `PATH` meanwhile.
#[cfg(unix)]
const PATH_POLL: Duration = Duration::from_millis(100);

/// What an agent block runs to chat with ACP agent `id` (the palette's
/// Agents rows, Settings › Agents › Default's choices).
pub fn acp_command(id: &str) -> String {
	rove_i18n::tr!("cli.agents.rove_acp", id = rove_i18n::Arg::display(&id))
}

/// An install or removal Settings started.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Job {
	/// The agent's id.
	pub id:    String,
	/// What it is doing now ("Installing @scope/name@1.2.3").
	pub step:  String,
	/// Why it failed; `None` while it runs.
	pub error: Option<String>,
}

impl Job {
	/// Whether it still runs.
	pub const fn running(&self) -> bool {
		self.error.is_none()
	}
}

/// What the background threads send.
enum Msg {
	/// A detection finished.
	Detected {
		/// The detection it answers ([`Agents::generation`]).
		generation: u64,
		/// Every agent found.
		agents:     Vec<Agent>,
		/// Whether omp is installed.
		omp:        bool,
		/// The `PATH` agents were detected under.
		path:       OsString,
	},
	/// A job started a step.
	Step {
		/// The agent's id.
		id:   String,
		/// The step.
		step: String,
	},
	/// A job ended.
	Done {
		/// The agent's id.
		id:    String,
		/// Why it failed.
		error: Option<String>,
	},
}

/// The agents found, kept current by background detection.
pub struct Agents {
	/// Where the background threads send.
	tx:         Sender<Msg>,
	/// What they sent.
	rx:         Receiver<Msg>,
	/// Wakes the window after a send; [`Wake::Noop`] until [`Self::start`].
	wake:       Wake,
	/// The settings the last detection ran with.
	settings:   AgentSettings,
	/// The latest detection started; older answers are dropped.
	generation: u64,
	/// The agents found.
	list:       Vec<Agent>,
	/// Whether omp is installed.
	omp:        bool,
	/// The `PATH` agents were detected under, once known.
	path:       Option<OsString>,
	/// Installs and removals, running or failed.
	jobs:       Vec<Job>,
	/// Bumped whenever what the views show changes.
	rev:        u64,
}

impl Default for Agents {
	fn default() -> Self {
		let (tx, rx) = flume::unbounded();
		Self {
			tx,
			rx,
			wake: Wake::Noop,
			settings: AgentSettings::default(),
			generation: 0,
			list: Vec::new(),
			omp: false,
			path: None,
			jobs: Vec::new(),
			rev: 0,
		}
	}
}

impl Agents {
	/// Starts detecting under `settings`, waking the window with `wake`
	/// when the answer arrives.
	pub fn start(&mut self, wake: Wake, settings: &AgentSettings) {
		self.wake = wake;
		self.refresh(settings);
	}

	/// Detects again under `settings` (fetching the registry only when its
	/// cache is stale).
	pub fn refresh(&mut self, settings: &AgentSettings) {
		self.settings = settings.clone();
		let wake = self.wake.clone();
		self.generation += 1;
		let generation = self.generation;
		let custom: Vec<Custom> = settings.custom.iter().map(Custom::from).collect();
		let path = self.path.clone();
		let tx = self.tx.clone();
		let spawned =
			rove_thread::Builder::new("acp-agents", rove_thread::Qos::User).spawn(move || {
				look_under(path, login_path, |path| {
					let (agents, omp) = detect(&path, &custom);
					if tx
						.send(Msg::Detected { generation, agents, omp, path })
						.is_ok()
					{
						wake.wake();
					}
				});
			});
		if let Err(error) = spawned {
			tracing::warn!(error = %error, "cannot start agent detection");
		}
	}

	/// Detects again when `settings` changed what detection reads (the
	/// custom agents).
	pub fn configure(&mut self, settings: &AgentSettings) {
		if self.settings.custom != settings.custom {
			self.refresh(settings);
		}
	}

	/// Takes what the background threads sent; whether anything shown
	/// changed.
	pub fn poll(&mut self) -> bool {
		let mut changed = false;
		let mut finished = false;
		while let Ok(msg) = self.rx.try_recv() {
			match msg {
				Msg::Detected { generation, agents, omp, path } => {
					self.path = Some(path);
					if generation == self.generation {
						changed |= self.list != agents || self.omp != omp;
						self.list = agents;
						self.omp = omp;
					}
				},
				Msg::Step { id, step } => {
					if let Some(job) = self.jobs.iter_mut().find(|j| j.id == id) {
						job.step = step;
						changed = true;
					}
				},
				Msg::Done { id, error } => {
					match error {
						Some(error) => {
							if let Some(job) = self.jobs.iter_mut().find(|j| j.id == id) {
								job.error = Some(error);
							}
						},
						None => self.jobs.retain(|j| j.id != id),
					}
					changed = true;
					finished = true;
				},
			}
		}
		if finished {
			let settings = self.settings.clone();
			self.refresh(&settings);
		}
		if changed {
			self.rev += 1;
		}
		changed
	}

	/// The agents found: built-ins, then custom ones.
	pub fn list(&self) -> &[Agent] {
		&self.list
	}

	/// Whether omp is installed.
	pub const fn omp(&self) -> bool {
		self.omp
	}

	/// Bumped whenever what [`Self::list`] or [`Self::job`] answer changes.
	pub const fn rev(&self) -> u64 {
		self.rev
	}

	/// The install or removal of agent `id`, running or failed.
	pub fn job(&self, id: &str) -> Option<&Job> {
		self.jobs.iter().find(|j| j.id == id)
	}

	/// Installs (or updates) what agent `id` needs, on a thread.
	pub fn install(&mut self, id: &str) {
		let Some(agent) = self.list.iter().find(|a| a.id == id).cloned() else {
			return;
		};
		let path = self.path.clone().unwrap_or_default();
		self.spawn_job(
			id,
			rove_i18n::tr!("cli.agents.installing", value_1 = rove_i18n::Arg::display(&agent.name),),
			move |dirs, progress| {
				install::ensure(&agent, dirs, &path, progress)
					.map(drop)
					.map_err(|e| e.to_string())
			},
		);
	}

	/// Removes what Rove installed for agent `id`, on a thread.
	pub fn remove(&mut self, id: &str) {
		let agent = id.to_owned();
		self.spawn_job(id, String::from("Removing…"), move |dirs, _| {
			install::remove(&agent, dirs).map_err(|e| e.to_string())
		});
	}

	/// Runs `work` for agent `id` on a thread as its [`Job`], unless one
	/// runs already.
	fn spawn_job(
		&mut self,
		id: &str,
		step: String,
		work: impl FnOnce(&Dirs, &mut dyn FnMut(Progress)) -> Result<(), String> + Send + 'static,
	) {
		if self.job(id).is_some_and(Job::running) {
			return;
		}
		let wake = self.wake.clone();
		self.jobs.retain(|j| j.id != id);
		self.jobs.push(Job { id: id.to_owned(), step, error: None });
		self.rev += 1;
		let tx = self.tx.clone();
		let id = id.to_owned();
		let spawned =
			rove_thread::Builder::new("acp-install", rove_thread::Qos::User).spawn(move || {
				let error = match Dirs::current() {
					Some(dirs) => {
						let mut progress = |p: Progress| {
							if let Progress::Step(step) = p
								&& tx.send(Msg::Step { id: id.clone(), step }).is_ok()
							{
								wake.wake();
							}
						};
						work(&dirs, &mut progress).err()
					},
					None => {
						Some(rove_i18n::tr!("cli.agents.no_state_directory_for_agents").into_owned())
					},
				};
				if tx.send(Msg::Done { id, error }).is_ok() {
					wake.wake();
				}
			});
		if let Err(error) = spawned {
			tracing::warn!(error = %error, "cannot start agent install");
		}
	}
}

/// Has `look` look for agents under `known`, the `PATH` it used last, else
/// under the login shell's, which `login` waits for, else the process's
/// ([`with_fallback`]). When that was not the login shell's, `look` looks
/// again once the shell answers: only its startup files may name the
/// directories agents are installed in.
fn look_under(
	known: Option<OsString>,
	login: impl Fn(Duration) -> Option<OsString>,
	mut look: impl FnMut(OsString),
) {
	let path = known
		.or_else(|| login(PATH_WAIT))
		.unwrap_or_else(|| with_fallback(std::env::var_os("PATH").unwrap_or_default()));
	look(path.clone());
	if let Some(own) = login(PATH_RETRY).filter(|own| *own != path) {
		look(own);
	}
}

/// The login shell's `PATH`, waited for up to `wait`.
#[cfg(unix)]
fn login_path(wait: Duration) -> Option<OsString> {
	let deadline = Instant::now() + wait;
	loop {
		if let Some(path) = rove_login::env::shell_path() {
			return Some(path.into());
		}
		if Instant::now() >= deadline {
			return None;
		}
		thread::sleep(PATH_POLL);
	}
}

/// There is no login shell to ask.
#[cfg(not(unix))]
const fn login_path(_: Duration) -> Option<OsString> {
	None
}

/// `process` followed by the directories of the `PATH` a program gets until
/// the login shell answers (the Nix profiles on Linux) that it lacks: a Rove
/// started from a desktop launcher may have neither.
#[cfg(unix)]
fn with_fallback(process: OsString) -> OsString {
	let fallback = rove_login::env::fallback_path();
	tracing::debug!(fallback, "no login shell PATH for agents; the process's and the fallback");
	let mut dirs: Vec<_> = std::env::split_paths(&process).collect();
	for dir in std::env::split_paths(fallback) {
		if !dirs.contains(&dir) {
			dirs.push(dir);
		}
	}
	std::env::join_paths(dirs).unwrap_or(process)
}

/// `process` as is: there is no login shell to fall back from.
#[cfg(not(unix))]
const fn with_fallback(process: OsString) -> OsString {
	process
}

/// Every agent under `path` (loading the cached registry, fetched again
/// when stale), and whether omp is installed.
fn detect(path: &OsString, custom: &[Custom]) -> (Vec<Agent>, bool) {
	let omp = crate::omp::command().is_some();
	let Some(dirs) = Dirs::current() else {
		return (Vec::new(), omp);
	};
	let mut cached = registry::load(&dirs);
	let stale = cached.as_ref().is_none_or(|(_, at)| {
		SystemTime::now()
			.duration_since(*at)
			.is_ok_and(|age| age >= STALE)
	});
	if stale {
		match registry::fetch(&dirs, &format!("Rove/{}", crate::VERSION)) {
			Ok(fresh) => cached = Some((fresh, SystemTime::now())),
			Err(error) => tracing::warn!(error = %error, "cannot fetch the ACP registry"),
		}
	}
	let agents = catalog::detect(&Inputs {
		path,
		dirs: &dirs,
		registry: cached.as_ref().map(|(r, _)| r),
		custom,
	});
	(agents, omp)
}

#[cfg(test)]
mod tests {
	use std::cell::Cell;

	use super::*;

	/// The directory only the login shell's `PATH` has.
	const OWN: &str = "/home/me/.local/bin";

	/// The `PATH`s agents are looked for under, `known` the one used last,
	/// when the login shell lets the first `late` waits for it pass.
	fn looked(known: Option<&str>, late: u32) -> Vec<OsString> {
		let waits = Cell::new(0);
		let login = |_| {
			waits.set(waits.get() + 1);
			(waits.get() > late).then(|| OsString::from(OWN))
		};
		let mut looked = Vec::new();
		look_under(known.map(OsString::from), login, |path| looked.push(path));
		looked
	}

	#[test]
	fn agents_only_a_slow_login_shell_finds_show_once_it_answers() {
		let late = looked(None, 1);
		assert_eq!(late.len(), 2, "{late:?}");
		assert_ne!(late[0], OWN, "what Rove has meanwhile");
		assert_eq!(late[1], OWN);
		// One that answers in time is looked under alone.
		assert_eq!(looked(None, 0), [OWN]);
		// So is one known from before; another used before it answered is not
		// kept.
		assert_eq!(looked(Some(OWN), 0), [OWN]);
		assert_eq!(looked(Some("/usr/bin"), 0), ["/usr/bin", OWN]);
		// A shell that never answers leaves what was found.
		assert_eq!(looked(Some("/usr/bin"), 1), ["/usr/bin"]);
	}
}
