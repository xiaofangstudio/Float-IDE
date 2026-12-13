//! 手机版（Android）的工程库。
//!
//! 桌面版可以随便选盘符、选文件夹；手机上不行——Android 的存储是沙盒的，
//! 想弹一个"选择文件夹"要么走系统文件选择器（拿到的是 content:// 不是路径），
//! 要么把工程都放在 App 自己的目录里。第一版走后者：
//!
//! ```text
//! /data/user/0/com.xiaofangstudio.floatide/files/projects/
//!     恶魔轮盘/main.co
//!     我的第一个工程/main.co
//! ```
//!
//! 这样「打开 → 改 → 跑 → 看控制台」整条链都不依赖任何系统权限，
//! 卸载 App 才会连带删掉，也不会因为存储权限被拒而白屏。
//! 换手机 / 备份走 `mobile_import_project`（把整段源码贴进来即可）。

use serde::Serialize;
use std::path::{Component, Path, PathBuf};
use tauri::Manager;

/// 首次启动就摆在工程库里的示例：完整的恶魔轮盘（双模式 + 八件道具）。
const DEMO_DEMON: &str = include_str!("../../mobile_assets/demon/main.co");

/// 新建工程的默认内容。
const STARTER: &str = r#"/* 新工程：从这里开始写。F5 或右上角 ▶ 运行。 */

print("你好，Copper")

str name = ""
ask "你叫什么"
name = ans
print("你好，{name}")
"#;

#[derive(Serialize)]
pub struct MFile {
    pub name: String,
    pub path: String,
    pub size: u64,
}

#[derive(Serialize)]
pub struct MProject {
    pub name: String,
    pub path: String,
    pub files: Vec<MFile>,
}

#[derive(Serialize)]
pub struct Bootstrap {
    pub root: String,
    pub projects: Vec<MProject>,
    /// 内核版本，界面上「关于」用
    pub kernel: String,
}

fn projects_root(app: &tauri::AppHandle) -> Result<PathBuf, String> {
    let base = app
        .path()
        .app_data_dir()
        .map_err(|e| format!("拿不到 App 数据目录：{e}"))?;
    let root = base.join("projects");
    std::fs::create_dir_all(&root).map_err(|e| format!("建工程库失败：{e}"))?;
    Ok(root)
}

/// 路径必须落在工程库里：前端传什么都不能越界写到系统别处。
fn inside(root: &Path, p: &Path) -> bool {
    let mut depth = 0i32;
    for c in p.components() {
        match c {
            Component::ParentDir => {
                depth -= 1;
                if depth < 0 {
                    return false;
                }
            }
            Component::Normal(_) => depth += 1,
            _ => {}
        }
    }
    p.starts_with(root)
}

fn check(root: &Path, path: &str) -> Result<PathBuf, String> {
    let p = PathBuf::from(path);
    if !inside(root, &p) {
        return Err(format!("这个路径不在工程库里：{path}"));
    }
    Ok(p)
}

fn safe_name(name: &str) -> String {
    let s: String = name
        .chars()
        .map(|c| if "\\/:*?\"<>|".contains(c) { '-' } else { c })
        .collect();
    let s = s.trim().trim_matches('.').to_string();
    if s.is_empty() {
        "未命名".into()
    } else {
        s
    }
}

fn scan_project(_root: &Path, dir: &Path) -> Option<MProject> {
    if !dir.is_dir() {
        return None;
    }
    let mut files = Vec::new();
    let rd = std::fs::read_dir(dir).ok()?;
    for e in rd.flatten() {
        let p = e.path();
        if !p.is_file() {
            continue;
        }
        let name = p.file_name()?.to_string_lossy().to_string();
        // 只列能编辑/能跑的东西，别把 .float 之类的塞进来
        let ext = p.extension().map(|x| x.to_string_lossy().to_lowercase()).unwrap_or_default();
        if !matches!(ext.as_str(), "co" | "cw" | "json" | "txt" | "md" | "in") {
            continue;
        }
        files.push(MFile {
            name,
            path: p.to_string_lossy().to_string(),
            size: e.metadata().map(|m| m.len()).unwrap_or(0),
        });
    }
    files.sort_by(|a, b| a.name.cmp(&b.name));
    // main.co 永远排第一：它就是入口
    files.sort_by_key(|f| if f.name == "main.co" { 0 } else { 1 });
    Some(MProject {
        name: dir.file_name()?.to_string_lossy().to_string(),
        path: dir.to_string_lossy().to_string(),
        files,
    })
}

