#!/bin/sh
set -eu
tool=${0##*/}
echo "$tool $*" >> "$ROOT/.log"
case "$tool" in
    xcrun|open) test "$DEVELOPER_DIR" = "$ROOT/Xcode Beta.app/Contents/Developer" ;;
esac
case "$tool $*" in
    "cargo metadata"*) exec "$REAL_CARGO" "$@" ;;
    "cargo rustc"*)
        while [ "$1" != --target ]; do shift; done
        mkdir -p "target/$2/debug"
        touch "target/$2/debug/notes" ;;
    "xcode-select -p") echo "$ROOT/Xcode Beta.app/Contents/Developer" ;;
    "rustup target list --installed")
        if [ -z "${MISSING_TARGET:-}" ]; then
            echo aarch64-apple-ios-sim
            echo x86_64-apple-ios
        fi ;;
    "rustup target add "*) ;;
    "xcrun --sdk "*--show-sdk-path)
        test "${FAIL:-}" != sdk || { echo "invalid SDK" >&2; exit 1; }
        echo "$ROOT/SDK" ;;
    "xcrun --sdk "*--show-sdk-version) echo 27.3 ;;
    "xcrun --sdk "*--show-sdk-build-version) echo 24C64 ;;
    "xcrun xcodebuild -version") printf 'Xcode 27.3\nBuild version 27C47\n' ;;
    "xcrun xcodebuild -downloadPlatform iOS")
        test "${FAIL:-}" != download
        cp "$ROOT/download" "$ROOT/.inventory" ;;
    "xcrun simctl list --json") cat "$ROOT/.inventory" ;;
    "xcrun simctl create "*) test "${FAIL:-}" != create; echo new-device ;;
    "xcrun derq "*|"codesign "*|"sw_vers "*) ;;
    "open "*|"xcrun simctl "*)
        test "${FAIL:-}" != "$tool"
        test "${FAIL:-}" != "$2" ;;
    *) echo "Unexpected command: $tool $*" >&2; exit 1 ;;
esac
