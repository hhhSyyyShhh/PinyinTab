# PinyinTab Bash integration. Source this file; do not execute it directly.

_pinyintab_binary="${PINYINTAB_BINARY:-$HOME/.local/bin/ptab}"
_pinyintab_active=0
_pinyintab_saved_default=""
_pinyintab_saved_initial=""
_pinyintab_saved_specs=()
_pinyintab_dir="${BASH_SOURCE[0]%/*}"
if [[ "$_pinyintab_dir" == "${BASH_SOURCE[0]}" ]]; then
  _pinyintab_dir=.
fi
# shellcheck source=shell/commands.sh
source "$_pinyintab_dir/commands.sh"
source "$_pinyintab_dir/keybindings.bash"

# 把当前命令交给程序并收集补全结果。
# Collect completion results for the current Bash word.
_pinyintab_complete() {
  local current="${COMP_WORDS[COMP_CWORD]}"
  local language="$_pinyintab_next_language"
  local candidate

  _pinyintab_next_language=auto
  _pinyintab_did_complete=1
  COMPREPLY=()
  if [[ ! -x "$_pinyintab_binary" ]]; then
    return 0
  fi

  # 按行接收候选，文件名里的空格也会保留。
  while IFS= read -r candidate; do
    COMPREPLY+=("$candidate")
  done < <(_pinyintab_request "$language")

  _pinyintab_options "$current" "$language"
}

# 把目录、光标位置和整行词组交给程序。
# Pass the directory, word index and words to the binary.
_pinyintab_request() {
  local language="$1"
  "$_pinyintab_binary" complete-command --language "$language" \
    "$PWD" "$COMP_CWORD" "${COMP_WORDS[@]}" 2>/dev/null
}

# 判断光标现在是否要输入命令名。
# Check whether the cursor is in command position.
_pinyintab_command_position() {
  if ((COMP_CWORD == 0)); then
    return 0
  fi

  local previous="${COMP_WORDS[COMP_CWORD - 1]}"
  case "$previous" in
    '|' | '||' | '&&' | ';' | '&' | '(') return 0 ;;
    *) return 1 ;;
  esac
}

# 告诉终端怎样显示候选和处理空格。
# Configure fallback, listing and trailing spaces.
_pinyintab_options() {
  local current="$1"
  local language="$2"
  local candidate
  compopt -o filenames 2>/dev/null || true

  # 路径被规则排除后，不能让默认补全器又把它加回来。
  if [[ "$language" != auto || "$current" == */* ]] ||
    ! _pinyintab_command_position; then
    compopt +o default +o bashdefault 2>/dev/null || true
  fi

  if [[ "$language" != auto && ${#COMPREPLY[@]} -gt 1 ]]; then
    printf '\n'
    printf '%s  ' "${COMPREPLY[@]}"
    printf '\n'
    COMPREPLY=()
    return 0
  fi

  for candidate in "${COMPREPLY[@]-}"; do
    if [[ "$candidate" == */ ]]; then
      compopt -o nospace 2>/dev/null || true
      break
    fi
  done
}

# 保存原有设置并打开拼音补全。
# Save the original settings and enable completion.
_pinyintab_enable() {
  local command spec index
  _pinyintab_saved_specs=()
  index=0
  for command in "${_pinyintab_commands[@]}"; do
    spec="$(complete -p "$command" 2>/dev/null || true)"
    _pinyintab_saved_specs[$index]="$spec"
    index=$((index + 1))
  done

  if help complete 2>/dev/null | grep -q -- '-D'; then
    _pinyintab_saved_default="$(complete -p -D 2>/dev/null || true)"
    complete -o bashdefault -o default -F _pinyintab_complete -D
  fi
  # -D applies to arguments, not the command word. Bash 5's -I hook
  # is needed for ./pinyin<Tab>, including after a pipeline delimiter.
  if help complete 2>/dev/null | grep -q -- '-I'; then
    _pinyintab_saved_initial="$(complete -p -I 2>/dev/null || true)"
    complete -o bashdefault -o default -F _pinyintab_complete -I
  fi
  complete -o bashdefault -o default -F _pinyintab_complete \
    "${_pinyintab_commands[@]}"
  _pinyintab_bash_install_keys
  _pinyintab_active=1
}

# 关闭拼音补全并恢复原有设置。
# Restore the previous completion settings.
_pinyintab_disable() {
  local command spec index
  if help complete 2>/dev/null | grep -q -- '-D'; then
    complete -r -D 2>/dev/null || true
    if [[ -n "$_pinyintab_saved_default" ]]; then
      eval "$_pinyintab_saved_default"
    fi
  fi
  if help complete 2>/dev/null | grep -q -- '-I'; then
    complete -r -I 2>/dev/null || true
    if [[ -n "$_pinyintab_saved_initial" ]]; then
      eval "$_pinyintab_saved_initial"
    fi
  fi

  index=0
  for command in "${_pinyintab_commands[@]}"; do
    complete -r "$command" 2>/dev/null || true
    spec="${_pinyintab_saved_specs[$index]}"
    if [[ -n "$spec" ]]; then
      eval "$spec"
    fi
    index=$((index + 1))
  done
  _pinyintab_bash_restore_keys
  _pinyintab_active=0
}

source "$_pinyintab_dir/activation.sh"

# 按用户的指令开关补全或运行程序。
# Handle shell state locally and forward other commands.
ptab() {
  # Shell state commands accept no operands; reject typos before changing state.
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
      if [[ $# == 0 ]] &&
        _pinyintab_has_legacy_call \
          "${BASH_SOURCE[1]-}" "${BASH_LINENO[0]-}"; then
        _pinyintab_legacy_on
      else
        _pinyintab_policy_on "$@"
      fi
      ;;
    off) _pinyintab_policy_off ;;
    status) _pinyintab_policy_status Bash ;;
    doctor)
      "$_pinyintab_binary" doctor
      echo "shell: bash ${BASH_VERSION}"
      ptab status
      ;;
    version | --version | -V)
      "$_pinyintab_binary" version
      ;;
    alias | complete | complete-command | update)
      "$_pinyintab_binary" "$@"
      ;;
    help | --help | -h | '')
      # One binary-owned reference keeps help consistent across both shells.
      if [[ $# -gt 0 ]]; then shift; fi
      "$_pinyintab_binary" help "$@"
      ;;
    *)
      printf '%s\n' "error: unknown command: $1" "Try 'ptab --help'." >&2
      return 2
      ;;
  esac
}

if [[ $- == *i* && ${_pinyintab_prompt_registered:-0} == 0 ]]; then
  if [[ "$(declare -p PROMPT_COMMAND 2>/dev/null)" == 'declare -a'* ]]; then
    PROMPT_COMMAND+=(_pinyintab_prompt_sync)
  else
    # 这个分支只处理字符串，数组在上一个分支单独处理。
    # shellcheck disable=SC2178,SC2128
    PROMPT_COMMAND="_pinyintab_prompt_sync${PROMPT_COMMAND:+;${PROMPT_COMMAND}}"
  fi
  _pinyintab_prompt_registered=1
fi
_pinyintab_sync
