# PinyinTab 发布说明

## PinyinTab v0.6.7

### 补全改进

- 内置 266 条多音字词组，优先匹配长词。例如输入 `chongxin.txt` 可补全为“重新.txt”。
- 细化命令参数判断。`cp -t` 后只列目录，`cp -S` 和 `gcc -D` 后保留输入的文本。

### 问题修复

- 修复 macOS 自带的 Bash 3.2 在补全含空格文件名时未正确转义空格的问题。

## PinyinTab v0.6.6

### 更新体验

- 在 Bash 或 Zsh 中运行 `ptab update`，升级成功后，当前终端会自动加载新版补全脚本，保留原来的启用状态和快捷键设置。
- 如果已经是最新版或升级失败，当前会话保持不变。

从 v0.6.5 或更早版本首次升级时，请重新打开一次终端，SSH 用户重新连接一次即可。

## PinyinTab v0.6.5

### 新增功能

- 在 Bash 5 和 Zsh 中，输入名称片段后，如果候选全是目录，连续按 Tab 可以轮流选择。例如输入 `cd ceshi` 后，可在“测视”和“测试”之间切换。
- 支持在 `rules.conf` 中指定命令选项后的一个参数是否需要补全路径。

### 问题修复

- 修复 Bash 在空命令行按 Tab 时可能出现的 `COMP_WORDS: bad array subscript` 报错。
- 减少把常用命令的选项值误当成文件名的情况。

## PinyinTab v0.6.4

### 问题修复

- 中英文混合名称的拼音匹配忽略英文字母大小写。例如输入 `cyuyan.c` 可以补全为 `C语言.c`，文件名保留原来的大小写和扩展名。

### 兼容性测试

- 发布前在 Ubuntu 22.04、Ubuntu 24.04 和 CentOS Stream 9 上安装 Linux 软件包，验证 Tab 补全。

## PinyinTab v0.6.3

### 更新体验

- `ptab update` 会显示检查、下载、校验和替换进度。下载时，进度条在同一行刷新。
- 遇到 HTTP/2 传输错误时，自动通过 HTTPS 使用 HTTP/1.1 重试一次。下载或校验失败时保留原版本。

## PinyinTab v0.6.2

### 启用方式

- `ptab on` 只在当前终端启用补全。
- `ptab on --until-reboot` 让新终端也启用补全，重启电脑后失效。
- `ptab on --startup` 让以后打开的终端自动启用补全，重启后仍生效。

使用 `ptab status` 查看当前模式，使用 `ptab off` 关闭补全并清除共享设置。

## PinyinTab v0.6.1

### 新增功能

- 运行 `ptab update` 可检查并安装新版本。更新前会校验安装包，替换失败时会回滚。
- 已输入完整中文文件名时，先按 Ctrl+X 再按 e，可切换到对应的全拼或首字母文件名。先按 Ctrl+X 再按 c 可切回中文。匹配到多个文件时只列出候选。

## PinyinTab v0.5.1

### 问题修复

- 修复 Bash 在 vi 插入模式下启用或关闭补全时出现的按键绑定警告，恢复中英文候选切换快捷键。
- 在 Bash 5 和 Zsh 的默认模式及 vi 插入模式下，分别验证 Tab 和候选切换快捷键。

## PinyinTab v0.5.0

### 补全与候选选择

- 输入完整文件名后按 Tab 会保留原名。普通补全优先显示不含汉字的候选。
- 在 Bash 5 和 Zsh 中，先按 Ctrl+X，再按 c 选择中文候选，按 e 选择不含汉字的候选。

Bash 的 vi 插入模式可能出现快捷键绑定警告，已在 [v0.5.1](https://github.com/hhhSyyyShhh/PinyinTab/releases/tag/v0.5.1) 修复。

## PinyinTab v0.4.2

### 命令帮助

- 运行 `ptab help zh` 查看中文命令说明和示例，运行 `ptab help advanced zh` 查看高级接口说明。
- Bash、Zsh 和独立程序使用同一份帮助。命令参数有误时会提示原因，并保留原来的启用状态。

## PinyinTab v0.4.1

### 问题修复

- 在 Bash 5 和 Zsh 的命令位置，支持补全以 `./`、`../` 或 `/` 开头的可执行文件路径。
- 补全文件名时保留目录候选，方便继续进入下一层。
- 减少将 `grep` 的搜索词、权限值和数字参数误当成路径的情况。

## PinyinTab v0.4.0

### 安装与启用

- 安装后默认关闭补全。运行 `ptab on` 即可启用，也可在安装时指定 `--enable-on-startup`，让新终端自动启用。
- `ptab doctor` 会显示 Linux 发行版和 glibc 版本。已在 x86_64 的 Ubuntu 22.04、Ubuntu 24.04 和 CentOS Stream 9 上验证安装。

## PinyinTab v0.3.1

### 安装与兼容性

- 新增 Oh My Zsh 插件入口。在线安装脚本 `install-online.sh` 随版本一起发布。
- 修复在线安装器误判仓库所有者配置的问题。
- 修复 Zsh 同时显示中英文候选时清空已输入内容的问题。

## PinyinTab v0.3.0

### 项目与安装

- 项目更名为 PinyinTab，统一使用 `ptab` 管理补全。支持全拼、首字母、混合输入和多级中文路径。
- 支持按用户安装和卸载。使用 `ptab status` 查看状态，使用 `ptab doctor` 检查安装环境。
- 提供 Linux x86_64 和 Apple 芯片 Mac 的安装包及 SHA-256 校验文件。
