#!/usr/bin/env bash
# Install either the local build or the path to a downloaded release asset.
set -euo pipefail
source_file=${1:-target/release/BörüAI}
bin="$HOME/.local/bin"
data=${XDG_DATA_HOME:-"$HOME/.local/share"}
dest="$bin/boruai"
if [[ ! -f $source_file ]]; then
    echo "Build first with cargo build --locked --release -p boruai-app, or pass the path to a Linux release binary." >&2
    exit 1
fi
if [[ $dest == *['"$`%\']* || $dest == *$'\n'* ]]; then
    echo "Unsupported desktop entry path" >&2
    exit 1
fi
install -d "$bin" "$data/applications"
install -m755 "$source_file" "$dest"
install -Dm644 "$(dirname "$0")/../assets/cursor.png" "$data/icons/hicolor/256x256/apps/boruai.png"
cat > "$data/applications/boruai.desktop" <<DESKTOP
[Desktop Entry]
Type=Application
Name=BörüAI
Exec="$dest"
Icon=boruai
Terminal=false
Categories=Utility;Accessibility;
DESKTOP
printf 'Installed %s\n' "$dest"
