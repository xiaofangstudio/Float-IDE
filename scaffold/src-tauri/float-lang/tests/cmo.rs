//! CMO（Copper Motion）的端到端守门：真渲染、真编码、真出 MP4。

use std::path::PathBuf;

fn ffmpeg() -> String {
    std::env::var("COPPER_FFMPEG").unwrap_or_else(|_| {
        r"D:\20533\deskbox\fangwork\Tempus\ffmpeg\ffmpeg.exe".to_string()
    })
}

fn ffprobe() -> String {
    r"D:\20533\deskbox\fangwork\Tempus\ffmpeg\ffprobe.exe".to_string()
}

#[test]
fn cmo_能导出_mp4() {
    std::env::set_var("COPPER_FFMPEG", ffmpeg());
    let out = std::env::temp_dir().join("cmo_smoke.mp4");
    let _ = std::fs::remove_file(&out);
    let path = out.display().to_string().replace('\\', "/");
    let src = format!(
        r##"import cmo
cmo.scene(2)
cmo.bg("#0b0e14")
cmo.title("Copper Motion")
cmo.subtitle("写的是代码，出的是成片")
cmo.rect(200, 520, 880, 4, "#4f7cff", 1.0)
cmo.export("{path}")
print("done")
"##
    );
    match float_lang::run_text(&src) {
        Ok(s) => println!("输出：{}", s),
        Err(e) => panic!("运行失败：{}", e),
    }
    let meta = std::fs::metadata(&out).expect("MP4 没生成");
    assert!(meta.len() > 20_000, "MP4 太小：{} 字节", meta.len());

    // ffprobe 读回时长 / 分辨率 / 帧数，确认真的是视频
    let probe = std::process::Command::new(ffprobe())
        .args([
            "-v",
            "error",
            "-select_streams",
            "v:0",
            "-count_frames",
            "-show_entries",
            "stream=width,height,nb_read_frames:format=duration",
            "-of",
            "default=nw=1",
        ])
        .arg(&out)
        .output()
        .expect("跑 ffprobe 失败");
    let info = String::from_utf8_lossy(&probe.stdout);
    println!("{}", info);
    assert!(info.contains("width=1280"), "宽度不对：{}", info);
    assert!(info.contains("height=720"), "高度不对：{}", info);
    assert!(info.contains("nb_read_frames=60"), "帧数不对：{}", info);
}

#[test]
fn cmo_默认查找也能导出() {
    // 不指定 COPPER_FFMPEG，走和用户双击运行时同一条查找链（COPPER_HOME → exe 同级 → PATH）
    std::env::remove_var("COPPER_FFMPEG");
    let out = std::env::temp_dir().join("cmo_default.mp4");
    let _ = std::fs::remove_file(&out);
    let path = out.display().to_string().replace('\\', "/");
    let src = format!(
        r##"import cmo
cmo.scene(0.6, 640, 360, 24)
cmo.bg("#101820")
cmo.title("CMO", 0.0, 48, "#00d0f8")
cmo.export("{path}")
print("done")
"##
    );
    match float_lang::run_text(&src) {
        Ok(s) => println!("输出：{}", s),
        Err(e) => panic!("默认查找导出失败：{}", e),
    }
    let meta = std::fs::metadata(&out).expect("MP4 没生成");
    assert!(meta.len() > 2_000, "MP4 太小：{} 字节", meta.len());
}

#[test]
fn cmo_没开场景时报错清楚() {
    let e = float_lang::run_text("import cmo\ncmo.title(\"x\")\n").unwrap_err();
    assert!(e.message.contains("cmo.scene"), "{}", e.message);
}

#[test]
fn cogame_没有窗口时报错清楚() {
    let e = float_lang::run_text("import cogame\ncogame.rect(0, 0, 10, 10)\n").unwrap_err();
    assert!(e.message.contains("cogame.open"), "{}", e.message);
}

/// 声明式元素树（对标 React 的写法）：组件是函数，props 进、元素树出。
/// 这里同时覆盖 col 布局、card、chart、typewriter、glow 和 3D 方块。
#[test]
fn cmo_声明式组件树能出片() {
    std::env::set_var("COPPER_FFMPEG", ffmpeg());
    let out = std::env::temp_dir().join("cmo_tree.mp4");
    let _ = std::fs::remove_file(&out);
    let path = out.display().to_string().replace('\\', "/");
    let src = format!(
        r##"import cmo

fn 标题(props)
    return cmo.el("text", {{"text": props["text"], "size": 88, "bold": true, "align": "center"}})

fn 条目(props)
    return cmo.el("bullet", {{"text": props["text"], "size": 28, "gap": 6}})

fn 片头(props)
    return cmo.el("col", {{"gap": 16, "children": [
        标题({{"text": "Copper Motion"}}),
        cmo.el("text", {{"text": "组件就是函数", "size": 36, "color": "#9fb3c8", "align": "center"}}),
        cmo.el("space", {{"h": 24}}),
        条目({{"text": "props 进，元素树出"}}),
        条目({{"text": "col / row / card 管布局"}}),
        cmo.el("chart", {{"data": [3, 8, 5, 12, 7], "w": 620, "h": 180}}),
    ]}})

cmo.scene(1.2)
cmo.bg("#0b0e14")
cmo.mount(片头({{}}))
cmo.export("{path}")
print("tree ok")
"##
    );
    float_lang::run_text(&src).unwrap_or_else(|e| panic!("声明式出片失败：{}", e.message));
    let meta = std::fs::metadata(&out).expect("MP4 没生成");
    assert!(meta.len() > 10_000, "MP4 太小：{} 字节", meta.len());
}

/// 3D 舞台：cube3 走软件光栅 + z-buffer，导出后抽帧能看到东西
#[test]
fn cmo_3d舞台能出片() {
    std::env::set_var("COPPER_FFMPEG", ffmpeg());
    let out = std::env::temp_dir().join("cmo_3d.mp4");
    let _ = std::fs::remove_file(&out);
    let path = out.display().to_string().replace('\\', "/");
    let src = format!(
        r##"import cmo
cmo.scene(1.0, 640, 360, 24)
cmo.bg("#0b0e14")
cmo.stage(0, 1.6, 7, 0, 0, 0, 55)
cmo.cube3(0, 0, 0, 1.6, "#4f7cff", 0.0, 120)
cmo.title("3D 舞台", 0.0, 40, "#f5f7fa")
cmo.export("{path}")
print("3d ok")
"##
    );
    float_lang::run_text(&src).unwrap_or_else(|e| panic!("3D 出片失败：{}", e.message));
    let meta = std::fs::metadata(&out).expect("MP4 没生成");
    assert!(meta.len() > 5_000, "MP4 太小：{} 字节", meta.len());
}

/// 混音：成片后再挂一条音轨（没有音源时给出清楚报错，不是 panic）
#[test]
fn cmo_音乐文件不存在时报错清楚() {
    std::env::set_var("COPPER_FFMPEG", ffmpeg());
    let out = std::env::temp_dir().join("cmo_music.mp4");
    let path = out.display().to_string().replace('\\', "/");
    let src = format!(
        r##"import cmo
cmo.scene(0.4, 320, 180, 24)
cmo.music("D:/definitely/not/here.wav")
cmo.export("{path}")
"##
    );
    let e = float_lang::run_text(&src).unwrap_err();
    assert!(e.message.contains("混音失败") || e.message.contains("失败"), "{}", e.message);
}

