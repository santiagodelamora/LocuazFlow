#!/usr/bin/env bash
# Builds the LocuazFlow Rust core for Android and prepares it for Gradle:
#
#   1. liblocuazflow_ffi.so for each ABI (cargo-ndk), into app/src/main/jniLibs;
#   2. sherpa-onnx's shared libraries (libsherpa-onnx-c-api.so and
#      libonnxruntime.so) next to it, from the k2-fsa release archive;
#   3. the Kotlin bindings (UniFFI), into app/src/generated/kotlin.
#
# Gradle runs this before every build (see app/build.gradle.kts); you can
# also run it by hand. Needs: Rust with the Android targets, cargo-ndk, the
# Android NDK (ANDROID_NDK_HOME, or found by cargo-ndk), curl.
#
#   LOCUAZFLOW_ABIS   ABIs to build (default: "arm64-v8a x86_64").
#                     arm64-v8a is for phones, x86_64 for the emulator.
#   LOCUAZFLOW_PROFILE  release (default) or debug.
set -euo pipefail

here="$(cd "$(dirname "$0")" && pwd)"
root="$(cd "$here/../.." && pwd)"
abis="${LOCUAZFLOW_ABIS:-arm64-v8a x86_64}"
profile="${LOCUAZFLOW_PROFILE:-release}"
jni="$here/app/src/main/jniLibs"
generated="$here/app/src/generated/kotlin"

if ! command -v cargo-ndk >/dev/null; then
    echo "cargo-ndk not found: install it with 'cargo install cargo-ndk'" >&2
    exit 1
fi

cd "$root"

# sherpa-onnx ships its Android libraries in one archive for every ABI. Fetch
# it once and point sherpa-onnx-sys at it, so both use the same files.
sherpa_version="$(grep -A1 '^name = "sherpa-onnx-sys"' Cargo.lock | sed -n 's/^version = "\(.*\)"/\1/p')"
archive_dir="$root/target/sherpa-onnx-android"
archive="sherpa-onnx-v${sherpa_version}-android.tar.bz2"
if [ ! -f "$archive_dir/$archive" ]; then
    mkdir -p "$archive_dir"
    echo "Downloading $archive" >&2
    curl -fL --retry 3 -o "$archive_dir/$archive.part" \
        "https://github.com/k2-fsa/sherpa-onnx/releases/download/v${sherpa_version}/${archive}"
    mv "$archive_dir/$archive.part" "$archive_dir/$archive"
fi
# Check the files themselves: CI caches of target/ can keep the folders
# but drop the libraries.
for abi in $abis; do
    if [ ! -f "$archive_dir/jniLibs/$abi/libonnxruntime.so" ] ||
       [ ! -f "$archive_dir/jniLibs/$abi/libsherpa-onnx-c-api.so" ]; then
        rm -rf "$archive_dir/jniLibs"
        tar -xjf "$archive_dir/$archive" -C "$archive_dir"
        break
    fi
done
export SHERPA_ONNX_ARCHIVE_DIR="$archive_dir"

targets=()
for abi in $abis; do
    targets+=(-t "$abi")
done
release=()
if [ "$profile" = release ]; then
    release=(--release)
fi

# 16 KB pages: required on newer Android devices (sherpa-onnx's own
# libraries are already aligned this way).
page="-C link-arg=-Wl,-z,max-page-size=16384"
export CARGO_TARGET_AARCH64_LINUX_ANDROID_RUSTFLAGS="${CARGO_TARGET_AARCH64_LINUX_ANDROID_RUSTFLAGS:-} $page"
export CARGO_TARGET_X86_64_LINUX_ANDROID_RUSTFLAGS="${CARGO_TARGET_X86_64_LINUX_ANDROID_RUSTFLAGS:-} $page"

cargo ndk "${targets[@]}" --platform 26 -o "$jni" \
    build -p locuazflow-ffi --lib "${release[@]}"

for abi in $abis; do
    cp "$archive_dir/jniLibs/$abi/libsherpa-onnx-c-api.so" \
       "$archive_dir/jniLibs/$abi/libonnxruntime.so" "$jni/$abi/"
done

first_abi="${abis%% *}"
rm -rf "$generated"
cargo run -q -p uniffi-bindgen -- generate \
    --library "$jni/$first_abi/liblocuazflow_ffi.so" \
    --language kotlin --no-format --out-dir "$generated"

echo "Rust core ready for: $abis" >&2
