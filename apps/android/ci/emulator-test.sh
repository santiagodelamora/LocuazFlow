#!/usr/bin/env bash
# Runs inside the Android emulator job of .github/workflows/android.yml:
# installs the APK, turns on the LocuazFlow keyboard, runs SelfTestActivity
# (downloads the model, transcribes its sample recording) and takes
# screenshots of the self-test with the keyboard open and of the setup
# screen. Usage: emulator-test.sh <apk> <output dir>
set -euo pipefail

apk="$1"
out="$2"
pkg=io.github.santiagodelamora.locuazflow
mkdir -p "$out"

adb wait-for-device
adb shell getprop ro.build.version.release
adb install -r "$apk"
adb shell pm grant "$pkg" android.permission.RECORD_AUDIO
# The input method service may take a moment to notice the new package.
for _ in $(seq 1 30); do
    adb shell ime list -a -s | grep -q "$pkg/" && break
    sleep 1
done
adb shell ime enable "$pkg/.DictationKeyboard"
adb shell ime set "$pkg/.DictationKeyboard"
adb shell settings get secure default_input_method

adb logcat -c
adb shell am start -W -n "$pkg/.SelfTestActivity"

result=""
for _ in $(seq 1 240); do
    result="$(adb logcat -d -s LocuazFlow:I | grep -o 'SELFTEST \(PASS\|FAIL\).*' | tail -n 1 || true)"
    [ -n "$result" ] && break
    sleep 5
done

# Give the keyboard time to load the model and draw.
sleep 15
adb exec-out screencap -p > "$out/selftest-keyboard.png"

adb logcat -d -s LocuazFlow:V AndroidRuntime:E DEBUG:V > "$out/logcat.txt" || true
echo "--- logcat (LocuazFlow) ---"
tail -n 150 "$out/logcat.txt"

adb shell am start -W -n "$pkg/.MainActivity"
sleep 4
adb exec-out screencap -p > "$out/setup-screen.png"

echo "Result: ${result:-none (timed out)}"
[[ "$result" == "SELFTEST PASS"* ]]
