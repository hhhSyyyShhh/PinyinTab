# PinyinTab Zsh integration. Source this file; do not execute it directly.

typeset -g _pinyintab_binary="${PINYINTAB_BINARY:-$HOME/.local/bin/ptab}"
typeset -gi _pinyintab_active=0
typeset -gA _pinyintab_saved_comps
typeset -g _pinyintab_saved_default=""
typeset -g _pinyintab_saved_command=""
typeset -g _pinyintab_saved_redirect=""
typeset -ga _pinyintab_commands
_pinyintab_commands=(
  cd python python3 python3.10 python3.11 python3.12 python3.13 python3.14
  cat vim vi nano less head tail
  cp mv rm touch mkdir rmdir java javac julia node ruby perl bash sh
  cargo rustc gcc clang swift swiftc
  ls stat file wc sort uniq diff du find grep egrep fgrep sed awk gawk
  chmod chown chgrp ln readlink realpath tee cut tr tar gzip gunzip unzip
  sudo env command exec source pushd zsh
)
((${+PINYINTAB_EXTRA_COMMANDS})) &&
  _pinyintab_commands+=("${PINYINTAB_EXTRA_COMMANDS[@]}")
source "${${(%):-%x}:A:h}/keybindings.zsh"

# Preserve ordinary executable/PATH completion when no path was typed.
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

_pinyintab_zsh_complete() {
  local current candidate output common_prefix cursor
  local -a candidates directories files request_words
  current="$PREFIX"
  _pinyintab_did_complete=1

  [[ -x "$_pinyintab_binary" ]] || return 0
  if [[ -n "${_pinyintab_context_filter-}" ]]; then
    output="$(
      "$_pinyintab_binary" complete --language "$_pinyintab_language" \
        "$PWD" "$current" "$_pinyintab_context_filter" 2>/dev/null
    )"
  else
    request_words=("${words[@]}")
    cursor=${CURRENT:-${#words[@]}}
    request_words[$cursor]="$current"
    output="$(
      "$_pinyintab_binary" complete-command --language "$_pinyintab_language" \
        "$PWD" "$((cursor - 1))" "${request_words[@]}" 2>/dev/null
    )"
  fi
  [[ -n "$output" ]] || return 0
  candidates=("${(@f)output}")
  # An empty result must never be passed as a candidate to compadd.
  ((${#candidates[@]} > 0)) || return 0
  # -U is required because the real Chinese candidate does not literally start
  # with the pinyin text currently present in PREFIX.
  #
  # When several semantic matches have no safe literal extension, passing them
  # directly to compadd would erase part or all of the user's Pinyin. Display a
  # read-only candidate list instead; after the user types enough to make the
  # result unique, the normal compadd path below inserts the real filename.
  if ((${#candidates[@]} > 1)); then
    if [[ "$_pinyintab_language" != auto ]]; then
      # Explicit cross-script switches must not replace a complete Chinese
      # name with the accidental Latin common prefix of several counterparts.
      _message -r "${(j:  :)candidates}"
      return 0
    fi
    _pinyintab_common_prefix "${candidates[@]}"
    common_prefix="$REPLY"
    if [[ -z "$common_prefix" ||
      ("$current" == "$common_prefix"* &&
      "$current" != "$common_prefix") ]]; then
      _message -r "${(j:  :)candidates}"
      return 0
    fi
  fi

  for candidate in "${candidates[@]}"; do
    if [[ "$candidate" == */ ]]; then
      directories+=("$candidate")
    else
      files+=("$candidate")
    fi
  done
  ((${#files[@]} > 0)) && compadd -U -f -- "${files[@]}"
  ((${#directories[@]} > 0)) && compadd -U -f -S '' -- "${directories[@]}"
  return 0
}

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

source "${${(%):-%x}:A:h}/activation.sh"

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