fn scan_all(root: &Path) -> Vec<MProject> {
    let mut out: Vec<MProject> = Vec::new();
    if let Ok(rd) = std::fs::read_dir(root) {
        for e in rd.flatten() {
            let p = e.path();
            if p.is_dir() {
                if let Some(pr) = scan_project(root, &p) {
                    out.push(pr);
                }
            }
        }
    }
    out.sort_by(|a, b| a.name.cmp(&b.name));
    out
}

fn seed_demo(app: &tauri::AppHandle, root: &Path) -> Result<(), String> {
    // 只在工程库空空如也时铺一次；用户删掉了就不再自动回来
    let marker = root.join(".seeded");
    if marker.exists() {
        return Ok(());
    }
    let dir = root.join("恶魔轮盘");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    std::fs::write(dir.join("main.co"), DEMO_DEMON).map_err(|e| e.to_string())?;
    let _ = std::fs::write(marker, b"1");
    let _ = app;
    Ok(())
}

#[tauri::command]
pub fn mobile_bootstrap(app: tauri::AppHandle) -> Result<Bootstrap, String> {
    let root = projects_root(&app)?;
    // 手机上没法打断点，路径靠 logcat 看（adb logcat -s FloatIde）
    eprintln!("[FloatIde] projects_root = {}", root.display());
    seed_demo(&app, &root)?;
    Ok(Bootstrap {
        root: root.to_string_lossy().to_string(),
        projects: scan_all(&root),
        kernel: format!("Copper {}", env!("CARGO_PKG_VERSION")),
    })
}

#[tauri::command]
pub fn mobile_new_project(app: tauri::AppHandle, name: String) -> Result<MProject, String> {
    let root = projects_root(&app)?;
    let mut dir = root.join(safe_name(&name));
    let mut i = 2;
    while dir.exists() {
        dir = root.join(format!("{}-{}", safe_name(&name), i));
        i += 1;
    }
    std::fs::create_dir_all(&dir).map_err(|e| format!("建工程失败：{e}"))?;
    std::fs::write(dir.join("main.co"), STARTER).map_err(|e| format!("写 main.co 失败：{e}"))?;
    scan_project(&root, &dir).ok_or_else(|| "工程建好但读不出来".to_string())
}

/// 导入：把一段源码变成一个工程（手机上没有文件选择器的替代方案）。
#[tauri::command]
pub fn mobile_import_project(
    app: tauri::AppHandle,
    name: String,
    code: String,
) -> Result<MProject, String> {
    let root = projects_root(&app)?;
    let dir = root.join(safe_name(&name));
    std::fs::create_dir_all(&dir).map_err(|e| format!("建工程失败：{e}"))?;
    std::fs::write(dir.join("main.co"), code).map_err(|e| format!("写 main.co 失败：{e}"))?;
    scan_project(&root, &dir).ok_or_else(|| "导入后读不出来".to_string())
}

#[tauri::command]
pub fn mobile_save_file(app: tauri::AppHandle, path: String, contents: String) -> Result<u64, String> {
    let root = projects_root(&app)?;
    let p = check(&root, &path)?;
    if let Some(dir) = p.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    std::fs::write(&p, contents.as_bytes()).map_err(|e| format!("保存失败：{e}"))?;
    Ok(std::fs::metadata(&p).map(|m| m.len()).unwrap_or(0))
}

#[tauri::command]
pub fn mobile_read_file(app: tauri::AppHandle, path: String) -> Result<String, String> {
    let root = projects_root(&app)?;
    let p = check(&root, &path)?;
    std::fs::read_to_string(&p).map_err(|e| format!("读文件失败：{e}"))
}

