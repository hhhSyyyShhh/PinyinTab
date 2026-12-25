//! Filesystem candidate generation for Bash and Zsh.

mod matcher;
mod path;
mod selection;

pub use selection::CandidateLanguage;

use crate::completion::matcher::{
    candidate_matches, mixed_candidate_matches, pinyin_candidate_matches,
};
use crate::completion::path::{resolve_parent, split_typed_path};
use crate::NameMapper;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;

/// Restricts candidates according to the command being completed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EntryFilter {
    /// Return files and directories.
    Any,
    /// Return directories only, for commands such as `cd`.
    Directories,
    /// Return regular path entries but not directories.
    Files,
    /// Return top-level Java class names without the `.class` suffix.
    JavaClasses,
    /// Executable regular files, plus directories for further path navigation.
    Executables,
}

/// 查找所有语言中符合要求的名字。
/// Generate real filesystem candidates for one shell word.
///
/// The function scans only the directory currently being completed. Parent
/// components are resolved one level at a time, which avoids recursively
/// walking an entire project on every Tab press.
pub fn complete(
    current_directory: &Path,
    typed: &str,
    filter: EntryFilter,
) -> std::io::Result<Vec<String>> {
    complete_with_language(current_directory, typed, filter, CandidateLanguage::All)
}

/// 按语言和文件类型找出匹配的真实名字。
/// Apply language selection after command/type filtering, while never letting
/// a Pinyin alias override a complete real name in the selected language.
pub fn complete_with_language(
    current_directory: &Path,
    typed: &str,
    filter: EntryFilter,
    language: CandidateLanguage,
) -> std::io::Result<Vec<String>> {
    let (typed_parent, typed_name) = split_typed_path(typed);
    if matches!(filter, EntryFilter::JavaClasses) && !typed_parent.is_empty() {
        return Ok(Vec::new());
    }
    let (search_directory, completion_prefix) =
        resolve_parent(current_directory, typed_parent)?;
    let reverse = reverse_lookup(&search_directory, typed_name, filter, language);
    let mut matches = Vec::new();
    let mut fallback = Vec::new();
    // 只对末级普通查询显式启用旧读音。Opt in for leaf queries only.
    let allow_legacy = !reverse
        && !typed_name.is_empty()
        && std::env::var_os("PINYINTAB_READING_FALLBACK").as_deref()
            == Some(std::ffi::OsStr::new("1"));

    for entry in fs::read_dir(search_directory)? {
        let Some(candidate) = read_entry(entry?, filter) else {
            continue;
        };
        let name = &candidate.name;
        if !language.accepts(name) || (typed_name.is_empty() && name.starts_with('.')) {
            continue;
        }
        let primary = matches_query(name, typed_name, reverse);
        if !(primary || allow_legacy && matches_legacy(name, typed_name)) {
            continue;
        }

        let mut result = format!("{completion_prefix}{name}");
        if candidate.is_directory {
            result.push('/');
        }
        if name == typed_name {
            return Ok(vec![result]);
        }
        let output = if primary { &mut matches } else { &mut fallback };
        output.push((result, selection::contains_han(name)));
    }

    if matches.is_empty() {
        matches = fallback;
    }
    Ok(select_paths(matches, language, typed_name))
}

struct Candidate {
    name: String,
    is_directory: bool,
}

/// 检查文件类型并读出可用的名字。
/// Read one usable entry under the requested filter.
fn read_entry(entry: fs::DirEntry, filter: EntryFilter) -> Option<Candidate> {
    let path = entry.path();
    let is_directory = path.is_dir();
    match filter {
        EntryFilter::Directories if !is_directory => return None,
        EntryFilter::Files | EntryFilter::JavaClasses if is_directory => return None,
        EntryFilter::Executables if !is_directory => {
            let meta = fs::metadata(path).ok()?;
            if !meta.is_file() || meta.permissions().mode() & 0o111 == 0 {
                return None;
            }
        }
        _ => {}
    }
    let mut name = entry.file_name().into_string().ok()?;
    if name.chars().any(char::is_control) {
        return None;
    }
    if filter == EntryFilter::JavaClasses {
        if name.contains('$') {
            return None;
        }
        name = name.strip_suffix(".class")?.to_owned();
    }
    Some(Candidate { name, is_directory })
}

