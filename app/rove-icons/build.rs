//! Generates Rove's [`Icon`] from rove-icons' glyphs and `svg/*.svg`
//! (`rove-icons-build`).

use std::path::Path;

fn main() {
	rove_icons_build::extend(&[Path::new("svg")], "Icon");
}
