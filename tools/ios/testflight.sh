#!/usr/bin/env bash
# Builds Rove for iOS devices as App Store Connect takes it, packages the
# .ipa and, with --upload, uploads it, from where TestFlight hands it to
# testers once processed.
#
#   tools/ios/testflight.sh VERSION OUT_DIR [--upload | --unsigned]
#
# --unsigned packages a branch build without distribution credentials.
# The resulting .ipa cannot be uploaded to TestFlight.
#
#   ROVE_IOS_IDENTITY='Apple Distribution' ROVE_IOS_PROFILE=Rove.mobileprovision \
#     ROVE_IOS_PROFILE_NOTIFY=RoveNotify.mobileprovision \
#     ROVE_IOS_PROFILE_ACTIVITY=RoveActivity.mobileprovision \
#     ROVE_IOS_PROFILE_SHARE=RoveShare.mobileprovision \
#     ROVE_IOS_BUILD_NUMBER=412 tools/ios/testflight.sh 0.9.0 dist --upload
#
# tools/ios/build.sh builds the `ci` profile as package-rove.sh ships it, but
# without Luau's native code generator (iOS lets no app map executable
# memory), and signs it with ROVE_IOS_IDENTITY, an Apple Distribution
# identity, and ROVE_IOS_PROFILE, an App Store Connect provisioning profile
# for com.graycodeai.rove. ROVE_IOS_PROFILE_NOTIFY, one for
# com.graycodeai.rove.RoveNotify, embeds and signs the Notification Service
# Extension; without it the build has none and pushed notifications show
# only the gateway's fallback text. ROVE_IOS_PROFILE_ACTIVITY, one for
# com.graycodeai.rove.RoveActivity, does the same for the Live Activity's
# extension, without which the activity does not show, and
# ROVE_IOS_PROFILE_SHARE, one for com.graycodeai.rove.RoveShare, for the Share
# Extension, without which Rove is not in the share sheet. Every profile must
# carry the app group group.com.graycodeai.rove, the app's also Push
# Notifications (its
# `aps-environment` is then `production`). The app's version is VERSION's
# MAJOR.MINOR.PATCH; App Store Connect takes each build number once per
# version, so $ROVE_IOS_BUILD_NUMBER (CI: the workflow's run number) must be
# new for it.
#
# It writes into OUT_DIR, printing each file's path on a line of its own:
# Rove-VERSION-ios.ipa, Rove.app with the Symbols App Store Connect
# symbolicates TestFlight crash reports with, and
# Rove-VERSION-ios-symbols.zip, rove.dSYM, which `atos` and LLDB read.
#
# --upload sends the .ipa with Xcode's altool and an App Store Connect API key
# of the Developer role or above, the one package-rove.sh notarizes with:
# $APPLE_API_KEY_PATH (its .p8), $APPLE_API_KEY_ID and $APPLE_API_ISSUER_ID.
set -euo pipefail

upload=
unsigned=
args=()
for arg in "$@"; do
	case $arg in
	--upload) upload=1 ;;
	--unsigned) unsigned=1 ;;
	*) args+=("$arg") ;;
	esac
done
if ((${#args[@]} != 2)) || [[ -n $upload && -n $unsigned ]]; then
	echo "usage: $0 VERSION OUT_DIR [--upload | --unsigned]" >&2
	exit 2
fi
version=${args[0]}
mkdir -p "${args[1]}"
out=$(cd "${args[1]}" && pwd)
cd "$(dirname "$0")/../.."
source tools/ios/env.sh

if [[ -n $unsigned ]]; then
	unset ROVE_IOS_IDENTITY ROVE_IOS_PROFILE ROVE_IOS_PROFILE_{NOTIFY,ACTIVITY,SHARE}
else
	: "${ROVE_IOS_IDENTITY:?is unset: name an Apple Distribution identity}"
	: "${ROVE_IOS_PROFILE:?is unset: name an App Store Connect provisioning profile}"
fi
if [[ -n $upload ]]; then
	: "${APPLE_API_KEY_PATH:?is unset: name the App Store Connect API key (.p8)}"
	: "${APPLE_API_KEY_ID:?is unset}" "${APPLE_API_ISSUER_ID:?is unset}"
fi

export ROVE_VERSION=$version
export ROVE_BUILD_COMMIT=${ROVE_BUILD_COMMIT:-${GITHUB_SHA:-}}
# As package-rove.sh: no incremental state, and rustc writes the line tables
# to rove.dSYM before build.sh strips the executable.
export CARGO_INCREMENTAL=0 CARGO_PROFILE_CI_SPLIT_DEBUGINFO=packed
bash tools/ios/test-extensions.sh >&2
tools/ios/build.sh device --profile ci -- --no-default-features --features devtools --locked >&2

app=target/ios/device/Rove.app
dsym=target/aarch64-apple-ios/ci/rove.dSYM
name=Rove-$version-ios
stage=$(mktemp -d)
trap 'rm -rf "$stage"' EXIT
mkdir "$stage/Payload" "$stage/Symbols"
ditto "$app" "$stage/Payload/Rove.app"
xcrun symbols -noTextInSOD -noDaemon -arch all -symbolsPackageDir "$stage/Symbols" "$dsym" >&2
ipa=$out/$name.ipa
symbols=$out/$name-symbols.zip
rm -f "$ipa" "$symbols"
(cd "$stage" && zip -qry -X "$ipa" Payload Symbols)
# Cargo links rove.dSYM to rustc's; zip stores what the link points at.
(cd "$(dirname "$dsym")" && zip -qr -X "$symbols" rove.dSYM)

if [[ -n $upload ]]; then
	# altool finds the key by its ID in a directory of AuthKey_<ID>.p8 files.
	mkdir "$stage/keys"
	cp "$APPLE_API_KEY_PATH" "$stage/keys/AuthKey_$APPLE_API_KEY_ID.p8"
	API_PRIVATE_KEYS_DIR=$stage/keys xcrun altool --upload-package "$ipa" \
		--api-key "$APPLE_API_KEY_ID" --api-issuer "$APPLE_API_ISSUER_ID" >&2
fi
echo "$ipa"
echo "$symbols"
