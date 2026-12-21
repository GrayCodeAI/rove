//! The synthetic recorder: while process monitors sample the synthetic
//! process table ([`rove_procs::synthetic`], headless runs) the processes
//! shown are not this machine's, so a recording samples nothing real. It
//! samples until it is stopped or its duration runs out, then writes the
//! same profile every time: Rove's main thread drawing frames, its render
//! thread, its process sampler and an idle runtime worker.

use std::time::{Duration, Instant};

use super::{Error, Meta, folded::Folder, record::Job};

/// How often a waiting recording checks whether it was stopped.
const STEP: Duration = Duration::from_millis(10);

/// The frames every main-thread stack starts with.
const MAIN: &[(&str, &str)] = &[
	("start", "dyld"),
	("main", "rove"),
	("std::rt::lang_start_internal", "rove"),
	("tern::main", "rove"),
	("rove_window::app::run", "rove"),
];

/// The frames every other thread's stack starts with.
const SPAWNED: &[(&str, &str)] = &[
	("thread_start", "libsystem_pthread.dylib"),
	("_pthread_start", "libsystem_pthread.dylib"),
	("rove_thread::Builder::spawn::{{closure}}", "rove"),
];

/// A stack's frames: function and binary of each.
type Frames = &'static [(&'static str, &'static str)];

/// The stacks: thread, whether it starts as [`MAIN`] (else [`SPAWNED`]), the
/// frames after that (name, binary) and the samples (one per ms) that caught
/// it.
#[rustfmt::skip]
const STACKS: &[(&str, bool, Frames, u64)] = &[
	("main", true, &[("rove_window::app::App::frame", "rove"), ("rove_ui::layout::compute", "rove"), ("rove_layout::flex::place", "rove")], 412),
	("main", true, &[("rove_window::app::App::frame", "rove"), ("rove_ui::layout::compute", "rove"), ("rove_ui::text::shape", "rove")], 238),
	("main", true, &[("rove_window::app::App::frame", "rove"), ("rove_ui::paint::emit", "rove"), ("rove_ui::paint::emit::glyphs", "rove")], 286),
	("main", true, &[("rove_window::app::App::frame", "rove"), ("rove::view::Rove::tick", "rove"), ("rove::view::procs::sync", "rove"), ("rove::view::procs::table::arrange", "rove")], 174),
	("main", true, &[("rove_window::app::App::frame", "rove"), ("rove::view::Rove::tick", "rove"), ("rove::view::procs::sync", "rove"), ("rove::view::procs::sync_meters", "rove")], 96),
	("main", true, &[("rove_window::app::App::frame", "rove"), ("rove::view::Rove::tick", "rove"), ("rove::view::terminal::draw", "rove"), ("rove_term::grid::Grid::rows", "rove")], 220),
	("main", true, &[("rove_window::app::App::wait", "rove"), ("CFRunLoopRunSpecific", "CoreFoundation"), ("mach_msg2_trap", "libsystem_kernel.dylib")], 574),
	("rove-render", false, &[("rove_gpu::renderer::Renderer::run", "rove"), ("rove_gpu::renderer::Renderer::encode", "rove"), ("rove_gpu::batch::Batch::push", "rove")], 210),
	("rove-render", false, &[("rove_gpu::renderer::Renderer::run", "rove"), ("rove_gpu::renderer::Renderer::submit", "rove"), ("wgpu_core::device::queue::Queue::submit", "rove")], 380),
	("rove-render", false, &[("rove_gpu::renderer::Renderer::run", "rove"), ("parking_lot::condvar::Condvar::wait", "rove"), ("psynch_cvwait", "libsystem_kernel.dylib")], 1410),
	("procs", false, &[("rove_procs::monitor::run", "rove"), ("rove_procs::sampler::Sampler::sample", "rove"), ("sysinfo::System::refresh_processes_specifics", "rove")], 90),
	("procs", false, &[("rove_procs::monitor::run", "rove"), ("parking_lot::condvar::Condvar::wait_until", "rove"), ("psynch_cvwait", "libsystem_kernel.dylib")], 1910),
	("tokio-runtime-worker", false, &[("tokio::runtime::scheduler::multi_thread::worker::run", "rove"), ("tokio::runtime::driver::Driver::park", "rove"), ("kevent", "libsystem_kernel.dylib")], 2000),
];

/// Waits until `job` is stopped or its duration ran out, then writes the
/// synthetic profile to `job.out`.
pub(super) fn record(job: &Job) -> Result<(), Error> {
	if let Some(dir) = job.out.parent() {
		std::fs::create_dir_all(dir)
			.map_err(|err| Error::Failed(format!("{}: {err}", dir.display())))?;
	}
	let _ = job.sleep_until(Instant::now() + job.duration, STEP);
	let mut folder = Folder::new();
	let mut main = 0;
	for &(thread, on_main, frames, samples) in STACKS {
		let base = if on_main { MAIN } else { SPAWNED };
		folder.add(
			thread,
			base
				.iter()
				.chain(frames)
				.map(|&(name, module)| (name, Some(module))),
			samples,
		);
		if on_main {
			main += samples;
		}
	}
	let meta = Meta {
		process: String::from("rove"),
		pid: job.pid,
		path: Some(String::from("/Applications/Rove.app/Contents/MacOS/rove")),
		tool: String::from("synthetic"),
		interval_us: 1000,
		duration_ms: main,
		..Meta::default()
	};
	folder.write(&job.out, &meta).map_err(Error::from)
}
