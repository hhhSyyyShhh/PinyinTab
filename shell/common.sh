# 两种 Shell 共用的初始设置和 ptab 命令入口。
# Shared startup settings and command dispatcher for Bash and Zsh.
# 入口脚本先提供目录、Shell 名称和版本，再加载这里。
if [[ -z "${_pinyintab_dir:-}" || -z "${_pinyintab_shell:-}" ||
  -z "${_pinyintab_shell_version:-}" ]]; then
  echo "PinyinTab: source pinyintab.bash or pinyintab.zsh first" >&2
  return 1
fi

_pinyintab_binary="${PINYINTAB_BINARY:-$HOME/.local/bin/ptab}"
_pinyintab_active=0
_pinyintab_saved_default=""
_pinyintab_snapshot_valid=0
_pinyintab_did_complete=0

# shellcheck source=shell/commands.sh
source "$_pinyintab_dir/commands.sh" || return 1
# shellcheck source=shell/activation.sh
source "$_pinyintab_dir/activation.sh" || return 1

# 在当前窗口卸下旧按键，再加载新脚本。共享开关由新脚本读取。
# Restore original bindings before sourcing the new integration in this shell.
_pinyintab_reload() {
  local entry="$1" was_local="$_pinyintab_local"
  if [[ "$_pinyintab_active" == 1 ]]; then
    _pinyintab_disable || return 1
  fi

  source "$entry" || return 1
  _pinyintab_local="$was_local"
  _pinyintab_sync
}

# 只有安装版发生升级时才刷新本窗口，源码插件仍由插件管理器维护。
# Reload only after an installed release changes, leaving plugin checkouts alone.
_pinyintab_update() {
  local binary="$_pinyintab_binary" before after share entry
  share="${binary%/bin/ptab}/share/pinyintab"
  if [[ "$binary" != /*/bin/ptab || "$_pinyintab_dir" != /* ||
    ! "$_pinyintab_dir" -ef "$share" ]]; then
    "$binary" "$@"
    return $?
  fi

  before="$("$binary" version)" || return $?
  PINYINTAB_SHELL_RELOAD=1 "$binary" "$@" || return $?
  after="$("$binary" version)" || return $?
  [[ "$before" != "$after" ]] || return 0

  case "$_pinyintab_shell" in
    Bash) entry="$share/pinyintab.bash" ;;
    Zsh) entry="$share/pinyintab.zsh" ;;
  esac
  if [[ ! -r "$entry" ]] || ! _pinyintab_reload "$entry"; then
    echo "PinyinTab: updated on disk, but reload failed. Reopen this shell." >&2
    return 1
  fi
  echo "PinyinTab: reloaded in this $_pinyintab_shell session."
}

# 按用户的指令开关补全或运行程序。
# Handle shell state locally and forward other commands.
ptab() {
  local caller file line

  # 先检查参数数量，避免输错命令时改变开关状态。
  case "${1:-}" in
    off | status | doctor | version | --version | -V)
      if [[ $# -gt 1 ]]; then
        printf '%s\n' "error: $1 does not accept extra arguments" \
          "Try 'ptab --help'." >&2
        return 2
      fi
      ;;
  esac

  case "${1:-}" in
    on)
      shift
      # 旧版启动文件里也有 ptab on，要区分自动调用和手动输入。
      if [[ "$_pinyintab_shell" == Zsh ]]; then
        caller="${funcfiletrace[1]-}"
        file="${caller%:*}"
        line="${caller##*:}"
      else
        file="${BASH_SOURCE[1]-}"
        line="${BASH_LINENO[0]-}"
      fi

      if [[ $# == 0 ]] && _pinyintab_has_legacy_call "$file" "$line"; then
        _pinyintab_legacy_on
      else
        _pinyintab_policy_on "$@"
      fi
      ;;
    off) _pinyintab_policy_off ;;
    status) _pinyintab_policy_status "$_pinyintab_shell" ;;
    doctor)
      "$_pinyintab_binary" doctor
      echo "shell: $_pinyintab_shell_version"
      ptab status
      ;;
    version | --version | -V)
      "$_pinyintab_binary" version
      ;;
    update) _pinyintab_update "$@" ;;
    alias | complete | complete-command)
      "$_pinyintab_binary" "$@"
      ;;
    help | --help | -h | '')
      # 帮助正文由 Rust 统一输出。
      if [[ $# -gt 0 ]]; then
        shift
      fi
      "$_pinyintab_binary" help "$@"
      ;;
    *)
      printf '%s\n' "error: unknown command: $1" "Try 'ptab --help'." >&2
      return 2
      ;;
  esac
}
