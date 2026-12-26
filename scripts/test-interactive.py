#!/usr/bin/env python3
"""Real Tab-key regression tests. Only commands in disposable fixtures execute.

No third-party Python modules are required. A probe key reports Readline/ZLE's
actual edited buffer, so these tests exercise dispatch, quoting and insertion.
"""

import os
import pty
import select
import shlex
import shutil
import subprocess
import sys
import tempfile
import time
from pathlib import Path


class Terminal:
    # 打开临时终端并加载补全脚本。
    # Start an isolated terminal and load completion.
    def __init__(self, shell, root, integration, binary, vi_mode=False):
        self.master, slave = pty.openpty()
        env = dict(
            os.environ,
            HOME=str(root),
            XDG_CONFIG_HOME=str(root / ".config"),
            ZDOTDIR=str(root),
            TERM="xterm",
            PINYINTAB_BINARY=str(binary),
            LC_ALL=os.environ.get("PINYINTAB_TEST_LOCALE", "en_US.UTF-8"),
        )
        args = (
            [shell, "-f", "-i"]
            if shell.endswith("zsh")
            else [shell, "--noprofile", "--norc", "-i"]
        )
        if vi_mode and not shell.endswith("zsh"):
            args[-1:-1] = ["-o", "vi"]
        self.process = subprocess.Popen(
            args,
            stdin=slave,
            stdout=slave,
            stderr=slave,
            cwd=root,
            env=env,
            start_new_session=True,
        )
        os.close(slave)
        self.pending = b""
        if shell.endswith("zsh"):
            setup = "PROMPT='ptab> '; RPROMPT=''; _probe() { print -r -- __BUFFER_BEGIN__; print -r -- \"$BUFFER\"; print -r -- __BUFFER_END__; BUFFER=''; zle redisplay; }; zle -N _probe; bindkey '^X^G' _probe; "
            setup += "_original_selector() { LBUFFER+='RESTORED_KEY'; }; zle -N _original_selector; bindkey '^Xc' _original_selector; "
            if vi_mode:
                setup += "bindkey -v; bindkey -M viins '^X^G' _probe; bindkey -M viins '^Xc' _original_selector; "
        else:
            setup = "PS1='ptab> '; _probe() { printf '\\n__BUFFER_BEGIN__\\n%s\\n__BUFFER_END__\\n' \"$READLINE_LINE\"; READLINE_LINE=''; READLINE_POINT=0; }; bind -x '\"\\C-x\\C-g\":_probe'; "
            setup += 'bind \'"\\C-xc":"RESTORED_KEY"\'; '
        self.send(
            setup
            + "PINYINTAB_EXTRA_COMMANDS=(myviewer); source "
            + shlex.quote(str(integration))
            + "; ptab on; printf '\\n__READY_%s__\\n' OK\n"
        )
        startup = self.until(b"__READY_OK__")
        assert b"invalid keymap" not in startup, startup.decode(errors="replace")
        assert b"command not found" not in startup, startup.decode(errors="replace")

    # 模拟用户在终端里输入字符。
    # Write keystrokes to the terminal.
    def send(self, value):
        os.write(self.master, value.encode())

    # 等到终端发出指定标记或超时。
    # Read until the marker appears or the timeout expires.
    def until(self, marker, timeout=15):
        deadline = time.monotonic() + timeout
        while marker not in self.pending:
            if time.monotonic() > deadline:
                raise AssertionError(
                    f"terminal timeout for {marker!r}: {self.pending[-3000:]!r}"
                )
            if select.select([self.master], [], [], 0.1)[0]:
                self.pending += os.read(self.master, 65536)
        found, self.pending = self.pending.split(marker, 1)
        return found

    # 读取按键处理后的输入行。
    # Inspect the editing buffer after a key sequence.
    def probe(self, typed):
        self.send(typed + "\t\x18\x07")
        self.last_output = self.until(b"__BUFFER_BEGIN__\r\n")
        assert b"bad array subscript" not in self.last_output, self.last_output
        return self.until(b"\r\n__BUFFER_END__").decode().strip()

    # 关闭测试终端并回收子进程。
    # Close the terminal and reap its child.
    def close(self):
        self.process.terminate()
        try:
            self.process.wait(timeout=5)
        except subprocess.TimeoutExpired:
            self.process.kill()
            self.process.wait()
        os.close(self.master)


