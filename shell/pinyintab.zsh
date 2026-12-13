# PinyinTab Zsh integration. Source this file; do not execute it directly.

typeset -g _pinyintab_binary="${PINYINTAB_BINARY:-$HOME/.local/bin/ptab}"
typeset -gi _pinyintab_active=0
typeset -gA _pinyintab_saved_comps
typeset -g _pinyintab_saved_default=""
typeset -g _pinyintab_saved_command=""
typeset -g _pinyintab_saved_redirect=""
_pinyintab_dir="${${(%):-%x}:A:h}"
source "$_pinyintab_dir/commands.sh"
source "$_pinyintab_dir/keybindings.zsh"

# Preserve ordinary executable/PATH completion when no path was typed.
# 判断该补命令名还是可运行的路径。
# Choose between command names and executable paths.
_pinyintab_zsh_command() {
  if [[ "$PREFIX" != */* ]]; then
    if [[ -n "$_pinyintab_saved_command" ]]; then
      "$_pinyintab_saved_command" "$@"
    else
      _command_names "$@"
    fi
    return
  fi
  local _pinyintab_context_filter=--executables
  _pinyintab_zsh_complete
}

# 只在重定向需要文件名时查找路径。
# Request paths only for file redirections.
_pinyintab_zsh_redirect() {
  # The redirect hook also receives heredoc delimiters and file descriptors.
  # Only operators whose operand is a path may query the filesystem.
  case "${compstate[redirect]-}" in
    '<' | '>' | '>>' | '<>' | '>|' | '&>' | '&>>') ;;
    *) return 0 ;;
  esac
  local _pinyintab_context_filter=--paths
  _pinyintab_zsh_complete
}

# Store the longest literal prefix shared by every candidate in REPLY.
# Zsh calculates insertion text from real filenames, not from their Pinyin
# aliases. Knowing this prefix lets us avoid deleting a semantic query such as
# `t` when its candidates are the unrelated real names `test/` and `图片/`.
# 找出所有候选名字相同的开头。
# Find the literal prefix shared by all candidates.
_pinyintab_common_prefix() {
  local prefix="${1:-}" candidate
  shift || return 0

  for candidate in "$@"; do
    while [[ -n "$prefix" && "$candidate" != "$prefix"* ]]; do
      prefix="${prefix[1,-2]}"
    done
  done

  REPLY="$prefix"
}

# 把输入交给程序并把结果送回终端。
# Collect and display matching paths in Zsh.
_pinyintab_zsh_complete() {
  local output
  local -a candidates
  _pinyintab_did_complete=1

  if [[ ! -x "$_pinyintab_binary" ]]; then
    return 0
  fi
  output="$(_pinyintab_zsh_request "$PREFIX")" || return 0
  if [[ -z "$output" ]]; then
    return 0
  fi

  # 每一行都是一个完整的文件名。
  candidates=("${(@f)output}")
  if _pinyintab_list_only "$PREFIX" "${candidates[@]}"; then
    _message -r "${(j:  :)candidates}"
    return 0
  fi
  _pinyintab_insert "${candidates[@]}"
}

# 按当前输入类型向程序请求候选。
# Request candidates for the current Zsh context.
_pinyintab_zsh_request() {
  local current="$1"
  local cursor
  local -a request_words

  if [[ -n "${_pinyintab_context_filter-}" ]]; then
    "$_pinyintab_binary" complete --language "$_pinyintab_language" \
      "$PWD" "$current" "$_pinyintab_context_filter" 2>/dev/null
    return
  fi

  request_words=("${words[@]}")
  cursor=${CURRENT:-${#words[@]}}
  request_words[$cursor]="$current"
  # Zsh 从 1 开始计数。Rust 从 0 开始。
  "$_pinyintab_binary" complete-command --language "$_pinyintab_language" \
    "$PWD" "$((cursor - 1))" "${request_words[@]}" 2>/dev/null
}

# 判断这次是否只该列出候选。
# Decide whether to list candidates without inserting text.
_pinyintab_list_only() {
  local current="$1"
  local REPLY
  shift
  if (( $# < 2 )); then
    return 1
  fi
  if [[ "$_pinyintab_language" != auto ]]; then
    return 0
  fi

  _pinyintab_common_prefix "$@"
  if [[ -z "$REPLY" ]]; then
    return 0
  fi
  [[ "$current" == "$REPLY"* && "$current" != "$REPLY" ]]
}

# 将候选交给终端写回输入行。
# Pass candidates to Zsh for insertion.
_pinyintab_insert() {
  local candidate
  local -a files directories
  for candidate in "$@"; do
    if [[ "$candidate" == */ ]]; then
      directories+=("$candidate")
    else
      files+=("$candidate")
    fi
  done

  if (( ${#files[@]} > 0 )); then
    compadd -U -f -- "${files[@]}"
  fi
  if (( ${#directories[@]} > 0 )); then
    compadd -U -f -S '' -- "${directories[@]}"
  fi
  return 0
}

# 保存原有补全方式并启用拼音补全。
# Save the original settings and enable completion.
_pinyintab_enable() {
  local command
  if ((! $+functions[compdef])); then
    autoload -Uz compinit
    compinit -D || return 1
  fi

  _pinyintab_saved_comps=()
  for command in "${_pinyintab_commands[@]}"; do
    _pinyintab_saved_comps[$command]="${_comps[$command]-}"
    compdef _pinyintab_zsh_complete "$command"
  done

  _pinyintab_saved_default="${_comps[-default-]-}"
  _comps[-default-]=_pinyintab_zsh_complete
  _pinyintab_saved_command="${_comps[-command-]-}"
  _pinyintab_saved_redirect="${_comps[-redirect-]-}"
  _comps[-command-]=_pinyintab_zsh_command
  _comps[-redirect-]=_pinyintab_zsh_redirect
  _pinyintab_zsh_install_keys
  _pinyintab_active=1
}

# 恢复原来的补全方式和快捷键。
# Restore the previous completion settings.
_pinyintab_disable() {
  local command previous
  for command in "${_pinyintab_commands[@]}"; do
    compdef -d "$command"
    previous="${_pinyintab_saved_comps[$command]-}"
    [[ -n "$previous" ]] && compdef "$previous" "$command"
  done

  unset '_comps[-default-]'
  [[ -n "$_pinyintab_saved_default" ]] &&
    _comps[-default-]="$_pinyintab_saved_default"
  unset '_comps[-command-]' '_comps[-redirect-]'
  [[ -n "$_pinyintab_saved_command" ]] &&
    _comps[-command-]="$_pinyintab_saved_command"
  [[ -n "$_pinyintab_saved_redirect" ]] &&
    _comps[-redirect-]="$_pinyintab_saved_redirect"
  _pinyintab_zsh_restore_keys
  _pinyintab_active=0
}

source "$_pinyintab_dir/activation.sh"

# 按用户的指令开关补全或运行程序。
# Handle shell state locally and forward other commands.
ptab() {
  local caller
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
      caller="${funcfiletrace[1]-}"
      if [[ $# == 0 ]] &&
        _pinyintab_has_legacy_call "${caller%:*}" "${caller##*:}"; then
        _pinyintab_legacy_on
      else
        _pinyintab_policy_on "$@"
      fi
      ;;
    off) _pinyintab_policy_off ;;
    status) _pinyintab_policy_status Zsh ;;
    doctor)
      "$_pinyintab_binary" doctor
      echo "shell: zsh ${ZSH_VERSION}"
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

if [[ -o interactive ]]; then
  autoload -Uz add-zsh-hook
  add-zsh-hook precmd _pinyintab_zsh_prompt_sync
fi
_pinyintab_sync
