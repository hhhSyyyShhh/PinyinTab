//! 按首字分组、长词在前，编译时生成静态查询表。
//! Generate longest-first buckets once, without parsing a dictionary on Tab.
use std::collections::{BTreeMap, BTreeSet};
use std::{env, fs, path::PathBuf};

/// 校验拼音并生成常量表。Validate syllables and emit immutable buckets.
fn main() {
    println!("cargo:rerun-if-changed=data/polyphonic.tsv");
    let mut seen = BTreeSet::new();
    let mut buckets = BTreeMap::new();
    for row in include_str!("data/polyphonic.tsv").lines() {
        let (word, syllables) = row.split_once('\t').expect("two columns");
        assert!(seen.insert(word), "duplicate {word}");
        let parts: Vec<_> = syllables.split_whitespace().collect();
        assert_eq!(word.chars().count(), parts.len(), "{word}");
        assert!(
            parts.len() >= 2
                && parts
                    .iter()
                    .all(|s| s.bytes().all(|b| b.is_ascii_lowercase()))
        );
        let initials: String = parts.iter().map(|s| s.as_bytes()[0] as char).collect();
        let key = word.chars().next().unwrap();
        buckets.entry(key).or_insert_with(Vec::new).push((
            word,
            parts.concat(),
            initials,
        ));
    }
    let mut code = String::from("match first {\n");
    for (key, mut entries) in buckets {
        entries.sort_by_key(|e| std::cmp::Reverse(e.0.chars().count()));
        code.push_str(&format!("{key:?} => &{entries:?},\n"));
    }
    code.push_str("_ => &[],\n}");
    let dir = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    fs::write(dir.join("readings.rs"), code).unwrap();
}
