//! The desktop extension child. Its Front and GPU window live only in this
//! process; the inspected application's bootstrap and control listener do not.

use std::{convert::Infallible, io};

use rove_window::GpuOptions;

/// Launches the child document without booting the inspected application.
pub fn run(page: &'static str, gpu: fn() -> GpuOptions) -> io::Result<Infallible> {
	rove_harness::control::install_remote_source(page);
	let front = crate::remote::front()?;
	let options = crate::extension::options(front.title());
	rove_window::run_child(crate::NAME, front, crate::extension::extensions(), options, gpu)
}
