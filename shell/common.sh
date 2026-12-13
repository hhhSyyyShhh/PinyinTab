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
    alias | complete | complete-command | update)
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
