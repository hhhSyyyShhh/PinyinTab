#!/usr/bin/env bash
set -euo pipefail

readonly INSTALL_ROOT="${PINYINTAB_INSTALL_ROOT:-$HOME/.local}"
readonly START_MARKER="# >>> PinyinTab >>>"
readonly END_MARKER="# <<< PinyinTab <<<"

# 只移除本项目写入的启动设置。
# Remove the managed startup block.
remove_startup_block() {
  local rc_file="$1"
  local temp_file
  [[ -f "$rc_file" ]] || return 0
  temp_file="$(mktemp)"
  awk -v start="$START_MARKER" -v end="$END_MARKER" '
        $0 == start { skipping = 1; next }
        $0 == end   { skipping = 0; next }
        !skipping   { print }
    ' "$rc_file" >"$temp_file"
  cat "$temp_file" >"$rc_file"
  rm -f "$temp_file"
}

remove_startup_block "$HOME/.bashrc"
remove_startup_block "$HOME/.zshrc"
if [[ -n "${ZDOTDIR:-}" && "$ZDOTDIR" != "$HOME" ]]; then
  remove_startup_block "$ZDOTDIR/.zshrc"
fi
rm -f "$INSTALL_ROOT/bin/ptab"
rm -rf "$INSTALL_ROOT/share/pinyintab"
state_dir="${XDG_STATE_HOME:-$HOME/.local/state}/pinyintab"
[[ "$state_dir" == /* ]] || state_dir="$HOME/.local/state/pinyintab"
rm -f -- "$state_dir/activation"

echo "PinyinTab was removed. Restart the terminal to clear the loaded shell function."
