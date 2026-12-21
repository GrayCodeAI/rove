# rove native command runner — the source of truth for workspace commands.
# `just` or `just --list` shows every recipe; `just <recipe>` runs one.

set shell := ["bash", "-euo", "pipefail", "-c"]

# List available recipes.
default:
    @just --list

# ---------------------------------------------------------------------------
# Assets
# ---------------------------------------------------------------------------

# What the crates' tests and Rove's scenarios read (tools/oracle/native: svg-gfx's Chrome
# references).
test_assets := "lib app tools/oracle/native"

# Test fixtures, reference images and the docs' figures live on cdn.graycodeai.com by SHA-256, not in
# Git: tools/assets/manifest.tsv names them, .gitignore keeps them out. Builds need none of them
# (what they embed stays in Git); recipes that compile tests, play scenarios or build the docs
# depend on this, which only hashes the files when every one is in place.
# Fetch the assets missing or changed under the given paths (default: all), e.g. `just assets docs`.
[group('assets')]
assets *prefixes:
    python3 tools/assets/assets.py fetch {{ prefixes }}

# Add or change an asset: write the file, `python3 tools/assets/assets.py record PATH...`, upload,
# then commit tools/assets/manifest.tsv. Needs the `rove-cdn` rclone remote (R2 write access).
# Upload the recorded assets cdn.graycodeai.com lacks.
[group('assets')]
assets-upload:
    python3 tools/assets/assets.py upload

# ---------------------------------------------------------------------------
# Format & lint
# ---------------------------------------------------------------------------

# Every workspace member's Rust file on disk, tracked or new; rustfmt.toml's `ignore` skips
# fixtures and generated tables.
rust_sources := "git ls-files -co --exclude-standard -- 'lib/*.rs' 'app/*.rs' 'sdk/rust/*.rs' | grep -vxFf <(git ls-files -d)"

# rustfmt over batches of `rust_sources` on every core, each file on its own (`skip_children`:
# a file's `mod` children are in the list too). `cargo fmt` runs one rustfmt per crate root, in
# turn, on one core: 67 s against 5 s.
rustfmt := "xargs -P " + num_cpus() + " -n 32 rustfmt --config skip_children=true"

# Format every Rust source in place (hard tabs, see rustfmt.toml).
[group('format & lint')]
fmt:
    {{ rust_sources }} | {{ rustfmt }}

# Check formatting without writing (CI gate).
[group('format & lint')]
fmt-check:
    #!/usr/bin/env bash
    set -euo pipefail
    # The parallel pass only names the files that would change: diffs from
    # concurrent rustfmts would interleave. Parse errors are on stderr already.
    if ! files=$({{ rust_sources }} | {{ rustfmt }} --check -l); then
        if [[ -n $files ]]; then xargs rustfmt --check --config skip_children=true <<<"$files"; fi
        exit 1
    fi

# Shares ./target: clippy and check/build artifacts coexist without rebuilds;
# a separate target dir would only re-check every dependency.
# Lint with clippy.
[group('format & lint')]
clippy: (assets test_assets)
    cargo clippy --workspace --all-targets --locked

# Lint changed packages and their dependents, e.g. `just clippy-changed origin/main`.
[group('format & lint')]
clippy-changed base="HEAD": (_changed "clippy" base)

# Check Rust formatting and run clippy (CI's gate). `bun run lint` covers the
# SDK's TypeScript and the stylesheets.
[group('format & lint')]
lint: fmt-check clippy

# ---------------------------------------------------------------------------
# Build & check
# ---------------------------------------------------------------------------

# Typecheck the whole workspace.
[group('build & check')]
check: (assets test_assets)
    cargo check --workspace --all-targets --locked

# Lint the workspace for Windows (x86_64-pc-windows-msvc) without a Windows toolchain.
[group('build & check')]
check-windows: (assets test_assets)
    cargo clippy --workspace --all-targets --locked --target x86_64-pc-windows-msvc

# Lint the workspace for macOS (aarch64-apple-darwin) from any host (off a Mac: the macOS SDK at $SDKROOT or $ROVE_MACOS_SDK, clang and llvm-ar).
[group('build & check')]
check-macos: (assets test_assets)
    #!/usr/bin/env bash
    set -euo pipefail
    # On the target itself this is `just clippy`: a --target build would keep
    # its own directory under target/ and check every dependency again.
    if [[ $(uname -s) == Darwin && $(uname -m) == arm64 ]]; then
        exec cargo clippy --workspace --all-targets --locked
    fi
    sdk=${SDKROOT:-${ROVE_MACOS_SDK:-}}
    if [[ -z $sdk || ! -d $sdk ]]; then
        echo "check-macos: set SDKROOT or ROVE_MACOS_SDK to a macOS SDK (tools/build/package-rove.sh pins the one CI uses)" >&2
        exit 1
    fi
    rustup target add aarch64-apple-darwin
    # As package-rove.sh's macOS legs: the C and C++ the build scripts hold
    # (ring, zstd-sys, Luau, ...) compile with clang for the target, and
    # cc-rs takes the SDK from SDKROOT instead of asking xcrun for it.
    # Checking links nothing, so no linker is set.
    SDKROOT=$sdk CC_aarch64_apple_darwin=clang CXX_aarch64_apple_darwin=clang++ AR_aarch64_apple_darwin=llvm-ar \
        cargo clippy --workspace --all-targets --locked --target aarch64-apple-darwin

