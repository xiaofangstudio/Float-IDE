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
    seed_demo(&app, &root)?;
    Ok(Bootstrap {
        root: root.to_string_lossy().to_string(),
        projects: scan_all(&root),
        kernel: format!("Copper {}（float-lang）", env!("CARGO_PKG_VERSION")),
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
