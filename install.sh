#!/bin/sh
set -e

# Rove installer for macOS and Linux
# Usage: curl -fsSL https://graycodeai.com/rove.sh | sh
#        curl -fsSL https://graycodeai.com/rove.sh | sh -s -- --version 0.9.60
#        curl -fsSL https://graycodeai.com/rove.sh | sh -s -- --uninstall
#
# Options:
#   --version <version>  Install this release (0.9.60, v0.9.60 or rove-v0.9.60)
#                        instead of the newest stable one
#   --uninstall          Remove the Rove this script installs; Rove's settings,
#                        sessions and other data stay
#
# Installs the archive Rove updates itself from, where its updater keeps it
# current:
#   macOS  Rove.app in /Applications, or in ~/Applications when /Applications
#          is not writable (an existing Rove.app in either is replaced where it
#          is). Rove links the `rove` command at its first launch.
#   Linux  the package's rove/ folder as ~/.local/share/rove/build, beside the
#          data Rove keeps in ~/.local/share/rove (where `rove remote setup`
#          installs it too), linked as ~/.local/bin/rove; `rove register` then
#          adds Rove to the app menu.
#
# Environment:
#   ROVE_BUILD_URL    build service (default https://build.graycodeai.com)
#   ROVE_INSTALL_DIR  macOS: the folder for Rove.app; Linux: the folder Rove's
#                     files go in, a folder of its own
#   ROVE_BIN_DIR      Linux: where the `rove` link goes (default ~/.local/bin)
#
# Builds come from the build service and are checked against the sha256 and
# size in the release's signed manifest (openssl verifies the signature with
# the key Rove pins) before install.

BUILD_URL="${ROVE_BUILD_URL:-https://build.graycodeai.com}"
while [ "${BUILD_URL%/}" != "$BUILD_URL" ]; do
    BUILD_URL="${BUILD_URL%/}"
done

# Parse arguments
REQUESTED=""
UNINSTALL=""
while [ $# -gt 0 ]; do
    case "$1" in
        --version)
            shift
            if [ -z "$1" ]; then
                echo "Missing value for --version"
                exit 1
            fi
            REQUESTED="$1"
            shift
            ;;
        --version=*)
            REQUESTED="${1#*=}"
            if [ -z "$REQUESTED" ]; then
                echo "Missing value for --version"
                exit 1
            fi
            shift
            ;;
        --uninstall)
            UNINSTALL=1
            shift
            ;;
        -h|--help)
            echo "Usage: install.sh [--version <version>] [--uninstall]"
            echo "  --version <version>  install this release (e.g. 0.9.60) instead of the newest stable one"
            echo "  --uninstall          remove Rove; its settings and data stay"
            echo "Environment: ROVE_BUILD_URL, ROVE_INSTALL_DIR, ROVE_BIN_DIR (Linux)"
            exit 0
            ;;
        *)
            echo "Unknown option: $1"
            exit 1
            ;;
    esac
done

if [ -n "$UNINSTALL" ] && [ -n "$REQUESTED" ]; then
    echo "--uninstall does not combine with --version"
    exit 1
fi
if [ -n "$REQUESTED" ]; then
    REQUESTED="${REQUESTED#rove-}"
    REQUESTED="${REQUESTED#v}"
    if ! printf '%s\n' "$REQUESTED" | grep -Eq '^[0-9]+\.[0-9]+\.[0-9]+(-[0-9A-Za-z.-]+)?$'; then
        echo "--version takes a release version such as 0.9.60, got: $REQUESTED"
        exit 1
    fi
fi