# 旧版 Bash 无法通过 READLINE_LINE 检查缓冲区，直接执行补全后的 cat。
# Verify the actual argument boundary on Bash versions without READLINE_LINE.
def check_legacy_bash_filename(shell, integration, binary):
    with tempfile.TemporaryDirectory(prefix="pinyintab-bash-") as name:
        root = Path(name)
        (root / "实验 记录.txt").write_text("PTAB_SPACED_FILE\n", encoding="utf-8")
        terminal = Terminal(shell, root, integration, binary)
        try:
            terminal.until(b"ptab> ")
            terminal.send("cat shiyan\t\n")
            output = terminal.until(b"ptab> ")
            assert b"\r\nPTAB_SPACED_FILE\r\n" in output, output
            terminal.send("exit\n")
        finally:
            terminal.close()
    print("PASS: cat reads a completed filename containing a space")


# 在真实终端逐项检查按键和补全结果。
# Verify key handling in a real terminal.
def main():
    project = Path(__file__).resolve().parent.parent
    binary = Path(
        os.environ.get("PINYINTAB_BINARY", project / "target/release/ptab")
    ).resolve()
    shell = shutil.which(sys.argv[1] if len(sys.argv) > 1 else "zsh")
    if not shell:
        raise SystemExit("requested shell is unavailable")
    if not shell.endswith("zsh"):
        supported = subprocess.run([shell, "-c", "complete -p -I"], capture_output=True)
        if b"invalid option" in supported.stderr:
            if os.environ.get("PINYINTAB_TEST_INTEGRATION"):
                raise SystemExit("FAIL: installed archive Tab suite requires Bash 5+")
            check_legacy_bash_filename(shell, project / "shell/pinyintab.bash", binary)
            print(
                "SKIP: command-position Tab requires Bash 5+"
            )
            return
    with tempfile.TemporaryDirectory(prefix="pinyintab-interactive-") as name:
        root = Path(name)
        program = root / "运行程序"
        program.write_text("#!/bin/sh\nprintf 'PTAB_EXEC_OK\\n'\n")
        program.chmod(0o755)
        (root / "运行说明.txt").write_text("not executable")
        (root / "测试目录").mkdir()
        (root / "测试目录" / "内部程序").write_bytes(program.read_bytes())
        (root / "测试目录" / "内部程序").chmod(0o755)
        (root / "说明.txt").write_text("hello\n")
        (root / "项目 说明.txt").write_text("hello\n")
        (root / "test").mkdir()
        (root / "重新.txt").touch()
        (root / "音乐会").mkdir()
        (root / "图片").mkdir()
        suffix = "zsh" if shell.endswith("zsh") else "bash"
        vi_mode = "--vi" in sys.argv[2:]
        integration = Path(
            os.environ.get(
                "PINYINTAB_TEST_INTEGRATION", project / "shell" / f"pinyintab.{suffix}"
            )
        ).resolve()
        terminal = Terminal(shell, root, integration, binary, vi_mode)
        config = root / ".config" / "pinyintab"
        config.mkdir(parents=True)
        (config / "rules.conf").write_text(
            "myviewer --label text\nmyviewer --input file\nmyviewer --cache dir\n"
        )
        # 两个同音目录和一个不匹配的目录，防止回填公共前缀后扩大范围。
        # Re-query the original word, not the broader shared prefix.
        for name in ["测视", "测试", "测量", "城市", "程式"]:
            (root / "demo" / name).mkdir(parents=True)
        (root / "demo" / "测试" / "资料").mkdir()
        cases = [
            ("cd demo/ceshi", "cd demo/测"),
            ("cd demo/ceshi\t", "cd demo/测视/"),
            ("cd demo/ceshi\t\t", "cd demo/测试/"),
            ("cd demo/ceshi\t\t\t", "cd demo/测视/"),
            ("cd demo/ceshi\t\t\tziliao", "cd demo/测试/资料/"),
            ("cd demo/cs\t", "cd demo/城市/"),
            ("cd demo/ceshi\t\t\x18c", "cd demo/测"),
            ("cd demo/chengshi\t", "cd demo/城市/"),
            ("cd demo/chengshi\t\t", "cd demo/程式/"),
            ("myviewer --username shuoming", "myviewer --username shuoming"),
            ("myviewer --label shuoming", "myviewer --label shuoming"),
            ("myviewer --input shuoming", "myviewer --input 说明.txt"),
            ("myviewer --input ceshimulu", "myviewer --input ceshimulu"),
            ("myviewer --cache ceshimulu", "myviewer --cache 测试目录/"),
            ("myviewer --cache shuoming", "myviewer --cache shuoming"),
            ("myviewer --label hello shuoming", "myviewer --label hello 说明.txt"),
            ("./yunxing", "./运行程序"),
            (f"../{root.name}/yunxing", f"../{root.name}/运行程序"),
            (f"{root}/yunxing", f"{root}/运行程序"),
            ("./ceshimulu/neibu", "./测试目录/内部程序"),
            ("true && ./yunxing", "true && ./运行程序"),
            ("printf ok | ./yunxing", "printf ok | ./运行程序"),
            ("sudo -u root ./yunxing", "sudo -u root ./运行程序"),
            ("cat ceshimulu", "cat 测试目录/"),
            ("cat < shuoming", "cat < 说明.txt"),
            ("cat << shuoming", "cat << shuoming"),
            ("cat >& shuoming", "cat >& shuoming"),
            ("printf ok > shuoming", "printf ok > 说明.txt"),
            ("grep hello shuoming", "grep hello 说明.txt"),
            ("grep -n hello shuoming", "grep -n hello 说明.txt"),
            ("grep shuoming", "grep shuoming"),
            ("sed shuoming", "sed shuoming"),
            ("awk shuoming", "awk shuoming"),
            ("find . -name shuoming", "find . -name shuoming"),
            ("chmod +x shuoming", "chmod +x 说明.txt"),
            ("head -n shuoming", "head -n shuoming"),
            ("cat chongxin.txt", "cat 重新.txt"),
            ("cp -S chongxin", "cp -S chongxin"),
            ("gcc -D chongxin", "gcc -D chongxin"),
            ("cp -t yinyuehui", "cp -t 音乐会/"),
            ("python3 -m shuoming", "python3 -m shuoming"),
            ("cd t", "cd test/"),
            ("cd tu", "cd 图片/"),
        ]
        cases += [
            (f"{cmd} shuoming", f"{cmd} 说明.txt")
            for cmd in [
                "ls",
                "stat",
                "file",
                "wc",
                "sort",
                "uniq",
                "diff",
                "du",
                "cp",
                "mv",
                "rm",
                "ln",
                "readlink",
                "realpath",
                "tee",
            ]
        ]
        if suffix == "bash":
            cases.insert(0, ("", ""))
        try:
            for typed, expected in cases:
                actual = terminal.probe(typed)
                assert actual == expected, (
                    f"{suffix}: {typed!r}: expected {expected!r}, got {actual!r}"
                )
            mixed = root / "Mixed资料"
            mixed.mkdir()
            (mixed / "C语言.c").write_text("/* source fixture, not executable */\n")
            mixed_source_cases = [
                "gcc mixedziliao/cyuyan",
                "gcc mixedzl/CYUYAN.C",
                "gcc Mixed资料/C语言",
            ]
            for typed in mixed_source_cases:
                actual = terminal.probe(typed)
                assert shlex.split(actual) == ["gcc", "Mixed资料/C语言.c"], (
                    suffix,
                    typed,
                    actual,
                )
            executable = mixed / "C语言"
            executable.write_text("#!/bin/sh\nprintf 'PTAB_NO_NEWLINE'\n")
            executable.chmod(0o755)
            mixed_collision_cases = [
                ("gcc mixedziliao/cyuyan.c", ["gcc", "Mixed资料/C语言.c"]),
                ("./mixedziliao/cyuyan", ["./Mixed资料/C语言"]),
            ]
            for typed, expected in mixed_collision_cases:
                actual = terminal.probe(typed)
                assert shlex.split(actual) == expected, (suffix, typed, actual)
            no_newline_checks = 0
            for mode in ("off", "on"):
                terminal.send(f"ptab {mode}; printf '\\n__MIXED_%s__\\n' READY\n")
                terminal.until(b"\r\n__MIXED_READY__\r\n")
                # Verify actual program output after execution, including the
                # boundary where the next prompt follows a missing newline.
                terminal.until(b"ptab> ")
                for _ in range(2):
                    terminal.send("./Mixed资料/C语言\n")
                    output = terminal.until(b"ptab> ")
                    assert output.count(b"PTAB_NO_NEWLINE") == 1, (suffix, mode, output)
                    no_newline_checks += 1
            spaced = terminal.probe("cat xiangmu")
            assert shlex.split(spaced) == ["cat", "项目 说明.txt"], repr(spaced)
            # Keep the four collision examples unambiguous. The earlier
            # 测试目录 has initials csml and is itself a valid `cs` candidate.
            (root / "测试目录").rename(root / "归档目录")
            for filename in ["c.py", "cs.py", "测试.py"]:
                (root / filename).touch()
            # Control-X is a prefix. Bare Control-C/E and typed letters remain
            # native; no timing threshold or Tab-prefix wait is introduced.
            selection_cases = [
                ("vim cs", ["vim", "cs.py"]),
                ("vim c.py", ["vim", "c.py"]),
                ("vim cs.py", ["vim", "cs.py"]),
                ("vim ceshi.py", ["vim", "测试.py"]),
                ("vim cs\t\x18c", ["vim", "测试.py"]),
                ("vim cs\t\x18c\x18e", ["vim", "cs.py"]),
                ("vim cs\x18c", ["vim", "测试.py"]),
                ("vim cs\tceshi", ["vim", "cs.py", "测试.py"]),
                ("vim cs\te", ["vim", "cs.py", "e"]),
                ("vim cs\t\x18c e", ["vim", "测试.py", "e"]),
                ("vim cs\t\x18c c.py", ["vim", "测试.py", "c.py"]),
                ("cd t\t\x18c", ["cd", "图片/"]),
                ("cd t\t\x18c\x18e", ["cd", "test/"]),
                ("grep cs\x18c", ["grep", "cs"]),
                ("cat << cs\x18c", ["cat", "<<", "cs"]),
            ]
            for typed, expected in selection_cases:
                actual = terminal.probe(typed)
                assert shlex.split(actual) == expected, (
                    f"{suffix} selection: {typed!r}: {actual!r}, expected {expected!r}"
                )
            for filename in [
                "cs1.py",
                "cs2.py",
                "cs3.py",
                "测试1.py",
                "测试2.py",
                "测试3.py",
            ]:
                (root / filename).touch()
            numbered_cases = [
                ("vim cs1.py\x18c", ["vim", "测试1.py"]),
                ("vim cs1.py\t\x18c\x18e", ["vim", "cs1.py"]),
                ("vim cs", ["vim", "cs"]),
                ("vim 测试.py\x18e", ["vim", "cs.py"]),
                ("vim 测试.py\x18e\x18c", ["vim", "测试.py"]),
                ("vim 测试1.py\x18e", ["vim", "cs1.py"]),
                ("vim cs1.py\x18c", ["vim", "测试1.py"]),
                ("vim cs1.py\t", ["vim", "cs1.py"]),
                ("vim 测试1.py \x18e", ["vim", "测试1.py"]),
                ("grep 测试.py\x18e", ["grep", "测试.py"]),
            ]
            for typed, expected in numbered_cases:
                actual = terminal.probe(typed)
                assert shlex.split(actual) == expected, (
                    f"{suffix} numbered: {typed!r}: {actual!r}, expected {expected!r}"
                )
            (root / "ceshi.py").touch()
            assert shlex.split(terminal.probe("vim 测试.py\x18e")) == [
                "vim",
                "测试.py",
            ], "ambiguous reverse selection erased the query"
            assert (
                b"ceshi.py" in terminal.last_output and b"cs.py" in terminal.last_output
            ), "reverse candidate list was not displayed"
            (root / "cs1.py").unlink()
            assert shlex.split(terminal.probe("vim 测试1.py\x18e")) == [
                "vim",
                "测试1.py",
            ], "missing counterpart changed the query"
            terminal.send("./yunxing\t\n")
            terminal.until(b"PTAB_EXEC_OK\r\n")
            terminal.send("ptab off\n")
            terminal.until(b"PinyinTab completion: OFF")
            assert terminal.probe("./yunxing") == "./yunxing", (
                "off did not restore command completion"
            )
            assert terminal.probe("\x18c") == "RESTORED_KEY", (
                "off did not restore the selector key"
            )
            total = (
                len(cases)
                + len(selection_cases)
                + len(numbered_cases)
                + 6
                + len(mixed_source_cases)
                + len(mixed_collision_cases)
                + no_newline_checks
            )
            print(
                f"PASS: {suffix}{' vi-insert' if vi_mode else ''}: {total} real-terminal checks (Tab, language selection, quoting, execution, off)"
            )
        finally:
            terminal.close()


if __name__ == "__main__":
    main()