#[tauri::command]
pub fn mobile_new_file(app: tauri::AppHandle, project: String, name: String) -> Result<MFile, String> {
    let root = projects_root(&app)?;
    let dir = check(&root, &project)?;
    if !dir.is_dir() {
        return Err("工程不存在".into());
    }
    let mut file_name = safe_name(&name);
    if !file_name.ends_with(".co") && !file_name.ends_with(".cw") && !file_name.ends_with(".md") {
        file_name.push_str(".co");
    }
    let p = dir.join(&file_name);
    if p.exists() {
        return Err(format!("{file_name} 已经存在了"));
    }
    std::fs::write(&p, "/* 新文件 */\n").map_err(|e| e.to_string())?;
    Ok(MFile {
        name: file_name,
        path: p.to_string_lossy().to_string(),
        size: 10,
    })
}

#[tauri::command]
pub fn mobile_delete_file(app: tauri::AppHandle, path: String) -> Result<(), String> {
    let root = projects_root(&app)?;
    let p = check(&root, &path)?;
    std::fs::remove_file(&p).map_err(|e| format!("删不掉：{e}"))
}

#[tauri::command]
pub fn mobile_rename_file(app: tauri::AppHandle, path: String, name: String) -> Result<MFile, String> {
    let root = projects_root(&app)?;
    let p = check(&root, &path)?;
    let dir = p.parent().ok_or("文件路径不对")?.to_path_buf();
    let mut new_name = safe_name(&name);
    if !new_name.contains('.') {
        new_name.push_str(".co");
    }
    let to = dir.join(&new_name);
    if to.exists() && to != p {
        return Err(format!("{new_name} 已经存在了"));
    }
    std::fs::rename(&p, &to).map_err(|e| format!("改名失败：{e}"))?;
    Ok(MFile {
        name: new_name,
        path: to.to_string_lossy().to_string(),
        size: std::fs::metadata(&to).map(|m| m.len()).unwrap_or(0),
    })
}

#[tauri::command]
pub fn mobile_rename_project(app: tauri::AppHandle, path: String, name: String) -> Result<String, String> {
    let root = projects_root(&app)?;
    let p = check(&root, &path)?;
    let parent = p.parent().ok_or("工程路径不对")?.to_path_buf();
    let to = parent.join(safe_name(&name));
    if to.exists() {
        return Err("同名工程已存在".into());
    }
    std::fs::rename(&p, &to).map_err(|e| format!("改名失败：{e}"))?;
    Ok(to.to_string_lossy().to_string())
}

#[tauri::command]
pub fn mobile_delete_project(app: tauri::AppHandle, path: String) -> Result<(), String> {
    let root = projects_root(&app)?;
    let p = check(&root, &path)?;
    if p == root {
        return Err("不能删工程库根目录".into());
    }
    std::fs::remove_dir_all(&p).map_err(|e| format!("删不掉：{e}"))
}

/// 给前端拿示例源码（不落盘也能看）。第一版没用上，留着给"关于/示例"。
#[allow(dead_code)]
pub fn demo_source() -> &'static str {
    DEMO_DEMON
}

#[derive(Serialize)]
pub struct PendingImport {
    pub name: String,
    pub code: String,
}

/// 文件管理器点 .co 打开时，MainActivity 会把内容落到 files/imports/pending.co。
/// 前端轮询这个命令：有就取走建成工程，没有就返回 null。
fn crc32(data: &[u8]) -> u32 {
    let mut c: u32 = 0xFFFF_FFFF;
    for &b in data {
        c ^= b as u32;
        for _ in 0..8 {
            c = if c & 1 != 0 { (c >> 1) ^ 0xEDB8_8320 } else { c >> 1 };
        }
    }
    !c
}