# GrayCodeAI's release signing keys (SPKI PEM, one after another): the
# keys Rove pins, KEYS in app/rove/src/signed.rs. A rotation adds the new key
# there, here and in install.ps1.
ROVE_RELEASE_KEYS='-----BEGIN PUBLIC KEY-----
MIIBojANBgkqhkiG9w0BAQEFAAOCAY8AMIIBigKCAYEA2TicY6aI2WCeyXRkWzQi
GpiMU4R7kFR0bF2oj1zlZaG8zlftHHxmlAuJix+AUsalrkBKrJhmsjI3nr1c9aWb
vVhDJsiSh7z9u3BEoiGjgqFOp9XwkcCjKeG8MkkoMlWXLEsAk0XqeI3U+7j1CU+0
nKabtTHUM1yF/gh2MAOW1p/4Gi1JH+GaB+RR6u0WfxRDxvdNNlgeZ6GW/xGDn/9N
eEzFcf6ZH40E4NYrlxDsQrxJvX3Q6pwA47MH1k0cbzOMWp5JK/UC6wDDPtZoCgkS
KM3+qMdfOJS5J0CoALTRm4caW5iecqPB/CA+aTY+MM9iRGvcWbWndcUZnMr9Ux+1
K94E5/tVkTnCsPUwaYHEpB2tsXjfqLldV4XTeEzI1RXt0xf7cgdmDOyvze49ub6Q
DpC9u9oPwOa+sAeydeYpBuFPC9PL53xMtmrsfYCTo0OgJJaDdNxM1tLPf4BPxGoQ
c6riTAkyoC9llu8ohDNiAp5oZsvM+cAk/3QK/ZsLUD97AgMBAAE=
-----END PUBLIC KEY-----'

# Lowest version a latest install accepts, so a compromised build service
# cannot hand fresh installs an older (validly signed) release: the newest
# stable release when this installer was written. Raise it by hand. Versions
# asked for with --version only need a signed manifest, which Rove has from
# 0.9.51 (ROVE_FLOOR in app/rove/src/signed.rs).
ROVE_VERSION_FLOOR="0.9.60"

# The bundle identifier of Rove.app: the installer only ever replaces or
# removes a Rove.app that carries it.
BUNDLE_ID="com.graycodeai.rove"

fail() {
    echo "$1" >&2
    exit 1
}

# Whether version $1 is at least $2, comparing major.minor.patch numerically.
version_at_least() {
    old_ifs=$IFS
    IFS=.
    # shellcheck disable=SC2086 # split on dots on purpose
    set -- ${1%%[-+]*} ${2%%[-+]*}
    IFS=$old_ifs
    [ "$1" -gt "$4" ] && return 0
    [ "$1" -lt "$4" ] && return 1
    [ "$2" -gt "$5" ] && return 0
    [ "$2" -lt "$5" ] && return 1
    [ "$3" -ge "$6" ]
}

# The string value of field "$1" in the one-line JSON on stdin (last
# occurrence). Escaped quotes inside JSON strings never end in `"<key>"`, so
# string contents cannot fake a key.
json_string() {
    sed -n "s/.*\"$1\"[[:space:]]*:[[:space:]]*\"\([^\"]*\)\".*/\1/p"
}

# The members of the build service answer's top-level `file` object (the
# requested target's archive). `build.files[]` lists every file under the
# `files` key, which this never matches.
json_file_object() {
    sed -n 's/.*"file"[[:space:]]*:[[:space:]]*{\([^}]*\)}.*/\1/p'
}

# Hex sha256 of file "$1".
sha256_of() {
    if command -v sha256sum >/dev/null 2>&1; then
        sha256sum "$1" | cut -d ' ' -f 1
    else
        shasum -a 256 "$1" | cut -d ' ' -f 1
    fi
}

# Size in bytes of file "$1".
size_of() {
    wc -c < "$1" | tr -d ' '
}

# Downloads $1 into file $2, at most $3 bytes, retrying transient failures
# like the build service answer's download. Fails, with REFUSAL saying why,
# when the download fails or its body is empty or over $3 bytes.
fetch_capped() {
    # `head` caps what lands on disk even when the server sends no length.
    { curl -fsSL --retry 3 --connect-timeout 10 --max-time 60 "$1" 2> "$2.err" || : > "$2.failed"; } |
        head -c "$(($3 + 1))" > "$2"
    got=$(size_of "$2")
    if [ "$got" -le "$3" ] && [ -f "$2.failed" ]; then
        REFUSAL="its signed manifest couldn't be fetched: $(tail -n 1 "$2.err")"
        return 1
    fi
    if [ "$got" -eq 0 ] || [ "$got" -gt "$3" ]; then
        REFUSAL="its manifest or signature is empty or too large"
        return 1
    fi
}

