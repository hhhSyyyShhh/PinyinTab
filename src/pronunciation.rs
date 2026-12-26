//! 只读词组表。Read-only phrase overrides.
type Entry = (&'static str, &'static str, &'static str);

/// 只检查首字相同的词组。Look up the longest matching prefix in one bucket.
pub(crate) fn phrase_reading(input: &str) -> Option<Entry> {
    let first = input.chars().next()?;
    let entries: &[Entry] = include!(concat!(env!("OUT_DIR"), "/readings.rs"));
    entries
        .iter()
        .find(|(word, _, _)| input.starts_with(word))
        .copied()
}

#[cfg(test)]
mod tests {
    use super::*;
    use pinyin::ToPinyinMulti;

    /// 验证单字可用读音和长词优先。Check allowed syllables and prefix precedence.
    #[test]
    fn dictionary_consistency() {
        for row in include_str!("../data/polyphonic.tsv").lines() {
            let (word, parts) = row.split_once('\t').unwrap();
            assert_eq!(phrase_reading(word).unwrap().0, word);
            for (ch, sound) in word.chars().zip(parts.split_whitespace()) {
                assert!(
                    ch.to_pinyin_multi()
                        .unwrap()
                        .into_iter()
                        .any(|p| p.plain() == sound),
                    "{word} {ch} {sound}"
                );
            }
        }
        assert_eq!(phrase_reading("银行行长.txt").unwrap().0, "银行行长");
        assert_eq!(phrase_reading("音乐会记录").unwrap().0, "音乐会");
        assert_eq!(phrase_reading("行程表").unwrap().1, "xingcheng");
    }
}
