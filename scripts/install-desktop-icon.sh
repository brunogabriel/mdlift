#!/bin/sh
set -eu

project_root=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
binary="$project_root/target/debug/mdlift-desktop"
data_home=${XDG_DATA_HOME:-"$HOME/.local/share"}
applications_dir="$data_home/applications"
icons_root="$data_home/icons/hicolor"
small_icon="$icons_root/48x48/apps/mdlift.png"
large_icon="$icons_root/512x512/apps/mdlift.png"
scalable_icon="$icons_root/scalable/apps/mdlift.svg"

if [ ! -x "$binary" ]; then
    cargo build --manifest-path "$project_root/Cargo.toml" -p mdlift-desktop
fi

mkdir -p "$applications_dir" "$(dirname -- "$small_icon")" \
    "$(dirname -- "$large_icon")" "$(dirname -- "$scalable_icon")"
cp "$project_root/crates/mdlift-desktop/assets/mdlift-icon-48.png" "$small_icon"
cp "$project_root/crates/mdlift-desktop/assets/mdlift-icon.png" "$large_icon"
cp "$project_root/crates/mdlift-desktop/assets/mdlift-icon.svg" "$scalable_icon"
sed -e "s#^Exec=.*#Exec=\"$binary\"#" \
    -e "s#^Icon=.*#Icon=$small_icon#" \
    "$project_root/crates/mdlift-desktop/assets/mdlift.desktop" \
    > "$applications_dir/mdlift.desktop"

if command -v kbuildsycoca6 >/dev/null 2>&1; then
    kbuildsycoca6 --noincremental >/dev/null 2>&1 || true
fi
