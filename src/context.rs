//! Conservative classification of already-tokenized shell words.
//!
//! This is not a shell parser: the shell owns quoting, expansion and execution.
//! Known non-path operands are left alone; command-specific DSLs still need
//! dedicated adapters. Both shells use this module to avoid policy drift.

use crate::completion::EntryFilter;

use crate::rules::{option_rule, Rule};

/// 根据命令和光标位置判断该补什么。
/// Determine what kind of path is valid at this cursor position.
pub fn path_context(words: &[String], index: usize) -> Option<EntryFilter> {
    let typed = words.get(index)?;
    if typed.starts_with(['-', '$', '~']) || typed.contains(':') {
        return None;
    }

    let earlier = &words[..index];
    if let Some(previous) = earlier.last() {
        let operator = previous.trim_start_matches(|c: char| c.is_ascii_digit());
        match operator {
            "<" | ">" | ">>" | "<>" | ">|" | "&>" | "&>>" => {
                return Some(EntryFilter::Any)
            }
            "<<" | "<<-" | "<<<" | ">&" | "<&" => return None,
            _ => {}
        }
    }

    let start = command_start(earlier)?;
    if start == index {
        return typed.contains('/').then_some(EntryFilter::Executables);
    }
    let command = basename(&words[start]);
    let before = &words[start + 1..index];
    argument_filter(command, before)
}

/// 去掉路径前面的目录，只留命令名。
/// Extract the last component of a command path.
fn basename(word: &str) -> &str {
    word.rsplit('/').next().unwrap_or(word)
}

/// 跳过前面的命令段，找到当前命令。
/// Find the command after separators and wrappers.
fn command_start(earlier: &[String]) -> Option<usize> {
    let mut start = 0;
    for (index, word) in earlier.iter().enumerate() {
        if matches!(word.as_str(), "|" | "||" | "&&" | ";" | "&" | "(") {
            start = index + 1;
        }
    }
    while start < earlier.len() && is_assignment(&earlier[start]) {
        start += 1;
    }

    while start < earlier.len() {
        let command = basename(&earlier[start]);
        if !matches!(command, "sudo" | "command" | "exec" | "env") {
            break;
        }
        start = skip_wrapper(command, earlier, start + 1)?;
    }
    Some(start)
}

/// 跳过外层命令和它自己带的参数。
/// Skip a wrapper and the values of its known options.
fn skip_wrapper(command: &str, words: &[String], mut index: usize) -> Option<usize> {
    while index < words.len() {
        let word = words[index].as_str();
        if word == "--" {
            return Some(index + 1);
        }
        if command == "env" && is_assignment(word) {
            index += 1;
            continue;
        }
        if !word.starts_with('-') {
            break;
        }

        let takes_value = match command {
            "sudo" => {
                matches!(word, "-u" | "-g" | "-h" | "-p" | "-C" | "-T" | "-R" | "-D")
            }
            "env" => matches!(word, "-u" | "--unset" | "-C" | "--chdir"),
            _ => false,
        };
        if takes_value {
            index += 2;
        } else if matches!(word, "-n" | "-E" | "-H" | "-p" | "-i" | "-l") {
            index += 1;
        } else {
            return None;
        }
    }
    (index <= words.len()).then_some(index)
}

/// 根据前面的词判断这里能补什么。
/// Choose a filter from the preceding arguments.
fn argument_filter(command: &str, before: &[String]) -> Option<EntryFilter> {
    let previous = match before.last() {
        Some(word) => word.as_str(),
        None => "",
    };
    let options_end = before.iter().position(|word| word == "--");
    let options = &before[..options_end.unwrap_or(before.len())];

    if runs_expression(command, options) {
        return None;
    }
    if options_end.is_none() {
        if previous == "=" {
            return None;
        }
        match option_rule(command, previous) {
            Some(Rule::Text) => return None,
            Some(Rule::Path(filter)) => return Some(filter),
            None => {}
        }
        // git 的 -m 因子命令而异。Scope message flags to the commit subcommand.
        if command == "git"
            && options.first().map(String::as_str) == Some("commit")
            && matches!(
                previous,
                "-m" | "--message" | "--author" | "--date" | "--fixup"
            )
        {
            return None;
        }
        if needs_text(command, previous) {
            return None;
        }
    }
    builtin_filter(command, before, previous)
}