# Sets SIGNED_SHA256 and SIGNED_SIZE to what the signed manifest of Rove $1
# lists for file $2 on target $3, with channel $4 required when non-empty.
# Downloads the manifest and its signature into directory $5 and checks the
# signature with openssl against ROVE_RELEASE_KEYS. Fails, with REFUSAL
# saying why (in the words of Rove's updater, app/rove/src/signed.rs), when
# anything does not match.
signed_file() {
    base="${BUILD_URL}/web/rove/$1"
    fetch_capped "${base}/rove-build-manifest.txt" "$5/manifest" 65536 || return 1
    fetch_capped "${base}/rove-build-manifest.txt.sig" "$5/signature" 1024 || return 1
    { printf 'rove.build-manifest.v1\n'; cat "$5/manifest"; } > "$5/message"
    # One PEM file per pinned key; any of them may have signed the manifest.
    printf '%s\n' "$ROVE_RELEASE_KEYS" | awk -v dir="$5" '
        /^-----BEGIN PUBLIC KEY-----$/ { n++; out = dir "/key" n ".pem" }
        out != "" { print > out }
        /^-----END PUBLIC KEY-----$/ { out = "" }
    '
    verified=""
    for key in "$5"/key*.pem; do
        if openssl dgst -sha256 -verify "$key" -signature "$5/signature" "$5/message" >/dev/null 2>&1; then
            verified=1
            break
        fi
    done
    if [ -z "$verified" ]; then
        REFUSAL="its manifest signature doesn't verify with Rove's release key"
        return 1
    fi
    # One `key value…` line each, LF-terminated (app/rove/src/signed.rs);
    # unknown keys are later additions and are skipped.
    product="" version="" channel="" sha="" size="" seen=""
    while IFS=' ' read -r key a b c d rest; do
        case "$key" in
            product | version | channel | source)
                case "$seen " in *" $key "*) REFUSAL="its manifest has a singleton twice"; return 1 ;; esac
                seen="$seen $key"
                ;;
        esac
        case "$key" in
            product) product=$a ;;
            version) version=$a ;;
            channel) channel=$a ;;
            file)
                if [ "$c" = "$3" ] && [ "$d" = "$2" ] && [ -z "$rest" ]; then
                    if [ -n "$sha" ]; then
                        REFUSAL="its manifest lists a file twice"
                        return 1
                    fi
                    sha=$a
                    size=$b
                fi
                ;;
        esac
    done < "$5/manifest"
    if [ "$product" != "rove" ] || [ "$version" != "$1" ]; then
        REFUSAL="its manifest is for ${product} ${version}, not rove $1"
        return 1
    fi
    if [ -n "$4" ] && [ "$channel" != "$4" ]; then
        REFUSAL="its manifest is for the ${channel} channel, not $4"
        return 1
    fi
    if [ -z "$sha" ]; then
        REFUSAL="its manifest lists no $2 for $3"
        return 1
    fi
    if ! printf '%s\n' "$sha" | grep -Eq '^[0-9a-f]{64}$' || ! printf '%s\n' "$size" | grep -Eq '^[0-9]+$'; then
        REFUSAL="its manifest lists an invalid file"
        return 1
    fi
    SIGNED_SHA256=$sha
    SIGNED_SIZE=$size
}

