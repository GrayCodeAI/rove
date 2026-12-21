//! Rove's pane renderer as a small WebAssembly module: it plays `.ompcast`
//! version 2 recordings (a Rove pane's exact output, VT and TSP) on a
//! `<canvas>` with the browser's WebGPU. The live clip viewer serves it at
//! `/player/` (`just rove-player` builds it into target/rove-player/pkg).
//!
//! It draws what a Rove pane draws, without Rove: a mirror
//! `rove_term::Terminal` with TSP surfaces modeled, the
//! `rove_termview::Grid` with Rove's grid options, and the surfaces'
//! `rove_surface::View`s in the grid's block, dock, layer and cover hosts
//! ([`Player`], its glue a compact port of Rove's per-frame pane code). The
//! page owns timing (play, pause, seek, speed) and feeds the events; the
//! player draws on its own frame loop whenever fed. The recorded
//! `cols`×`rows` grid is never refitted to the canvas: the whole pane scales
//! to fill it, rendered at the device pixel ratio.
//!
//! ```js
//! import init, { mount } from "/player/rove_player.js";
//!
//! await init({ module_or_path: "/player/rove_player_bg.wasm" });
//! const player = await mount(canvas, header.cols, header.rows, dark);
//! player.keyframe(snapshot);               // `k`: Screen::save() bytes
//! player.feed(new TextEncoder().encode(text), ms); // `o` (and `x` bytes)
//! player.resize(cols, rows);               // `r`
//! canvas.style.aspectRatio = `${player.width()} / ${player.height()}`;
//! // …later
//! player.free();
//! ```
//!
//! On native targets the replay core builds too: `examples/render.rs`
//! renders a recording at chosen times to PNGs with the same [`Player`].

/// Messages used by the player and its recording tools.
pub mod i18n;
mod pane;
mod player;
#[cfg(wasm)]
mod web;

pub use player::{Handle, Player};