/// 检查前一个选项是否需要普通文字。
/// Identify options that take a non-path value.
fn needs_text(command: &str, previous: &str) -> bool {
    matches!(
        (command, previous),
        ("head" | "tail", "-n" | "-c" | "--lines" | "--bytes")
            | (
                "cut",
                "-d" | "-f"
                    | "-b"
                    | "-c"
                    | "--delimiter"
                    | "--fields"
                    | "--bytes"
                    | "--characters"
            )
            | ("sort", "-k" | "-t" | "--key" | "--field-separator")
            | ("du", "-d" | "--max-depth")
            | ("diff", "-I" | "--ignore-matching-lines")
    ) || matches!(
        previous,
        "-c" | "-e" | "--eval" | "--regexp" | "--expression"
    )
}

/// 判断命令是否在接收代码或模块名。
/// Recognize expression and module modes.
fn runs_expression(command: &str, options: &[String]) -> bool {
    if command.starts_with("python") {
        return options
            .iter()
            .any(|arg| matches!(arg.as_str(), "-c" | "-m"));
    }
    if matches!(
        command,
        "bash" | "sh" | "zsh" | "node" | "ruby" | "perl" | "julia"
    ) {
        return options
            .iter()
            .any(|arg| matches!(arg.as_str(), "-c" | "-e" | "--eval"));
    }
    false
}

/// 按常用命令的用法筛选文件或目录。
/// Apply the built-in command defaults.
fn builtin_filter(
    command: &str,
    before: &[String],
    previous: &str,
) -> Option<EntryFilter> {
    match command {
        "cd" | "rmdir" | "pushd" => Some(EntryFilter::Directories),
        "echo" | "printf" | "export" | "unset" | "alias" | "tr" => None,
        "grep" | "egrep" | "fgrep" | "rg" | "sed" | "awk" | "gawk" => {
            pattern_command(before)
        }
        "find" => (!before
            .iter()
            .any(|word| word.starts_with('-') || word == "("))
        .then_some(EntryFilter::Directories),
        "chmod" | "chown" | "chgrp" => {
            // First operand is a mode/owner/group, not a filename.
            before
                .iter()
                .any(|word| !word.starts_with('-'))
                .then_some(EntryFilter::Any)
        }
        "java" => {
            if previous == "-jar"
                || matches!(previous, "-cp" | "-classpath" | "--class-path")
            {
                Some(EntryFilter::Any)
            } else if before.is_empty() {
                Some(EntryFilter::JavaClasses)
            } else {
                None
            }
        }
        _ => Some(EntryFilter::Any),
    }
}

/// 判断这个词是否在给变量赋值。
/// Is assignment.
fn is_assignment(word: &str) -> bool {
    let Some((name, _)) = word.split_once('=') else {
        return false;
    };
    !name.is_empty()
        && name.chars().enumerate().all(|(i, c)| {
            c == '_' || c.is_ascii_alphabetic() || (i > 0 && c.is_ascii_digit())
        })
}

/// 分清这里要填搜索内容还是文件名。
/// grep/sed/awk need a pattern or expression before file operands. Handle
/// common explicit -e/-f forms and leave unknown option arity untouched.
fn pattern_command(before: &[String]) -> Option<EntryFilter> {
    let mut pattern_seen = false;
    let mut pending: Option<bool> = None;
    let mut options = true;
    for word in before {
        if pending.take().is_some() {
            pattern_seen = true;
            continue;
        }
        if options && word == "--" {
            options = false;
            continue;
        }
        if options
            && matches!(
                word.as_str(),
                "-e" | "--regexp" | "--expression" | "-f" | "--file"
            )
        {
            pending = Some(matches!(word.as_str(), "-f" | "--file"));
        } else if options
            && (word.starts_with("-e")
                || word.starts_with("-f")
                || word.starts_with("--regexp=")
                || word.starts_with("--expression=")
                || word.starts_with("--file="))
        {
            pattern_seen = true;
        } else if options && word.starts_with('-') {
            if !matches!(
                word.as_str(),
                "-n" | "-r"
                    | "-R"
                    | "-i"
                    | "-v"
                    | "-E"
                    | "-F"
                    | "-q"
                    | "-l"
                    | "-c"
                    | "-s"
                    | "-w"
                    | "-x"
                    | "-H"
                    | "-h"
            ) {
                return None;
            }
        } else {
            pattern_seen = true;
        }
    }
    match pending {
        Some(true) => Some(EntryFilter::Any),
        Some(false) => None,
        None => pattern_seen.then_some(EntryFilter::Any),
    }
}

