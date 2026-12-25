use std::fs;
use std::process::Command;

/// 分别核对普通候选、逐字回退和选项边界。Check fallback and operand scope.
#[test]
fn review_cases() {
    let root = std::env::temp_dir().join(format!("ptab-review-{}", std::process::id()));
    fs::create_dir(&root).unwrap();
    fs::write(root.join("重新.txt"), []).unwrap();
    fs::create_dir(root.join("重新")).unwrap();
    let query = |words: &[&str], fallback: bool| {
        let output = Command::new(env!("CARGO_BIN_EXE_ptab"))
            .env("XDG_CONFIG_HOME", &root)
            .env(
                "PINYINTAB_READING_FALLBACK",
                if fallback { "1" } else { "0" },
            )
            .arg("complete-command")
            .arg(&root)
            .arg((words.len() - 1).to_string())
            .args(words)
            .output()
            .unwrap();
        assert!(output.status.success());
        String::from_utf8(output.stdout).unwrap()
    };
    assert_eq!(query(&["cat", "chongxin.txt"], false), "重新.txt\n");
    assert_eq!(query(&["cat", "zhongxin.txt"], false), "");
    assert_eq!(query(&["cat", "zhongxin.txt"], true), "重新.txt\n");
    assert_eq!(query(&["cp", "-t", "cx"], false), "重新/\n");
    assert_eq!(query(&["cp", "-S", "cx"], false), "");
    assert_eq!(query(&["git", "commit", "-m", "cx"], false), "");
    assert_eq!(query(&["gcc", "-D", "cx"], false), "");
    assert_eq!(query(&["gcc", "-I", "cx"], false), "重新/\n");
    fs::write(root.join("中心.txt"), []).unwrap();
    assert_eq!(query(&["cat", "zhongxin.txt"], true), "中心.txt\n");
    fs::remove_dir_all(root).unwrap();
}
