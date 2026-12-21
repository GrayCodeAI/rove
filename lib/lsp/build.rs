//! Build script emitting target-class cfg aliases (`native`, `wasm`, `desktop`,
//! `hosts`).

fn main() {
	rove_cfg::emit();
}
