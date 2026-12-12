//! 命令层。
//!
//! 桌面（Windows/Linux/macOS）和手机（Android）共用同一套内核，
//! 但两边"能干什么"不一样：手机上没有原生文件对话框、没有终端、没有多开，
//! 也不需要 MCP 服务端。所以这里按目标平台分两撮：
//!
//! * 两边都要：文件读写、语言内核、内存、目录监视 → 无条件编
//! * 只有桌面：对话框 / 终端 / 工程导出 / MCP / 文件关联 / 编译器环境 → cfg 掉
//!
//! 手机版的命令在 `mobile` 里，只有 Android 会注册。

pub mod fsx;
pub mod lang;
pub mod sysinfo;
pub mod watch;

#[cfg(not(target_os = "android"))]
pub mod host;
#[cfg(not(target_os = "android"))]
pub mod project;
#[cfg(not(target_os = "android"))]
pub mod terminal;
#[cfg(not(target_os = "android"))]
pub mod git;
#[cfg(not(target_os = "android"))]
pub mod plugins;
#[cfg(not(target_os = "android"))]
pub mod mcp;
#[cfg(not(target_os = "android"))]
pub mod assoc;
#[cfg(not(target_os = "android"))]
pub mod copper_env;

/// 手机版专用：工程库（App 私有目录）、新建/导入、示例工程。
#[cfg(target_os = "android")]
pub mod mobile;

/// 从 GUI 进程启动控制台子程序时，禁止 Windows 为它新建控制台窗口。
/// 只影响窗口分配；stdin/stdout/stderr 的管道重定向不受影响，
/// 所以 AOT 的 `ask` 照旧通过 IDE 的输入框接答案。
pub fn hide_console_window(cmd: &mut std::process::Command) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    #[cfg(not(windows))]
    {
        let _ = cmd;
    }
}