/// 把一个工程打成 zip（STORED，不压缩，Android 上不能引 zip crate）
#[tauri::command]
pub fn mobile_export_zip(app: tauri::AppHandle, path: String) -> Result<String, String> {
    let root = projects_root(&app)?;
    let dir = check(&root, &path)?;
    if !dir.is_dir() {
        return Err("这不是一个工程目录".into());
    }
    let mut entries: Vec<(String, Vec<u8>)> = Vec::new();
    let rd = std::fs::read_dir(&dir).map_err(|e| format!("读不了工程：{e}"))?;
    for f in rd.flatten() {
        let p = f.path();
        if p.is_file() {
            let name = p.file_name().unwrap_or_default().to_string_lossy().to_string();
            let data = std::fs::read(&p).map_err(|e| format!("读 {name} 失败：{e}"))?;
            entries.push((name, data));
        }
    }
    if entries.is_empty() {
        return Err("工程里没有文件".into());
    }

    let mut out: Vec<u8> = Vec::new();
    let mut central: Vec<u8> = Vec::new();
    for (name, data) in &entries {
        let nb = name.as_bytes();
        let off = out.len() as u32;
        let crc = crc32(data);
        let size = data.len() as u32;
        let mut lh: Vec<u8> = Vec::new();
        lh.extend_from_slice(&0x0403_4b50u32.to_le_bytes());
        lh.extend_from_slice(&20u16.to_le_bytes());
        lh.extend_from_slice(&0u16.to_le_bytes());
        lh.extend_from_slice(&0u16.to_le_bytes());
        lh.extend_from_slice(&0u16.to_le_bytes()); // time
        lh.extend_from_slice(&0x21u16.to_le_bytes()); // date 1996-01-01
        lh.extend_from_slice(&crc.to_le_bytes());
        lh.extend_from_slice(&size.to_le_bytes());
        lh.extend_from_slice(&size.to_le_bytes());
        lh.extend_from_slice(&(nb.len() as u16).to_le_bytes());
        lh.extend_from_slice(&0u16.to_le_bytes());
        lh.extend_from_slice(nb);
        out.extend_from_slice(&lh);
        out.extend_from_slice(data);

        central.extend_from_slice(&0x0201_4b50u32.to_le_bytes());
        central.extend_from_slice(&20u16.to_le_bytes());
        central.extend_from_slice(&20u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0x21u16.to_le_bytes());
        central.extend_from_slice(&crc.to_le_bytes());
        central.extend_from_slice(&size.to_le_bytes());
        central.extend_from_slice(&size.to_le_bytes());
        central.extend_from_slice(&(nb.len() as u16).to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u32.to_le_bytes());
        central.extend_from_slice(&off.to_le_bytes());
        central.extend_from_slice(nb);
    }
    let cd_off = out.len() as u32;
    let cd_size = central.len() as u32;
    out.extend_from_slice(&central);
    out.extend_from_slice(&0x0605_4b50u32.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&(entries.len() as u16).to_le_bytes());
    out.extend_from_slice(&(entries.len() as u16).to_le_bytes());
    out.extend_from_slice(&cd_size.to_le_bytes());
    out.extend_from_slice(&cd_off.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());

    let name = dir.file_name().unwrap_or_default().to_string_lossy().to_string();
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let ex = app.path().app_data_dir().map_err(|e| e.to_string())?.join("exports");
    std::fs::create_dir_all(&ex).map_err(|e| format!("建目录失败：{e}"))?;
    let file = ex.join(format!("{name}-{stamp}.zip"));
    std::fs::write(&file, &out).map_err(|e| format!("写 zip 失败：{e}"))?;
    Ok(file.to_string_lossy().to_string())
}

#[derive(Serialize)]
pub struct MBackup {
    pub name: String,
    pub path: String,
    pub size: u64,
    pub project: String,
}

