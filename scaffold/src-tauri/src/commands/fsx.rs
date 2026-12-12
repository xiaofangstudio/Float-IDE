use serde::Serialize;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

/* ───────── 写安全 ─────────
 * 1) 原子写：先写同目录临时文件再 rename，避免写到一半被另一个进程/窗口读到半截内容。
 * 2) 版本校验：写前比对 mtime，若被别的进程（或另一个 Float IDE 窗口）改过则拒绝，
 *    交回前端提示「文件已被外部修改」，而不是静默覆盖用户代码。
 */

fn mtime_ms(p: &Path) -> u64 {
    std::fs::metadata(p)
        .and_then(|m| m.modified())
        .map(|t| t.duration_since(UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0))
        .unwrap_or(0)
}

/// 原子写：内容先落盘到 <name>.float-tmp-<pid>-<n>，再 rename 覆盖目标。
fn atomic_write(path: &Path, contents: &str) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let pid = std::process::id();
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let tmp_name = format!(
        ".{}.float-tmp-{}-{}",
        path.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| "f".into()),
        pid,
        nonce
    );
    let tmp = path.parent().unwrap_or(Path::new(".")).join(tmp_name);
    let r = (|| -> Result<(), String> {
        let mut f = std::fs::File::create(&tmp).map_err(|e| e.to_string())?;
        std::io::Write::write_all(&mut f, contents.as_bytes()).map_err(|e| e.to_string())?;
        f.sync_all().map_err(|e| e.to_string())?;
        drop(f);
        std::fs::rename(&tmp, path).map_err(|e| e.to_string())
    })();
    if r.is_err() {
        let _ = std::fs::remove_file(&tmp); // 清理残留，别在工程里留垃圾
    }
    r
}

#[derive(Serialize)]
pub struct FileEntry {
    pub name: String,
    #[serde(rename = "relPath")]
    pub rel_path: String,
    #[serde(rename = "isDir")]
    pub is_dir: bool,
    pub size: u64,
}

fn list_one(dir: &str) -> Result<Vec<FileEntry>, String> {
    let base = Path::new(dir);
    let mut out = Vec::new();
    let rd = std::fs::read_dir(base).map_err(|e| e.to_string())?;
    for e in rd.flatten() {
        let name = e.file_name().to_string_lossy().to_string();
        if name == "." || name == ".." { continue; }
        let meta = e.metadata().map_err(|e| e.to_string())?;
        out.push(FileEntry {
            name: name.clone(),
            rel_path: name,
            is_dir: meta.is_dir(),
            size: if meta.is_file() { meta.len() } else { 0 },
        });
    }
    out.sort_by(|a, b| b.is_dir.cmp(&a.is_dir).then(a.name.to_lowercase().cmp(&b.name.to_lowercase())));
    Ok(out)
}

#[tauri::command]
pub fn fs_list(dir: String) -> Result<Vec<FileEntry>, String> {
    list_one(&dir)
}

#[tauri::command]
pub fn fs_read(path: String) -> Result<String, String> {
    std::fs::read_to_string(&path).map_err(|e| format!("读取失败 {}: {}", path, e))
}

/// 图片预览：读成 data URL，前端 <img src> 直接用。
/// 走 base64 而不是 asset:// 协议，是为了不动 tauri.conf 的 assetProtocol scope，
/// 也不让工程目录以外的路径有被页面读到的机会。
#[derive(Serialize, Clone)]
pub struct ImgData {
    pub mime: String,
    pub b64: String,
    pub size: u64,
}

