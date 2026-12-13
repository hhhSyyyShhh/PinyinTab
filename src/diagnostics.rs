use std::env;

#[cfg(target_os = "linux")]
use std::{fs, process::Command};

/// 列出程序版本和电脑的系统信息。
/// Build the diagnostic report printed by `ptab doctor`.
pub(crate) fn doctor_report() -> String {
    let report = format!(
        "product: PinyinTab\nversion: {}\nplatform: {}\narchitecture: {}\nmode: shell completion (FUSE is not required)",
        env!("CARGO_PKG_VERSION"),
        env::consts::OS,
        env::consts::ARCH
    );

    #[cfg(target_os = "linux")]
    let report = append_linux_details(report);

    report
}

/// 补充系统发行版和运行库信息。
/// Append linux details.
#[cfg(target_os = "linux")]
fn append_linux_details(mut report: String) -> String {
    if let Some(distribution) = linux_distribution() {
        report.push_str("\ndistribution: ");
        report.push_str(&distribution);
    }
    if let Some(libc) = linux_libc() {
        report.push_str("\nlibc: ");
        report.push_str(&libc);
    }
    report
}

/// 把程序名称和版本号拼成一行。
/// Build the compact version string printed by `ptab version`.
pub(crate) fn version_report() -> String {
    format!("PinyinTab {}", env!("CARGO_PKG_VERSION"))
}

/// 从系统文件读出发行版名称。
/// Read the human-friendly Linux distribution name used in bug reports.
#[cfg(target_os = "linux")]
fn linux_distribution() -> Option<String> {
    let os_release = fs::read_to_string("/etc/os-release").ok()?;
    parse_os_release_value(&os_release, "PRETTY_NAME")
}

/// 查询系统正在用的运行库版本。
/// Ask libc's standard configuration utility for the runtime glibc version.
#[cfg(target_os = "linux")]
fn linux_libc() -> Option<String> {
    let output = Command::new("getconf")
        .arg("GNU_LIBC_VERSION")
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let value = String::from_utf8(output.stdout).ok()?;
    let value = value.trim();
    (!value.is_empty()).then(|| value.to_owned())
}

/// 从系统信息里取出指定项目的值。
/// Parse os release value.
#[cfg(target_os = "linux")]
fn parse_os_release_value(contents: &str, key: &str) -> Option<String> {
    let prefix = format!("{key}=");
    contents.lines().find_map(|line| {
        let value = line.strip_prefix(&prefix)?.trim();
        let value = value
            .strip_prefix('"')
            .and_then(|quoted| quoted.strip_suffix('"'))
            .unwrap_or(value);
        Some(value.replace("\\\"", "\""))
    })
}

#[cfg(test)]
mod tests {
    use super::{doctor_report, version_report};

    /// 检查诊断结果是否包含版本和系统信息。
    /// Doctor contains release and platform information.
    #[test]
    fn doctor_contains_release_and_platform_information() {
        let report = doctor_report();
        assert!(report.contains("product: PinyinTab"));
        assert!(report.contains(concat!("version: ", env!("CARGO_PKG_VERSION"))));
        assert!(report.contains("mode: shell completion"));
    }

    /// 检查显示的版本与项目版本是否一致。
    /// Version uses the cargo package version.
    #[test]
    fn version_uses_the_cargo_package_version() {
        assert_eq!(
            version_report(),
            concat!("PinyinTab ", env!("CARGO_PKG_VERSION"))
        );
    }

    /// 检查能否从系统文件读出发行版名称。
    /// Parses pretty name from os release.
    #[cfg(target_os = "linux")]
    #[test]
    fn parses_pretty_name_from_os_release() {
        let contents = "NAME=Example\nPRETTY_NAME=\"Example Linux 9\"\n";
        assert_eq!(
            super::parse_os_release_value(contents, "PRETTY_NAME"),
            Some("Example Linux 9".to_owned())
        );
    }
}
