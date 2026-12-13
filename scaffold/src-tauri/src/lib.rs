pub mod commands;
pub mod startup;

#[cfg(not(target_os = "android"))]
use commands::terminal::PtyState;
#[cfg(not(target_os = "android"))]
use tauri::Emitter;
#[cfg(not(target_os = "android"))]
use tauri::Manager;

#[cfg(not(target_os = "android"))]
pub struct AppState {
    pub ptys: PtyState,
}

/// 崩溃落盘：Rust 侧 panic 时把时间和调用栈写进 %APPDATA%\Float\crash.log。
///
/// 为什么要有这个：以前一旦后端 panic，用户看到的就是"界面不动了/一片黑"，
/// 我们这边连一行线索都拿不到，只能猜。现在至少有据可查。
///
/// 手机版没有 APPDATA，panic 直接进 logcat，不落盘。
#[cfg(not(target_os = "android"))]
fn install_crash_log() {
    let prev = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let mut path = std::env::var("APPDATA").map(std::path::PathBuf::from).unwrap_or_default();
        path.push("Float");
        let _ = std::fs::create_dir_all(&path);
        path.push("crash.log");
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        let text = format!(
            "\n===== {} =====\n{}\n(位置: {:?})\n",
            stamp,
            info,
            info.location()
        );
        use std::io::Write;
        if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(&path) {
            let _ = f.write_all(text.as_bytes());
        }
        prev(info);
    }));
}

/// 桌面版注册的全部命令（和以前一模一样，一个都没少）。
#[cfg(not(target_os = "android"))]
fn desktop_handlers() -> impl Fn(tauri::ipc::Invoke<tauri::Wry>) -> bool + Send + Sync + 'static {
    tauri::generate_handler![
        // 进程自身内存（状态栏右下角那个 MB）
        commands::sysinfo::sysinfo_mem,
        // 文件系统
        commands::fsx::fs_list,
        commands::watch::fs_watch_start,
        commands::fsx::fs_read,
        commands::fsx::fs_read_b64,
        commands::fsx::fs_write,
        commands::fsx::fs_write_checked,
        commands::fsx::fs_stat,
        commands::fsx::project_lock_acquire,
        commands::fsx::project_lock_touch,
        commands::fsx::project_lock_release,
        commands::fsx::fs_mkdir,
        commands::fsx::fs_rename,
        commands::fsx::fs_delete,
        // 宿主信息（给 F6 解释通道补 os.* 那一套）
        commands::host::host_info,
        commands::host::host_setenv,
        commands::host::host_run_cmd,
        commands::host::host_fetch,
        // 工程
        commands::project::project_new,
        commands::project::recent_get,
        commands::project::recent_push,
        commands::project::recent_remove,
        commands::lang::lang_run,
        commands::lang::lang_input,
        commands::lang::lang_stop,
        commands::lang::lang_check,
        // Copper 环境（第 3 步：IDE 读环境，不再自带编译）
        commands::copper_env::copper_env_info,
        commands::copper_env::copper_env_compilers,
        commands::copper_env::copper_env_set,
        commands::copper_env::copper_env_clear,
        commands::copper_env::copper_env_install,
        commands::copper_env::copper_env_bind_compiler,
        commands::copper_env::copper_env_unbind_compiler,
        commands::copper_env::copper_env_assets,
        commands::copper_env::copper_env_read_asset,
        commands::copper_env::copper_run_aot,
        commands::copper_env::copper_aot_input,
        commands::copper_env::copper_aot_stop,
        commands::copper_env::copper_build,
        commands::project::pick_folder,
        commands::project::pick_open_file,
        commands::project::startup_path,
        commands::project::pick_save_file,
        commands::project::pick_image,
        commands::project::project_export_zip,
        commands::project::project_import_zip,
        commands::project::open_path,
        commands::project::detect_env,
        // 终端
        commands::terminal::pty_create,
        commands::terminal::pty_write,
        commands::terminal::pty_resize,
        commands::terminal::pty_close,
        // 插件
        commands::plugins::plugin_root_dir,
        commands::plugins::plugin_scan,
        commands::plugins::plugin_read_file,
        commands::plugins::plugin_write_file,
        commands::plugins::plugin_install_dir,
        commands::plugins::plugin_uninstall,
        commands::plugins::plugin_reveal,
        commands::plugins::plugin_state_path,
        commands::plugins::plugin_registry,
        // MCP
        commands::mcp::mcp_start,
        commands::mcp::mcp_stop,
        commands::mcp::mcp_status,
        commands::mcp::mcp_log,
        commands::mcp::mcp_reply,
        // Git
        commands::git::git_available,
        commands::git::git_run,
        // 文件关联（Windows 用户级注册表，用户手动触发）
        commands::assoc::assoc_status,
        commands::assoc::assoc_register,
        commands::assoc::assoc_unregister,
    ]
}