/// 判断是否要用完整原名反查另一种写法。
/// Check whether to look up a complete name in the other language.
fn reverse_lookup(
    directory: &Path,
    typed: &str,
    filter: EntryFilter,
    language: CandidateLanguage,
) -> bool {
    if typed.is_empty()
        || matches!(language, CandidateLanguage::All | CandidateLanguage::Auto)
    {
        return false;
    }
    if language.accepts(typed) {
        return false;
    }
    if filter == EntryFilter::JavaClasses {
        return directory.join(format!("{typed}.class")).exists();
    }
    directory.join(typed).exists()
}

/// 依次用原名和拼音核对输入。
/// Try the real name and its search aliases.
fn matches_query(name: &str, typed: &str, reverse: bool) -> bool {
    if reverse {
        return selection::equivalent_name(typed, name);
    }
    if candidate_matches(name, typed) {
        return true;
    }
    let aliases = NameMapper.aliases(name);
    if pinyin_candidate_matches(&aliases.full, name, typed) {
        return true;
    }
    if pinyin_candidate_matches(&aliases.initials, name, typed) {
        return true;
    }
    mixed_candidate_matches(&NameMapper, name, typed)
}

/// 兼容逐字读音，且不覆盖正常候选。Match character-only aliases as a last resort.
fn matches_legacy(name: &str, typed: &str) -> bool {
    let aliases = NameMapper.transcribe(name, false);
    pinyin_candidate_matches(&aliases.full, name, typed)
        || pinyin_candidate_matches(&aliases.initials, name, typed)
}

/// 按语言筛选结果，再排序去重。
/// Apply language priority, sort paths and remove duplicates.
fn select_paths(
    mut matches: Vec<(String, bool)>,
    language: CandidateLanguage,
    typed: &str,
) -> Vec<String> {
    let has_non_han = matches.iter().any(|(_, chinese)| !chinese);
    if language == CandidateLanguage::Auto && !typed.is_empty() && has_non_han {
        matches.retain(|(_, chinese)| !chinese);
    }
    let mut paths: Vec<String> = matches.into_iter().map(|(path, _)| path).collect();
    paths.sort();
    paths.dedup();
    paths
}

#[cfg(test)]
mod tests {
    use super::{complete, complete_with_language, CandidateLanguage, EntryFilter};
    use crate::test_support::TestDirectory;
    use std::fs;
    use std::os::unix::fs::{symlink, PermissionsExt};

    /// 检查运行权限和路径开头是否正确。
    /// Executable paths preserve prefix and filter permissions.
    #[test]
    fn executable_paths_preserve_prefix_and_filter_permissions() {
        let root = TestDirectory::new("executables");
        fs::write(root.path().join("运行程序"), "#!/bin/sh\nexit 0\n").unwrap();
        fs::set_permissions(
            root.path().join("运行程序"),
            fs::Permissions::from_mode(0o755),
        )
        .unwrap();
        fs::write(root.path().join("运行说明.txt"), "text").unwrap();
        fs::create_dir(root.path().join("运行目录")).unwrap();
        let found =
            complete(root.path(), "./yunxing", EntryFilter::Executables).unwrap();
        assert!(found.contains(&"./运行程序".to_owned()));
        assert!(found.contains(&"./运行目录/".to_owned()));
        assert!(!found.contains(&"./运行说明.txt".to_owned()));
        let absolute = format!("{}/yunxingcheng", root.path().display());
        assert_eq!(
            complete(root.path(), &absolute, EntryFilter::Executables).unwrap(),
            vec![format!("{}/运行程序", root.path().display())]
        );
    }

