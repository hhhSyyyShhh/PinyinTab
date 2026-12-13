#!/usr/bin/env bash
set -euo pipefail

project_dir="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
temporary_root="$(mktemp -d "${TMPDIR:-/tmp}/pinyintab-install-test.XXXXXX")"
trap 'rm -rf -- "$temporary_root"' EXIT

export HOME="$temporary_root/home"
export PINYINTAB_INSTALL_ROOT="$HOME/.local"
unset XDG_STATE_HOME
mkdir -p "$HOME"
printf '%s\n' 'export PINYINTAB_TEST_SETTING=preserved' >"$HOME/.bashrc"

# 显示检查失败的原因并退出。
# Report a failure and stop the test.
fail() {
  echo "FAIL: $*" >&2
  exit 1
}

# 新开一个 Bash 读取启动配置并查看状态。
# Load the startup file in a fresh Bash and check status.
status_in_clean_bash() {
  bash --noprofile --norc -c 'source "$HOME/.bashrc"; ptab status'
}

[[ -x "$project_dir/target/release/ptab" ]] || {
  echo "error: build target/release/ptab before running this test" >&2
  exit 2
}

# A normal installation must load the management command without taking over
# completion in every newly opened shell.
message="$("$project_dir/install.sh" --shell bash)"
grep -Fq '新开一个终端' <<<"$message" || fail "missing restart instructions"
grep -Fq 'ptab status' <<<"$message" || fail "missing verification step"
integration="$HOME/.local/share/pinyintab/pinyintab.bash"
printf -v reload 'source %q' "$integration"
grep -Fq "$reload" <<<"$message" || fail "incorrect reload command"
bash --noprofile --norc -c '
  source "$1"
  ptab on >/dev/null
  ptab status
' bash "$integration" | grep -Fq 'ON (Bash)' || fail "same-session reload failed"
[[ -x "$HOME/.local/bin/ptab" ]] || fail "binary was not installed"
[[ -f "$HOME/.local/share/pinyintab/pinyintab.bash" ]] || fail "Bash integration was not installed"
[[ -f "$HOME/.local/share/pinyintab/keybindings.bash" ]] || fail "Bash keybindings were not installed"
[[ -f "$HOME/.local/share/pinyintab/activation.sh" ]] || fail "activation helper was not installed"
[[ -f "$HOME/.local/share/pinyintab/common.sh" ]] || fail "shared entry is missing"
[[ -f "$HOME/.local/share/pinyintab/commands.sh" ]] || fail "command list was not installed"
[[ -x "$HOME/.local/share/pinyintab/uninstall.sh" ]] || fail "installed uninstaller is missing"
[[ -x "$HOME/.local/share/pinyintab/update.sh" ]] || fail "installed updater is missing"
grep -Fq '# >>> PinyinTab >>>' "$HOME/.bashrc" || fail "managed startup block is missing"
if grep -Fq 'ptab on >/dev/null' "$HOME/.bashrc"; then
  fail "default installation enabled completion automatically"
fi
[[ "$(status_in_clean_bash)" == 'PinyinTab completion: OFF (Bash)' ]] || {
  fail "new Bash session did not start with completion disabled"
}

# Automatic activation remains available as an explicit opt-in. Reinstalling
# must replace, rather than duplicate, the managed configuration block.
"$project_dir/install.sh" --shell bash --enable-on-startup >/dev/null
[[ "$(grep -Fc '# >>> PinyinTab >>>' "$HOME/.bashrc")" == 1 ]] || {
  fail "managed startup block was duplicated"
}
[[ "$(status_in_clean_bash)" == 'PinyinTab completion: ON (Bash) [startup]' ]] || {
  fail "opt-in Bash session did not start with completion enabled"
}

# Reinstalling removes legacy unconditional startup lines, but keeps a
# preference explicitly saved by the user or installer.
"$project_dir/install.sh" --shell bash >/dev/null
if grep -Fq 'ptab on >/dev/null' "$HOME/.bashrc"; then
  fail "reinstall did not remove the previous automatic activation"
fi
[[ "$(status_in_clean_bash)" == 'PinyinTab completion: ON (Bash) [startup]' ]] ||
  fail "reinstall lost the saved activation mode"
bash --noprofile --norc -c 'source "$HOME/.bashrc"; ptab off >/dev/null'
[[ "$(status_in_clean_bash)" == 'PinyinTab completion: OFF (Bash)' ]] ||
  fail "off did not cancel startup activation"
grep -Fq 'PINYINTAB_TEST_SETTING=preserved' "$HOME/.bashrc" || {
  fail "unrelated Bash configuration was not preserved"
}
grep -Fq 'PINYINTAB_TEST_SETTING=preserved' "$HOME/.bashrc.pinyintab.bak" || {
  fail "initial Bash configuration backup is missing"
}

if "$project_dir/install.sh" --no-modify-shell --enable-on-startup >/dev/null 2>&1; then
  fail "conflicting installer options were accepted"
fi

"$project_dir/uninstall.sh" >/dev/null
grep -Fq 'PINYINTAB_TEST_SETTING=preserved' "$HOME/.bashrc" || {
  fail "uninstaller removed unrelated Bash configuration"
}
if grep -Fq '# >>> PinyinTab >>>' "$HOME/.bashrc"; then
  fail "uninstaller left the managed startup block behind"
fi
[[ ! -e "$HOME/.local/bin/ptab" ]] || fail "uninstaller left the binary behind"
[[ ! -e "$HOME/.local/state/pinyintab/activation" ]] || fail "uninstaller left activation state behind"

if command -v zsh >/dev/null 2>&1; then
  export HOME="$temporary_root/zsh-home"
  export PINYINTAB_INSTALL_ROOT="$HOME/.local"
  mkdir -p "$HOME"
  : >"$HOME/.zshrc"

  "$project_dir/install.sh" --shell zsh >/dev/null
  zsh_status="$(zsh -f -c 'source "$HOME/.zshrc"; ptab status')"
  [[ "$zsh_status" == 'PinyinTab completion: OFF (Zsh)' ]] || {
    fail "new Zsh session did not start with completion disabled"
  }

  "$project_dir/install.sh" --shell zsh --enable-on-startup >/dev/null
  zsh_status="$(zsh -f -c 'source "$HOME/.zshrc"; ptab status')"
  [[ "$zsh_status" == 'PinyinTab completion: ON (Zsh) [startup]' ]] || {
    fail "opt-in Zsh session did not start with completion enabled"
  }

  # Zsh can intentionally keep its configuration outside HOME.
  export ZDOTDIR="$temporary_root/zsh-config"
  mkdir -p "$ZDOTDIR"
  printf '%s\n' 'export PINYINTAB_ZDOTDIR_PRESERVED=1' >"$ZDOTDIR/.zshrc"
  "$project_dir/install.sh" --shell zsh >/dev/null
  grep -Fq '# >>> PinyinTab >>>' "$ZDOTDIR/.zshrc" || fail "ZDOTDIR was ignored"
  bash "$HOME/.local/share/pinyintab/uninstall.sh" >/dev/null
  grep -Fq 'PINYINTAB_ZDOTDIR_PRESERVED=1' "$ZDOTDIR/.zshrc" || fail "ZDOTDIR user configuration was removed"
  if grep -Fq '# >>> PinyinTab >>>' "$ZDOTDIR/.zshrc"; then
    fail "ZDOTDIR managed block survived uninstall"
  fi
fi

echo "PASS: PinyinTab installer startup-policy tests"