# Normalized host architecture (x86_64|arm64). On macOS this uses
# `sysctl hw.optional.arm64` so it stays correct inside a Rosetta session,
# where `uname -m` reports the translated x86_64.
host_arch() {
    if [ "$(uname -s)" = "Darwin" ]; then
        if [ "$(sysctl -in hw.optional.arm64 2>/dev/null || /usr/sbin/sysctl -in hw.optional.arm64 2>/dev/null)" = "1" ]; then
            echo "arm64"
        else
            echo "x86_64"
        fi
        return
    fi
    case "$(uname -m)" in
        x86_64|amd64) echo "x86_64" ;;
        aarch64|arm64) echo "arm64" ;;
        *) uname -m ;;
    esac
}

# Sets PLATFORM (macos|linux), TARGET (the build service's target) and
# ARCHIVE_EXT, or explains why this system has no Rove build.
detect_target() {
    os="$(uname -s)"
    case "$os" in
        Darwin) PLATFORM="macos" ;;
        Linux) PLATFORM="linux" ;;
        MINGW*|MSYS*|CYGWIN*)
            fail "On Windows, install Rove from PowerShell: irm https://graycodeai.com/rove.ps1 | iex"
            ;;
        *) fail "Rove has no build for $os; it runs on macOS, Linux and Windows (https://build.graycodeai.com/rove)" ;;
    esac
    arch="$(host_arch)"
    case "$arch" in
        x86_64|arm64) ;;
        *) fail "Rove has no $PLATFORM build for $arch; it runs on x86_64 and arm64" ;;
    esac
    if [ "$PLATFORM" = "macos" ]; then
        macos_major="$(sw_vers -productVersion 2>/dev/null | cut -d. -f1)"
        if [ -n "$macos_major" ] && [ "$macos_major" -lt 11 ]; then
            fail "Rove needs macOS 11 or newer (this is $(sw_vers -productVersion))"
        fi
        TARGET="macos-$arch"
        ARCHIVE_EXT="zip"
        return
    fi
    ARCHIVE_EXT="tar.gz"
    if [ -f /etc/alpine-release ] || { command -v ldd >/dev/null 2>&1 && ldd --version 2>&1 | grep -qi musl; }; then
        TARGET="linux-musl-$arch"
        return
    fi
    TARGET="linux-$arch"
    # The glibc build is linked on AlmaLinux 8 (tools/build/package-rove.sh).
    glibc="$(getconf GNU_LIBC_VERSION 2>/dev/null | sed -n 's/^glibc //p')"
    if [ -n "$glibc" ] && ! version_at_least "$glibc.0" "2.28.0"; then
        fail "Rove needs glibc 2.28 or newer (this system has $glibc)"
    fi
}

# Bundle identifier of the app bundle $1, empty when it has none.
bundle_id() {
    /usr/libexec/PlistBuddy -c 'Print :CFBundleIdentifier' "$1/Contents/Info.plist" 2>/dev/null || true
}

# True when $1 exists, including as a dangling symlink.
path_exists() {
    [ -e "$1" ] || [ -L "$1" ]
}

# Where Rove.app goes on macOS: ROVE_INSTALL_DIR, else the Applications folder
# an existing Rove.app is in, else /Applications when writable, else
# ~/Applications.
macos_install_dir() {
    if [ -n "${ROVE_INSTALL_DIR:-}" ]; then
        echo "$ROVE_INSTALL_DIR"
    elif [ -d /Applications/Rove.app ] && [ -w /Applications ]; then
        echo /Applications
    elif [ -d "$HOME/Applications/Rove.app" ]; then
        echo "$HOME/Applications"
    elif [ -w /Applications ]; then
        echo /Applications
    else
        echo "$HOME/Applications"
    fi
}

linux_install_dir() {
    echo "${ROVE_INSTALL_DIR:-$HOME/.local/share/rove/build}"
}

linux_bin_dir() {
    echo "${ROVE_BIN_DIR:-$HOME/.local/bin}"
}

