//! Rove's web client as a WebAssembly module: the terminal on a `<canvas>`,
//! rendered with the browser's WebGPU, attached to the session daemon that
//! `rove web serve` fronts (see `rove::web`). The module is Rove's
//! web entry (`#[app]`'s `mount`, see `rove_window::web`): the identity
//! and extensions of the native app, booted by `rove::web::boot`
//! from the daemon's address.
//!
//! ```js
//! import init, { mount, mountSurface, takeSurface } from "./pkg/rove_rove_web.js";
//!
//! await init();
//! const rove = await mount(document.querySelector("canvas"), ["ws://127.0.0.1:8377/wire?token=…"]);
//! // …later
//! rove.unmount();
//! ```
//!
//! The same module can host a page-driven TSP program without a daemon:
//!
//! ```js
//! const surface = await mountSurface(document.querySelector("canvas"), {
//!   theme: "system",
//!   onEvent: json => console.log(JSON.parse(json)),
//! });
//! surface.feedRaw(new TextEncoder().encode("Hello from the page\r\n"));
//! // …later
//! surface.unmount();
//! ```
//!
//! With the string-argument entry, pass `["--surface"]` to `mount` and
//! retrieve the page's bridge with `takeSurface()` after the mount resolves.
//!
//! CSS sizes the canvas; Rove follows its size and the device pixel ratio.
//! `just rove-web` builds the module and its page (`index.html`) into
//! `target/rove-web`, which `rove web serve` serves. Empty on native targets.
#![cfg(wasm)]

pub use rove::{
	view::app::mount,
	web::embed::{RoveSurface, mount_surface, take_surface},
};
