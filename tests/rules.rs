use std::fs;
use std::process::Command;

/// 检查自定义规则只影响指定的参数。
/// Check option scope and user overrides.
#[test]
fn options_respect_user_rules_and_boundaries() {
    let root = std::env::temp_dir().join(format!("ptab-rules-{}", std::process::id()));
    fs::create_dir(&root).unwrap();
    let config = root.join("pinyintab");
    fs::create_dir(&config).unwrap();
    let file = config.join("rules.conf");
    fs::write(root.join("测试.txt"), []).unwrap();
    fs::create_dir(root.join("测试目录")).unwrap();
    let complete = |words: &[&str]| {
        let output = Command::new(env!("CARGO_BIN_EXE_ptab"))
            .env("XDG_CONFIG_HOME", &root)
            .arg("complete-command")
            .arg(&root)
            .arg((words.len() - 1).to_string())
            .args(words)
            .output()
            .unwrap();
        assert!(output.status.success());
        String::from_utf8(output.stdout).unwrap()
    };
    let both = "测试.txt\n测试目录/\n";
    assert_eq!(complete(&["viewer", "--username", "ceshi"]), "");
    assert_eq!(complete(&["viewer", "--port", "ceshi"]), "");
    assert_eq!(complete(&["viewer", "--", "--port", "ceshi"]), both);
    assert_eq!(complete(&["viewer", "ceshi"]), both);
    fs::write(
        &file,
        "viewer --label text\nviewer --input file\nviewer --cache dir\n",
    )
    .unwrap();
    assert_eq!(complete(&["viewer", "--label", "ceshi"]), "");
    assert_eq!(complete(&["viewer", "--label", "x", "ceshi"]), both);
    assert_eq!(complete(&["viewer", "--input", "ceshi"]), "测试.txt\n");
    assert_eq!(
        complete(&["/bin/viewer", "--cache", "ceshi"]),
        "测试目录/\n"
    );
    assert_eq!(
        complete(&["env", "LANG=C", "viewer", "--label", "ceshi"]),
        ""
    );
    assert_eq!(complete(&["other", "--label", "ceshi"]), both);
    fs::write(&file, "viewer --label file\nviewer --label text\n").unwrap();
    assert_eq!(complete(&["viewer", "--label", "ceshi"]), "测试.txt\n");
    fs::remove_dir_all(root).unwrap();
}