# Resolves the build, downloads its archive into a staging folder made in $1
# (so moving it into place is a rename) and checks it against the signed
# manifest. Sets VERSION, STAGE and ARCHIVE.
fetch_archive() {
    for tool in curl openssl; do
        command -v "$tool" >/dev/null 2>&1 || fail "$tool is required to download and verify Rove; install it and re-run"
    done
    if ! command -v sha256sum >/dev/null 2>&1 && ! command -v shasum >/dev/null 2>&1; then
        fail "sha256sum or shasum is required to verify the download"
    fi

    if [ -n "$REQUESTED" ]; then
        echo "Fetching Rove ${REQUESTED} for ${TARGET}..."
        api_url="${BUILD_URL}/api/products/rove/versions/${REQUESTED}/${TARGET}"
    else
        echo "Fetching the latest Rove for ${TARGET}..."
        api_url="${BUILD_URL}/api/products/rove/latest/${TARGET}?channel=stable"
    fi
    if ! answer=$(curl -fsSL --connect-timeout 10 --max-time 60 --retry 3 "$api_url"); then
        fail "Failed to find a Rove build for ${TARGET} at ${api_url}"
    fi
    answer=$(printf '%s' "$answer" | tr -d '\r\n')
    VERSION=$(printf '%s\n' "$answer" | json_string version)
    name=$(printf '%s\n' "$answer" | json_file_object | json_string name)
    # Go's JSON encoder writes `&` in a presigned URL as \u0026.
    download_url=$(printf '%s\n' "$answer" | json_string download | sed 's/\\u0026/\&/g')
    if ! printf '%s\n' "$VERSION" | grep -Eq '^[0-9]+\.[0-9]+\.[0-9]+(-[0-9A-Za-z.-]+)?$' ||
        [ "$name" != "Rove-${VERSION}-${TARGET}.${ARCHIVE_EXT}" ] || [ -z "$download_url" ]; then
        fail "Unexpected answer from ${api_url}"
    fi
    if [ -n "$REQUESTED" ] && [ "$VERSION" != "$REQUESTED" ]; then
        fail "${api_url} answered version ${VERSION}, not ${REQUESTED}"
    fi
    if [ -z "$REQUESTED" ] && ! version_at_least "$VERSION" "$ROVE_VERSION_FLOOR"; then
        fail "${api_url} answered ${VERSION}, older than this installer accepts (${ROVE_VERSION_FLOOR}); refusing it"
    fi

    mkdir -p "$1"
    STAGE=$(mktemp -d "$1/.rove-install.XXXXXX")
    STAGE_PARENT="$1"
    # A failed first install leaves no empty folder behind.
    trap 'rm -rf "$STAGE"; rmdir "$STAGE_PARENT" 2>/dev/null || true' EXIT
    trap 'exit 1' INT TERM HUP

    # The build service is not trusted with the checksum: it comes from the
    # release's signed manifest. Latest installs only accept a stable build.
    channel=""
    [ -n "$REQUESTED" ] || channel="stable"
    mkdir "$STAGE/verify"
    if ! signed_file "$VERSION" "$name" "$TARGET" "$channel" "$STAGE/verify"; then
        fail "Rove ${VERSION} has no valid release signature for ${name}; refusing to install it: ${REFUSAL}"
    fi
    echo "Using Rove ${VERSION} (signature verified)"

    ARCHIVE="$STAGE/$name"
    echo "Downloading ${name} ($((SIGNED_SIZE / 1048576)) MB)..."
    curl -fSL --connect-timeout 10 --speed-limit 1024 --speed-time 30 --max-filesize "$SIGNED_SIZE" \
        --progress-bar "$download_url" -o "$ARCHIVE" || fail "Failed to download ${name}"
    actual_size=$(size_of "$ARCHIVE")
    [ "$actual_size" = "$SIGNED_SIZE" ] || fail "Size mismatch for ${name}: expected ${SIGNED_SIZE} bytes, got ${actual_size}"
    actual_sha=$(sha256_of "$ARCHIVE")
    [ "$actual_sha" = "$SIGNED_SHA256" ] || fail "Checksum mismatch for ${name}: expected ${SIGNED_SHA256}, got ${actual_sha}"
}

