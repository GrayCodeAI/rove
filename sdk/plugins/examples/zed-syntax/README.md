# zed-syntax

Teaches Rove a language: `.zed` files, `zed` code blocks in Markdown and
diffs of `.zed` files are highlighted with the grammar in
`syntaxes/zed.sublime-syntax`. A plugin that ships grammars needs no Luau:
`plugin.toml` lists them under `syntaxes`, and Rove loads them beside the
built-in ones while the plugin is on.

```toml
syntaxes = ["syntaxes/zed.sublime-syntax"]
```

An entry may also name a folder, whose `*.sublime-syntax` files all load.
Edits apply as they are saved: open `sample.zed`, change the grammar, and
the file re-highlights. Turning the plugin off in Preferences › Plugins
takes its grammars away.

## Install

```sh
rove plugin install github.com/GrayCodeAI/rove/sdk/plugins/examples/zed-syntax
```

or, to load a clone in place and reload on every save:

```sh
git clone --depth 1 --filter=blob:none --sparse https://github.com/GrayCodeAI/rove
git -C rove sparse-checkout set sdk
rove plugin link rove/sdk/plugins/examples/zed-syntax
```

Guide: <https://docs.graycodeai.com/rove/guides/syntaxes.html>.
