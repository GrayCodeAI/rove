//! `cargo run -p rove-clawdi --example goldens -- shot [SCENARIO…]`: the
//! pet's goldens (`app/rove-clawdi/goldens/*.txt`) rendered headless, and
//! `serve` / `ctl` for a headless session (`#[rove_window::app]` on
//! [`rove_clawdi::boot`]). The windowed pet opens in Rove.

use rove_clawdi::main;