# Runs the unpacked executable $1 once, so a build that cannot start here
# never replaces a working Rove.
smoke_test() {
    if ! smoke=$("$1" --version 2>&1); then
        echo "Rove ${VERSION} was downloaded but cannot start here:" >&2
        printf '%s\n' "$smoke" | head -n 5 | sed 's/^/    /' >&2
        case "$TARGET" in
            linux-musl-*)
                echo "The musl build links libstdc++ and libgcc dynamically; install them (Alpine: apk add libstdc++ libgcc) and re-run." >&2
                ;;
        esac
        exit 1
    fi
}

install_macos() {
    dest="$(macos_install_dir)"
    app="$dest/Rove.app"
    if path_exists "$app" && [ "$(bundle_id "$app")" != "$BUNDLE_ID" ]; then
        fail "$app is not Rove ($BUNDLE_ID); move it away and re-run"
    fi
    fetch_archive "$dest"
    # ditto keeps the bundle's signature, extended attributes and links.
    ditto -x -k "$ARCHIVE" "$STAGE/unpacked" || fail "Couldn't unzip ${ARCHIVE##*/}"
    new="$STAGE/unpacked/Rove.app"
    [ -x "$new/Contents/MacOS/rove" ] && [ "$(bundle_id "$new")" = "$BUNDLE_ID" ] ||
        fail "${ARCHIVE##*/} holds no Rove.app"
    smoke_test "$new/Contents/MacOS/rove"

    # The old bundle is renamed aside under the hidden name Rove's updater
    # uses, so a Rove still running from it keeps its files and the next
    # updater start deletes it; otherwise it goes now.
    running=""
    aside=""
    if path_exists "$app"; then
        if pgrep -f "$app/Contents/" >/dev/null 2>&1; then
            running=1
        fi
        aside="$dest/.Rove.app.old-$(date +%s)"
        mv "$app" "$aside" || fail "Couldn't move the old $app aside"
    fi
    if ! mv "$new" "$app"; then
        [ -z "$aside" ] || mv "$aside" "$app"
        fail "Couldn't move Rove.app into $dest"
    fi
    if [ -n "$aside" ] && [ -z "$running" ]; then
        rm -rf "$aside"
    fi

    echo ""
    echo "✓ Installed Rove ${VERSION} as $app"
    if [ -n "$running" ]; then
        echo "Rove is running: quit and reopen it to use ${VERSION}."
    else
        echo "Open it from Applications, or run: open $(sh_quote "$app")"
    fi
    echo "Rove updates itself, and links the rove command where your shell finds it at its first launch."
}

