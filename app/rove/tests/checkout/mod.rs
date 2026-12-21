//! The checkout paths a test needs, read from the environment cargo and
//! nextest give the test process rather than baked in by `env!`: a test binary
//! naming no checkout path builds once for every checkout (cango).

use std::path::PathBuf;

/// The `rove` binary built for these tests (`CARGO_BIN_EXE_rove`).
#[allow(dead_code, reason = "the binaries that run rove")]
pub fn rove() -> PathBuf {
	var("CARGO_BIN_EXE_rove")
}

/// The rove crate directory (`CARGO_MANIFEST_DIR`), holding `goldens`
/// and `bench`.
#[allow(dead_code, reason = "the binaries that read the crate's fixtures")]
pub fn crate_dir() -> PathBuf {
	var("CARGO_MANIFEST_DIR")
}

fn var(name: &str) -> PathBuf {
	std::env::var_os(name).map_or_else(
		|| panic!("{name} is unset: run the tests with cargo test or cargo nextest"),
		PathBuf::from,
	)
}
