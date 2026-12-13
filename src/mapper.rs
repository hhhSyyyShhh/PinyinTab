use pinyin::ToPinyin;

/// Search aliases generated for one real filesystem name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Aliases {
    /// Tone-free full Pinyin while preserving non-Chinese characters.
    pub full: String,
    /// The first letter of each Pinyin syllable.
    pub initials: String,
}

/// Converts real names into full-Pinyin and initial-letter aliases.
#[derive(Debug, Default)]
pub struct NameMapper;

impl NameMapper {
    /// 把文件名转成全拼和首字母两种写法。
    /// Generate aliases without changing the real name on disk.
    pub fn aliases(&self, name: &str) -> Aliases {
        let mut full = String::new();
        let mut initials = String::new();
        let mut rest = name;

        while !rest.is_empty() {
            // Phrase overrides are checked before individual characters because
            // some Chinese characters have context-dependent pronunciations.
            if let Some((phrase, reading, abbreviated)) = phrase_reading(rest) {
                full.push_str(reading);
                initials.push_str(abbreviated);
                rest = &rest[phrase.len()..];
                continue;
            }

            let ch = rest.chars().next().expect("non-empty input");
            rest = &rest[ch.len_utf8()..];
            if let Some(reading) = ch.to_pinyin() {
                let plain = reading.plain();
                full.push_str(plain);
                initials.push(plain.chars().next().expect("non-empty pinyin"));
            } else {
                // Extensions, numbers, spaces and punctuation must remain
                // searchable exactly as they appear in the real name.
                full.push(ch);
                initials.push(ch);
            }
        }

        Aliases { full, initials }
    }
}

/// 先查词组，选对多音字的读音。
/// Return the longest known phrase reading at the beginning of `input`.
fn phrase_reading(input: &str) -> Option<(&'static str, &'static str, &'static str)> {
    const READINGS: &[(&str, &str, &str)] = &[
        ("重庆", "chongqing", "cq"),
        ("银行", "yinhang", "yh"),
        ("行长", "hangzhang", "hz"),
    ];
    READINGS
        .iter()
        .find(|(phrase, _, _)| input.starts_with(phrase))
        .copied()
}

#[cfg(test)]
mod tests {
    use super::NameMapper;

    /// 检查中文脚本名能否转成拼音。
    /// Maps python file.
    #[test]
    fn maps_python_file() {
        let aliases = NameMapper.aliases("测试.py");
        assert_eq!(aliases.full, "ceshi.py");
        assert_eq!(aliases.initials, "cs.py");
    }

    /// 检查中英文混合文件名怎样转拼音。
    /// Maps mixed file.
    #[test]
    fn maps_mixed_file() {
        let aliases = NameMapper.aliases("项目-v2说明.md");
        assert_eq!(aliases.full, "xiangmu-v2shuoming.md");
        assert_eq!(aliases.initials, "xm-v2sm.md");
    }

    /// 检查多音字是否优先按词组读。
    /// Applies phrase pronunciation before single characters.
    #[test]
    fn applies_phrase_pronunciation_before_single_characters() {
        let aliases = NameMapper.aliases("重庆银行");
        assert_eq!(aliases.full, "chongqingyinhang");
        assert_eq!(aliases.initials, "cqyh");
    }

    /// 检查英文和符号能否原样保留。
    /// Preserves ascii names.
    #[test]
    fn preserves_ascii_names() {
        let aliases = NameMapper.aliases("test-v2.rs");
        assert_eq!(aliases.full, "test-v2.rs");
        assert_eq!(aliases.initials, "test-v2.rs");
    }
}
