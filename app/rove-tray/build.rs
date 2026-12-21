//! On Apple targets with `ROVE_NO_EXPORTS` set (macOS release packaging,
//! `tools/build/package-rove.sh`) `rove-tray` links with
//! `-no_exported_symbols`, as rove's build script links `rove`: no
//! dyld export trie, which stripping the symbol table leaves in place.

use std::env;

fn main() {
	println!("cargo::rerun-if-env-changed=ROVE_NO_EXPORTS");
	if env::var("CARGO_CFG_TARGET_VENDOR").as_deref() != Ok("apple") {
		return;
	}
	if env::var_os("ROVE_NO_EXPORTS").is_some_and(|value| !value.is_empty() && value != "0") {
		println!("cargo::rustc-link-arg-bins=-Wl,-no_exported_symbols");
	}
}