install_linux() {
    dir="$(linux_install_dir)"
    bin="$(linux_bin_dir)"
    # The folder is Rove's own: the installer and Rove's updater replace and
    # delete what is in it.
    if [ -d "$dir" ] && [ ! -x "$dir/rove" ] && [ -n "$(ls -A "$dir")" ]; then
        fail "$dir holds files but no Rove; choose an empty folder (ROVE_INSTALL_DIR)"
    fi
    for tool in tar gzip; do
        command -v "$tool" >/dev/null 2>&1 || fail "$tool is required to unpack Rove; install it and re-run"
    done
    fetch_archive "$dir"
    mkdir "$STAGE/unpacked"
    tar -xzf "$ARCHIVE" -C "$STAGE/unpacked" || fail "Couldn't unpack ${ARCHIVE##*/}"
    [ -x "$STAGE/unpacked/rove/rove" ] || fail "${ARCHIVE##*/} holds no rove/rove"
    smoke_test "$STAGE/unpacked/rove/rove"

    # Each entry of the package's rove/ folder replaces the installed one the
    # way Rove's updater does: the old one renamed aside to .<name>.old-<stamp>
    # (running Rovers keep their files), the new one renamed into place.
    stamp="$(date +%s)"
    for entry in "$STAGE/unpacked/rove"/*; do
        entry_name="${entry##*/}"
        aside=""
        if path_exists "$dir/$entry_name"; then
            aside="$dir/.$entry_name.old-$stamp"
            mv "$dir/$entry_name" "$aside" || fail "Couldn't move the old $dir/$entry_name aside"
        fi
        if ! mv "$entry" "$dir/$entry_name"; then
            [ -z "$aside" ] || mv "$aside" "$dir/$entry_name"
            fail "Couldn't move $entry_name into $dir"
        fi
        [ -z "$aside" ] || rm -rf "$aside"
    done

    mkdir -p "$bin"
    linked=""
    if [ -L "$bin/rove" ] || ! path_exists "$bin/rove"; then
        ln -sfn "$dir/rove" "$bin/rove" && linked=1
    fi
    if [ -z "$linked" ]; then
        echo "$bin/rove exists and is not a link; left it as it is" >&2
    fi
    # The desktop entry, icons and handlers Rove also writes at each launch.
    if ! "$dir/rove" register >/dev/null 2>&1; then
        echo "Couldn't add Rove to the app menu now; Rove does at its first launch" >&2
    fi

    echo ""
    echo "✓ Installed Rove ${VERSION} in $dir"
    echo "Rove updates itself. Browser blocks need a web engine (optional): WPE WebKit 2.0"
    echo "(Debian/Ubuntu: libwpewebkit-2.0-1 libwpebackend-fdo-1.0-1; Fedora: wpewebkit"
    echo "wpebackend-fdo; Arch: wpewebkit) or WebKitGTK 4.1 (libwebkit2gtk-4.1-0)."
    if [ -n "$linked" ]; then
        case ":$PATH:" in
            *":$bin:"*) echo "Run 'rove' or open Rove from your app menu." ;;
            *) print_path_hint "$bin" ;;
        esac
    fi
}

# Print $1 in single quotes, so POSIX shells read it literally.
sh_quote() {
    printf "'%s'" "$(printf '%s' "$1" | sed "s/'/'\\\\''/g")"
}

# Print $1 in double quotes, so fish reads it literally. fish expands only $
# inside them and treats \ as an escape, so escape \, " and $.
fish_quote() {
    printf '"%s"' "$(printf '%s' "$1" | sed 's/[\\"$]/\\&/g')"
}

