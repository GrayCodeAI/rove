# Rove SDK

Build for [Rove](https://graycodeai.com/rove): libraries for programs that draw
native UI in a terminal pane, and example plugins that extend Rove itself.

## Surface Protocol SDKs

A program describes its UI as a tree of nodes over the
[Rove Surface Protocol](https://docs.graycodeai.com/rove/protocol/index.html);
Rove lays it out, draws and animates it natively. Outside Rove the same
program prints plain text.

Before you build a UI, read
[Designing Views](https://docs.graycodeai.com/rove/guides/design.html): an app as
a page (a head row, a `stats` strip, `tabs` between views, a full-width
selectable `table` beside the selected item's `card`), which kind does which
job, the sans face for apps, and the mistakes that make a view look like a
web page. Every SDK's `dashboard` example follows it.

| Language | Path | Package |
| --- | --- | --- |
| Rust | [`rust/`](rust) | crate `rove-sdk` |
| Python | [`python/`](python) | `rove-sdk` |
| Go | [`go/rove/`](go/rove) | `github.com/GrayCodeAI/rove/sdk/go/rove` |
| TypeScript | [`typescript/`](typescript) | `@GrayCodeAI/rove` |

## Plugins

[`plugins/examples/`](plugins/examples) holds example plugins, one
installable folder each;
[`rove.d.luau`](../app/rove-plugins/types/rove.d.luau) is the API they
type-check against (`rove plugin types DIR` writes the one your Rove ships).
See the [plugin docs](https://docs.graycodeai.com/rove/).

```sh
rove plugin install github.com/GrayCodeAI/rove/sdk/plugins/examples/jsonx
```

[MIT](LICENSE).