/// exports/ 里能看到的备份包（我们的 STORED zip）
#[tauri::command]
pub fn mobile_list_backups(app: tauri::AppHandle) -> Result<Vec<MBackup>, String> {
    let ex = app.path().app_data_dir().map_err(|e| e.to_string())?.join("exports");
    let mut out = Vec::new();
    if let Ok(rd) = std::fs::read_dir(&ex) {
        for f in rd.flatten() {
            let p = f.path();
            if p.extension().map(|e| e == "zip").unwrap_or(false) {
                let name = p.file_name().unwrap_or_default().to_string_lossy().to_string();
                // 示例·FizzBuzz-1797130953.zip → 示例·FizzBuzz
                let project = name
                    .trim_end_matches(".zip")
                    .rsplitn(2, '-')
                    .last()
                    .unwrap_or(&name)
                    .to_string();
                out.push(MBackup {
                    name,
                    path: p.to_string_lossy().to_string(),
                    size: std::fs::metadata(&p).map(|m| m.len()).unwrap_or(0),
                    project,
                });
            }
        }
    }
    out.sort_by(|a, b| b.name.cmp(&a.name));
    Ok(out)
}

/// 还原一个备份：解 STORED zip 到 projects/<工程名>-还原N
#[tauri::command]
pub fn mobile_restore_backup(app: tauri::AppHandle, path: String) -> Result<MProject, String> {
    let root = projects_root(&app)?;
    let ex = app.path().app_data_dir().map_err(|e| e.to_string())?.join("exports");
    let p = std::path::PathBuf::from(&path);
    if !p.starts_with(&ex) {
        return Err("只能还原 exports 里的备份".into());
    }
    let data = std::fs::read(&p).map_err(|e| format!("读备份失败：{e}"))?;
    let stem = p.file_stem().unwrap_or_default().to_string_lossy().to_string();
    let base = stem.rsplitn(2, '-').last().unwrap_or(&stem).to_string();
    let mut name = format!("{base}-还原");
    let mut n = 2;
    while root.join(&name).exists() {
        name = format!("{base}-还原{n}");
        n += 1;
    }
    let dir = root.join(&name);
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;

    let mut i = 0usize;
    let mut files = 0;
    while i + 30 <= data.len() {
        let sig = u32::from_le_bytes([data[i], data[i + 1], data[i + 2], data[i + 3]]);
        if sig != 0x0403_4b50 {
            break;
        }
        let size = u32::from_le_bytes([data[i + 18], data[i + 19], data[i + 20], data[i + 21]]) as usize;
        let name_len = u16::from_le_bytes([data[i + 26], data[i + 27]]) as usize;
        let extra_len = u16::from_le_bytes([data[i + 28], data[i + 29]]) as usize;
        let name_start = i + 30;
        if name_start + name_len > data.len() {
            break;
        }
        let raw = String::from_utf8_lossy(&data[name_start..name_start + name_len]).to_string();
        let fname = raw.rsplit('/').next().unwrap_or(&raw).trim().to_string();
        let data_start = name_start + name_len + extra_len;
        if data_start + size > data.len() {
            break;
        }
        if !fname.is_empty() && fname != ".seeded" && !fname.contains("..") {
            let _ = std::fs::write(dir.join(&fname), &data[data_start..data_start + size]);
            files += 1;
        }
        i = data_start + size;
    }
    if files == 0 {
        let _ = std::fs::remove_dir_all(&dir);
        return Err("这个 zip 里没有能还原的文件".into());
    }
    scan_project(&root, &dir).ok_or_else(|| "还原出来的工程读不出来".to_string())
}

#[tauri::command]
pub fn mobile_take_pending_import(app: tauri::AppHandle) -> Result<Option<PendingImport>, String> {
    let base = app
        .path()
        .app_data_dir()
        .map_err(|e| format!("拿不到 App 数据目录：{e}"))?;
    let dir = base.join("imports");
    let code_path = dir.join("pending.co");
    if !code_path.is_file() {
        return Ok(None);
    }
    let code = std::fs::read_to_string(&code_path).map_err(|e| format!("读导入文件失败：{e}"))?;
    let raw_name = std::fs::read_to_string(dir.join("pending.name")).unwrap_or_default();
    let _ = std::fs::remove_file(&code_path);
    let _ = std::fs::remove_file(dir.join("pending.name"));

    let stem = Path::new(raw_name.trim())
        .file_stem()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_default();
    let name = if stem.trim().is_empty() { "导入的工程".to_string() } else { stem };
    Ok(Some(PendingImport { name, code }))
}

