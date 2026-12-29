#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")"
app="./SpinVista.app"
if [[ ! -d "$app" ]]; then app="/Applications/SpinVista.app"; fi
if [[ $# -gt 0 ]]; then app="$1"; fi
if [[ "$(uname -s)" != Darwin || "$(uname -m)" != arm64 ]]; then
    echo "Use a native Apple silicon Terminal session." >&2
    exit 1
fi
if [[ "$(sw_vers -productVersion | cut -d. -f1)" -lt 14 ]]; then
    echo "macOS 14 or newer is required." >&2
    exit 1
fi
exe="$app/Contents/MacOS/SpinVista"
worker="$app/Contents/Resources/zulf-engine"
python="$worker/python/bin/python3.13"
if [[ ! -x "$exe" || ! -x "$python" || ! -x "$worker/zulf-engine" ]]; then
    echo "Extract the complete ZIP in Finder. Keep the application beside this script or in Applications." >&2
    exit 1
fi
/usr/bin/file "$exe" | grep -q arm64
/usr/bin/codesign --verify --deep --strict --verbose=1 "$app"
echo "PASS  Apple silicon and local code signature"
"$exe" --self-test
"$exe" --self-test "$PWD"/Samples/Demo_*.h5
echo "PASS  Native application and processing engine"
"$python" -E -s -B "$PWD/test_release.py" "$PWD/Samples" --worker "$worker/zulf-engine"
echo "All automatic checks passed."
