#!/bin/sh
set -eu

project_root=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
binary="$project_root/target/debug/mdlift-desktop"
data_home=${XDG_DATA_HOME:-"$HOME/.local/share"}
applications_dir="$data_home/applications"
icons_dir="$data_home/icons/hicolor/512x512/apps"

if [ ! -x "$binary" ]; then
    cargo build --manifest-path "$project_root/Cargo.toml" -p mdlift-desktop
fi

mkdir -p "$applications_dir" "$icons_dir"
cp "$project_root/crates/mdlift-desktop/assets/mdlift-icon.png" "$icons_dir/mdlift.png"
sed "s#^Exec=.*#Exec=\"$binary\"#" \
    "$project_root/crates/mdlift-desktop/assets/mdlift.desktop" \
    > "$applications_dir/mdlift.desktop"

if command -v kbuildsycoca6 >/dev/null 2>&1; then
    kbuildsycoca6 --noincremental >/dev/null 2>&1 || true
fi
