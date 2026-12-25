# PinyinTab 中文说明

中文文档现为仓库默认首页，请阅读 [README.md](README.md)。

旧链接保留在此，避免历史 Release、书签和外部文章失效。

English documentation: [README.en.md](README.en.md).

## 0.6.7 评阅分支

构建时从 `data/polyphonic.tsv` 读取 266 条词组，按首字分组，同一位置优先匹配长词。例如 `chongxin.txt` 能查找“重新.txt”。表外按单字读音处理。

如果还要用旧的逐字读音查询，执行 `export PINYINTAB_READING_FALLBACK=1`。仅当正常结果为空时，末段才采用逐字全拼或首字母候选。父目录不参与回退。执行 `unset PINYINTAB_READING_FALLBACK` 恢复默认。

`cp -t` 后只列目录，`cp -S` 和 `gcc -D` 后保留文本。规则按独立词项判断。git、curl 等命令如需替换已有补全，可在加载前设置 `PINYINTAB_EXTRA_COMMANDS=(git curl)`。
