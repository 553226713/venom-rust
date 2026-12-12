#!/usr/bin/env bash
set -euo pipefail

root="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"

target_dir=${CARGO_TARGET_DIR:-"$root/target"}
bin_dir=${VENOM_BIN_DIR:-"$target_dir/debug"}
binary="$bin_dir/venom-producer"

needs_build=false
if [[ ! -x "$binary" || ! -x "$bin_dir/venom-runner" ]]; then
    needs_build=true
elif [[ -n $(find "$root/src" "$root/Cargo.toml" "$root/Cargo.lock" "$root/build.rs" \
    -newer "$binary" -print -quit 2>/dev/null) ]]; then
    needs_build=true
fi

if $needs_build; then
    if [[ -n ${VENOM_BIN_DIR:-} ]]; then
        printf 'VENOM_BIN_DIR must contain current venom-producer and venom-runner binaries in %s; unset it to build from source.\n' "$bin_dir" >&2
        exit 1
    fi
    cargo build --locked --manifest-path "$root/Cargo.toml" --target-dir "$target_dir" \
        --features desktop --bin venom-producer --bin venom-runner
fi

if [[ -n ${FFMPEG_DIR:-} && -d "$FFMPEG_DIR/lib" ]]; then
    export LD_LIBRARY_PATH="$FFMPEG_DIR/lib${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}"
fi

exec "$binary" "$@"
