use std::env;
use std::process::ExitCode;

/// 把启动参数交给负责读指令的函数。
/// Keep the binary entry point deliberately small. Argument handling lives in
/// the library so the completion engine can be tested without spawning a
/// subprocess.
fn main() -> ExitCode {
    pinyintab::cli::run(env::args_os())
}
