# Readline macros wrap its native `complete` action; no shell parser is added.
# Bash 5 is the released interactive target. Bash 3 keeps argument completion
# but does not install these widgets (it lacks bind -X and complete -I).
_pinyintab_saved_key_maps=()
_pinyintab_saved_key_sequences=()
_pinyintab_saved_key_types=()
_pinyintab_saved_key_values=()
_pinyintab_next_language=auto
_pinyintab_query_line=''
_pinyintab_query_point=0
_pinyintab_result_line=''
_pinyintab_result_point=0
_pinyintab_cycle=-1
_pinyintab_cycle_index=-1

# 记下原始输入，切换语言时按需还原。
# Save or restore input before completing.
_pinyintab_readline_before() {
  local language="$1"
  _pinyintab_cycle_index=-1
  if [[ "$_pinyintab_snapshot_valid" == 1 &&
    ( "$language" != auto || $_pinyintab_cycle -ge 0 ) &&
    "$READLINE_LINE" == "$_pinyintab_result_line" &&
    "$READLINE_POINT" == "$_pinyintab_result_point" ]]; then
    READLINE_LINE="$_pinyintab_query_line"
    READLINE_POINT=$_pinyintab_query_point
    if [[ "$language" == auto ]]; then
      _pinyintab_cycle_index=$_pinyintab_cycle
    fi
  else
    _pinyintab_query_line="$READLINE_LINE"
    _pinyintab_query_point=$READLINE_POINT
  fi
  _pinyintab_cycle=-1
  _pinyintab_next_language="$language"
  _pinyintab_did_complete=0
}

# 首次保留公共前缀，再按 Tab 时只把选中的目录交给 Readline。
# Keep normal first completion, then select one directory per repeated Tab.
_pinyintab_cycle_directories() {
  local index=$_pinyintab_cycle_index count=${#COMPREPLY[@]} path
  _pinyintab_cycle_index=-1
  [[ -n ${1##*/} ]] || return 0
  ((count > 1)) || return 0
  for path in "${COMPREPLY[@]}"; do
    [[ "$path" == */ ]] || return 0
  done

  if ((index >= 0)); then
    COMPREPLY=("${COMPREPLY[index % count]}")
  fi
  _pinyintab_cycle=$(( (index + 1) % count ))
}

# 按下补全键时选用自动模式。
# Request automatic language selection.
_pinyintab_readline_auto() {
  _pinyintab_readline_before auto
}

# 准备只查名字中含有汉字的项目。
# Request names containing Han characters.
_pinyintab_readline_chinese() {
  _pinyintab_readline_before chinese
}

# 准备只查名字中没有汉字的项目。
# Request names without Han characters.
_pinyintab_readline_english() {
  _pinyintab_readline_before english
}

# 记住补全后的命令和光标位置。
# Record the resulting buffer and cursor.
_pinyintab_readline_after() {
  _pinyintab_result_line="$READLINE_LINE"
  _pinyintab_result_point=$READLINE_POINT
  _pinyintab_snapshot_valid=$_pinyintab_did_complete
  _pinyintab_next_language=auto
}

# 保存一个快捷键原有的操作。
# Save one existing key binding.
_pinyintab_save_key() {
  local map="$1" key="$2" index="$3"
  local kind definition saved
  saved=''
  kind=''
  for kind in p s X; do
    while IFS= read -r definition; do
      if [[ "$definition" == "\"$key\":"* ]]; then
        saved="$definition"
        break
      fi
    done < <(bind -m "$map" -"$kind" 2>/dev/null)
    [[ -n "$saved" ]] && break
  done
  _pinyintab_saved_key_maps[$index]="$map"
  _pinyintab_saved_key_sequences[$index]="$key"
  _pinyintab_saved_key_types[$index]="$kind"
  _pinyintab_saved_key_values[$index]="$saved"
}

# 保存原按键并绑定补全和语言切换键。
# Save and install Readline bindings.
_pinyintab_bash_install_keys() {
  [[ $- == *i* && ${BASH_VERSINFO[0]} -ge 5 ]] || return 0
  local map key index=0
  _pinyintab_saved_key_maps=()
  _pinyintab_saved_key_sequences=()
  _pinyintab_saved_key_types=()
  _pinyintab_saved_key_values=()
  for map in emacs-standard vi-insert; do
    for key in '\C-i' '\C-xc' '\C-xe' '\C-xt' \
      '\C-xu' '\C-xv' '\C-xw' '\C-xy'; do
      _pinyintab_save_key "$map" "$key" "$index"
      index=$((index + 1))
    done
    bind -m "$map" -x '"\C-xt":_pinyintab_readline_auto'
    bind -m "$map" -x '"\C-xu":_pinyintab_readline_chinese'
    bind -m "$map" -x '"\C-xy":_pinyintab_readline_english'
    bind -m "$map" '"\C-xv":complete'
    bind -m "$map" -x '"\C-xw":_pinyintab_readline_after'
    bind -m "$map" '"\C-i":"\C-xt\C-xv\C-xw"'
    bind -m "$map" '"\C-xc":"\C-xu\C-xv\C-xw"'
    bind -m "$map" '"\C-xe":"\C-xy\C-xv\C-xw"'
  done
  _pinyintab_snapshot_valid=0
}

# 把改过的按键恢复到原来的设置。
# Restore the saved Readline bindings.
_pinyintab_bash_restore_keys() {
  local index map key kind value
  for ((index = 0; index < ${#_pinyintab_saved_key_maps[@]}; index++)); do
    map="${_pinyintab_saved_key_maps[$index]}"
    key="${_pinyintab_saved_key_sequences[$index]}"
    kind="${_pinyintab_saved_key_types[$index]}"
    value="${_pinyintab_saved_key_values[$index]}"
    bind -m "$map" -r "$key"
    if [[ -z "$value" ]]; then
      continue
    fi
    if [[ "$kind" == X ]]; then
      bind -m "$map" -x "$value"
    else
      bind -m "$map" "$value"
    fi
  done
  _pinyintab_saved_key_maps=()
  _pinyintab_snapshot_valid=0
  _pinyintab_next_language=auto
}
