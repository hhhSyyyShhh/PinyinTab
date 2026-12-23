# Shared Bash/Zsh activation policy. This file stores data, never shell code.
_pinyintab_local=0
_pinyintab_boot_id=''
_pinyintab_mode=off
_pinyintab_state_dir="${XDG_STATE_HOME:-$HOME/.local/state}/pinyintab"
[[ "$_pinyintab_state_dir" == /* ]] ||
  _pinyintab_state_dir="$HOME/.local/state/pinyintab"

# 找出能区分这次开机的标记。
# Identify the current boot.
_pinyintab_get_boot_id() {
  [[ -n "$_pinyintab_boot_id" ]] && return 0
  case "$OSTYPE" in
    linux*) IFS= read -r _pinyintab_boot_id </proc/sys/kernel/random/boot_id ;;
    darwin*)
      _pinyintab_boot_id="$(
        /usr/sbin/sysctl -n kern.bootsessionuuid 2>/dev/null
      )" || _pinyintab_boot_id="$(
        LC_ALL=C TZ=UTC0 /usr/sbin/sysctl -n kern.boottime 2>/dev/null
      )"
      ;;
  esac
  [[ -n "$_pinyintab_boot_id" ]]
}

# 读出各个终端共用的开关设置。
# Read the shared activation settings.
_pinyintab_read_policy() {
  local record=''
  _pinyintab_shared=off
  if [[ ! -e "$_pinyintab_state_dir/activation" ]]; then
    if [[ "${_pinyintab_plugin_default:-0}" == 1 ]]; then
      _pinyintab_shared=startup
    fi
    return 0
  fi
  [[ -f "$_pinyintab_state_dir/activation" &&
    -r "$_pinyintab_state_dir/activation" ]] || return 0
  IFS= read -r record <"$_pinyintab_state_dir/activation" || return 0
  case "$record" in
    startup) _pinyintab_shared=startup ;;
    boot:*)
      if _pinyintab_get_boot_id &&
        [[ "$record" == "boot:$_pinyintab_boot_id" ]]; then
        _pinyintab_shared=until-reboot
      fi
      ;;
  esac
  return 0
}

# Replace the small record atomically; concurrent requests are last-write-wins.
# 把新的开关设置保存到文件。
# Save activation settings atomically.
_pinyintab_write_policy() (
  umask 077
  local pending
  mkdir -p -- "$_pinyintab_state_dir" || return 1
  [[ ! -d "$_pinyintab_state_dir/activation" ]] || return 1
  pending="$(mktemp "$_pinyintab_state_dir/.activation.XXXXXX")" || return 1
  trap 'rm -f -- "$pending"' EXIT
  printf '%s\n' "$1" >"$pending" &&
    mv -f -- "$pending" "$_pinyintab_state_dir/activation"
)

# An unchanged v0.6.1 managed startup block calls plain ptab on. Interpret
# only that exact call as a startup preference; never rewrite a user's rc.
# 检查这一行是否来自旧版自动配置。
# Recognize the old managed startup line.
_pinyintab_legacy_line() {
  [[ -f "$1" ]] || return 1
  awk -v line="$2" '
        $0 == "# >>> PinyinTab >>>" { managed = 1 }
        $0 == "# <<< PinyinTab <<<" { managed = 0 }
        managed && (line == 0 || NR == line) && $0 == "ptab on >/dev/null" { found = 1 }
        END { exit(found ? 0 : 1) }
    ' "$1"
}

# 判断旧版配置是否正在打开补全。
# Identify a call from the old startup block.
_pinyintab_has_legacy_call() {
  case "$1" in
    "$HOME/.bashrc" | "${ZDOTDIR:-$HOME}/.zshrc")
      [[ -n "$2" && "$2" != 0 ]] && _pinyintab_legacy_line "$1" "$2"
      ;;
    *) return 1 ;;
  esac
}

# 按旧版习惯保存并启用自动补全。
# Migrate a legacy activation preference.
_pinyintab_legacy_on() {
  if [[ ! -e "$_pinyintab_state_dir/activation" ]]; then
    _pinyintab_write_policy startup || return 1
  fi
  _pinyintab_sync
}

# 根据保存的设置打开或关闭补全。
# Apply the effective activation state.
_pinyintab_sync() {
  _pinyintab_read_policy
  _pinyintab_mode="$_pinyintab_shared"
  if [[ "$_pinyintab_mode" == off && "$_pinyintab_local" == 1 ]]; then
    _pinyintab_mode=current
  fi
  case "$_pinyintab_mode:${_pinyintab_active:-0}" in
    off:1) _pinyintab_disable ;;
    off:0) return 0 ;;
    *:0) _pinyintab_enable || return 1 ;;
  esac
  return 0
}

# 按用户选择决定补全要开多久。
# Enable completion for the requested duration.
_pinyintab_policy_on() {
  if [[ $# -gt 1 ]]; then
    printf '%s\n' 'Usage: ptab on [--until-reboot | --startup]' >&2
    return 2
  fi
  case "${1:-}" in
    '')
      [[ $# == 0 ]] || return 2
      _pinyintab_read_policy
      if [[ "$_pinyintab_shared" == off ]]; then _pinyintab_local=1; fi
      ;;
    --until-reboot)
      _pinyintab_get_boot_id || {
        printf '%s\n' \
          'PinyinTab: cannot identify this boot; use ptab on or ptab on --startup.' >&2
        return 1
      }
      _pinyintab_write_policy "boot:$_pinyintab_boot_id" || return 1
      _pinyintab_local=0
      ;;
    --startup)
      _pinyintab_write_policy startup || return 1
      _pinyintab_local=0
      ;;
    *)
      printf '%s\n' 'Usage: ptab on [--until-reboot | --startup]' >&2; return 2
      ;;
  esac
  _pinyintab_sync || return 1
  printf 'PinyinTab completion: ON [%s]\n' "$_pinyintab_mode"
}

# 关闭当前和共享设置中的拼音补全。
# Clear local and shared activation.
_pinyintab_policy_off() {
  _pinyintab_read_policy
  if [[ "$_pinyintab_shared" != off ]]; then
    _pinyintab_write_policy off || return 1
  fi
  _pinyintab_local=0
  _pinyintab_sync || return 1
  printf '%s\n' 'PinyinTab completion: OFF'
}

# 告诉用户补全是否开启和生效多久。
# Report the current activation scope.
_pinyintab_policy_status() {
  _pinyintab_sync || return 1
  if [[ "$_pinyintab_active" == 1 ]]; then
    printf 'PinyinTab completion: ON (%s) [%s]\n' "$1" "$_pinyintab_mode"
  else
    printf 'PinyinTab completion: OFF (%s)\n' "$1"
  fi
}

# Preserve the previous command's exit status for the user's prompt.
# 显示新提示符前同步开关并保留退出状态。
# Refresh Bash state while preserving the previous exit status.
_pinyintab_prompt_sync() {
  local previous_status=$?
  _pinyintab_snapshot_valid=0
  _pinyintab_sync || :
  return "$previous_status"
}

# Nonzero precmd hooks in Zsh would skip later hooks.
# 显示新提示符前同步补全开关。
# Refresh Zsh state before the prompt.
_pinyintab_zsh_prompt_sync() {
  _pinyintab_sync || :
}