#[tauri::command]
pub fn fs_read_b64(path: String) -> Result<ImgData, String> {
    let p = Path::new(&path);
    let meta = std::fs::metadata(p).map_err(|e| format!("读取失败 {}: {}", path, e))?;
    // 预览只服务图片，超过 64MB 的直接拒绝，免得把界面拖死
    if meta.len() > 64 * 1024 * 1024 {
        return Err(format!("图片太大（{:.1} MB），预览上限 64 MB", meta.len() as f64 / 1048576.0));
    }
    let bytes = std::fs::read(p).map_err(|e| format!("读取失败 {}: {}", path, e))?;
    let ext = p
        .extension()
        .map(|s| s.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    let mime = match ext.as_str() {
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "webp" => "image/webp",
        "gif" => "image/gif",
        "bmp" => "image/bmp",
        "svg" => "image/svg+xml",
        "ico" => "image/x-icon",
        "avif" => "image/avif",
        _ => "application/octet-stream",
    };
    Ok(ImgData {
        mime: mime.to_string(),
        b64: base64_encode(&bytes),
        size: meta.len(),
    })
}

/// 标准 base64（带 = 填充）。只为预览用，不引 crate。
fn base64_encode(data: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity((data.len() + 2) / 3 * 4);
    let mut i = 0;
    while i + 3 <= data.len() {
        let n = ((data[i] as u32) << 16) | ((data[i + 1] as u32) << 8) | data[i + 2] as u32;
        out.push(T[(n >> 18) as usize & 63] as char);
        out.push(T[(n >> 12) as usize & 63] as char);
        out.push(T[(n >> 6) as usize & 63] as char);
        out.push(T[n as usize & 63] as char);
        i += 3;
    }
    let rest = data.len() - i;
    if rest == 1 {
        let n = (data[i] as u32) << 16;
        out.push(T[(n >> 18) as usize & 63] as char);
        out.push(T[(n >> 12) as usize & 63] as char);
        out.push('=');
        out.push('=');
    } else if rest == 2 {
        let n = ((data[i] as u32) << 16) | ((data[i + 1] as u32) << 8);
        out.push(T[(n >> 18) as usize & 63] as char);
        out.push(T[(n >> 12) as usize & 63] as char);
        out.push(T[(n >> 6) as usize & 63] as char);
        out.push('=');
    }
    out
}

/// 文件版本指纹：修改时间（ms）+ 字节数。前端用来判断磁盘内容是否被外部改动过。
#[derive(Serialize, Clone, Copy)]
pub struct FileStat {
    #[serde(rename = "mtimeMs")]
    pub mtime_ms: u64,
    pub size: u64,
    pub exists: bool,
}

#[tauri::command]
pub fn fs_stat(path: String) -> FileStat {
    let p = Path::new(&path);
    match std::fs::metadata(p) {
        Ok(m) => FileStat {
            mtime_ms: mtime_ms(p),
            size: m.len(),
            exists: true,
        },
        Err(_) => FileStat { mtime_ms: 0, size: 0, exists: false },
    }
}

/// 带版本校验的写：expect_mtime_ms 为 0 表示「不校验」（新建/强制覆盖）。
/// 磁盘 mtime 与期望不一致 → 返回 Err("CONFLICT")，由前端决定覆盖还是重载。
#[tauri::command]
pub fn fs_write_checked(
    path: String,
    contents: String,
    expect_mtime_ms: u64,
) -> Result<FileStat, String> {
    let p = Path::new(&path);
    let cur = mtime_ms(p);
    if p.exists() && expect_mtime_ms != 0 && cur != expect_mtime_ms {
        return Err("CONFLICT".into());
    }
    atomic_write(p, &contents)?;
    let after = std::fs::metadata(p).map_err(|e| e.to_string())?;
    Ok(FileStat { mtime_ms: mtime_ms(p), size: after.len(), exists: true })
}

#[tauri::command]
pub fn fs_write(path: String, contents: String) -> Result<(), String> {
    atomic_write(Path::new(&path), &contents).map_err(|e| format!("写入失败 {}: {}", path, e))
}

/* ───────── 工程占用锁 ─────────
 * 两个 Float IDE 同时打开同一个工程时，互相覆盖文件是最容易丢代码的情况。
 * 这里用「心跳锁」解决：占用方每 4 秒续期一次，超过 12 秒没续期视为已退出（崩溃/强杀也能自愈）。
 * 第二个实例打开时会被明确告知，而不是默默抢锁。
 */

const LOCK_FRESH_MS: u64 = 12_000;

/* 心跳之外再看一眼「对方进程还活着吗」。
 * 只靠 12 秒心跳的话：上一个窗口一关，你 12 秒内再打开同一个工程就会被
 * 告知「已有一个 Float IDE（进程 xxx）正在编辑」—— 而那个进程其实早没了。
 * 进程已经不存在就直接接管，不用等心跳过期。
 * 进程还活着、只是心跳超时（卡死/强杀）的情况，仍然按原逻辑接管。 */
#[cfg(windows)]
fn pid_alive(pid: u32) -> bool {
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::Threading::{OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION};
    if pid == 0 {
        return false;
    }
    unsafe {
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if h.is_null() {
            return false;
        }
        CloseHandle(h);
        true
    }
}

#[cfg(not(windows))]
fn pid_alive(_pid: u32) -> bool {
    // 非 Windows 平台没有等价的无权限查询，保守处理：当作还活着，靠心跳超时
    true
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

#[derive(Serialize, serde::Deserialize, Clone)]
pub struct LockInfo {
    pub id: String,
    pub ts: u64,
    pub pid: u32,
}

fn lock_path(dir: &str) -> std::path::PathBuf {
    Path::new(dir).join(".float").join("lock.json")
}

fn read_lock(dir: &str) -> Option<LockInfo> {
    let s = std::fs::read_to_string(lock_path(dir)).ok()?;
    serde_json::from_str::<LockInfo>(&s).ok()
}

/// 返回 Err 表示已被别的实例占用（消息里带上对方 pid）。
#[tauri::command]
pub fn project_lock_acquire(dir: String, id: String) -> Result<LockInfo, String> {
    let lp = lock_path(&dir);
    if let Some(p) = lp.parent() {
        std::fs::create_dir_all(p).map_err(|e| e.to_string())?;
    }
    if let Some(cur) = read_lock(&dir) {
        let now = now_ms();
        /* 自己换了个 id（同进程重开工程）直接放过 */
        let mine = cur.id == id || cur.pid == std::process::id();
        /* ts 比现在还新很多 = 时钟回拨/文件被改坏，别把它当成"永远新鲜"锁死 */
        let believable = cur.ts <= now + 60_000;
        let fresh = believable && now.saturating_sub(cur.ts) < LOCK_FRESH_MS;
        /* 只有「别人 + 心跳新鲜 + 进程真的还活着」才拒绝 */
        if !mine && fresh && pid_alive(cur.pid) {
            return Err(format!("已有一个 Float IDE（进程 {}）正在编辑这个工程", cur.pid));
        }
    }
    let info = LockInfo { id, ts: now_ms(), pid: std::process::id() };
    let s = serde_json::to_string(&info).map_err(|e| e.to_string())?;
    std::fs::write(&lp, s).map_err(|e| e.to_string())?;
    Ok(info)
}

/// 心跳续期；若锁已被别人抢走（例如本实例卡死超时），返回 false 让前端提示。
#[tauri::command]
pub fn project_lock_touch(dir: String, id: String) -> bool {
    match read_lock(&dir) {
        Some(cur) if cur.id == id => {
            let next = LockInfo { id: id.clone(), ts: now_ms(), pid: std::process::id() };
            if let Ok(s) = serde_json::to_string(&next) {
                let _ = std::fs::write(lock_path(&dir), s);
                return true;
            }
            false
        }
        _ => false,
    }
}

#[tauri::command]
pub fn project_lock_release(dir: String, id: String) {
    if let Some(cur) = read_lock(&dir) {
        if cur.id == id {
            let _ = std::fs::remove_file(lock_path(&dir));
        }
    }
}

#[tauri::command]
pub fn fs_mkdir(path: String) -> Result<(), String> {
    std::fs::create_dir_all(&path).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn fs_rename(from: String, to: String) -> Result<(), String> {
    std::fs::rename(&from, &to).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn fs_delete(path: String) -> Result<(), String> {
    let p = Path::new(&path);
    if p.is_dir() {
        std::fs::remove_dir_all(p).map_err(|e| e.to_string())
    } else {
        std::fs::remove_file(p).map_err(|e| e.to_string())
    }
}
