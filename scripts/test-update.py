#!/usr/bin/env python3
"""Offline update tests: fake transport, real archives, real install transaction.

All writes, including the mock installation and HOME, live in one temporary
directory. No GitHub credentials, current shell or real installation are used.
"""

import hashlib
import io
import json
import os
import pty
import shutil
import subprocess
import tarfile
import tempfile
from pathlib import Path


PROJECT = Path(__file__).resolve().parent.parent
CHECKS = 0


# 搭建一次更新所需的临时安装环境。
# Create a disposable installation for an update.
def fixture(
    root,
    *,
    tag="v0.6.0",
    bad_hash=False,
    fail_download=False,
    bad_doctor=False,
    missing=False,
    unsafe=False,
    link=False,
    http2_error="",
    error_code=16,
    fail_fallback=False,
):
    prefix = root / "prefix"
    share = prefix / "share/pinyintab"
    share.mkdir(parents=True)
    (prefix / "bin").mkdir()
    old_binary = prefix / "bin/ptab"
    old_binary.write_text("#!/bin/sh\necho 'PinyinTab 0.5.1'\n")
    old_binary.chmod(0o755)
    (share / "pinyintab.bash").write_text("old integration\n")
    (share / "personal.toml").write_text("keep = true\n")
    (root / "home").mkdir()
    (root / "home/.zshrc").write_text("# unchanged startup\n")
    state = root / "home/.local/state/pinyintab"
    state.mkdir(parents=True)
    (state / "activation").write_text("startup\n")
    target = (
        "aarch64-apple-darwin"
        if os.uname().sysname == "Darwin"
        else "x86_64-unknown-linux-gnu"
    )
    name = f"pinyintab-{tag}-{target}"
    package = root / name
    (package / "bin").mkdir(parents=True)
    (package / "shell").mkdir()
    binary = package / "bin/ptab"
    binary.write_text(
        "#!/bin/sh\n"
        + ('[ "$1" != doctor ] || exit 1\n' if bad_doctor else "")
        + f"echo 'PinyinTab {tag[1:]}'\n"
    )
    binary.chmod(0o755)
    for source in [
        "common.sh",
        "commands.sh",
        "pinyintab.bash",
        "pinyintab.zsh",
        "keybindings.bash",
        "keybindings.zsh",
        "activation.sh",
    ]:
        shutil.copy2(PROJECT / "shell" / source, package / "shell" / source)
    shutil.copy2(PROJECT / "scripts/install-online.sh", package / "update.sh")
    shutil.copy2(PROJECT / "scripts/apply-update.sh", package / "apply-update.sh")
    shutil.copy2(PROJECT / "uninstall.sh", package / "uninstall.sh")
    if missing:
        (package / "shell/keybindings.zsh").unlink()
    archive = root / f"{name}.tar.gz"
    with tarfile.open(archive, "w:gz") as output:
        output.add(package, arcname=name)
        if unsafe:
            item = tarfile.TarInfo(f"{name}/../../escape")
            item.size = 4
            output.addfile(item, io.BytesIO(b"bad!"))
        if link:
            item = tarfile.TarInfo(f"{name}/symlink")
            item.type = tarfile.SYMTYPE
            item.linkname = "/tmp"
            output.addfile(item)
    digest = "0" * 64 if bad_hash else hashlib.sha256(archive.read_bytes()).hexdigest()
    (root / f"{name}.tar.gz.sha256").write_text(f"{digest}  {name}.tar.gz\n")
    (root / "metadata").write_text(json.dumps({"tag_name": tag}))
    tools = root / "tools"
    tools.mkdir()
    mock = tools / "curl"
    mock.write_text("""#!/usr/bin/env python3
import os, pathlib, shutil, sys
root = pathlib.Path(os.environ["UPDATE_FIXTURE"])
args = sys.argv[1:]
url = next((word for word in args if word.startswith("https://")), "")
with (root / "requests").open("a") as stream:
    stream.write(url + "\\n")
with (root / "curl-args").open("a") as stream:
    import json
    stream.write(json.dumps(args) + "\\n")
if os.environ.get("FAIL_DOWNLOAD") == "1":
    sys.exit(28)
output = pathlib.Path(args[args.index("-o") + 1])
kind = "metadata" if url.endswith("/releases/latest") else (
    "checksum" if url.endswith(".sha256") else "archive"
)
if os.environ["MOCK_HTTP2_ERROR"] == kind and (
        "--http1.1" not in args or os.environ["MOCK_FAIL_FALLBACK"] == "1"):
    output.write_bytes(b"partial download")
    print("curl: simulated HTTP/2 error", file=sys.stderr)
    sys.exit(int(os.environ["MOCK_HTTP2_CODE"]))
if url.endswith("/releases/latest"):
    shutil.copyfile(root / "metadata", output)
else:
    shutil.copyfile(root / url.rsplit("/", 1)[-1], output)
""")
    mock.chmod(0o755)
    scratch = root / "scratch"
    scratch.mkdir()
    env = dict(
        os.environ,
        HOME=str(root / "home"),
        TMPDIR=str(scratch),
        PINYINTAB_INSTALL_ROOT=str(prefix),
        UPDATE_FIXTURE=str(root),
        PATH=str(tools) + os.pathsep + os.environ["PATH"],
        FAIL_DOWNLOAD="1" if fail_download else "0",
        MOCK_HTTP2_ERROR=http2_error,
        MOCK_HTTP2_CODE=str(error_code),
        MOCK_FAIL_FALLBACK="1" if fail_fallback else "0",
        TERM="xterm",
    )
    env.pop("PINYINTAB_REPOSITORY", None)
    return prefix, env, scratch