    /// 检查链接指向的程序能否运行。
    /// Executable symlinks follow target and skip broken links.
    #[test]
    fn executable_symlinks_follow_target_and_skip_broken_links() {
        let root = TestDirectory::new("exec-links");
        fs::write(root.path().join("程序"), "#!/bin/sh\n").unwrap();
        fs::set_permissions(
            root.path().join("程序"),
            fs::Permissions::from_mode(0o755),
        )
        .unwrap();
        symlink("程序", root.path().join("链接程序")).unwrap();
        symlink("missing", root.path().join("链接失效")).unwrap();
        assert_eq!(
            complete(root.path(), "./lianjie", EntryFilter::Executables).unwrap(),
            vec!["./链接程序"]
        );
    }

    /// 检查换行等特殊字符会不会混入结果。
    /// Line protocol rejects control bearing names.
    #[test]
    fn line_protocol_rejects_control_bearing_names() {
        let root = TestDirectory::new("control-names");
        fs::write(root.path().join("测试\n文本"), "text").unwrap();
        fs::create_dir(root.path().join("测试\t目录")).unwrap();
        fs::write(root.path().join("测试.txt"), "text").unwrap();
        assert_eq!(
            complete(root.path(), "ce", EntryFilter::Any).unwrap(),
            vec!["测试.txt"]
        );
    }

    /// 检查英文原名和中文拼音能否查到。
    /// Returns literal english and chinese pinyin matches.
    #[test]
    fn returns_literal_english_and_chinese_pinyin_matches() {
        let root = TestDirectory::new("cross-script");
        fs::create_dir(root.path().join("test")).expect("English directory");
        fs::create_dir(root.path().join("图片")).expect("Chinese directory");

        let matches =
            complete(root.path(), "t", EntryFilter::Directories).expect("completion");
        assert!(matches.contains(&"test/".to_owned()));
        assert!(matches.contains(&"图片/".to_owned()));
    }

    /// 检查拼音大小写混用时能否找到原名。
    /// Mixed case pinyin matrix preserves real paths.
    #[test]
    fn mixed_case_pinyin_matrix_preserves_real_paths() {
        let mut checks = 0;
        for (real, full, initials) in [
            ("C语言", "Cyuyan", "Cyy"),
            ("Rust入门", "Rustrumen", "Rustrm"),
            ("项目API", "xiangmuAPI", "xmAPI"),
            ("README说明", "READMEshuoming", "READMEsm"),
        ] {
            for extension in ["c", "md", "tar.gz"] {
                let fixture = TestDirectory::new("mixed-case-fixture");
                let real_file = format!("{real}.{extension}");
                let parent = fixture.path().join("Src资料");
                fs::create_dir(&parent).unwrap();
                fs::write(fixture.path().join(&real_file), []).unwrap();
                fs::write(parent.join(&real_file), []).unwrap();
                for alias in [full, initials] {
                    for query in [
                        alias.to_owned(),
                        alias.to_ascii_lowercase(),
                        alias.to_ascii_uppercase(),
                    ] {
                        for (typed_prefix, real_prefix) in
                            [("", ""), ("./", "./"), ("srcziliao/", "Src资料/")]
                        {
                            for (suffix, extension_matches) in [
                                (String::new(), true),
                                (format!(".{extension}"), true),
                                (String::from(".missing"), false),
                            ] {
                                for (filter, language, accepts_file) in [
                                    (EntryFilter::Any, CandidateLanguage::Auto, true),
                                    (
                                        EntryFilter::Files,
                                        CandidateLanguage::Chinese,
                                        true,
                                    ),
                                    (
                                        EntryFilter::Any,
                                        CandidateLanguage::English,
                                        false,
                                    ),
                                    (
                                        EntryFilter::Executables,
                                        CandidateLanguage::All,
                                        false,
                                    ),
                                ] {
                                    let typed =
                                        format!("{typed_prefix}{query}{suffix}");
                                    let expected = if extension_matches && accepts_file
                                    {
                                        vec![format!("{real_prefix}{real_file}")]
                                    } else {
                                        Vec::new()
                                    };
                                    assert_eq!(
                                        complete_with_language(
                                            fixture.path(),
                                            &typed,
                                            filter,
                                            language
                                        )
                                        .unwrap(),
                                        expected,
                                        "{real_file}: {typed:?}, {filter:?}, {language:?}"
                                    );
                                    checks += 1;
                                }
                            }
                        }
                    }
                }
            }
        }
        assert_eq!(checks, 2592);
        println!("{checks} mixed-case candidate scenarios passed");
    }

