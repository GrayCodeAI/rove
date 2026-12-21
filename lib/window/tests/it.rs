//! Every integration test of rove-window, linked into one binary: one link
//! of the crate and its dependencies instead of one per test file.

pub mod page;
#[cfg(feature = "system")]
pub mod system;
