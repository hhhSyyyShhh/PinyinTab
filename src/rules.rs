//! 命令、选项、值类型，每行三列。配置只当文本读取。
//! Parse command, option and value type as data, never as shell code.
use crate::completion::EntryFilter;
use std::env;
use std::fs;
use std::path::PathBuf;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Rule {
    Text,
    Path(EntryFilter),
}

/// 找到存放个人补全规则的文件。
/// Locate the user rules file.
fn config_file() -> Option<PathBuf> {
    let xdg = env::var_os("XDG_CONFIG_HOME").map(PathBuf::from);
    let base = match xdg {
        Some(dir) if dir.is_absolute() => dir,
        _ => PathBuf::from(env::var_os("HOME")?).join(".config"),
    };
    if !base.is_absolute() {
        return None;
    }
    Some(base.join("pinyintab/rules.conf"))
}

/// 核对一行里的命令、选项和值类型。
/// Parse a matching three-column rule.
fn parse_rule(line: &str, command: &str, option: &str) -> Option<Rule> {
    let mut columns = line.split('#').next()?.split_whitespace();
    if columns.next()? != command || columns.next()? != option {
        return None;
    }
    let kind = columns.next()?;
    if columns.next().is_some() {
        return None;
    }
    match kind {
        "text" => Some(Rule::Text),
        "path" => Some(Rule::Path(EntryFilter::Any)),
        "file" => Some(Rule::Path(EntryFilter::Files)),
        "dir" => Some(Rule::Path(EntryFilter::Directories)),
        _ => None,
    }
}

/// 逐行查找第一条适用的个人规则。
/// Read the first valid matching user rule.
fn user_rule(command: &str, option: &str) -> Option<Rule> {
    let file = config_file()?;
    let info = fs::metadata(&file).ok()?;
    if !info.is_file() || info.len() > 64 * 1024 {
        return None;
    }
    let text = fs::read_to_string(file).ok()?;
    for line in text.lines() {
        if let Some(rule) = parse_rule(line, command, option) {
            return Some(rule);
        }
    }
    None
}

/// 先查个人设置，再查常用选项的默认值。
/// Prefer user rules to built-in option defaults.
pub(crate) fn option_rule(command: &str, option: &str) -> Option<Rule> {
    if !option.starts_with('-') || option == "-" || option.contains('=') {
        return None;
    }
    if let Some(rule) = user_rule(command, option) {
        return Some(rule);
    }
    match (command, option) {
        ("cp" | "mv" | "ln" | "install", "-t" | "--target-directory")
        | ("tar", "-C" | "--directory")
        | ("gcc" | "g++" | "clang" | "clang++", "-I" | "-L" | "-isystem")
        | ("unzip", "-d")
        | ("git", "-C") => return Some(Rule::Path(EntryFilter::Directories)),
        ("cp" | "mv" | "ln" | "install", "-S" | "--suffix")
        | ("tar", "--exclude" | "--transform")
        | ("gcc" | "g++" | "clang" | "clang++", "-D" | "-U" | "-x")
        | ("ssh" | "scp", "-o" | "-c")
        | ("ssh", "-p" | "-l")
        | ("scp", "-P")
        | ("curl", "-H" | "--header" | "-u" | "--user" | "-A" | "--user-agent")
        | ("docker", "--name" | "--label")
        | ("ls", "--color" | "--time-style" | "--sort")
        | ("mkdir", "-m" | "--mode")
        | ("sort", "-S" | "--buffer-size") => return Some(Rule::Text),
        _ => {}
    }
    match option {
        "--username" | "--port" | "--password" | "--timeout" | "--count" => {
            Some(Rule::Text)
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 检查命令和选项都要完整匹配。
    /// Require exact command and option matches.
    #[test]
    fn exact_rules_only() {
        let line = "viewer  --input file # picture";
        assert_eq!(
            parse_rule(line, "viewer", "--input"),
            Some(Rule::Path(EntryFilter::Files))
        );
        assert_eq!(parse_rule(line, "other", "--input"), None);
        assert_eq!(parse_rule(line, "viewer", "--in"), None);
        assert_eq!(parse_rule("viewer -n text extra", "viewer", "-n"), None);
        assert_eq!(parse_rule("viewer -n unknown", "viewer", "-n"), None);
    }
}
