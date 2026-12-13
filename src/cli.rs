//! Command-line interface used by the `ptab` executable and shell wrappers.

use crate::completion::{complete_with_language, CandidateLanguage, EntryFilter};
use crate::diagnostics::{doctor_report, version_report};
use crate::NameMapper;
use std::ffi::{OsStr, OsString};
use std::path::PathBuf;
use std::process::ExitCode;

/// 读懂用户的指令并交给对应功能。
/// Parse and execute one `ptab` command.
///
/// Returning `ExitCode` instead of calling `process::exit` keeps ownership of
/// process termination in the small binary entry point and makes the command
/// dispatcher easier to exercise in tests.
pub fn run<I>(args: I) -> ExitCode
where
    I: IntoIterator<Item = OsString>,
{
    let mut args = args.into_iter();
    // The first item is the executable name, not a user argument.
    let _program = args.next();
    let command = match args.next() {
        Some(value) => match value.into_string() {
            Ok(value) => Some(value),
            Err(_) => return usage_error("command name must be valid UTF-8"),
        },
        None => None,
    };

    if matches!(
        command.as_deref(),
        Some("doctor" | "version" | "--version" | "-V")
    ) && args.next().is_some()
    {
        return usage_error("this command does not accept extra arguments");
    }

    match command.as_deref() {
        Some("update") => {
            if args.next().is_some() {
                return usage_error("expected: ptab update (no extra arguments)");
            }
            match crate::update::run() {
                Ok(true) => ExitCode::SUCCESS,
                Ok(false) => ExitCode::FAILURE,
                Err(error) => {
                    eprintln!("error: {error}");
                    ExitCode::FAILURE
                }
            }
        }
        Some("doctor") => {
            println!("{}", doctor_report());
            ExitCode::SUCCESS
        }
        Some("version") | Some("--version") | Some("-V") => {
            println!("{}", version_report());
            ExitCode::SUCCESS
        }
        Some("help") | Some("--help") | Some("-h") | None => show_help(&args.collect::<Vec<_>>()),
        Some("alias") => show_alias(args.next()),
        Some("complete") => complete_request(args, false),
        Some("complete-command") => complete_request(args, true),
        Some("on" | "off" | "status") => usage_error(
            "on/off/status require the Bash/Zsh integration to be loaded in the current shell",
        ),
        Some(unknown) => usage_error(&format!("unknown command: {unknown:?}")),
    }
}

/// 展示给定名字的全拼和首字母。
/// Print both aliases for a name.
fn show_alias(name: Option<OsString>) -> ExitCode {
    let Some(name) = name.and_then(|s| s.into_string().ok()) else {
        return usage_error("expected: ptab alias <name>");
    };
    let aliases = NameMapper.aliases(&name);
    println!("real: {name}");
    println!("full: {}", aliases.full);
    println!("initials: {}", aliases.initials);
    ExitCode::SUCCESS
}

/// 读出请求条件并逐行输出候选。
/// Decode a request and print one candidate per line.
fn complete_request(
    mut args: impl Iterator<Item = OsString>,
    with_command: bool,
) -> ExitCode {
    let (directory, language) = match completion_directory(&mut args) {
        Ok(request) => request,
        Err(message) => return usage_error(message),
    };

    let (typed, filter) = if with_command {
        match command_argument(args) {
            Ok(Some(request)) => request,
            Ok(None) => return ExitCode::SUCCESS,
            Err(message) => return usage_error(message),
        }
    } else {
        let typed = args
            .next()
            .unwrap_or_default()
            .into_string()
            .unwrap_or_default();
        (typed, entry_filter(args.next().as_deref()))
    };

    match complete_with_language(&directory, &typed, filter, language) {
        Ok(candidates) => {
            for candidate in candidates {
                println!("{candidate}");
            }
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("error: {error}");
            ExitCode::FAILURE
        }
    }
}

/// 找到光标下的词和要找的文件类型。
/// Identify the current word and its entry filter.
fn command_argument(
    mut args: impl Iterator<Item = OsString>,
) -> Result<Option<(String, EntryFilter)>, &'static str> {
    let index_arg = args.next().unwrap_or_default();
    let index = index_arg
        .to_string_lossy()
        .parse::<usize>()
        .map_err(|_| "word-index must be a non-negative integer")?;
    let mut words = Vec::new();
    for arg in args {
        let word = arg
            .into_string()
            .map_err(|_| "command words must be valid UTF-8")?;
        words.push(word);
    }
    let Some(filter) = crate::context::path_context(&words, index) else {
        return Ok(None);
    };
    Ok(Some((words[index].clone(), filter)))
}

/// 读出查找位置和语言设置。
/// An optional leading mode preserves the old directory-first protocol. Shell
/// integrations explicitly request auto mode; diagnostics keep all candidates.
fn completion_directory(
    args: &mut impl Iterator<Item = OsString>,
) -> Result<(PathBuf, CandidateLanguage), &'static str> {
    let first = args.next().ok_or("expected a completion directory")?;
    if first != OsStr::new("--language") {
        return Ok((PathBuf::from(first), CandidateLanguage::All));
    }
    let mode = args
        .next()
        .and_then(|value| value.into_string().ok())
        .and_then(|value| CandidateLanguage::parse(&value))
        .ok_or("--language must be all, auto, chinese or english")?;
    let directory = args.next().ok_or("expected a directory after --language")?;
    Ok((PathBuf::from(directory), mode))
}

/// 看选项决定要找哪一类文件。
/// Convert the optional completion flag to a command-aware filter.
fn entry_filter(flag: Option<&OsStr>) -> EntryFilter {
    match flag {
        Some(value) if value == OsStr::new("--directories") => EntryFilter::Directories,
        Some(value) if value == OsStr::new("--files") => EntryFilter::Files,
        Some(value) if value == OsStr::new("--java-classes") => {
            EntryFilter::JavaClasses
        }
        Some(value) if value == OsStr::new("--executables") => EntryFilter::Executables,
        _ => EntryFilter::Any,
    }
}

/// 把用户想看的帮助内容显示出来。
/// Help is successful output, not a diagnostic; it must be pipeable.
fn show_help(args: &[OsString]) -> ExitCode {
    match crate::help::render(args) {
        Ok(text) => {
            print!("{text}");
            ExitCode::SUCCESS
        }
        Err(message) => usage_error(message),
    }
}

/// 指出指令哪里写错了并提示用法。
/// Keep usage errors short and out of the completion candidate stream.
fn usage_error(message: &str) -> ExitCode {
    eprintln!("error: {message}\nTry 'ptab --help' or 'ptab help advanced'.");
    ExitCode::from(2)
}

#[cfg(test)]
mod tests {
    use super::entry_filter;
    use crate::completion::EntryFilter;
    use std::ffi::OsStr;

    /// 检查各个选项能否选对文件类型。
    /// Parses completion filters.
    #[test]
    fn parses_completion_filters() {
        assert_eq!(
            entry_filter(Some(OsStr::new("--directories"))),
            EntryFilter::Directories
        );
        assert_eq!(
            entry_filter(Some(OsStr::new("--files"))),
            EntryFilter::Files
        );
        assert_eq!(
            entry_filter(Some(OsStr::new("--java-classes"))),
            EntryFilter::JavaClasses
        );
        assert_eq!(entry_filter(None), EntryFilter::Any);
        assert_eq!(
            entry_filter(Some(OsStr::new("--executables"))),
            EntryFilter::Executables
        );
    }
}