/// 手机版命令：工程库 + 文件 + 内核运行，够「打开工程 → 改 → 跑 → 看控制台」一条链。
#[cfg(target_os = "android")]
fn mobile_handlers() -> impl Fn(tauri::ipc::Invoke<tauri::Wry>) -> bool + Send + Sync + 'static {
    tauri::generate_handler![
        commands::mobile::mobile_bootstrap,
        commands::mobile::mobile_new_project,
        commands::mobile::mobile_import_project,
        commands::mobile::mobile_save_file,
        commands::mobile::mobile_new_file,
        commands::mobile::mobile_delete_file,
        commands::mobile::mobile_rename_file,
        commands::mobile::mobile_export_zip,
        commands::mobile::mobile_list_backups,
        commands::mobile::mobile_restore_backup,
        commands::mobile::mobile_rename_project,
        commands::mobile::mobile_delete_project,
        commands::mobile::mobile_read_file,
        commands::mobile::mobile_take_pending_import,
        commands::mobile::mobile_set_status_bar,
        commands::mobile::mobile_status_bar_height,
        commands::mobile::mobile_share_file,
        commands::lang::lang_run,
        commands::lang::lang_input,
        commands::lang::lang_stop,
        commands::lang::lang_check,
    ]
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    #[cfg(not(target_os = "android"))]
    install_crash_log();

    #[cfg(not(target_os = "android"))]
    let builder = tauri::Builder::default()
        // 单实例：双击 .co 时 Windows 会再起一个 exe，两个 WebView2 抢同一个
        // 用户数据目录 → 渲染进程直接被干掉（表现就是"加载到一半闪退"）。
        // 现在第二个实例只负责把路径递给已在跑的那个窗口，然后自己退出。
        .plugin(tauri_plugin_single_instance::init(|app, argv, _cwd| {
            if let Some(w) = app.get_webview_window("main") {
                let _ = w.unminimize();
                let _ = w.show();
                let _ = w.set_focus();
            }
            if let Some(p) = argv
                .iter()
                .skip(1)
                .find(|a| !a.starts_with('-') && std::path::Path::new(a.as_str()).exists())
            {
                let _ = app.emit("float://open-path", p.clone());
            }
        }))
        .manage(AppState { ptys: PtyState::new() })
        .manage(commands::mcp::McpState::new())
        .invoke_handler(desktop_handlers());

    #[cfg(target_os = "android")]
    let builder = tauri::Builder::default().invoke_handler(mobile_handlers());

    builder
        .setup(|_app| {
            #[cfg(not(target_os = "android"))]
            {
                let win = _app.get_webview_window("main").expect("主窗口缺失");
                win.set_title("Float IDE").ok();
                /* 绿色版没有安装器，正式版第一次启动时自己把 .co / .cw 关联好，
                 * 资源管理器里才有图标、双击才会进这里。只写当前用户，失败也不拦启动。
                 * debug 构建跳过——开发时 exe 在 target/debug 里，关联过去会指向临时文件。 */
                if !cfg!(debug_assertions) {
                    if let Err(e) = commands::assoc::assoc_register() {
                        eprintln!("[assoc] 自动关联失败（不影响使用）：{e}");
                    }
                }
            }
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}