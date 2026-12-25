# PinyinTab Bash integration. Source this file; do not execute it directly.

_pinyintab_dir="${BASH_SOURCE[0]%/*}"
if [[ "$_pinyintab_dir" == "${BASH_SOURCE[0]}" ]]; then
  _pinyintab_dir=.
fi
_pinyintab_shell=Bash
_pinyintab_shell_version="bash $BASH_VERSION"
_pinyintab_saved_initial=""
_pinyintab_saved_specs=()

# shellcheck source=shell/common.sh
source "$_pinyintab_dir/common.sh" || return 1
source "$_pinyintab_dir/keybindings.bash" || return 1

# 把当前命令交给程序并收集补全结果。
# Collect completion results for the current Bash word.
_pinyintab_complete() {
  # 空行可能没有当前词。先验证编号，再访问数组。
  COMPREPLY=()
  if [[ ! ${COMP_CWORD-} =~ ^(0|[1-9][0-9]*)$ ]] ||
    ((COMP_CWORD >= ${#COMP_WORDS[@]})); then
    _pinyintab_next_language=auto
    return 0
  fi
  local current="${COMP_WORDS[COMP_CWORD]}"
  local language="$_pinyintab_next_language"
  local candidate

  _pinyintab_next_language=auto
  _pinyintab_did_complete=1
  if [[ ! -x "$_pinyintab_binary" ]]; then
    return 0
  fi

  # 按行接收候选，文件名里的空格也会保留。
  while IFS= read -r candidate; do
    COMPREPLY+=("$candidate")
  done < <(_pinyintab_request "$language")

  if [[ "$language" == auto ]]; then
    _pinyintab_cycle_directories "$current"
  fi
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
  complete -o filenames -o bashdefault -o default -F _pinyintab_complete \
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