    /// 检查运行程序时会不会选中源代码。
    /// Mixed case executable matches without selecting source.
    #[test]
    fn mixed_case_executable_matches_without_selecting_source() {
        let root = TestDirectory::new("mixed-case-c-executable");
        fs::write(root.path().join("C语言.c"), []).unwrap();
        let exe = root.path().join("C语言");
        fs::write(&exe, []).unwrap();
        fs::set_permissions(&exe, fs::Permissions::from_mode(0o755)).unwrap();
        assert_eq!(
            complete(root.path(), "./cyuyan", EntryFilter::Executables).unwrap(),
            vec!["./C语言"]
        );
        assert_eq!(
            complete(root.path(), "cyuyan.c", EntryFilter::Files).unwrap(),
            vec!["C语言.c"]
        );
        assert_eq!(
            complete(root.path(), "Cyuyan", EntryFilter::Files).unwrap(),
            vec!["C语言", "C语言.c"]
        );
    }

    /// 检查完整文件名会不会引出更长的名字。
    /// Exact real file is not expanded as a stem prefix.
    #[test]
    fn exact_real_file_is_not_expanded_as_a_stem_prefix() {
        let root = TestDirectory::new("exact-real");
        for name in ["c.py", "cs.py", "测试.py"] {
            fs::write(root.path().join(name), []).unwrap();
        }
        for name in ["c.py", "cs.py", "测试.py"] {
            assert_eq!(
                complete(root.path(), name, EntryFilter::Any).unwrap(),
                vec![name]
            );
        }
        assert_eq!(
            complete_with_language(
                root.path(),
                "cs.py",
                EntryFilter::Any,
                CandidateLanguage::Chinese
            )
            .unwrap(),
            vec!["测试.py"]
        );
    }

    /// 检查英文优先和空输入时的显示结果。
    /// Auto prefers english but empty arguments show both.
    #[test]
    fn auto_prefers_english_but_empty_arguments_show_both() {
        let root = TestDirectory::new("language-auto");
        for name in ["cs.py", "测试.py"] {
            fs::write(root.path().join(name), []).unwrap();
        }
        let query = |typed, language| {
            complete_with_language(root.path(), typed, EntryFilter::Any, language)
                .unwrap()
        };
        assert_eq!(query("cs", CandidateLanguage::Auto), vec!["cs.py"]);
        assert_eq!(
            query("cs", CandidateLanguage::All),
            vec!["cs.py", "测试.py"]
        );
        assert_eq!(query("ceshi.py", CandidateLanguage::Auto), vec!["测试.py"]);
        assert_eq!(query("", CandidateLanguage::Auto), vec!["cs.py", "测试.py"]);
        assert_eq!(
            query("ceshi", CandidateLanguage::English),
            Vec::<String>::new()
        );
    }

