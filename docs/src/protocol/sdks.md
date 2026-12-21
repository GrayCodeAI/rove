# SDKs

Four libraries speak TSP for you, in Rust, Python, Go and TypeScript. They
live in the [`sdk/`](https://github.com/GrayCodeAI/rove/tree/main/sdk) folder
of the GrayCodeAI/rove repository and agree byte for byte on the wire.

Every SDK builds every kind with typed props: [`button`](../elements/input.md#button),
[`stats`](../elements/data.md#stats), selectable [`table`](../elements/data.md#table)s with
text, badge, button and sparkline cells, `card` heads with controls, segmented
`tabs`, and the `font` option of `open`. Read [Designing Views](../guides/design.md)
before you build an app with them: it says which to reach for, so your program
looks like Rove's own without a stylesheet.

| Language | Package | Builders |
| --- | --- | --- |
| Rust | crate `rove-sdk` ([`rust/`](https://github.com/GrayCodeAI/rove/tree/main/sdk/rust)) | `ui::card().head("…").child(…)`, handlers as your message type |
| Python | `rove-sdk`, `import rove_sdk` ([`python/`](https://github.com/GrayCodeAI/rove/tree/main/sdk/python)) | `ui.card(…, head="…")`, handlers as callables |
| Go | `github.com/GrayCodeAI/rove/sdk/go/rove` ([`go/rove/`](https://github.com/GrayCodeAI/rove/tree/main/sdk/go/rove)) | `ui.Card{Head: ui.T("…")}`, handlers as funcs |
| TypeScript | `@GrayCodeAI/rove` ([`typescript/`](https://github.com/GrayCodeAI/rove/tree/main/sdk/typescript)) | TSX: `<card head="…">`, handlers as props |

The same card, kept in the scrollback in Rove and printed as plain text
anywhere else:

```rust
rove_sdk::print(
	ui::card().head("cargo test").status(ui::Status::Done).child(ui::md("All **42** tests pass.")),
	PrintOptions::new(),
)?;
```

```python
rove_sdk.show(ui.card(ui.md("All **42** tests pass."), head="cargo test", status="done"))
```

```go
rove.Print(ctx, rove.Main(ui.Card{
	Head:     ui.T("cargo test"),
	Status:   ui.Done,
	Children: ui.Nodes(ui.Md{Text: "All **42** tests pass."}),
}), rove.PrintOptions{})
```

```tsx
await print(
   <card head="cargo test" status="done">
      <md>{'All **42** tests pass.'}</md>
   </card>
);
```

## What they do for you

| Protocol part | The SDK |
| --- | --- |
| [Transport](transport.md) | Frames every message, chunks bodies at the `apc` limit where Rove's parser reads every piece back whole, and encodes blobs, returning the SHA-256 id that names each. Its input parser splits `tsp;r` and `tsp;e` (APC or OSC 877) out of the pty input and passes keys through; text inside a bracketed paste is never read as TSP. |
| [Handshake](handshake.md) | Puts the tty in raw mode, sends `hello` with DA1, and reports no TSP on `ROVE_TSP=0`, without a tty, inside screen or zellij, when DA1 answers first or after a second. Inside tmux it probes only when Rove draws the session, with `hello` alone and the pane's `allow-set-title` off until it stops ([Inside tmux](handshake.md#inside-tmux)). Keeps `cols`, `dark` and `reduceMotion` current, and exposes `hour12` (false from terminals that don't send it). |
| [Surfaces](surfaces.md) | Opens, styles and closes surfaces; closing sends the last pending frame, then `x`, undoes its terminal modes and drains input so no reply reaches the shell. |
| [Documents and Frames](documents.md) | Renders whole views and sends only the difference, with ids derived from keys exactly as Rove's [plugin worker](../guides/blocks.md#regions-node-ids-and-keys) derives them: `main.<key or index>…`. Text that grows by a suffix goes out as an `append`. |
| [Input and Events](input.md) | Decodes keys (legacy xterm, kitty `CSI u`, paste) and routes each event by its surface and node id to the handler on that node; the rest reach your loop. |
| [Flow control](operations.md#flow-control) | Keeps at most `credits` frames unacknowledged and folds every render made while waiting into one frame. |
| [Debugging](operations.md#debugging) | `ROVE_TSP_RECORD=<file>` records every message as JSONL for `surface-play`. |

Two helpers cover most CLIs: `print` (`show` in Python) draws a static view
in a `flow` surface that stays as command output, and `ask` shows a form and
returns the action that submits it with the form's `values`. `plain` renders
any view as plain text for the fallback.

Each SDK ships the same five examples: `table` (a directory listing with
`print`), `ask` (the form from the [session above](index.md#a-whole-session)),
`progress` (a streamed build log in a running card), `chat` (an inline
surface with a docked editor the program drives from keys) and `dashboard`
(a full-screen app in the sans face that puts the
[design guide](../guides/design.md)'s recipes together: a head row, a flat
stats strip, tabs over three views, each a full-width selectable table beside
a detail card holding the primary action, a confirm strip and key legend in
the dock, and live updates).

Outside Rove, `plain` writes every kind as text: a `button` as `[Label]`,
`stats` as `label: value (sub)` per tile, and table cells as their text (a
button cell `[Label]`, a sparkline as `▁▂▅` blocks).