#[cfg(test)]
mod tests {
    use super::path_context;
    use crate::completion::EntryFilter::{Any, Directories, Executables, JavaClasses};

    /// 对照预期检查程序是否选对补全类型。
    /// Compare the inferred filter with the expected one.
    fn check(words: &[&str], expected: Option<crate::completion::EntryFilter>) {
        let words: Vec<String> = words.iter().map(|s| s.to_string()).collect();
        assert_eq!(path_context(&words, words.len() - 1), expected, "{words:?}");
    }

    /// 检查套了其他命令后能否找准位置。
    /// Command positions and wrappers.
    #[test]
    fn command_positions_and_wrappers() {
        for words in [
            vec!["./ce"],
            vec!["../ce"],
            vec!["/tmp/ce"],
            vec!["true", "&&", "./ce"],
            vec!["cat", "a", "|", "./ce"],
            vec!["sudo", "./ce"],
            vec!["sudo", "-u", "root", "./ce"],
            vec!["env", "LANG=C", "./ce"],
            vec!["X=1", "./ce"],
        ] {
            check(&words, Some(Executables));
        }
        check(&["ls"], None);
        check(&["sudo", "-u", "ro"], None);
        check(&["command", "-v", "ca"], None);
        check(&["sudo", "-u", "root", "cat", "ce"], Some(Any));
    }

    /// 检查常用命令和重定向该补什么。
    /// Native file commands and redirections.
    #[test]
    fn native_file_commands_and_redirections() {
        for command in [
            "cat", "ls", "stat", "file", "wc", "sort", "uniq", "diff", "du", "cp",
            "mv", "rm", "ln", "readlink", "realpath", "tee", "head", "tail",
        ] {
            check(&[command, "ce"], Some(Any));
        }
        check(&["cd", "ce"], Some(Directories));
        check(&["cat", "<", "ce"], Some(Any));
        check(&["java", ">", "ce"], Some(Any));
        check(&["cat", "2>", "ce"], Some(Any));
        check(&["cat", "<<", "ce"], None);
        check(&["cat", ">&", "ce"], None);
        check(&["echo", "ce"], None);
        check(&["cut", "-d", "ce"], None);
        check(&["head", "-n", "ce"], None);
        check(&["sort", "-k", "ce"], None);
        check(&["tr", "ce"], None);
    }

    /// 检查搜索词和权限值会不会被当成路径。
    /// Patterns and permissions are not paths.
    #[test]
    fn patterns_and_permissions_are_not_paths() {
        for command in ["grep", "sed", "awk", "rg"] {
            check(&[command, "ce"], None);
            check(&[command, "pattern", "ce"], Some(Any));
            check(&[command, "-e", "ce"], None);
            check(&[command, "-f", "ce"], Some(Any));
            check(&[command, "-e", "pattern", "ce"], Some(Any));
        }
        check(&["grep", "-n", "ce"], None);
        check(&["grep", "-A", "ce"], None);
        check(&["find", "ce"], Some(Directories));
        check(&["find", ".", "-name", "ce"], None);
        check(&["chmod", "ce"], None);
        check(&["chmod", "+x", "ce"], Some(Any));
        check(&["chown", "root", "ce"], Some(Any));
    }

    /// 检查代码参数和远程地址会不会被误补。
    /// Language options and nonlocal inputs.
    #[test]
    fn language_options_and_nonlocal_inputs() {
        check(&["python3.12", "ce"], Some(Any));
        check(&["python3", "-m", "ce"], None);
        check(&["bash", "-c", "ce"], None);
        check(&["java", "ce"], Some(JavaClasses));
        check(&["java", "-jar", "ce"], Some(Any));
        check(&["java", "-cp", "ce"], Some(Any));
        check(&["cat", "--file=ce"], None);
        check(&["scp", "host:ce"], None);
        check(&["cat", "$HOME/ce"], None);
        assert_eq!(path_context(&[], 0), None);
    }
}