    /// 检查没有上次记录时能否切换语言。
    /// Complete real names can switch without a completion snapshot.
    #[test]
    fn complete_real_names_can_switch_without_a_completion_snapshot() {
        let root = TestDirectory::new("reverse-real");
        for name in [
            "测试.py",
            "测试1.py",
            "城市.py",
            "cs.py",
            "ceshi.py",
            "cs1.py",
            "cs.txt",
        ] {
            fs::write(root.path().join(name), []).unwrap();
        }
        let query = |typed, language| {
            complete_with_language(root.path(), typed, EntryFilter::Any, language)
                .unwrap()
        };
        assert_eq!(
            query("测试.py", CandidateLanguage::English),
            vec!["ceshi.py", "cs.py"]
        );
        assert_eq!(
            query("cs.py", CandidateLanguage::Chinese),
            vec!["城市.py", "测试.py"]
        );
        assert_eq!(
            query("ceshi.py", CandidateLanguage::Chinese),
            vec!["测试.py"]
        );
        assert_eq!(
            query("测试1.py", CandidateLanguage::English),
            vec!["cs1.py"]
        );
        assert_eq!(query("测试.py", CandidateLanguage::Auto), vec!["测试.py"]);
        fs::remove_file(root.path().join("cs1.py")).unwrap();
        assert!(query("测试1.py", CandidateLanguage::English).is_empty());
    }

    /// 检查切换语言时目录和类型是否保留。
    /// Reverse selection keeps parent and command type filters.
    #[test]
    fn reverse_selection_keeps_parent_and_command_type_filters() {
        let root = TestDirectory::new("reverse-context");
        let parent = root.path().join("项目 目录");
        fs::create_dir(&parent).unwrap();
        fs::write(parent.join("测试.py"), []).unwrap();
        fs::write(parent.join("cs.py"), []).unwrap();
        fs::create_dir(parent.join("ceshi.py")).unwrap();
        let query = |filter| {
            complete_with_language(
                root.path(),
                "项目 目录/测试.py",
                filter,
                CandidateLanguage::English,
            )
            .unwrap()
        };
        assert_eq!(query(EntryFilter::Files), vec!["项目 目录/cs.py"]);
        assert_eq!(query(EntryFilter::Directories), vec!["项目 目录/ceshi.py/"]);
        assert_eq!(query(EntryFilter::Executables), vec!["项目 目录/ceshi.py/"]);
    }

    /// 检查切换语言时能否找到已有的类。
    /// Complete java names switch using existing class files.
    #[test]
    fn complete_java_names_switch_using_existing_class_files() {
        let root = TestDirectory::new("reverse-java");
        for name in ["测试.class", "cs.class", "cs1.class", "cs$Inner.class"] {
            fs::write(root.path().join(name), []).unwrap();
        }
        assert_eq!(
            complete_with_language(
                root.path(),
                "测试",
                EntryFilter::JavaClasses,
                CandidateLanguage::English
            )
            .unwrap(),
            vec!["cs"]
        );
        assert_eq!(
            complete_with_language(
                root.path(),
                "cs",
                EntryFilter::JavaClasses,
                CandidateLanguage::Chinese
            )
            .unwrap(),
            vec!["测试"]
        );
    }

    /// 检查带编号和多层目录的同名文件。
    /// Numbered collisions and nested leaves are filtered independently.
    #[test]
    fn numbered_collisions_and_nested_leaves_are_filtered_independently() {
        let root = TestDirectory::new("language-numbered");
        let parent = root.path().join("测试目录");
        fs::create_dir(&parent).unwrap();
        for name in [
            "cs1.py",
            "cs2.py",
            "cs3.py",
            "测试1.py",
            "测试2.py",
            "测试3.py",
        ] {
            fs::write(parent.join(name), []).unwrap();
        }
        let query = |typed, language| {
            complete_with_language(root.path(), typed, EntryFilter::Any, language)
                .unwrap()
        };
        assert_eq!(
            query("csml/cs1.py", CandidateLanguage::Auto),
            vec!["测试目录/cs1.py"]
        );
        assert_eq!(
            query("csml/cs1.py", CandidateLanguage::Chinese),
            vec!["测试目录/测试1.py"]
        );
        assert_eq!(
            query("csml/cs", CandidateLanguage::Chinese),
            vec![
                "测试目录/测试1.py",
                "测试目录/测试2.py",
                "测试目录/测试3.py"
            ]
        );
        assert_eq!(
            query("csml/cs", CandidateLanguage::English),
            vec!["测试目录/cs1.py", "测试目录/cs2.py", "测试目录/cs3.py"]
        );
    }

