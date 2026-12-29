#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")"
app="./SpinVista.app"
if [[ ! -d "$app" ]]; then app="/Applications/SpinVista.app"; fi
if [[ ! -d "$app" || ! -d Samples ]]; then
    echo "Keep the app and Samples folder next to this command or move the app to Applications." >&2
    exit 1
fi
/usr/bin/open -n "$app" --args --series "$PWD/Samples"
