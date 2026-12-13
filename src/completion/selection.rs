//! Candidate language selection, independent of command and file-type filters.

/// Controls which *final path components* may be returned.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum CandidateLanguage {
    /// Keep both literal and Pinyin matches (the diagnostic protocol default).
    #[default]
    All,
    /// Prefer non-Han names for a non-empty query, falling back to Han names.
    Auto,
    /// Names containing a Han character, including mixed Chinese/ASCII names.
    Chinese,
    /// Names without Han characters; not restricted to ASCII or English words.
    English,
}

impl CandidateLanguage {
    /// 把语言选项换成程序认识的选择。
    /// Parse the stable shell protocol spelling without locale-dependent rules.
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "all" => Some(Self::All),
            "auto" => Some(Self::Auto),
            "chinese" => Some(Self::Chinese),
            "english" => Some(Self::English),
            _ => None,
        }
    }

    /// 按语言设置判断这个名字能不能留下。
    /// Check whether this name belongs to the selected language.
    pub(super) fn accepts(self, name: &str) -> bool {
        match self {
            Self::Chinese => contains_han(name),
            Self::English => !contains_han(name),
            Self::All | Self::Auto => true,
        }
    }
}

/// 看看这个名字里有没有汉字。
/// Identify Han script blocks rather than treating every non-ASCII name as
/// Chinese. A Chinese parent directory must not classify an English leaf as
/// Chinese, so callers pass the final component only.
pub(super) fn contains_han(name: &str) -> bool {
    name.chars().any(|character| {
        matches!(character as u32,
            0x3400..=0x4dbf | 0x4e00..=0x9fff | 0xf900..=0xfaff |
            0x20000..=0x2fa1f | 0x30000..=0x323af)
    })
}

/// 核对整个中文名和拼音名是否对应。
/// Compare complete names across scripts, not prefixes. In particular,
/// 测试.py must not switch to cs1.py merely because `cs` is its initials.
pub(super) fn equivalent_name(source: &str, candidate: &str) -> bool {
    let mapper = crate::NameMapper;
    let (chinese, latin) = match (contains_han(source), contains_han(candidate)) {
        (true, false) => (source, candidate),
        (false, true) => (candidate, source),
        _ => return false,
    };
    let aliases = mapper.aliases(chinese);
    aliases.full.eq_ignore_ascii_case(latin)
        || aliases.initials.eq_ignore_ascii_case(latin)
}

#[cfg(test)]
mod tests {
    use super::{contains_han, equivalent_name, CandidateLanguage};

    /// 检查其他文字会不会被当成汉字。
    /// Distinguishes han from other non ascii names.
    #[test]
    fn distinguishes_han_from_other_non_ascii_names() {
        for name in ["测试.py", "test测试1.py", "\u{20000}.txt"] {
            assert!(contains_han(name), "{name}");
        }
        for name in ["cs1.py", "café.txt", "данные.txt", "📄.txt"] {
            assert!(!contains_han(name), "{name}");
        }
    }

    /// 检查只接受约定好的语言选项。
    /// Parses only documented language values.
    #[test]
    fn parses_only_documented_language_values() {
        for value in ["all", "auto", "chinese", "english"] {
            assert!(CandidateLanguage::parse(value).is_some());
        }
        assert_eq!(CandidateLanguage::parse("zh"), None);
        assert_eq!(CandidateLanguage::parse(""), None);
    }

    /// 检查整名匹配时数字和后缀是否一致。
    /// Complete equivalence preserves numbers extensions and mixed names.
    #[test]
    fn complete_equivalence_preserves_numbers_extensions_and_mixed_names() {
        for (chinese, latin) in [
            ("测试.py", "cs.py"),
            ("测试.py", "ceshi.py"),
            ("测试1.py", "CS1.py"),
            ("测试-v2.py", "cs-v2.py"),
            ("项目 说明.txt", "xm sm.txt"),
        ] {
            assert!(equivalent_name(chinese, latin));
            assert!(equivalent_name(latin, chinese));
        }
        for candidate in ["c.py", "cs1.py", "cs.txt", "cs.py.bak", "测视.py"] {
            assert!(!equivalent_name("测试.py", candidate), "{candidate}");
        }
    }
}