    /// 检查名字不存在时能否继续查目录。
    /// Missing real file remains a query and directories still navigate.
    #[test]
    fn missing_real_file_remains_a_query_and_directories_still_navigate() {
        let root = TestDirectory::new("missing-exact");
        fs::write(root.path().join("cs.py"), []).unwrap();
        fs::write(root.path().join("测试.py"), []).unwrap();
        assert_eq!(
            complete(root.path(), "c.py", EntryFilter::Any).unwrap(),
            vec!["cs.py", "测试.py"]
        );
        fs::create_dir(root.path().join("c.py")).unwrap();
        assert_eq!(
            complete(root.path(), "c.py", EntryFilter::Directories).unwrap(),
            vec!["c.py/"]
        );
        assert!(complete(root.path(), "c.py/", EntryFilter::Any)
            .unwrap()
            .is_empty());
        // A disallowed exact file must not bypass the command's type filter.
        assert!(complete(root.path(), "cs.py", EntryFilter::Directories)
            .unwrap()
            .is_empty());
    }

    /// 检查多层拼音路径能否逐层找到。
    /// Resolves nested pinyin paths.
    #[test]
    fn resolves_nested_pinyin_paths() {
        let root = TestDirectory::new("nested-path");
        let nested = root.path().join("测试目录");
        fs::create_dir(&nested).expect("parent directory");
        fs::write(nested.join("内部脚本.py"), "print('ok')").expect("nested file");

        let matches = complete(root.path(), "ceshimulu/neibu", EntryFilter::Files)
            .expect("nested completion");
        assert_eq!(matches, vec!["测试目录/内部脚本.py"]);
    }

    /// 检查命令能否分清文件和文件夹。
    /// Filters files and directories by command context.
    #[test]
    fn filters_files_and_directories_by_command_context() {
        let root = TestDirectory::new("entry-filter");
        fs::create_dir(root.path().join("你好")).expect("directory");
        fs::write(root.path().join("你好.txt"), "hello").expect("file");

        let directories = complete(root.path(), "nihao", EntryFilter::Directories)
            .expect("directories");
        assert_eq!(directories, vec!["你好/"]);

        let files = complete(root.path(), "nihao", EntryFilter::Files).expect("files");
        assert_eq!(files, vec!["你好.txt"]);
    }

    /// 检查只列出顶层类名并去掉后缀。
    /// Returns only top level java classes without extensions.
    #[test]
    fn returns_only_top_level_java_classes_without_extensions() {
        let root = TestDirectory::new("java-classes");
        fs::write(root.path().join("乘法表.class"), []).expect("main class");
        fs::write(root.path().join("乘法表$内部.class"), []).expect("inner class");

        let matches = complete(root.path(), "chengfabiao", EntryFilter::JavaClasses)
            .expect("classes");
        assert_eq!(matches, vec!["乘法表"]);
    }

    /// 检查没输入名字时是否隐藏点开头的文件。
    /// Hides dotfiles for an empty query.
    #[test]
    fn hides_dotfiles_for_an_empty_query() {
        let root = TestDirectory::new("dotfiles");
        fs::write(root.path().join(".hidden"), []).expect("hidden file");
        fs::write(root.path().join("visible"), []).expect("visible file");

        let matches = complete(root.path(), "", EntryFilter::Any).expect("completion");
        assert_eq!(matches, vec!["visible"]);
    }
}
