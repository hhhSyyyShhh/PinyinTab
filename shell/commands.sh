# 两种终端共用的命令清单。每行是一组用途相近的命令。
# Shared command list for both shells. Each row groups related tools.
_pinyintab_commands=(
  cd python python3 python3.10 python3.11 python3.12 python3.13 python3.14
  cat vim vi nano less head tail
  cp mv rm touch mkdir rmdir java javac julia node ruby perl bash sh
  cargo rustc gcc clang swift swiftc
  ls stat file wc sort uniq diff du find grep egrep fgrep sed awk gawk
  chmod chown chgrp ln readlink realpath tee cut tr tar gzip gunzip unzip
  sudo env command exec source pushd zsh
)
# 加载插件前可以用数组追加自己的命令。
# Users can register additional commands before sourcing the integration.
if typeset -p PINYINTAB_EXTRA_COMMANDS >/dev/null 2>&1; then
  _pinyintab_commands+=("${PINYINTAB_EXTRA_COMMANDS[@]}")
fi