# 运行一个更新场景并检查结果。
# Exercise one update scenario.
def run_case(
    label,
    *,
    current="0.5.1",
    success=True,
    changed=True,
    locked=False,
    tty=False,
    **options,
):
    global CHECKS
    with tempfile.TemporaryDirectory(prefix="pinyintab-update-test-") as directory:
        root = Path(directory)
        prefix, env, scratch = fixture(root, **options)
        if locked:
            (prefix / ".pinyintab-update-lock").mkdir()
        command = [
            "bash",
            str(PROJECT / "scripts/install-online.sh"),
            "--update",
            current,
        ]
        if tty:
            master, slave = pty.openpty()
            try:
                result = subprocess.run(
                    command,
                    env=env,
                    stdout=subprocess.PIPE,
                    stderr=slave,
                    text=True,
                    timeout=20,
                )
            finally:
                os.close(slave)
                os.close(master)
        else:
            result = subprocess.run(command, env=env, capture_output=True, text=True)
        assert (result.returncode == 0) == success, (
            label,
            result.stdout,
            result.stderr,
        )
        calls = [
            json.loads(line) for line in (root / "curl-args").read_text().splitlines()
        ]
        assert sum("--progress-bar" in call for call in calls) == int(tty), (
            label,
            calls,
        )
        fallback = [call for call in calls if "--http1.1" in call]
        assert len(fallback) == int(bool(options.get("http2_error"))), (label, calls)
        if fallback:
            call = fallback[0]
            assert call[call.index("--retry") + 1] == "0", (label, call)
            assert (
                "--tlsv1.2" in call and call[call.index("--proto") + 1] == "=https"
            ), (label, call)
        if not tty:
            assert "[1/4]" in result.stderr
            if changed and success:
                assert (
                    "[2/4]" in result.stderr
                    and "[3/4]" in result.stderr
                    and "[4/4]" in result.stderr
                )
            if options.get("fail_fallback"):
                assert (
                    "installed files were not changed" in result.stderr
                    and "[4/4]" not in result.stderr
                )
        expected = options.get("tag", "v0.6.0")[1:] if changed and success else "0.5.1"
        actual = subprocess.check_output(
            [str(prefix / "bin/ptab"), "version"], text=True
        )
        assert actual.strip() == f"PinyinTab {expected}", (label, actual)
        assert (
            prefix / "share/pinyintab/personal.toml"
        ).read_text() == "keep = true\n", label
        assert (root / "home/.zshrc").read_text() == "# unchanged startup\n", label
        assert (
            root / "home/.local/state/pinyintab/activation"
        ).read_text() == "startup\n", label
        assert not list(scratch.iterdir()), (label, "download staging was not cleaned")
        assert not list(prefix.glob(".pinyintab-update.*")), (
            label,
            "transaction staging remains",
        )
        if not locked:
            assert not (prefix / ".pinyintab-update-lock").exists(), label
        if changed and success:
            assert (prefix / "share/pinyintab/update.sh").is_file(), label
            assert (prefix / "share/pinyintab/pinyintab.bash").read_bytes() == (
                PROJECT / "shell/pinyintab.bash"
            ).read_bytes()
            assert (prefix / "share/pinyintab/activation.sh").read_bytes() == (
                PROJECT / "shell/activation.sh"
            ).read_bytes()
            assert (prefix / "share/pinyintab/common.sh").read_bytes() == (
                PROJECT / "shell/common.sh"
            ).read_bytes()
            assert (prefix / "share/pinyintab/commands.sh").read_bytes() == (
                PROJECT / "shell/commands.sh"
            ).read_bytes()
        else:
            assert (
                prefix / "share/pinyintab/pinyintab.bash"
            ).read_text() == "old integration\n", label
        assert not (root / "escape").exists(), label
        if not changed and success:
            assert len((root / "requests").read_text().splitlines()) == 1, label
        CHECKS += 1