# Typecheck Rove's Linux (Wayland and X11) client from any host (C deps need a Linux C toolchain: see tools/linux).
[group('build & check')]
check-linux: (assets test_assets)
    cargo check -p rove-platform -p rove-gfx -p rove-window -p rove --all-targets --target x86_64-unknown-linux-gnu

# Build Rove in a Linux container, shoot goldens headless and a two-tab window on a headless Weston, then check the X11 client on Xvfb + Openbox (PASS/FAIL in x11-checks.txt), into target/linux-verify. Options: --wayland-only, --x11-only, OUT_DIR.
[group('build & check')]
linux-verify *args: (assets test_assets)
    tools/linux/verify.sh {{ args }}

# Typecheck a single crate, e.g. `just check-pkg rove`.
[group('build & check')]
check-pkg pkg: (assets test_assets)
    cargo check -p {{ pkg }} --all-targets --locked

# Report lib/app boundary violations (lib/ crates depending on app/ ones, app names in lib/ sources). Options: --strict, --json.
[group('build & check')]
boundary *args:
    uv run tools/framework-boundary.py {{ args }}

# ---------------------------------------------------------------------------
# Test
# ---------------------------------------------------------------------------

# Run every workspace test (nextest + doctests).
[group('test')]
test: (assets test_assets) && doctest
    # --tests keeps unit and integration tests without linking ordinary examples
    # (including Rove's remote_bench). Clippy checks them with --all-targets.
    cargo nextest run --workspace --tests --locked --no-tests=pass

# Run tests for a single crate, e.g. `just test-pkg rove-term`.
[group('test')]
test-pkg pkg: (assets test_assets) && (doctest pkg)
    cargo nextest run -p {{ pkg }} --tests --locked --no-tests=pass

# Exercise the renderer and shader compiler on native Windows.
[windows]
[group('test')]
test-windows-gpu:
    # Git Bash on Windows does not guarantee a python3.exe on PATH.
    python3() { uv run --no-project python "$@"; }; export -f python3; just assets lib tools/oracle/native
    # Compile shared FXC stages once before separate test processes start drawing.
    export ROVE_GPU_API=d3d11 ROVE_GFX_TEST_SHADER_CACHE="$(pwd -W)/target/test-shaders"; \
        cargo nextest run --profile ci -p rove-gfx -p rove-svg-gfx --tests --locked --success-output final -E 'test(=renderer::tests::every_renderer_pipeline_builds_on_the_active_backend)' && \
        cargo nextest run --profile ci -p rove-gfx -p rove-svg-gfx --tests --locked -E 'not test(=renderer::tests::every_renderer_pipeline_builds_on_the_active_backend)'

# Run nextest and doctests for changed packages and their dependents, against HEAD by default.
[group('test')]
test-changed base="HEAD": (_changed "test" base)

[private]
[positional-arguments]
_changed mode base:
    #!/usr/bin/env bash
    set -euo pipefail
    mode=$1 base=$2
    selected=$(uv run tools/build/changed-packages.py "$base")
    if [[ -z $selected ]]; then
        printf 'No workspace changes since %s.\n' "$base"
        exit 0
    fi
    if [[ $selected == all ]]; then
        exec "{{ just_executable() }}" "$mode"
    fi
    "{{ just_executable() }}" assets {{ test_assets }}

    packages=()
    flags=()
    while IFS= read -r pkg; do
        packages+=("$pkg")
        flags+=(-p "$pkg")
    done <<< "$selected"
    printf 'Affected packages: %s\n' "${packages[*]}"
    if [[ $mode == clippy ]]; then
        exec cargo clippy "${flags[@]}" --all-targets --locked
    fi
    cargo nextest run "${flags[@]}" --tests --locked --no-tests=pass
    exec "{{ just_executable() }}" doctest "${packages[@]}"

# Fuzz Rust patch decoding or generation with ASan (apply, roundtrip).
[group('test')]
fuzz-hpatch-rust target="apply" seconds="60":
    mkdir -p lib/hpatch/fuzz/corpus/{{ target }}
    ASAN_OPTIONS="${ASAN_OPTIONS:-}:allocator_may_return_null=1" cango fuzz run {{ target }} --fuzz-dir lib/hpatch/fuzz lib/hpatch/fuzz/corpus/{{ target }} lib/hpatch/fuzz/seeds/{{ target }} -- -max_total_time={{ seconds }} -timeout=10 -rss_limit_mb=2048 -max_len=1048576