# Print path $1 for the user to paste: ~/<rest> when it is in the home
# directory and has no characters a shell treats specially, otherwise quoted
# with the quoting function $2.
display_path() {
    case "$1" in
        "$HOME"/*)
            rest="${1#"$HOME"/}"
            case "$rest" in
                *[!A-Za-z0-9._/+-]*) ;;
                *)
                    printf '%s/%s' "~" "$rest"
                    return
                    ;;
            esac
            ;;
    esac
    "$2" "$1"
}

# Tell the user that folder $1 is not on PATH and print one command, for their
# login shell, that adds it to the shell's startup file and loads it.
print_path_hint() {
    # The startup file each shell reads, and the command that loads it into
    # the current shell. fish needs no file: fish_add_path saves the change.
    rc_file=""
    load_cmd="source"
    case "$(basename "${SHELL:-sh}")" in
        zsh) rc_file="${ZDOTDIR:-$HOME}/.zshrc" ;;
        bash) rc_file="$HOME/.bashrc" ;;
        fish) ;;
        *)
            rc_file="$HOME/.profile"
            load_cmd="."
            ;;
    esac

    if [ -z "$rc_file" ]; then
        path_cmd="fish_add_path $(display_path "$1" fish_quote)"
    else
        # Write $HOME instead of the expanded home directory so the line stays
        # correct if the home directory moves. The startup file reads the path
        # inside double quotes, so escape the characters those quotes expand.
        case "$1" in
            "$HOME"/*) dir_base="\$HOME/" dir_rest="${1#"$HOME"/}" ;;
            *) dir_base="" dir_rest="$1" ;;
        esac
        dir_rest="$(printf '%s' "$dir_rest" | sed 's/[\\"$`]/\\&/g')"
        rc_line="export PATH=\"${dir_base}${dir_rest}:\$PATH\""
        # zsh's and dash's echo turn backslashes into escape sequences.
        case "$rc_line" in
            *\\*) write_cmd="printf '%s\\n'" ;;
            *) write_cmd="echo" ;;
        esac
        rc_shown="$(display_path "$rc_file" sh_quote)"
        path_cmd="${write_cmd} $(sh_quote "$rc_line") >> ${rc_shown} && ${load_cmd} ${rc_shown}"
    fi

    printf '\n%s is not in your PATH. To add it, run:\n\n' "$1"
    printf '  %s\n\n' "$path_cmd"
    echo "Then run 'rove', or open Rove from your app menu."
}

# Remove file or directory $1, saying so.
remove_path() {
    echo "Removing $1"
    rm -rf -- "$1"
}

# Remove each `rove` link in folders $2… that points into $1 (the install
# being removed).
remove_links_into() {
    target="$1"
    shift
    for link_dir in "$@"; do
        link="$link_dir/rove"
        [ -L "$link" ] || continue
        case "$(readlink "$link")" in
            "$target"/*) remove_path "$link" ;;
        esac
    done
}

uninstall_macos() {
    removed=""
    if [ -n "${ROVE_INSTALL_DIR:-}" ]; then
        set -- "$ROVE_INSTALL_DIR"
    else
        set -- /Applications "$HOME/Applications"
    fi
    for dest in "$@"; do
        app="$dest/Rove.app"
        for leftover in "$dest"/.Rove.app.old-* "$dest"/.rove-install.*; do
            path_exists "$leftover" && remove_path "$leftover"
        done
        path_exists "$app" || continue
        if [ "$(bundle_id "$app")" != "$BUNDLE_ID" ]; then
            echo "$app is not Rove ($BUNDLE_ID); left it"
            continue
        fi
        if pgrep -f "$app/Contents/" >/dev/null 2>&1; then
            echo "Rove is still running from $app; quit it (and its session daemon) to free its files."
        fi
        remove_path "$app" || fail "Couldn't remove $app"
        remove_links_into "$app" "$HOME/.local/bin" "$HOME/bin" /usr/local/bin /opt/homebrew/bin
        removed=1
    done
    if [ -n "$removed" ]; then
        echo ""
        echo "✓ Uninstalled Rove. Its settings, sessions and other data are kept."
    else
        echo "No Rove install found in $*."
    fi
}

uninstall_linux() {
    dir="$(linux_install_dir)"
    bin="$(linux_bin_dir)"
    # A link is another folder's install.
    if ! [ -x "$dir/rove" ] || [ -L "$dir/rove" ]; then
        echo "No Rove install found in $dir."
        return
    fi
    # Takes back the desktop entry, icons and handlers Rove registered.
    "$dir/rove" unregister >/dev/null 2>&1 || echo "Couldn't remove Rove's desktop entries; delete ~/.local/share/applications/com.graycodeai.rove*.desktop by hand" >&2
    remove_links_into "$dir" "$bin"
    # Only what the installer and Rove's updater put there: ROVE_INSTALL_DIR
    # may name a folder that holds other programs by now.
    for installed in rove LICENSE THIRD-PARTY-NOTICES.txt; do
        for entry in "$dir/$installed" "$dir/.$installed".old-* "$dir/.$installed".new-*; do
            if path_exists "$entry"; then remove_path "$entry"; fi
        done
    done
    for entry in "$dir"/.rove-install.* "$dir"/.rove-update-*; do
        if path_exists "$entry"; then remove_path "$entry"; fi
    done
    rmdir "$dir" 2>/dev/null || echo "Left $dir: it holds other files"
    echo ""
    echo "✓ Uninstalled Rove. Its settings, sessions and other data are kept."
}

detect_target
if [ -n "$UNINSTALL" ]; then
    if [ "$PLATFORM" = "macos" ]; then
        uninstall_macos
    else
        uninstall_linux
    fi
    exit 0
fi
if [ "$PLATFORM" = "macos" ]; then
    install_macos
else
    install_linux
fi
