#!/usr/bin/env bash
# Builds LocuazFlow for the iOS simulator (or a device) with cargo and wraps
# it in an .app bundle, without Xcode or XcodeGen. Runs on macOS only.
#
#   apps/mobile/ios/bundle.sh [sim|device] [debug|release]
#
# Prints the path of the .app on its last line. Device builds are left
# unsigned: signing needs an Apple developer account and is not done here.
# SPDX-License-Identifier: GPL-3.0-or-later
set -euo pipefail

kind="${1:-sim}"
profile="${2:-debug}"
root="$(cd "$(dirname "$0")/../../.." && pwd)"
here="$root/apps/mobile/ios"
bin=locuazflow-mobile

case "$kind" in
  sim) target=aarch64-apple-ios-sim; platform=iPhoneSimulator; slice=ios-arm64_x86_64-simulator; lib_dir=lib-sim ;;
  device) target=aarch64-apple-ios; platform=iPhoneOS; slice=ios-arm64; lib_dir=lib ;;
  *) echo "usage: $0 [sim|device] [debug|release]" >&2; exit 2 ;;
esac
release_flag=""
[[ "$profile" == release ]] && release_flag=--release

export IPHONEOS_DEPLOYMENT_TARGET="${IPHONEOS_DEPLOYMENT_TARGET:-15.0}"
target_dir="${CARGO_TARGET_DIR:-$root/target}"

# sherpa-onnx-sys unpacks its xcframework under target/sherpa-onnx-prebuilt
# and links against a symlink it creates there. If that is gone (the folder
# was cleaned, or a CI cache kept only Cargo's own outputs), its cached build
# script output points at nothing: clear what is left and make it run again.
prebuilt="$target_dir/sherpa-onnx-prebuilt"
have() { local f; for f in "$@"; do [[ -e "$f" ]] && return 0; done; return 1; }
if ! have "$prebuilt"/*/"$lib_dir"/libsherpa-onnx-c-api.dylib; then
  echo "sherpa-onnx libraries for $target missing; rebuilding sherpa-onnx-sys" >&2
  if find "$prebuilt" -path "*/$slice/SherpaOnnxC.framework/SherpaOnnxC" -type f 2>/dev/null | grep -q .; then
    rm -rf "$prebuilt"/*/"$lib_dir"   # an empty one would be taken as valid
  else
    rm -rf "$prebuilt"
  fi
  # shellcheck disable=SC2086
  cargo clean -p sherpa-onnx-sys --target "$target" $release_flag >&2
fi

# shellcheck disable=SC2086 # empty on purpose for debug builds
cargo build -p locuazflow-mobile --target "$target" $release_flag >&2

app="$target_dir/$target/$profile/LocuazFlow.app"
rm -rf "$app"
mkdir -p "$app/Frameworks"
cp "$target_dir/$target/$profile/$bin" "$app/$bin"
sed "s/PLATFORM_NAME/$platform/" "$here/Info.plist" > "$app/Info.plist"
plutil -lint "$app/Info.plist" >&2

# sherpa-onnx-sys unpacks its xcframework under target/sherpa-onnx-prebuilt.
framework="$(find "$target_dir/sherpa-onnx-prebuilt" -path "*/$slice/SherpaOnnxC.framework" -type d | head -n 1)"
if [[ -z "$framework" ]]; then
  echo "SherpaOnnxC.framework ($slice) not found under $target_dir/sherpa-onnx-prebuilt" >&2
  exit 1
fi
cp -R "$framework" "$app/Frameworks/"

# The binary was linked against a symlink called libsherpa-onnx-c-api.dylib,
# so it records whatever install name the framework carries. Point it at the
# embedded copy if that name is not already @rpath-relative.
fw_name="@rpath/SherpaOnnxC.framework/SherpaOnnxC"
linked="$(otool -L "$app/$bin" | awk '/SherpaOnnxC|sherpa-onnx-c-api/ {print $1; exit}')"
echo "sherpa-onnx is linked as: ${linked:-<not found>}" >&2
if [[ -n "$linked" && "$linked" != "$fw_name" ]]; then
  install_name_tool -change "$linked" "$fw_name" "$app/$bin"
fi
install_name_tool -id "$fw_name" "$app/Frameworks/SherpaOnnxC.framework/SherpaOnnxC" 2>/dev/null || true
otool -L "$app/$bin" >&2

if [[ "$kind" == sim ]]; then
  # The simulator on Apple silicon only runs signed code; ad-hoc is enough.
  codesign --force --sign - --timestamp=none "$app/Frameworks/SherpaOnnxC.framework"
  codesign --force --sign - --timestamp=none "$app"
fi

echo "$app"