# 更新前覆盖一个函数，只有在同一个 Shell 重读脚本时才会恢复。
# An old function disappears only if the calling shell sources the new files.
def check_reload(shell, mode, outcome):
    global CHECKS
    with tempfile.TemporaryDirectory(prefix="ptab reload ") as directory:
        root = Path(directory)
        prefix, env, _ = fixture(
            root,
            tag="v0.0.1" if outcome == "unchanged" else "v99.0.0",
            bad_hash=outcome == "failed",
        )
        share = prefix / "share/pinyintab"
        shutil.copytree(PROJECT / "shell", share, dirs_exist_ok=True)
        shutil.copy2(PROJECT / "scripts/install-online.sh", share / "update.sh")
        shutil.copy2(PROJECT / "target/release/ptab", prefix / "bin/ptab")
        state = root / "home/.local/state"
        env.update(
            PINYINTAB_BINARY=str(prefix / "bin/ptab"),
            XDG_STATE_HOME=str(state),
            ZDOTDIR=env["HOME"],
        )
        if mode != "startup":
            (state / "pinyintab/activation").write_text("off\n")
        setup = """
        if [ -n "${ZSH_VERSION-}" ]; then
          bindkey '^Xc' beginning-of-line
          before=$(bindkey '^Xc')
        else
          bind '"\\C-xc":beginning-of-line'
          before=$(bind -p)
        fi
        source "$1" || exit 10
        if [ "$2" = current ]; then ptab on || exit 11; fi
        _pinyintab_policy_status() { echo OLD_WRAPPER; }
        if ptab update; then
          [ "$3" != failed ] || exit 12
        else
          [ "$3" = failed ] || exit 13
        fi
        ptab status
        [ "$_pinyintab_mode" = "$2" ] || exit 14
        ptab off || exit 15
        if [ -n "${ZSH_VERSION-}" ]; then
          [ "$before" = "$(bindkey '^Xc')" ] || exit 16
        else
          [ "$before" = "$(bind -p)" ] || exit 17
        fi
        """
        flags = ["-f", "-ic"] if shell == "zsh" else ["--norc", "-ic"]
        command = [
            shell, *flags, setup, "test", str(share / f"pinyintab.{shell}"),
            mode, outcome,
        ]
        result = subprocess.run(
            command, env=env, capture_output=True, text=True, timeout=30
        )
        assert result.returncode == 0, (command, result.stdout, result.stderr)
        assert ("OLD_WRAPPER" in result.stdout) == (outcome != "changed")
        assert ("reloaded in this" in result.stdout) == (outcome == "changed")
        assert "Restart the terminal" not in result.stdout
        CHECKS += 1


# 检查更新成功和失败时的处理。
# Exercise successful and failed updates.
def main():
    global CHECKS
    for shell in ["bash", "zsh"]:
        if not shutil.which(shell):
            continue
        for mode in ["current", "startup", "off"]:
            check_reload(shell, mode, "changed")
        for outcome in ["failed", "unchanged"]:
            check_reload(shell, "current", outcome)
    run_case("verified update")
    run_case("interactive download uses curl progress bar", tty=True)
    run_case("same version", current="0.6.0", changed=False)
    run_case("no downgrade", current="0.7.0", changed=False)
    run_case("numeric ordering", current="0.9.0", tag="v0.10.0")
    run_case("network failure", fail_download=True, success=False)
    run_case("HTTP/2 metadata fallback", http2_error="metadata")
    run_case("HTTP/2 archive fallback", http2_error="archive")
    run_case("HTTP/2 checksum stream fallback", http2_error="checksum", error_code=92)
    run_case(
        "HTTP/1.1 fallback fails",
        http2_error="archive",
        fail_fallback=True,
        success=False,
    )
    run_case("bad checksum", bad_hash=True, success=False)
    run_case("startup check rollback", bad_doctor=True, success=False)
    run_case("missing helper", missing=True, success=False)
    run_case("traversal rejected", unsafe=True, success=False)
    run_case("links rejected", link=True, success=False)
    run_case("unsupported release tag", tag="v0.6.0-rc1", success=False)
    run_case("concurrent update", locked=True, success=False)
    # Exercise the real Rust dispatcher and both loaded shell wrappers. The
    # current executable locates its own prefix, not a caller-supplied one.
    for entry in ["binary", "bash", "zsh"]:
        if entry != "binary" and not shutil.which(entry):
            continue
        with tempfile.TemporaryDirectory(
            prefix="pinyintab-update-dispatch-"
        ) as directory:
            root = Path(directory)
            prefix, env, scratch = fixture(root, tag="v99.0.0")
            binary = prefix / "bin/ptab"
            shutil.copy2(PROJECT / "target/release/ptab", binary)
            shutil.copy2(
                PROJECT / "scripts/install-online.sh",
                prefix / "share/pinyintab/update.sh",
            )
            env["PINYINTAB_BINARY"] = str(binary)
            env["PINYINTAB_INSTALL_ROOT"] = "/pinyintab-wrong-prefix-must-not-be-used"
            command = [str(binary), "update"]
            if entry != "binary":
                integration = PROJECT / f"shell/pinyintab.{entry}"
                command = [
                    entry,
                    "-c",
                    'source "$1"; ptab update',
                    "test",
                    str(integration),
                ]
            result = subprocess.run(command, env=env, capture_output=True, text=True)
            assert result.returncode == 0, (entry, result.stdout, result.stderr)
            assert (
                subprocess.check_output([str(binary), "version"], text=True).strip()
                == "PinyinTab 99.0.0"
            )
            assert not list(scratch.iterdir()), entry
            CHECKS += 1
    print(
        f"PASS: {CHECKS} offline update checks (download, SHA-256, rollback, cleanup, configuration)"
    )


if __name__ == "__main__":
    main()