/// 状态栏配色跟着 App 主题走：深色主题要浅色图标，否则白字压在深底上。
#[tauri::command]
pub fn mobile_set_status_bar(dark: bool) -> Result<(), String> {
    #[cfg(target_os = "android")]
    {
        use jni::{objects::JObject, objects::JValue, JavaVM};
        let ctx = ndk_context::android_context();
        let vm = unsafe { JavaVM::from_raw(ctx.vm() as *mut jni::sys::JavaVM) }
            .map_err(|e| format!("拿不到 JavaVM：{e}"))?;
        let mut env = vm
            .attach_current_thread()
            .map_err(|e| format!("attach 失败：{e}"))?;
        let activity = unsafe { JObject::from_raw(ctx.context() as jni::sys::jobject) };
        let res = env.call_method(
            &activity,
            "setStatusBarDark",
            "(Z)V",
            &[JValue::Bool(if dark { 1 } else { 0 })],
        );
        let _ = activity.into_raw();
        res.map(|_| ()).map_err(|e| format!("调 Kotlin 失败：{e}"))
    }
    #[cfg(not(target_os = "android"))]
    {
        let _ = dark;
        Ok(())
    }
}

/// 状态栏高度（物理像素），给网页算顶部安全区用。
#[tauri::command]
pub fn mobile_status_bar_height() -> Result<i32, String> {
    #[cfg(target_os = "android")]
    {
        use jni::{objects::JObject, JavaVM};
        let ctx = ndk_context::android_context();
        let vm = unsafe { JavaVM::from_raw(ctx.vm() as *mut jni::sys::JavaVM) }
            .map_err(|e| format!("拿不到 JavaVM：{e}"))?;
        let mut env = vm
            .attach_current_thread()
            .map_err(|e| format!("attach 失败：{e}"))?;
        let activity = unsafe { JObject::from_raw(ctx.context() as jni::sys::jobject) };
        let res = env.call_method(&activity, "statusBarHeightPx", "()I", &[]);
        let _ = activity.into_raw();
        res.and_then(|v| v.i())
            .map_err(|e| format!("读状态栏高度失败：{e}"))
    }
    #[cfg(not(target_os = "android"))]
    {
        Ok(0)
    }
}

/// 把文件交给系统分享面板（包里导出的 zip / 单个 .co 都能分享）。
#[tauri::command]
pub fn mobile_share_file(path: String) -> Result<bool, String> {
    #[cfg(target_os = "android")]
    {
        use jni::{objects::JObject, objects::JValue, JavaVM};
        let ctx = ndk_context::android_context();
        let vm = unsafe { JavaVM::from_raw(ctx.vm() as *mut jni::sys::JavaVM) }
            .map_err(|e| format!("拿不到 JavaVM：{e}"))?;
        let mut env = vm
            .attach_current_thread()
            .map_err(|e| format!("attach 失败：{e}"))?;
        let cls = env
            .find_class("com/xiaofangstudio/floatide/MainActivity")
            .map_err(|e| format!("找类失败：{e}"))?;
        let inst = env
            .get_static_field(&cls, "current", "Lcom/xiaofangstudio/floatide/MainActivity;")
            .and_then(|v| v.l())
            .map_err(|e| format!("拿 Activity 失败：{e}"))?;
        let js = env.new_string(path.clone()).map_err(|e| format!("建字符串失败：{e}"))?;
        let res = env.call_method(
            &inst,
            "shareFile",
            "(Ljava/lang/String;)Z",
            &[JValue::Object(js.as_ref())],
        );
        let _ = inst.into_raw();
        res.and_then(|v| v.z())
            .map_err(|e| format!("分享失败：{e}"))
    }
    #[cfg(not(target_os = "android"))]
    {
        let _ = path;
        Ok(false)
    }
}