# Run the Rove Surface Protocol SDKs' suites (sdk/{rust,python,go,typescript}).
[group('test')]
sdk-test: (test-pkg "rove-sdk")
    cd sdk/python && uv run pytest -q
    cd sdk/go/rove && go test ./...
    cd sdk/typescript && bun test

# Doctests, which nextest skips. cargo rejects `--doc` for a selection without
# library targets, so bin-only selections run none.
[private]
[positional-arguments]
doctest *packages:
    #!/usr/bin/env bash
    set -euo pipefail
    if (( $# == 0 )); then
        exec cargo test --doc --workspace --locked
    fi
    selected=$(cargo metadata --no-deps --format-version 1 --locked | jq -r --args \
        '$ARGS.positional as $packages | .packages[] | select(any(.targets[]; .doctest)) |
         .name | select(. as $name | $packages | index($name))' "$@")
    if [[ -z $selected ]]; then exit 0; fi
    set --
    while IFS= read -r pkg; do set -- "$@" -p "$pkg"; done <<< "$selected"
    exec cargo test --doc "$@" --locked

# ---------------------------------------------------------------------------
# Clawdi
# ---------------------------------------------------------------------------

# Render Clawdi's goldens (app/rove-clawdi/goldens/<name>.txt; all without scenarios) into
# `CLAWDI_SHOT_OUT` (default target/shots/clawdi), e.g. `just clawdi-shots pet-agents`.
[group('clawdi')]
clawdi-shots *scenarios:
    cargo run -p rove-clawdi --locked --example goldens -- shot {{ scenarios }} --out {{ absolute_path(env("CLAWDI_SHOT_OUT", "target/shots/clawdi")) }}

# Preview a reaction on the running desktop pet from a Rove pane. No arguments plays the reel.
[group('clawdi')]
[positional-arguments]
clawdi-demo *args:
    rove ctl clawdi demo "${@:-all}"

# ---------------------------------------------------------------------------
# Rove
# ---------------------------------------------------------------------------

# What a release build of Rove adds to a dev one: Luau's native code generator for plugins
# (`luau-jit`), as tools/build/package-rove.sh ships it.
rove_release := "--release --locked --features luau-jit"

# Extra flags pass through, e.g. `just rove . --control 0` for the automation endpoint.
# Open Rove, the multiplexing terminal, with one tab in `dir` (default: the cwd).
[group('rove')]
rove dir=invocation_directory() *flags:
    cargo run -p rove {{ rove_release }} -- {{ dir }} {{ flags }}

# Build Rove (release, the menu bar icon's `rove-tray` as its helper app) as a dev bundle and install
# it as /Applications/Rove.app, replacing the one there, then restart a running Rove into it (`rove
# restart`: every window opens again, and the session daemon becomes the new build in place, every
# program running on). Signed as `MACOS_SIGN_IDENTITY`, default your `Apple Development`
# certificate (`security find-identity -v -p codesigning`): macOS keys privacy grants
# (Accessibility, Screen Recording, …) and keychain access to a signer, which outlives a rebuild,
# but to an ad-hoc signature's hash, which does not.
# `MACOS_SIGN_IDENTITY=-` signs ad hoc (secrets then live in files, not the keychain). It carries no
# build commit, so it never updates itself from build.graycodeai.com.
# `just rove-install prebuilt` skips the build and installs the binaries already in the target dir.
[group('rove')]
[macos]
rove-install prebuilt="": (_rove-bundle-install prebuilt)
    /Applications/Rove.app/Contents/MacOS/rove restart

# `rove-install` without the restart: a running Rove keeps the build it has until you restart it
# yourself (`rove restart`), or quit and reopen it.
[group('rove')]
[macos]
rove-install-defer prebuilt="": (_rove-bundle-install prebuilt)

# Build, sign and install /Applications/Rove.app; shared by `rove-install` and `rove-install-defer`.
# `prebuilt` set to `prebuilt` installs the binaries already in the target dir, with no `cargo build`.
[private]
[macos]
_rove-bundle-install prebuilt="":
    #!/usr/bin/env bash
    set -euo pipefail
    release=${CARGO_TARGET_DIR:-target}/release
    if [ "{{ prebuilt }}" != prebuilt ]; then
        cargo build -p rove -p rove-tray {{ rove_release }}
    fi
    for binary in rove rove-tray; do
        if [ ! -x "$release/$binary" ]; then
            echo "no $release/$binary: build it first or drop the 'prebuilt' argument" >&2
            exit 1
        fi
    done
    stage=$(mktemp -d)
    trap 'rm -rf "$stage"' EXIT
    "$release/rove" bundle --helper "$release/rove-tray" --out "$stage"
    codesign --force --deep --sign "${MACOS_SIGN_IDENTITY:-Apple Development}" \
        --entitlements app/rove/assets/macos-entitlements.plist "$stage/Rove.app"
    rm -rf /Applications/Rove.app
    ditto "$stage/Rove.app" /Applications/Rove.app
    echo "installed /Applications/Rove.app"

# Scenarios (app/rove/goldens/<name>.txt) default to a standard set; shells start in `ROVE_SHOT_DIR`
# (default: the cwd), captures go to `ROVE_SHOT_OUT` (default: target/shots/rove), e.g.
# `just rove-shots split find --theme dark`.
[group('rove')]
rove-shots *scenarios: (assets test_assets)
    cargo run -p rove --locked -- shot {{ scenarios }} --dir {{ env("ROVE_SHOT_DIR", invocation_directory()) }} --out {{ absolute_path(env("ROVE_SHOT_OUT", "target/shots/rove")) }}

# Smoke an existing Rove binary or unpacked package through fresh launch and session restore. Optional arguments: PACKAGE [LOG_DIRECTORY].
[group('rove')]
[positional-arguments]
smoke *args:
    bun tools/smoke/launch.ts "$@"

# Render the DevTools goldens (lib/devtools/goldens/<name>.txt; all without scenarios) with Rove into
# `DEVTOOLS_SHOT_OUT` (default target/shots/devtools), e.g. `just devtools-shots devtools-elements`.
[group('rove')]
devtools-shots *scenarios:
    cargo run -p rove --locked -- shot {{ if scenarios == "" { "lib/devtools/goldens" } else { replace_regex(scenarios, '(\S+)', 'lib/devtools/goldens/${1}.txt') } }} --dir {{ env("ROVE_SHOT_DIR", invocation_directory()) }} --out {{ absolute_path(env("DEVTOOLS_SHOT_OUT", "target/shots/devtools")) }}

# Touch audit of Rove's goldens on an iPhone (390×844 at 3×, the phone shell): every shot gets
# `<shot>.touch.png` outlining covered, cut-off, tiny and invisible controls, colliding and tiny text;
# `target/audit/rove-phone/touch.txt` ranks them. No scenarios: every golden, e.g.
# `just rove-audit git-diff files-git --jobs 4`.
[group('rove')]
rove-audit *scenarios: (assets test_assets)
    cargo run -p rove {{ rove_release }} -- audit --size 390x844@3 --theme dark --prelude app/rove/audit/phone.txt --dir {{ env("ROVE_SHOT_DIR", invocation_directory()) }} --out {{ absolute_path("target/audit/rove-phone") }} {{ scenarios }}

# Benchmark Rove's VT core (rove-term's `examples/bench.rs`) against Ghostty's `ghostty-bench` over
# the same generated corpora: MB/s per corpus and Rove's ratio (tools/rove/vt-bench.ts; Ghostty
# checkout in `GHOSTTY_SRC`, default /work/ghostty), e.g. `just rove-vt-bench --corpus ascii --save base`.
[group('rove')]
rove-vt-bench *args:
    cargo build --release --locked -p rove-term --features bench --example bench
    bun tools/rove/vt-bench.ts {{ args }}

# Benchmark Rove against Ghostty, kitty and iTerm2 as apps (`--apps ghostty,kitty,iterm2` picks
# them), each in a window on the same grid: CPU and GPU time while the vt-bench corpora stream in
# (`stream`), and over one omp turn with omp's ANSI renderer in each and the Rove Surface Protocol
# in Rove, with the bytes omp sent and read (`omp`). iTerm2 must not be running: its preferences
# are set aside and put back. See tools/rove/window-bench.ts, e.g.
# `just rove-window-bench stream --corpus ascii,gitlog --apps kitty`.
[group('rove')]
rove-window-bench scenario *args:
    cargo build -p rove {{ rove_release }}
    bun tools/rove/window-bench.ts {{ scenario }} {{ args }}

# Film Rove and Ghostty side by side running `time cat` on the same `mixed` corpus at once, on the
# second display (tools/rove/race-video.ts), e.g. `just rove-race-video --size 64`.
[group('rove')]
rove-race-video *args:
    cargo build -p rove {{ rove_release }}
    bun tools/rove/race-video.ts {{ args }}

# Film a time-lapse of real omp sessions answering side by side in Rove: record each session file's
# last turn, then film them (tools/rove/timelapse-video.ts), e.g.
# `just rove-timelapse-video record ~/.omp/agent/sessions/…/a.jsonl …/b.jsonl`, then
# `just rove-timelapse-video film --seconds 16`.
[group('rove')]
rove-timelapse-video *args:
    cargo build -p rove {{ rove_release }}
    bun tools/rove/timelapse-video.ts {{ args }}

# Film Rove's feature showcase: one fix followed from omp's TUI to a pushed tag, in takes scripted
# on a beat grid and cut as lit slabs to a score made from the same beats
# (lib/film/examples/launch-video/film.lua), e.g. `just rove-showcase-video`, a quick look with
# `just rove-showcase-video --draft`, or one take laid out flat: `just rove-showcase-video take agent --sheet`.
[group('rove')]
rove-showcase-video *args:
    cargo build -p rove {{ rove_release }}
    target/release/rove film --run lib/film/examples/launch-video/film.lua {{ args }}

# Fuzz editing Markdown in Rendered mode on a headless Rove (debug build): random typing, editing
# keys, clicks and Source/Rendered switches; every panic, hang or crash is minimized into a
# replayable scenario under target/md-fuzz (tools/rove/md-fuzz.ts), e.g.
# `just rove-md-fuzz --sessions 200 --seed 1` or `just rove-md-fuzz --replay target/md-fuzz/<file>.txt`.
[group('rove')]
rove-md-fuzz *args:
    cargo build -p rove --locked
    bun tools/rove/md-fuzz.ts {{ args }}

# Serve the Rove plugin SDK docs (docs, an mdBook) with live reload.
[group('rove')]
rove-sdk-docs: (assets "docs")
    mdbook serve docs

# Render TSP views written as HTML + CSS, or `.tsp` transcripts, exactly as Rove draws them, to
# light and dark PNGs (`just rove-render --help` for the input language).
[group('rove')]
rove-render *args:
    cargo run -p rove-surface --example surface-render --locked -- {{ args }}

# Re-render the SDK book's figures, docs/figures/*.{html,tsp} → docs/src/figures/*.png
# (all of them, or the given sources).
[group('rove')]
rove-sdk-figures *files:
    #!/usr/bin/env bash
    set -euo pipefail
    shopt -s nullglob
    files=({{ files }})
    [ ${#files[@]} -gt 0 ] || files=(docs/figures/*.html docs/figures/*.tsp)
    cargo run -p rove-surface --example surface-render --locked -- --out docs/src/figures "${files[@]}"

# Build the published Rove plugin SDK site (docs.graycodeai.com/rove/, deployed by the platform
# repo's `deploy/publish.py docs`) into `out`: the docs mdBook with each page's Markdown beside its HTML
# (`<page>.md`, for agents).
[group('rove')]
rove-sdk-site out="target/rove-sdk-site": (assets "docs")
    #!/usr/bin/env bash
    set -euo pipefail
    out={{ quote(absolute_path(out)) }}
    book=$(mktemp -d)
    trap 'rm -rf "$book"' EXIT
    mdbook build docs --dest-dir "$book"
    rm -rf "$out"
    mkdir -p "$out"
    cp -R "$book/html/." "$book/markdown/." "$out/"

# Re-vendor omp's built-in themes into app/rove/themes/omp.json from the pi checkout
# (`OMP_SRC`, default /work/pi).
[group('rove')]
rove-omp-themes:
    bun tools/rove/omp-themes.ts

# Re-import the file and folder icons (lib/icons/svg/mi-*.svg and the names they go by,
# lib/icons/src/files/table.rs) from a VS Code icon theme extension (default: the newest
# Celestial Icons in ~/.vscode/extensions) and VS Code's built-in language associations.
[group('housekeeping')]
file-icons *args:
    bun tools/icons/file-icons.ts {{ args }}

# Re-record omp's TSP fixtures (app/rove/goldens/fixtures/<name>.jsonl: omp-tools, omp-picker-tree,
# omp-app-git, omp-chat; default all) from the omp on PATH, driven in a headless Rove against a
# scripted local model. omp-chat resumes the session file in `OMP_CHAT_SESSION`, e.g.
# `OMP_CHAT_SESSION=~/.omp/agent/sessions/…/x.jsonl just rove-omp-fixtures omp-chat`.
[group('rove')]
rove-omp-fixtures *names:
    cargo build -p rove --locked
    bun tools/rove/record-omp.ts {{ names }}

# Benchmark Rove's frames over a recorded session ($ROVE_BENCH/session: `rove record` of 19 panes
# in 6 tabs, omp chats streaming, tab switches and scrolls, replayed headless with its input);
# `--scenario $ROVE_BENCH/omp/bench.txt` plays a dozen recorded omp sessions on a seeded walk
# instead. The recordings are private: ROVE_BENCH defaults to ../rove-wip/bench/rove.
# tools/rove/omp-bench.ts records and regenerates them. Headless by default; `--live` in a window.
[group('rove')]
rove-omp-bench *args:
    cargo build -p rove {{ rove_release }}
    bun tools/rove/omp-bench.ts run {{ args }}

# Benchmark a remote session over a phone-like link: a real `rove remote serve --user` with its own
# daemon, a dozen panes (omp surfaces, MB of scrollback, shells, a cat pane typed into), reached
# through a shaped UDP proxy (`default`: 5/2 Mbit/s, 40 ms, 1 s buffer; `bad`: 1.5/0.5 Mbit/s,
# 80 ms, 2 s; `all`): load and reconnect times, bytes, echo (app/rove/examples/remote_bench.rs;
# its omp surfaces from $ROVE_BENCH/omp, default ../rove-wip/bench/rove),
# e.g. `just remote-bench all` or `just remote-bench --down 10 --delay 20`.
[group('rove')]
remote-bench *args:
    cargo build -p rove --locked --bin rove --example remote_bench
    target/debug/examples/remote_bench {{ args }}

# Re-render Rove's app icon (app/rove/assets/icon) from its art (rove.svg, rove-small.svg for
# 16–32 px, rove-full.svg, web/favicon.svg): png/rove-N.png, rove.icns, rove.ico, web/ and ios/;
# and the tray's 36 px template mark (app/rove/assets/tray.png) from the rove icon.
[group('rove')]
rove-icons:
    cargo run -p rove-window --example app-icon --locked -- app/rove/assets/icon rove
    cargo run -p rove-window --example mask --locked -- app/rove-icons/svg/rove.svg 36 app/rove/assets/tray.png

# ---------------------------------------------------------------------------
# UI bench
# ---------------------------------------------------------------------------

# Release-build the four ui-bench apps (bench/perf: RoveKit, GPUI, Rune, Electron) on Linux.
# The environment overrides outrank a machine's ~/.cargo/config.toml (xeon's sets release
# `lto = false` and `incremental = true`), so the Rust apps build with thin LTO and no incremental;
# the repo's .cargo/config.toml adds force-frame-pointers to all three.
[group('bench')]
[linux]
ui-bench-build:
    cd bench && CARGO_PROFILE_RELEASE_LTO=thin CARGO_INCREMENTAL=0 cargo build --release
    cd bench/perf/gpui && ./unthrottle.sh && CARGO_PROFILE_RELEASE_LTO=thin CARGO_INCREMENTAL=0 cargo build --release
    cd bench/perf/rune && CARGO_PROFILE_RELEASE_LTO=thin CARGO_INCREMENTAL=0 cargo build --release
    cd bench/perf/electron && bun install --frozen-lockfile

# Benchmark RoveKit against Electron, GPUI and Rune on the same pages (bench/perf/SPEC.md): launch
# time, memory, CPU and frame pacing of each app's whole process tree, on the NVIDIA GPU under a
# headless 60 Hz Xorg (`--display xvfb` for software rendering). Writes
# bench/perf/results/<date>-<host>-<display>.{json,md}; methodology in bench/perf/README.md.
# Run on the Linux bench box after bench/perf/sync.sh, e.g. `just ui-bench --cases startup`.
[group('bench')]
[linux]
ui-bench *args: ui-bench-build
    bun bench/perf/bench.ts {{ args }}

# Release-build the four ui-bench apps on macOS: the same profile overrides as on Linux (this
# Mac's ~/.cargo/config.toml also overrides release lto and incremental), for GPUI a DEVELOPER_DIR
# at Xcode, whose Metal compiler its build script needs (Command Line Tools have none), and for Rune
# its pinned sources with bench/perf/rune/unthrottle.patch (macOS only; Linux builds pristine).
[group('bench')]
[macos]
ui-bench-build:
    cd bench && CARGO_PROFILE_RELEASE_LTO=thin CARGO_INCREMENTAL=0 cargo build --release
    cd bench/perf/gpui && ./unthrottle.sh && DEVELOPER_DIR="${DEVELOPER_DIR:-/Applications/Xcode.app/Contents/Developer}" CARGO_PROFILE_RELEASE_LTO=thin CARGO_INCREMENTAL=0 cargo build --release
    cd bench/perf/rune && ./unthrottle.sh && CARGO_PROFILE_RELEASE_LTO=thin CARGO_INCREMENTAL=0 cargo build --release --config target/patched/config.toml
    cd bench/perf/electron && bun install --frozen-lockfile

# Benchmark RoveKit against Electron, GPUI and Rune on this Mac (bench/perf/SPEC.md): each app opens
# 1280x800 at scale 1 on the main display and paces to its refresh; the harness samples each app's
# process tree through libSystem. Windows appear on screen: leave the machine alone while it runs.
# Writes bench/perf/results/<date>-<host>-macos.{json,md}; methodology in bench/perf/README.md.
[group('bench')]
[macos]
ui-bench *args: ui-bench-build
    bun bench/perf/bench.ts {{ args }}

# Tokens an LLM agent (pi's omp, from ../pi) spends building the same designs (a still dashboard, an
# animation) in RoveKit, Electron and GPUI (bench/friend/README.md), e.g.
# `just ui-agent-bench --model anthropic/claude-sonnet-5-5 --tasks motion`.
# Writes bench/friend/results/<label>/{result.json,report.md}. macOS only (GPUI's offscreen shot).
[group('bench')]
[macos]
ui-agent-bench *args:
    bun bench/friend/bench.ts {{ args }}

# Delete the benchmarks' build outputs, all rebuilt on the next run: bench/'s, GPUI's and
# Rune's target/ (the unthrottle-patched sources with them), Electron's node_modules/, and
# ui-agent-bench's cache (its Cargo build dir, RoveKit snapshot, templates and installs).
# Results stay.
[group('bench')]
clean-bench:
    rm -rf bench/target bench/perf/gpui/target bench/perf/rune/target bench/perf/electron/node_modules
    rm -rf "$HOME/.cache/ui-agent-bench"

# ---------------------------------------------------------------------------
# Web
# ---------------------------------------------------------------------------

# Build Rove's web client (`rove-web`), its page, web manifest and icons
# (app/rove/assets/icon/web) into target/rove-web, which
# `rove web serve` serves (open the address it prints; needs a WebGPU browser).
[group('web')]
rove-web:
    wasm-pack build app/rove-web --profile wasm-player --target web --no-pack --out-name rove_rove_web --out-dir ../../target/rove-web/pkg
    cp app/rove-web/index.html app/rove-web/manifest.webmanifest app/rove-web/bootstrap.js app/rove-web/bootstrap.json app/rove/assets/icon/web/* target/rove-web/

# Build Rove's pane player (`rove-player`: `.ompcast` v2 recordings
# on a WebGPU canvas; the live clip viewer serves it) into target/rove-player/pkg.
[group('web')]
rove-player:
    wasm-pack build app/rove-player --profile wasm-player --target web --no-pack --out-name rove_player --out-dir ../../target/rove-player/pkg

# Bundle Twemoji for every platform and rebuild the web's Inter and DejaVu Sans text fallbacks.
[group('web')]
web-fonts:
    uv run lib/theme-geist/tools/web-fonts.py

# Typecheck Rove's web client for wasm32 (the rove library and its web entry).
[group('web')]
check-rove-web:
    cargo check -p rove-web -p rove --lib --locked --target wasm32-unknown-unknown

# ---------------------------------------------------------------------------
# iOS
# ---------------------------------------------------------------------------

# Build Rove.app for an iOS device into target/ios/device (signed with ROVE_IOS_IDENTITY + ROVE_IOS_PROFILE).
[group('ios')]
rove-ios *args:
    tools/ios/build.sh device {{ args }}

# ROVE_IOS_IDENTITY defaults to Can's development certificate. Each ROVE_IOS_PROFILE* defaults to
# the newest of Xcode's `iOS Team Provisioning Profile: <bundle id>` for its bundle, which
# `rove-ios-profiles` makes and which grant push, the app group and the extensions. Without the
# app's, the app is signed with Xcode's `iOS Team Provisioning Profile: *` (regenerated, under a new
# file name, whenever Xcode registers a device), which grants neither push nor the app group;
# build.sh leaves out each extension without a profile. args go to build.sh. Prints cargo's
# `Finished` line, build.sh's warnings and the app path, or on failure the compiler errors (else the
# log's last 20 lines: actool, codesign, …). A locked login keychain (as over SSH, where codesign
# can't ask for it and fails with errSecInternalComponent) is unlocked first, asking for its password.
# Build a signed Rove.app for an iOS device and verify its signature (`signed-ok`), e.g. `just rove-ios-signed --release`.
[group('ios')]
rove-ios-signed *args:
    #!/usr/bin/env bash
    set -euo pipefail
    export ROVE_IOS_IDENTITY="${ROVE_IOS_IDENTITY:-86C0142AEA0EEC36A960B468125EBA61C1C3CCDF}"
    # Name<TAB>file of each profile in Xcode's directory, newest first.
    profiles=$(ls -t "$HOME/Library/Developer/Xcode/UserData/Provisioning Profiles/"*.mobileprovision |
        while IFS= read -r file; do
            printf '%s\t%s\n' "$(security cms -D -i "$file" 2>/dev/null | plutil -extract Name raw -o - -)" "$file"
        done)
    pick() { awk -F'\t' -v name="$1" '$1 == name { print $2; exit }' <<<"$profiles"; }
    if [[ -z ${ROVE_IOS_PROFILE:-} ]]; then
        ROVE_IOS_PROFILE=$(pick 'iOS Team Provisioning Profile: com.graycodeai.rove')
        if [[ -z $ROVE_IOS_PROFILE ]]; then
            echo "rove-ios-signed: no profile for com.graycodeai.rove (just rove-ios-profiles makes it):" \
                "signing with the team's wildcard one, without push" >&2
            ROVE_IOS_PROFILE=$(pick 'iOS Team Provisioning Profile: *')
        fi
    fi
    export ROVE_IOS_PROFILE="${ROVE_IOS_PROFILE:?no 'iOS Team Provisioning Profile: *' in Xcode}"
    export ROVE_IOS_PROFILE_NOTIFY="${ROVE_IOS_PROFILE_NOTIFY:-$(pick 'iOS Team Provisioning Profile: com.graycodeai.rove.RoveNotify')}"
    export ROVE_IOS_PROFILE_ACTIVITY="${ROVE_IOS_PROFILE_ACTIVITY:-$(pick 'iOS Team Provisioning Profile: com.graycodeai.rove.RoveActivity')}"
    export ROVE_IOS_PROFILE_SHARE="${ROVE_IOS_PROFILE_SHARE:-$(pick 'iOS Team Provisioning Profile: com.graycodeai.rove.RoveShare')}"
    if ! security show-keychain-info >/dev/null 2>&1; then
        security unlock-keychain
    fi
    log=$(mktemp)
    trap 'rm -f "$log"' EXIT
    if ! tools/ios/build.sh device {{ args }} >"$log" 2>&1; then
        grep -A1 '^error' "$log" || tail -n 20 "$log"
        exit 1
    fi
    grep -E 'Finished `|^build\.sh: |Rove.app$' "$log"
    codesign --verify --strict target/ios/device/Rove.app && echo signed-ok

# Make or renew, through Xcode's account, the development profiles `rove-ios-signed` signs with
# (push, app group, extensions); again after adding a device.
[group('ios')]
rove-ios-profiles:
    tools/ios/dev-profiles.sh

# DEVICE is a name or id from `xcrun devicectl list devices`, or `iphone`/`ipad`: the one paired
# device of that kind. Runs share target/ios/device/Rove.app, which each rebuilds from scratch, so
# concurrent ones (`rove-ipad-run` beside `rove-ios-run`) take turns: build, install and launch.
# Build a signed release Rove.app (`rove-ios-signed`), install it on DEVICE and launch it.
[group('ios')]
rove-ios-run device="iphone":
    mkdir -p target/ios
    lockf -k target/ios/device.lock "{{ just_executable() }}" _rove-ios-install '{{ device }}'

# rove-ios-run's work, under its lock.
[private]
_rove-ios-install device: (rove-ios-signed "--release")
    #!/usr/bin/env bash
    set -euo pipefail
    export DEVELOPER_DIR="${DEVELOPER_DIR:-/Applications/Xcode.app/Contents/Developer}"
    device='{{ device }}'
    if [[ $device == iphone || $device == ipad ]]; then
        json=$(mktemp)
        trap 'rm -f "$json"' EXIT
        xcrun devicectl list devices --quiet --json-output "$json"
        ids=$(jq -r --arg kind "$device" '.result.devices[] | select(.hardwareProperties.reality == "physical"
            and (.hardwareProperties.deviceType | ascii_downcase) == $kind
            and .connectionProperties.pairingState == "paired")
            | .hardwareProperties.udid' "$json")
        if [[ $(grep -c . <<<"$ids") != 1 ]]; then
            echo "rove-ios-run: pass DEVICE; paired $device devices: ${ids:-none}" >&2
            exit 1
        fi
        device=$ids
    fi
    app=target/ios/device/Rove.app
    xcrun devicectl device install app --quiet --device "$device" "$app"
    bundle=$(/usr/libexec/PlistBuddy -c 'Print :CFBundleIdentifier' "$app/Info.plist")
    xcrun devicectl device process launch --quiet --device "$device" --terminate-existing "$bundle"
    echo "launched $bundle on $device"

# Build a signed release Rove.app and run it on the one paired iPad (`rove-ios-run ipad`).
[group('ios')]
rove-ipad-run: (rove-ios-run "ipad")

# Build Rove.app for the simulator, install, launch it (args after `--` go to Rove) and screenshot.
[group('ios')]
rove-ios-sim *args:
    tools/ios/run-sim.sh {{ args }}

# ---------------------------------------------------------------------------
# Android
# ---------------------------------------------------------------------------

# Build target/android/Rove.apk (arm64; debug-signed unless ROVE_ANDROID_KEYSTORE is set), e.g. `just rove-android --release`.
[group('android')]
rove-android *args:
    tools/android/build.sh {{ args }}

# Build Rove.apk, boot an emulator (the first AVD), install, launch and screenshot to target/android/shot.png.
[group('android')]
rove-android-emu *args:
    tools/android/run-emu.sh {{ args }}

# Typecheck Rove for Android.
[group('android')]
check-rove-android:
    #!/usr/bin/env bash
    set -euo pipefail
    source tools/android/env.sh
    cargo check -p rove --locked --target aarch64-linux-android
    cargo check -p rove --locked --target x86_64-linux-android

# ---------------------------------------------------------------------------
# Housekeeping
# ---------------------------------------------------------------------------

# Translate new UI strings and repair broken ones in {lib,app}/**/locales/*.toml through the model proxy on :4000. Options: --dry-run, --langs de,fr, --files app/rove/, --seed (see tools/i18n/translate.py).
[group('housekeeping')]
translate *args:
    uv run tools/i18n/translate.py {{ args }}

alias i18n := translate

[group('housekeeping')]
clean:
    cargo clean

# Reproduce CI locally before pushing.
[group('housekeeping')]
ci: fmt-check clippy check-macos check-windows test
